//! http(s) handler: reqwest blocking client, one worker thread per request.
//!
//! Defaults: 30 s total deadline (connect, headers and body), 32 MiB response
//! cap, and **no redirects**: a redirect is followed only when a
//! [`NetPolicy`] is supplied in [`HttpOptions::policy`], and then the policy is
//! consulted on every hop (at most 10).

use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use noonoo_net::{Completion, LoadError};
use url::Url;

use crate::{NetPolicy, SchemeHandler};

/// Settings for [`HttpSchemeHandler`].
#[derive(Clone)]
pub struct HttpOptions {
    /// Consulted for every redirect target (the first URL is checked by
    /// `ExoLoader`'s own policy; use the same policy for both). `None` (the
    /// default) follows no redirects: a 3xx response is an error.
    pub policy: Option<Arc<dyn NetPolicy>>,
    /// Largest response body accepted, in bytes. Default 32 MiB.
    pub max_body_bytes: u64,
    /// Total deadline for a request, covering connect, headers and the whole
    /// body. Default 30 s.
    pub timeout: Duration,
    /// Most redirects followed. Default 10.
    pub max_redirects: usize,
}

impl Default for HttpOptions {
    fn default() -> Self {
        Self {
            policy: None,
            max_body_bytes: 32 * 1024 * 1024,
            timeout: Duration::from_secs(30),
            max_redirects: 10,
        }
    }
}

/// A redirect policy that asks `policy` about every hop and gives up after
/// `max_redirects`. Use it if you build your own reqwest client.
pub fn redirect_policy(
    policy: Arc<dyn NetPolicy>,
    max_redirects: usize,
) -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= max_redirects {
            return attempt.error("too many redirects");
        }
        match policy.allow_fetch(attempt.url()) {
            Ok(()) => attempt.follow(),
            Err(reason) => attempt.error(format!("redirect denied by policy: {reason}")),
        }
    })
}

/// Handler for `http:` and `https:` URLs.
pub struct HttpSchemeHandler {
    client: reqwest::blocking::Client,
    max_body_bytes: u64,
    timeout: Duration,
    follows_redirects: bool,
}

impl HttpSchemeHandler {
    /// A handler with default [`HttpOptions`]: no redirects are followed.
    pub fn new() -> Self {
        Self::with_options(HttpOptions::default())
    }

    /// A handler with the given options.
    pub fn with_options(options: HttpOptions) -> Self {
        let client = reqwest::blocking::Client::builder()
            .timeout(options.timeout)
            .redirect(match &options.policy {
                Some(policy) => redirect_policy(policy.clone(), options.max_redirects),
                None => reqwest::redirect::Policy::none(),
            })
            .build()
            .expect("reqwest client with a custom redirect policy");
        Self {
            client,
            max_body_bytes: options.max_body_bytes,
            timeout: options.timeout,
            follows_redirects: options.policy.is_some(),
        }
    }
}

impl Default for HttpSchemeHandler {
    fn default() -> Self {
        Self::new()
    }
}

fn get(
    client: &reqwest::blocking::Client,
    url: &Url,
    cap: u64,
    timeout: Duration,
    follows_redirects: bool,
) -> Result<Vec<u8>, LoadError> {
    let deadline = Instant::now() + timeout;
    let io = |e: &dyn std::fmt::Display| LoadError::Io(format!("{url}: {e}"));
    let response = client.get(url.clone()).send().map_err(|e| {
        // reqwest hides the policy's reason in the error's source chain.
        let mut message = e.to_string();
        let mut source = std::error::Error::source(&e);
        while let Some(inner) = source {
            message.push_str(&format!(": {inner}"));
            source = inner.source();
        }
        io(&message)
    })?;
    if response.status().is_redirection() && !follows_redirects {
        return Err(io(&"redirect not followed (no policy supplied)"));
    }
    if response.content_length().is_some_and(|n| n > cap) {
        return Err(io(&format_args!("response larger than {cap} bytes")));
    }
    // Read in chunks so the deadline covers the body, not just the headers.
    let mut reader = response.take(cap + 1);
    let mut body = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        if Instant::now() >= deadline {
            return Err(io(&format_args!("deadline of {timeout:?} exceeded")));
        }
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => body.extend_from_slice(&chunk[..n]),
            Err(e) => return Err(io(&e)),
        }
    }
    if body.len() as u64 > cap {
        return Err(io(&format_args!("response larger than {cap} bytes")));
    }
    Ok(body)
}

impl SchemeHandler for HttpSchemeHandler {
    fn schemes(&self) -> &[&str] {
        &["http", "https"]
    }

    fn fetch(&self, url: &Url, completion: Completion) {
        let client = self.client.clone();
        let cap = self.max_body_bytes;
        let timeout = self.timeout;
        let follows = self.follows_redirects;
        let url = url.clone();
        // The slot lets us still complete the request if the thread cannot start.
        let slot = Arc::new(Mutex::new(Some(completion)));
        let worker_slot = slot.clone();
        let worker_url = url.clone();
        let spawned = std::thread::Builder::new()
            .name("exo-noonoo-net-http".to_owned())
            .spawn(move || {
                let result = get(&client, &worker_url, cap, timeout, follows);
                if let Some(completion) = worker_slot.lock().ok().and_then(|mut s| s.take()) {
                    completion.complete(result);
                }
            });
        if let Err(error) = spawned
            && let Some(completion) = slot.lock().ok().and_then(|mut s| s.take())
        {
            completion.complete(Err(LoadError::Io(format!(
                "{url}: could not start a worker thread: {error}"
            ))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schemes_are_http_and_https() {
        let handler = HttpSchemeHandler::new();
        assert!(handler.schemes().contains(&"http"));
        assert!(handler.schemes().contains(&"https"));
    }

    #[test]
    fn redirect_policy_closure_denies_and_follows() {
        // Exercised end to end in tests/http_tests.rs; here only construction.
        let _ = redirect_policy(Arc::new(crate::DefaultNetPolicy), 3);
    }
}
