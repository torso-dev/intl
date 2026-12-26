use core::fmt;

/// Why a formatter couldn't be built or a value couldn't be formatted.
///
/// The variants line up with the exceptions `Intl` throws, so the bindings can rethrow them as the
/// same JavaScript error type: `Range` becomes `RangeError`, `Type` becomes `TypeError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatError {
    /// An option or value is out of range, e.g. an unknown currency code or `maximumFractionDigits: 200`.
    Range(String),
    /// An option or value has the wrong type, e.g. a currency style without a currency.
    Type(String),
    /// A message doesn't parse (`MessageFormat`); becomes a JavaScript `SyntaxError`.
    Syntax(String),
    /// The data pack is missing something the formatter needs, or is corrupt.
    Data(String),
    /// No data pack has been loaded yet.
    NotLoaded,
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Range(m) => write!(f, "RangeError: {m}"),
            Self::Type(m) => write!(f, "TypeError: {m}"),
            Self::Syntax(m) => write!(f, "SyntaxError: {m}"),
            Self::Data(m) => write!(f, "DataError: {m}"),
            Self::NotLoaded => f.write_str("DataError: no Torso Format data pack is loaded"),
        }
    }
}

impl std::error::Error for FormatError {}

/// Starts the message of a [`FormatError::Data`] for data the pack doesn't have at all, which
/// [`FormatError::in_component`] rewrites to name the component to add.
const MISSING_MARKER: &str = "The data pack is missing data a formatter needs: ";

impl From<icu_provider::DataError> for FormatError {
    fn from(e: icu_provider::DataError) -> Self {
        if e.kind == icu_provider::DataErrorKind::MarkerNotFound {
            // The marker is named in debug builds only; release builds carry its hash.
            return Self::Data(format!("{MISSING_MARKER}{e}"));
        }
        Self::Data(e.to_string())
    }
}

impl FormatError {
    /// Names the data-pack component a formatter needs when the pack was built without it, so the
    /// message says how to fix it rather than which internal marker is missing.
    #[must_use]
    pub(crate) fn in_component(self, component: &str) -> Self {
        match self {
            Self::Data(m) if m.starts_with(MISSING_MARKER) => Self::missing_component(component),
            other => other,
        }
    }

    /// The error for a pack built without `component`.
    pub(crate) fn missing_component(component: &str) -> Self {
        Self::Data(format!(
            "The data pack was built without the `{component}` component. Rebuild it with \
             `torso-format-datagen --components …,{component}`, or use the full pack."
        ))
    }
}

/// `map_err` adapter tagging data errors with a data-pack component (`torso-format-datagen
/// --components`).
pub(crate) fn in_component<E: Into<FormatError>>(component: &str) -> impl Fn(E) -> FormatError {
    move |e| e.into().in_component(component)
}

pub type Result<T, E = FormatError> = core::result::Result<T, E>;

pub(crate) fn range(msg: impl Into<String>) -> FormatError {
    FormatError::Range(msg.into())
}

pub(crate) fn type_error(msg: impl Into<String>) -> FormatError {
    FormatError::Type(msg.into())
}

#[cfg(test)]
mod tests {
    use super::FormatError;
    use icu_provider::prelude::*;

    #[test]
    fn missing_markers_name_their_component() {
        let marker = icu_list::provider::ListAndV1::INFO;
        let missing = DataErrorKind::MarkerNotFound.with_marker(marker);
        let FormatError::Data(m) = FormatError::from(missing).in_component("lists") else {
            panic!("not a data error");
        };
        assert!(m.contains("without the `lists` component"), "{m}");
        assert!(m.contains("--components …,lists"), "{m}");
        // Other data errors keep their message.
        let other = DataErrorKind::IdentifierNotFound.with_marker(marker);
        let FormatError::Data(m) = FormatError::from(other).in_component("lists") else {
            panic!("not a data error");
        };
        assert!(!m.contains("component"), "{m}");
    }
}
