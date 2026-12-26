//! Resolved values: what an expression evaluates to before it's formatted or selected on.

use std::collections::BTreeMap;

use torso_format::Decimal;

/// A direction, as the spec's bidi strategy uses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Ltr,
    Rtl,
    /// Not known: isolated with FSI, which takes the direction of the first strong character.
    Auto,
}

impl Dir {
    /// `ltr`, `rtl` or `auto`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ltr => "ltr",
            Self::Rtl => "rtl",
            Self::Auto => "auto",
        }
    }
}

/// An option's resolved value, and whether it was written as a literal (some options, such as
/// `select`, must be).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OptValue {
    pub text: String,
    /// The number behind it, when it came from a numeric value (`minimumFractionDigits=$n`).
    pub number: Option<Decimal>,
    pub literal: bool,
}

pub(crate) type Options = BTreeMap<String, OptValue>;

/// A number as functions see it: exact for every finite value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Num {
    Exact(Decimal),
    /// `NaN` and the infinities, which no literal can spell.
    NonFinite(f64),
}

impl Num {
    pub(crate) fn from_f64(v: f64) -> Self {
        if v.is_finite() {
            // `{}` prints the shortest digits that round-trip, without an exponent.
            Decimal::parse(&format!("{v}")).map_or(Self::NonFinite(f64::NAN), Self::Exact)
        } else {
            Self::NonFinite(v)
        }
    }

    pub(crate) fn input(&self) -> torso_format::NumberInput {
        match self {
            Self::Exact(d) => torso_format::NumberInput::Decimal(d.to_literal()),
            Self::NonFinite(f) => torso_format::NumberInput::Float(*f),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NumberKind {
    Number,
    Integer,
    Percent,
    Currency,
    Unit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DateKind {
    Date,
    Time,
    DateTime,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Kind {
    /// Unannotated text: a literal, or a string argument.
    Text(String),
    /// `:string`, which selects by exact (NFC) match.
    String(String),
    Number {
        kind: NumberKind,
        value: Num,
        /// Whether selection is allowed, and how (`plural`, `ordinal`, `exact`); `None` when the
        /// `select` option was set from a variable or inherited, so the value can't select.
        select: Option<&'static str>,
    },
    Date {
        kind: DateKind,
        /// Epoch milliseconds.
        ms: f64,
        /// No offset was given (`2006-01-02T15:04:06`): a wall-clock time, shown as written.
        floating: bool,
    },
}

/// A resolved value with its options and bidi metadata.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Resolved {
    pub kind: Kind,
    pub options: Options,
    /// `u:dir`, when set to something other than `inherit`.
    pub dir: Option<Dir>,
    pub id: Option<String>,
}

/// What an expression or variable evaluates to.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Rv {
    Value(Resolved),
    /// Failed to resolve; formats as `{source}`.
    Fallback(String),
}
