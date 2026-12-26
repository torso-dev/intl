//! Torso Intl: translated UI strings with Unicode `MessageFormat` 2, formatted by Torso Format's
//! ICU4X engine over its pinned CLDR data, so a message reads the same on every device.
//!
//! - [`Message`] parses, validates and formats one MF2 message.
//! - [`mf1`] converts ICU `MessageFormat` 1 (`{n, plural, one {# item} other {# items}}`) to MF2,
//!   with the meaning Torso Format's own MF1 formatter gives it.
//! - [`Catalogue`] and [`Bundle`] hold a locale's messages and look them up through a fallback
//!   chain.
//! - [`pseudo`] makes pseudo-localised catalogues for testing layouts.
//!
//! Formatting never panics or fails: problems come back as [`MessageError`]s next to output that
//! uses the spec's fallbacks (`{$count}`). Parsing is where errors stop you.

mod catalogue;
mod error;
pub mod format;
mod locale;
mod message;
#[cfg(feature = "tooling")]
pub mod mf1;
#[cfg(feature = "tooling")]
pub mod pseudo;
pub mod syntax;

pub use catalogue::{Bundle, Catalogue, CatalogueEntry, FormattedMessage, MAX_CATALOGUE_BYTES};
pub use error::{IntlError, Result};
pub use format::{BidiIsolation, Dir, ErrorKind, Formatted, MessageError, Part};
pub use locale::{direction, fallback_chain, negotiate, plural_categories};
pub use message::{MAX_MESSAGE_LEN, Message};
pub use syntax::ast::MarkupKind;
pub use torso_format::MessageValue as Value;

/// This crate's version, for logs and catalogue headers.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
