//! A scheme-routing [`noonoo_net::Loader`].
//!
//! `noonoo-net` has no scheme registry: a host supplies one [`Loader`]. This
//! crate is that loader for Exosphere hosts. [`ExoLoader`] picks a
//! [`SchemeHandler`] by URL scheme, applies an optional [`NetPolicy`] first,
//! and falls back to another loader when no handler claims the scheme.
//!
//! # What `exo-bliss-net` did that this cannot express
//!
//! `noonoo-net` 0.20 is a one-shot, byte-buffer seam, so these are gone:
//!
//! - **No document id.** A request carries a `RequestId` and a URL string only,
//!   so [`NetPolicy::allow_fetch`] takes the URL, not `(doc_id, url)`.
//! - **No request method, headers or body.** Everything is a GET of a URL.
//! - **No streaming.** The bliss `NetHandler` had `chunk` and `end`; a
//!   `Completion` completes once with the whole body.
//! - **No async runtime.** `Loader::start` is synchronous. The http handler
//!   runs a blocking reqwest call on a thread per request instead of a tokio task.
//! - **No http status or content type.** A non-2xx response is still a body.
//! - **file: percent-decoding.** `noonoo_net::load` does not percent-decode a
//!   file path (the bliss handler used `Url::to_file_path`, which did).
//! - **`capsule:`.** The bliss handler needed an `exo_mesh` dependency that its
//!   manifest never declared (the `capsule` feature was an empty placeholder),
//!   so it is not ported.
//!
//! Where bliss silently dropped a failed request, a `Completion` is always
//! completed with a [`LoadError`] (policy denial, unknown scheme, bad data).

use std::sync::Arc;

use noonoo_net::{Completion, LoadError, Loader, Request};

#[cfg(feature = "http-fallback")]
mod http;
#[cfg(feature = "http-fallback")]
pub use http::HttpSchemeHandler;

/// Decides whether a URL may be fetched.
pub trait NetPolicy: Send + Sync + 'static {
    /// `Ok(())` to allow, `Err(reason)` to deny.
    fn allow_fetch(&self, url: &str) -> Result<(), String>;
}

/// Allows every fetch.
pub struct DefaultNetPolicy;

impl NetPolicy for DefaultNetPolicy {
    fn allow_fetch(&self, _url: &str) -> Result<(), String> {
        Ok(())
    }
}

/// Handles the requests for one or more URL schemes.
pub trait SchemeHandler: Send + Sync + 'static {
    /// The schemes this handler claims, lowercase and without the colon.
    fn schemes(&self) -> &[&str];
    /// Start a request. Must complete (or drop) `completion` exactly once.
    fn fetch(&self, request: Request, completion: Completion);
}

/// `data:` URLs, decoded by `noonoo_net::load`.
pub struct DataSchemeHandler;

impl SchemeHandler for DataSchemeHandler {
    fn schemes(&self) -> &[&str] {
        &["data"]
    }
    fn fetch(&self, request: Request, completion: Completion) {
        completion.complete(noonoo_net::load(&request.url));
    }
}

/// `file:` URLs, read by `noonoo_net::load`.
pub struct FileSchemeHandler;

impl SchemeHandler for FileSchemeHandler {
    fn schemes(&self) -> &[&str] {
        &["file"]
    }
    fn fetch(&self, request: Request, completion: Completion) {
        completion.complete(noonoo_net::load(&request.url));
    }
}

/// The scheme of `url`, lowercased; `file` when the string has none (a bare path).
fn scheme_of(url: &str) -> String {
    match url.split_once(':') {
        Some((scheme, _))
            if scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) =>
        {
            scheme.to_ascii_lowercase()
        }
        _ => "file".to_owned(),
    }
}

/// Routes each request to the handler for its URL scheme.
pub struct ExoLoader {
    scheme_handlers: Vec<Box<dyn SchemeHandler>>,
    fallback: Option<Arc<dyn Loader + Send + Sync>>,
    policy: Arc<dyn NetPolicy>,
}

impl ExoLoader {
    /// Start building a loader.
    pub fn builder() -> ExoLoaderBuilder {
        ExoLoaderBuilder::new()
    }

    /// The first handler that claims `scheme` (case-insensitive).
    pub fn find_handler(&self, scheme: &str) -> Option<&dyn SchemeHandler> {
        self.scheme_handlers
            .iter()
            .find(|h| h.schemes().iter().any(|s| s.eq_ignore_ascii_case(scheme)))
            .map(|h| h.as_ref())
    }
}

impl Loader for ExoLoader {
    fn start(&self, request: Request, completion: Completion) {
        if let Err(reason) = self.policy.allow_fetch(&request.url) {
            completion.complete(Err(LoadError::Io(format!(
                "{}: denied by policy: {reason}",
                request.url
            ))));
            return;
        }
        let scheme = scheme_of(&request.url);
        if let Some(handler) = self.find_handler(&scheme) {
            handler.fetch(request, completion);
        } else if let Some(fallback) = &self.fallback {
            fallback.start(request, completion);
        } else {
            completion.complete(Err(LoadError::UnsupportedScheme(scheme)));
        }
    }
}

/// Builder for [`ExoLoader`].
#[derive(Default)]
pub struct ExoLoaderBuilder {
    scheme_handlers: Vec<Box<dyn SchemeHandler>>,
    fallback: Option<Arc<dyn Loader + Send + Sync>>,
    policy: Option<Arc<dyn NetPolicy>>,
}

impl ExoLoaderBuilder {
    /// An empty builder: no handlers, no fallback, allow-all policy.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a handler. The first registered handler for a scheme wins.
    pub fn add_handler(mut self, handler: impl SchemeHandler) -> Self {
        self.scheme_handlers.push(Box::new(handler));
        self
    }

    /// The loader used when no handler claims the scheme.
    pub fn fallback(mut self, loader: Arc<dyn Loader + Send + Sync>) -> Self {
        self.fallback = Some(loader);
        self
    }

    /// The policy checked before routing.
    pub fn policy(mut self, policy: Arc<dyn NetPolicy>) -> Self {
        self.policy = Some(policy);
        self
    }

    /// Build the loader.
    pub fn build(self) -> ExoLoader {
        ExoLoader {
            scheme_handlers: self.scheme_handlers,
            fallback: self.fallback,
            policy: self.policy.unwrap_or_else(|| Arc::new(DefaultNetPolicy)),
        }
    }
}
