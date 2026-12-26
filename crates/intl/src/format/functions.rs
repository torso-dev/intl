//! The default functions (`:string`, `:number`, `:integer`, `:offset`, `:percent`, `:currency`,
//! `:unit`, `:date`, `:time`, `:datetime`) on Torso Format's formatters.

use torso_format::{
    DateTimeFormatOptions, Decimal, NumberFormatOptions, NumberInput, PluralRulesOptions,
};

use super::value::{DateKind, Kind, Num, NumberKind, Options, Resolved};
use super::{ErrorKind, Errors};

/// `number-literal` from the spec, strictly: no `+`, no leading zeros, no bare `.5` or `1.`.
pub(crate) fn number_literal(s: &str) -> Option<Decimal> {
    let b = s.as_bytes();
    let mut i = usize::from(b.first() == Some(&b'-'));
    let digits = |i: &mut usize| {
        let start = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - start
    };
    let int_start = i;
    let int = digits(&mut i);
    if int == 0 || (int > 1 && b[int_start] == b'0') {
        return None;
    }
    if b.get(i) == Some(&b'.') {
        i += 1;
        if digits(&mut i) == 0 {
            return None;
        }
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        if digits(&mut i) == 0 {
            return None;
        }
    }
    (i == b.len()).then(|| Decimal::parse(s)).flatten()
}

/// A digit size option: `0`–`99`, as a literal or a number.
fn digit_size(opts: &Options, name: &str, errors: &mut Errors) -> Option<u32> {
    let v = opts.get(name)?;
    let parsed = match &v.number {
        Some(d) if d.is_integer() && !d.is_negative() => d.to_plain().parse::<u32>().ok(),
        Some(_) => None,
        None => {
            let t = v.text.as_str();
            let ok = t == "0"
                || (matches!(t.len(), 1 | 2)
                    && t.as_bytes()[0].is_ascii_digit()
                    && t.as_bytes()[0] != b'0'
                    && t.bytes().all(|c| c.is_ascii_digit()));
            if ok { t.parse().ok() } else { None }
        }
    };
    match parsed {
        Some(n) if n <= 99 => Some(n),
        _ => {
            errors.push(
                ErrorKind::BadOption,
                format!("`{name}` must be a whole number from 0 to 99"),
            );
            None
        }
    }
}

/// An option limited to `allowed` values; anything else is a Bad Option and ignored.
fn choice(opts: &Options, name: &str, allowed: &[&str], errors: &mut Errors) -> Option<String> {
    let v = opts.get(name)?;
    if allowed.contains(&v.text.as_str()) {
        Some(v.text.clone())
    } else {
        errors.push(
            ErrorKind::BadOption,
            format!("`{name}` must be one of {}", allowed.join(", ")),
        );
        None
    }
}

/// An option that must be written as a literal (`select`, the date/time style options).
fn literal_choice(
    opts: &Options,
    name: &str,
    allowed: &[&str],
    errors: &mut Errors,
) -> Option<String> {
    let v = opts.get(name)?;
    if !v.literal {
        errors.push(
            ErrorKind::BadOption,
            format!("`{name}` must be set with a literal"),
        );
        return None;
    }
    choice(opts, name, allowed, errors)
}

const SIGN: &[&str] = &["auto", "always", "exceptZero", "negative", "never"];
const GROUPING: &[&str] = &["auto", "always", "never", "min2"];
const ROUNDING_MODES: &[&str] = &[
    "ceil",
    "floor",
    "expand",
    "trunc",
    "halfCeil",
    "halfFloor",
    "halfExpand",
    "halfTrunc",
    "halfEven",
];
const ROUNDING_PRIORITY: &[&str] = &["auto", "morePrecision", "lessPrecision"];
const INCREMENTS: &[&str] = &[
    "1", "2", "5", "10", "20", "25", "50", "100", "200", "250", "500", "1000", "2000", "2500",
    "5000",
];

/// The options every number function shares, read into Format's options bag.
fn number_options(kind: NumberKind, opts: &Options, errors: &mut Errors) -> NumberFormatOptions {
    let mut o = NumberFormatOptions {
        sign_display: choice(opts, "signDisplay", SIGN, errors),
        use_grouping: choice(opts, "useGrouping", GROUPING, errors)
            .map(|g| if g == "never" { "false".to_owned() } else { g }),
        minimum_integer_digits: digit_size(opts, "minimumIntegerDigits", errors),
        maximum_significant_digits: digit_size(opts, "maximumSignificantDigits", errors),
        rounding_mode: choice(opts, "roundingMode", ROUNDING_MODES, errors),
        ..Default::default()
    };
    // Implementation-defined extras, as Intl.NumberFormat spells them.
    o.numbering_system = opts.get("numberingSystem").map(|v| v.text.clone());
    o.notation = choice(
        opts,
        "notation",
        &["standard", "scientific", "engineering", "compact"],
        errors,
    );
    o.compact_display = choice(opts, "compactDisplay", &["short", "long"], errors);
    if kind != NumberKind::Integer {
        o.minimum_significant_digits = digit_size(opts, "minimumSignificantDigits", errors);
        o.rounding_priority = choice(opts, "roundingPriority", ROUNDING_PRIORITY, errors);
        o.trailing_zero_display = choice(
            opts,
            "trailingZeroDisplay",
            &["auto", "stripIfInteger"],
            errors,
        );
    }
    if !matches!(kind, NumberKind::Integer | NumberKind::Currency) {
        o.minimum_fraction_digits = digit_size(opts, "minimumFractionDigits", errors);
        o.maximum_fraction_digits = digit_size(opts, "maximumFractionDigits", errors);
    }
    if kind != NumberKind::Percent {
        o.rounding_increment =
            choice(opts, "roundingIncrement", INCREMENTS, errors).and_then(|v| v.parse().ok());
    }
    match kind {
        NumberKind::Number => {}
        NumberKind::Integer => o.maximum_fraction_digits = Some(0),
        NumberKind::Percent => {
            o.style = Some("percent".to_owned());
            if o.maximum_significant_digits.is_none() && o.minimum_significant_digits.is_none() {
                let min = o.minimum_fraction_digits.unwrap_or(0);
                o.maximum_fraction_digits = Some(o.maximum_fraction_digits.unwrap_or(0).max(min));
            }
        }
        NumberKind::Currency => {
            o.style = Some("currency".to_owned());
            o.currency = opts.get("currency").map(|v| v.text.to_ascii_uppercase());
            o.currency_display = choice(
                opts,
                "currencyDisplay",
                &[
                    "narrowSymbol",
                    "symbol",
                    "name",
                    "code",
                    "formalSymbol",
                    "never",
                ],
                errors,
            );
            o.currency_sign = choice(opts, "currencySign", &["standard", "accounting"], errors);
            if let Some(v) = opts.get("fractionDigits")
                && v.text != "auto"
                && let Some(n) = digit_size(opts, "fractionDigits", errors)
            {
                o.minimum_fraction_digits = Some(n);
                o.maximum_fraction_digits = Some(n);
            }
        }
        NumberKind::Unit => {
            o.style = Some("unit".to_owned());
            o.unit = opts.get("unit").map(|v| v.text.clone());
            o.unit_display = choice(opts, "unitDisplay", &["short", "narrow", "long"], errors);
        }
    }
    o
}

/// The numeric value and inherited options of an operand, or a Bad Operand.
fn numeric_operand(operand: Option<&Resolved>) -> Option<(Num, Options, Option<&'static str>)> {
    let r = operand?;
    match &r.kind {
        Kind::Text(s) | Kind::String(s) => {
            number_literal(s).map(|d| (Num::Exact(d), Options::new(), None))
        }
        Kind::Number { value, select, .. } => Some((value.clone(), r.options.clone(), *select)),
        Kind::Date { .. } => None,
    }
}

/// Rounds to a whole number with the given mode, through Format's own rounding.
fn to_integer(value: &Num, mode: Option<&str>) -> Num {
    let Num::Exact(d) = value else {
        return value.clone();
    };
    if d.is_integer() {
        return value.clone();
    }
    let options = NumberFormatOptions {
        maximum_fraction_digits: Some(0),
        use_grouping: Some("false".to_owned()),
        numbering_system: Some("latn".to_owned()),
        rounding_mode: mode.map(str::to_owned),
        ..Default::default()
    };
    torso_format::number_format(&["en".to_owned()], &options)
        .and_then(|f| f.format(&value.input()))
        .ok()
        .and_then(|s| Decimal::parse(&s.replace('\u{2212}', "-")))
        .map_or_else(|| value.clone(), Num::Exact)
}

pub(crate) fn number(
    kind: NumberKind,
    operand: Option<&Resolved>,
    opts: &Options,
    errors: &mut Errors,
) -> Result<Resolved, ErrorKind> {
    let Some((value, inherited, inherited_select)) = numeric_operand(operand) else {
        return Err(ErrorKind::BadOperand);
    };
    // The operand's options, minus those this function discards, then the expression's.
    let discard: &[&str] = match kind {
        NumberKind::Integer => &[
            "minimumFractionDigits",
            "maximumFractionDigits",
            "minimumSignificantDigits",
        ],
        NumberKind::Percent => &["minimumIntegerDigits", "roundingIncrement", "select"],
        _ => &[],
    };
    let mut merged: Options = inherited
        .into_iter()
        .filter(|(k, _)| !discard.contains(&k.as_str()))
        .collect();
    let own_select = opts.contains_key("select");
    for (k, v) in opts {
        merged.insert(k.clone(), v.clone());
    }
    if matches!(kind, NumberKind::Currency) && !merged.contains_key("currency") {
        return Err(ErrorKind::BadOperand);
    }
    if matches!(kind, NumberKind::Unit) && !merged.contains_key("unit") {
        return Err(ErrorKind::BadOperand);
    }
    if let (NumberKind::Currency, Some(c)) = (kind, merged.get("currency"))
        && !(c.text.len() == 3 && c.text.bytes().all(|b| b.is_ascii_alphabetic()))
    {
        errors.push(
            ErrorKind::BadOption,
            "`currency` must be a three-letter ISO 4217 code",
        );
        return Err(ErrorKind::BadOperand);
    }
    let select = match kind {
        NumberKind::Currency | NumberKind::Unit => None,
        NumberKind::Percent => Some("plural"),
        NumberKind::Number | NumberKind::Integer => {
            if own_select {
                literal_choice(&merged, "select", &["plural", "ordinal", "exact"], errors).map(
                    |s| match s.as_str() {
                        "ordinal" => "ordinal",
                        "exact" => "exact",
                        _ => "plural",
                    },
                )
            } else if merged.contains_key("select") {
                // Inherited from the operand: allowed for formatting, but it can't select.
                errors.push(
                    ErrorKind::BadOption,
                    "`select` must be set on the expression itself",
                );
                merged.remove("select");
                None
            } else {
                inherited_select.or(Some("plural"))
            }
        }
    };
    let value = if kind == NumberKind::Integer {
        to_integer(&value, merged.get("roundingMode").map(|v| v.text.as_str()))
    } else {
        value
    };
    Ok(Resolved {
        kind: Kind::Number {
            kind,
            value,
            select,
        },
        options: merged,
        dir: None,
        id: None,
    })
}

pub(crate) fn offset(operand: Option<&Resolved>, opts: &Options) -> Result<Resolved, ErrorKind> {
    let Some((value, inherited, select)) = numeric_operand(operand) else {
        return Err(ErrorKind::BadOperand);
    };
    let add = opts.get("add");
    let subtract = opts.get("subtract");
    let (delta, negate) = match (add, subtract) {
        (Some(v), None) => (v, false),
        (None, Some(v)) => (v, true),
        _ => return Err(ErrorKind::BadOption),
    };
    let mut scratch = Errors::default();
    let one: Options = [(String::from("n"), delta.clone())].into_iter().collect();
    let Some(n) = digit_size(&one, "n", &mut scratch) else {
        return Err(ErrorKind::BadOption);
    };
    let n = Decimal::from_i64(i64::from(n));
    let value = match value {
        Num::Exact(d) => Num::Exact(if negate {
            d.minus(&n)
        } else {
            d.minus(&Decimal::from_i64(0).minus(&n))
        }),
        other @ Num::NonFinite(_) => other,
    };
    let kind = match &operand.map(|r| &r.kind) {
        Some(Kind::Number { kind, .. }) => *kind,
        _ => NumberKind::Number,
    };
    Ok(Resolved {
        kind: Kind::Number {
            kind,
            value,
            select: select.or(Some("plural")),
        },
        options: inherited,
        dir: None,
        id: None,
    })
}

pub(crate) fn string(operand: Option<&Resolved>) -> Result<Resolved, ErrorKind> {
    let text = match operand.map(|r| &r.kind) {
        Some(Kind::Text(s) | Kind::String(s)) => s.clone(),
        Some(Kind::Number {
            value: Num::Exact(d),
            ..
        }) => d.to_plain(),
        Some(Kind::Number {
            value: Num::NonFinite(f),
            ..
        }) => format!("{f}"),
        _ => return Err(ErrorKind::BadOperand),
    };
    Ok(Resolved {
        kind: Kind::String(text),
        options: Options::new(),
        dir: None,
        id: None,
    })
}

/// Parses a date/time literal, the spec's grammar: `2006-01-02`, `2006-01-02T15:04:06`, with
/// optional `.sss` and an optional `Z` or `±HH:MM` offset. With an offset it's an instant;
/// without, a floating wall-clock time. Returns epoch milliseconds (read as UTC when floating).
#[allow(clippy::many_single_char_names)] // y-m-d h:m:s, as written.
pub(crate) fn date_literal(s: &str) -> Option<(f64, bool)> {
    let b = s.as_bytes();
    let num = |from: usize, len: usize| -> Option<i64> {
        let part = b.get(from..from + len)?;
        part.iter()
            .all(u8::is_ascii_digit)
            .then(|| part.iter().fold(0i64, |n, d| n * 10 + i64::from(d - b'0')))
    };
    let (year, month, day) = (num(0, 4)?, num(5, 2)?, num(8, 2)?);
    if b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') || year == 0 {
        return None;
    }
    let date = torso_format::jiff::civil::Date::new(
        i16::try_from(year).ok()?,
        i8::try_from(month).ok()?,
        i8::try_from(day).ok()?,
    )
    .ok()?;
    let mut ms_of_day = 0i64;
    let mut offset_ms = 0i64;
    let mut floating = true;
    if b.len() > 10 {
        if b.get(10) != Some(&b'T') || b.get(13) != Some(&b':') || b.get(16) != Some(&b':') {
            return None;
        }
        let (h, m, sec) = (num(11, 2)?, num(14, 2)?, num(17, 2)?);
        if h > 23 || m > 59 || sec > 59 {
            return None;
        }
        let mut i = 19;
        let mut millis = 0;
        if b.get(i) == Some(&b'.') {
            let start = i + 1;
            i = start;
            while i < b.len() && b[i].is_ascii_digit() && i - start < 3 {
                i += 1;
            }
            let digits = i - start;
            if digits == 0 {
                return None;
            }
            millis = num(start, digits)? * 10i64.pow(u32::try_from(3 - digits).ok()?);
        }
        ms_of_day = ((h * 60 + m) * 60 + sec) * 1000 + millis;
        match b.get(i) {
            None => {}
            Some(b'Z') if i + 1 == b.len() => floating = false,
            Some(sign @ (b'+' | b'-')) if i + 6 == b.len() && b[i + 3] == b':' => {
                let (oh, om) = (num(i + 1, 2)?, num(i + 4, 2)?);
                if oh > 14 || om > 59 {
                    return None;
                }
                let o = (oh * 60 + om) * 60_000;
                offset_ms = if *sign == b'+' { o } else { -o };
                floating = false;
            }
            _ => return None,
        }
    }
    let epoch = torso_format::jiff::civil::Date::new(1970, 1, 1).ok()?;
    let days = i64::from((date - epoch).get_days());
    let ms = days * 86_400_000 + ms_of_day - offset_ms;
    #[allow(clippy::cast_precision_loss)] // Years 1–9999 in ms are well inside 2^53.
    Some((ms as f64, floating))
}

pub(crate) fn datetime(
    kind: DateKind,
    operand: Option<&Resolved>,
    opts: &Options,
) -> Result<Resolved, ErrorKind> {
    let (ms, floating, inherited) = match operand {
        Some(Resolved {
            kind: Kind::Date { ms, floating, .. },
            options,
            ..
        }) => {
            // Only the override options carry over from a date operand.
            let keep: Options = options
                .iter()
                .filter(|(k, _)| matches!(k.as_str(), "timeZone" | "calendar" | "hour12"))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            (*ms, *floating, keep)
        }
        Some(Resolved {
            kind: Kind::Text(s) | Kind::String(s),
            ..
        }) => {
            let (ms, floating) = date_literal(s).ok_or(ErrorKind::BadOperand)?;
            (ms, floating, Options::new())
        }
        _ => return Err(ErrorKind::BadOperand),
    };
    let mut merged = inherited;
    for (k, v) in opts {
        merged.insert(k.clone(), v.clone());
    }
    Ok(Resolved {
        kind: Kind::Date { kind, ms, floating },
        options: merged,
        dir: None,
        id: None,
    })
}

#[allow(clippy::unnecessary_wraps)] // Shorthand for the many `Some("…".into())` options.
fn s(v: &str) -> Option<String> {
    Some(v.to_owned())
}

/// The Intl.DateTimeFormat options for a date/time value.
#[allow(clippy::too_many_lines)] // A table of option mappings, clearest in one place.
pub(crate) fn date_options(
    kind: DateKind,
    floating: bool,
    opts: &Options,
    errors: &mut Errors,
) -> DateTimeFormatOptions {
    const FIELDS: &[&str] = &[
        "weekday",
        "day-weekday",
        "month-day",
        "month-day-weekday",
        "year-month-day",
        "year-month-day-weekday",
    ];
    const LENGTHS: &[&str] = &["long", "medium", "short"];
    const PRECISION: &[&str] = &["hour", "minute", "second"];
    const ZONE_STYLE: &[&str] = &["long", "short"];
    let mut o = DateTimeFormatOptions::default();
    let (fields, length, precision, zone_style) = match kind {
        DateKind::Date => (
            Some(
                literal_choice(opts, "fields", FIELDS, errors)
                    .unwrap_or_else(|| "year-month-day".into()),
            ),
            literal_choice(opts, "length", LENGTHS, errors).unwrap_or_else(|| "medium".into()),
            None,
            None,
        ),
        DateKind::Time => (
            None,
            String::new(),
            Some(
                literal_choice(opts, "precision", PRECISION, errors)
                    .unwrap_or_else(|| "minute".into()),
            ),
            literal_choice(opts, "timeZoneStyle", ZONE_STYLE, errors),
        ),
        DateKind::DateTime => (
            Some(
                literal_choice(opts, "dateFields", FIELDS, errors)
                    .unwrap_or_else(|| "year-month-day".into()),
            ),
            literal_choice(opts, "dateLength", LENGTHS, errors).unwrap_or_else(|| "medium".into()),
            Some(
                literal_choice(opts, "timePrecision", PRECISION, errors)
                    .unwrap_or_else(|| "minute".into()),
            ),
            literal_choice(opts, "timeZoneStyle", ZONE_STYLE, errors),
        ),
    };
    if let Some(fields) = fields {
        let (month, weekday, year) = match length.as_str() {
            "long" => ("long", "long", "numeric"),
            "short" => ("numeric", "short", "2-digit"),
            _ => ("short", "short", "numeric"),
        };
        if fields.contains("weekday") {
            o.weekday = s(weekday);
        }
        if fields.contains("day") {
            o.day = s("numeric");
        }
        if fields.contains("month") {
            o.month = s(month);
        }
        if fields.contains("year") {
            o.year = s(year);
        }
    }
    if let Some(p) = precision {
        o.hour = s("numeric");
        if p != "hour" {
            o.minute = s("2-digit");
        }
        if p == "second" {
            o.second = s("2-digit");
        }
    }
    o.time_zone_name = zone_style;
    // Implementation-defined: Intl.DateTimeFormat's component options, which replace the
    // semantic ones when any is given (MF1's date skeletons convert to these).
    let component = |name: &str| opts.get(name).map(|v| v.text.clone());
    let components = [
        "weekday",
        "era",
        "year",
        "month",
        "day",
        "hour",
        "minute",
        "second",
        "dayPeriod",
        "timeZoneName",
        "dateStyle",
        "timeStyle",
    ];
    if components.iter().any(|c| opts.contains_key(*c)) {
        let zone = o.time_zone_name.take();
        o = DateTimeFormatOptions {
            weekday: component("weekday"),
            era: component("era"),
            year: component("year"),
            month: component("month"),
            day: component("day"),
            hour: component("hour"),
            minute: component("minute"),
            second: component("second"),
            day_period: component("dayPeriod"),
            time_zone_name: component("timeZoneName").or(zone),
            date_style: component("dateStyle"),
            time_style: component("timeStyle"),
            fractional_second_digits: opts
                .get("fractionalSecondDigits")
                .and_then(|v| v.text.parse().ok()),
            ..Default::default()
        };
    }
    o.hour_cycle = component("hourCycle");
    o.hour12 = opts.get("hour12").map(|v| v.text == "true");
    o.calendar = component("calendar");
    o.numbering_system = component("numberingSystem");
    o.time_zone = if floating {
        // A wall-clock time was read as UTC; show it in UTC so it reads as written.
        s("UTC")
    } else {
        match component("timeZone").as_deref() {
            None | Some("input") => None,
            Some(z) => s(z),
        }
    };
    o
}

/// The exact-match spelling of a number for `.match` keys.
pub(crate) fn exact(value: &Num) -> String {
    match value {
        Num::Exact(d) => d.to_plain(),
        Num::NonFinite(f) => format!("{f}"),
    }
}

/// CLDR plural (or ordinal) category of a number, with the options that change it (`1.0` is
/// `other` in English when two fraction digits are shown).
pub(crate) fn category(
    locales: &[String],
    value: &Num,
    ordinal: bool,
    opts: &Options,
) -> Option<String> {
    let mut scratch = Errors::default();
    let rules = torso_format::plural_rules(
        locales,
        &PluralRulesOptions {
            kind: s(if ordinal { "ordinal" } else { "cardinal" }),
            minimum_integer_digits: digit_size(opts, "minimumIntegerDigits", &mut scratch),
            minimum_fraction_digits: digit_size(opts, "minimumFractionDigits", &mut scratch),
            maximum_fraction_digits: digit_size(opts, "maximumFractionDigits", &mut scratch),
            minimum_significant_digits: digit_size(opts, "minimumSignificantDigits", &mut scratch),
            maximum_significant_digits: digit_size(opts, "maximumSignificantDigits", &mut scratch),
            ..Default::default()
        },
    )
    .ok()?;
    rules.select(&value.input()).ok()
}

/// Formats a number value.
pub(crate) fn format_number(
    locales: &[String],
    kind: NumberKind,
    value: &Num,
    opts: &Options,
    errors: &mut Errors,
) -> Option<String> {
    let options = number_options(kind, opts, errors);
    let input: NumberInput = value.input();
    match torso_format::number_format(locales, &options).and_then(|f| f.format(&input)) {
        Ok(s) => Some(s),
        Err(e) => {
            errors.push(ErrorKind::BadOption, e.to_string());
            None
        }
    }
}
