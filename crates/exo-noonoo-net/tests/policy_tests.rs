//! A policy sees the URL that is actually loaded: negative tests for the
//! ways a request string could look allowed to a policy yet read elsewhere.

use std::path::PathBuf;
use std::sync::Arc;

use exo_noonoo_net::{DataSchemeHandler, ExoLoader, FileSchemeHandler, NetPolicy};
use noonoo_net::{Completions, LoadError, Loader};
use url::Url;

/// Allows only URLs under one directory, by string prefix on the parsed URL.
struct Prefix(String);

impl NetPolicy for Prefix {
    fn allow_fetch(&self, url: &Url) -> Result<(), String> {
        if url.as_str().starts_with(&self.0) {
            Ok(())
        } else {
            Err(format!("{url} is outside {}", self.0))
        }
    }
}

struct Fixture {
    allowed: PathBuf,
    secret: PathBuf,
    loader: ExoLoader,
}

fn fixture(name: &str) -> Fixture {
    let root = std::env::temp_dir().join(format!("exo_noonoo_net_policy_{name}"));
    let allowed = root.join("allowed");
    std::fs::create_dir_all(&allowed).unwrap();
    std::fs::write(allowed.join("ok.txt"), "ok").unwrap();
    let secret = root.join("secret.txt");
    std::fs::write(&secret, "SECRET").unwrap();
    let prefix = Url::from_file_path(&allowed).unwrap().to_string() + "/";
    let loader = ExoLoader::builder()
        .add_handler(FileSchemeHandler)
        .add_handler(DataSchemeHandler)
        .policy(Arc::new(Prefix(prefix)))
        .build();
    Fixture {
        allowed,
        secret,
        loader,
    }
}

fn load(loader: &ExoLoader, url: &str) -> Result<Vec<u8>, LoadError> {
    let completions = Completions::new();
    let (request, completion) = completions.request(url.to_owned());
    loader.start(request, completion);
    completions.drain().remove(0).result
}

fn assert_denied(result: Result<Vec<u8>, LoadError>) {
    match result {
        Err(LoadError::Io(m)) if m.contains("denied by policy") => {}
        other => panic!("expected a policy denial, got {other:?}"),
    }
}

#[test]
fn the_allowed_file_loads() {
    let f = fixture("ok");
    let url = Url::from_file_path(f.allowed.join("ok.txt")).unwrap();
    assert_eq!(load(&f.loader, url.as_str()), Ok(b"ok".to_vec()));
}

#[test]
fn dot_dot_cannot_escape_the_prefix() {
    let f = fixture("dotdot");
    let url = format!(
        "file://{}/allowed/../secret.txt",
        f.allowed.parent().unwrap().display()
    );
    assert_denied(load(&f.loader, &url));
}

#[test]
fn a_bare_path_is_policed_as_a_file_url() {
    let f = fixture("bare");
    assert_denied(load(&f.loader, f.secret.to_str().unwrap()));
    // The same bare form inside the prefix is allowed, and loads.
    let inside = f.allowed.join("ok.txt");
    assert_eq!(
        load(&f.loader, inside.to_str().unwrap()),
        Ok(b"ok".to_vec())
    );
    // A bare path with `..` is resolved before the policy sees it.
    let sneaky = format!("{}/../secret.txt", f.allowed.display());
    assert_denied(load(&f.loader, &sneaky));
}

#[test]
fn a_relative_bare_path_is_rejected() {
    let f = fixture("relative");
    assert!(matches!(
        load(&f.loader, "secret.txt"),
        Err(LoadError::BadData(_))
    ));
}

#[test]
fn an_uppercase_scheme_is_lowercased_before_the_policy() {
    let f = fixture("upper");
    let secret = Url::from_file_path(&f.secret)
        .unwrap()
        .to_string()
        .replacen("file:", "FILE:", 1);
    assert_denied(load(&f.loader, &secret));
    let ok = Url::from_file_path(f.allowed.join("ok.txt"))
        .unwrap()
        .to_string()
        .replacen("file:", "FILE:", 1);
    assert_eq!(load(&f.loader, &ok), Ok(b"ok".to_vec()));
}

#[test]
fn leading_whitespace_does_not_hide_the_scheme() {
    let f = fixture("space");
    let secret = format!(" \t{}", Url::from_file_path(&f.secret).unwrap());
    assert_denied(load(&f.loader, &secret));
    let bare = format!("  {}", f.secret.display());
    assert_denied(load(&f.loader, &bare));
}

#[test]
fn a_file_host_cannot_be_used_to_dodge_the_path() {
    let f = fixture("host");
    // The policy denies it (the URL no longer starts with file:///...) ...
    assert_denied(load(&f.loader, "file://host/../etc/hostname"));
    // ... and with an allow-all policy the handler itself rejects a real host.
    let open = ExoLoader::builder().add_handler(FileSchemeHandler).build();
    assert!(matches!(
        load(&open, "file://host/etc/hostname"),
        Err(LoadError::BadData(_))
    ));
}

#[test]
fn percent_encoded_dot_dot_cannot_escape() {
    let f = fixture("pct");
    let base = Url::from_file_path(&f.allowed).unwrap();
    // %2e%2e is a dot segment to the URL parser: normalised, then denied.
    for dots in ["%2e%2e", "%2E%2E", ".%2e", "%2e."] {
        assert_denied(load(&f.loader, &format!("{base}/{dots}/secret.txt")));
    }
    // An encoded separator stays inside one segment, so the policy prefix
    // matches; the handler must refuse it instead of decoding to `../`.
    for slash in ["..%2fsecret.txt", "..%2Fsecret.txt", "%2e%2e%2fsecret.txt"] {
        let result = load(&f.loader, &format!("{base}/{slash}"));
        assert!(
            matches!(result, Err(LoadError::BadData(_))),
            "{slash}: {result:?}"
        );
    }
}

#[test]
fn an_encoded_filename_still_loads() {
    let f = fixture("space_name");
    std::fs::write(f.allowed.join("a b.txt"), "spaced").unwrap();
    let url = Url::from_file_path(f.allowed.join("a b.txt")).unwrap();
    assert!(url.as_str().contains("%20"));
    assert_eq!(load(&f.loader, url.as_str()), Ok(b"spaced".to_vec()));
}
