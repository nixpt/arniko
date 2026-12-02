# exo-noonoo-net

A scheme-routing [`noonoo_net::Loader`](https://crates.io/crates/noonoo-net) for
hosts built on [noonoo](https://github.com/nixpt/noonoo). It is the noonoo
counterpart of `exo-bliss-net`: a host registers one handler per URL scheme, and
the loader routes each request to the handler for its scheme.

| scheme | handler |
|---|---|
| `data:` | `DataSchemeHandler` |
| `file:` | `FileSchemeHandler` |
| `http:`, `https:` | `HttpSchemeHandler` (reqwest; `http-fallback` feature, on by default) |

```rust
use exo_noonoo_net::{DataSchemeHandler, ExoLoader};
use noonoo_net::Completions;

let loader = ExoLoader::builder().add_handler(DataSchemeHandler).build();
let completions = Completions::new();
let (request, completion) = completions.request("data:text/plain,hi".into());
noonoo_net::Loader::start(&loader, request, completion);
assert_eq!(completions.drain()[0].result, Ok(b"hi".to_vec()));
```

Differences from `exo-bliss-net` (no async, no headers, no streaming, no `capsule:`)
are listed in the crate docs.

## License

MIT OR Apache-2.0.
