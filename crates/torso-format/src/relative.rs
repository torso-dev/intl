//! `Intl.RelativeTimeFormat`.

use std::sync::OnceLock;

use fixed_decimal::{Decimal, Sign};
use icu_experimental::relativetime::options::Numeric;
use icu_experimental::relativetime::{RelativeTimeFormatter, RelativeTimeFormatterOptions};
use icu_locale::Locale;
use writeable::Writeable;

use crate::data;
use crate::error::{FormatError, Result, range};
use crate::locale as loc;
use crate::number::{NumberFormat, NumberFormatOptions, NumberInput};
use crate::parts::{self, FormatPart};

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct RelativeTimeFormatOptions {
    pub numbering_system: Option<String>,
    /// `"long"` (default), `"short"` or `"narrow"`.
    pub style: Option<String>,
    /// `"always"` (default) or `"auto"` ("yesterday", "next week").
    pub numeric: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRelativeTimeFormatOptions {
    pub locale: String,
    pub style: String,
    pub numeric: String,
    pub numbering_system: String,
}

const UNITS: [&str; 8] = [
    "second", "minute", "hour", "day", "week", "month", "quarter", "year",
];

/// A compiled `Intl.RelativeTimeFormat`. Each unit's formatter is built on first use.
#[derive(Debug)]
pub struct RelativeTimeFormat {
    locale: Locale,
    style: &'static str,
    options: RelativeTimeFormatterOptions,
    units: [OnceLock<RelativeTimeFormatter>; 8],
    numbers: NumberFormat,
    resolved: ResolvedRelativeTimeFormatOptions,
}

impl RelativeTimeFormat {
    pub fn new(locales: &[String], options: &RelativeTimeFormatOptions) -> Result<Self> {
        data::require("relative")?;
        let mut locale = loc::resolve(locales, &[icu_locale::extensions::unicode::key!("nu")])?;
        if let Some(nu) = options.numbering_system.as_deref() {
            loc::set_keyword(
                &mut locale,
                icu_locale::extensions::unicode::key!("nu"),
                Some(nu),
            )?;
        }
        let style = match options.style.as_deref() {
            None | Some("long") => "long",
            Some("short") => "short",
            Some("narrow") => "narrow",
            Some(v) => {
                return Err(range(format!(
                    "Value {v} out of range for Intl.RelativeTimeFormat options property style"
                )));
            }
        };
        let (numeric_name, numeric) = match options.numeric.as_deref() {
            None | Some("always") => ("always", Numeric::Always),
            Some("auto") => ("auto", Numeric::Auto),
            Some(v) => {
                return Err(range(format!(
                    "Value {v} out of range for Intl.RelativeTimeFormat options property numeric"
                )));
            }
        };
        let mut rt_options = RelativeTimeFormatterOptions::default();
        rt_options.numeric = Some(numeric);
        // Intl.RelativeTimeFormat formats its number with a default Intl.NumberFormat.
        let numbers = NumberFormat::new(&[locale.to_string()], &NumberFormatOptions::default())?;
        let resolved = ResolvedRelativeTimeFormatOptions {
            locale: locale.to_string(),
            style: style.to_owned(),
            numeric: numeric_name.to_owned(),
            numbering_system: numbers.resolved_options().numbering_system.clone(),
        };
        Ok(Self {
            locale,
            style,
            options: rt_options,
            units: Default::default(),
            numbers,
            resolved,
        })
    }

    pub fn resolved_options(&self) -> &ResolvedRelativeTimeFormatOptions {
        &self.resolved
    }

    fn formatter(&self, unit: &str) -> Result<(&RelativeTimeFormatter, &'static str)> {
        let singular = unit.strip_suffix('s').unwrap_or(unit);
        let index = UNITS
            .iter()
            .position(|u| *u == singular)
            .ok_or_else(|| range(format!("Invalid unit argument for format() '{unit}'")))?;
        let name = UNITS[index];
        if let Some(f) = self.units[index].get() {
            return Ok((f, name));
        }
        let p = data::provider()?;
        let prefs = (&self.locale).into();
        let o = self.options;
        macro_rules! build {
            ($($style:literal => [$($u:literal => $ctor:ident),*]),*) => {
                match (self.style, name) {
                    $($(($style, $u) => RelativeTimeFormatter::$ctor(p, prefs, o),)*)*
                    _ => return Err(FormatError::Data(format!("no relative-time data for {name}"))),
                }
            };
        }
        let f = build!(
            "long" => [
                "second" => try_new_long_second_with_buffer_provider, "minute" => try_new_long_minute_with_buffer_provider,
                "hour" => try_new_long_hour_with_buffer_provider, "day" => try_new_long_day_with_buffer_provider,
                "week" => try_new_long_week_with_buffer_provider, "month" => try_new_long_month_with_buffer_provider,
                "quarter" => try_new_long_quarter_with_buffer_provider, "year" => try_new_long_year_with_buffer_provider
            ],
            "short" => [
                "second" => try_new_short_second_with_buffer_provider, "minute" => try_new_short_minute_with_buffer_provider,
                "hour" => try_new_short_hour_with_buffer_provider, "day" => try_new_short_day_with_buffer_provider,
                "week" => try_new_short_week_with_buffer_provider, "month" => try_new_short_month_with_buffer_provider,
                "quarter" => try_new_short_quarter_with_buffer_provider, "year" => try_new_short_year_with_buffer_provider
            ],
            "narrow" => [
                "second" => try_new_narrow_second_with_buffer_provider, "minute" => try_new_narrow_minute_with_buffer_provider,
                "hour" => try_new_narrow_hour_with_buffer_provider, "day" => try_new_narrow_day_with_buffer_provider,
                "week" => try_new_narrow_week_with_buffer_provider, "month" => try_new_narrow_month_with_buffer_provider,
                "quarter" => try_new_narrow_quarter_with_buffer_provider, "year" => try_new_narrow_year_with_buffer_provider
            ]
        )?;
        Ok((self.units[index].get_or_init(|| f), name))
    }

    fn value(&self, value: &NumberInput) -> Result<Decimal> {
        if let NumberInput::Float(f) = value
            && !f.is_finite()
        {
            return Err(range("Invalid number value"));
        }
        self.numbers.rounded(value)
    }

    pub fn format(&self, value: &NumberInput, unit: &str) -> Result<String> {
        let (f, _) = self.formatter(unit)?;
        Ok(f.format(self.value(value)?).write_to_string().into_owned())
    }

    /// `formatToParts`. Number parts carry the singular `unit`, as in `Intl`.
    pub fn format_to_parts(&self, value: &NumberInput, unit: &str) -> Result<Vec<FormatPart>> {
        let (f, name) = self.formatter(unit)?;
        let d = self.value(value)?;
        let text = f.format(d.clone()).write_to_string().into_owned();
        let mut abs = d;
        abs.sign = Sign::None;
        let number_parts = self
            .numbers
            .format_to_parts(&NumberInput::Decimal(abs.to_string()))?;
        let number = parts::join(&number_parts);
        let mut out = Vec::new();
        match text.find(&number) {
            // "yesterday" (numeric: auto) has no number in it.
            Some(i) if !number.is_empty() => {
                parts::push(&mut out, "literal", &text[..i]);
                for mut p in number_parts {
                    p.unit = Some(name.to_owned());
                    out.push(p);
                }
                parts::push(&mut out, "literal", &text[i + number.len()..]);
            }
            _ => parts::push(&mut out, "literal", &text),
        }
        Ok(out)
    }
}
