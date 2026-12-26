//! uniffi bindings for Torso Format. The same exports back the React Native Turbo Module (JSI)
//! and the web build (wasm), so both platforms run identical code over identical data.
//!
//! The surface is deliberately flat: option bags in, strings out. The TypeScript package wraps
//! it in `Intl`-shaped classes.

// uniffi passes arguments across the FFI by value.
#![allow(clippy::needless_pass_by_value)]

#[cfg(target_arch = "wasm32")]
extern crate uniffi_runtime_wasm as _;

use std::sync::Arc;

use torso_format as tf;
use torso_format::{
    CollatorOptions, DisplayNamesOptions, ResolvedCollatorOptions, ResolvedDisplayNamesOptions,
    ResolvedSegmenterOptions, SegmenterOptions, Segments,
};
use torso_format::{
    DataVersion, DateTimeFormatOptions, FormatPart, ListFormatOptions, NumberFormatOptions,
    PluralRulesOptions, RelativeTimeFormatOptions, ResolvedDateTimeFormatOptions,
    ResolvedListFormatOptions, ResolvedNumberFormatOptions, ResolvedPluralRulesOptions,
    ResolvedRelativeTimeFormatOptions,
};
use torso_format::{
    DurationFormatOptions, DurationRecord, MessageFormatOptions, MessagePart,
    ResolvedDurationFormatOptions, ResolvedMessageFormatOptions,
};
use torso_format::{MessageDateTimeStyle, MessageNumberStyle};

uniffi::setup_scaffolding!("torso_format");

pub mod fast;
/// Torso Intl: MessageFormat 2 messages, catalogues and bundles on this engine.
#[cfg(feature = "intl")]
pub mod intl;

/// A `RangeError` or `TypeError` to rethrow in JavaScript, or a data problem.
#[derive(Debug, uniffi::Error)]
pub enum FormatError {
    Range {
        message: String,
    },
    Type {
        message: String,
    },
    Data {
        message: String,
    },
    /// A message that doesn't parse (`MessageFormat`), rethrown as a `SyntaxError`.
    Syntax {
        message: String,
    },
    /// A Torso Intl message or catalogue problem: `code` is `syntax-error`, a data model error
    /// (`duplicate-declaration`, …), `catalogue`, `locale` or `data`.
    Intl {
        code: String,
        message: String,
    },
}

impl core::fmt::Display for FormatError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Range { message }
            | Self::Type { message }
            | Self::Data { message }
            | Self::Syntax { message }
            | Self::Intl { message, .. } => f.write_str(message),
        }
    }
}

impl std::error::Error for FormatError {}

impl From<tf::FormatError> for FormatError {
    fn from(e: tf::FormatError) -> Self {
        match e {
            tf::FormatError::Range(message) => Self::Range { message },
            tf::FormatError::Type(message) => Self::Type { message },
            tf::FormatError::Data(message) => Self::Data { message },
            tf::FormatError::Syntax(message) => Self::Syntax { message },
            tf::FormatError::NotLoaded => Self::Data {
                message: "No Torso Format data pack is loaded. Call loadPack() first.".into(),
            },
        }
    }
}

type Result<T> = core::result::Result<T, FormatError>;

/// What separates the results of a `formatMany`: U+001F, the unit separator, a control character
/// no formatted text holds.
pub const MANY_SEPARATOR: char = '\u{1F}';

/// `formatMany`'s results as one string, separated by [`MANY_SEPARATOR`]. Returning a list
/// lifts one string per value on the JavaScript side, and on Hermes each of those is a JSI call
/// that costs more than formatting the value did; one string is one call, and `split` is cheap.
fn joined(results: impl Iterator<Item = Result<String>>) -> Result<String> {
    let mut out = String::new();
    for (i, r) in results.enumerate() {
        if i > 0 {
            out.push(MANY_SEPARATOR);
        }
        out.push_str(&r?);
    }
    Ok(out)
}

#[uniffi::remote(Record)]
struct FormatPart {
    pub kind: String,
    pub value: String,
    pub unit: Option<String>,
    pub source: Option<String>,
}

#[uniffi::remote(Record)]
struct DataVersion {
    pub cldr: String,
    pub tzdb: String,
    pub icu4x: String,
    pub engine: String,
    pub pack_bytes: u64,
}

#[uniffi::remote(Record)]
struct NumberFormatOptions {
    pub numbering_system: Option<String>,
    pub style: Option<String>,
    pub currency: Option<String>,
    pub currency_display: Option<String>,
    pub currency_sign: Option<String>,
    pub unit: Option<String>,
    pub unit_display: Option<String>,
    pub notation: Option<String>,
    pub compact_display: Option<String>,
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

#[uniffi::remote(Record)]
struct ResolvedNumberFormatOptions {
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

#[uniffi::remote(Record)]
struct DateTimeFormatOptions {
    pub calendar: Option<String>,
    pub numbering_system: Option<String>,
    pub time_zone: Option<String>,
    pub hour12: Option<bool>,
    pub hour_cycle: Option<String>,
    pub date_style: Option<String>,
    pub time_style: Option<String>,
    pub weekday: Option<String>,
    pub era: Option<String>,
    pub year: Option<String>,
    pub month: Option<String>,
    pub day: Option<String>,
    pub day_period: Option<String>,
    pub hour: Option<String>,
    pub minute: Option<String>,
    pub second: Option<String>,
    pub fractional_second_digits: Option<u32>,
    pub time_zone_name: Option<String>,
}

#[uniffi::remote(Record)]
struct ResolvedDateTimeFormatOptions {
    pub locale: String,
    pub calendar: String,
    pub numbering_system: String,
    pub time_zone: String,
    pub hour_cycle: Option<String>,
    pub hour12: Option<bool>,
    pub weekday: Option<String>,
    pub era: Option<String>,
    pub year: Option<String>,
    pub month: Option<String>,
    pub day: Option<String>,
    pub day_period: Option<String>,
    pub hour: Option<String>,
    pub minute: Option<String>,
    pub second: Option<String>,
    pub fractional_second_digits: Option<u32>,
    pub time_zone_name: Option<String>,
    pub date_style: Option<String>,
    pub time_style: Option<String>,
}

#[uniffi::remote(Record)]
struct PluralRulesOptions {
    pub kind: Option<String>,
    pub notation: Option<String>,
    pub compact_display: Option<String>,
    pub minimum_integer_digits: Option<u32>,
    pub minimum_fraction_digits: Option<u32>,
    pub maximum_fraction_digits: Option<u32>,
    pub minimum_significant_digits: Option<u32>,
    pub maximum_significant_digits: Option<u32>,
    pub rounding_mode: Option<String>,
    pub rounding_priority: Option<String>,
    pub trailing_zero_display: Option<String>,
    pub rounding_increment: Option<u32>,
}

#[uniffi::remote(Record)]
struct ResolvedPluralRulesOptions {
    pub locale: String,
    pub kind: String,
    pub notation: String,
    pub compact_display: Option<String>,
    pub minimum_integer_digits: u32,
    pub minimum_fraction_digits: Option<u32>,
    pub maximum_fraction_digits: Option<u32>,
    pub minimum_significant_digits: Option<u32>,
    pub maximum_significant_digits: Option<u32>,
    pub plural_categories: Vec<String>,
    pub rounding_mode: String,
    pub rounding_priority: String,
    pub trailing_zero_display: String,
    pub rounding_increment: u32,
}

#[uniffi::remote(Record)]
struct ListFormatOptions {
    pub kind: Option<String>,
    pub style: Option<String>,
}

#[uniffi::remote(Record)]
struct ResolvedListFormatOptions {
    pub locale: String,
    pub kind: String,
    pub style: String,
}

#[uniffi::remote(Record)]
struct RelativeTimeFormatOptions {
    pub numbering_system: Option<String>,
    pub style: Option<String>,
    pub numeric: Option<String>,
}

#[uniffi::remote(Record)]
struct ResolvedRelativeTimeFormatOptions {
    pub locale: String,
    pub style: String,
    pub numeric: String,
    pub numbering_system: String,
}

/// Loads a data pack (the web build fetches one). Returns `false` if a pack was already loaded,
/// which is kept.
#[uniffi::export]
pub fn load_pack(bytes: Vec<u8>) -> Result<bool> {
    Ok(tf::load_pack(bytes)?)
}

/// Says where the shared data pack is on disk (`@torso/intl-data`'s, on React Native): `length`
/// bytes of the file at `path` from `offset`, mapped in place on first use. `false` if a file was
/// already set. Unused when the pack is compiled in; an error on the web.
#[uniffi::export]
pub fn set_pack_file(path: String, offset: u64, length: u64) -> Result<bool> {
    Ok(tf::set_pack_file(&path, offset, length)?)
}

/// Whether a data pack is available.
#[uniffi::export]
pub fn is_loaded() -> bool {
    tf::is_loaded()
}

/// The CLDR, tz, ICU4X and engine versions in use.
#[uniffi::export]
pub fn data_version() -> DataVersion {
    tf::data_version()
}

/// Sets the locale used when a formatter is given none; returns it canonicalized.
#[uniffi::export]
pub fn set_default_locale(tag: String) -> Result<String> {
    Ok(tf::set_default_locale(&tag)?)
}

#[uniffi::export]
pub fn default_locale() -> String {
    tf::default_locale()
}

/// Sets the zone used when a formatter is given none; returns its canonical ID.
#[uniffi::export]
pub fn set_default_time_zone(zone: String) -> Result<String> {
    Ok(tf::set_default_time_zone(&zone)?)
}

#[uniffi::export]
pub fn default_time_zone() -> String {
    tf::default_time_zone()
}

/// `Intl.getCanonicalLocales`.
#[uniffi::export]
pub fn canonical_locales(tags: Vec<String>) -> Result<Vec<String>> {
    Ok(tf::canonical_locales(&tags)?)
}

/// `supportedLocalesOf`, for every formatter (they share one pack).
#[uniffi::export]
pub fn supported_locales_of(tags: Vec<String>) -> Result<Vec<String>> {
    Ok(tf::supported_locales_of(&tags)?)
}

/// The units `style: "unit"` accepts.
#[uniffi::export]
pub fn supported_units() -> Vec<String> {
    tf::supported_units()
}

/// `Intl.supportedValuesOf(key)`: the sorted calendars, collations, currencies, numbering
/// systems, time zones or units supported. Another key is a `Range` error.
#[uniffi::export]
pub fn supported_values_of(key: String) -> Result<Vec<String>> {
    Ok(tf::supported_values_of(&key)?)
}

/// Drops cached formatters.
#[uniffi::export]
pub fn clear_cache() {
    tf::clear_cache();
}

/// `Intl.NumberFormat`. Instances for equal locales and options share one native formatter.
#[derive(Debug, uniffi::Object)]
pub struct NumberFormat(Arc<tf::NumberFormat>);

#[uniffi::export]
impl NumberFormat {
    #[uniffi::constructor]
    pub fn new(locales: Vec<String>, options: NumberFormatOptions) -> Result<Arc<Self>> {
        Ok(Arc::new(Self(tf::number_format(&locales, &options)?)))
    }

    pub fn format(&self, value: f64) -> Result<String> {
        Ok(self.0.format(&tf::NumberInput::Float(value))?)
    }

    /// Formats a decimal string (`"1234.50"`, a bigint's digits) exactly.
    pub fn format_decimal(&self, value: String) -> Result<String> {
        Ok(self.0.format(&tf::NumberInput::Decimal(value))?)
    }

    pub fn format_to_parts(&self, value: f64) -> Result<Vec<FormatPart>> {
        Ok(self.0.format_to_parts(&tf::NumberInput::Float(value))?)
    }

    pub fn format_decimal_to_parts(&self, value: String) -> Result<Vec<FormatPart>> {
        Ok(self.0.format_to_parts(&tf::NumberInput::Decimal(value))?)
    }

    /// Formats a whole column in one call across the bridge: the results as one string, separated
    /// by U+001F, which the wrapper splits.
    pub fn format_many(&self, values: Vec<f64>) -> Result<String> {
        joined(values.into_iter().map(|v| self.format(v)))
    }

    /// `formatMany` for decimal strings, formatted exactly.
    pub fn format_many_decimal(&self, values: Vec<String>) -> Result<String> {
        joined(values.into_iter().map(|v| self.format_decimal(v)))
    }

    /// `formatRange(start, end)`.
    pub fn format_range(&self, start: f64, end: f64) -> Result<String> {
        Ok(self
            .0
            .format_range(&tf::NumberInput::Float(start), &tf::NumberInput::Float(end))?)
    }

    /// `formatRange` on decimal strings, formatted exactly.
    pub fn format_range_decimal(&self, start: String, end: String) -> Result<String> {
        Ok(self.0.format_range(
            &tf::NumberInput::Decimal(start),
            &tf::NumberInput::Decimal(end),
        )?)
    }

    /// `formatRangeToParts(start, end)`; each part has a `source`.
    pub fn format_range_to_parts(&self, start: f64, end: f64) -> Result<Vec<FormatPart>> {
        Ok(self
            .0
            .format_range_to_parts(&tf::NumberInput::Float(start), &tf::NumberInput::Float(end))?)
    }

    pub fn format_range_decimal_to_parts(
        &self,
        start: String,
        end: String,
    ) -> Result<Vec<FormatPart>> {
        Ok(self.0.format_range_to_parts(
            &tf::NumberInput::Decimal(start),
            &tf::NumberInput::Decimal(end),
        )?)
    }

    pub fn resolved_options(&self) -> ResolvedNumberFormatOptions {
        self.0.resolved_options().clone()
    }
}

/// `Intl.DateTimeFormat`, taking epoch milliseconds.
#[derive(Debug, uniffi::Object)]
pub struct DateTimeFormat(Arc<tf::DateTimeFormat>);

#[uniffi::export]
impl DateTimeFormat {
    #[uniffi::constructor]
    pub fn new(locales: Vec<String>, options: DateTimeFormatOptions) -> Result<Arc<Self>> {
        Ok(Arc::new(Self(tf::date_time_format(&locales, &options)?)))
    }

    pub fn format(&self, epoch_ms: f64) -> Result<String> {
        Ok(self.0.format(epoch_ms)?)
    }

    pub fn format_to_parts(&self, epoch_ms: f64) -> Result<Vec<FormatPart>> {
        Ok(self.0.format_to_parts(epoch_ms)?)
    }

    /// Formats many instants in one call across the bridge: the results as one string, separated
    /// by U+001F, which the wrapper splits.
    pub fn format_many(&self, epoch_ms: Vec<f64>) -> Result<String> {
        joined(epoch_ms.into_iter().map(|t| Ok(self.0.format(t)?)))
    }

    /// `formatRange(start, end)`, from epoch milliseconds.
    pub fn format_range(&self, start_ms: f64, end_ms: f64) -> Result<String> {
        Ok(self.0.format_range(start_ms, end_ms)?)
    }

    /// `formatRangeToParts(start, end)`: parts carry a `source`.
    pub fn format_range_to_parts(&self, start_ms: f64, end_ms: f64) -> Result<Vec<FormatPart>> {
        Ok(self.0.format_range_to_parts(start_ms, end_ms)?)
    }

    pub fn resolved_options(&self) -> ResolvedDateTimeFormatOptions {
        self.0.resolved_options().clone()
    }
}

/// `Intl.PluralRules`.
#[derive(Debug, uniffi::Object)]
pub struct PluralRules(Arc<tf::PluralRules>);

#[uniffi::export]
impl PluralRules {
    #[uniffi::constructor]
    pub fn new(locales: Vec<String>, options: PluralRulesOptions) -> Result<Arc<Self>> {
        Ok(Arc::new(Self(tf::plural_rules(&locales, &options)?)))
    }

    pub fn select(&self, value: f64) -> Result<String> {
        Ok(self.0.select(&tf::NumberInput::Float(value))?)
    }

    pub fn select_decimal(&self, value: String) -> Result<String> {
        Ok(self.0.select(&tf::NumberInput::Decimal(value))?)
    }

    pub fn select_many(&self, values: Vec<f64>) -> Result<Vec<String>> {
        values.into_iter().map(|v| self.select(v)).collect()
    }

    /// `selectRange(start, end)`.
    pub fn select_range(&self, start: f64, end: f64) -> Result<String> {
        Ok(self
            .0
            .select_range(&tf::NumberInput::Float(start), &tf::NumberInput::Float(end))?)
    }

    pub fn select_range_decimal(&self, start: String, end: String) -> Result<String> {
        Ok(self.0.select_range(
            &tf::NumberInput::Decimal(start),
            &tf::NumberInput::Decimal(end),
        )?)
    }

    pub fn resolved_options(&self) -> ResolvedPluralRulesOptions {
        self.0.resolved_options().clone()
    }
}

/// `Intl.ListFormat`.
#[derive(Debug, uniffi::Object)]
pub struct ListFormat(Arc<tf::ListFormat>);

#[uniffi::export]
impl ListFormat {
    #[uniffi::constructor]
    pub fn new(locales: Vec<String>, options: ListFormatOptions) -> Result<Arc<Self>> {
        Ok(Arc::new(Self(tf::list_format(&locales, &options)?)))
    }

    pub fn format(&self, items: Vec<String>) -> String {
        self.0.format(&items)
    }

    pub fn format_to_parts(&self, items: Vec<String>) -> Vec<FormatPart> {
        self.0.format_to_parts(&items)
    }

    pub fn resolved_options(&self) -> ResolvedListFormatOptions {
        self.0.resolved_options().clone()
    }
}

/// `Intl.RelativeTimeFormat`.
#[derive(Debug, uniffi::Object)]
pub struct RelativeTimeFormat(Arc<tf::RelativeTimeFormat>);

#[uniffi::export]
impl RelativeTimeFormat {
    #[uniffi::constructor]
    pub fn new(locales: Vec<String>, options: RelativeTimeFormatOptions) -> Result<Arc<Self>> {
        Ok(Arc::new(Self(tf::relative_time_format(
            &locales, &options,
        )?)))
    }

    pub fn format(&self, value: f64, unit: String) -> Result<String> {
        Ok(self.0.format(&tf::NumberInput::Float(value), &unit)?)
    }

    pub fn format_to_parts(&self, value: f64, unit: String) -> Result<Vec<FormatPart>> {
        Ok(self
            .0
            .format_to_parts(&tf::NumberInput::Float(value), &unit)?)
    }

    pub fn resolved_options(&self) -> ResolvedRelativeTimeFormatOptions {
        self.0.resolved_options().clone()
    }
}

#[uniffi::remote(Record)]
struct DurationFormatOptions {
    pub numbering_system: Option<String>,
    pub style: Option<String>,
    pub years: Option<String>,
    pub years_display: Option<String>,
    pub months: Option<String>,
    pub months_display: Option<String>,
    pub weeks: Option<String>,
    pub weeks_display: Option<String>,
    pub days: Option<String>,
    pub days_display: Option<String>,
    pub hours: Option<String>,
    pub hours_display: Option<String>,
    pub minutes: Option<String>,
    pub minutes_display: Option<String>,
    pub seconds: Option<String>,
    pub seconds_display: Option<String>,
    pub milliseconds: Option<String>,
    pub milliseconds_display: Option<String>,
    pub microseconds: Option<String>,
    pub microseconds_display: Option<String>,
    pub nanoseconds: Option<String>,
    pub nanoseconds_display: Option<String>,
    pub fractional_digits: Option<u32>,
}

#[uniffi::remote(Record)]
struct ResolvedDurationFormatOptions {
    pub locale: String,
    pub numbering_system: String,
    pub style: String,
    pub years: String,
    pub years_display: String,
    pub months: String,
    pub months_display: String,
    pub weeks: String,
    pub weeks_display: String,
    pub days: String,
    pub days_display: String,
    pub hours: String,
    pub hours_display: String,
    pub minutes: String,
    pub minutes_display: String,
    pub seconds: String,
    pub seconds_display: String,
    pub milliseconds: String,
    pub milliseconds_display: String,
    pub microseconds: String,
    pub microseconds_display: String,
    pub nanoseconds: String,
    pub nanoseconds_display: String,
    pub fractional_digits: Option<u32>,
}

#[uniffi::remote(Record)]
struct DurationRecord {
    pub years: f64,
    pub months: f64,
    pub weeks: f64,
    pub days: f64,
    pub hours: f64,
    pub minutes: f64,
    pub seconds: f64,
    pub milliseconds: f64,
    pub microseconds: f64,
    pub nanoseconds: f64,
}

/// `Intl.DurationFormat`.
#[derive(Debug, uniffi::Object)]
pub struct DurationFormat(Arc<tf::DurationFormat>);

#[uniffi::export]
impl DurationFormat {
    #[uniffi::constructor]
    pub fn new(locales: Vec<String>, options: DurationFormatOptions) -> Result<Arc<Self>> {
        Ok(Arc::new(Self(tf::duration_format(&locales, &options)?)))
    }

    pub fn format(&self, duration: DurationRecord) -> Result<String> {
        Ok(self.0.format(&duration)?)
    }

    pub fn format_to_parts(&self, duration: DurationRecord) -> Result<Vec<FormatPart>> {
        Ok(self.0.format_to_parts(&duration)?)
    }

    pub fn resolved_options(&self) -> ResolvedDurationFormatOptions {
        self.0.resolved_options().clone()
    }
}

#[uniffi::remote(Record)]
struct MessageFormatOptions {
    pub ignore_tag: Option<bool>,
    pub number_formats: Vec<MessageNumberStyle>,
    pub date_formats: Vec<MessageDateTimeStyle>,
    pub time_formats: Vec<MessageDateTimeStyle>,
}

#[uniffi::remote(Record)]
struct MessageNumberStyle {
    pub name: String,
    pub options: NumberFormatOptions,
}

#[uniffi::remote(Record)]
struct MessageDateTimeStyle {
    pub name: String,
    pub options: DateTimeFormatOptions,
}

#[uniffi::remote(Record)]
struct ResolvedMessageFormatOptions {
    pub locale: String,
}

#[uniffi::remote(Record)]
struct MessagePart {
    pub kind: String,
    pub value: String,
    pub name: Option<String>,
}

/// One argument value for a message: `kind` is `"number"` (a JavaScript number as
/// `String(n)`, or `"-0"`), `"decimal"` (a bigint or exact decimal string), `"date"` (epoch
/// milliseconds as a number string) or `"string"`.
#[derive(Debug, uniffi::Record)]
pub struct MessageArgument {
    pub name: String,
    pub kind: String,
    pub value: String,
}

fn parse_number(kind: &str, s: &str) -> Result<f64> {
    match s {
        "NaN" => Ok(f64::NAN),
        "Infinity" => Ok(f64::INFINITY),
        "-Infinity" => Ok(f64::NEG_INFINITY),
        _ => s.parse().map_err(|_| FormatError::Type {
            message: format!("Message argument of kind {kind} isn't a number: {s}"),
        }),
    }
}

impl TryFrom<MessageArgument> for tf::MessageArgument {
    type Error = FormatError;

    fn try_from(a: MessageArgument) -> Result<Self> {
        let value = match a.kind.as_str() {
            "number" => tf::MessageValue::Number(parse_number(&a.kind, &a.value)?),
            "date" => tf::MessageValue::Date(parse_number(&a.kind, &a.value)?),
            "decimal" => tf::MessageValue::Decimal(a.value),
            "string" => tf::MessageValue::String(a.value),
            k => {
                return Err(FormatError::Type {
                    message: format!("Unknown message argument kind {k}"),
                });
            }
        };
        Ok(Self {
            name: a.name,
            value,
        })
    }
}

fn arguments(values: Vec<MessageArgument>) -> Result<Vec<tf::MessageArgument>> {
    values.into_iter().map(TryInto::try_into).collect()
}

/// An ICU `MessageFormat` message, parsed once. Instances for equal messages, locales and options
/// share one parsed message.
#[derive(Debug, uniffi::Object)]
pub struct MessageFormat(Arc<tf::MessageFormat>);

#[uniffi::export]
impl MessageFormat {
    #[uniffi::constructor]
    pub fn new(
        message: String,
        locales: Vec<String>,
        options: MessageFormatOptions,
    ) -> Result<Arc<Self>> {
        Ok(Arc::new(Self(tf::message_format(
            &message, &locales, &options,
        )?)))
    }

    pub fn format(&self, values: Vec<MessageArgument>) -> Result<String> {
        Ok(self.0.format(&arguments(values)?)?)
    }

    pub fn format_to_parts(&self, values: Vec<MessageArgument>) -> Result<Vec<MessagePart>> {
        Ok(self.0.format_to_parts(&arguments(values)?)?)
    }

    pub fn resolved_options(&self) -> ResolvedMessageFormatOptions {
        self.0.resolved_options().clone()
    }
}

#[uniffi::remote(Record)]
struct DisplayNamesOptions {
    pub kind: Option<String>,
    pub style: Option<String>,
    pub fallback: Option<String>,
    pub language_display: Option<String>,
}

#[uniffi::remote(Record)]
struct ResolvedDisplayNamesOptions {
    pub locale: String,
    pub style: String,
    pub kind: String,
    pub fallback: String,
    pub language_display: Option<String>,
}

/// `Intl.DisplayNames`.
#[derive(Debug, uniffi::Object)]
pub struct DisplayNames(Arc<tf::DisplayNames>);

#[uniffi::export]
impl DisplayNames {
    #[uniffi::constructor]
    pub fn new(locales: Vec<String>, options: DisplayNamesOptions) -> Result<Arc<Self>> {
        Ok(Arc::new(Self(tf::display_names(&locales, &options)?)))
    }

    /// The name, or `None` for `undefined` (no name and `fallback: "none"`).
    pub fn of(&self, code: String) -> Result<Option<String>> {
        Ok(self.0.of(&code)?)
    }

    pub fn resolved_options(&self) -> ResolvedDisplayNamesOptions {
        self.0.resolved_options().clone()
    }
}

#[uniffi::remote(Record)]
struct CollatorOptions {
    pub usage: Option<String>,
    pub sensitivity: Option<String>,
    pub ignore_punctuation: Option<bool>,
    pub collation: Option<String>,
    pub numeric: Option<bool>,
    pub case_first: Option<String>,
}

#[uniffi::remote(Record)]
struct ResolvedCollatorOptions {
    pub locale: String,
    pub usage: String,
    pub sensitivity: String,
    pub ignore_punctuation: bool,
    pub collation: String,
    pub numeric: bool,
    pub case_first: String,
}

/// `Intl.Collator`.
#[derive(Debug, uniffi::Object)]
pub struct Collator(Arc<tf::Collator>);

#[uniffi::export]
impl Collator {
    #[uniffi::constructor]
    pub fn new(locales: Vec<String>, options: CollatorOptions) -> Result<Arc<Self>> {
        Ok(Arc::new(Self(tf::collator(&locales, &options)?)))
    }

    /// -1, 0 or 1.
    pub fn compare(&self, x: String, y: String) -> i8 {
        self.0.compare(&x, &y)
    }

    pub fn resolved_options(&self) -> ResolvedCollatorOptions {
        self.0.resolved_options().clone()
    }
}

#[uniffi::remote(Record)]
struct SegmenterOptions {
    pub granularity: Option<String>,
}

#[uniffi::remote(Record)]
struct ResolvedSegmenterOptions {
    pub locale: String,
    pub granularity: String,
}

#[uniffi::remote(Record)]
struct Segments {
    pub boundaries: Vec<u32>,
    pub word_like: Vec<bool>,
}

/// `Intl.Segmenter`. `segment` returns every boundary (UTF-16 offsets) in one call; the
/// TypeScript `Segments` object is built over them.
#[derive(Debug, uniffi::Object)]
pub struct Segmenter(Arc<tf::Segmenter>);

#[uniffi::export]
impl Segmenter {
    #[uniffi::constructor]
    pub fn new(locales: Vec<String>, options: SegmenterOptions) -> Result<Arc<Self>> {
        Ok(Arc::new(Self(tf::segmenter(&locales, &options)?)))
    }

    pub fn segment(&self, input: String) -> Segments {
        self.0.segment(&input)
    }

    pub fn resolved_options(&self) -> ResolvedSegmenterOptions {
        self.0.resolved_options().clone()
    }
}
