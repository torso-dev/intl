//! Date-time patterns ICU4X's field sets can't express, formatted from a UTS #35 pattern with
//! ICU4X's Gregorian names: the ISO 8601 calendar (CLDR's root `iso8601` patterns) and CLDR
//! `availableFormats` patterns for a weekday with a time (`Ehm` → "E h:mm a").

use core::fmt;

use icu_calendar::Gregorian;
use icu_datetime::DateTimeFormatterPreferences;
use icu_datetime::fieldsets::enums::CompositeFieldSet;
use icu_datetime::pattern::{DateTimePattern, FixedCalendarDateTimeNames};
use icu_provider::buf::AsDeserializingBufferProvider;
use icu_time::ZonedDateTime;
use writeable::{PartsWrite, TryWriteable, Writeable};

use crate::data;
use crate::error::{FormatError, Result};
use crate::parts::{self, FormatPart, Nesting};

/// A pattern and the Gregorian names and digits it needs.
#[derive(Debug)]
pub(crate) struct PatternEngine {
    names: FixedCalendarDateTimeNames<Gregorian, CompositeFieldSet>,
    pattern: DateTimePattern,
}

/// Writes a pattern's output whatever names were missing (ICU4X writes a fallback for those).
struct Lossy<'a>(icu_datetime::pattern::FormattedDateTimePattern<'a>);

impl Writeable for Lossy<'_> {
    fn write_to_parts<S: PartsWrite + ?Sized>(&self, sink: &mut S) -> fmt::Result {
        self.0.try_write_to_parts(sink).map(|_| ())
    }
}

impl PatternEngine {
    pub(crate) fn new(pattern: &str, prefs: DateTimeFormatterPreferences) -> Result<Self> {
        let provider = data::provider()?;
        let parsed: DateTimePattern = pattern
            .parse()
            .map_err(|e| FormatError::Data(format!("bad pattern {pattern}: {e:?}")))?;
        let mut names =
            FixedCalendarDateTimeNames::<Gregorian, CompositeFieldSet>::try_new_with_buffer_provider(
                provider, prefs,
            )?;
        names
            .load_for_pattern(&provider.as_deserializing(), &parsed)
            .map_err(|e| FormatError::Data(format!("{e:?}")))?;
        Ok(Self {
            names,
            pattern: parsed,
        })
    }

    pub(crate) fn parts<F: Fn(writeable::Part) -> Option<&'static str>>(
        &self,
        input: &super::datetime::Input,
        kind: &F,
    ) -> Vec<FormatPart> {
        let gregorian = ZonedDateTime {
            date: input.date.to_calendar(Gregorian),
            time: input.time,
            zone: input.zone,
        };
        let formatted = self
            .names
            .with_pattern_unchecked(&self.pattern)
            .format(&gregorian);
        parts::collect(&Lossy(formatted), Nesting::Outer, kind)
    }
}

/// CLDR root's `iso8601` `availableFormats` (its names alias the Gregorian ones). The space
/// before a day period is U+202F, as in CLDR's Gregorian patterns since CLDR 42.
const ISO_FORMATS: &[(&str, &str)] = &[
    ("d", "d"),
    ("E", "ccc"),
    ("Ed", "d, E"),
    ("Ehm", "E h:mm\u{202f}a"),
    ("EHm", "E HH:mm"),
    ("Ehms", "E h:mm:ss\u{202f}a"),
    ("EHms", "E HH:mm:ss"),
    ("Gy", "G y"),
    ("GyMd", "G y-MM-dd"),
    ("GyMMM", "G y MMM"),
    ("GyMMMd", "G y MMM d"),
    ("GyMMMEd", "G y MMM d, E"),
    ("h", "h\u{202f}a"),
    ("H", "HH"),
    ("hm", "h:mm\u{202f}a"),
    ("Hm", "HH:mm"),
    ("hms", "h:mm:ss\u{202f}a"),
    ("Hms", "HH:mm:ss"),
    ("hmsv", "h:mm:ss\u{202f}a v"),
    ("Hmsv", "HH:mm:ss v"),
    ("hmv", "h:mm\u{202f}a v"),
    ("Hmv", "HH:mm v"),
    ("M", "L"),
    ("Md", "MM-dd"),
    ("MEd", "MM-dd, E"),
    ("MMM", "LLL"),
    ("MMMd", "MMM d"),
    ("MMMEd", "MMM d, E"),
    ("MMMMd", "MMMM d"),
    ("ms", "mm:ss"),
    ("y", "y"),
    ("yM", "y-MM"),
    ("yMd", "y-MM-dd"),
    ("yMEd", "y-MM-dd, E"),
    ("yMMM", "y MMM"),
    ("yMMMd", "y MMM d"),
    ("yMMMEd", "y MMM d, E"),
    ("yMMMM", "y MMMM"),
];

/// CLDR root's `iso8601` `dateFormats` and `timeFormats`, full to short.
const ISO_DATE_STYLES: [&str; 4] = ["y MMMM d, EEEE", "y MMMM d", "y MMM d", "y-MM-dd"];
const ISO_TIME_STYLES: [&str; 4] = ["HH:mm:ss zzzz", "HH:mm:ss z", "HH:mm:ss", "HH:mm"];
/// CLDR root's `iso8601` `dateTimeFormats` (every length) and `Timezone` `appendItems`.
const ISO_GLUE: &str = "{1} {0}";

fn iso_format(id: &str) -> Option<&'static str> {
    ISO_FORMATS.iter().find(|(i, _)| *i == id).map(|(_, p)| *p)
}

/// The fields of a component bag, as `Intl` option values.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Bag<'a> {
    pub weekday: Option<&'a str>,
    pub era: Option<&'a str>,
    pub year: Option<&'a str>,
    pub month: Option<&'a str>,
    pub day: Option<&'a str>,
    pub day_period: Option<&'a str>,
    pub hour: Option<&'a str>,
    pub minute: Option<&'a str>,
    pub second: Option<&'a str>,
    pub fsd: Option<u32>,
    pub tz_name: Option<&'a str>,
}

impl Bag<'_> {
    fn has_time(&self) -> bool {
        self.hour.is_some() || self.minute.is_some() || self.second.is_some() || self.fsd.is_some()
    }
}

/// The pattern letters for `timeZoneName`.
pub(crate) fn zone_letters(tz_name: &str) -> &'static str {
    match tz_name {
        "long" => "zzzz",
        "shortOffset" => "O",
        "longOffset" => "OOOO",
        "shortGeneric" => "v",
        "longGeneric" => "vvvv",
        _ => "z",
    }
}

/// Rewrites each field of `pattern` (outside quotes) with `f(letter, width)`.
fn map_fields(pattern: &str, mut f: impl FnMut(char, usize) -> String) -> String {
    let mut out = String::new();
    let mut chars = pattern.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        if c == '\'' {
            quoted = !quoted;
            out.push(c);
            continue;
        }
        if quoted || !c.is_ascii_alphabetic() {
            out.push(c);
            continue;
        }
        let mut n = 1;
        while chars.peek() == Some(&c) {
            chars.next();
            n += 1;
        }
        out.push_str(&f(c, n));
    }
    out
}

fn repeat(c: char, n: usize) -> String {
    core::iter::repeat_n(c, n).collect()
}

fn text_width(value: &str) -> usize {
    match value {
        "long" => 4,
        "narrow" => 5,
        _ => 3,
    }
}

/// Field widths as the bag asks (ICU's `adjustFieldTypes`): names at the requested length,
/// numbers at least as wide as asked.
fn adjust(pattern: &str, bag: &Bag<'_>, cycle: &str) -> String {
    map_fields(pattern, |c, n| match c {
        'M' | 'L' => match bag.month {
            Some(m @ ("short" | "long" | "narrow")) => repeat(c, text_width(m)),
            Some("2-digit") => repeat(c, n.max(2)),
            _ => repeat(c, n),
        },
        'E' => match bag.weekday {
            Some("long") => repeat(c, 4),
            Some("narrow") => repeat(c, 5),
            _ => repeat(c, n.min(3)),
        },
        'c' => repeat(c, bag.weekday.map_or(3, text_width)),
        'G' => match bag.era {
            Some("long") => repeat(c, 4),
            Some("narrow") => repeat(c, 5),
            _ => repeat(c, 1),
        },
        'y' if bag.year == Some("2-digit") => repeat(c, 2),
        'd' if bag.day == Some("2-digit") => repeat(c, 2),
        'h' | 'H' => {
            let letter = match (c, cycle) {
                ('h', "h11") => 'K',
                (c, _) => c,
            };
            repeat(letter, if bag.hour == Some("2-digit") { 2 } else { n })
        }
        'v' | 'z' => bag
            .tz_name
            .map_or_else(|| repeat(c, n), |z| zone_letters(z).to_owned()),
        's' => match bag.fsd {
            Some(f) => format!("{}.{}", repeat('s', n), repeat('S', f as usize)),
            None => repeat(c, n),
        },
        c => repeat(c, n),
    })
}

fn twelve_hour(cycle: &str) -> bool {
    matches!(cycle, "h11" | "h12")
}

/// The ISO 8601 pattern for a date bag, from root's `iso8601` `availableFormats`.
fn iso_date(bag: &Bag<'_>) -> Option<String> {
    let id = |era: bool, month: &str| {
        format!(
            "{}{}{month}{}{}",
            if era { "G" } else { "" },
            if bag.year.is_some() { "y" } else { "" },
            if bag.weekday.is_some() { "E" } else { "" },
            if bag.day.is_some() { "d" } else { "" },
        )
    };
    let months: &[&str] = match bag.month {
        None => &[""],
        Some("long") => &["MMMM", "MMM"],
        Some("short" | "narrow") => &["MMM"],
        Some(_) => &["M"],
    };
    let era = bag.era.is_some();
    for month in months {
        if let Some(p) = iso_format(&id(era, month)) {
            return Some(p.to_owned());
        }
    }
    if era {
        // Root's `Era` appendItem: `{0} {1}`.
        for month in months {
            if let Some(p) = iso_format(&id(false, month)) {
                return Some(format!("{p} G"));
            }
        }
    }
    None
}

/// The ISO 8601 pattern for a time bag (and zone), or `None` for a time ICU's root data has no
/// pattern for (minutes alone).
fn iso_time(bag: &Bag<'_>, cycle: &str, weekday: bool) -> Option<String> {
    if bag.day_period.is_some() && bag.hour.is_none() {
        return None;
    }
    let hour = match bag.hour {
        Some(_) if twelve_hour(cycle) => "h",
        Some(_) => "H",
        None => "",
    };
    let minute = bag.minute.is_some() || (bag.hour.is_some() && bag.second.is_some());
    let second = bag.second.is_some() || bag.fsd.is_some();
    let id = format!(
        "{}{hour}{}{}",
        if weekday { "E" } else { "" },
        if minute { "m" } else { "" },
        if second { "s" } else { "" },
    );
    let zone = bag.tz_name.is_some();
    if id.is_empty() {
        return zone.then(|| "v".to_owned());
    }
    if zone && let Some(p) = iso_format(&format!("{id}v")) {
        return Some(p.to_owned());
    }
    let p = iso_format(&id)?;
    Some(if zone { format!("{p} v") } else { p.to_owned() })
}

/// The ISO 8601 calendar's pattern for a `dateStyle`/`timeStyle` pair or a component bag, in
/// the hour cycle `cycle` (`h12`; `h24` is written as `h23`): CLDR root's `iso8601` data, its
/// names and digits the locale's (`2023-11-14`, "2023 November 14"). `None` for a bag root has
/// no pattern for.
pub(crate) fn iso_pattern(
    date_style: Option<&str>,
    time_style: Option<&str>,
    bag: &Bag<'_>,
    cycle: &str,
) -> Option<String> {
    const STYLES: [&str; 4] = ["full", "long", "medium", "short"];
    let style = |s: &str| STYLES.iter().position(|x| *x == s);
    if date_style.is_some() || time_style.is_some() {
        let date = date_style.and_then(style).map(|i| ISO_DATE_STYLES[i]);
        let time = time_style.and_then(style).map(|i| {
            let p = ISO_TIME_STYLES[i];
            if twelve_hour(cycle) {
                // The locale's 12-hour clock, as Intl's hourCycle default asks: `hh:mm:ss a`.
                let letter = if cycle == "h11" { "KK" } else { "hh" };
                let p = p.replacen("HH", letter, 1);
                match p.find(" z") {
                    Some(i) => format!("{}\u{202f}a{}", &p[..i], &p[i..]),
                    None => format!("{p}\u{202f}a"),
                }
            } else {
                p.to_owned()
            }
        });
        return Some(match (date, time) {
            (Some(d), Some(t)) => ISO_GLUE.replace("{1}", d).replace("{0}", &t),
            (Some(d), None) => d.to_owned(),
            (None, Some(t)) => t,
            (None, None) => return None,
        });
    }
    let has_date = bag.weekday.is_some()
        || bag.era.is_some()
        || bag.year.is_some()
        || bag.month.is_some()
        || bag.day.is_some();
    let has_time = bag.has_time() || bag.day_period.is_some() || bag.tz_name.is_some();
    let weekday_only = bag.weekday.is_some()
        && bag.era.is_none()
        && bag.year.is_none()
        && bag.month.is_none()
        && bag.day.is_none();
    let pattern = if weekday_only
        && bag.has_time()
        && let Some(t) = iso_time(bag, cycle, true)
    {
        t
    } else {
        let date = if has_date { Some(iso_date(bag)?) } else { None };
        let time = if has_time {
            Some(iso_time(bag, cycle, false)?)
        } else {
            None
        };
        match (date, time) {
            (Some(d), Some(t)) => ISO_GLUE.replace("{1}", &d).replace("{0}", &t),
            (Some(d), None) => d,
            (None, Some(t)) => t,
            (None, None) => return None,
        }
    };
    Some(adjust(&pattern, bag, cycle))
}

/// CLDR's pattern for a weekday with a time (`Ehm`, `EHms`, an hour alone with `Eh`), the
/// weekday and hour at the bag's widths and any zone appended with `zone_append`, or `None`
/// where the locale has no such pattern.
pub(crate) fn weekday_time_pattern(
    extras: &crate::provider::datetime::DatetimeExtras<'_>,
    bag: &Bag<'_>,
    cycle: &str,
) -> Option<String> {
    let hour = if twelve_hour(cycle) { "h" } else { "H" };
    bag.hour?;
    let id = format!(
        "E{hour}{}{}",
        if bag.minute.is_some() || bag.second.is_some() {
            "m"
        } else {
            ""
        },
        if bag.second.is_some() { "s" } else { "" },
    );
    let mut pattern = extras.time_pattern(&id)?.to_owned();
    if let Some(z) = bag.tz_name {
        let append = extras.zone_append().unwrap_or("{0} {1}");
        pattern = append
            .replace("{0}", &pattern)
            .replace("{1}", zone_letters(z));
    }
    Some(adjust(&pattern, bag, cycle))
}

/// The length of the `dateTimeFormats` glue ICU's pattern generator joins a date bag and a time
/// with: full for a long month and a weekday, long for a long month, medium for an abbreviated
/// one, short otherwise.
pub(crate) fn glue_length(bag: &Bag<'_>) -> &'static str {
    match bag.month {
        Some("long") if bag.weekday.is_some() => "full",
        Some("long") => "long",
        Some("short") => "medium",
        _ => "short",
    }
}

/// A `dateTimeFormats` glue pattern as literal text and the date (`{1}`) and time (`{0}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GluePiece {
    Literal(String),
    Date,
    Time,
}

pub(crate) fn split_glue(glue: &str) -> Vec<GluePiece> {
    let mut out = Vec::new();
    let mut literal = String::new();
    let mut chars = glue.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        match c {
            '\'' if chars.peek() == Some(&'\'') => {
                chars.next();
                literal.push('\'');
            }
            '\'' => quoted = !quoted,
            '{' if !quoted && matches!(chars.peek(), Some('0' | '1')) => {
                let which = chars.next();
                if chars.peek() == Some(&'}') {
                    chars.next();
                }
                if !literal.is_empty() {
                    out.push(GluePiece::Literal(core::mem::take(&mut literal)));
                }
                out.push(if which == Some('1') {
                    GluePiece::Date
                } else {
                    GluePiece::Time
                });
            }
            c => literal.push(c),
        }
    }
    if !literal.is_empty() {
        out.push(GluePiece::Literal(literal));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_patterns() {
        let bag = Bag {
            year: Some("numeric"),
            month: Some("numeric"),
            day: Some("numeric"),
            ..Bag::default()
        };
        assert_eq!(iso_pattern(None, None, &bag, "h12").unwrap(), "y-MM-dd");
        let bag = Bag {
            year: Some("numeric"),
            month: Some("long"),
            day: Some("numeric"),
            hour: Some("numeric"),
            minute: Some("2-digit"),
            ..Bag::default()
        };
        assert_eq!(
            iso_pattern(None, None, &bag, "h23").unwrap(),
            "y MMMM d HH:mm"
        );
        assert_eq!(
            iso_pattern(Some("short"), Some("full"), &Bag::default(), "h12").unwrap(),
            "y-MM-dd hh:mm:ss\u{202f}a zzzz"
        );
        let bag = Bag {
            weekday: Some("long"),
            hour: Some("numeric"),
            minute: Some("numeric"),
            ..Bag::default()
        };
        assert_eq!(
            iso_pattern(None, None, &bag, "h11").unwrap(),
            "EEEE K:mm\u{202f}a"
        );
        let minutes = Bag {
            minute: Some("numeric"),
            ..Bag::default()
        };
        assert_eq!(iso_pattern(None, None, &minutes, "h23"), None);
    }

    #[test]
    fn glue() {
        assert_eq!(
            split_glue("{1} 'à' {0}"),
            [
                GluePiece::Date,
                GluePiece::Literal(" à ".into()),
                GluePiece::Time
            ]
        );
    }
}
