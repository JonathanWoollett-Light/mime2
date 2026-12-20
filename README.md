# Mime2

[![Crates.io](https://img.shields.io/crates/v/mime2)](https://crates.io/crates/mime2)
[![docs](https://img.shields.io/crates/v/mime2?color=yellow&label=docs)](https://docs.rs/mime2)
[![Deps.rs Crate Dependencies (latest)](https://img.shields.io/deps-rs/mime2/latest)](https://crates.io/crates/mime2/dependencies)
[![CI](https://github.com/JonathanWoollett-Light/mime2/actions/workflows/ci.yml/badge.svg)](https://github.com/JonathanWoollett-Light/mime2/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/crates/msrv/mime2)](https://crates.io/crates/mime2)

MIME types that are more up to date than [mime](https://github.com/hyperium/mime): a constant for every media type in [IANA's registry](https://www.iana.org/assignments/media-types/media-types.xhtml).

```rust
use core::str::FromStr;

let text = mime2::text::PLAIN;
assert_eq!(text.to_string(), "text/plain");
assert_eq!(mime2::Mime::from_str("text/plain"), Ok(text));
```

A `Mime` is a `type/subtype` string underneath: `as_str()`, `type_()`, `subtype()` and `suffix()` give its parts, it compares with a `str` ignoring case, and it's ordered, so it can key a `BTreeMap`. `mime2::ALL` lists every registered media type, and `Mime::from_static` makes one the registry doesn't have.

mime2 is `no_std` and allocates nothing. The `http` feature converts a `Mime` to an `http::HeaderValue`.

## Staying up to date

A workflow checks IANA's registry every week and, if it has changed, regenerates the media types and releases a new version, without anyone's help. Media types IANA adds arrive as new constants; one it removes would be a breaking change, so it waits for review. [docs/development.md](docs/development.md) explains how it works.
