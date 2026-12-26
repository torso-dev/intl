//! `Intl.DurationFormat` (ECMA-402 2025, §15).
//!
//! Built the way the specification is written: each unit is laid out by an `Intl.NumberFormat`
//! (unit style for `long`/`short`/`narrow`, plain digits for `numeric`/`2-digit`) and the pieces
//! are joined by an `Intl.ListFormat` of type `unit`. The digital clock's separator and whether
//! hours always take two digits come from CLDR's `durationUnit` patterns (`h:mm:ss`).
//!
//! All arithmetic is exact: sub-second units folded into a `fractional` seconds value are summed
//! as integers of nanoseconds and handed to the number formatter as a decimal string.

use std::sync::{Arc, OnceLock};

use icu_experimental::duration::provider::UnitsDurationDigitalV1;
use icu_locale::Locale;
use icu_provider::buf::AsDeserializingBufferProvider;
use icu_provider::prelude::*;

use crate::cache;
use crate::data;
use crate::error::{FormatError, Result, range};
use crate::list::ListFormatOptions;
use crate::number::{NumberFormat, NumberFormatOptions, NumberInput};
use crate::parts::FormatPart;

/// The options bag of `new Intl.DurationFormat(locales, options)`. Unset fields take ECMA-402's
/// defaults, which depend on `style` and on the unit before.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct DurationFormatOptions {
    pub numbering_system: Option<String>,
    /// `"long"`, `"short"` (default), `"narrow"` or `"digital"`.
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
    /// 0–9 digits after the seconds' (or smallest non-fractional unit's) decimal separator.
    pub fractional_digits: Option<u32>,
}

/// `resolvedOptions()`, in the property order `Intl` reports. Unit styles are as resolved, with
/// `"fractional"` reported as `"numeric"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedDurationFormatOptions {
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

/// A Duration Record: integral amounts of each unit, all of one sign. Fields are `f64` because
/// that's what crosses from JavaScript; `format` rejects non-integral, mixed-sign or out-of-range
/// records with a `RangeError`, as `ToDurationRecord` does.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DurationRecord {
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

/// The Duration Unit Options Record's `[[Style]]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Long,
    Short,
    Narrow,
    Numeric,
    TwoDigit,
    Fractional,
}

impl Style {
    fn name(self) -> &'static str {
        match self {
            Self::Long => "long",
            Self::Short => "short",
            Self::Narrow => "narrow",
            Self::Numeric | Self::Fractional => "numeric",
            Self::TwoDigit => "2-digit",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "long" => Self::Long,
            "short" => Self::Short,
            "narrow" => Self::Narrow,
            "numeric" => Self::Numeric,
            "2-digit" => Self::TwoDigit,
            _ => return None,
        })
    }

    fn is_numeric(self) -> bool {
        matches!(self, Self::Numeric | Self::TwoDigit)
    }
}

#[derive(Debug, Clone, Copy)]
struct UnitOptions {
    style: Style,
    always: bool,
}

/// ECMA-402 Table 21's rows: option name, `NumberFormat` unit, styles accepted, digital default.
const UNITS: [(&str, &str, &[&str], Style); 10] = [
    ("years", "year", &["long", "short", "narrow"], Style::Short),
    (
        "months",
        "month",
        &["long", "short", "narrow"],
        Style::Short,
    ),
    ("weeks", "week", &["long", "short", "narrow"], Style::Short),
    ("days", "day", &["long", "short", "narrow"], Style::Short),
    (
        "hours",
        "hour",
        &["long", "short", "narrow", "numeric", "2-digit"],
        Style::Numeric,
    ),
    (
        "minutes",
        "minute",
        &["long", "short", "narrow", "numeric", "2-digit"],
        Style::Numeric,
    ),
    (
        "seconds",
        "second",
        &["long", "short", "narrow", "numeric", "2-digit"],
        Style::Numeric,
    ),
    (
        "milliseconds",
        "millisecond",
        &["long", "short", "narrow", "numeric"],
        Style::Numeric,
    ),
    (
        "microseconds",
        "microsecond",
        &["long", "short", "narrow", "numeric"],
        Style::Numeric,
    ),
    (
        "nanoseconds",
        "nanosecond",
        &["long", "short", "narrow", "numeric"],
        Style::Numeric,
    ),
];

const HOURS: usize = 4;
const MINUTES: usize = 5;
const SECONDS: usize = 6;
const MILLISECONDS: usize = 7;

/// Lazily built number formatters for one unit: with the sign shown, and with `signDisplay: never`.
type Formatters = [OnceLock<Arc<NumberFormat>>; 2];

/// A compiled `Intl.DurationFormat`.
#[derive(Debug)]
pub struct DurationFormat {
    resolved: ResolvedDurationFormatOptions,
    /// The resolved locale, handed to every inner `NumberFormat` and `ListFormat`.
    locale: String,
    style: String,
    units: [UnitOptions; 10],
    fractional_digits: Option<u32>,
    hour_minute_separator: String,
    minute_second_separator: String,
    formatters: [Formatters; 10],
}

fn pick<'a>(name: &str, value: Option<&'a str>, allowed: &[&'a str]) -> Result<Option<&'a str>> {
    match value {
        None => Ok(None),
        Some(v) => allowed
            .iter()
            .find(|a| **a == v)
            .copied()
            .map(Some)
            .ok_or_else(|| {
                range(format!(
                    "Value {v} out of range for Intl.DurationFormat options property {name}"
                ))
            }),
    }
}

/// The CLDR digital-clock data: `(separator, two-digit hours)`. Locales without a `durationUnit`
/// pattern fall back to root's `h:mm:ss`.
fn digital_format(locale: &Locale) -> Result<(String, bool)> {
    let provider = data::provider()?;
    let response: core::result::Result<DataResponse<UnitsDurationDigitalV1>, DataError> =
        provider.as_deserializing().load(DataRequest {
            id: DataIdentifierBorrowed::for_locale(&DataLocale::from(locale)),
            ..Default::default()
        });
    match response {
        Ok(r) => {
            let d = r.payload.get();
            Ok((d.separator.to_string(), d.hms_padding.h >= 2))
        }
        Err(e) if e.kind == DataErrorKind::IdentifierNotFound => Ok((":".to_owned(), false)),
        Err(e) => Err(e.into()),
    }
}

impl DurationFormat {
    /// `new Intl.DurationFormat(locales, options)`.
    #[allow(clippy::too_many_lines)]
    pub fn new(locales: &[String], options: &DurationFormatOptions) -> Result<Self> {
        data::require("durations")?;
        let o = options;
        // ResolveOptions with « "nu" »: the same negotiation (and numberingSystem validation)
        // as Intl.NumberFormat, which every unit is formatted with anyway.
        let base = cache::number_format(
            locales,
            &NumberFormatOptions {
                numbering_system: o.numbering_system.clone(),
                ..Default::default()
            },
        )?;
        let base = base.resolved_options();
        let locale_tag = base.locale.clone();
        let numbering_system = base.numbering_system.clone();
        let locale: Locale = locale_tag
            .parse()
            .map_err(|_| FormatError::Data(format!("unparsable resolved locale {locale_tag}")))?;
        let (separator, two_digit_hours) = digital_format(&locale)?;

        let style = pick(
            "style",
            o.style.as_deref(),
            &["long", "short", "narrow", "digital"],
        )?
        .unwrap_or("short");
        let given = [
            (&o.years, &o.years_display),
            (&o.months, &o.months_display),
            (&o.weeks, &o.weeks_display),
            (&o.days, &o.days_display),
            (&o.hours, &o.hours_display),
            (&o.minutes, &o.minutes_display),
            (&o.seconds, &o.seconds_display),
            (&o.milliseconds, &o.milliseconds_display),
            (&o.microseconds, &o.microseconds_display),
            (&o.nanoseconds, &o.nanoseconds_display),
        ];
        let base_style = Style::parse(style);
        let mut prev: Option<Style> = None;
        let mut units = [UnitOptions {
            style: Style::Short,
            always: false,
        }; 10];
        for (i, ((name, _, styles, digital_base), (unit_style, unit_display))) in
            UNITS.iter().zip(given).enumerate()
        {
            let unit_options = unit_options(
                i,
                name,
                (unit_style.as_deref(), unit_display.as_deref()),
                (styles, *digital_base),
                base_style,
                prev,
                two_digit_hours,
            )?;
            units[i] = unit_options;
            if (HOURS..=MILLISECONDS + 1).contains(&i) {
                prev = Some(unit_options.style);
            }
        }
        let fractional_digits = match o.fractional_digits {
            Some(v) if v > 9 => {
                return Err(range("fractionalDigits value is out of range."));
            }
            v => v,
        };

        let st = |i: usize| units[i].style.name().to_owned();
        let dp = |i: usize| if units[i].always { "always" } else { "auto" }.to_owned();
        let resolved = ResolvedDurationFormatOptions {
            locale: locale_tag.clone(),
            numbering_system,
            style: style.to_owned(),
            years: st(0),
            years_display: dp(0),
            months: st(1),
            months_display: dp(1),
            weeks: st(2),
            weeks_display: dp(2),
            days: st(3),
            days_display: dp(3),
            hours: st(4),
            hours_display: dp(4),
            minutes: st(5),
            minutes_display: dp(5),
            seconds: st(6),
            seconds_display: dp(6),
            milliseconds: st(7),
            milliseconds_display: dp(7),
            microseconds: st(8),
            microseconds_display: dp(8),
            nanoseconds: st(9),
            nanoseconds_display: dp(9),
            fractional_digits,
        };
        Ok(Self {
            resolved,
            locale: locale_tag,
            style: style.to_owned(),
            units,
            fractional_digits,
            hour_minute_separator: separator.clone(),
            minute_second_separator: separator,
            formatters: Default::default(),
        })
    }

    pub fn resolved_options(&self) -> &ResolvedDurationFormatOptions {
        &self.resolved
    }

    /// `format(duration)`.
    pub fn format(&self, duration: &DurationRecord) -> Result<String> {
        Ok(self
            .format_to_parts(duration)?
            .into_iter()
            .map(|p| p.value)
            .collect())
    }

    /// `formatToParts(duration)`: number parts carry the singular `unit` they belong to; the list
    /// and clock separators don't.
    pub fn format_to_parts(&self, duration: &DurationRecord) -> Result<Vec<FormatPart>> {
        let values = validate(duration)?;
        self.partition(&values)
    }

    /// `PartitionDurationFormatPattern`.
    fn partition(&self, values: &[i128; 10]) -> Result<Vec<FormatPart>> {
        let negative = values.iter().find(|v| **v != 0).is_some_and(|v| *v < 0);
        let mut result: Vec<Vec<FormatPart>> = Vec::new();
        let mut sign_displayed = true;
        for (i, &(_, nf_unit, _, _)) in UNITS.iter().enumerate() {
            let UnitOptions { style, always } = self.units[i];
            if style.is_numeric() {
                let numeric = self.numeric_units(values, i, sign_displayed, negative)?;
                if !numeric.is_empty() {
                    result.push(numeric);
                }
                break;
            }
            let next_fractional = self.next_fractional(i);
            let value = if next_fractional {
                self.with_fraction(values, i)
            } else {
                Fixed::integer(values[i])
            };
            if always || !value.is_zero() {
                let signed = sign_displayed;
                sign_displayed = false;
                let nf = self.formatter(i, signed, next_fractional)?;
                let input = value.to_input(signed && negative);
                let parts = nf.format_to_parts(&input)?;
                result.push(with_unit(parts, nf_unit));
            }
            if next_fractional {
                break;
            }
        }
        self.list_parts(result)
    }

    /// `NextUnitFractional`.
    fn next_fractional(&self, i: usize) -> bool {
        (SECONDS..=MILLISECONDS + 1).contains(&i) && self.units[i + 1].style == Style::Fractional
    }

    /// The unit's value plus `ComputeFractionalDigits`: the fractional-style units below it.
    fn with_fraction(&self, values: &[i128; 10], i: usize) -> Fixed {
        let mut scaled = values[i];
        let mut scale = 0u32;
        for (j, v) in values.iter().enumerate().skip(i + 1) {
            if self.units[j].style != Style::Fractional {
                break;
            }
            // Every row below is fractional too (ValidateDurationUnitStyle), so each adds three
            // decimal places. Bounded by IsValidDuration, so this can't overflow an i128.
            scaled = scaled.saturating_mul(1000).saturating_add(*v);
            scale += 3;
        }
        Fixed { scaled, scale }
    }

    /// `FormatNumericUnits`, from `first` (hours, minutes or seconds).
    fn numeric_units(
        &self,
        values: &[i128; 10],
        first: usize,
        mut sign_displayed: bool,
        negative: bool,
    ) -> Result<Vec<FormatPart>> {
        let mut out = Vec::new();
        let hours = values[HOURS];
        let minutes = values[MINUTES];
        let seconds = if values[MILLISECONDS..].iter().any(|v| *v != 0) {
            self.with_fraction(values, SECONDS)
        } else {
            Fixed::integer(values[SECONDS])
        };
        let hours_formatted = first == HOURS && (hours != 0 || self.units[HOURS].always);
        let seconds_formatted = !seconds.is_zero() || self.units[SECONDS].always;
        let minutes_formatted = (first == HOURS || first == MINUTES)
            && ((hours_formatted && seconds_formatted)
                || minutes != 0
                || self.units[MINUTES].always);
        if hours_formatted {
            let nf = self.formatter(HOURS, sign_displayed, false)?;
            let input = Fixed::integer(hours).to_input(sign_displayed && negative);
            out.extend(with_unit(nf.format_to_parts(&input)?, "hour"));
            sign_displayed = false;
        }
        if minutes_formatted {
            if hours_formatted {
                out.push(FormatPart::new(
                    "literal",
                    self.hour_minute_separator.as_str(),
                ));
            }
            let nf = self.formatter(MINUTES, sign_displayed, false)?;
            let input = Fixed::integer(minutes).to_input(sign_displayed && negative);
            out.extend(with_unit(nf.format_to_parts(&input)?, "minute"));
            sign_displayed = false;
        }
        if seconds_formatted {
            if minutes_formatted {
                out.push(FormatPart::new(
                    "literal",
                    self.minute_second_separator.as_str(),
                ));
            }
            let nf = self.formatter(SECONDS, sign_displayed, true)?;
            // FormatNumericUnits only turns hours and minutes into negative zero, not seconds.
            let input = seconds.to_input(false);
            out.extend(with_unit(nf.format_to_parts(&input)?, "second"));
        }
        Ok(out)
    }

    /// The number formatter for unit `i`, built on first use and shared through the cache.
    fn formatter(&self, i: usize, signed: bool, fractional: bool) -> Result<Arc<NumberFormat>> {
        let slot = &self.formatters[i][usize::from(!signed)];
        if let Some(nf) = slot.get() {
            return Ok(Arc::clone(nf));
        }
        let style = self.units[i].style;
        let mut o = NumberFormatOptions {
            numbering_system: Some(self.resolved.numbering_system.clone()),
            sign_display: (!signed).then(|| "never".to_owned()),
            ..Default::default()
        };
        if style.is_numeric() {
            // FormatNumericHours/Minutes/Seconds.
            if style == Style::TwoDigit {
                o.minimum_integer_digits = Some(2);
            }
            o.use_grouping = Some("false".to_owned());
        } else {
            o.style = Some("unit".to_owned());
            o.unit = Some(UNITS[i].1.to_owned());
            o.unit_display = Some(style.name().to_owned());
        }
        if fractional {
            let (min, max) = self.fractional_digits.map_or((0, 9), |d| (d, d));
            o.minimum_fraction_digits = Some(min);
            o.maximum_fraction_digits = Some(max);
            o.rounding_mode = Some("trunc".to_owned());
        }
        let nf = cache::number_format(core::slice::from_ref(&self.locale), &o)?;
        Ok(Arc::clone(slot.get_or_init(|| nf)))
    }

    /// `ListFormatParts`: joins each unit's parts with a `unit` list, keeping the number parts.
    fn list_parts(&self, partitioned: Vec<Vec<FormatPart>>) -> Result<Vec<FormatPart>> {
        let style = if self.style == "digital" {
            "short"
        } else {
            self.style.as_str()
        };
        let lf = cache::list_format(
            core::slice::from_ref(&self.locale),
            &ListFormatOptions {
                kind: Some("unit".to_owned()),
                style: Some(style.to_owned()),
            },
        )?;
        let strings: Vec<String> = partitioned
            .iter()
            .map(|parts| parts.iter().map(|p| p.value.as_str()).collect())
            .collect();
        let mut elements = partitioned.into_iter();
        let mut out = Vec::new();
        for part in lf.format_to_parts(&strings) {
            if part.kind == "element" {
                out.extend(elements.next().unwrap_or_default());
            } else {
                out.push(FormatPart::new("literal", part.value));
            }
        }
        Ok(out)
    }
}

/// `GetDurationUnitOptions`, with `ValidateDurationUnitStyle`.
fn unit_options(
    i: usize,
    name: &str,
    (style_option, display_option): (Option<&str>, Option<&str>),
    (styles, digital_base): (&[&str], Style),
    base_style: Option<Style>,
    prev: Option<Style>,
    two_digit_hours: bool,
) -> Result<UnitOptions> {
    let explicit = pick(name, style_option, styles)?.and_then(Style::parse);
    let is_fractional_unit = i > SECONDS;
    let prev_numeric = matches!(
        prev,
        Some(Style::Fractional | Style::Numeric | Style::TwoDigit)
    );
    let (mut style, mut display_default) = match explicit {
        Some(s) => (s, true),
        // `None` is the "digital" base style.
        None if base_style.is_none() => (digital_base, (HOURS..=SECONDS).contains(&i)),
        None if prev_numeric => (Style::Numeric, i == MINUTES || i == SECONDS),
        None => (base_style.unwrap_or(Style::Short), false),
    };
    if style == Style::Numeric && is_fractional_unit {
        style = Style::Fractional;
        display_default = false;
    }
    let display_name = format!("{name}Display");
    let always = match pick(&display_name, display_option, &["auto", "always"])? {
        Some(d) => d == "always",
        None => display_default,
    };
    // ValidateDurationUnitStyle.
    if always && style == Style::Fractional {
        return Err(range(format!(
            "{display_name} can't be \"always\" when {name} is \"numeric\""
        )));
    }
    if prev == Some(Style::Fractional) && style != Style::Fractional {
        return Err(range(format!(
            "{name} must be \"numeric\" after a numeric smaller-than-seconds unit"
        )));
    }
    if matches!(prev, Some(Style::Numeric | Style::TwoDigit))
        && !matches!(style, Style::Fractional | Style::Numeric | Style::TwoDigit)
    {
        return Err(range(format!(
            "{name} must be \"numeric\" or \"2-digit\" after a numeric unit, not \"{}\"",
            style.name()
        )));
    }
    if i == HOURS && two_digit_hours && style.is_numeric() {
        style = Style::TwoDigit;
    }
    if (i == MINUTES || i == SECONDS) && matches!(prev, Some(Style::Numeric | Style::TwoDigit)) {
        style = Style::TwoDigit;
    }
    Ok(UnitOptions { style, always })
}

/// A non-negative-scale exact decimal: `scaled / 10^scale`.
#[derive(Debug, Clone, Copy)]
struct Fixed {
    scaled: i128,
    scale: u32,
}

impl Fixed {
    fn integer(v: i128) -> Self {
        Self {
            scaled: v,
            scale: 0,
        }
    }

    fn is_zero(self) -> bool {
        self.scaled == 0
    }

    /// The decimal string the number formatter takes; `negative_zero` writes zero as `-0`.
    fn to_input(self, negative_zero: bool) -> NumberInput {
        let digits = self.scaled.unsigned_abs().to_string();
        let sign = if self.scaled < 0 || (self.scaled == 0 && negative_zero) {
            "-"
        } else {
            ""
        };
        let scale = self.scale as usize;
        let text = if scale == 0 {
            format!("{sign}{digits}")
        } else {
            let padded = format!("{digits:0>width$}", width = scale + 1);
            let (int, frac) = padded.split_at(padded.len() - scale);
            format!("{sign}{int}.{frac}")
        };
        NumberInput::Decimal(text)
    }
}

fn with_unit(parts: Vec<FormatPart>, unit: &str) -> Vec<FormatPart> {
    parts
        .into_iter()
        .map(|mut p| {
            p.unit = Some(unit.to_owned());
            p
        })
        .collect()
}

/// 2^53 seconds in nanoseconds: `IsValidDuration`'s bound on the time units' total.
const MAX_NANOSECONDS: i128 = (1i128 << 53) * 1_000_000_000;
/// Nanoseconds per unit, for days down to nanoseconds.
const NANOS: [i128; 7] = [
    86_400_000_000_000,
    3_600_000_000_000,
    60_000_000_000,
    1_000_000_000,
    1_000_000,
    1_000,
    1,
];

/// `ToIntegerIfIntegral` on each field, then `IsValidDuration`. Returns the fields as exact integers.
fn validate(d: &DurationRecord) -> Result<[i128; 10]> {
    let fields = [
        d.years,
        d.months,
        d.weeks,
        d.days,
        d.hours,
        d.minutes,
        d.seconds,
        d.milliseconds,
        d.microseconds,
        d.nanoseconds,
    ];
    let invalid = || range("Invalid duration value");
    let mut sign = 0i8;
    let mut out = [0i128; 10];
    for (slot, v) in out.iter_mut().zip(fields) {
        if !v.is_finite() {
            return Err(invalid());
        }
        if v.fract() != 0.0 {
            return Err(range(format!("{v} is not an integral number")));
        }
        if v < 0.0 {
            if sign > 0 {
                return Err(range("Duration fields must all have the same sign"));
            }
            sign = -1;
        } else if v > 0.0 {
            if sign < 0 {
                return Err(range("Duration fields must all have the same sign"));
            }
            sign = 1;
        }
        // Anything this large overflows the bounds below whatever its unit (1e25 ns is past
        // 2^53 s), so it's rejected before converting; everything smaller converts exactly.
        if v.abs() >= 1e25 {
            return Err(invalid());
        }
        #[allow(clippy::cast_possible_truncation)]
        let n = v as i128;
        *slot = n;
    }
    if out[..3].iter().any(|v| v.unsigned_abs() >= 1u128 << 32) {
        return Err(invalid());
    }
    let mut total: i128 = 0;
    for (v, unit) in out[3..].iter().zip(NANOS) {
        total = v
            .checked_mul(unit)
            .and_then(|x| total.checked_add(x))
            .ok_or_else(invalid)?;
    }
    if total.abs() >= MAX_NANOSECONDS {
        return Err(invalid());
    }
    Ok(out)
}
