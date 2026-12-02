//! http(s) handler (reqwest blocking client, one worker thread per request).

use noonoo_net::{Completion, LoadError, Request};

use crate::SchemeHandler;

/// Handler for `http:` and `https:` URLs.
pub struct HttpSchemeHandler {
    client: reqwest::blocking::Client,
}

impl HttpSchemeHandler {
    /// A handler with a default client.
    pub fn new() -> Self {
        Self::with_client(reqwest::blocking::Client::new())
    }

    /// A handler using a caller-configured client.
    pub fn with_client(client: reqwest::blocking::Client) -> Self {
        Self { client }
    }
}

impl Default for HttpSchemeHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl SchemeHandler for HttpSchemeHandler {
    fn schemes(&self) -> &[&str] {
        &["http", "https"]
    }

    fn fetch(&self, request: Request, completion: Completion) {
        let client = self.client.clone();
        let url = request.url;
        std::thread::spawn(move || {
            let result = client
                .get(&url)
                .send()
                .and_then(|response| response.bytes())
                .map(|bytes| bytes.to_vec())
                .map_err(|error| LoadError::Io(format!("{url}: {error}")));
            completion.complete(result);
        });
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
}
