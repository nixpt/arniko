//! Tests for exo-noonoo-net scheme handlers, ported from exo-bliss-net's
//! `scheme_handler_tests` with the same assertions. The bliss `MockHandler`
//! (a `NetHandler` that records `bytes`/`error`) becomes `Completions`, which
//! records each finished request; "received no data" is a `LoadError` result.

use std::sync::Arc;

use exo_noonoo_net::{
    DataSchemeHandler, DefaultNetPolicy, ExoLoader, FileSchemeHandler, NetPolicy, SchemeHandler,
    normalize,
};
use noonoo_net::{Completions, LoadError, Loader};

/// Run one request through `start` and return the successfully received data
/// (`(url, bytes)`, empty when the request failed) and the errors.
fn run(
    start: impl FnOnce(noonoo_net::Request, noonoo_net::Completion),
    url: &str,
) -> (Vec<(String, Vec<u8>)>, Vec<LoadError>) {
    let completions = Completions::new();
    let (request, completion) = completions.request(url.to_owned());
    start(request, completion);
    assert_eq!(completions.pending(), 0, "the request must finish");
    let mut data = Vec::new();
    let mut errors = Vec::new();
    for loaded in completions.drain() {
        match loaded.result {
            Ok(bytes) => data.push((loaded.url, bytes)),
            Err(error) => errors.push(error),
        }
    }
    (data, errors)
}

fn via_handler(handler: &dyn SchemeHandler, url: &str) -> (Vec<(String, Vec<u8>)>, Vec<LoadError>) {
    run(|_, c| handler.fetch(&normalize(url).unwrap(), c), url)
}

fn via_loader(loader: &ExoLoader, url: &str) -> (Vec<(String, Vec<u8>)>, Vec<LoadError>) {
    run(|r, c| loader.start(r, c), url)
}

mod data_scheme_tests {
    use super::*;

    #[test]
    fn test_data_scheme_handler_base64() {
        let (received, _) = via_handler(
            &DataSchemeHandler,
            "data:text/plain;base64,SGVsbG8gV29ybGQh",
        );
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].1, b"Hello World!");
    }

    #[test]
    fn test_data_scheme_handler_plaintext() {
        let (received, _) = via_handler(&DataSchemeHandler, "data:text/plain,Hello%20World%21");
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].1, b"Hello World!");
    }

    #[test]
    fn test_data_scheme_handler_malformed() {
        // No comma: no data. (Unlike bliss, the request also reports an error.)
        let (received, errors) = via_handler(&DataSchemeHandler, "data:text/plain;base64");
        assert!(received.is_empty());
        assert!(matches!(errors[..], [LoadError::BadData(_)]));
    }
}

mod file_scheme_tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_file_scheme_handler() {
        let temp_file = std::env::temp_dir().join("exo_noonoo_net_test.txt");
        {
            let mut file = std::fs::File::create(&temp_file).unwrap();
            file.write_all(b"Test content from file").unwrap();
        }
        let url = url::Url::from_file_path(&temp_file).unwrap();
        let (received, _) = via_handler(&FileSchemeHandler, url.as_str());
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].1, b"Test content from file");
        std::fs::remove_file(temp_file).unwrap();
    }

    #[test]
    fn test_file_scheme_handler_not_found() {
        let (received, errors) =
            via_handler(&FileSchemeHandler, "file:///nonexistent/path/to/file.txt");
        assert!(received.is_empty());
        assert!(matches!(errors[..], [LoadError::Io(_)]));
    }
}

mod exo_loader_tests {
    use super::*;

    #[test]
    fn test_exo_loader_builder() {
        let loader = ExoLoader::builder()
            .policy(Arc::new(DefaultNetPolicy))
            .build();
        assert!(loader.find_handler("data").is_none());
    }

    #[test]
    fn test_exo_loader_with_data_handler() {
        let loader = ExoLoader::builder()
            .add_handler(DataSchemeHandler)
            .policy(Arc::new(DefaultNetPolicy))
            .build();
        assert!(loader.find_handler("data").is_some());
        assert!(loader.find_handler("DATA").is_some());
        assert!(loader.find_handler("unknown").is_none());
    }

    #[test]
    fn test_exo_loader_policy_denial() {
        struct DenyAllPolicy;
        impl NetPolicy for DenyAllPolicy {
            fn allow_fetch(&self, _url: &url::Url) -> Result<(), String> {
                Err("Access denied by test policy".to_string())
            }
        }

        let loader = ExoLoader::builder()
            .add_handler(DataSchemeHandler)
            .policy(Arc::new(DenyAllPolicy))
            .build();
        let (received, errors) = via_loader(&loader, "data:text/plain,test");
        assert!(received.is_empty());
        assert!(
            matches!(&errors[..], [LoadError::Io(m)] if m.contains("Access denied by test policy"))
        );
    }

    #[test]
    fn test_unknown_scheme_without_fallback_errors() {
        let loader = ExoLoader::builder().add_handler(DataSchemeHandler).build();
        let (received, errors) = via_loader(&loader, "gopher://example/x");
        assert!(received.is_empty());
        assert_eq!(errors, [LoadError::UnsupportedScheme("gopher".into())]);
    }

    #[test]
    fn test_fallback_gets_unclaimed_schemes() {
        let loader = ExoLoader::builder()
            .fallback(Arc::new(noonoo_net::FileLoader))
            .build();
        let (received, _) = via_loader(&loader, "data:text/plain,hi");
        assert_eq!(received[0].1, b"hi");
    }
}

mod integration_tests {
    use super::*;

    #[test]
    fn test_capsule_url_routing_mock() {
        let loader = ExoLoader::builder()
            .add_handler(DataSchemeHandler)
            .policy(Arc::new(DefaultNetPolicy))
            .build();
        assert!(loader.find_handler("data").is_some());
        // capsule: is not ported (see the crate docs).
        assert!(loader.find_handler("capsule").is_none());
    }

    #[test]
    fn test_exo_url_routing_mock() {
        let loader = ExoLoader::builder().add_handler(DataSchemeHandler).build();
        assert!(loader.find_handler("exo").is_none());
    }

    #[test]
    fn test_mycelium_url_routing_mock() {
        let loader = ExoLoader::builder().add_handler(DataSchemeHandler).build();
        assert!(loader.find_handler("mycelium").is_none());
    }
}

mod html_integration_tests {
    use super::*;

    #[test]
    fn test_html_capsule_image_url_structure() {
        let parsed = url::Url::parse("capsule://system.assets/logo.png").unwrap();
        assert_eq!(parsed.scheme(), "capsule");
        assert_eq!(parsed.host_str(), Some("system.assets"));
        assert_eq!(parsed.path(), "/logo.png");
    }

    #[test]
    fn test_html_exo_stylesheet_url_structure() {
        let parsed = url::Url::parse("exo://theme-service/read?resource=styles.css&v=1").unwrap();
        assert_eq!(parsed.scheme(), "exo");
        assert_eq!(parsed.host_str(), Some("theme-service"));
        assert!(parsed.path().contains("read"));
        assert!(parsed.query().unwrap().contains("styles.css"));
    }

    #[test]
    fn test_html_inline_data_url() {
        let loader = ExoLoader::builder()
            .add_handler(DataSchemeHandler)
            .policy(Arc::new(DefaultNetPolicy))
            .build();
        let data_url = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
        let (received, _) = via_loader(&loader, data_url);
        assert_eq!(received.len(), 1);
        assert_eq!(&received[0].1[0..4], &[0x89, 0x50, 0x4E, 0x47]);
    }
}
