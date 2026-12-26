//! `Intl.NumberFormat`.
//!
//! Option resolution follows ECMA-402 (`SetNumberFormatDigitOptions` and friends) so defaults and
//! `RangeError`s match the built-in. Rounding is done here, on exact decimals, before anything is
//! formatted; ICU4X's formatters then only lay the already-rounded number out.
//!
//! A formatted number is assembled from three layers, as in ICU's number pipeline (and its range
//! formatter): the *inner* notation (`E3`), the *middle* pattern affixes (sign, currency symbol,
//! percent sign, compact suffix) and the *outer* unit or currency name. ICU4X's percent, currency
//! and compact formatters lay a stand-in number out; its digits are swapped for ones rendered by
//! this formatter's own decimal formatter (with the requested grouping), keeping their
//! separators. Units, compact currency patterns and scientific symbols come from Torso Format's
//! own CLDR markers (`provider::number`).

use core::str::FromStr;
use std::sync::OnceLock;

use fixed_decimal::{
    CompactDecimal, Decimal, FloatPrecision, RoundingIncrement, Sign, SignDisplay,
    SignedRoundingMode, UnsignedRoundingMode,
};
use icu_decimal::options::{DecimalFormatterOptions, GroupingStrategy};
use icu_decimal::{CompactDecimalFormatter, DecimalFormatter, DecimalFormatterPreferences};
use icu_experimental::dimension::currency::CurrencyType;
use icu_experimental::dimension::currency::formatter::CurrencyFormatter;
use icu_experimental::dimension::currency::options::{CurrencyFormatterOptions, CurrencyUsage};
use icu_experimental::dimension::percent::formatter::PercentFormatter;
use icu_experimental::dimension::provider::currency::extended::CurrencyExtendedDataV1;
use icu_experimental::dimension::provider::currency::fractions::CurrencyFractionsV1;
use icu_locale::Locale;
use icu_locale::extensions::unicode::key;
use icu_plurals::{
    PluralCategory, PluralOperands, PluralRules, PluralRulesPreferences, PluralRulesWithRanges,
};
use icu_provider::buf::{AsDeserializingBufferProvider, DeserializingBufferProvider};
use icu_provider::prelude::*;
use writeable::Writeable;

use crate::data;
use crate::error::{FormatError, Result, range, type_error};
use crate::locale as loc;
use crate::parts::{self, FormatPart};
use crate::provider::number::{
    CurrencyCompact, PER_UNIT_PATTERN, SANCTIONED_UNITS, TorsoCurrencyCompactV1, TorsoNumberMiscV1,
    TorsoUnitPatternsV1, UnitPatterns, split_per,
};

/// The options bag of `new Intl.NumberFormat(locales, options)`. Unset fields take ECMA-402's
/// defaults. String-valued options take the same strings as `Intl`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct NumberFormatOptions {
    pub numbering_system: Option<String>,
    pub style: Option<String>,
    pub currency: Option<String>,
    pub currency_display: Option<String>,
    pub currency_sign: Option<String>,
    pub unit: Option<String>,
    pub unit_display: Option<String>,
    pub notation: Option<String>,
    pub compact_display: Option<String>,
    /// `"always"`, `"auto"`, `"min2"`, `"true"` or `"false"` (booleans arrive as strings).
    pub use_grouping: Option<String>,
    pub sign_display: Option<String>,
    pub minimum_integer_digits: Option<u32>,
    pub minimum_fraction_digits: Option<u32>,
    pub maximum_fraction_digits: Option<u32>,
    pub minimum_significant_digits: Option<u32>,
    pub maximum_significant_digits: Option<u32>,
    pub rounding_mode: Option<String>,
    pub rounding_priority: Option<String>,
    pub rounding_increment: Option<u32>,
    pub trailing_zero_display: Option<String>,
}

/// `resolvedOptions()`. Fields that don't apply to the style are `None`, as they're absent in `Intl`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedNumberFormatOptions {
    pub locale: String,
    pub numbering_system: String,
    pub style: String,
    pub currency: Option<String>,
    pub currency_display: Option<String>,
    pub currency_sign: Option<String>,
    pub unit: Option<String>,
    pub unit_display: Option<String>,
    pub notation: String,
    pub compact_display: Option<String>,
    /// `"always"`, `"auto"`, `"min2"` or `"false"`.
    pub use_grouping: String,
    pub sign_display: String,
    pub minimum_integer_digits: u32,
    pub minimum_fraction_digits: Option<u32>,
    pub maximum_fraction_digits: Option<u32>,
    pub minimum_significant_digits: Option<u32>,
    pub maximum_significant_digits: Option<u32>,
    pub rounding_mode: String,
    pub rounding_priority: String,
    pub rounding_increment: u32,
    pub trailing_zero_display: String,
}

/// A number to format. `Decimal` takes a decimal string (`"1234.50"`, `"-1e21"`) so values such as
/// money and bigints are formatted exactly, never through a float.
#[derive(Debug, Clone, PartialEq)]
pub enum NumberInput {
    Float(f64),
    Decimal(String),
}

impl From<f64> for NumberInput {
    fn from(v: f64) -> Self {
        Self::Float(v)
    }
}

impl From<&str> for NumberInput {
    fn from(v: &str) -> Self {
        Self::Decimal(v.to_owned())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Decimal,
    Percent,
    Currency,
    Unit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Notation {
    Standard,
    Scientific,
    Engineering,
    Compact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RoundingType {
    Fraction,
    Significant,
    More,
    Less,
}

#[derive(Debug, Clone, Copy)]
struct Digits {
    min_int: i16,
    min_frac: i16,
    max_frac: i16,
    min_sig: i16,
    max_sig: i16,
    kind: RoundingType,
    mode: SignedRoundingMode,
    strip_if_integer: bool,
    /// `roundingIncrement` other than 1, as a shift of the rounding position and the increment
    /// at that position (`50` → one place up, multiples of 5).
    increment: Option<(i16, RoundingIncrement)>,
}

/// How the formatted number is laid out around the digits (the middle and outer layers).
enum Layout {
    Decimal,
    Percent(Box<PercentFormatter<DecimalFormatter>>),
    /// `name` is `currencyDisplay: "name"`, whose plural-dependent name is an outer layer.
    Currency(Box<CurrencyFormatter<DecimalFormatter>>, bool),
    Unit(Box<UnitLayout>),
}

impl core::fmt::Debug for Layout {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::Decimal => "Decimal",
            Self::Percent(_) => "Percent",
            Self::Currency(..) => "Currency",
            Self::Unit(_) => "Unit",
        })
    }
}

/// A unit's patterns (`{0} km`) by plural category, already composed for `X-per-Y` units.
#[derive(Debug)]
struct UnitLayout {
    patterns: [String; 6],
}

/// CLDR's compact currency patterns (`¤0K`) and the currency text they place.
#[derive(Debug)]
struct CompactCurrency {
    patterns: DataPayload<TorsoCurrencyCompactV1>,
    symbol: String,
}

/// Separators and signs as this formatter writes them, learned by formatting probe values, so
/// `formatToParts` can split any layout's output without depending on its internals.
#[derive(Debug, Clone)]
struct Symbols {
    digits: [char; 10],
    group: String,
    decimal: String,
    minus: String,
    plus: String,
}

/// CLDR grouping sizes, applied here rather than by ICU4X so `useGrouping: "always"` keeps its
/// ECMA-402 meaning (ICU4X treats it as `"auto"`).
#[derive(Debug, Clone, Copy)]
struct Grouping {
    primary: i16,
    secondary: i16,
    /// Minimum digits before the first separator, after applying the strategy.
    min: i16,
}

impl Grouping {
    fn separator_after(self, upper: usize, magnitude: usize) -> bool {
        let (primary, secondary, min) = (
            to_usize(self.primary),
            to_usize(self.secondary),
            to_usize(self.min),
        );
        if primary == 0 || secondary == 0 || min == 0 || magnitude < primary {
            return false;
        }
        if upper + 1 < primary + min {
            return false;
        }
        (magnitude - primary).is_multiple_of(secondary)
    }
}

impl Symbols {
    fn is_digit(&self, c: char) -> bool {
        self.digits.contains(&c)
    }
}

/// CLDR symbols ICU4X's decimal data leaves out.
#[derive(Debug, Clone)]
struct Misc {
    exponential: String,
    approximately: String,
    range: String,
    /// CLDR's currency name patterns by plural category (`{0} {1}`), empty where it has none.
    currency_patterns: [String; 6],
    /// ICU4X's percent data only has `latn` symbols: its percent, minus and plus signs, and the
    /// numbering system's (`ar-EG` writes `؜-٥٠٪؜`), where they differ.
    percent_fix: Vec<(String, String)>,
}

/// One formatted number, split into the layers a range collapses: `outer_pre`, `middle_pre`,
/// `core` (the digits), `inner` (the exponent), `middle_post`, `outer_post`. `b` holds where
/// each layer after the first starts.
#[derive(Debug, Clone)]
struct Laid {
    parts: Vec<FormatPart>,
    b: [usize; 5],
    /// The rounded significand (with its sign) and exponent; `None` for NaN and infinity.
    value: Option<(Decimal, i16)>,
    /// NaN or infinity: the part type, its text and whether it's negative.
    special: Option<(&'static str, &'static str, bool)>,
    category: PluralCategory,
}

impl Laid {
    fn region(&self, i: usize) -> &[FormatPart] {
        let start = if i == 0 { 0 } else { self.b[i - 1] };
        let end = self.b.get(i).copied().unwrap_or(self.parts.len());
        &self.parts[start..end]
    }
}

/// A compiled `Intl.NumberFormat`. Cheap to share: formatting takes `&self`.
#[derive(Debug)]
pub struct NumberFormat {
    resolved: ResolvedNumberFormatOptions,
    style: Style,
    notation: Notation,
    digits: Digits,
    sign_display: SignDisplay,
    /// Renders digits with no grouping; `grouping` adds the separators.
    decimal: DecimalFormatter,
    grouping: Grouping,
    layout: Layout,
    compact: Option<Box<CompactDecimalFormatter>>,
    compact_currency: Option<Box<CompactCurrency>>,
    /// `currencyDisplay: "name"`: the currency's plural display names.
    currency_names: Option<DataPayload<CurrencyExtendedDataV1>>,
    /// Cardinal rules with CLDR plural ranges, for units, currency names and compact patterns.
    plurals: PluralRulesWithRanges<PluralRules>,
    misc: Misc,
    /// This formatter's own separators; the layout's when it uses different ones (some currencies).
    symbols: Symbols,
    layout_symbols: Symbols,
    /// `format`'s fast path: the text around the digits, per sign and plural category (see
    /// [`Frame`]), worked out the first time each is needed.
    frames: Box<[OnceLock<Option<Frame>>; 18]>,
}

/// What a number has around its digits (signs, currency, unit, percent) for one sign and plural
/// category, outside any compact affix or exponent its notation adds. It doesn't depend on the digits, so it's laid out once and reused;
/// `None` when the pattern spells the number out ("يومان"), which takes the full path.
#[derive(Debug)]
struct Frame {
    pre: String,
    post: String,
}

fn pick<'a>(
    name: &str,
    value: Option<&'a str>,
    allowed: &[&'a str],
    default: &'a str,
) -> Result<&'a str> {
    match value {
        None => Ok(default),
        Some(v) => allowed.iter().find(|a| **a == v).copied().ok_or_else(|| {
            range(format!(
                "Value {v} out of range for Intl.NumberFormat options property {name}"
            ))
        }),
    }
}

fn digit_option(name: &str, value: Option<u32>, min: u32, max: u32) -> Result<Option<u32>> {
    match value {
        Some(v) if v < min || v > max => Err(range(format!("{name} value is out of range."))),
        v => Ok(v),
    }
}

/// `roundingIncrement` values ECMA-402 allows, as (shift, increment at the shifted position).
const SANCTIONED_INCREMENTS: [(u32, i16, RoundingIncrement); 15] = {
    use RoundingIncrement::MultiplesOf25 as M25;
    use RoundingIncrement::{MultiplesOf1 as M1, MultiplesOf2 as M2, MultiplesOf5 as M5};
    [
        (1, 0, M1),
        (2, 0, M2),
        (5, 0, M5),
        (10, 1, M1),
        (20, 1, M2),
        (25, 0, M25),
        (50, 1, M5),
        (100, 2, M1),
        (200, 2, M2),
        (250, 1, M25),
        (500, 2, M5),
        (1000, 3, M1),
        (2000, 3, M2),
        (2500, 2, M25),
        (5000, 3, M5),
    ]
};

/// ECMA-402's `IsWellFormedUnitIdentifier`: a sanctioned unit, or `X-per-Y` of two.
fn is_well_formed_unit(unit: &str) -> bool {
    SANCTIONED_UNITS.iter().any(|(u, _)| *u == unit) || split_per(unit).is_some()
}

/// Every simple unit `style: "unit"` accepts (`Intl.supportedValuesOf("unit")`); any `X-per-Y`
/// of two of them works too.
pub fn supported_units() -> Vec<String> {
    SANCTIONED_UNITS
        .iter()
        .map(|(u, _)| (*u).to_owned())
        .collect()
}

/// CLDR plural operands of a significand and its notation's exponent: a positive exponent is
/// CLDR's `c` operand (`1.2c6`, French "many"), as ICU reads compact numbers.
pub(crate) fn plural_operands(significand: &Decimal, exponent: i16) -> PluralOperands {
    match u8::try_from(exponent) {
        Ok(e) if e > 0 => {
            let mut abs = significand.clone();
            abs.sign = Sign::None;
            PluralOperands::from(&CompactDecimal::from_significand_and_exponent(abs, e))
        }
        _ => PluralOperands::from(significand),
    }
}

fn rounding_mode(name: &str) -> SignedRoundingMode {
    use SignedRoundingMode as S;
    use UnsignedRoundingMode as U;
    match name {
        "ceil" => S::Ceil,
        "floor" => S::Floor,
        "expand" => S::Unsigned(U::Expand),
        "trunc" => S::Unsigned(U::Trunc),
        "halfCeil" => S::HalfCeil,
        "halfFloor" => S::HalfFloor,
        "halfTrunc" => S::Unsigned(U::HalfTrunc),
        "halfEven" => S::Unsigned(U::HalfEven),
        _ => S::Unsigned(U::HalfExpand),
    }
}

/// ISO 4217 minor units (`JPY` → 0, `BHD` → 3), the default fraction digits for currency style.
fn currency_digits(code: &str) -> Result<u8> {
    let provider = data::provider()?;
    let currency = CurrencyType::try_from_str(&code.to_ascii_lowercase())
        .map_err(|_| range(format!("Invalid currency code : {code}")))?;
    let response: DataResponse<CurrencyFractionsV1> =
        provider.as_deserializing().load(DataRequest {
            id: DataIdentifierBorrowed::for_locale(&DataLocale::from(&Locale::UNKNOWN)),
            ..Default::default()
        })?;
    Ok(response.payload.get().resolve(currency).digits)
}

/// Loads one of Torso Format's markers with a marker attribute, `None` if the pack has none.
fn load_attr<M: DataMarker>(locale: &Locale, attr: &str) -> Result<Option<DataPayload<M>>>
where
    for<'a> DeserializingBufferProvider<'a, data::Provider>: DataProvider<M>,
{
    let Ok(attrs) = DataMarkerAttributes::try_from_str(attr) else {
        return Ok(None);
    };
    let data_locale = DataLocale::from(locale);
    let mut req = DataRequest {
        id: DataIdentifierBorrowed::for_marker_attributes_and_locale(attrs, &data_locale),
        ..Default::default()
    };
    // A missing attribute is expected (a compound unit, a numbering system without its own
    // data), and so is a missing marker in a pack built before it existed.
    req.metadata.silent = true;
    match data::provider()?.as_deserializing().load(req) {
        Ok(r) => Ok(Some(r.payload)),
        Err(e)
            if matches!(
                e.kind,
                DataErrorKind::IdentifierNotFound | DataErrorKind::MarkerNotFound
            ) =>
        {
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

/// Loads a marker keyed by numbering system, falling back to `latn` as ICU does. `None` when
/// the pack predates the marker.
fn load_for_numbering_system<M: DataMarker>(
    locale: &Locale,
    nu: &str,
) -> Result<Option<DataPayload<M>>>
where
    for<'a> DeserializingBufferProvider<'a, data::Provider>: DataProvider<M>,
{
    if let Some(p) = load_attr::<M>(locale, nu)? {
        return Ok(Some(p));
    }
    load_attr::<M>(locale, "latn")
}

fn category_index(c: PluralCategory) -> usize {
    match c {
        PluralCategory::Zero => 0,
        PluralCategory::One => 1,
        PluralCategory::Two => 2,
        PluralCategory::Few => 3,
        PluralCategory::Many => 4,
        PluralCategory::Other => 5,
    }
}

impl NumberFormat {
    /// `new Intl.NumberFormat(locales, options)`.
    // One function, step for step with ECMA-402's `InitializeNumberFormat`, named as in the spec.
    #[allow(clippy::too_many_lines, clippy::similar_names)]
    pub fn new(locales: &[String], options: &NumberFormatOptions) -> Result<Self> {
        data::require("numbers")?;
        let o = options;
        let mut locale = loc::resolve(locales, &[key!("nu")])?;
        if let Some(nu) = o.numbering_system.as_deref() {
            loc::set_keyword(&mut locale, key!("nu"), Some(nu))?;
        }

        let style = match pick(
            "style",
            o.style.as_deref(),
            &["decimal", "percent", "currency", "unit"],
            "decimal",
        )? {
            "percent" => Style::Percent,
            "currency" => Style::Currency,
            "unit" => Style::Unit,
            _ => Style::Decimal,
        };
        let currency = match (&o.currency, style) {
            (None, Style::Currency) => {
                return Err(type_error("Currency code is required with currency style."));
            }
            (Some(c), _) => {
                if c.len() != 3 || !c.bytes().all(|b| b.is_ascii_alphabetic()) {
                    return Err(range(format!("Invalid currency code : {c}")));
                }
                Some(c.to_ascii_uppercase())
            }
            (None, _) => None,
        };
        let currency_display = pick(
            "currencyDisplay",
            o.currency_display.as_deref(),
            &["code", "symbol", "narrowSymbol", "name"],
            "symbol",
        )?;
        let currency_sign = pick(
            "currencySign",
            o.currency_sign.as_deref(),
            &["standard", "accounting"],
            "standard",
        )?;
        let unit = match (&o.unit, style) {
            (None, Style::Unit) => return Err(type_error("Unit is required with unit style.")),
            (Some(u), _) => {
                if !is_well_formed_unit(u) {
                    return Err(range(format!(
                        "Invalid unit argument for Intl.NumberFormat() '{u}'"
                    )));
                }
                Some(u.clone())
            }
            (None, _) => None,
        };
        let unit_display = pick(
            "unitDisplay",
            o.unit_display.as_deref(),
            &["short", "narrow", "long"],
            "short",
        )?;
        let notation_name = pick(
            "notation",
            o.notation.as_deref(),
            &["standard", "scientific", "engineering", "compact"],
            "standard",
        )?;
        let notation = match notation_name {
            "scientific" => Notation::Scientific,
            "engineering" => Notation::Engineering,
            "compact" => Notation::Compact,
            _ => Notation::Standard,
        };
        let compact = notation == Notation::Compact;

        // `SetNumberFormatDigitOptions`.
        let (mnfd_default, mxfd_default) = match style {
            Style::Currency if notation == Notation::Standard => {
                let c = u32::from(currency_digits(currency.as_deref().unwrap_or("XXX"))?);
                (c, c)
            }
            Style::Percent => (0, 0),
            _ => (0, 3),
        };
        let mnid =
            digit_option("minimumIntegerDigits", o.minimum_integer_digits, 1, 21)?.unwrap_or(1);
        let increment = o.rounding_increment.unwrap_or(1);
        let Some(&(_, shift, multiple)) =
            SANCTIONED_INCREMENTS.iter().find(|(i, ..)| *i == increment)
        else {
            return Err(range("roundingIncrement value is out of range."));
        };
        let mode_name = pick(
            "roundingMode",
            o.rounding_mode.as_deref(),
            &[
                "ceil",
                "floor",
                "expand",
                "trunc",
                "halfCeil",
                "halfFloor",
                "halfExpand",
                "halfTrunc",
                "halfEven",
            ],
            "halfExpand",
        )?;
        let priority = pick(
            "roundingPriority",
            o.rounding_priority.as_deref(),
            &["auto", "morePrecision", "lessPrecision"],
            "auto",
        )?;
        let trailing = pick(
            "trailingZeroDisplay",
            o.trailing_zero_display.as_deref(),
            &["auto", "stripIfInteger"],
            "auto",
        )?;
        let mxfd_default = if increment == 1 {
            mxfd_default
        } else {
            mnfd_default
        };

        let mnsd = digit_option(
            "minimumSignificantDigits",
            o.minimum_significant_digits,
            1,
            21,
        )?;
        let mxsd = digit_option(
            "maximumSignificantDigits",
            o.maximum_significant_digits,
            1,
            21,
        )?;
        let mnfd = digit_option("minimumFractionDigits", o.minimum_fraction_digits, 0, 100)?;
        let mxfd = digit_option("maximumFractionDigits", o.maximum_fraction_digits, 0, 100)?;
        let has_sd = mnsd.is_some() || mxsd.is_some();
        let has_fd = mnfd.is_some() || mxfd.is_some();
        let (mut need_sd, mut need_fd) = (true, true);
        if priority == "auto" {
            need_sd = has_sd;
            if need_sd || (!has_fd && compact) {
                need_fd = false;
            }
        }
        let (mut r_mnsd, mut r_mxsd) = (None, None);
        if need_sd {
            let lo = mnsd.unwrap_or(1);
            let hi = mxsd.unwrap_or(21);
            if hi < lo {
                return Err(range("maximumSignificantDigits value is out of range."));
            }
            (r_mnsd, r_mxsd) = (Some(lo), Some(hi));
        }
        let (mut r_mnfd, mut r_mxfd) = (None, None);
        if need_fd {
            let (lo, hi) = match (mnfd, mxfd) {
                (None, None) => (mnfd_default, mxfd_default),
                (None, Some(hi)) => (mnfd_default.min(hi), hi),
                (Some(lo), None) => (lo, mxfd_default.max(lo)),
                (Some(lo), Some(hi)) if lo > hi => {
                    return Err(range("maximumFractionDigits value is out of range."));
                }
                (Some(lo), Some(hi)) => (lo, hi),
            };
            (r_mnfd, r_mxfd) = (Some(lo), Some(hi));
        }
        let (kind, resolved_priority) = if !need_sd && !need_fd {
            (r_mnfd, r_mxfd, r_mnsd, r_mxsd) = (Some(0), Some(0), Some(1), Some(2));
            (RoundingType::More, "morePrecision")
        } else {
            match priority {
                "morePrecision" => (RoundingType::More, "morePrecision"),
                "lessPrecision" => (RoundingType::Less, "lessPrecision"),
                _ if has_sd => (RoundingType::Significant, "auto"),
                _ => (RoundingType::Fraction, "auto"),
            }
        };
        if increment != 1 {
            if kind != RoundingType::Fraction {
                return Err(type_error(
                    "roundingIncrement requires fraction-digit rounding (no significant digits, \
                     no roundingPriority, not compact notation)",
                ));
            }
            if r_mnfd != r_mxfd {
                return Err(range(
                    "maximumFractionDigits value is out of range: roundingIncrement requires \
                     minimumFractionDigits to equal maximumFractionDigits",
                ));
            }
        }
        #[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation)]
        let digits = Digits {
            min_int: mnid as i16,
            min_frac: r_mnfd.unwrap_or(0) as i16,
            max_frac: r_mxfd.unwrap_or(0) as i16,
            min_sig: r_mnsd.unwrap_or(1) as i16,
            max_sig: r_mxsd.unwrap_or(21) as i16,
            kind,
            mode: rounding_mode(mode_name),
            strip_if_integer: trailing == "stripIfInteger",
            increment: (increment != 1).then_some((shift, multiple)),
        };

        let compact_display = pick(
            "compactDisplay",
            o.compact_display.as_deref(),
            &["short", "long"],
            "short",
        )?;
        let grouping_default = if compact { "min2" } else { "auto" };
        let use_grouping = match o.use_grouping.as_deref() {
            None => grouping_default,
            Some("true") => "always",
            Some("false" | "") => "false",
            Some(v) => pick(
                "useGrouping",
                Some(v),
                &["always", "auto", "min2"],
                grouping_default,
            )?,
        };
        let grouping = match use_grouping {
            "always" => GroupingStrategy::Always,
            "min2" => GroupingStrategy::Min2,
            "false" => GroupingStrategy::Never,
            _ => GroupingStrategy::Auto,
        };
        let sign_name = pick(
            "signDisplay",
            o.sign_display.as_deref(),
            &["auto", "never", "always", "exceptZero", "negative"],
            "auto",
        )?;
        let sign_display = match sign_name {
            "never" => SignDisplay::Never,
            "always" => SignDisplay::Always,
            "exceptZero" => SignDisplay::ExceptZero,
            "negative" => SignDisplay::Negative,
            _ => SignDisplay::Auto,
        };

        let provider = data::provider()?;
        let prefs = DecimalFormatterPreferences::from(&locale);
        let mut dopts = DecimalFormatterOptions::default();
        dopts.grouping_strategy = Some(grouping);
        let mut plain = DecimalFormatterOptions::default();
        plain.grouping_strategy = Some(GroupingStrategy::Never);
        let decimal = DecimalFormatter::try_new_with_buffer_provider(provider, prefs, plain)?;
        let group_sizes = grouping_sizes(&locale, grouping)?;
        let numbering_system = decimal_numbering_system(&decimal, &locale);
        // Keep `-u-nu` in the resolved locale only when it was honoured.
        if loc::keyword(&locale, key!("nu")).is_some_and(|nu| nu != numbering_system) {
            loc::set_keyword(&mut locale, key!("nu"), None)?;
        }
        // The layouts below are built for the numbering system in use, explicit or not.
        let format_locale = locale.clone();
        if o.numbering_system.is_some() && loc::keyword(&locale, key!("nu")).is_some() {
            // An explicit option wins and isn't reflected in the locale, as in Intl.
            loc::set_keyword(&mut locale, key!("nu"), None)?;
        }

        let compact_formatter = if compact {
            let mut copts = icu_decimal::options::CompactDecimalFormatterOptions::default();
            copts.grouping_strategy = Some(grouping);
            Some(Box::new(if compact_display == "long" {
                CompactDecimalFormatter::try_new_long_with_buffer_provider(
                    provider,
                    (&locale).into(),
                    copts,
                )?
            } else {
                CompactDecimalFormatter::try_new_short_with_buffer_provider(
                    provider,
                    (&locale).into(),
                    copts,
                )?
            }))
        } else {
            None
        };

        let layout = match style {
            Style::Decimal => Layout::Decimal,
            Style::Percent => {
                let inner = DecimalFormatter::try_new_with_buffer_provider(provider, prefs, dopts)?;
                Layout::Percent(Box::new(PercentFormatter::try_new_with_decimal_formatter_unstable(
                    &provider.as_deserializing(),
                    (&format_locale).into(),
                    inner,
                    icu_experimental::dimension::percent::options::PercentFormatterOptions::default(),
                )?))
            }
            Style::Currency => {
                let code = currency.as_deref().unwrap_or("XXX");
                let ct = CurrencyType::try_from_str(&code.to_ascii_lowercase())
                    .map_err(|_| range(format!("Invalid currency code : {code}")))?;
                let mut copts = CurrencyFormatterOptions::default();
                copts.usage = if currency_sign == "accounting" {
                    CurrencyUsage::Accounting
                } else {
                    CurrencyUsage::Standard
                };
                let prefs = (&format_locale).into();
                let f = match currency_display {
                    "code" => CurrencyFormatter::try_new_code_with_buffer_provider(
                        provider, prefs, ct, copts,
                    )?,
                    "narrowSymbol" => {
                        CurrencyFormatter::try_new_symbol_narrow_with_buffer_provider(
                            provider, prefs, ct, copts,
                        )?
                    }
                    "name" => {
                        CurrencyFormatter::try_new_name_with_buffer_provider(provider, prefs, ct)?
                    }
                    _ => CurrencyFormatter::try_new_symbol_with_buffer_provider(
                        provider, prefs, ct, copts,
                    )?,
                };
                Layout::Currency(Box::new(f), currency_display == "name")
            }
            Style::Unit => {
                let u = unit.as_deref().unwrap_or_default();
                Layout::Unit(Box::new(UnitLayout::new(&format_locale, u, unit_display)?))
            }
        };

        let symbols = probe_symbols(prefs)?;
        let layout_symbols = match &layout {
            Layout::Currency(f, _) => probe_layout_symbols(
                &symbols,
                &f.format_fixed_decimal(&probe_value()).write_to_string(),
            ),
            _ => symbols.clone(),
        };

        // Without CLDR's compact currency patterns (an older pack), the decimal compact pattern
        // goes inside the currency pattern, as ICU4X does.
        let compact_patterns = if compact && matches!(layout, Layout::Currency(_, false)) {
            load_for_numbering_system::<TorsoCurrencyCompactV1>(&locale, &numbering_system)?
        } else {
            None
        };
        let compact_currency = match (&layout, compact_patterns) {
            (Layout::Currency(f, false), Some(patterns)) => {
                let one = Decimal::from(1);
                let text = f.format_fixed_decimal(&one).write_to_string().into_owned();
                let mut parts = Vec::new();
                if let Some((start, end)) = number_span(&text, &layout_symbols) {
                    push_affix(&mut parts, &text[..start], "currency", &layout_symbols);
                    push_affix(&mut parts, &text[end..], "currency", &layout_symbols);
                }
                let symbol: String = parts
                    .iter()
                    .filter(|p| p.kind == "currency")
                    .map(|p| p.value.as_str())
                    .collect();
                Some(Box::new(CompactCurrency { patterns, symbol }))
            }
            _ => None,
        };
        let currency_names = match (&layout, &currency) {
            (Layout::Currency(_, true), Some(code)) => {
                load_attr::<CurrencyExtendedDataV1>(&locale, code)?
            }
            _ => None,
        };
        let misc_data = load_for_numbering_system::<TorsoNumberMiscV1>(&locale, &numbering_system)?;
        let mut percent_fix = Vec::new();
        if style == Style::Percent
            && numbering_system != "latn"
            && let Some(misc_data) = &misc_data
            && let Some(latn) = load_for_numbering_system::<TorsoNumberMiscV1>(&locale, "latn")?
        {
            let icu: DataResponse<
                icu_experimental::dimension::provider::percent::DecimalPercentV1,
            > = provider.as_deserializing().load(DataRequest {
                id: DataIdentifierBorrowed::for_locale(&DataLocale::from(&locale)),
                ..Default::default()
            })?;
            let icu = icu.payload.get();
            for (from, to) in [
                (
                    latn.get().percent_sign.as_ref(),
                    misc_data.get().percent_sign.as_ref(),
                ),
                (icu.minus_sign.as_ref(), symbols.minus.as_str()),
                (icu.plus_sign.as_ref(), symbols.plus.as_str()),
            ] {
                if from != to && !from.is_empty() {
                    percent_fix.push((from.to_owned(), to.to_owned()));
                }
            }
        }
        // CLDR root's symbols if the pack predates the marker.
        let misc = match &misc_data {
            Some(m) => Misc {
                exponential: m.get().exponential.to_string(),
                approximately: m.get().approximately_sign.to_string(),
                range: m.get().range_pattern.to_string(),
                currency_patterns: core::array::from_fn(|i| {
                    m.get()
                        .currency_patterns
                        .get(i)
                        .unwrap_or_default()
                        .to_owned()
                }),
                percent_fix,
            },
            None => Misc {
                exponential: "E".into(),
                approximately: "~".into(),
                range: "{0}–{1}".into(),
                currency_patterns: Default::default(),
                percent_fix,
            },
        };
        let plurals = PluralRulesWithRanges::try_new_cardinal_with_buffer_provider(
            provider,
            PluralRulesPreferences::from(&locale),
        )?;

        let is_currency = style == Style::Currency;
        let is_unit = style == Style::Unit;
        let resolved = ResolvedNumberFormatOptions {
            locale: locale.to_string(),
            numbering_system,
            style: match style {
                Style::Decimal => "decimal",
                Style::Percent => "percent",
                Style::Currency => "currency",
                Style::Unit => "unit",
            }
            .to_owned(),
            currency: currency.filter(|_| is_currency),
            currency_display: is_currency.then(|| currency_display.to_owned()),
            currency_sign: is_currency.then(|| currency_sign.to_owned()),
            unit: unit.filter(|_| is_unit),
            unit_display: is_unit.then(|| unit_display.to_owned()),
            notation: notation_name.to_owned(),
            compact_display: compact.then(|| compact_display.to_owned()),
            use_grouping: use_grouping.to_owned(),
            sign_display: sign_name.to_owned(),
            minimum_integer_digits: mnid,
            minimum_fraction_digits: r_mnfd,
            maximum_fraction_digits: r_mxfd,
            minimum_significant_digits: r_mnsd,
            maximum_significant_digits: r_mxsd,
            rounding_mode: mode_name.to_owned(),
            rounding_priority: resolved_priority.to_owned(),
            rounding_increment: increment,
            trailing_zero_display: trailing.to_owned(),
        };
        Ok(Self {
            resolved,
            style,
            notation,
            digits,
            sign_display,
            decimal,
            grouping: group_sizes,
            layout,
            compact: compact_formatter,
            compact_currency,
            currency_names,
            plurals,
            misc,
            symbols,
            layout_symbols,
            frames: Box::default(),
        })
    }

    pub fn resolved_options(&self) -> &ResolvedNumberFormatOptions {
        &self.resolved
    }

    pub fn format(&self, value: &NumberInput) -> Result<String> {
        if let Some(text) = self.format_fast(value)? {
            return Ok(text);
        }
        Ok(parts::join(&self.laid(value)?.parts))
    }

    /// `format` for a finite number, without laying out parts: the cached [`Frame`] for its sign
    /// and plural category around its digits, with the compact affixes (`K`, ` Mio.`) or the
    /// exponent (`E3`) its notation adds inside the frame. The same text as joining
    /// [`Self::laid`]'s parts (the `fast_format_*` tests hold it to that); `None` for anything
    /// else (NaN and infinities, a pattern that spells the number out), which takes the full path.
    fn format_fast(&self, value: &NumberInput) -> Result<Option<String>> {
        if matches!(value, NumberInput::Float(f) if !f.is_finite()) {
            return Ok(None);
        }
        let mut d = to_decimal(value)?;
        if self.style == Style::Percent {
            d.multiply_pow10(2);
        }
        let (mut significand, exponent) = self.scale(&d);
        significand.apply_sign_display(self.sign_display);
        let symbols = if self.style == Style::Currency {
            &self.layout_symbols
        } else {
            &self.symbols
        };
        let mut abs = significand.clone();
        abs.sign = Sign::None;

        // Compact currency (`1,2 Mio. €`) lays its own pattern out around a sign, with no frame.
        if self.notation == Notation::Compact
            && let Some(cc) = &self.compact_currency
            && let Some((pre, post)) = cc.affix_texts(self, &significand, exponent)
        {
            let mut out = String::with_capacity(pre.len() + post.len() + 24);
            match significand.sign {
                Sign::Negative => out.push_str(&self.symbols.minus),
                Sign::Positive => out.push_str(&self.symbols.plus),
                Sign::None => {}
            }
            out.push_str(&pre);
            if !self.write_digits(&mut out, &abs, symbols) {
                return Ok(None);
            }
            out.push_str(&post);
            return Ok(Some(out));
        }

        let category = match self.layout {
            Layout::Unit(_) | Layout::Currency(..) => self.category(&significand, exponent),
            Layout::Decimal | Layout::Percent(_) => PluralCategory::Other,
        };
        let sign = match significand.sign {
            Sign::None => 0,
            Sign::Negative => 1,
            Sign::Positive => 2,
        };
        let frame = self.frames[sign * 6 + category_index(category)]
            .get_or_init(|| self.frame(&significand, category));
        let Some(frame) = frame else {
            return Ok(None);
        };

        // What the notation adds inside the frame: compact affixes around the digits, or the
        // exponent after them.
        let mut compact = None;
        let mut exponent_text = String::new();
        match self.notation {
            Notation::Standard => {}
            Notation::Scientific | Notation::Engineering => {
                exponent_text.push_str(&self.misc.exponential);
                if exponent < 0 {
                    exponent_text.push_str(&self.symbols.minus);
                }
                let digits = Decimal::from(exponent.unsigned_abs());
                exponent_text.push_str(&self.decimal.format(&digits).write_to_string());
            }
            Notation::Compact => {
                if self.compact_currency.is_none()
                    && let Some(f) = &self.compact
                    && let Ok(e) = u8::try_from(exponent)
                    && let Ok(w) = f.format_with_exponent(&abs, e)
                {
                    let text = w.write_to_string().into_owned();
                    // A pattern that spells the number out ("mille") takes the full path.
                    let Some((start, end)) = number_span(&text, &self.symbols) else {
                        return Ok(None);
                    };
                    compact = Some((text, start, end));
                }
            }
        }
        let (compact_pre, compact_post) = match &compact {
            Some((text, start, end)) => (&text[..*start], &text[*end..]),
            None => ("", ""),
        };

        let mut out = String::with_capacity(
            frame.pre.len() + frame.post.len() + compact_pre.len() + compact_post.len() + 32,
        );
        out.push_str(&frame.pre);
        out.push_str(compact_pre);
        if !self.write_digits(&mut out, &abs, symbols) {
            return Ok(None);
        }
        out.push_str(&exponent_text);
        out.push_str(compact_post);
        out.push_str(&frame.post);
        Ok(Some(out))
    }

    /// Lays `signed` out with a marker for its digits and keeps the text either side: the
    /// [`Frame`] of every number with its sign and plural category.
    fn frame(&self, signed: &Decimal, category: PluralCategory) -> Option<Frame> {
        const MARK: &str = "\u{0}";
        let core = vec![FormatPart::new("integer", MARK)];
        let laid = self.assemble_outer(signed, category, core, LaidInner::default());
        let at = laid.parts.iter().position(|p| p.value == MARK)?;
        Some(Frame {
            pre: parts::join(&laid.parts[..at]),
            post: parts::join(&laid.parts[at + 1..]),
        })
    }

    /// Appends the digits of `abs` as joining [`Self::digit_parts`] would: the integer grouped
    /// here, and the layout's decimal separator. False when the formatter writes something this
    /// doesn't expect, for the full path to handle.
    fn write_digits(&self, out: &mut String, abs: &Decimal, symbols: &Symbols) -> bool {
        let formatted = self.decimal.format(abs);
        let text = formatted.write_to_string();
        let int_end = text
            .char_indices()
            .find(|(_, c)| !self.symbols.is_digit(*c))
            .map_or(text.len(), |(i, _)| i);
        let (int, rest) = text.split_at(int_end);
        let fraction = if rest.is_empty() {
            None
        } else {
            match rest.strip_prefix(self.symbols.decimal.as_str()) {
                Some(f) if !f.is_empty() && f.chars().all(|c| self.symbols.is_digit(c)) => Some(f),
                _ => return false,
            }
        };
        let count = int.chars().count();
        if let Some(upper) = count.checked_sub(1) {
            for (i, c) in int.chars().enumerate() {
                out.push(c);
                let magnitude = upper - i;
                if magnitude > 0 && self.grouping.separator_after(upper, magnitude) {
                    out.push_str(&symbols.group);
                }
            }
        }
        if let Some(f) = fraction {
            out.push_str(&symbols.decimal);
            out.push_str(f);
        }
        true
    }

    /// Formats many values with one formatter, for table columns (`formatMany`).
    pub fn format_many(&self, values: &[NumberInput]) -> Result<Vec<String>> {
        values.iter().map(|v| self.format(v)).collect()
    }

    pub fn format_to_parts(&self, value: &NumberInput) -> Result<Vec<FormatPart>> {
        Ok(merge_literals(self.laid(value)?.parts))
    }

    /// `formatRange(start, end)`.
    pub fn format_range(&self, start: &NumberInput, end: &NumberInput) -> Result<String> {
        Ok(parts::join(&self.format_range_to_parts(start, end)?))
    }

    /// `formatRangeToParts(start, end)`: ECMA-402's `PartitionNumberRangePattern`, with each part's
    /// `source` set to `"startRange"`, `"endRange"` or `"shared"`.
    pub fn format_range_to_parts(
        &self,
        start: &NumberInput,
        end: &NumberInput,
    ) -> Result<Vec<FormatPart>> {
        let is_nan = |v: &NumberInput| matches!(v, NumberInput::Float(f) if f.is_nan());
        if is_nan(start) {
            return Err(range("Invalid start : NaN"));
        }
        if is_nan(end) {
            return Err(range("Invalid end : NaN"));
        }
        let x = self.laid(start)?;
        let y = self.laid(end)?;
        if parts::join(&x.parts) == parts::join(&y.parts) {
            return Ok(merge_literals(self.approximately(&x)));
        }
        Ok(merge_literals(self.collapse_range(&x, &y)))
    }

    /// The value after this formatter's rounding, as `Intl.PluralRules` and
    /// `Intl.RelativeTimeFormat` need it.
    pub(crate) fn rounded(&self, value: &NumberInput) -> Result<Decimal> {
        let mut d = to_decimal(value)?;
        if self.style == Style::Percent {
            d.multiply_pow10(2);
        }
        Ok(self.round(&d))
    }

    /// The number laid out in layers: rounded and scaled per notation (ECMA-402's
    /// `PartitionNumberPattern`).
    fn laid(&self, value: &NumberInput) -> Result<Laid> {
        match value {
            NumberInput::Float(f) if f.is_nan() => {
                return Ok(self.lay_out_special(("nan", "NaN", false), PluralCategory::Other));
            }
            NumberInput::Float(f) if f.is_infinite() => {
                return Ok(self.lay_out_special(("infinity", "∞", *f < 0.0), PluralCategory::Other));
            }
            _ => {}
        }
        let mut d = to_decimal(value)?;
        if self.style == Style::Percent {
            d.multiply_pow10(2);
        }
        let (mut significand, exponent) = self.scale(&d);
        significand.apply_sign_display(self.sign_display);
        Ok(self.lay_out(&significand, exponent, None))
    }

    /// Rounds as ECMA-402's `FormatNumericToString`: fraction digits (with `roundingIncrement`),
    /// significant digits, or the more/less precise of the two.
    fn round(&self, d: &Decimal) -> Decimal {
        let g = &self.digits;
        let by_fraction = || {
            let mut x = d.clone();
            match g.increment {
                Some((shift, multiple)) => x.round_with_mode_and_increment(
                    shift.saturating_sub(g.max_frac),
                    g.mode,
                    multiple,
                ),
                None => x.round_with_mode(-g.max_frac, g.mode),
            }
            x.trim_end();
            x.pad_end(-g.min_frac);
            (x, -g.max_frac)
        };
        let by_significant = || {
            let e = magnitude(d);
            let position = e.saturating_sub(g.max_sig).saturating_add(1);
            let mut x = d.clone();
            x.round_with_mode(position, g.mode);
            x.trim_end();
            let e2 = magnitude(&x);
            x.pad_end(e2.saturating_sub(g.min_sig).saturating_add(1).min(0));
            (x, position)
        };
        let mut x = match g.kind {
            RoundingType::Fraction => by_fraction().0,
            RoundingType::Significant => by_significant().0,
            RoundingType::More | RoundingType::Less => {
                let (s, s_mag) = by_significant();
                let (f, f_mag) = by_fraction();
                let pick_significant = if g.kind == RoundingType::More {
                    s_mag <= f_mag
                } else {
                    s_mag > f_mag
                };
                if pick_significant { s } else { f }
            }
        };
        if g.strip_if_integer && x.absolute.nonzero_magnitude_end() >= 0 {
            x.trim_end();
        }
        x.pad_start(g.min_int);
        x
    }

    /// ECMA-402's `ComputeExponentForMagnitude`.
    fn exponent_for_magnitude(&self, magnitude: i16) -> i16 {
        match self.notation {
            Notation::Standard => 0,
            Notation::Scientific => magnitude,
            Notation::Engineering => magnitude.div_euclid(3).saturating_mul(3),
            Notation::Compact => match (&self.compact_currency, &self.compact) {
                (Some(cc), _) => cc.exponent_for_magnitude(magnitude),
                (None, Some(f)) => i16::from(f.compact_exponent_for_magnitude(magnitude)),
                (None, None) => 0,
            },
        }
    }

    /// ECMA-402's `ComputeExponent` and the scaling in `PartitionNumberPattern`: the exponent, and the
    /// significand rounded, moving up a step when rounding carries into the next magnitude
    /// (999,950 → "1M", not "1000K"; 9.9996 → "1E1").
    fn scale(&self, d: &Decimal) -> (Decimal, i16) {
        if self.notation == Notation::Standard || d.absolute.is_zero() {
            return (self.round(d), 0);
        }
        let scaled = |e: i16| {
            let mut x = d.clone();
            x.multiply_pow10(e.saturating_neg());
            self.round(&x)
        };
        let m = magnitude(d);
        let exponent = self.exponent_for_magnitude(m);
        let x = scaled(exponent);
        if x.absolute.is_zero() || magnitude(&x) == m.saturating_sub(exponent) {
            return (x, exponent);
        }
        let exponent = self.exponent_for_magnitude(m.saturating_add(1));
        (scaled(exponent), exponent)
    }

    /// The plural category of a rounded significand and exponent (CLDR's `c`/`e` operand).
    fn category(&self, significand: &Decimal, exponent: i16) -> PluralCategory {
        self.plurals
            .rules()
            .category_for(plural_operands(significand, exponent))
    }

    /// The value as this formatter displays it, for `Intl.PluralRules`: rounded, and in compact
    /// or scientific notation scaled to its significand and exponent (`1.2M` is 1.2 and 6).
    /// `None` for NaN and infinities.
    pub(crate) fn displayed(&self, value: &NumberInput) -> Result<Option<(Decimal, i16)>> {
        if let NumberInput::Float(f) = value
            && !f.is_finite()
        {
            return Ok(None);
        }
        let mut d = to_decimal(value)?;
        if self.style == Style::Percent {
            d.multiply_pow10(2);
        }
        Ok(Some(self.scale(&d)))
    }

    fn lay_out_special(
        &self,
        special: (&'static str, &'static str, bool),
        category: PluralCategory,
    ) -> Laid {
        let (kind, text, negative) = special;
        // Lay a stand-in number out, then put the symbol where its digits were.
        let mut stand_in = Decimal::from(100);
        if negative {
            stand_in.sign = Sign::Negative;
        }
        stand_in.apply_sign_display(if kind == "nan" {
            SignDisplay::Never
        } else {
            self.sign_display
        });
        let core = vec![FormatPart::new(kind, text)];
        let mut laid = self.assemble_outer(&stand_in, category, core, LaidInner::default());
        laid.value = None;
        laid.special = Some(special);
        laid
    }

    /// Lays out a rounded significand (sign display applied) and exponent. `plural` overrides
    /// the plural category of the outer unit or currency name, as a collapsed range needs.
    fn lay_out(
        &self,
        significand: &Decimal,
        exponent: i16,
        plural: Option<PluralCategory>,
    ) -> Laid {
        let mut abs = significand.clone();
        abs.sign = Sign::None;
        let symbols = if self.style == Style::Currency {
            &self.layout_symbols
        } else {
            &self.symbols
        };
        let mut core = self.digit_parts(&abs, symbols);
        // Only units and currencies have plural-dependent text.
        let category = plural.unwrap_or_else(|| match self.layout {
            Layout::Unit(_) | Layout::Currency(..) => self.category(significand, exponent),
            Layout::Decimal | Layout::Percent(_) => PluralCategory::Other,
        });
        let mut inner = LaidInner::default();
        match self.notation {
            Notation::Scientific | Notation::Engineering => {
                inner.exponent = self.exponent_parts(exponent);
            }
            Notation::Compact => {
                if let Some(cc) = &self.compact_currency
                    && let Some((pre, post)) = cc.affixes(self, significand, exponent)
                {
                    let mut middle_pre = Vec::new();
                    self.push_sign(&mut middle_pre, significand.sign, "minusSign", "plusSign");
                    middle_pre.extend(pre);
                    let layers = [Vec::new(), middle_pre, core, Vec::new(), post, Vec::new()];
                    return stack(layers, significand, exponent, category);
                }
                if self.compact_currency.is_none()
                    && let Some(f) = &self.compact
                    && let Ok(e) = u8::try_from(exponent)
                    && let Ok(w) = f.format_with_exponent(&abs, e)
                {
                    let text = w.write_to_string();
                    if let Some((start, end)) = number_span(&text, &self.symbols) {
                        push_affix(&mut inner.pre, &text[..start], "compact", &self.symbols);
                        push_affix(&mut inner.post, &text[end..], "compact", &self.symbols);
                    } else {
                        // Some patterns spell the number out ("mille").
                        push_affix(&mut inner.pre, &text, "compact", &self.symbols);
                        core.clear();
                    }
                }
            }
            Notation::Standard => {}
        }
        let mut laid = self.assemble_outer(significand, category, core, inner);
        laid.value = Some((significand.clone(), exponent));
        laid
    }

    /// Lays a stand-in out with the style's formatter for its affixes, and assembles the layers.
    #[allow(clippy::too_many_lines)]
    fn assemble_outer(
        &self,
        signed: &Decimal,
        category: PluralCategory,
        mut core: Vec<FormatPart>,
        inner: LaidInner,
    ) -> Laid {
        // An explicit plus sign takes the negative pattern's place (CLDR: `€ -5` → `€ +5`), which
        // ICU4X's currency and percent formatters don't do.
        let explicit_plus = signed.sign == Sign::Positive;
        let mut negated;
        let signed = if explicit_plus {
            negated = signed.clone();
            negated.sign = Sign::Negative;
            &negated
        } else {
            signed
        };
        let (text, kind, symbols, outer) = match &self.layout {
            Layout::Decimal => (
                self.decimal.format(signed).write_to_string().into_owned(),
                "literal",
                &self.symbols,
                false,
            ),
            Layout::Percent(f) => (
                {
                    let mut text = f.format(signed).write_to_string().into_owned();
                    for (from, to) in &self.misc.percent_fix {
                        text = text.replace(from.as_str(), to);
                    }
                    text
                },
                "percentSign",
                &self.symbols,
                false,
            ),
            Layout::Currency(f, true) => (
                self.currency_name_text(f, signed, category),
                "currency",
                &self.layout_symbols,
                true,
            ),
            Layout::Currency(f, false) => (
                f.format_fixed_decimal(signed)
                    .write_to_string()
                    .into_owned(),
                "currency",
                &self.layout_symbols,
                false,
            ),
            Layout::Unit(u) => (
                u.pattern(category).replacen(
                    "{0}",
                    &self.decimal.format(signed).write_to_string(),
                    1,
                ),
                "unit",
                &self.symbols,
                true,
            ),
        };
        let (mut pre, mut post) = (Vec::new(), Vec::new());
        if let Some((start, end)) = number_span(&text, symbols) {
            push_affix(&mut pre, &text[..start], kind, symbols);
            push_affix(&mut post, &text[end..], kind, symbols);
        } else {
            // A pattern that spells the number out ("يومان", two days).
            push_affix(&mut pre, &text, kind, symbols);
            core.clear();
        }
        if explicit_plus {
            let plus = self.symbols.plus.trim_matches(is_bidi_mark);
            for p in pre.iter_mut().chain(post.iter_mut()) {
                if p.kind == "minusSign" {
                    "plusSign".clone_into(&mut p.kind);
                    plus.clone_into(&mut p.value);
                }
            }
        }
        let (outer_pre, middle_pre, middle_post, outer_post) = if outer {
            // The sign next to the number belongs to the middle layer; the rest is the unit.
            let k = pre.len() - pre.iter().rev().take_while(|p| is_sign_part(p)).count();
            let middle_pre = pre.split_off(k);
            let k = post.iter().take_while(|p| is_sign_part(p)).count();
            let outer_post = post.split_off(k);
            (pre, middle_pre, post, outer_post)
        } else {
            (Vec::new(), pre, post, Vec::new())
        };
        let LaidInner {
            pre: compact_pre,
            post: compact_post,
            exponent,
        } = inner;
        let mut middle_pre = middle_pre;
        middle_pre.extend(compact_pre);
        let mut middle_post_all = compact_post;
        middle_post_all.extend(middle_post);
        let layers = [
            outer_pre,
            middle_pre,
            core,
            exponent,
            middle_post_all,
            outer_post,
        ];
        stack(layers, signed, 0, category)
    }

    /// `currencyDisplay: "name"`: ICU4X's plural-dependent name (from a stand-in of the right
    /// category) in the locale's own currency unit pattern.
    fn currency_name_text(
        &self,
        f: &CurrencyFormatter<DecimalFormatter>,
        signed: &Decimal,
        category: PluralCategory,
    ) -> String {
        let mut stand_in = self.stand_in(signed.sign, category);
        let pattern = &self.misc.currency_patterns[category_index(category)];
        let pattern = if pattern.is_empty() {
            &self.misc.currency_patterns[5]
        } else {
            pattern
        };
        match &self.currency_names {
            Some(names) if pattern.contains("{0}") && pattern.contains("{1}") => {
                stand_in.sign = Sign::None;
                let name = names
                    .get()
                    .get(PluralOperands::from(&stand_in), self.plurals.rules());
                pattern.replacen("{1}", name, 1).replacen(
                    "{0}",
                    &self.decimal.format(signed).write_to_string(),
                    1,
                )
            }
            // No display name: ICU4X shows the ISO code.
            _ => f
                .format_fixed_decimal(&stand_in)
                .write_to_string()
                .into_owned(),
        }
    }

    /// A small number of the given plural category, for laying a currency name out: its digits
    /// are replaced, only the name it picks is kept.
    fn stand_in(&self, sign: Sign, category: PluralCategory) -> Decimal {
        const CANDIDATES: [&str; 14] = [
            "0", "1", "2", "3", "5", "6", "11", "21", "100", "1000000", "0.5", "1.5", "0.1", "1.0",
        ];
        let rules = self.plurals.rules();
        let mut d = CANDIDATES
            .iter()
            .filter_map(|c| Decimal::from_str(c).ok())
            .find(|d| rules.category_for(PluralOperands::from(d)) == category)
            .unwrap_or_else(|| Decimal::from(100));
        d.sign = sign;
        d
    }

    /// The digits of `abs` as `integer`/`group`/`decimal`/`fraction` parts.
    fn digit_parts(&self, abs: &Decimal, symbols: &Symbols) -> Vec<FormatPart> {
        let mut out = Vec::new();
        for p in parts::collect(
            &self.decimal.format(abs),
            parts::Nesting::Inner,
            &decimal_part_kind,
        ) {
            match p.kind.as_str() {
                "integer" => self.push_grouped(&mut out, &p.value, symbols),
                // Swap in the layout's separator where it uses its own (some currencies).
                "decimal" => parts::push(&mut out, "decimal", &symbols.decimal),
                kind => parts::push(&mut out, kind, &p.value),
            }
        }
        out
    }

    /// `exponentSeparator`, `exponentMinusSign` and `exponentInteger` parts.
    fn exponent_parts(&self, exponent: i16) -> Vec<FormatPart> {
        let mut out = Vec::new();
        parts::push(&mut out, "exponentSeparator", &self.misc.exponential);
        if exponent < 0 {
            self.push_sign(
                &mut out,
                Sign::Negative,
                "exponentMinusSign",
                "exponentPlusSign",
            );
        }
        let digits = Decimal::from(exponent.unsigned_abs());
        parts::push(
            &mut out,
            "exponentInteger",
            &self.decimal.format(&digits).write_to_string(),
        );
        out
    }

    /// The locale's minus or plus sign, with any bidi marks around it as literal parts.
    fn push_sign(&self, out: &mut Vec<FormatPart>, sign: Sign, minus: &str, plus: &str) {
        let (kind, text) = match sign {
            Sign::Negative => (minus, self.symbols.minus.as_str()),
            Sign::Positive => (plus, self.symbols.plus.as_str()),
            Sign::None => return,
        };
        push_sign_text(out, kind, text);
    }

    fn push_grouped(&self, out: &mut Vec<FormatPart>, digits: &str, symbols: &Symbols) {
        let chars: Vec<char> = digits.chars().collect();
        let Some(upper) = chars.len().checked_sub(1) else {
            return;
        };
        let mut run = String::new();
        for (i, c) in chars.iter().enumerate() {
            run.push(*c);
            let magnitude = upper - i;
            if magnitude > 0 && self.grouping.separator_after(upper, magnitude) {
                parts::push_new(out, "integer", &core::mem::take(&mut run));
                parts::push(out, "group", &symbols.group);
            }
        }
        parts::push_new(out, "integer", &run);
    }

    /// `FormatApproximately`: the approximately sign goes where the sign is, or would be.
    fn approximately(&self, x: &Laid) -> Vec<FormatPart> {
        let mut parts = x.parts.clone();
        if !self.misc.approximately.is_empty() {
            // Where the sign is, or would be, before any bidi mark of the sign symbol itself
            // (`؜-` in Arabic) but after the pattern's own (the RLM of Hebrew's `‏‎-3 ₪`). Besides
            // the sign's index: whether the literal before it ends with the symbol's marks, and
            // whether that's all it holds.
            let sign_at = |l: &Laid| {
                let middle = &l.parts[l.b[0]..l.b[1]];
                let i = middle
                    .iter()
                    .position(|p| p.kind == "minusSign" || p.kind == "plusSign")?;
                let symbol = if middle[i].kind == "minusSign" {
                    &self.symbols.minus
                } else {
                    &self.symbols.plus
                };
                let marks: String = symbol.chars().take_while(|c| is_bidi_mark(*c)).collect();
                let prev = i
                    .checked_sub(1)
                    .map(|j| &middle[j])
                    .filter(|p| {
                        p.kind == "literal" && !marks.is_empty() && p.value.ends_with(&marks)
                    })
                    .map(|p| p.value.len() == marks.len());
                Some((i, marks, prev))
            };
            let approx = FormatPart::new("approximatelySign", &self.misc.approximately);
            if let Some((i, marks, prev)) = sign_at(x) {
                let at = x.b[0] + i;
                match prev {
                    None => parts.insert(at, approx),
                    Some(true) => parts.insert(at - 1, approx),
                    Some(false) => {
                        let text = &parts[at - 1].value;
                        let keep = text[..text.len() - marks.len()].to_owned();
                        parts[at - 1].value = keep;
                        parts.insert(at, approx);
                        parts.insert(at + 1, FormatPart::new("literal", marks));
                    }
                }
            } else {
                let probe = x.value.as_ref().and_then(|(d, e)| {
                    let mut plus = d.clone();
                    plus.sign = Sign::Positive;
                    sign_at(&self.lay_out(&plus, *e, Some(x.category)))
                });
                let at = match probe {
                    Some((i, _, Some(true))) => x.b[0] + i - 1,
                    Some((i, ..)) => x.b[0] + i,
                    None => x.b[0],
                };
                parts.insert(at.min(x.b[1]), approx);
            }
        }
        for p in &mut parts {
            p.source = Some("shared".to_owned());
        }
        parts
    }

    /// `CollapseNumberRange`, as ICU does it (`UNUM_RANGE_COLLAPSE_AUTO`): a unit or currency name
    /// is shared when both ends have one (in the range's plural form); the affixes around the
    /// number are shared when they're equal and longer than one character; spaces go around the
    /// range separator whenever anything is repeated.
    fn collapse_range(&self, x: &Laid, y: &Laid) -> Vec<FormatPart> {
        let outer_type = matches!(self.layout, Layout::Unit(_) | Layout::Currency(_, true));
        // The outer layer in the range's plural form, from both ends.
        let (x, y) = if outer_type {
            let category = self.plurals.resolve_range(x.category, y.category);
            let relay = |l: &Laid| match (&l.value, l.special) {
                _ if l.category == category => l.clone(),
                (Some((d, e)), _) => self.lay_out(d, *e, Some(category)),
                (None, Some(special)) => self.lay_out_special(special, category),
                (None, None) => l.clone(),
            };
            (relay(x), relay(y))
        } else {
            (x.clone(), y.clone())
        };
        let outer = |l: &Laid| (l.region(0).to_vec(), l.region(5).to_vec());
        let middle = |l: &Laid| (l.region(1).to_vec(), l.region(4).to_vec());
        let collapse_outer = outer(&x) == outer(&y);
        let (mx, my) = (middle(&x), middle(&y));
        let middle_len: usize =
            mx.0.iter()
                .chain(&mx.1)
                .map(|p| p.value.chars().count())
                .sum();
        let collapse_middle = collapse_outer && mx == my && middle_len > 1;
        let outer_len: usize = x
            .region(0)
            .iter()
            .chain(x.region(5))
            .map(|p| p.value.chars().count())
            .sum();
        let repeated = !x.region(3).is_empty()
            || (!collapse_middle && middle_len > 0)
            || (!collapse_outer && outer_len > 0);

        let mut out: Vec<FormatPart> = Vec::new();
        let mut push = |parts: &[FormatPart], source: &str| {
            for p in parts {
                let mut p = p.clone();
                p.source = Some(source.to_owned());
                out.push(p);
            }
        };
        if collapse_outer {
            push(x.region(0), "shared");
        }
        if collapse_middle {
            push(x.region(1), "shared");
        }
        let (before, infix, after) = range_pattern(&self.misc.range);
        push(&literal(before), "shared");
        push_side(&mut push, &x, "startRange", collapse_outer, collapse_middle);
        let mut sep = infix.to_owned();
        if repeated {
            if !sep.starts_with(char::is_whitespace) {
                sep.insert(0, ' ');
            }
            if !sep.ends_with(char::is_whitespace) {
                sep.push(' ');
            }
        }
        push(&literal(&sep), "shared");
        push_side(&mut push, &y, "endRange", collapse_outer, collapse_middle);
        push(&literal(after), "shared");
        if collapse_middle {
            push(x.region(4), "shared");
        }
        if collapse_outer {
            push(x.region(5), "shared");
        }
        out
    }
}

/// Stacks the layers (outer, middle, digits, exponent, middle, outer) into one [`Laid`].
fn stack(
    layers: [Vec<FormatPart>; 6],
    significand: &Decimal,
    exponent: i16,
    category: PluralCategory,
) -> Laid {
    let mut parts = Vec::new();
    let mut b = [0; 5];
    for (i, layer) in layers.into_iter().enumerate() {
        if i > 0 {
            b[i - 1] = parts.len();
        }
        parts.extend(layer);
    }
    Laid {
        parts,
        b,
        value: Some((significand.clone(), exponent)),
        special: None,
        category,
    }
}

/// Appends one end of a range: the layers that aren't shared, then the digits and exponent.
fn push_side(
    push: &mut impl FnMut(&[FormatPart], &str),
    l: &Laid,
    source: &str,
    collapse_outer: bool,
    collapse_middle: bool,
) {
    if !collapse_outer {
        push(l.region(0), source);
    }
    if !collapse_middle {
        push(l.region(1), source);
    }
    push(l.region(2), source);
    push(l.region(3), source);
    if !collapse_middle {
        push(l.region(4), source);
    }
    if !collapse_outer {
        push(l.region(5), source);
    }
}

fn literal(text: &str) -> Vec<FormatPart> {
    if text.is_empty() {
        Vec::new()
    } else {
        vec![FormatPart::new("literal", text)]
    }
}

/// Splits CLDR's range pattern (`{0}–{1}`) into the text before, between and after the numbers.
fn range_pattern(pattern: &str) -> (&str, &str, &str) {
    let (Some(a), Some(b)) = (pattern.find("{0}"), pattern.find("{1}")) else {
        return ("", "–", "");
    };
    if b < a + 3 {
        return ("", "–", "");
    }
    (&pattern[..a], &pattern[a + 3..b], &pattern[b + 3..])
}

/// Merges adjacent literal parts from the same source into one, as `Intl` reports them.
fn merge_literals(parts: Vec<FormatPart>) -> Vec<FormatPart> {
    let mut out: Vec<FormatPart> = Vec::with_capacity(parts.len());
    for p in parts {
        if let Some(last) = out.last_mut()
            && last.kind == "literal"
            && p.kind == "literal"
            && last.source == p.source
        {
            last.value.push_str(&p.value);
            continue;
        }
        out.push(p);
    }
    out
}

/// The compact affixes and exponent parts a notation adds inside the middle layer.
#[derive(Debug, Default)]
struct LaidInner {
    pre: Vec<FormatPart>,
    post: Vec<FormatPart>,
    exponent: Vec<FormatPart>,
}

fn magnitude(d: &Decimal) -> i16 {
    if d.absolute.is_zero() {
        0
    } else {
        d.absolute.nonzero_magnitude_start()
    }
}

fn is_bidi_mark(c: char) -> bool {
    matches!(c, '\u{200E}' | '\u{200F}' | '\u{061C}')
}

/// A sign, or a literal of only bidi marks next to one: the middle layer of a unit or name.
fn is_sign_part(p: &FormatPart) -> bool {
    p.kind == "minusSign"
        || p.kind == "plusSign"
        || (p.kind == "literal" && p.value.chars().all(is_bidi_mark))
}

fn push_sign_text(out: &mut Vec<FormatPart>, kind: &str, text: &str) {
    let core = text.trim_matches(is_bidi_mark);
    let start = text.find(core).unwrap_or(0);
    parts::push(out, "literal", &text[..start]);
    parts::push(out, kind, core);
    parts::push(out, "literal", &text[start + core.len()..]);
}

/// Splits affix text into parts: signs, and runs typed `kind` whose leading and trailing
/// spaces, brackets and bidi marks are literal (`" kilometers per hour"` → literal + unit).
fn push_affix(out: &mut Vec<FormatPart>, mut text: &str, kind: &str, symbols: &Symbols) {
    let is_literal = |c: char| c.is_whitespace() || matches!(c, '(' | ')') || is_bidi_mark(c);
    while !text.is_empty() {
        let sign = [
            (symbols.minus.trim_matches(is_bidi_mark), "minusSign"),
            (symbols.plus.trim_matches(is_bidi_mark), "plusSign"),
        ]
        .into_iter()
        .find(|(s, _)| !s.is_empty() && text.starts_with(s));
        if let Some((s, sign_kind)) = sign {
            parts::push(out, sign_kind, s);
            text = &text[s.len()..];
            continue;
        }
        // The run up to the next sign.
        let end = text
            .char_indices()
            .skip(1)
            .find(|(i, _)| {
                [
                    symbols.minus.trim_matches(is_bidi_mark),
                    symbols.plus.trim_matches(is_bidi_mark),
                ]
                .iter()
                .any(|s| !s.is_empty() && text[*i..].starts_with(s))
            })
            .map_or(text.len(), |(i, _)| i);
        let run = &text[..end];
        let body = run.trim_matches(is_literal);
        if body.is_empty() || kind == "literal" {
            parts::push(out, "literal", run);
        } else {
            let start = run.find(body).unwrap_or(0);
            parts::push(out, "literal", &run[..start]);
            parts::push(out, kind, body);
            parts::push(out, "literal", &run[start + body.len()..]);
        }
        text = &text[end..];
    }
}

fn decimal_part_kind(p: writeable::Part) -> Option<&'static str> {
    use icu_decimal::parts as dp;
    Some(match p {
        _ if p == dp::INTEGER => "integer",
        _ if p == dp::FRACTION => "fraction",
        _ if p == dp::GROUP => "group",
        _ if p == dp::DECIMAL => "decimal",
        _ if p == dp::MINUS_SIGN => "minusSign",
        _ if p == dp::PLUS_SIGN => "plusSign",
        _ => return None,
    })
}

/// Finds the run of digits and separators (a separator only counts between two digits).
fn number_span(text: &str, s: &Symbols) -> Option<(usize, usize)> {
    let start = text.char_indices().find(|(_, c)| s.is_digit(*c))?.0;
    let mut end = start;
    let mut i = start;
    while i < text.len() {
        let rest = &text[i..];
        let c = rest.chars().next()?;
        if s.is_digit(c) {
            i += c.len_utf8();
            end = i;
            continue;
        }
        let sep = [s.group.as_str(), s.decimal.as_str()]
            .into_iter()
            .filter(|x| !x.is_empty())
            .find(|x| {
                rest.starts_with(x)
                    && rest[x.len()..]
                        .chars()
                        .next()
                        .is_some_and(|n| s.is_digit(n))
            });
        match sep {
            Some(x) => i += x.len(),
            None => break,
        }
    }
    Some((start, end))
}

fn probe_value() -> Decimal {
    Decimal::from_str("1234567890.5").unwrap_or_default()
}

/// Formats probes to learn the locale's digits, separators and signs. Uses its own always-grouping
/// formatter, so the group separator is known even when this formatter doesn't group.
fn probe_symbols(prefs: DecimalFormatterPreferences) -> Result<Symbols> {
    let mut o = DecimalFormatterOptions::default();
    o.grouping_strategy = Some(GroupingStrategy::Always);
    let probe = DecimalFormatter::try_new_with_buffer_provider(data::provider()?, prefs, o)?;
    let mut negative = probe_value();
    negative.sign = Sign::Negative;
    let mut digits = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];
    let mut group = String::new();
    let mut dec = String::new();
    let mut minus = String::new();
    let mut seq = Vec::new();
    for p in parts::collect(
        &probe.format(&negative),
        parts::Nesting::Inner,
        &decimal_part_kind,
    ) {
        match p.kind.as_str() {
            "integer" | "fraction" => seq.extend(p.value.chars()),
            "group" if group.is_empty() => group = p.value,
            "decimal" => dec = p.value,
            "minusSign" => minus = p.value,
            _ => {}
        }
    }
    // The probe's digits are 1234567890, then 5.
    if seq.len() >= 10 {
        for (i, c) in seq.iter().take(10).enumerate() {
            digits[(i + 1) % 10] = *c;
        }
    }
    let mut positive = Decimal::from(1);
    positive.apply_sign_display(SignDisplay::Always);
    let plus = parts::collect(
        &probe.format(&positive),
        parts::Nesting::Inner,
        &decimal_part_kind,
    )
    .into_iter()
    .find(|p| p.kind == "plusSign")
    .map(|p| p.value)
    .unwrap_or_default();
    Ok(Symbols {
        digits,
        group,
        decimal: dec,
        minus,
        plus,
    })
}

/// Learns a layout's separators from its rendering of the probe value: the separator before the
/// last digit is the decimal one, the others group.
fn probe_layout_symbols(base: &Symbols, text: &str) -> Symbols {
    let mut out = base.clone();
    let mut seps: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut seen_digit = false;
    // Digits since the last separator: the probe has one fraction digit, which a currency with
    // no minor unit (JPY) rounds away, leaving only group separators.
    let mut trailing = 0;
    for c in text.chars() {
        if base.is_digit(c) {
            if seen_digit && !current.is_empty() {
                seps.push(core::mem::take(&mut current));
                trailing = 0;
            }
            current.clear();
            seen_digit = true;
            trailing += 1;
        } else if seen_digit {
            current.push(c);
            if current.chars().count() > 3 {
                break;
            }
        }
    }
    if trailing == 1
        && let Some(last) = seps.pop()
    {
        out.decimal = last;
    }
    if let Some(first) = seps.first() {
        out.group.clone_from(first);
    }
    out
}

fn to_usize(v: i16) -> usize {
    usize::try_from(v).unwrap_or(0)
}

fn grouping_sizes(locale: &Locale, strategy: GroupingStrategy) -> Result<Grouping> {
    let response: DataResponse<icu_decimal::provider::DecimalSymbolsV1> =
        data::provider()?.as_deserializing().load(DataRequest {
            id: DataIdentifierBorrowed::for_locale(&DataLocale::from(locale)),
            ..Default::default()
        })?;
    let sizes = response.payload.get().grouping_sizes;
    let locale_min = i16::from(sizes.min_grouping).max(1);
    let min = match strategy {
        GroupingStrategy::Never => 0,
        GroupingStrategy::Always => 1,
        GroupingStrategy::Min2 => locale_min.max(2),
        _ => locale_min,
    };
    let primary = i16::from(sizes.primary);
    let secondary = if sizes.secondary == 0 {
        primary
    } else {
        i16::from(sizes.secondary)
    };
    Ok(Grouping {
        primary,
        secondary,
        min,
    })
}

fn decimal_numbering_system(_decimal: &DecimalFormatter, locale: &Locale) -> String {
    // ICU4X resolves the numbering system internally; report the requested one when honoured,
    // otherwise the locale default. Digits are verified by `probe_symbols`.
    let requested = loc::keyword(locale, key!("nu"));
    match requested {
        Some(nu) if nu != "native" && nu != "traditio" && nu != "finance" => {
            if numbering_system_supported(&nu) {
                nu
            } else {
                default_numbering_system(locale)
            }
        }
        _ => default_numbering_system(locale),
    }
}

fn numbering_system_supported(nu: &str) -> bool {
    use icu_provider::IterableDynamicDataProvider;
    let Ok(pack) = data::pack() else { return false };
    pack.provider
        .inner()
        .iter_ids_for_marker(icu_decimal::provider::DecimalDigitsV1::INFO)
        .is_ok_and(|ids| ids.iter().any(|id| id.marker_attributes.as_str() == nu))
}

fn default_numbering_system(locale: &Locale) -> String {
    let Ok(provider) = data::provider() else {
        return "latn".into();
    };
    let mut plain = locale.clone();
    plain.extensions.unicode.keywords.remove(key!("nu"));
    let response: core::result::Result<DataResponse<icu_decimal::provider::DecimalSymbolsV1>, _> =
        provider.as_deserializing().load(DataRequest {
            id: DataIdentifierBorrowed::for_locale(&DataLocale::from(&plain)),
            ..Default::default()
        });
    response.map_or_else(|_| "latn".into(), |r| r.payload.get().numsys().to_owned())
}

fn to_decimal(value: &NumberInput) -> Result<Decimal> {
    match value {
        NumberInput::Float(f) => {
            if *f == 0.0 && f.is_sign_negative() {
                let mut d = Decimal::from(0);
                d.sign = Sign::Negative;
                return Ok(d);
            }
            Decimal::try_from_f64(*f, FloatPrecision::RoundTrip)
                .map_err(|_| range(format!("Cannot format {f}")))
        }
        NumberInput::Decimal(s) => parse_decimal(s),
    }
}

/// Parses a JS numeric string: optional sign, digits, optional fraction and exponent. Whitespace
/// around it is ignored, as in `Number("…")`.
fn parse_decimal(s: &str) -> Result<Decimal> {
    let t = s.trim();
    let invalid = || range(format!("Invalid decimal string: {s}"));
    let (mantissa, exponent) = match t.find(['e', 'E']) {
        Some(i) => (&t[..i], t[i + 1..].parse::<i16>().map_err(|_| invalid())?),
        None => (t, 0),
    };
    let mantissa = mantissa.strip_prefix('+').unwrap_or(mantissa);
    let mantissa = if mantissa.starts_with('.') || mantissa.starts_with("-.") {
        mantissa.replacen('.', "0.", 1)
    } else {
        mantissa.to_owned()
    };
    let mut d = Decimal::from_str(mantissa.trim_end_matches('.')).map_err(|_| invalid())?;
    d.multiply_pow10(exponent);
    Ok(d)
}

impl UnitLayout {
    /// The patterns for `unit` at `display` length: CLDR's own for a simple or precomposed unit
    /// (`kilometer-per-hour`), else composed from the parts' patterns and the per pattern.
    fn new(locale: &Locale, unit: &str, display: &str) -> Result<Self> {
        let load = |u: &str| load_attr::<TorsoUnitPatternsV1>(locale, &format!("{display}-{u}"));
        if let Some(own) = load(unit)? {
            return Ok(Self {
                patterns: core::array::from_fn(|i| plural_pattern(own.get(), i)),
            });
        }
        let missing = || FormatError::Data(format!("no {display} patterns for unit {unit}"));
        let (num, den) = split_per(unit).ok_or_else(missing)?;
        let (num, den) = (
            load(num)?.ok_or_else(missing)?,
            load(den)?.ok_or_else(missing)?,
        );
        let per_unit = den
            .get()
            .patterns
            .get(PER_UNIT_PATTERN)
            .filter(|p| !p.is_empty())
            .map(str::to_owned);
        let compound = if let Some(p) = per_unit {
            p
        } else {
            let per = load("per")?
                .and_then(|p| p.get().patterns.get(0).map(str::to_owned))
                .unwrap_or_else(|| "{0}/{1}".to_owned());
            // The denominator's singular name: its "one" pattern without the number.
            let name = plural_pattern(den.get(), 1).replace("{0}", "");
            per.replacen("{1}", name.trim(), 1)
        };
        Ok(Self {
            patterns: core::array::from_fn(|i| {
                compound.replacen("{0}", &plural_pattern(num.get(), i), 1)
            }),
        })
    }

    fn pattern(&self, category: PluralCategory) -> &str {
        &self.patterns[category_index(category)]
    }
}

/// A unit's pattern for plural category `i`, falling back to `other`.
fn plural_pattern(p: &UnitPatterns<'_>, i: usize) -> String {
    p.patterns
        .get(i)
        .filter(|s| !s.is_empty())
        .or_else(|| p.patterns.get(5))
        .unwrap_or("{0}")
        .to_owned()
}

impl CompactCurrency {
    fn pattern(&self, magnitude: u8, category: PluralCategory, alpha: bool) -> Option<&str> {
        let plural = u8::try_from(category_index(category)).unwrap_or(5);
        let patterns = &self.patterns.get().patterns;
        patterns
            .get(&CurrencyCompact::key(magnitude, plural, alpha))
            .or_else(|| patterns.get(&CurrencyCompact::key(magnitude, 5, alpha)))
    }

    /// The largest CLDR type (power of ten) at or below `magnitude` with a pattern.
    fn type_for(&self, magnitude: i16) -> Option<u8> {
        // CLDR's largest type is 10^14; anything bigger uses it.
        let magnitude = u8::try_from(magnitude.min(40)).ok()?;
        (0..=magnitude)
            .rev()
            .find(|&m| self.pattern(m, PluralCategory::Other, false).is_some())
    }

    fn exponent_for_magnitude(&self, magnitude: i16) -> i16 {
        let Some(t) = self.type_for(magnitude) else {
            return 0;
        };
        match self.pattern(t, PluralCategory::Other, false) {
            Some(p) if !is_plain_pattern(p) => {
                let zeros = p.chars().filter(|c| *c == '0').count();
                i16::from(t) - i16::try_from(zeros).unwrap_or(1) + 1
            }
            _ => 0,
        }
    }

    /// The pattern's text around the number as parts, or `None` to use the standard currency
    /// pattern (below the first compact type, or where CLDR's pattern is a bare `0`).
    fn affixes(
        &self,
        nf: &NumberFormat,
        significand: &Decimal,
        exponent: i16,
    ) -> Option<(Vec<FormatPart>, Vec<FormatPart>)> {
        let (pre, post) = self.raw_affixes(nf, significand, exponent)?;
        Some((self.affix_parts(nf, &pre), self.affix_parts(nf, &post)))
    }

    /// [`Self::affixes`] as text: the same pieces joined, the currency symbol in place of `¤`.
    fn affix_texts(
        &self,
        nf: &NumberFormat,
        significand: &Decimal,
        exponent: i16,
    ) -> Option<(String, String)> {
        let (pre, post) = self.raw_affixes(nf, significand, exponent)?;
        Some((
            pre.replace('¤', &self.symbol),
            post.replace('¤', &self.symbol),
        ))
    }

    /// The pattern's text either side of the number, `¤` still in it.
    fn raw_affixes(
        &self,
        nf: &NumberFormat,
        significand: &Decimal,
        exponent: i16,
    ) -> Option<(String, String)> {
        let full = magnitude(significand).saturating_add(exponent);
        let t = self.type_for(full)?;
        // As for decimal compact patterns, the plural form is the significand's (1 ألف, 5 آلاف).
        let category = nf
            .plurals
            .rules()
            .category_for(PluralOperands::from(significand));
        let pattern = self.pattern(t, category, false)?;
        if is_plain_pattern(pattern) {
            return None;
        }
        let (mut pre, mut post) = split_compact_pattern(pattern)?;
        // An alphabetic symbol touching the number takes CLDR's `alphaNextToNumber` variant, or
        // a no-break space (currency spacing).
        let touches = |affix: &str, before: bool| {
            if before {
                affix.ends_with('¤') && self.symbol.chars().last().is_some_and(char::is_alphabetic)
            } else {
                affix.starts_with('¤')
                    && self.symbol.chars().next().is_some_and(char::is_alphabetic)
            }
        };
        if touches(&pre, true) || touches(&post, false) {
            match self
                .pattern(t, category, true)
                .and_then(split_compact_pattern)
            {
                Some(alt) => (pre, post) = alt,
                None if touches(&pre, true) => pre.push('\u{a0}'),
                None => post.insert(0, '\u{a0}'),
            }
        }
        Some((pre, post))
    }

    fn affix_parts(&self, nf: &NumberFormat, affix: &str) -> Vec<FormatPart> {
        let mut out = Vec::new();
        let mut run = String::new();
        for piece in affix.split_inclusive('¤') {
            let (text, currency) = match piece.strip_suffix('¤') {
                Some(t) => (t, true),
                None => (piece, false),
            };
            run.push_str(text);
            if currency {
                push_affix(&mut out, &core::mem::take(&mut run), "compact", &nf.symbols);
                parts::push(&mut out, "currency", &self.symbol);
            }
        }
        push_affix(&mut out, &run, "compact", &nf.symbols);
        out
    }
}

/// Whether a compact pattern is only digits (CLDR's "use the standard pattern").
fn is_plain_pattern(p: &str) -> bool {
    p.chars().all(|c| c == '0')
}

/// A compact pattern's prefix and suffix around its zeros, unquoted (`0 Mio'.' ¤`).
fn split_compact_pattern(p: &str) -> Option<(String, String)> {
    let start = p.find('0')?;
    let end = p.rfind('0')? + 1;
    let unquote = |s: &str| {
        s.replace("''", "\u{0}")
            .replace('\'', "")
            .replace('\u{0}', "'")
    };
    Some((unquote(&p[..start]), unquote(&p[end..])))
}
