//! `Intl.DateTimeFormat`.
//!
//! Instants are placed in their time zone with `jiff`'s bundled tz database (never the device's),
//! then formatted by ICU4X from the pack, whose zone names come from the same tz release.
//!
//! On top of ICU4X this adds what `Intl` has and ICU4X doesn't: the `h24` hour cycle, flexible
//! day periods (`dayPeriod`, "in the afternoon", from CLDR via [`crate::provider::datetime`]),
//! the full ECMAScript time range (±8.64e15 ms, years −271821 to 275760), `dateStyle` eras where
//! CLDR's pattern has one, and `formatRange` with `source`-tagged parts.

use std::sync::OnceLock;

use icu_calendar::types::RataDie;
use icu_calendar::{AnyCalendarKind, Date, Iso};
use icu_datetime::fieldbag::DateTimeFieldBag;
use icu_datetime::fieldbag::field;
use icu_datetime::fieldsets::builder::{DateFields, FieldSetBuilder, ZoneStyle};
use icu_datetime::fieldsets::enums::CompositeFieldSet;
use icu_datetime::options::{Length, TimePrecision, YearStyle};
use icu_datetime::{DateTimeFormatter, DateTimeFormatterPreferences};
use icu_decimal::DecimalFormatter;
use icu_locale::Locale;
use icu_locale::extensions::unicode::key;
use icu_provider::prelude::*;
use icu_time::zone::iana::IanaParserExtended;
use icu_time::zone::{IanaParser, UtcOffset};
use icu_time::{Time, TimeZone, TimeZoneInfo, ZonedDateTime, zone::models::AtTime};
use jiff::tz::{TimeZone as JiffZone, TimeZoneDatabase};
use writeable::Writeable;

use crate::data;
use crate::datetime_patterns::{
    Bag, GluePiece, PatternEngine, glue_length, iso_pattern, split_glue, weekday_time_pattern,
};
use crate::error::{FormatError, Result, range, type_error};
use crate::locale as loc;
use crate::parts::{self, FormatPart, Nesting};
use crate::provider::datetime::{AM, DatetimeExtrasV1, NOON, PM};

/// The options bag of `new Intl.DateTimeFormat(locales, options)`, as `Intl`'s strings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct DateTimeFormatOptions {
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

/// `resolvedOptions()`, with fields in the order ECMA-402's table lists them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedDateTimeFormatOptions {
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

/// A compiled `Intl.DateTimeFormat`.
#[derive(Debug)]
pub struct DateTimeFormat {
    resolved: ResolvedDateTimeFormatOptions,
    formatter: DateTimeFormatter<CompositeFieldSet>,
    prefs: DateTimeFormatterPreferences,
    /// The UTS #35 pattern `formatter` uses (for a 1970 date).
    pattern: String,
    /// The time fields alone, when there are date fields too (for `formatRange`).
    time_field_set: Option<CompositeFieldSet>,
    /// The fields plus a numeric date (time-only formats) or year (dates without one), for a
    /// range whose dates differ in fields the format doesn't show.
    widened_field_set: Option<CompositeFieldSet>,
    extras: Option<DataPayload<DatetimeExtrasV1>>,
    /// Built on the first `formatRange`, as most formatters never format a range.
    range: OnceLock<std::result::Result<RangeSupport, String>>,
    zone: JiffZone,
    /// The zone's ICU4X id (`usnyc`), or unknown for fixed offsets.
    icu_zone: TimeZone,
    fix: Fixups,
    /// What writes the output instead of `formatter`, where ICU4X's field sets can't express
    /// the format (see [`Render`]).
    render: Option<Render>,
    /// The ISO 8601 pattern of `widened_field_set`'s fields, for `formatRange`.
    widened_engine: Option<PatternEngine>,
}

/// Output ICU4X's `DateTimeFormatter` can't produce.
#[derive(Debug)]
enum Render {
    /// A CLDR pattern with Gregorian names: the ISO 8601 calendar, or a weekday with a time
    /// (`Ehm`).
    Pattern(PatternEngine),
    /// A weekday with a time from CLDR's pattern for it (`Ehm`); a range on one day is the
    /// weekday once and the time range, as a [`Joined`] writes it.
    WeekdayTime(PatternEngine, Box<Joined>),
    /// A date bag and a time bag joined by the locale's `dateTimeFormats` glue, as ICU's
    /// pattern generator does: ICU4X has no field sets for a year with an hour, or a date with
    /// a zone and no time, and joins its own with a fixed length's glue.
    Joined(Box<Joined>),
}

#[derive(Debug)]
struct Joined {
    date: DateTimeFormat,
    time: TimeSide,
    /// The `dateTimeFormats-atTime` glue for the date's length (en long: `{1} 'at' {0}`).
    glue: Vec<GluePiece>,
    /// The medium `dateTimeFormats` glue, which ICU's `DateIntervalFormat` joins a date and a time
    /// range with (`{1}, {0}`).
    range_glue: Vec<GluePiece>,
}

#[derive(Debug)]
enum TimeSide {
    Format(Box<DateTimeFormat>),
    /// A zone name alone (`{ year, timeZoneName }`).
    Zone(Box<PatternEngine>),
}

impl Joined {
    fn join(glue: &[GluePiece], date: &[FormatPart], time: &[FormatPart]) -> Vec<FormatPart> {
        let mut out = Vec::new();
        for piece in glue {
            match piece {
                GluePiece::Literal(l) => parts::push(&mut out, "literal", l),
                GluePiece::Date => out.extend(date.iter().cloned()),
                GluePiece::Time => out.extend(time.iter().cloned()),
            }
        }
        out
    }

    fn parts(&self, input: &Input) -> Vec<FormatPart> {
        let time = match &self.time {
            TimeSide::Format(f) => f.parts_of(input),
            TimeSide::Zone(e) => e.parts(input, &datetime_part_kind),
        };
        Self::join(&self.glue, &self.date.parts_of(input), &time)
    }

    /// The range when both dates show the same date: the date once, then the time range.
    fn range(&self, start: &Input, end: &Input) -> Result<Option<Vec<FormatPart>>> {
        let date = self.date.parts_of(start);
        if parts::join(&date) != parts::join(&self.date.parts_of(end)) {
            return Ok(None);
        }
        let time = match &self.time {
            TimeSide::Format(f) => f.range_parts(start, end)?,
            TimeSide::Zone(e) => {
                let a = e.parts(start, &datetime_part_kind);
                if parts::join(&a) != parts::join(&e.parts(end, &datetime_part_kind)) {
                    return Ok(None);
                }
                a
            }
        };
        Ok(Some(Self::join(&self.range_glue, &date, &time)))
    }
}

pub(crate) type Input = ZonedDateTime<Iso, TimeZoneInfo<AtTime>>;

/// The largest |epoch milliseconds| ECMAScript allows (±100,000,000 days).
const MAX_EPOCH_MS: f64 = 8.64e15;
const MS_PER_DAY: i64 = 86_400_000;
/// Rata Die of 1970-01-01 (R.D. 1 is 0001-01-01, proleptic Gregorian).
const UNIX_EPOCH_RD: i64 = 719_163;
/// 400 Gregorian years, in seconds: the calendar repeats exactly (weekdays and leap years), so a
/// zone's rules give the same offsets 400 years apart.
const GREGORIAN_CYCLE_S: i64 = 146_097 * 86_400;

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
                    "Value {v} out of range for Intl.DateTimeFormat options property {name}"
                ))
            }),
    }
}

fn tz_db() -> &'static TimeZoneDatabase {
    static DB: OnceLock<TimeZoneDatabase> = OnceLock::new();
    DB.get_or_init(TimeZoneDatabase::bundled)
}

fn iana_parser() -> Result<&'static IanaParser> {
    static PARSER: OnceLock<IanaParser> = OnceLock::new();
    if let Some(p) = PARSER.get() {
        return Ok(p);
    }
    let p = IanaParser::try_new_with_buffer_provider(data::provider()?)?;
    Ok(PARSER.get_or_init(|| p))
}

static DEFAULT_TIME_ZONE: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// Sets the zone used when a formatter names none. Bindings set this to the device zone at
/// start-up (only its ID comes from the device; its rules come from the bundled tz data).
pub fn set_default_time_zone(name: &str) -> Result<String> {
    let (zone, canonical) = resolve_zone(name)?;
    drop(zone);
    if let Ok(mut slot) = DEFAULT_TIME_ZONE.write() {
        *slot = Some(canonical.clone());
    }
    Ok(canonical)
}

/// The current default time zone.
pub fn default_time_zone() -> String {
    DEFAULT_TIME_ZONE
        .read()
        .ok()
        .and_then(|z| z.clone())
        .unwrap_or_else(|| "UTC".to_owned())
}

/// A zone from the pinned tz data this crate formats with: an IANA name (`Europe/London`, a
/// link such as `US/Eastern`), `UTC`, or a fixed `±HH:MM` offset. Needs no data pack, so it works
/// before [`load_pack`](crate::load_pack) on the web. Other Torso crates resolve zones through
/// this, so every product computes the same offsets from the same tz release
/// ([`TZDB_VERSION`](crate::TZDB_VERSION)).
pub fn time_zone(name: &str) -> Result<JiffZone> {
    let invalid = || range(format!("Invalid time zone specified: {name}"));
    if name.starts_with('+') || name.starts_with('-') {
        return parse_offset(name).map(JiffZone::fixed).ok_or_else(invalid);
    }
    if matches!(
        name.to_ascii_uppercase().as_str(),
        "UTC" | "ETC/UTC" | "GMT" | "ETC/GMT" | "Z"
    ) {
        return Ok(JiffZone::UTC);
    }
    tz_db().get(name).map_err(|_| invalid())
}

/// Resolves an IANA name or `±HH:MM` offset to a bundled zone and its canonical spelling.
fn resolve_zone(name: &str) -> Result<(JiffZone, String)> {
    let invalid = || range(format!("Invalid time zone specified: {name}"));
    if name.starts_with('+') || name.starts_with('-') {
        let offset: jiff::tz::Offset = parse_offset(name).ok_or_else(invalid)?;
        let total = offset.seconds();
        let sign = if total < 0 { '-' } else { '+' };
        let abs = total.unsigned_abs();
        return Ok((
            JiffZone::fixed(offset),
            format!("{sign}{:02}:{:02}", abs / 3600, (abs % 3600) / 60),
        ));
    }
    let upper = name.to_ascii_uppercase();
    if matches!(upper.as_str(), "UTC" | "ETC/UTC" | "GMT" | "ETC/GMT") {
        return Ok((JiffZone::UTC, "UTC".to_owned()));
    }
    let zone = tz_db().get(name).map_err(|_| invalid())?;
    let normalized = zone.iana_name().unwrap_or(name);
    Ok((
        zone.clone(),
        primary_zone(normalized)?.unwrap_or(normalized).to_owned(),
    ))
}

fn iana_parser_extended() -> Result<&'static IanaParserExtended<IanaParser>> {
    static PARSER: OnceLock<IanaParserExtended<IanaParser>> = OnceLock::new();
    if let Some(p) = PARSER.get() {
        return Ok(p);
    }
    let p = IanaParserExtended::try_new_with_buffer_provider(data::provider()?)?;
    Ok(PARSER.get_or_init(|| p))
}

/// ECMA-262's primary time zone identifier for an IANA name the bundled tzdb has (`resolvedOptions`
/// reports it, and `supportedValuesOf` lists only these): the zone itself, the name CLDR keeps
/// for a Link (`Asia/Calcutta` → `Asia/Kolkata`, `US/Eastern` → `America/New_York`; per-country
/// Links such as `Europe/Vatican`, which zone.tab lists, are their own), and `UTC` for UTC and
/// its aliases. `None` for a name CLDR doesn't know, which is then its own.
pub(crate) fn primary_zone(name: &str) -> Result<Option<&'static str>> {
    let parsed = iana_parser_extended()?.as_borrowed().parse(name);
    Ok(match parsed.canonical {
        "Etc/UTC" | "Etc/GMT" | "GMT" => Some("UTC"),
        // CLDR's "unknown zone", and names it doesn't have.
        "" | "Etc/Unknown" => None,
        // Only a name the bundled tzdb has under that spelling.
        c => jiff_tzdb::get(c).and_then(|(n, _)| (n == c).then_some(c)),
    })
}

fn parse_offset(s: &str) -> Option<jiff::tz::Offset> {
    let (sign, rest) = match s.as_bytes().first()? {
        b'+' => (1, &s[1..]),
        b'-' => (-1, &s[1..]),
        _ => return None,
    };
    let digits: String = rest.chars().filter(|c| *c != ':').collect();
    if !digits.chars().all(|c| c.is_ascii_digit()) || !(digits.len() == 2 || digits.len() == 4) {
        return None;
    }
    let h: i32 = digits.get(0..2)?.parse().ok()?;
    let m: i32 = if digits.len() == 4 {
        digits.get(2..4)?.parse().ok()?
    } else {
        0
    };
    if h > 23 || m > 59 {
        return None;
    }
    jiff::tz::Offset::from_seconds(sign * (h * 3600 + m * 60)).ok()
}

fn calendar_name(kind: AnyCalendarKind) -> &'static str {
    #[allow(deprecated)]
    match kind {
        AnyCalendarKind::Buddhist => "buddhist",
        AnyCalendarKind::Chinese => "chinese",
        AnyCalendarKind::Coptic => "coptic",
        AnyCalendarKind::Dangi => "dangi",
        AnyCalendarKind::Ethiopian => "ethiopic",
        AnyCalendarKind::EthiopianAmeteAlem => "ethioaa",
        AnyCalendarKind::Hebrew => "hebrew",
        AnyCalendarKind::Indian => "indian",
        AnyCalendarKind::HijriTabularTypeIIFriday => "islamic-civil",
        AnyCalendarKind::HijriSimulatedMecca => "islamic-rgsa",
        AnyCalendarKind::HijriTabularTypeIIThursday => "islamic-tbla",
        AnyCalendarKind::HijriUmmAlQura => "islamic-umalqura",
        AnyCalendarKind::Iso => "iso8601",
        AnyCalendarKind::Japanese | AnyCalendarKind::JapaneseExtended => "japanese",
        AnyCalendarKind::Persian => "persian",
        AnyCalendarKind::Roc => "roc",
        _ => "gregory",
    }
}

/// A pattern with field widths and spacing ignored, to compare layouts.
fn pattern_shape(pattern: &str) -> String {
    let mut out = String::new();
    for c in pattern.chars() {
        let c = match c {
            'L' => 'M',
            'c' => 'E',
            c if c.is_whitespace() => continue,
            c => c,
        };
        if c.is_ascii_alphabetic() && out.ends_with(c) {
            continue;
        }
        out.push(c);
    }
    out
}

/// The CLDR data name of a calendar (`ca-ethiopic-amete-alem.json`), where it differs from the
/// BCP 47 one `calendar_name` gives.
fn cldr_calendar_name(kind: AnyCalendarKind) -> &'static str {
    match calendar_name(kind) {
        "gregory" => "gregorian",
        "ethioaa" => "ethiopic-amete-alem",
        other => other,
    }
}

/// The pack's [`DatetimeExtrasV1`] for `locale`, or `None` with a pack built before it existed
/// (flexible day periods then fall back to AM/PM, and `dateStyle` eras to ICU4X's choice).
fn load_extras(locale: &Locale) -> Option<DataPayload<DatetimeExtrasV1>> {
    use icu_provider::buf::AsDeserializingBufferProvider;
    let provider = data::provider().ok()?;
    let data_locale = DataLocale::from(locale);
    DataProvider::<DatetimeExtrasV1>::load(
        &provider.as_deserializing(),
        DataRequest {
            id: DataIdentifierBorrowed::for_locale(&data_locale),
            ..Default::default()
        },
    )
    .ok()
    .map(|r| r.payload)
}

/// The numbering system the formatter uses: a supported `-u-nu`, else the locale's default
/// (ar-EG: arab).
fn numbering_system(locale: &Locale) -> String {
    use icu_provider::IterableDynamicDataProvider;
    use icu_provider::buf::AsDeserializingBufferProvider;
    let Ok(pack) = data::pack() else {
        return "latn".into();
    };
    if let Some(nu) = loc::keyword(locale, key!("nu"))
        && pack
            .provider
            .inner()
            .iter_ids_for_marker(icu_decimal::provider::DecimalDigitsV1::INFO)
            .is_ok_and(|ids| ids.iter().any(|id| id.marker_attributes.as_str() == nu))
    {
        return nu;
    }
    let mut plain = locale.clone();
    plain.extensions.unicode.keywords.remove(key!("nu"));
    let response: core::result::Result<DataResponse<icu_decimal::provider::DecimalSymbolsV1>, _> =
        pack.provider.as_deserializing().load(DataRequest {
            id: DataIdentifierBorrowed::for_locale(&DataLocale::from(&plain)),
            ..Default::default()
        });
    response.map_or_else(|_| "latn".into(), |r| r.payload.get().numsys().to_owned())
}

const TEXT: &[&str] = &["narrow", "short", "long"];
const NUMERIC: &[&str] = &["numeric", "2-digit"];
const MONTH: &[&str] = &["numeric", "2-digit", "narrow", "short", "long"];

impl DateTimeFormat {
    /// `new Intl.DateTimeFormat(locales, options)`.
    #[allow(clippy::too_many_lines)]
    pub fn new(locales: &[String], options: &DateTimeFormatOptions) -> Result<Self> {
        data::require("dates")?;
        let o = options;
        let mut locale = loc::resolve(locales, &[key!("ca"), key!("nu"), key!("hc")])?;
        if let Some(ca) = o.calendar.as_deref() {
            loc::set_keyword(&mut locale, key!("ca"), Some(ca))?;
        }
        if let Some(nu) = o.numbering_system.as_deref() {
            loc::set_keyword(&mut locale, key!("nu"), Some(nu))?;
        }
        // CLDR's calendar aliases, in canonical form (UTS #35 `CanonicalizeUValue`).
        if let Some(alias) = loc::keyword(&locale, key!("ca")) {
            let canonical = match alias.as_str() {
                "islamicc" => Some("islamic-civil"),
                "ethiopic-amete-alem" => Some("ethioaa"),
                _ => None,
            };
            if canonical.is_some() {
                loc::set_keyword(&mut locale, key!("ca"), canonical)?;
            }
        }
        let hour_cycle = pick(
            "hourCycle",
            o.hour_cycle.as_deref(),
            &["h11", "h12", "h23", "h24"],
        )?;
        let locale_hc = loc::keyword(&locale, key!("hc"))
            .filter(|hc| matches!(hc.as_str(), "h11" | "h12" | "h23" | "h24"));
        // ECMA-402 CreateDateTimeFormat: hour12 overrides hourCycle and -u-hc, and picks the
        // locale's own 12- or 24-hour cycle (ja-JP: h11, en: h12; h23 everywhere CLDR has data).
        let requested_hc: Option<&str> = match (o.hour12, hour_cycle) {
            (Some(true), _) => Some("c12"),
            (Some(false), _) => Some("c24"),
            (None, Some(hc)) => Some(hc),
            (None, None) => locale_hc.as_deref(),
        };
        let h24 = requested_hc == Some("h24");
        // ICU4X has no h24 (`k`): format as h23 and write hour 0 as 24.
        let mut prefs_locale = locale.clone();
        let requested_calendar = loc::keyword(&locale, key!("ca"));
        let iso = requested_calendar.as_deref() == Some("iso8601");
        match requested_calendar.as_deref() {
            // ECMA-402 (Intl era and monthCode): `islamic` resolves to `islamic-tbla`.
            Some("islamic") => {
                loc::set_keyword(&mut prefs_locale, key!("ca"), Some("islamic-tbla"))?;
            }
            // Not one of ECMA-402's calendars: the locale's default is used.
            Some("islamic-rgsa") => loc::set_keyword(&mut prefs_locale, key!("ca"), None)?,
            // ISO 8601 dates are Gregorian ones, written with root's `iso8601` patterns.
            Some("iso8601") => {
                loc::set_keyword(&mut prefs_locale, key!("ca"), Some("gregory"))?;
            }
            _ => {}
        }
        if let Some(hc) = requested_hc {
            loc::set_keyword(
                &mut prefs_locale,
                key!("hc"),
                Some(if h24 { "h23" } else { hc }),
            )?;
        }

        let date_style = pick(
            "dateStyle",
            o.date_style.as_deref(),
            &["full", "long", "medium", "short"],
        )?;
        let time_style = pick(
            "timeStyle",
            o.time_style.as_deref(),
            &["full", "long", "medium", "short"],
        )?;
        let weekday = pick("weekday", o.weekday.as_deref(), TEXT)?;
        let era = pick("era", o.era.as_deref(), TEXT)?;
        let year = pick("year", o.year.as_deref(), NUMERIC)?;
        let month = pick("month", o.month.as_deref(), MONTH)?;
        let day = pick("day", o.day.as_deref(), NUMERIC)?;
        let day_period = pick("dayPeriod", o.day_period.as_deref(), TEXT)?;
        let hour = pick("hour", o.hour.as_deref(), NUMERIC)?;
        let minute = pick("minute", o.minute.as_deref(), NUMERIC)?;
        let second = pick("second", o.second.as_deref(), NUMERIC)?;
        let fsd = match o.fractional_second_digits {
            None => None,
            Some(n @ 1..=3) => Some(n),
            Some(_) => return Err(range("fractionalSecondDigits value is out of range.")),
        };
        let tz_name = pick(
            "timeZoneName",
            o.time_zone_name.as_deref(),
            &[
                "short",
                "long",
                "shortOffset",
                "longOffset",
                "shortGeneric",
                "longGeneric",
            ],
        )?;

        let has_fields = [
            weekday, era, year, month, day, day_period, hour, minute, second, tz_name,
        ]
        .iter()
        .any(Option::is_some)
            || fsd.is_some();
        let styled = date_style.is_some() || time_style.is_some();
        if styled && has_fields {
            return Err(type_error(
                "Can't set option dateStyle or timeStyle together with individual date-time fields",
            ));
        }

        let (time_zone, canonical_zone) =
            resolve_zone(o.time_zone.as_deref().unwrap_or(&default_time_zone()))?;
        let icu_zone = if canonical_zone.starts_with(['+', '-']) || canonical_zone == "UTC" {
            if canonical_zone == "UTC" {
                iana_parser()?.as_borrowed().parse("Etc/UTC")
            } else {
                TimeZone::UNKNOWN
            }
        } else {
            iana_parser()?.as_borrowed().parse(&canonical_zone)
        };

        let mut fields = Fields {
            weekday,
            era,
            year,
            month,
            day,
            // ICU4X writes AM/PM for a day period with an hour: the hour's own pattern decides
            // whether there's one, and `Flexible` swaps it for the flexible period below.
            day_period: if hour.is_some() { None } else { day_period },
            hour,
            minute,
            second,
            fsd,
            tz_name,
        };
        let needs_defaults = !styled
            && [weekday, year, month, day, day_period, hour, minute, second]
                .iter()
                .all(Option::is_none)
            && fsd.is_none();
        if needs_defaults {
            // ToDateTimeOptions' default: a numeric date (timeZoneName and era don't count).
            fields.year = Some("numeric");
            fields.month = Some("numeric");
            fields.day = Some("numeric");
        }

        let prefs = DateTimeFormatterPreferences::from(&prefs_locale);
        let provider = data::provider()?;
        let build = |fs: CompositeFieldSet| {
            DateTimeFormatter::try_new_with_buffer_provider(provider, prefs, fs)
                .map_err(|e| FormatError::Data(format!("{e:?}")))
        };
        let extras = load_extras(&prefs_locale);
        let mut field_set = if styled {
            style_field_set(date_style, time_style, YearStyle::Auto)?
        } else {
            bag_field_set(&fields)?
        };
        let mut formatter = build(field_set)?;
        // ICU4X hides an era it deems unneeded ("Auto"), where CLDR's dateStyle pattern shows it
        // (th Buddhist full: "… พ.ศ. 2568").
        if let (Some(ds), Some(ex)) = (date_style, &extras)
            && ex
                .get()
                .style_has_era(cldr_calendar_name(formatter.calendar().kind()), ds)
        {
            field_set = style_field_set(date_style, time_style, YearStyle::WithEra)?;
            formatter = build(field_set)?;
        }

        // A date-and-time range whose dates are equal shows the date once and a time range.
        let time_field_set = if styled {
            match (date_style, time_style) {
                (Some(_), Some(_)) => Some(style_field_set(None, time_style, YearStyle::Auto)?),
                _ => None,
            }
        } else {
            let has_date = [
                fields.weekday,
                fields.era,
                fields.year,
                fields.month,
                fields.day,
            ]
            .iter()
            .any(Option::is_some);
            let time = Fields {
                weekday: None,
                era: None,
                year: None,
                month: None,
                day: None,
                ..fields
            };
            let has_time = [time.hour, time.minute, time.second, time.day_period]
                .iter()
                .any(Option::is_some)
                || time.fsd.is_some();
            if has_date && has_time {
                Some(bag_field_set(&time)?)
            } else {
                None
            }
        };
        let widened_field_set = if styled {
            match (date_style, time_style) {
                (None, Some(t)) => {
                    let mut b = FieldSetBuilder::new();
                    b.length = Some(Length::Short);
                    b.date_fields = Some(DateFields::YMD);
                    b.year_style = Some(YearStyle::Full);
                    b.time_precision = Some(if t == "short" {
                        TimePrecision::Minute
                    } else {
                        TimePrecision::Second
                    });
                    b.zone_style = match t {
                        "full" => Some(ZoneStyle::SpecificLong),
                        "long" => Some(ZoneStyle::SpecificShort),
                        _ => None,
                    };
                    b.build_composite().ok()
                }
                _ => None,
            }
        } else if fields.year.is_none() {
            let has_date = [fields.month, fields.day].iter().any(Option::is_some);
            let wide = Fields {
                year: Some("numeric"),
                month: fields.month.or((!has_date).then_some("numeric")),
                day: fields.day.or((!has_date).then_some("numeric")),
                ..fields
            };
            bag_field_set(&wide).ok()
        } else {
            None
        };
        let calendar = if iso {
            "iso8601".to_owned()
        } else {
            calendar_name(formatter.calendar().kind()).to_owned()
        };
        // Keep `-u-ca` / `-u-nu` in the locale only when honoured and not overridden by an option
        // (`-u-ca-islamic` is honoured as `islamic-tbla`).
        if requested_calendar
            .as_deref()
            .is_some_and(|ca| ca != calendar && !(ca == "islamic" && calendar == "islamic-tbla"))
            || o.calendar.is_some()
        {
            loc::set_keyword(&mut locale, key!("ca"), None)?;
        }
        if o.numbering_system.is_some() {
            loc::set_keyword(&mut locale, key!("nu"), None)?;
        }

        let mut this = Self {
            resolved: ResolvedDateTimeFormatOptions {
                locale: String::new(),
                calendar,
                numbering_system: String::new(),
                time_zone: canonical_zone,
                hour_cycle: None,
                hour12: None,
                weekday: None,
                era: None,
                year: None,
                month: None,
                day: None,
                day_period: None,
                hour: None,
                minute: None,
                second: None,
                fractional_second_digits: None,
                time_zone_name: None,
                date_style: date_style.map(str::to_owned),
                time_style: time_style.map(str::to_owned),
            },
            formatter,
            prefs,
            pattern: String::new(),
            time_field_set,
            widened_field_set,
            extras: None,
            range: OnceLock::new(),
            zone: time_zone,
            icu_zone,
            fix: Fixups::default(),
            render: None,
            widened_engine: None,
        };

        // The pattern actually used decides the reported fields and hour cycle (ECMA-402 reads
        // them from the selected pattern: en `hour: "numeric"` with h23 reports "2-digit").
        let sample = this.zoned(0.0)?;
        let pattern_of = |f: &DateTimeFormatter<CompositeFieldSet>| {
            f.format(&sample).pattern().write_to_string().into_owned()
        };
        let mut pattern = pattern_of(&this.formatter);
        let bag = Bag {
            weekday,
            era,
            year: fields.year,
            month: fields.month,
            day: fields.day,
            day_period,
            hour,
            minute,
            second,
            fsd,
            tz_name,
        };
        if iso {
            let cycle = plain_time_cycle(&build)?;
            if let Some(p) = iso_pattern(date_style, time_style, &bag, cycle) {
                this.render = Some(Render::Pattern(PatternEngine::new(&p, prefs)?));
                pattern = p;
            }
            if this.widened_field_set.is_some() {
                let p = if styled {
                    iso_pattern(Some("short"), time_style, &bag, cycle)
                } else {
                    let has_date = bag.month.is_some() || bag.day.is_some();
                    let wide = Bag {
                        year: Some("numeric"),
                        month: bag.month.or((!has_date).then_some("numeric")),
                        day: bag.day.or((!has_date).then_some("numeric")),
                        ..bag
                    };
                    iso_pattern(None, None, &wide, cycle)
                };
                if let Some(p) = p {
                    this.widened_engine = Some(PatternEngine::new(&p, prefs)?);
                }
            }
        } else if !styled
            && let Some((render, p)) = bag_render(locales, o, &bag, extras.as_ref(), prefs, &build)?
        {
            this.render = Some(render);
            pattern = p;
        }
        let joined = matches!(this.render, Some(Render::Joined(_)));
        if joined {
            this.time_field_set = None;
            this.widened_field_set = None;
        }
        // ICU4X turns `month: "short"` into its medium length, which is numeric in some locales
        // (ja "y/MM/dd", de "dd.MM.y") where Intl's skeleton (`yMMMd`) gives "2023年11月14日" or
        // "14. Nov. 2023". Use the long length there, with abbreviated names put back.
        let text_month = matches!(fields.month, Some("short" | "narrow"));
        let skeleton = format!(
            "{}MMM{}{}",
            if fields.year.is_some() { "y" } else { "" },
            if fields.weekday.is_some() && fields.day.is_some() {
                "E"
            } else {
                ""
            },
            if fields.day.is_some() { "d" } else { "" },
        );
        let cldr = extras
            .as_ref()
            .and_then(|e| e.get().abbr_month_pattern(&skeleton).map(str::to_owned));
        let numeric = |m: Option<&str>| matches!(m, Some("numeric" | "2-digit"));
        if let Some(cldr) = cldr.filter(|_| text_month && this.render.is_none())
            && numeric(PatternFields::of(&pattern).month)
        {
            let long = Fields {
                month: Some("long"),
                ..fields
            };
            let long_formatter = build(bag_field_set(&long)?)?;
            let long_pattern = pattern_of(&long_formatter);
            let cldr_month = PatternFields::of(&cldr).month;
            if numeric(cldr_month) {
                // CLDR's month is numeric too: use whichever length has CLDR's layout
                // (ja long "y年M月d日"; fi medium "d.M.y").
                if pattern_shape(&long_pattern) == pattern_shape(&cldr)
                    && pattern_shape(&pattern) != pattern_shape(&cldr)
                {
                    this.formatter = long_formatter;
                    pattern = long_pattern;
                }
            } else {
                let short_names =
                    |f: &Fields<'_>| -> Result<Option<DateTimeFormatter<CompositeFieldSet>>> {
                        Ok(Some(build(bag_field_set(f)?)?))
                    };
                let blank = Fields {
                    weekday: None,
                    era: None,
                    year: None,
                    month: None,
                    day: None,
                    day_period: None,
                    hour: None,
                    minute: None,
                    second: None,
                    fsd: None,
                    tz_name: None,
                };
                this.fix.names = Some(ShortNames {
                    // The format-context abbreviation ("14. Nov."), or the stand-alone one where
                    // CLDR's pattern has `L` (fi "LLL y": "marras 2023").
                    month: short_names(&Fields {
                        month: fields.month,
                        day: (!cldr.contains('L')).then_some("numeric"),
                        ..blank
                    })?,
                    weekday: if matches!(fields.weekday, Some("short" | "narrow")) {
                        short_names(&Fields {
                            weekday: fields.weekday,
                            day: Some("numeric"),
                            ..blank
                        })?
                    } else {
                        None
                    },
                });
                this.formatter = long_formatter;
                pattern = long_pattern;
                if cldr_month == Some("long") {
                    // CLDR writes the full name here (cs `yMMM` "LLLL y").
                    if let Some(n) = &mut this.fix.names {
                        n.month = None;
                    }
                }
            }
        }
        let shown = PatternFields::of(&pattern);
        let cycle = shown.hour_cycle.map(|c| if h24 { "h24" } else { c });
        let twelve_hour = matches!(cycle, Some("h11" | "h12"));
        // A day period shows with a 12-hour clock, or alone ("in the afternoon").
        let flexible_width = day_period.filter(|_| hour.is_none() || twelve_hour);
        if !styled {
            let r = &mut this.resolved;
            r.weekday = shown.weekday.map(str::to_owned);
            r.era = era.filter(|_| shown.era).map(str::to_owned);
            r.year = shown.year.map(str::to_owned);
            r.month = shown.month.map(str::to_owned);
            if text_month && shown.month.is_some() && this.fix.names.is_some() {
                r.month = fields.month.map(str::to_owned);
                r.weekday = shown.weekday.and(fields.weekday).map(str::to_owned);
            }
            r.day = shown.day.map(str::to_owned);
            r.day_period = flexible_width.map(str::to_owned);
            if hour.is_some() || flexible_width.is_none() {
                r.hour = shown.hour.map(str::to_owned);
                r.minute = shown.minute.map(str::to_owned);
                r.second = shown.second.map(str::to_owned);
            }
            r.fractional_second_digits = shown.fractional_digits;
            r.time_zone_name = tz_name.filter(|_| shown.zone).map(str::to_owned);
        }
        let shows_hour = if styled {
            time_style.is_some()
        } else {
            this.resolved.hour.is_some()
        };
        if shows_hour {
            this.resolved.hour_cycle = cycle.map(str::to_owned);
            this.resolved.hour12 = cycle.map(|c| c == "h11" || c == "h12");
        }
        // `-u-hc` stays in the locale only when it's the cycle used (ECMA-402 ResolveLocale).
        if let Some(hc) = &locale_hc
            && (o.hour12.is_some() || o.hour_cycle.is_some())
            && this.resolved.hour_cycle.as_deref() != Some(hc.as_str())
        {
            loc::set_keyword(&mut locale, key!("hc"), None)?;
        }

        if let Some(Render::Joined(j)) = &this.render {
            // Each side reports its own fields, as each was resolved on its own.
            let (d, r) = (&j.date.resolved, &mut this.resolved);
            r.weekday.clone_from(&d.weekday);
            r.era.clone_from(&d.era);
            r.year.clone_from(&d.year);
            r.month.clone_from(&d.month);
            r.day.clone_from(&d.day);
            if let TimeSide::Format(t) = &j.time {
                let t = &t.resolved;
                r.day_period.clone_from(&t.day_period);
                r.hour.clone_from(&t.hour);
                r.minute.clone_from(&t.minute);
                r.second.clone_from(&t.second);
                r.fractional_second_digits = t.fractional_second_digits;
                r.time_zone_name.clone_from(&t.time_zone_name);
                r.hour_cycle.clone_from(&t.hour_cycle);
                r.hour12 = t.hour12;
            }
        }
        if h24 && shows_hour && !joined {
            this.fix.h24 = Some(twenty_four(&prefs_locale)?);
        }
        if let (Some(width), Some(extras), false) = (flexible_width, &extras, joined) {
            this.fix.flexible = Flexible::new(extras.clone(), width, &fields, prefs)?;
        }
        if let (Some(ds), None, Some(ex), None) = (date_style, time_style, &extras, &this.render)
            && let Some(p) = ex.get().cyclic_pattern(&this.resolved.calendar, ds)
        {
            this.fix.cyclic = CyclicYear::new(p, prefs)?;
        }
        this.pattern = pattern;
        this.extras = extras;
        this.resolved.numbering_system = numbering_system(&prefs_locale);
        this.resolved.locale = locale.to_string();
        Ok(this)
    }

    pub fn resolved_options(&self) -> &ResolvedDateTimeFormatOptions {
        &self.resolved
    }

    /// Places epoch milliseconds in this formatter's zone.
    ///
    /// The whole ECMAScript range is supported. Past the tz database's range (jiff's ±9999
    /// years) the zone's offset is read 400·k years nearer, where the Gregorian calendar and so
    /// the zone's rules repeat exactly: before the first transition that's the zone's local mean
    /// time, after the last its final (e.g. POSIX DST) rule, as `Intl` does.
    fn zoned(&self, epoch_ms: f64) -> Result<Input> {
        if !epoch_ms.is_finite() || epoch_ms.abs() > MAX_EPOCH_MS {
            return Err(range("Invalid time value"));
        }
        #[allow(clippy::cast_possible_truncation)]
        let ms = epoch_ms.floor() as i64;
        let seconds = ms.div_euclid(1000);
        let min = jiff::Timestamp::MIN.as_second() + 2 * 86_400;
        let max = jiff::Timestamp::MAX.as_second() - 2 * 86_400;
        let shift = if seconds > max {
            -((seconds - max).div_euclid(GREGORIAN_CYCLE_S) + 1) * GREGORIAN_CYCLE_S
        } else if seconds < min {
            ((min - seconds).div_euclid(GREGORIAN_CYCLE_S) + 1) * GREGORIAN_CYCLE_S
        } else {
            0
        };
        let ts = jiff::Timestamp::from_second(seconds + shift)
            .map_err(|_| range("Invalid time value"))?;
        let offset_s = i64::from(self.zone.to_offset(ts).seconds());
        let local_ms = ms + offset_s * 1000;
        let days = local_ms.div_euclid(MS_PER_DAY);
        let in_day = local_ms.rem_euclid(MS_PER_DAY);
        let date = Date::from_rata_die(RataDie::new(UNIX_EPOCH_RD + days), Iso);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let time = Time::try_new(
            (in_day / 3_600_000) as u8,
            (in_day / 60_000 % 60) as u8,
            (in_day / 1000 % 60) as u8,
            (in_day % 1000) as u32 * 1_000_000,
        )
        .map_err(|_| range("Invalid time value"))?;
        #[allow(clippy::cast_possible_truncation)]
        let offset = UtcOffset::try_from_seconds(offset_s as i32).ok();
        // Zone names (metazones) are looked up at the in-range instant the offset came from.
        let zone_date = Date::from_rata_die(
            RataDie::new(UNIX_EPOCH_RD + (local_ms + shift * 1000).div_euclid(MS_PER_DAY)),
            Iso,
        );
        let zone = self
            .icu_zone
            .with_offset(offset)
            .at_date_time(icu_time::DateTime {
                date: zone_date,
                time,
            });
        Ok(ZonedDateTime { date, time, zone })
    }

    /// The parts of one instant, before `Intl` part fix-ups.
    fn raw_parts(&self, input: &Input) -> Vec<FormatPart> {
        match &self.render {
            Some(Render::Pattern(e) | Render::WeekdayTime(e, _)) => {
                return e.parts(input, &datetime_part_kind);
            }
            Some(Render::Joined(j)) => return j.parts(input),
            None => {}
        }
        parts::collect(
            &self.formatter.format(input),
            Nesting::Outer,
            &datetime_part_kind,
        )
    }

    fn parts_of(&self, input: &Input) -> Vec<FormatPart> {
        let mut out = self.raw_parts(input);
        self.fix.apply(input, &mut out);
        out
    }

    /// `format(date)`, from epoch milliseconds (`Date.prototype.valueOf`).
    pub fn format(&self, epoch_ms: f64) -> Result<String> {
        let input = self.zoned(epoch_ms)?;
        if self.fix.is_empty() && self.render.is_none() {
            return Ok(self.formatter.format(&input).write_to_string().into_owned());
        }
        Ok(parts::join(&self.parts_of(&input)))
    }

    pub fn format_many(&self, epoch_ms: &[f64]) -> Result<Vec<String>> {
        epoch_ms.iter().map(|v| self.format(*v)).collect()
    }

    pub fn format_to_parts(&self, epoch_ms: f64) -> Result<Vec<FormatPart>> {
        let input = self.zoned(epoch_ms)?;
        Ok(self.parts_of(&input))
    }

    /// `formatRange(start, end)`.
    pub fn format_range(&self, start_ms: f64, end_ms: f64) -> Result<String> {
        Ok(parts::join(&self.format_range_to_parts(start_ms, end_ms)?))
    }

    /// `formatRangeToParts(start, end)`: every part has a `source` of `startRange`, `endRange`
    /// or `shared`. Fields both dates share are written once (`Jan 10 – 20, 2026`); when every
    /// shown field is equal the result is `format(start)`, all `shared` (ECMA-402
    /// `PartitionDateTimeRangePattern`).
    pub fn format_range_to_parts(&self, start_ms: f64, end_ms: f64) -> Result<Vec<FormatPart>> {
        let start = self.zoned(start_ms)?;
        let end = self.zoned(end_ms)?;
        self.range_parts(&start, &end)
    }

    fn range_parts(&self, start: &Input, end: &Input) -> Result<Vec<FormatPart>> {
        let (start, end) = (*start, *end);
        if let Some(Render::Joined(j) | Render::WeekdayTime(_, j)) = &self.render
            && let Some(mut out) = j.range(&start, &end)?
        {
            if out
                .iter()
                .all(|p| p.source.as_deref().is_none_or(|s| s == "shared"))
            {
                // Every shown field is equal: `format(start)`.
                out = self.parts_of(&start);
            }
            for p in &mut out {
                if p.source.is_none() {
                    p.source = Some("shared".to_owned());
                }
            }
            return Ok(out);
        }
        let support = self
            .range
            .get_or_init(|| RangeSupport::new(self))
            .as_ref()
            .map_err(|e| FormatError::Data(e.clone()))?;
        let wide = support.widened(&start, &end);
        let wide_engine = self
            .widened_engine
            .as_ref()
            .filter(|_| support.hides(&start, &end));
        let mut out = if wide.is_some() || wide_engine.is_some() {
            // The dates differ in a field not shown (two days at 10:00): show both dates whole
            // with the date (or year), as ICU's DateIntervalFormat does.
            let side = |input: &Input| {
                let mut p = match (wide_engine, wide) {
                    (Some(e), _) => e.parts(input, &datetime_part_kind),
                    (None, Some(w)) => {
                        parts::collect(&w.format(input), Nesting::Outer, &datetime_part_kind)
                    }
                    (None, None) => self.raw_parts(input),
                };
                self.fix.apply(input, &mut p);
                p
            };
            support.fallback(&side(&start), &side(&end))
        } else {
            let a = self.parts_of(&start);
            let b = self.parts_of(&end);
            if parts::join(&a) == parts::join(&b) {
                a
            } else {
                match support.collapse(self, &start, &end, &a, &b) {
                    Some(parts) => parts,
                    None => support.fallback(&a, &b),
                }
            }
        };
        for p in &mut out {
            if p.source.is_none() {
                p.source = Some("shared".to_owned());
            }
        }
        Ok(out)
    }
}

/// A field class of a UTS #35 pattern or skeleton: `h`/`K` → `h`, `H`/`k` → `H`, `L` → `M`,
/// `c`/`e` → `E`, `b` → `a`, zone letters → `v`, year letters → `y`.
fn field_class(c: char) -> Option<char> {
    Some(match c {
        'G' | 'M' | 'd' | 'E' | 'a' | 'B' | 'h' | 'H' | 'm' | 's' | 'S' => c,
        'y' | 'Y' | 'u' | 'r' | 'U' => 'y',
        'L' => 'M',
        'c' | 'e' => 'E',
        'b' => 'a',
        'K' => 'h',
        'k' => 'H',
        'z' | 'Z' | 'O' | 'v' | 'V' | 'X' | 'x' => 'v',
        _ => return None,
    })
}

/// The `formatToParts` type a field class is written as.
fn class_kind(class: char) -> &'static str {
    match class {
        'G' => "era",
        'y' => "year",
        'M' => "month",
        'd' => "day",
        'E' => "weekday",
        'a' | 'B' => "dayPeriod",
        'h' | 'H' => "hour",
        'm' => "minute",
        's' => "second",
        'S' => "fractionalSecond",
        _ => "timeZoneName",
    }
}

/// A pattern as literals and field classes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PatternItem {
    Literal(String),
    Field(char, usize),
}

fn parse_pattern(pattern: &str) -> Vec<PatternItem> {
    parse_pattern_with(pattern, field_class)
}

/// [`parse_pattern`] with another letter → class mapping (unmapped letters are literal).
fn parse_pattern_with(pattern: &str, classify: fn(char) -> Option<char>) -> Vec<PatternItem> {
    let mut items = Vec::new();
    let mut literal = String::new();
    let mut chars = pattern.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        if c == '\'' {
            if chars.peek() == Some(&'\'') {
                chars.next();
                literal.push('\'');
            } else {
                quoted = !quoted;
            }
            continue;
        }
        let class = if quoted { None } else { classify(c) };
        let Some(class) = class else {
            literal.push(c);
            continue;
        };
        let mut n = 1;
        while chars.peek() == Some(&c) {
            chars.next();
            n += 1;
        }
        if !literal.is_empty() {
            items.push(PatternItem::Literal(core::mem::take(&mut literal)));
        }
        items.push(PatternItem::Field(class, n));
    }
    if !literal.is_empty() {
        items.push(PatternItem::Literal(literal));
    }
    items
}

/// The skeleton (field classes and widths) of a pattern, without the `a` CLDR leaves implied.
fn skeleton_of(pattern: &str) -> Vec<(char, usize)> {
    let mut out: Vec<(char, usize)> = Vec::new();
    for item in parse_pattern(pattern) {
        if let PatternItem::Field(c, n) = item
            && !out.iter().any(|(d, _)| *d == c)
        {
            out.push((c, n));
        }
    }
    if out.iter().any(|(c, _)| *c == 'h') {
        out.retain(|(c, _)| *c != 'a');
    }
    out
}

const DATE_CLASSES: &[char] = &['G', 'y', 'M', 'd', 'E'];

/// How far CLDR skeleton `candidate` is from `wanted` (ICU's interval skeleton matching: the
/// same fields, numeric vs text months alike, then the closest widths). `None` if fields differ.
fn skeleton_distance(wanted: &[(char, usize)], candidate: &[(char, usize)]) -> Option<usize> {
    if wanted.len() != candidate.len() {
        return None;
    }
    let mut d = 0;
    for &(c, n) in wanted {
        let &(_, m) = candidate.iter().find(|(e, _)| *e == c)?;
        if c == 'M' && (n >= 3) != (m >= 3) {
            d += 100;
        }
        d += n.abs_diff(m);
    }
    Some(d)
}

/// What `formatRange` needs beyond `format`.
#[derive(Debug)]
struct RangeSupport {
    /// The time fields alone, for a date-and-time range whose dates are equal.
    time: Option<DateTimeFormatter<CompositeFieldSet>>,
    /// See [`DateTimeFormat::widened_field_set`].
    widened: Option<DateTimeFormatter<CompositeFieldSet>>,
    skeleton: Vec<(char, usize)>,
    /// CLDR's intervalFormats are Gregorian; other calendars write both dates whole.
    gregorian: bool,
    /// `intervalFormatFallback`.
    glue: String,
}

impl RangeSupport {
    fn new(f: &DateTimeFormat) -> std::result::Result<Self, String> {
        let build = |fs: Option<CompositeFieldSet>| -> std::result::Result<_, String> {
            let Some(fs) = fs else { return Ok(None) };
            DateTimeFormatter::try_new_with_buffer_provider(
                data::provider().map_err(|e| e.to_string())?,
                f.prefs,
                fs,
            )
            .map(Some)
            .map_err(|e| format!("{e:?}"))
        };
        Ok(Self {
            time: build(f.time_field_set)?,
            widened: build(f.widened_field_set)?,
            skeleton: {
                // Flexible day periods are `B` in CLDR's skeletons (`Bhm`), AM/PM in ICU4X's.
                let mut sk = skeleton_of(&f.pattern);
                if f.fix.flexible.is_some() && sk.iter().any(|(c, _)| *c == 'h') {
                    sk.push(('B', 1));
                }
                sk
            },
            // ISO 8601 dates aren't laid out like the locale's Gregorian ones.
            gregorian: f.resolved.calendar == "gregory",
            glue: f
                .extras
                .as_ref()
                .and_then(|e| e.get().interval_fallback())
                .unwrap_or("{0} – {1}")
                .to_owned(),
        })
    }

    fn has(&self, class: char) -> bool {
        self.skeleton.iter().any(|(c, _)| *c == class)
    }

    /// The widened formatter, when the dates differ in a date field the format doesn't show.
    fn widened(&self, start: &Input, end: &Input) -> Option<&DateTimeFormatter<CompositeFieldSet>> {
        if self.hides(start, end) {
            self.widened.as_ref()
        } else {
            None
        }
    }

    /// Whether the dates differ in a date field the format doesn't show.
    fn hides(&self, start: &Input, end: &Input) -> bool {
        let (s, e) = (&start.date, &end.date);
        let has_date = self.skeleton.iter().any(|(c, _)| DATE_CLASSES.contains(c));
        if has_date {
            !self.has('y') && s.year().extended_year() != e.year().extended_year()
        } else {
            s.to_rata_die() != e.to_rata_die()
        }
    }

    /// The largest shown field that differs, as a CLDR greatest-difference letter.
    fn greatest_difference(&self, start: &Input, end: &Input) -> Option<char> {
        let (s, e) = (&start.date, &end.date);
        let (sy, ey) = (s.year().extended_year(), e.year().extended_year());
        let (sh, eh) = (start.time.hour.number(), end.time.hour.number());
        let twelve = self.has('h') || self.has('B');
        let hour = if self.has('H') { 'H' } else { 'h' };
        let checks = [
            ('G', self.has('G') && (sy <= 0) != (ey <= 0)),
            ('y', self.has('y') && sy != ey),
            (
                'M',
                self.has('M') && (sy != ey || s.month().ordinal != e.month().ordinal),
            ),
            ('d', self.has('d') && s.to_rata_die() != e.to_rata_die()),
            (
                if self.has('B') {
                    'B'
                } else if twelve {
                    'a'
                } else {
                    hour
                },
                (twelve || self.has('H')) && (sh < 12) != (eh < 12),
            ),
            (hour, (twelve || self.has('H')) && sh != eh),
            ('m', self.has('m') && start.time.minute != end.time.minute),
        ];
        Some(checks.iter().find(|(_, differs)| *differs)?.0)
    }

    /// The range with the fields both dates share written once (`Jan 10 – 20, 2026`), from the
    /// locale's CLDR intervalFormats; `None` where CLDR has no pattern, so both dates are whole.
    fn collapse(
        &self,
        f: &DateTimeFormat,
        start: &Input,
        end: &Input,
        a: &[FormatPart],
        b: &[FormatPart],
    ) -> Option<Vec<FormatPart>> {
        if !self.gregorian {
            return None;
        }
        let extras = f.extras.as_ref()?.get();
        let diff = self.greatest_difference(start, end)?;
        let time_only: Vec<(char, usize)> = self
            .skeleton
            .iter()
            .copied()
            .filter(|(c, _)| !DATE_CLASSES.contains(c))
            .collect();
        let has_date = time_only.len() < self.skeleton.len();
        if DATE_CLASSES.contains(&diff) {
            if !time_only.is_empty() {
                return None;
            }
            return render_interval(extras, &self.skeleton, diff, a, b);
        }
        if !has_date {
            return render_interval(extras, &self.skeleton, diff, a, b);
        }
        // Same date, different times: the date once, then the time range where the time was.
        let time = self.time.as_ref()?;
        let mut time_parts =
            parts::collect(&time.format(start), Nesting::Outer, &datetime_part_kind);
        f.fix.apply(start, &mut time_parts);
        let interval = render_interval(extras, &time_only, diff, &time_parts, &{
            let mut end_parts =
                parts::collect(&time.format(end), Nesting::Outer, &datetime_part_kind);
            f.fix.apply(end, &mut end_parts);
            end_parts
        })?;
        let mut out = a.to_vec();
        splice(&mut out, &parts::join(&time_parts), &interval).then_some(out)
    }

    /// Both dates whole, joined by the locale's `intervalFormatFallback` (`{0} – {1}`).
    fn fallback(&self, a: &[FormatPart], b: &[FormatPart]) -> Vec<FormatPart> {
        let mut out = Vec::new();
        let mut rest = self.glue.as_str();
        while let Some(i) = rest.find('{') {
            parts::push(&mut out, "literal", &rest[..i]);
            let (side, source) = if rest[i..].starts_with("{1}") {
                (b, "endRange")
            } else {
                (a, "startRange")
            };
            push_side(&mut out, side, source);
            rest = rest.get(i + 3..).unwrap_or("");
        }
        parts::push(&mut out, "literal", rest);
        out
    }
}

/// Appends one date of a range: its fields and the literals between them take `source`, the
/// literals before the first field and after the last are `shared` (as ICU's spans).
fn push_side(out: &mut Vec<FormatPart>, side: &[FormatPart], source: &str) {
    let first = side.iter().position(|p| p.kind != "literal");
    let last = side.iter().rposition(|p| p.kind != "literal");
    for (i, p) in side.iter().enumerate() {
        let inside = first.is_some_and(|f| i >= f) && last.is_some_and(|l| i <= l);
        parts::push_from(out, &p.kind, &p.value, inside.then_some(source));
    }
}

/// Writes CLDR interval pattern for `skeleton` and greatest difference `diff` with the field
/// values of `a` (first half) and `b` (second half). Fields in both halves are `startRange` /
/// `endRange`; fields written once are `shared`.
fn render_interval(
    extras: &crate::provider::datetime::DatetimeExtras<'_>,
    skeleton: &[(char, usize)],
    diff: char,
    a: &[FormatPart],
    b: &[FormatPart],
) -> Option<Vec<FormatPart>> {
    let mut best: Option<(usize, &str)> = None;
    let mut last = "";
    for (key, field, pattern) in extras.intervals() {
        if !field.starts_with(diff) || key == last {
            continue;
        }
        last = key;
        if let Some(d) = skeleton_distance(skeleton, &skeleton_of(key))
            && best.is_none_or(|(bd, _)| d < bd)
        {
            best = Some((d, pattern));
        }
    }
    let items = parse_pattern(best?.1);
    // The second half starts at the first field class seen twice.
    let mut seen = Vec::new();
    let split = items.iter().position(|item| match item {
        PatternItem::Field(c, _) => {
            if seen.contains(c) {
                true
            } else {
                seen.push(*c);
                false
            }
        }
        PatternItem::Literal(_) => false,
    })?;
    let (first, second) = items.split_at(split);
    let classes = |half: &[PatternItem]| -> Vec<char> {
        half.iter()
            .filter_map(|i| match i {
                PatternItem::Field(c, _) => Some(*c),
                PatternItem::Literal(_) => None,
            })
            .collect()
    };
    let (c1, c2) = (classes(first), classes(second));
    // Every field the dates show must have a place in the pattern.
    let kinds: Vec<&str> = c1.iter().chain(&c2).map(|c| class_kind(*c)).collect();
    if a.iter()
        .chain(b)
        .any(|p| p.kind != "literal" && !kinds.contains(&p.kind.as_str()))
    {
        return None;
    }
    let mut out = Vec::new();
    for (half, values, source, other) in
        [(first, a, "startRange", &c2), (second, b, "endRange", &c1)]
    {
        let repeated =
            |item: &PatternItem| matches!(item, PatternItem::Field(c, _) if other.contains(c));
        let lo = half.iter().position(repeated);
        let hi = half.iter().rposition(repeated);
        for (i, item) in half.iter().enumerate() {
            let inside = lo.is_some_and(|l| i >= l) && hi.is_some_and(|h| i <= h);
            let src = inside.then_some(source);
            match item {
                PatternItem::Literal(s) => parts::push_from(&mut out, "literal", s, src),
                PatternItem::Field(c, width) => {
                    let kind = class_kind(*c);
                    // A numeric month can't stand in for a month name ("1월" + "월").
                    if *c == 'M'
                        && skeleton
                            .iter()
                            .any(|&(d, n)| d == 'M' && (n >= 3) != (*width >= 3))
                    {
                        return None;
                    }
                    let mut value = values.iter().find(|p| p.kind == kind)?.value.clone();
                    if let Some(last) = out.last()
                        && last.kind == kind
                    {
                        return None;
                    }
                    // A two-digit field in the interval pattern (ja `y/MM/dd`) pads, as ICU does.
                    if *width == 2
                        && matches!(c, 'M' | 'd' | 'h' | 'H' | 'm')
                        && value.len() == 1
                        && value.bytes().all(|b| b.is_ascii_digit())
                    {
                        value.insert(0, '0');
                    }
                    out.push(FormatPart::new(kind, value).with_source(src));
                }
            }
        }
    }
    Some(out)
}

/// `"24"` in the locale's digits, for hour 0 under h24.
fn twenty_four(locale: &Locale) -> Result<String> {
    let formatter = DecimalFormatter::try_new_with_buffer_provider(
        data::provider()?,
        locale.into(),
        icu_decimal::options::DecimalFormatterOptions::default(),
    )
    .map_err(|e| FormatError::Data(format!("{e:?}")))?;
    Ok(formatter
        .format(&fixed_decimal::Decimal::from(24))
        .write_to_string()
        .into_owned())
}

/// Changes to ICU4X's output for what ICU4X doesn't do.
#[derive(Debug, Default)]
struct Fixups {
    /// Hour 0 under h24, in the locale's digits.
    h24: Option<String>,
    flexible: Option<Flexible>,
    cyclic: Option<CyclicYear>,
    names: Option<ShortNames>,
}

/// Abbreviated month and weekday names written over a long-length format's (see
/// [`DateTimeFormat::new`]).
#[derive(Debug)]
struct ShortNames {
    month: Option<DateTimeFormatter<CompositeFieldSet>>,
    weekday: Option<DateTimeFormatter<CompositeFieldSet>>,
}

impl ShortNames {
    fn apply(&self, input: &Input, out: &mut [FormatPart]) {
        for (formatter, kind) in [(&self.month, "month"), (&self.weekday, "weekday")] {
            let Some(f) = formatter else { continue };
            let short = parts::collect(&f.format(input), Nesting::Outer, &datetime_part_kind);
            let Some(name) = short.iter().find(|p| p.kind == kind) else {
                continue;
            };
            // Numeric months ("11月") stay as the long pattern writes them.
            let numeric = |v: &str| v.chars().any(char::is_numeric);
            for p in out.iter_mut() {
                if p.kind == kind && !numeric(&p.value) && !numeric(&name.value) {
                    p.value.clone_from(&name.value);
                }
            }
        }
    }
}

impl Fixups {
    fn is_empty(&self) -> bool {
        self.h24.is_none()
            && self.flexible.is_none()
            && self.cyclic.is_none()
            && self.names.is_none()
    }

    fn fix_hour(&self, input: &Input, part: &mut FormatPart) {
        if let Some(h24) = &self.h24
            && part.kind == "hour"
            && input.time.hour.number() == 0
        {
            part.value.clone_from(h24);
        }
    }

    fn apply(&self, input: &Input, out: &mut Vec<FormatPart>) {
        if let Some(c) = &self.cyclic {
            c.apply(input, out);
        }
        if let Some(n) = &self.names {
            n.apply(input, out);
        }
        for p in out.iter_mut() {
            self.fix_hour(input, p);
        }
        if let Some(f) = &self.flexible {
            f.apply(input, out);
        }
    }
}

/// Chinese and Dangi `dateStyle` dates written with CLDR's `dateFormats` pattern where it shows
/// the cyclic year ("2025乙巳年十月廿一"): ICU4X picks its patterns by skeleton, and CLDR's
/// skeletons for these leave the cyclic year out.
#[derive(Debug)]
struct CyclicYear {
    /// The year alone, which ICU4X writes with its cyclic name ("2025乙巳年").
    year: DateTimeFormatter<CompositeFieldSet>,
    pattern: Vec<PatternItem>,
}

impl CyclicYear {
    fn class(c: char) -> Option<char> {
        Some(match c {
            'r' | 'U' | 'M' | 'd' | 'E' => c,
            'L' => 'M',
            'c' => 'E',
            _ => return None,
        })
    }

    fn new(pattern: &str, prefs: DateTimeFormatterPreferences) -> Result<Option<Self>> {
        // Only patterns of the fields this knows: anything else stays as ICU4X writes it.
        if parse_pattern_with(pattern, |c| c.is_ascii_alphabetic().then_some(c))
            .iter()
            .any(|i| matches!(i, PatternItem::Field(c, _) if Self::class(*c).is_none()))
        {
            return Ok(None);
        }
        let year = DateTimeFormatter::try_new_with_buffer_provider(
            data::provider()?,
            prefs,
            bag_field_set(&Fields {
                weekday: None,
                era: None,
                year: Some("numeric"),
                month: None,
                day: None,
                day_period: None,
                hour: None,
                minute: None,
                second: None,
                fsd: None,
                tz_name: None,
            })?,
        )
        .map_err(|e| FormatError::Data(format!("{e:?}")))?;
        Ok(Some(Self {
            year,
            pattern: parse_pattern_with(pattern, Self::class),
        }))
    }

    fn apply(&self, input: &Input, out: &mut Vec<FormatPart>) {
        let year = parts::collect(
            &self.year.format(input),
            Nesting::Outer,
            &datetime_part_kind,
        );
        let find = |kind: &str| {
            out.iter()
                .chain(&year)
                .find(|p| p.kind == kind)
                .map(|p| p.value.clone())
        };
        let mut fixed = Vec::new();
        for item in &self.pattern {
            match item {
                PatternItem::Literal(s) => parts::push(&mut fixed, "literal", s),
                PatternItem::Field(c, _) => {
                    let kind = match c {
                        'r' => "relatedYear",
                        'U' => "yearName",
                        'M' => "month",
                        'd' => "day",
                        _ => "weekday",
                    };
                    let Some(value) = find(kind) else { return };
                    parts::push_new(&mut fixed, kind, &value);
                }
            }
        }
        *out = fixed;
    }
}

/// A token of a CLDR `Bh`/`Bhm`/`Bhms` pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Item {
    Literal(String),
    Hour,
    Minute,
    Second,
    Period,
}

/// Parses a flexible day period pattern; `None` if it has fields other than h/m/s/B.
fn parse_flexible(pattern: &str) -> Option<Vec<Item>> {
    let mut items = Vec::new();
    let mut literal = String::new();
    let mut chars = pattern.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        if c == '\'' {
            if chars.peek() == Some(&'\'') {
                chars.next();
                literal.push('\'');
            } else {
                quoted = !quoted;
            }
            continue;
        }
        if quoted || !c.is_ascii_alphabetic() {
            literal.push(c);
            continue;
        }
        while chars.peek() == Some(&c) {
            chars.next();
        }
        let item = match c {
            'h' | 'H' | 'K' | 'k' => Item::Hour,
            'm' => Item::Minute,
            's' => Item::Second,
            'B' | 'a' | 'b' => Item::Period,
            _ => return None,
        };
        if !literal.is_empty() {
            items.push(Item::Literal(core::mem::take(&mut literal)));
        }
        items.push(item);
    }
    if !literal.is_empty() {
        items.push(Item::Literal(literal));
    }
    Some(items)
}

/// Flexible day periods (`dayPeriod`: "in the afternoon"), from CLDR's `dayPeriodRuleSet` and
/// names, laid out with the locale's `Bh`/`Bhm`/`Bhms` pattern as ICU's `B` field is.
#[derive(Debug)]
struct Flexible {
    extras: DataPayload<DatetimeExtrasV1>,
    /// 0 narrow (`BBBBB`), 1 abbreviated (`B`), 2 wide (`BBBB`).
    width: usize,
    /// The time fields alone, to find (and replace) the time in the full output.
    time: DateTimeFormatter<CompositeFieldSet>,
    /// The `B` pattern for the shown time fields; `None` for a day period alone.
    pattern: Option<Vec<Item>>,
    shows_minute: bool,
    shows_second: bool,
}

impl Flexible {
    fn new(
        extras: DataPayload<DatetimeExtrasV1>,
        width: &str,
        fields: &Fields<'_>,
        prefs: DateTimeFormatterPreferences,
    ) -> Result<Option<Self>> {
        let time_fields = Fields {
            weekday: None,
            era: None,
            year: None,
            month: None,
            day: None,
            tz_name: None,
            ..*fields
        };
        let time = DateTimeFormatter::try_new_with_buffer_provider(
            data::provider()?,
            prefs,
            bag_field_set(&time_fields)?,
        )
        .map_err(|e| FormatError::Data(format!("{e:?}")))?;
        let pattern = if fields.hour.is_some() {
            let index = if fields.second.is_some() {
                2
            } else {
                usize::from(fields.minute.is_some())
            };
            let source = extras
                .get()
                .flexible_patterns
                .get(index)
                .unwrap_or_default()
                .to_owned();
            parse_flexible(&source)
        } else {
            Some(vec![Item::Period])
        };
        Ok(Some(Self {
            extras,
            width: match width {
                "narrow" => 0,
                "short" => 1,
                _ => 2,
            },
            time,
            pattern,
            shows_minute: fields.minute.is_some(),
            shows_second: fields.second.is_some(),
        }))
    }

    /// The flexible day period name for this time (ICU's rules: `noon` only at exactly 12:00 as
    /// shown, `midnight` never, else the hour's period; AM/PM where the locale has no name).
    fn name(&self, input: &Input) -> String {
        let ex = self.extras.get();
        let hour = usize::from(input.time.hour.number());
        let minute = input.time.minute.number();
        let second = input.time.second.number();
        let mut candidates = Vec::with_capacity(4);
        if hour == 12
            && ex.has_noon
            && (!self.shows_minute || minute == 0)
            && (!self.shows_second || second == 0)
        {
            candidates.push(NOON);
        }
        candidates.push(usize::from(ex.day_period_rules.get(hour).unwrap_or(0)));
        candidates.push(if hour < 12 { AM } else { PM });
        for width in [self.width, 1] {
            for &period in &candidates {
                if let Some(name) = ex.day_period_name(width, period) {
                    return name.to_owned();
                }
            }
        }
        String::new()
    }

    /// Replaces the time in `out` with the flexible pattern, or failing that, the day period.
    fn apply(&self, input: &Input, out: &mut Vec<FormatPart>) {
        let name = self.name(input);
        let time_parts = parts::collect(
            &self.time.format(input),
            Nesting::Outer,
            &datetime_part_kind,
        );
        if let Some(replacement) = self.render(&time_parts, &name) {
            let needle = parts::join(&time_parts);
            if splice(out, &needle, &replacement) {
                return;
            }
        }
        self.substitute(&name, out);
    }

    /// Writes the flexible pattern from the time-only parts.
    fn render(&self, time: &[FormatPart], name: &str) -> Option<Vec<FormatPart>> {
        let find = |kind: &str| time.iter().position(|p| p.kind == kind);
        let mut out = Vec::new();
        for item in self.pattern.as_ref()? {
            match item {
                Item::Literal(s) => parts::push(&mut out, "literal", s),
                Item::Hour => parts::push_new(&mut out, "hour", &time.get(find("hour")?)?.value),
                Item::Minute => {
                    parts::push_new(&mut out, "minute", &time.get(find("minute")?)?.value);
                }
                Item::Second => {
                    let i = find("second")?;
                    parts::push_new(&mut out, "second", &time.get(i)?.value);
                    // Fractional seconds follow the seconds, as ICU appends them.
                    if let (Some(sep), Some(frac)) = (time.get(i + 1), time.get(i + 2))
                        && frac.kind == "fractionalSecond"
                    {
                        parts::push(&mut out, "literal", &sep.value);
                        parts::push_new(&mut out, "fractionalSecond", &frac.value);
                    }
                }
                Item::Period => parts::push_new(&mut out, "dayPeriod", name),
            }
        }
        Some(out)
    }

    /// Swaps each AM/PM for the flexible name, with the flexible pattern's spacing next to it.
    fn substitute(&self, name: &str, out: &mut [FormatPart]) {
        let pattern = self.pattern.as_deref().unwrap_or_default();
        let period = pattern.iter().position(|i| *i == Item::Period);
        let spacing = |i: Option<usize>| match i.and_then(|i| pattern.get(i)) {
            Some(Item::Literal(s)) if s.trim().is_empty() => Some(s.clone()),
            _ => None,
        };
        let before = spacing(period.and_then(|p| p.checked_sub(1)));
        let after = spacing(period.map(|p| p + 1));
        for i in 0..out.len() {
            if out[i].kind != "dayPeriod" {
                continue;
            }
            name.clone_into(&mut out[i].value);
            if let (Some(s), Some(prev)) = (&before, i.checked_sub(1).and_then(|j| out.get_mut(j)))
                && prev.kind == "literal"
                && prev.value.trim().is_empty()
            {
                prev.value.clone_from(s);
            }
            if let (Some(s), Some(next)) = (&after, out.get_mut(i + 1))
                && next.kind == "literal"
                && next.value.trim().is_empty()
            {
                next.value.clone_from(s);
            }
        }
    }
}

/// Replaces the first occurrence of `needle` in the text of `out` with `replacement`, splitting
/// literals at the edges. `false` (and `out` unchanged) if it isn't there or would split a field.
fn splice(out: &mut Vec<FormatPart>, needle: &str, replacement: &[FormatPart]) -> bool {
    if needle.is_empty() {
        return false;
    }
    let text = parts::join(out);
    let Some(start) = text.find(needle) else {
        return false;
    };
    let end = start + needle.len();
    let source = out.first().and_then(|p| p.source.clone());
    let mut result = Vec::with_capacity(out.len() + replacement.len());
    let mut offset = 0;
    let mut inserted = false;
    for p in out.iter() {
        let (from, to) = (offset, offset + p.value.len());
        offset = to;
        if to <= start || from >= end {
            if from >= end && !inserted {
                return false;
            }
            parts::push_from(&mut result, &p.kind, &p.value, p.source.as_deref());
            continue;
        }
        // This part overlaps the time: only literals may be cut.
        if p.kind != "literal" && (from < start || to > end) {
            return false;
        }
        if from < start {
            let Some(head) = p.value.get(..start - from) else {
                return false;
            };
            parts::push_from(&mut result, "literal", head, p.source.as_deref());
        }
        if !inserted {
            for r in replacement {
                let src = r.source.as_deref().or(source.as_deref());
                parts::push_from(&mut result, &r.kind, &r.value, src);
            }
            inserted = true;
        }
        if to > end {
            let Some(tail) = p.value.get(end - from..) else {
                return false;
            };
            parts::push_from(&mut result, "literal", tail, p.source.as_deref());
        }
    }
    if !inserted {
        return false;
    }
    *out = result;
    true
}

#[derive(Debug, Clone, Copy)]
struct Fields<'a> {
    weekday: Option<&'a str>,
    era: Option<&'a str>,
    year: Option<&'a str>,
    month: Option<&'a str>,
    day: Option<&'a str>,
    day_period: Option<&'a str>,
    hour: Option<&'a str>,
    minute: Option<&'a str>,
    second: Option<&'a str>,
    fsd: Option<u32>,
    tz_name: Option<&'a str>,
}

impl Fields<'_> {
    const fn blank() -> Self {
        Self {
            weekday: None,
            era: None,
            year: None,
            month: None,
            day: None,
            day_period: None,
            hour: None,
            minute: None,
            second: None,
            fsd: None,
            tz_name: None,
        }
    }
}

type Build<'a> = dyn Fn(CompositeFieldSet) -> Result<DateTimeFormatter<CompositeFieldSet>> + 'a;

/// The hour cycle the locale and options ask for (`h23` for de, `h12` for en, `h11` for
/// ja-u-hc-h11), read from the pattern of a plain hour and minute.
fn plain_time_cycle(build: &Build<'_>) -> Result<&'static str> {
    let plain = Fields {
        hour: Some("numeric"),
        minute: Some("numeric"),
        ..Fields::blank()
    };
    let f = build(bag_field_set(&plain)?)?;
    let pattern = f
        .format(&ZonedDateTime {
            date: Date::from_rata_die(RataDie::new(UNIX_EPOCH_RD), Iso),
            time: Time::start_of_day(),
            zone: TimeZone::UNKNOWN
                .with_offset(None)
                .at_date_time(icu_time::DateTime {
                    date: Date::from_rata_die(RataDie::new(UNIX_EPOCH_RD), Iso),
                    time: Time::start_of_day(),
                }),
        })
        .pattern()
        .write_to_string()
        .into_owned();
    Ok(PatternFields::of(&pattern).hour_cycle.unwrap_or("h23"))
}

/// How a component bag with both date and time (or zone) fields is written, where ICU4X's own
/// field sets don't match ICU's pattern generator (`None`: ICU4X's output is used):
///
/// - a weekday with a time uses CLDR's `availableFormats` pattern for it (`Ehm`: en "Saturday
///   9:00 AM"), where the locale has one;
/// - anything else is the date fields and the time fields each formatted alone, joined by the
///   locale's `dateTimeFormats` glue for the date's length (de "Samstag, 10 Uhr", "2026, 10
///   Uhr"; en "2026, Eastern Standard Time"; fr "10 09:00").
fn bag_render(
    locales: &[String],
    o: &DateTimeFormatOptions,
    bag: &Bag<'_>,
    extras: Option<&DataPayload<DatetimeExtrasV1>>,
    prefs: DateTimeFormatterPreferences,
    build: &Build<'_>,
) -> Result<Option<(Render, String)>> {
    let has_date = bag.weekday.is_some()
        || bag.era.is_some()
        || bag.year.is_some()
        || bag.month.is_some()
        || bag.day.is_some();
    let has_time = bag.hour.is_some()
        || bag.minute.is_some()
        || bag.second.is_some()
        || bag.fsd.is_some()
        || bag.day_period.is_some();
    // A pack from before the glue patterns were in it: ICU4X's own output.
    let Some(ex) = extras.filter(|e| e.get().glue("short").is_some()) else {
        return Ok(None);
    };
    let ex = ex.get();
    if !has_date || !(has_time || bag.tz_name.is_some()) {
        return Ok(None);
    }
    let weekday_only = bag.weekday.is_some()
        && bag.era.is_none()
        && bag.year.is_none()
        && bag.month.is_none()
        && bag.day.is_none();
    if weekday_only && bag.day_period.is_some() {
        // ICU4X already writes these as ICU does ("Thursday 3 in the afternoon").
        return Ok(None);
    }
    // A weekday with a time has a CLDR pattern of its own (`Ehm`), used where it has every
    // field asked for (ICU's pattern generator splits the rest, zones included).
    let weekday_time =
        if weekday_only && bag.fsd.is_none() && bag.tz_name.is_none() && bag.hour.is_some() {
            weekday_time_pattern(ex, bag, plain_time_cycle(build)?)
        } else {
            None
        };
    let shared = DateTimeFormatOptions {
        calendar: o.calendar.clone(),
        numbering_system: o.numbering_system.clone(),
        time_zone: o.time_zone.clone(),
        hour12: o.hour12,
        hour_cycle: o.hour_cycle.clone(),
        ..Default::default()
    };
    let date = DateTimeFormat::new(
        locales,
        &DateTimeFormatOptions {
            weekday: o.weekday.clone(),
            era: o.era.clone(),
            year: o.year.clone(),
            month: o.month.clone(),
            day: o.day.clone(),
            ..shared.clone()
        },
    )?;
    let (time, time_pattern) = match bag.tz_name {
        Some(z) if !has_time => {
            let letters = crate::datetime_patterns::zone_letters(z);
            (
                TimeSide::Zone(Box::new(PatternEngine::new(letters, prefs)?)),
                letters.to_owned(),
            )
        }
        _ => {
            let f = DateTimeFormat::new(
                locales,
                &DateTimeFormatOptions {
                    day_period: o.day_period.clone(),
                    hour: o.hour.clone(),
                    minute: o.minute.clone(),
                    second: o.second.clone(),
                    fractional_second_digits: o.fractional_second_digits,
                    time_zone_name: o.time_zone_name.clone(),
                    ..shared
                },
            )?;
            let p = f.pattern.clone();
            (TimeSide::Format(Box::new(f)), p)
        }
    };
    let glue = ex.at_time_glue(glue_length(bag)).unwrap_or("{1} {0}");
    let pattern = glue
        .replace("{1}", &date.pattern)
        .replace("{0}", &time_pattern);
    let joined = Box::new(Joined {
        date,
        time,
        glue: split_glue(glue),
        range_glue: split_glue(ex.glue("medium").unwrap_or("{1} {0}")),
    });
    Ok(Some(match weekday_time {
        Some(p) => (
            Render::WeekdayTime(PatternEngine::new(&p, prefs)?, joined),
            p,
        ),
        None => (Render::Joined(joined), pattern),
    }))
}

fn style_field_set(
    date: Option<&str>,
    time: Option<&str>,
    year_style: YearStyle,
) -> Result<CompositeFieldSet> {
    let length = |s: &str| match s {
        "full" | "long" => Length::Long,
        "medium" => Length::Medium,
        _ => Length::Short,
    };
    let mut b = FieldSetBuilder::new();
    if let Some(d) = date {
        b.length = Some(length(d));
        b.date_fields = Some(if d == "full" {
            DateFields::YMDE
        } else {
            DateFields::YMD
        });
        if year_style != YearStyle::Auto {
            b.year_style = Some(year_style);
        }
    }
    if let Some(t) = time {
        if b.length.is_none() {
            b.length = Some(length(t));
        }
        b.time_precision = Some(match t {
            "short" => TimePrecision::Minute,
            _ => TimePrecision::Second,
        });
        b.zone_style = match t {
            "full" => Some(ZoneStyle::SpecificLong),
            "long" => Some(ZoneStyle::SpecificShort),
            _ => None,
        };
    }
    b.build_composite().map_err(|e| {
        range(format!(
            "Unsupported dateStyle/timeStyle combination: {e:?}"
        ))
    })
}

fn bag_field_set(f: &Fields<'_>) -> Result<CompositeFieldSet> {
    let text = |s: &str| match s {
        "narrow" => 0,
        "short" => 1,
        _ => 2,
    };
    let mut bag = DateTimeFieldBag::default();
    bag.weekday = f.weekday.map(|w| {
        [
            field::Weekday::Narrow,
            field::Weekday::Short,
            field::Weekday::Long,
        ][text(w)]
    });
    bag.era = f
        .era
        .map(|e| [field::Era::Narrow, field::Era::Short, field::Era::Long][text(e)]);
    bag.year = f.year.map(|y| {
        if y == "2-digit" {
            field::Year::TwoDigit
        } else {
            field::Year::Numeric
        }
    });
    bag.month = f.month.map(|m| match m {
        "numeric" => field::Month::Numeric,
        "2-digit" => field::Month::TwoDigit,
        "narrow" => field::Month::Narrow,
        "short" => field::Month::Short,
        _ => field::Month::Long,
    });
    bag.day = f.day.map(|d| {
        if d == "2-digit" {
            field::Day::TwoDigit
        } else {
            field::Day::Numeric
        }
    });
    bag.day_period = f.day_period.map(|p| {
        [
            field::DayPeriod::FlexibleNarrow,
            field::DayPeriod::FlexibleShort,
            field::DayPeriod::FlexibleLong,
        ][text(p)]
    });
    bag.hour = f.hour.map(|h| {
        if h == "2-digit" {
            field::Hour::TwoDigit
        } else {
            field::Hour::Numeric
        }
    });
    bag.minute = f.minute.map(|m| {
        if m == "2-digit" {
            field::Minute::TwoDigit
        } else {
            field::Minute::Numeric
        }
    });
    bag.second = f.second.map(|s| {
        if s == "2-digit" {
            field::Second::TwoDigit
        } else {
            field::Second::Numeric
        }
    });
    bag.fractional_second_digits = f.fsd.map(|n| match n {
        1 => field::FractionalSecondDigits::F1,
        2 => field::FractionalSecondDigits::F2,
        _ => field::FractionalSecondDigits::F3,
    });
    bag.time_zone_name = f.tz_name.map(|z| match z {
        "long" => field::TimeZoneName::LongSpecific,
        "shortOffset" => field::TimeZoneName::ShortOffset,
        "longOffset" => field::TimeZoneName::LongOffset,
        "shortGeneric" => field::TimeZoneName::ShortGeneric,
        "longGeneric" => field::TimeZoneName::LongGeneric,
        _ => field::TimeZoneName::ShortSpecific,
    });
    bag.to_field_set_builder().build_composite().map_err(|e| {
        range(format!(
            "Unsupported combination of date-time fields: {e:?}"
        ))
    })
}

/// The fields a UTS #35 pattern shows, as `resolvedOptions()` reports them.
#[derive(Debug, Default, PartialEq, Eq)]
struct PatternFields {
    weekday: Option<&'static str>,
    era: bool,
    year: Option<&'static str>,
    month: Option<&'static str>,
    day: Option<&'static str>,
    hour: Option<&'static str>,
    /// `h` → h12, `H` → h23, `K` → h11, `k` → h24.
    hour_cycle: Option<&'static str>,
    minute: Option<&'static str>,
    second: Option<&'static str>,
    fractional_digits: Option<u32>,
    zone: bool,
}

impl PatternFields {
    fn of(pattern: &str) -> Self {
        let numeric = |n: usize| if n == 2 { "2-digit" } else { "numeric" };
        let text = |n: usize| match n {
            4 => "long",
            5 => "narrow",
            _ => "short",
        };
        let mut f = Self::default();
        let mut chars = pattern.chars().peekable();
        let mut quoted = false;
        while let Some(c) = chars.next() {
            if c == '\'' {
                quoted = !quoted;
                continue;
            }
            if quoted || !c.is_ascii_alphabetic() {
                continue;
            }
            let mut n = 1;
            while chars.peek() == Some(&c) {
                chars.next();
                n += 1;
            }
            match c {
                'E' | 'c' | 'e' => f.weekday = Some(text(n)),
                'G' => f.era = true,
                // `r` (related Gregorian year) and `U` (cyclic year name) aren't `year`, so a
                // Chinese-calendar year reports none, as in `Intl`.
                'y' | 'Y' | 'u' => f.year = Some(numeric(n)),
                'M' | 'L' => {
                    f.month = Some(match n {
                        1 => "numeric",
                        2 => "2-digit",
                        n => text(n),
                    });
                }
                'd' => f.day = Some(numeric(n)),
                'h' | 'H' | 'K' | 'k' => {
                    f.hour = Some(numeric(n));
                    f.hour_cycle = Some(match c {
                        'h' => "h12",
                        'H' => "h23",
                        'K' => "h11",
                        _ => "h24",
                    });
                }
                'm' => f.minute = Some(numeric(n)),
                's' => f.second = Some(numeric(n)),
                #[allow(clippy::cast_possible_truncation)]
                'S' => f.fractional_digits = Some(n.min(3) as u32),
                'z' | 'Z' | 'O' | 'v' | 'V' | 'X' | 'x' => f.zone = true,
                _ => {}
            }
        }
        f
    }
}

fn datetime_part_kind(p: writeable::Part) -> Option<&'static str> {
    use icu_datetime::parts as dt;
    use icu_decimal::parts as dp;
    Some(match p {
        _ if p == dt::ERA => "era",
        _ if p == dt::YEAR || p == dt::EXTENDED_YEAR => "year",
        _ if p == dt::RELATED_YEAR => "relatedYear",
        _ if p == dt::YEAR_NAME => "yearName",
        _ if p == dt::MONTH => "month",
        _ if p == dt::DAY => "day",
        _ if p == dt::WEEKDAY => "weekday",
        _ if p == dt::DAY_PERIOD => "dayPeriod",
        _ if p == dt::HOUR => "hour",
        _ if p == dt::MINUTE => "minute",
        _ if p == dt::SECOND => "second",
        _ if p == dt::TIME_ZONE_NAME => "timeZoneName",
        // Fractional seconds are written by a decimal formatter inside `second`.
        _ if p == dp::DECIMAL => "literal",
        _ if p == dp::FRACTION => "fractionalSecond",
        _ => return None,
    })
}
