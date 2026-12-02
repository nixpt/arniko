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
//!   so [`NetPolicy::allow_fetch`] takes the parsed URL, not `(doc_id, url)`.
//! - **No request method, headers or body.** Everything is a GET of a URL.
//! - **No streaming.** The bliss `NetHandler` had `chunk` and `end`; a
//!   `Completion` completes once with the whole body.
//! - **No async runtime.** `Loader::start` is synchronous. The http handler
//!   runs a blocking reqwest call on a thread per request instead of a tokio task.
//! - **No http status or content type.** A non-2xx response is still a body.
//! - **`capsule:`.** The bliss handler needed an `exo_mesh` dependency that its
//!   manifest never declared (the `capsule` feature was an empty placeholder),
//!   so it is not ported.
//!
//! # Policy and normalisation
//!
//! Every request string is parsed by [`normalize`] first; the policy, the
//! routing and the load all use that one URL.
//!
//! Where bliss silently dropped a failed request, a `Completion` is always
//! completed with a [`LoadError`] (policy denial, unknown scheme, bad data).

use std::sync::Arc;

use noonoo_net::{Completion, LoadError, Loader, Request};
use url::Url;

#[cfg(feature = "http-fallback")]
mod http;
#[cfg(feature = "http-fallback")]
pub use http::{HttpOptions, HttpSchemeHandler, redirect_policy};

/// Decides whether a URL may be fetched.
pub trait NetPolicy: Send + Sync + 'static {
    /// `Ok(())` to allow, `Err(reason)` to deny. `url` is the parsed,
    /// normalised URL the loader will actually fetch: scheme lowercased,
    /// `.` and `..` resolved, a bare path turned into a `file:` URL.
    fn allow_fetch(&self, url: &Url) -> Result<(), String>;
}

/// Allows every fetch.
pub struct DefaultNetPolicy;

impl NetPolicy for DefaultNetPolicy {
    fn allow_fetch(&self, _url: &Url) -> Result<(), String> {
        Ok(())
    }
}

/// Handles the requests for one or more URL schemes.
pub trait SchemeHandler: Send + Sync + 'static {
    /// The schemes this handler claims, lowercase and without the colon.
    fn schemes(&self) -> &[&str];
    /// Start a request for `url`, the normalised URL the policy approved.
    /// Must complete (or drop) `completion` exactly once.
    fn fetch(&self, url: &Url, completion: Completion);
}

/// `data:` URLs, decoded by `noonoo_net::load`.
pub struct DataSchemeHandler;

impl SchemeHandler for DataSchemeHandler {
    fn schemes(&self) -> &[&str] {
        &["data"]
    }
    fn fetch(&self, url: &Url, completion: Completion) {
        completion.complete(noonoo_net::load(url.as_str()));
    }
}

/// `file:` URLs.
///
/// The path is taken from the already-normalised URL and percent-decoded
/// segment by segment. A segment that decodes to `.`, `..`, or anything
/// containing `/` or NUL is rejected, so an encoded `..` or `..%2f` cannot
/// climb out of a directory the policy approved. A host other than empty or
/// `localhost` is rejected. Symbolic links are followed (not checked).
pub struct FileSchemeHandler;

impl SchemeHandler for FileSchemeHandler {
    fn schemes(&self) -> &[&str] {
        &["file"]
    }
    fn fetch(&self, url: &Url, completion: Completion) {
        let result = file_path(url).and_then(|path| {
            std::fs::read(&path).map_err(|e| LoadError::Io(format!("{}: {e}", path.display())))
        });
        completion.complete(result);
    }
}

fn file_path(url: &Url) -> Result<std::path::PathBuf, LoadError> {
    match url.host_str() {
        None | Some("") | Some("localhost") => {}
        Some(host) => return Err(LoadError::BadData(format!("{url}: file host `{host}`"))),
    }
    let mut path = std::path::PathBuf::from("/");
    for segment in url.path_segments().into_iter().flatten() {
        let decoded = percent_decode(segment);
        if decoded == b"." || decoded == b".." || decoded.iter().any(|&b| b == b'/' || b == 0) {
            return Err(LoadError::BadData(format!("{url}: unsafe path segment")));
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            path.push(std::ffi::OsString::from_vec(decoded));
        }
        #[cfg(not(unix))]
        {
            path.push(
                String::from_utf8(decoded)
                    .map_err(|_| LoadError::BadData(format!("{url}: path is not valid UTF-8")))?,
            );
        }
    }
    Ok(path)
}

fn percent_decode(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            )
        {
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

/// Parse a request string into the URL that is policed, routed and loaded.
///
/// The scheme is lowercased and `.`/`..` (also percent-encoded) are resolved
/// by the URL parser; surrounding whitespace is trimmed. A string with no
/// scheme must be an absolute path and becomes a `file:` URL. Anything else
/// is an error.
pub fn normalize(raw: &str) -> Result<Url, LoadError> {
    match Url::parse(raw) {
        Ok(url) => Ok(url),
        Err(url::ParseError::RelativeUrlWithoutBase) => {
            let path = std::path::Path::new(raw.trim());
            let url = Url::from_file_path(path)
                .map_err(|()| LoadError::BadData(format!("{raw}: not a URL or absolute path")))?;
            // Re-parse so dot segments in the bare path are resolved too.
            Url::parse(url.as_str()).map_err(|e| LoadError::BadData(format!("{raw}: {e}")))
        }
        Err(e) => Err(LoadError::BadData(format!("{raw}: {e}"))),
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
        // Everything below uses this one normalised URL: what the policy
        // checks is what the handler loads.
        let url = match normalize(&request.url) {
            Ok(url) => url,
            Err(error) => return completion.complete(Err(error)),
        };
        if let Err(reason) = self.policy.allow_fetch(&url) {
            completion.complete(Err(LoadError::Io(format!(
                "{url}: denied by policy: {reason}"
            ))));
            return;
        }
        if let Some(handler) = self.find_handler(url.scheme()) {
            handler.fetch(&url, completion);
        } else if let Some(fallback) = &self.fallback {
            let request = Request {
                id: request.id,
                url: url.to_string(),
            };
            fallback.start(request, completion);
        } else {
            completion.complete(Err(LoadError::UnsupportedScheme(url.scheme().to_owned())));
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
