//! Media types (MIME types), as constants, from
//! [IANA's registry](https://www.iana.org/assignments/media-types/media-types.xhtml).
//!
//! ```
//! use core::str::FromStr;
//! use mime2::Mime;
//!
//! let svg = mime2::image::SVG_XML;
//! assert_eq!(svg.as_str(), "image/svg+xml");
//! assert_eq!(svg.type_(), "image");
//! assert_eq!(svg.subtype(), "svg+xml");
//! assert_eq!(svg.suffix(), Some("xml"));
//!
//! // Media types are case-insensitive: parsing gives the registry's constant.
//! assert_eq!(Mime::from_str("IMAGE/SVG+XML"), Ok(svg));
//! assert_eq!(svg, "Image/Svg+Xml");
//!
//! // A media type the registry doesn't have.
//! const TAR: Mime = Mime::from_static("application/x-tar");
//! assert!(!TAR.is_registered());
//! ```
//!
//! A module for each top-level type holds its media types, and [`ALL`] lists
//! them all. `cargo xtask generate` writes them from the registry.
//!
//! mime2 is `no_std`, and allocates nothing.
#![no_std]
#![warn(clippy::pedantic)]
#![warn(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]

use core::cmp::Ordering;
use core::fmt;
use core::str::FromStr;

mod registry;

pub use registry::ALL;

pub mod application;
pub mod audio;
pub mod font;
pub mod haptics;
pub mod image;
pub mod message;
pub mod model;
pub mod multipart;
pub mod text;
pub mod video;

/// A media type (also known as a Multipurpose Internet Mail Extensions or MIME
/// type), such as `text/plain`, which indicates the nature and format of a
/// document, file, or assortment of bytes. Media types are defined and
/// standardized in IETF's [RFC 6838](https://datatracker.ietf.org/doc/html/rfc6838).
///
/// The registry's media types are constants in this crate's modules, such as
/// [`text::PLAIN`], and [`FromStr`] finds them, ignoring case. A media type the
/// registry doesn't have is made with [`Mime::from_static`] or [`Mime::new`].
///
/// Two `Mime`s are equal if they're spelled the same. The registry's media
/// types have one spelling, as parsing gives the constant, so they can be
/// matched on:
///
/// ```
/// # let mime = mime2::text::PLAIN;
/// match mime {
///     mime2::text::PLAIN => {}
///     mime2::text::HTML => {}
///     _ => {}
/// }
/// ```
///
/// Compared with a `str`, case is ignored, as media types are
/// case-insensitive. They're ordered by `type/subtype` ignoring ASCII case, so
/// they can be keys of a [`BTreeMap`](https://doc.rust-lang.org/std/collections/struct.BTreeMap.html):
///
/// ```
/// use std::collections::BTreeMap;
///
/// let mut handlers = BTreeMap::new();
/// handlers.insert(mime2::text::PLAIN, "plain");
/// handlers.insert(mime2::application::JSON, "json");
/// assert_eq!(handlers[&mime2::text::PLAIN], "plain");
/// ```
///
/// A `Mime` has no parameters, such as `charset=utf-8`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mime {
    /// `type/subtype`: two valid names (RFC 6838's restricted-name) joined by
    /// a `/`. Just the string, so a `Mime` is the size of a `&str`: `type_` and
    /// `subtype` find the `/`, which is at most 127 bytes in, and in the
    /// registry 11.
    essence: &'static str,
}

/// Whether `bytes` is an RFC 6838 restricted-name: up to 127 letters, digits
/// and `!#$&-^_.+`, the first a letter or digit.
const fn is_name(bytes: &[u8]) -> bool {
    if bytes.is_empty() || bytes.len() > 127 || !bytes[0].is_ascii_alphanumeric() {
        return false;
    }
    let mut i = 1;
    while i < bytes.len() {
        let b = bytes[i];
        let valid = b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'!' | b'#' | b'$' | b'&' | b'-' | b'^' | b'_' | b'.' | b'+'
            );
        if !valid {
            return false;
        }
        i += 1;
    }
    true
}

/// `bytes` as a `str`: `Mime`'s essence is ASCII, so this can't fail.
const fn ascii(bytes: &[u8]) -> &str {
    match core::str::from_utf8(bytes) {
        Ok(s) => s,
        Err(_) => unreachable!(),
    }
}

/// `a` and `b` ordered ignoring ASCII case.
fn cmp_ignore_case(a: &str, b: &str) -> Ordering {
    let a = a.bytes().map(|b| b.to_ascii_lowercase());
    let b = b.bytes().map(|b| b.to_ascii_lowercase());
    a.cmp(b)
}

impl Mime {
    /// The media type `essence`, such as `application/x-tar`, which may not be
    /// in the registry, or an error if it isn't `type/subtype`, each an RFC
    /// 6838 restricted-name. It's spelled as given: for a media type in the
    /// registry, use its constant, or [`FromStr`], which ignores case.
    ///
    /// ```
    /// assert!(mime2::Mime::new("application/x-tar").is_ok());
    /// assert!(mime2::Mime::new("text").is_err());
    /// assert!(mime2::Mime::new("text/plain; charset=utf-8").is_err());
    /// ```
    ///
    /// # Errors
    ///
    /// If `essence` isn't a valid `type/subtype`.
    pub const fn new(essence: &'static str) -> Result<Mime, ParseMimeError> {
        let bytes = essence.as_bytes();
        let mut slash = 0;
        while slash < bytes.len() && bytes[slash] != b'/' {
            slash += 1;
        }
        if slash == bytes.len() {
            return Err(ParseMimeError);
        }
        let (ttype, rest) = bytes.split_at(slash);
        let (_, subtype) = rest.split_at(1);
        if is_name(ttype) && is_name(subtype) {
            Ok(Mime { essence })
        } else {
            Err(ParseMimeError)
        }
    }

    /// [`Mime::new`], for a constant: it panics, at compile time in a `const`,
    /// if `essence` isn't a valid `type/subtype`.
    ///
    /// ```
    /// const TAR: mime2::Mime = mime2::Mime::from_static("application/x-tar");
    /// assert_eq!(TAR.subtype(), "x-tar");
    /// ```
    ///
    /// # Panics
    ///
    /// If `essence` isn't a valid `type/subtype`.
    #[must_use]
    pub const fn from_static(essence: &'static str) -> Mime {
        match Mime::new(essence) {
            Ok(mime) => mime,
            Err(_) => panic!("not a media type: expected type/subtype"),
        }
    }

    /// Where the `/` is.
    const fn slash(&self) -> usize {
        let bytes = self.essence.as_bytes();
        let mut slash = 0;
        while bytes[slash] != b'/' {
            slash += 1;
        }
        slash
    }

    /// The type, such as `text` in `text/plain`.
    #[must_use]
    pub const fn type_(&self) -> &'static str {
        ascii(self.essence.as_bytes().split_at(self.slash()).0)
    }

    /// The subtype, such as `plain` in `text/plain`, or `svg+xml` in
    /// `image/svg+xml`, with its suffix.
    #[must_use]
    pub const fn subtype(&self) -> &'static str {
        ascii(self.essence.as_bytes().split_at(self.slash() + 1).1)
    }

    /// The structured syntax suffix, such as `xml` in `image/svg+xml`: what
    /// follows the subtype's last `+`.
    #[must_use]
    pub fn suffix(&self) -> Option<&'static str> {
        let (_, suffix) = self.subtype().rsplit_once('+')?;
        (!suffix.is_empty()).then_some(suffix)
    }

    /// The media type as a string, such as `text/plain`.
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        self.essence
    }

    /// [`Mime::as_str`], by the name of [mime](https://docs.rs/mime)'s method:
    /// without parameters, a `Mime` is all essence.
    #[must_use]
    pub const fn essence_str(&self) -> &'static str {
        self.essence
    }

    /// Whether this is a media type in IANA's registry, spelled as the
    /// registry spells it.
    ///
    /// ```
    /// assert!(mime2::text::PLAIN.is_registered());
    /// assert!(!mime2::Mime::from_static("application/x-tar").is_registered());
    /// ```
    #[must_use]
    pub fn is_registered(&self) -> bool {
        find(self.essence) == Some(*self)
    }
}

/// FNV-1a of `bytes`, ASCII-lowercased: the generator has the same function.
fn hash(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte.to_ascii_lowercase());
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// splitmix64's finaliser, as in the generator.
const fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// The registry's media type `essence`, ignoring case, by the perfect hash
/// the generator made of [`ALL`]: the hash's upper half picks a bucket, whose
/// displacement picks the slot of the only media type `essence` can be. It
/// reads `essence` twice, to hash and compare, whatever the registry's size.
// The bucket and slot are below their tables' lengths, so the casts lose
// nothing.
#[allow(clippy::cast_possible_truncation)]
fn find(essence: &str) -> Option<Mime> {
    let hash = hash(essence.as_bytes());
    let displacement = registry::DISPLACEMENTS[((hash >> 32) % registry::BUCKETS) as usize];
    let mask = registry::SLOTS.len() as u64 - 1;
    let slot = registry::SLOTS[(mix(hash ^ u64::from(displacement)) & mask) as usize];
    // An empty slot is u16::MAX, past ALL's end.
    let mime = *ALL.get(usize::from(slot))?;
    mime.essence.eq_ignore_ascii_case(essence).then_some(mime)
}

impl fmt::Display for Mime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.essence)
    }
}

impl fmt::Debug for Mime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Mime").field(&self.essence).finish()
    }
}

/// By `type/subtype` ignoring ASCII case, then, for two spelled differently,
/// with case.
impl Ord for Mime {
    fn cmp(&self, other: &Self) -> Ordering {
        cmp_ignore_case(self.essence, other.essence).then_with(|| self.essence.cmp(other.essence))
    }
}

impl PartialOrd for Mime {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl AsRef<str> for Mime {
    fn as_ref(&self) -> &str {
        self.essence
    }
}

impl From<Mime> for &'static str {
    fn from(mime: Mime) -> Self {
        mime.essence
    }
}

/// Ignoring ASCII case.
impl PartialEq<str> for Mime {
    fn eq(&self, other: &str) -> bool {
        self.essence.eq_ignore_ascii_case(other)
    }
}

/// Ignoring ASCII case.
impl PartialEq<&str> for Mime {
    fn eq(&self, other: &&str) -> bool {
        self.essence.eq_ignore_ascii_case(other)
    }
}

/// Ignoring ASCII case.
impl PartialEq<Mime> for str {
    fn eq(&self, other: &Mime) -> bool {
        other == self
    }
}

/// Ignoring ASCII case.
impl PartialEq<Mime> for &str {
    fn eq(&self, other: &Mime) -> bool {
        other == *self
    }
}

/// The error of [`Mime`]'s [`FromStr`] and [`Mime::new`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ParseMimeError;

impl fmt::Display for ParseMimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Failed to find matching media type.")
    }
}

impl core::error::Error for ParseMimeError {}

impl FromStr for Mime {
    type Err = ParseMimeError;

    /// The registry's media type `s`, such as `text/plain`, ignoring case: its
    /// constant, as the registry spells it.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        find(s).ok_or(ParseMimeError)
    }
}

/// Without allocating.
#[cfg(feature = "http")]
#[cfg_attr(docsrs, doc(cfg(feature = "http")))]
impl From<Mime> for http::header::HeaderValue {
    fn from(mime: Mime) -> Self {
        // A media type's characters are all valid in a header.
        http::header::HeaderValue::from_static(mime.essence)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::{Mime, ParseMimeError, ALL};
    use core::str::FromStr;
    use std::string::{String, ToString};

    #[test]
    fn registry() {
        for &mime in ALL {
            let essence = mime.as_str();
            assert_eq!(Mime::new(essence), Ok(mime), "{essence} isn't valid");
            assert_eq!(Mime::from_str(essence), Ok(mime));
            assert_eq!(Mime::from_str(&essence.to_ascii_uppercase()), Ok(mime));
            assert_eq!(mime.to_string(), essence);
            assert_eq!(std::format!("{}/{}", mime.type_(), mime.subtype()), essence);
            assert!(mime.is_registered());
        }
        assert!(ALL.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn parsing() {
        assert_eq!(Mime::from_str("Text/PLAIN"), Ok(crate::text::PLAIN));
        assert_eq!(Mime::from_str("audio/amr"), Ok(crate::audio::AMR));
        for invalid in [
            "",
            "text",
            "text/",
            "/plain",
            "text/plain/extra",
            "text/plain; charset=utf-8",
        ] {
            assert_eq!(Mime::from_str(invalid), Err(ParseMimeError));
        }
        assert_eq!(Mime::from_str("text/not-registered"), Err(ParseMimeError));
        for invalid in [
            "text",
            "text/",
            "/plain",
            "a/b/c",
            "text/pla in",
            "-text/plain",
        ] {
            assert_eq!(Mime::new(invalid), Err(ParseMimeError), "{invalid}");
        }
    }

    #[test]
    fn size() {
        assert_eq!(core::mem::size_of::<Mime>(), core::mem::size_of::<&str>());
        assert_eq!(
            core::mem::size_of::<Option<Mime>>(),
            core::mem::size_of::<&str>()
        );
    }

    #[test]
    fn parts() {
        let svg = crate::image::SVG_XML;
        assert_eq!(
            (svg.type_(), svg.subtype(), svg.suffix()),
            ("image", "svg+xml", Some("xml"))
        );
        assert_eq!(crate::text::PLAIN.suffix(), None);
        assert_eq!(crate::audio::AMR_WB_.suffix(), None);
    }

    #[test]
    fn comparisons() {
        let plain = crate::text::PLAIN;
        assert!(plain == "TEXT/plain" && "text/Plain" == plain);
        assert_eq!(plain, *"text/plain");
        assert_eq!(*"text/plain", plain);
        assert_ne!(plain, "text/html");
        let odd = Mime::from_static("TEXT/PLAIN");
        assert_ne!(odd, plain);
        assert!(!odd.is_registered());
        assert!(odd < plain && plain < crate::text::RICHTEXT);
        assert_eq!(
            std::format!("{plain:>12}|{plain:?}"),
            "  text/plain|Mime(\"text/plain\")"
        );
        let s: &'static str = plain.into();
        assert_eq!(String::from(s), "text/plain");
    }
}
