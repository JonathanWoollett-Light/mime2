//! Media types (MIME types), as constants, from
//! [IANA's registry](https://www.iana.org/assignments/media-types/media-types.xhtml).
//!
//! ```
//! use std::str::FromStr;
//! let text = mime2::text::PLAIN;
//! assert_eq!(text.ttype, "text");
//! assert_eq!(text.subtype, "plain");
//! assert_eq!(text.to_string(), "text/plain");
//! assert_eq!(mime2::Mime::from_str("text/plain"), Ok(text));
//! ```
//!
//! A module for each top-level type holds its media types, generated from the
//! registry: `cargo xtask generate` writes them, and `src/lookup.rs`.
#![warn(clippy::pedantic)]
#![warn(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]

mod lookup;

pub mod application;
pub mod font;
pub mod haptics;
pub mod image;
pub mod message;
pub mod model;
pub mod multipart;
pub mod text;
pub mod video;

/// A media type (also known as a Multipurpose Internet Mail Extensions or MIME type)
/// indicates the nature and format of a document, file, or assortment of bytes. MIME types
/// are defined and standardized in IETF's
/// [RFC 6838](https://datatracker.ietf.org/doc/html/rfc6838).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mime {
    /// Type.
    pub ttype: &'static str,
    /// Subtype.
    pub subtype: &'static str,
}

impl std::fmt::Display for Mime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.ttype, self.subtype)
    }
}

/// Error type for [`Mime`] [`std::str::FromStr`].
#[derive(Debug, PartialEq, Eq)]
pub struct ParseMimeError;

impl std::fmt::Display for ParseMimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Failed to find matching media type.")
    }
}

impl std::error::Error for ParseMimeError {}

impl std::str::FromStr for Mime {
    type Err = ParseMimeError;

    /// The registered media type `s`, such as `text/plain`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (ttype, subtype) = s.split_once('/').ok_or(ParseMimeError)?;
        lookup::lookup(ttype, subtype).ok_or(ParseMimeError)
    }
}

#[cfg(feature = "http")]
#[cfg_attr(docsrs, doc(cfg(feature = "http")))]
impl TryFrom<Mime> for http::header::HeaderValue {
    type Error = http::header::InvalidHeaderValue;
    fn try_from(value: Mime) -> Result<Self, Self::Error> {
        http::header::HeaderValue::from_str(&value.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::Mime;
    use std::str::FromStr;

    /// Every media type displays as its `type/subtype`, from which `FromStr`
    /// gives it back.
    #[test]
    fn round_trip() {
        for &media in super::lookup::ALL {
            assert_eq!(Mime::from_str(&media.to_string()), Ok(media));
        }
        assert_eq!(
            Mime::from_str("text/plain/extra"),
            Err(super::ParseMimeError)
        );
        assert_eq!(Mime::from_str("text"), Err(super::ParseMimeError));
        assert_eq!(
            Mime::from_str("text/not-registered"),
            Err(super::ParseMimeError)
        );
    }
}
