//! http handler against a local one-shot server: redirect policy and body cap.

#![cfg(feature = "http-fallback")]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::time::{Duration, Instant};

use exo_noonoo_net::{ExoLoader, HttpOptions, HttpSchemeHandler, NetPolicy};
use noonoo_net::{Completions, LoadError, Loader};
use url::Url;

/// Serves: /a redirects to /b; /b returns "ok"; /big returns 100 bytes.
fn server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut buf = [0u8; 2048];
            let n = stream.read(&mut buf).unwrap_or(0);
            let head = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
            let reply = match path.as_str() {
                "/a" => format!(
                    "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{port}/b\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                ),
                "/slow" => {
                    // Headers at once, then one byte every 100 ms for 3 s.
                    let _ = stream.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 30\r\nConnection: close\r\n\r\n",
                    );
                    for _ in 0..30 {
                        if stream.write_all(b"x").is_err() || stream.flush().is_err() {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    continue;
                }
                "/big" => format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\n{}",
                    "x".repeat(100)
                ),
                _ => {
                    "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_owned()
                }
            };
            let _ = stream.write_all(reply.as_bytes());
        }
    });
    port
}

struct DenyPath(&'static str);

impl NetPolicy for DenyPath {
    fn allow_fetch(&self, url: &Url) -> Result<(), String> {
        if url.path() == self.0 {
            Err(format!("{} denied", self.0))
        } else {
            Ok(())
        }
    }
}

fn load(loader: &ExoLoader, url: &str) -> Result<Vec<u8>, LoadError> {
    let completions = Completions::new();
    let (request, completion) = completions.request(url.to_owned());
    loader.start(request, completion);
    let start = Instant::now();
    while completions.pending() > 0 {
        assert!(start.elapsed() < Duration::from_secs(20), "timed out");
        std::thread::sleep(Duration::from_millis(10));
    }
    completions.drain().remove(0).result
}

fn loader(policy: Arc<dyn NetPolicy>, max_body_bytes: u64) -> ExoLoader {
    ExoLoader::builder()
        .add_handler(HttpSchemeHandler::with_options(HttpOptions {
            policy: Some(policy.clone()),
            max_body_bytes,
            ..HttpOptions::default()
        }))
        .policy(policy)
        .build()
}

#[test]
fn an_allowed_redirect_is_followed() {
    let port = server();
    let l = loader(Arc::new(DenyPath("/never")), 1024);
    assert_eq!(
        load(&l, &format!("http://127.0.0.1:{port}/a")),
        Ok(b"ok".to_vec())
    );
}

#[test]
fn a_denied_redirect_target_fails_the_request() {
    let port = server();
    let l = loader(Arc::new(DenyPath("/b")), 1024);
    // /a itself is allowed; its redirect to /b is not.
    match load(&l, &format!("http://127.0.0.1:{port}/a")) {
        Err(LoadError::Io(m)) => assert!(m.contains("denied"), "{m}"),
        other => panic!("expected the redirect to be denied, got {other:?}"),
    }
}

#[test]
fn a_response_over_the_cap_is_an_error() {
    let port = server();
    let l = loader(Arc::new(DenyPath("/never")), 10);
    match load(&l, &format!("http://127.0.0.1:{port}/big")) {
        Err(LoadError::Io(m)) => assert!(m.contains("larger than"), "{m}"),
        other => panic!("expected a size error, got {other:?}"),
    }
}

#[test]
fn a_response_at_the_cap_is_accepted() {
    let port = server();
    let l = loader(Arc::new(DenyPath("/never")), 100);
    assert_eq!(
        load(&l, &format!("http://127.0.0.1:{port}/big"))
            .unwrap()
            .len(),
        100
    );
}

#[test]
fn the_deadline_covers_a_slow_body() {
    let port = server();
    let l = ExoLoader::builder()
        .add_handler(HttpSchemeHandler::with_options(HttpOptions {
            timeout: Duration::from_millis(500),
            ..HttpOptions::default()
        }))
        .build();
    let start = Instant::now();
    match load(&l, &format!("http://127.0.0.1:{port}/slow")) {
        Err(LoadError::Io(m)) => assert!(m.contains("deadline") || m.contains("timed out"), "{m}"),
        other => panic!("expected a deadline error, got {other:?}"),
    }
    assert!(
        start.elapsed() < Duration::from_millis(2500),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn by_default_no_redirect_is_followed() {
    let port = server();
    let l = ExoLoader::builder()
        .add_handler(HttpSchemeHandler::new())
        .build();
    match load(&l, &format!("http://127.0.0.1:{port}/a")) {
        Err(LoadError::Io(m)) => assert!(m.contains("redirect"), "{m}"),
        other => panic!("expected a redirect error, got {other:?}"),
    }
}
