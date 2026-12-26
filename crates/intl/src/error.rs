//! Errors that stop work: a message that doesn't parse, an invalid catalogue.
//! Formatting problems are not these; see [`crate::MessageError`].

use crate::syntax::parse::SyntaxError;
use crate::syntax::validate::DataModelError;

/// Why parsing, loading or locale handling stopped. Formatting never returns one: see
/// [`crate::MessageError`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntlError {
    /// The message isn't MF2 (or MF1) syntax. `line` and `column` count from 1, in characters.
    Syntax {
        message: String,
        line: usize,
        column: usize,
    },
    /// The message parses but breaks a data model rule (`duplicate-declaration`, …).
    DataModel { code: String, message: String },
    /// A catalogue is malformed, too large, or from an unknown format version.
    Catalogue { message: String },
    /// A locale tag isn't valid BCP 47.
    Locale { message: String },
    /// Format's data pack isn't loaded (web: call `init()` first).
    Data { message: String },
}

impl core::fmt::Display for IntlError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Syntax {
                message,
                line,
                column,
            } => {
                write!(f, "{message} (at line {line}, column {column})")
            }
            Self::DataModel { code, message } => write!(f, "{message} ({code})"),
            Self::Catalogue { message } | Self::Locale { message } | Self::Data { message } => {
                f.write_str(message)
            }
        }
    }
}

impl std::error::Error for IntlError {}

/// A result with an [`IntlError`].
pub type Result<T> = core::result::Result<T, IntlError>;

impl IntlError {
    /// The error's code: `syntax-error`, a data model code, `catalogue`, `locale` or `data`.
    pub fn code(&self) -> &str {
        match self {
            Self::Syntax { .. } => "syntax-error",
            Self::DataModel { code, .. } => code,
            Self::Catalogue { .. } => "catalogue",
            Self::Locale { .. } => "locale",
            Self::Data { .. } => "data",
        }
    }

    pub(crate) fn syntax(src: &str, e: &SyntaxError) -> Self {
        let before: String = src.chars().take(e.offset).collect();
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
        Self::Syntax {
            message: format!("expected {}", e.expected),
            line,
            column,
        }
    }

    pub(crate) fn data_model(e: DataModelError) -> Self {
        Self::DataModel {
            code: e.code().to_owned(),
            message: e.to_string(),
        }
    }
}

impl From<torso_format::FormatError> for IntlError {
    fn from(e: torso_format::FormatError) -> Self {
        match e {
            torso_format::FormatError::Range(message) => Self::Locale { message },
            other => Self::Data {
                message: other.to_string(),
            },
        }
    }
}
