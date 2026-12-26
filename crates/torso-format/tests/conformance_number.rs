//! `Intl.NumberFormat` notations, units, `roundingIncrement` and ranges, and
//! `Intl.PluralRules.prototype.selectRange`, pinned against CLDR 49.
//!
//! Each case is `method|locale|options|start[|end]`, with `method` one of `f` (format), `p`
//! (formatToParts as `type:value`), `r` (formatRange), `rp` (formatRangeToParts as
//! `type:value:source`), `o` (digit fields of resolvedOptions), `pr` (selectRange) and `prs`
//! (select); a value prefixed `s:` is a decimal string. `NODE_AGREES` was checked against Node 22's
//! `Intl` (ICU 78, CLDR 48) character for character; `DIFFERS_FROM_NODE` lists where this engine
//! follows CLDR 49 or ECMA-402 instead, each with Node's output and why.

use torso_format::{
    FormatError, FormatPart, NumberFormat, NumberFormatOptions, NumberInput, PluralRules,
    PluralRulesOptions,
};

fn value(s: &str) -> NumberInput {
    if let Some(d) = s.strip_prefix("s:") {
        return NumberInput::Decimal(d.to_owned());
    }
    NumberInput::Float(match s {
        "NaN" => f64::NAN,
        "Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ => s.parse().expect("number"),
    })
}

fn options(spec: &str) -> (NumberFormatOptions, PluralRulesOptions) {
    let mut nf = NumberFormatOptions::default();
    let mut pr = PluralRulesOptions::default();
    for (key, v) in spec.split(',').filter_map(|kv| kv.split_once('=')) {
        let text = Some(v.to_owned());
        let number = v.parse::<u32>().ok();
        match key {
            "style" => nf.style = text,
            "currency" => nf.currency = text,
            "currencyDisplay" => nf.currency_display = text,
            "currencySign" => nf.currency_sign = text,
            "unit" => nf.unit = text,
            "unitDisplay" => nf.unit_display = text,
            "notation" => nf.notation = text,
            "compactDisplay" => nf.compact_display = text,
            "signDisplay" => nf.sign_display = text,
            "useGrouping" => nf.use_grouping = text,
            "roundingPriority" => nf.rounding_priority = text,
            "type" => pr.kind = text,
            "roundingMode" => {
                nf.rounding_mode.clone_from(&text);
                pr.rounding_mode = text;
            }
            "minimumIntegerDigits" => nf.minimum_integer_digits = number,
            "minimumSignificantDigits" => nf.minimum_significant_digits = number,
            "minimumFractionDigits" => {
                nf.minimum_fraction_digits = number;
                pr.minimum_fraction_digits = number;
            }
            "maximumFractionDigits" => {
                nf.maximum_fraction_digits = number;
                pr.maximum_fraction_digits = number;
            }
            "maximumSignificantDigits" => {
                nf.maximum_significant_digits = number;
                pr.maximum_significant_digits = number;
            }
            "roundingIncrement" => {
                nf.rounding_increment = number;
                pr.rounding_increment = number;
            }
            _ => panic!("unknown option {key}"),
        }
    }
    (nf, pr)
}

fn parts(parts: &[FormatPart]) -> String {
    parts
        .iter()
        .map(|p| match &p.source {
            Some(source) => format!("{}:{}:{source}", p.kind, p.value),
            None => format!("{}:{}", p.kind, p.value),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn run(case: &str) -> Result<String, FormatError> {
    let fields: Vec<&str> = case.split('|').collect();
    let (method, locales, (nf_options, pr_options)) =
        (fields[0], [fields[1].to_owned()], options(fields[2]));
    let start = value(fields[3]);
    let end = || value(fields[4]);
    match method {
        "pr" => return PluralRules::new(&locales, &pr_options)?.select_range(&start, &end()),
        "prs" => return PluralRules::new(&locales, &pr_options)?.select(&start),
        _ => {}
    }
    let nf = NumberFormat::new(&locales, &nf_options)?;
    Ok(match method {
        "f" => nf.format(&start)?,
        "p" => parts(&nf.format_to_parts(&start)?),
        "r" => nf.format_range(&start, &end())?,
        "rp" => parts(&nf.format_range_to_parts(&start, &end())?),
        "o" => {
            let r = nf.resolved_options();
            let show = |v: Option<u32>| v.map_or_else(|| "undefined".to_owned(), |v| v.to_string());
            format!(
                "minimumFractionDigits={} maximumFractionDigits={} minimumSignificantDigits={} \
                 maximumSignificantDigits={} roundingPriority={} roundingIncrement={}",
                show(r.minimum_fraction_digits),
                show(r.maximum_fraction_digits),
                show(r.minimum_significant_digits),
                show(r.maximum_significant_digits),
                r.rounding_priority,
                r.rounding_increment
            )
        }
        _ => panic!("unknown method {method}"),
    })
}

fn check(cases: &[(&str, &str)]) {
    let mut failures = Vec::new();
    for (case, expected) in cases {
        let got = match run(case) {
            Ok(s) => s,
            Err(FormatError::Range(_)) => "ERR RangeError".to_owned(),
            Err(FormatError::Type(_)) => "ERR TypeError".to_owned(),
            Err(e) => format!("ERR {e}"),
        };
        if got != *expected {
            failures.push(format!("{case}\n   got: {got:?}\n  want: {expected:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn agrees_with_node() {
    check(NODE_AGREES);
}

#[test]
fn differs_from_node() {
    check(DIFFERS_FROM_NODE);
}

/// Where Node 22 (ICU 78, CLDR 48) answers differently, and why this engine's answer stands.
const DIFFERS_FROM_NODE: &[(&str, &str)] = &[
    // The space before the percent sign is a no-break space in CLDR 49's percent pattern (Node,
    // CLDR 48: a plain space).
    (
        "f|de-DE|notation=compact,style=percent|12345",
        "1,2\u{a0}Mio.\u{a0}%",
    ),
    (
        "f|fr-FR|notation=compact,style=percent|12345",
        "1,2\u{a0}M\u{a0}%",
    ),
    // ECMA-402 types the percent sign `percentSign` in every notation; ICU reports `unit` here.
    (
        "p|en-US|notation=compact,style=percent|12345",
        "integer:1 decimal:. fraction:2 compact:M percentSign:%",
    ),
    // The plural form comes from the rounded number (1.2 thousand = 1200, "many"); ICU picks it
    // from the unrounded 1234 ("few": "километра").
    (
        "f|ru-RU|notation=compact,style=unit,unit=kilometer,unitDisplay=long|1234",
        "1,2\u{a0}тыс. километров",
    ),
    // ICU drops the "per hour" of a percent per-unit in short form (Node: "5%").
    ("f|en-US|style=unit,unit=percent-per-hour|5", "5%/h"),
    // ECMA-402 resets maximumFractionDigits to its minimum when roundingIncrement isn't 1;
    // V8 still throws RangeError for these.
    ("f|en|roundingIncrement=5|1237.3", "1,235"),
    (
        "o|en|roundingIncrement=5|1",
        "minimumFractionDigits=0 maximumFractionDigits=0 minimumSignificantDigits=undefined \
         maximumSignificantDigits=undefined roundingPriority=auto roundingIncrement=5",
    ),
    // Collapsed affixes are `shared`; ICU mislabels the sources around a collapsed code.
    (
        "rp|en-US|style=currency,currency=EUR,currencyDisplay=code|3|5",
        "currency:EUR:shared literal:\u{a0}:shared integer:3:startRange decimal:.:startRange \
         fraction:00:startRange literal:–:shared integer:5:endRange decimal:.:endRange \
         fraction:00:endRange",
    ),
    // ResolvePluralRange: ends that format the same take that number's category (V8: "other").
    ("pr|en-US||1|1", "one"),
    ("pr|en-US|maximumFractionDigits=0|1|1.2", "one"),
];

const NODE_AGREES: &[(&str, &str)] = &[
    ("f|en-US|notation=scientific|1234", "1.234E3"),
    ("f|en-US|notation=scientific|0.00012", "1.2E-4"),
    ("f|en-US|notation=scientific|-1234", "-1.234E3"),
    ("f|en-US|notation=scientific|0", "0E0"),
    ("f|en-US|notation=scientific|-0", "-0E0"),
    ("f|en-US|notation=scientific|1e21", "1E21"),
    ("f|en-US|notation=scientific|123456789", "1.235E8"),
    ("f|en-US|notation=scientific|9.9996", "1E1"),
    (
        "f|en-US|notation=scientific,maximumSignificantDigits=2|9.99",
        "1E1",
    ),
    (
        "f|en-US|notation=scientific,minimumIntegerDigits=3|1234",
        "001.234E3",
    ),
    (
        "f|en-US|notation=scientific,signDisplay=always|0.001",
        "+1E-3",
    ),
    ("f|en-US|notation=scientific|Infinity", "∞"),
    ("f|en-US|notation=scientific|NaN", "NaN"),
    (
        "f|en-US|notation=scientific|s:12345678901234567890",
        "1.235E19",
    ),
    ("f|de-DE|notation=scientific|1234", "1,234E3"),
    ("f|fr-FR|notation=scientific|-0.00012", "-1,2E-4"),
    ("f|ja-JP|notation=scientific|123456789", "1.235E8"),
    ("f|ar-EG|notation=scientific|1234", "١٫٢٣٤أس٣"),
    ("f|ar-EG|notation=scientific|0.00012", "١٫٢أس\u{61c}-٤"),
    ("f|ar-EG|notation=scientific|-1234", "\u{61c}-١٫٢٣٤أس٣"),
    ("f|hi-IN|notation=scientific|1234", "1.234E3"),
    ("f|ru-RU|notation=scientific|0.00012", "1,2E-4"),
    ("f|en-US|notation=engineering|1234", "1.234E3"),
    ("f|en-US|notation=engineering|0.00012", "120E-6"),
    ("f|en-US|notation=engineering|12345678", "12.346E6"),
    ("f|en-US|notation=engineering|999999.9", "1E6"),
    (
        "f|en-US|notation=engineering,minimumIntegerDigits=5,useGrouping=always|123456",
        "00,123.456E3",
    ),
    ("f|de-DE|notation=engineering|12345678", "12,346E6"),
    ("f|ar-EG|notation=engineering|0.00012", "١٢٠أس\u{61c}-٦"),
    ("f|en-US|notation=scientific,style=percent|12.34", "1E3%"),
    (
        "f|de-DE|notation=scientific,style=percent|12.34",
        "1E3\u{a0}%",
    ),
    (
        "f|ar-EG|notation=scientific,style=percent|12.34",
        "١أس٣٪\u{61c}",
    ),
    (
        "f|en-US|notation=scientific,style=unit,unit=meter,unitDisplay=long|1234",
        "1.234E3 meters",
    ),
    (
        "f|ru-RU|notation=scientific,style=unit,unit=meter,unitDisplay=long|1234",
        "1,234E3 метра",
    ),
    (
        "p|en-US|notation=scientific|-0.00012",
        "minusSign:- integer:1 decimal:. fraction:2 exponentSeparator:E exponentMinusSign:- exponentInteger:4",
    ),
    (
        "p|ar-EG|notation=scientific|-0.00012",
        "literal:\u{61c} minusSign:- integer:١ decimal:٫ fraction:٢ exponentSeparator:أس literal:\u{61c} exponentMinusSign:- exponentInteger:٤",
    ),
    (
        "p|en-US|notation=engineering|123456",
        "integer:123 decimal:. fraction:456 exponentSeparator:E exponentInteger:3",
    ),
    (
        "f|en-US|notation=compact,style=currency,currency=USD|1234",
        "$1.2K",
    ),
    (
        "f|en-US|notation=compact,style=currency,currency=USD|1234567",
        "$1.2M",
    ),
    (
        "f|en-US|notation=compact,style=currency,currency=USD|-1234",
        "-$1.2K",
    ),
    (
        "f|en-US|notation=compact,style=currency,currency=USD|0.5",
        "$0.5",
    ),
    (
        "f|en-US|notation=compact,style=currency,currency=USD|999999",
        "$1M",
    ),
    (
        "f|en-US|notation=compact,style=currency,currency=USD,currencySign=accounting|-1234",
        "-$1.2K",
    ),
    (
        "f|en-US|notation=compact,style=currency,currency=USD,signDisplay=always|1234",
        "+$1.2K",
    ),
    (
        "f|en-US|notation=compact,style=currency,currency=EUR,currencyDisplay=code|1000",
        "EUR\u{a0}1K",
    ),
    (
        "f|en-US|notation=compact,style=currency,currency=EUR,currencyDisplay=name|1234",
        "1.2K euros",
    ),
    (
        "f|en-US|notation=compact,style=currency,currency=EUR,currencyDisplay=name|1000",
        "1K euros",
    ),
    (
        "f|en-US|notation=compact,style=currency,currency=EUR,currencyDisplay=narrowSymbol|1000",
        "€1K",
    ),
    (
        "f|en-US|notation=compact,compactDisplay=long,style=currency,currency=EUR|1234",
        "€1.2K",
    ),
    (
        "f|en-US|notation=compact,compactDisplay=long,style=currency,currency=EUR,currencyDisplay=name|1234",
        "1.2 thousand euros",
    ),
    (
        "f|en-US|notation=compact,style=currency,currency=CHF|1000",
        "CHF\u{a0}1K",
    ),
    (
        "f|en-US|notation=compact,style=currency,currency=CHF|10",
        "CHF\u{a0}10",
    ),
    (
        "f|en-US|notation=compact,style=currency,currency=JPY|1234",
        "¥1.2K",
    ),
    (
        "f|de-DE|notation=compact,style=currency,currency=USD|1234",
        "1234\u{a0}$",
    ),
    (
        "f|de-DE|notation=compact,style=currency,currency=USD|1234567",
        "1,2\u{a0}Mio.\u{a0}$",
    ),
    (
        "f|de-DE|notation=compact,style=currency,currency=EUR,currencyDisplay=name|1234567",
        "1,2\u{a0}Mio. Euro",
    ),
    (
        "f|fr-FR|notation=compact,style=currency,currency=USD|1234",
        "1,2\u{a0}k\u{a0}$US",
    ),
    (
        "f|fr-FR|notation=compact,style=currency,currency=EUR,currencyDisplay=code|1234567",
        "1,2\u{a0}M\u{a0}EUR",
    ),
    (
        "f|ja-JP|notation=compact,style=currency,currency=USD|1234567",
        "$123万",
    ),
    (
        "f|ja-JP|notation=compact,style=currency,currency=JPY,currencyDisplay=name|1234567",
        "123万円",
    ),
    (
        "f|ar-EG|notation=compact,style=currency,currency=USD|1234",
        "\u{200f}١٫٢\u{a0}ألف\u{a0}US$",
    ),
    (
        "f|ar-EG|notation=compact,style=currency,currency=USD|-1234",
        "\u{61c}-\u{200f}١٫٢\u{a0}ألف\u{a0}US$",
    ),
    (
        "f|hi-IN|notation=compact,style=currency,currency=USD|1234567",
        "$12\u{a0}लाख",
    ),
    (
        "f|hi-IN|notation=compact,style=currency,currency=INR|1234567",
        "₹12\u{a0}लाख",
    ),
    (
        "f|ru-RU|notation=compact,style=currency,currency=USD|1234567",
        "1,2\u{a0}млн\u{a0}$",
    ),
    (
        "f|nl-NL|notation=compact,style=currency,currency=EUR|-1234567",
        "-€\u{a0}1,2\u{a0}mln.",
    ),
    (
        "p|en-US|notation=compact,style=currency,currency=USD|-1234",
        "minusSign:- currency:$ integer:1 decimal:. fraction:2 compact:K",
    ),
    (
        "p|de-DE|notation=compact,style=currency,currency=EUR|-1234567",
        "minusSign:- integer:1 decimal:, fraction:2 literal:\u{a0} compact:Mio. literal:\u{a0} currency:€",
    ),
    (
        "p|nl-NL|notation=compact,style=currency,currency=EUR|-1234567",
        "minusSign:- currency:€ literal:\u{a0} integer:1 decimal:, fraction:2 literal:\u{a0} compact:mln.",
    ),
    ("f|en-US|notation=compact,style=percent|12.345", "1.2K%"),
    ("f|en-US|notation=compact,style=percent|12345", "1.2M%"),
    ("f|ja-JP|notation=compact,style=percent|12345", "123万%"),
    (
        "f|hi-IN|notation=compact,style=percent|12345",
        "12\u{a0}लाख%",
    ),
    (
        "f|en-US|notation=compact,style=unit,unit=kilometer|1234",
        "1.2K km",
    ),
    (
        "f|en-US|notation=compact,style=unit,unit=kilometer,unitDisplay=long|1234567",
        "1.2M kilometers",
    ),
    (
        "f|de-DE|notation=compact,style=unit,unit=kilometer|1234567",
        "1,2\u{a0}Mio. km",
    ),
    (
        "f|ja-JP|notation=compact,style=unit,unit=kilometer|1234567",
        "123万 km",
    ),
    (
        "f|hi-IN|notation=compact,style=unit,unit=kilometer|1234",
        "1.2\u{a0}हज़ार कि॰मी॰",
    ),
    (
        "f|ru-RU|notation=compact,style=unit,unit=kilometer,unitDisplay=long|1234567",
        "1,2\u{a0}млн километров",
    ),
    (
        "f|en-US|notation=compact,style=unit,unit=kilometer-per-hour|1234",
        "1.2K km/h",
    ),
    (
        "p|en-US|notation=compact,style=unit,unit=kilometer,unitDisplay=long|12345",
        "integer:12 compact:K literal:  unit:kilometers",
    ),
    (
        "p|en-US|notation=compact,style=unit,unit=percent|1234",
        "integer:1 decimal:. fraction:2 compact:K unit:%",
    ),
    ("f|en-US|style=unit,unit=byte|1", "1 byte"),
    ("f|en-US|style=unit,unit=byte,unitDisplay=long|2", "2 bytes"),
    ("f|en-US|style=unit,unit=byte,unitDisplay=narrow|5", "5B"),
    ("f|en-US|style=unit,unit=gigabyte|1.5", "1.5 GB"),
    ("f|en-US|style=unit,unit=celsius|-3", "-3°C"),
    (
        "f|en-US|style=unit,unit=fahrenheit,unitDisplay=long|1",
        "1 degree Fahrenheit",
    ),
    ("f|en-US|style=unit,unit=degree|5", "5 deg"),
    (
        "f|en-US|style=unit,unit=degree,unitDisplay=long|1",
        "1 degree",
    ),
    ("f|en-US|style=unit,unit=percent|5", "5%"),
    (
        "f|en-US|style=unit,unit=percent,unitDisplay=long|1",
        "1 percent",
    ),
    (
        "f|en-US|style=unit,unit=petabyte,unitDisplay=long|2",
        "2 petabytes",
    ),
    ("f|en-US|style=unit,unit=kilometer-per-hour|50", "50 km/h"),
    (
        "f|en-US|style=unit,unit=kilometer-per-hour,unitDisplay=long|1",
        "1 kilometer per hour",
    ),
    (
        "f|en-US|style=unit,unit=mile-per-gallon,unitDisplay=long|30",
        "30 miles per gallon",
    ),
    ("f|en-US|style=unit,unit=liter-per-kilometer|5", "5 L/km"),
    (
        "f|en-US|style=unit,unit=meter-per-second,unitDisplay=narrow|5",
        "5m/s",
    ),
    ("f|en-US|style=unit,unit=gigabyte-per-second|5", "5 GB/s"),
    (
        "f|en-US|style=unit,unit=gigabyte-per-second,unitDisplay=long|5",
        "5 gigabytes per second",
    ),
    ("f|en-US|style=unit,unit=byte-per-gallon|5", "5 byte/gal US"),
    (
        "f|en-US|style=unit,unit=kilogram-per-liter,unitDisplay=long|5",
        "5 kilograms per liter",
    ),
    (
        "f|en-US|style=unit,unit=celsius-per-minute,unitDisplay=long|5",
        "5 degrees Celsius per minute",
    ),
    ("f|en-US|style=unit,unit=day-per-week|5", "5 days/w"),
    (
        "f|en-US|style=unit,unit=percent-per-hour,unitDisplay=long|5",
        "5 percent per hour",
    ),
    (
        "f|de-DE|style=unit,unit=kilometer-per-hour,unitDisplay=long|2",
        "2 Kilometer pro Stunde",
    ),
    (
        "f|de-DE|style=unit,unit=gigabyte,unitDisplay=long|2",
        "2 Gigabyte",
    ),
    ("f|de-DE|style=unit,unit=celsius|21.5", "21,5 °C"),
    (
        "f|fr-FR|style=unit,unit=byte,unitDisplay=long|2",
        "2\u{a0}octets",
    ),
    (
        "f|fr-FR|style=unit,unit=liter-per-kilometer,unitDisplay=long|2",
        "2 litres au kilomètre",
    ),
    (
        "f|ja-JP|style=unit,unit=kilometer-per-hour,unitDisplay=long|2",
        "時速 2 キロメートル",
    ),
    (
        "f|ja-JP|style=unit,unit=fahrenheit,unitDisplay=long|2",
        "華氏 2 度",
    ),
    (
        "f|ja-JP|style=unit,unit=gigabyte-per-second,unitDisplay=long|2",
        "2 ギガバイト/秒",
    ),
    (
        "f|ar-EG|style=unit,unit=day-per-week,unitDisplay=long|2",
        "يومان في الأسبوع",
    ),
    (
        "f|ar-EG|style=unit,unit=liter-per-kilometer,unitDisplay=long|2",
        "لتران لكل كيلومتر",
    ),
    (
        "f|ar-EG|style=unit,unit=kilometer,unitDisplay=long|5",
        "٥ كيلومترات",
    ),
    ("f|hi-IN|style=unit,unit=kilometer|5", "5 कि॰मी॰"),
    (
        "f|ru-RU|style=unit,unit=kilometer-per-hour,unitDisplay=long|2",
        "2 километра в час",
    ),
    (
        "f|ru-RU|style=unit,unit=kilometer-per-hour,unitDisplay=long|5",
        "5 километров в час",
    ),
    (
        "f|ru-RU|style=unit,unit=gigabyte,unitDisplay=long|21",
        "21 гигабайт",
    ),
    (
        "f|ru-RU|style=unit,unit=hour,unitDisplay=long|1.5",
        "1,5 часа",
    ),
    (
        "p|en-US|style=unit,unit=kilometer-per-hour,unitDisplay=long|5",
        "integer:5 literal:  unit:kilometers per hour",
    ),
    (
        "p|ja-JP|style=unit,unit=kilometer-per-hour,unitDisplay=long|-5",
        "unit:時速 literal:  minusSign:- integer:5 literal:  unit:キロメートル",
    ),
    ("p|en-US|style=unit,unit=percent|5", "integer:5 unit:%"),
    (
        "p|en-US|style=unit,unit=celsius|-3",
        "minusSign:- integer:3 unit:°C",
    ),
    (
        "p|ar-EG|style=unit,unit=kilometer|-5",
        "literal:\u{61c} minusSign:- integer:٥ literal:  unit:كم",
    ),
    (
        "f|en-US|style=unit,unit=kilometer-per-lightyear|1",
        "ERR RangeError",
    ),
    ("f|en-US|style=unit,unit=KM|1", "ERR RangeError"),
    (
        "f|en-US|style=unit,unit=kilometer-per-hour-per-hour|1",
        "ERR RangeError",
    ),
    (
        "f|ja-JP|style=currency,currency=JPY,currencyDisplay=name|1234",
        "1,234円",
    ),
    (
        "f|en-US|style=currency,currency=USD,currencyDisplay=name|1",
        "1.00 US dollars",
    ),
    (
        "p|en-US|style=currency,currency=USD,currencyDisplay=name|5",
        "integer:5 decimal:. fraction:00 literal:  currency:US dollars",
    ),
    ("f|ar-EG|style=percent|-0.5", "\u{61c}-٥٠٪\u{61c}"),
    (
        "p|ar-EG|style=percent|-0.5",
        "literal:\u{61c} minusSign:- integer:٥٠ percentSign:٪ literal:\u{61c}",
    ),
    (
        "f|nl-NL|style=currency,currency=EUR,signDisplay=always|5",
        "€\u{a0}+5,00",
    ),
    (
        "f|en-US|style=currency,currency=JPY,maximumFractionDigits=2|1234.5",
        "¥1,234.5",
    ),
    (
        "f|en|roundingIncrement=5,minimumFractionDigits=2,maximumFractionDigits=2|1.237",
        "1.25",
    ),
    (
        "f|en|roundingIncrement=10,minimumFractionDigits=2,maximumFractionDigits=2|1.237",
        "1.20",
    ),
    (
        "f|en|roundingIncrement=25,minimumFractionDigits=2,maximumFractionDigits=2|1.237",
        "1.25",
    ),
    (
        "f|en|roundingIncrement=50,minimumFractionDigits=2,maximumFractionDigits=2|1.237",
        "1.00",
    ),
    (
        "f|en|roundingIncrement=5000,minimumFractionDigits=2,maximumFractionDigits=2|1.237",
        "0.00",
    ),
    (
        "f|en|roundingIncrement=25,maximumFractionDigits=2,minimumFractionDigits=2,roundingMode=ceil|1.01",
        "1.25",
    ),
    (
        "f|en|roundingIncrement=25,maximumFractionDigits=2,minimumFractionDigits=2,roundingMode=floor|-1.01",
        "-1.25",
    ),
    (
        "f|en|roundingIncrement=25,maximumFractionDigits=2,minimumFractionDigits=2,roundingMode=halfEven|1.125",
        "1.00",
    ),
    (
        "f|en|roundingIncrement=25,maximumFractionDigits=2,minimumFractionDigits=2,roundingMode=halfTrunc|1.125",
        "1.00",
    ),
    (
        "f|en|roundingIncrement=25,maximumFractionDigits=2,minimumFractionDigits=2,roundingMode=trunc|-1.249",
        "-1.00",
    ),
    (
        "f|en|roundingIncrement=25,maximumFractionDigits=2,minimumFractionDigits=2,roundingMode=expand|-1.01",
        "-1.25",
    ),
    (
        "f|en|roundingIncrement=2,maximumFractionDigits=0|1237.3",
        "1,238",
    ),
    (
        "f|en|roundingIncrement=50,maximumFractionDigits=0|1237.3",
        "1,250",
    ),
    (
        "f|en|roundingIncrement=2500,maximumFractionDigits=0|1237.3",
        "0",
    ),
    (
        "f|en|roundingIncrement=5,style=currency,currency=USD|1.23",
        "$1.25",
    ),
    (
        "f|en|roundingIncrement=5,style=currency,currency=JPY|1237",
        "¥1,235",
    ),
    ("f|en|roundingIncrement=3|1", "ERR RangeError"),
    ("f|en|roundingIncrement=0|1", "ERR RangeError"),
    ("f|en|roundingIncrement=5001|1", "ERR RangeError"),
    (
        "f|en|roundingIncrement=5,maximumSignificantDigits=2|1.23",
        "ERR TypeError",
    ),
    (
        "f|en|roundingIncrement=5,notation=compact|1237",
        "ERR TypeError",
    ),
    (
        "f|en|roundingIncrement=5,roundingPriority=morePrecision|1237",
        "ERR TypeError",
    ),
    (
        "f|en|roundingIncrement=5,maximumFractionDigits=2|1.23",
        "ERR RangeError",
    ),
    (
        "o|en|roundingIncrement=5,style=currency,currency=USD|1",
        "minimumFractionDigits=2 maximumFractionDigits=2 minimumSignificantDigits=undefined maximumSignificantDigits=undefined roundingPriority=auto roundingIncrement=5",
    ),
    ("r|en-US||3|5", "3–5"),
    ("r|en-US||-5|3", "-5 – 3"),
    ("r|en-US||-5|-3", "-5 – -3"),
    ("r|en-US||3|3", "~3"),
    ("r|en-US||2.9|3.1", "2.9–3.1"),
    ("r|en-US||5|3", "5–3"),
    ("r|en-US||Infinity|3", "∞–3"),
    ("r|en-US||-Infinity|Infinity", "-∞ – ∞"),
    ("r|en-US||NaN|3", "ERR RangeError"),
    ("r|en-US||3|NaN", "ERR RangeError"),
    (
        "r|en-US||s:1e30|s:2e30",
        "1,000,000,000,000,000,000,000,000,000,000–2,000,000,000,000,000,000,000,000,000,000",
    ),
    ("r|ja-JP||3|5", "3～5"),
    ("r|ja-JP||-5|3", "-5 ～ 3"),
    ("r|ar-EG||-5|-3", "\u{61c}-٥–٣"),
    ("r|de-DE||3|3", "≈3"),
    ("r|fr-FR||3|3", "≃3"),
    ("r|en-US|maximumFractionDigits=0|2.9|3.1", "~3"),
    ("r|en-US|maximumFractionDigits=0|-3.1|-2.9", "~-3"),
    ("r|en-US|maximumFractionDigits=0|-0.1|0.1", "-0 – 0"),
    ("r|en-US|signDisplay=always|3|5", "+3 – +5"),
    ("r|en-US|signDisplay=always|0|0", "~+0"),
    ("r|ar-EG|signDisplay=always|3|5", "\u{61c}+٣–٥"),
    ("r|en-US|style=currency,currency=USD|3|5", "$3.00 – $5.00"),
    ("r|en-US|style=currency,currency=USD|-5|3", "-$5.00 – $3.00"),
    ("r|en-US|style=currency,currency=USD|-5|-3", "-$5.00–3.00"),
    ("r|en-US|style=currency,currency=USD|3|3", "~$3.00"),
    (
        "r|de-DE|style=currency,currency=USD|3|5",
        "3,00–5,00\u{a0}$",
    ),
    (
        "r|de-DE|style=currency,currency=USD|-5|3",
        "-5,00\u{a0}$ – 3,00\u{a0}$",
    ),
    (
        "r|fr-FR|style=currency,currency=EUR|3|5",
        "3,00–5,00\u{a0}€",
    ),
    ("r|ja-JP|style=currency,currency=USD|3|5", "$3.00 ～ $5.00"),
    (
        "r|ar-EG|style=currency,currency=USD|3|5",
        "\u{200f}٣٫٠٠–٥٫٠٠\u{a0}US$",
    ),
    (
        "r|ar-EG|style=currency,currency=USD|3|3",
        "~\u{200f}٣٫٠٠\u{a0}US$",
    ),
    (
        "r|he-IL|style=currency,currency=USD|3|3",
        "\u{200f}~3.00\u{a0}\u{200f}$",
    ),
    ("r|nl-NL|style=currency,currency=EUR|3|3", "€\u{a0}~3,00"),
    ("r|nl-NL|style=currency,currency=EUR|-3|-3", "€\u{a0}~-3,00"),
    (
        "r|en-US|style=currency,currency=EUR,currencyDisplay=code|3|5",
        "EUR\u{a0}3.00–5.00",
    ),
    (
        "r|en-US|style=currency,currency=EUR,currencyDisplay=code|-5|3",
        "-EUR\u{a0}5.00 – EUR\u{a0}3.00",
    ),
    (
        "r|en-US|style=currency,currency=EUR,currencyDisplay=name|3|5",
        "3.00–5.00 euros",
    ),
    (
        "r|en-US|style=currency,currency=EUR,currencyDisplay=name|1|1",
        "~1.00 euros",
    ),
    (
        "r|fr-FR|style=currency,currency=EUR,currencyDisplay=name|0|0",
        "≃0,00 euro",
    ),
    (
        "r|ru-RU|style=currency,currency=EUR,currencyDisplay=name|1|5",
        "1,00–5,00 евро",
    ),
    ("r|en-US|style=percent|0.03|0.05", "3% – 5%"),
    ("r|en-US|style=percent|-0.05|0.03", "-5% – 3%"),
    ("r|fr-FR|style=percent|0.03|0.05", "3–5\u{a0}%"),
    ("r|ar-EG|style=percent|0.03|0.05", "٣–٥٪\u{61c}"),
    ("r|en-US|style=unit,unit=kilometer|3|5", "3–5 km"),
    ("r|en-US|style=unit,unit=kilometer|-5|3", "-5 – 3 km"),
    ("r|en-US|style=unit,unit=kilometer|1|5", "1–5 km"),
    (
        "r|en-US|style=unit,unit=kilometer,unitDisplay=long|1|5",
        "1–5 kilometers",
    ),
    (
        "r|en-US|style=unit,unit=kilometer,unitDisplay=long|1|1",
        "~1 kilometer",
    ),
    (
        "r|ru-RU|style=unit,unit=kilometer,unitDisplay=long|3|5",
        "3–5 километров",
    ),
    (
        "r|ru-RU|style=unit,unit=kilometer,unitDisplay=long|-5|3",
        "-5 – 3 километра",
    ),
    (
        "r|ru-RU|style=unit,unit=kilometer,unitDisplay=long|2.9|3.1",
        "2,9–3,1 километра",
    ),
    (
        "r|ru-RU|style=unit,unit=kilometer,unitDisplay=long|1|2",
        "1–2 километра",
    ),
    (
        "r|ar-EG|style=unit,unit=kilometer,unitDisplay=long|2.9|3.1",
        "٢٫٩–٣٫١ كيلومتر",
    ),
    ("r|ar-EG|style=unit,unit=kilometer|-5|-3", "\u{61c}-٥–٣ كم"),
    (
        "r|fr-FR|style=unit,unit=kilometer,unitDisplay=long|0|0",
        "≃0\u{a0}kilomètre",
    ),
    ("r|en-US|style=unit,unit=celsius|3|5", "3–5°C"),
    ("r|de-DE|style=unit,unit=celsius|3|5", "3–5 °C"),
    (
        "r|en-US|style=unit,unit=kilometer-per-hour,unitDisplay=long|1|5",
        "1–5 kilometers per hour",
    ),
    ("r|en-US|notation=compact|1000|5000", "1K – 5K"),
    ("r|en-US|notation=compact|1200|1200000", "1.2K – 1.2M"),
    ("r|en-US|notation=compact|999|1001", "999–1K"),
    (
        "r|de-DE|notation=compact|1200|1200000",
        "1200–1,2\u{a0}Mio.",
    ),
    ("r|fr-FR|notation=compact|1000|5000", "1–5\u{a0}k"),
    (
        "r|ar-EG|notation=compact|1000|5000",
        "١\u{a0}ألف – ٥\u{a0}آلاف",
    ),
    (
        "r|en-US|notation=compact,style=currency,currency=USD|1000|5000",
        "$1–5K",
    ),
    (
        "r|en-US|notation=compact,style=currency,currency=USD|1200|1200000",
        "$1.2K – $1.2M",
    ),
    (
        "r|de-DE|notation=compact,style=currency,currency=USD|1200|1200000",
        "1200\u{a0}$ – 1,2\u{a0}Mio.\u{a0}$",
    ),
    (
        "r|ar-EG|notation=compact,style=currency,currency=USD|1000|5000",
        "\u{200f}١\u{a0}ألف\u{a0}US$ – \u{200f}٥\u{a0}آلاف\u{a0}US$",
    ),
    ("r|en-US|notation=scientific|1000|5000", "1E3 – 5E3"),
    ("r|en-US|notation=scientific|1200|1200000", "1.2E3 – 1.2E6"),
    (
        "rp|en-US|style=currency,currency=USD|3|5",
        "currency:$:startRange integer:3:startRange decimal:.:startRange fraction:00:startRange literal: – :shared currency:$:endRange integer:5:endRange decimal:.:endRange fraction:00:endRange",
    ),
    (
        "rp|en-US|style=unit,unit=kilometer|3|5",
        "integer:3:startRange literal:–:shared integer:5:endRange literal: :shared unit:km:shared",
    ),
    (
        "rp|en-US|style=currency,currency=USD,maximumFractionDigits=0|2.9|3.1",
        "approximatelySign:~:shared currency:$:shared integer:3:shared",
    ),
    (
        "rp|en-US|style=percent|0.03|0.05",
        "integer:3:startRange percentSign:%:startRange literal: – :shared integer:5:endRange percentSign:%:endRange",
    ),
    (
        "rp|fr-FR|style=percent|0.03|0.05",
        "integer:3:startRange literal:–:shared integer:5:endRange literal:\u{a0}:shared percentSign:%:shared",
    ),
    (
        "rp|en-US|notation=compact|1000|5000",
        "integer:1:startRange compact:K:startRange literal: – :shared integer:5:endRange compact:K:endRange",
    ),
    (
        "rp|en-US||-3|-3",
        "approximatelySign:~:shared minusSign:-:shared integer:3:shared",
    ),
    (
        "rp|ar-EG|style=unit,unit=kilometer|-5|-3",
        "literal:\u{61c}:shared minusSign:-:shared integer:٥:startRange literal:–:shared integer:٣:endRange literal: :shared unit:كم:shared",
    ),
    ("pr|en-US||1|2", "other"),
    ("pr|en-US|type=ordinal|1|2", "other"),
    ("pr|ru-RU||1|2", "few"),
    ("pr|ru-RU||0|1", "one"),
    ("pr|ru-RU||2|5", "many"),
    ("pr|ru-RU||1|1.5", "other"),
    ("pr|ru-RU||21|22", "few"),
    ("pr|ru-RU||1|21", "one"),
    ("pr|fr-FR||0|1", "one"),
    ("pr|fr-FR||1|2", "other"),
    ("pr|ar-EG||0|1", "zero"),
    ("pr|ar-EG||2|5", "few"),
    ("pr|ar-EG||21|22", "many"),
    ("pr|de-DE||0.5|1", "one"),
    ("pr|hi-IN||0|1", "one"),
    ("pr|en-US||NaN|1", "ERR RangeError"),
    (
        "pr|en-US|roundingIncrement=5,minimumFractionDigits=1,maximumFractionDigits=1|1|1.02",
        "other",
    ),
    (
        "prs|en-US|roundingIncrement=5,minimumFractionDigits=1,maximumFractionDigits=1|1.02",
        "other",
    ),
];

#[test]
fn supported_units_are_ecma_402s() {
    let units = torso_format::supported_units();
    assert_eq!(units.len(), 45);
    assert_eq!(units.first().map(String::as_str), Some("acre"));
    assert_eq!(units.last().map(String::as_str), Some("year"));
    for unit in &units {
        for display in ["short", "narrow", "long"] {
            for locale in ["en", "de", "ar", "ja", "ru", "zh-Hant", "yue", "xx"] {
                let o = NumberFormatOptions {
                    style: Some("unit".into()),
                    unit: Some(format!("{unit}-per-{}", units[(unit.len() * 7) % 45])),
                    unit_display: Some(display.into()),
                    ..Default::default()
                };
                let f = NumberFormat::new(&[locale.into()], &o).unwrap();
                let s = f.format(&2.5.into()).unwrap();
                assert!(!s.contains('{'), "{locale} {o:?}: {s}");
            }
        }
    }
}

#[test]
fn notation_resolved_options() {
    let f = NumberFormat::new(
        &["en".into()],
        &NumberFormatOptions {
            notation: Some("scientific".into()),
            style: Some("currency".into()),
            currency: Some("USD".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let r = f.resolved_options();
    assert_eq!(r.notation, "scientific");
    // ECMA-402: currency digits only apply to standard notation.
    assert_eq!(
        (r.minimum_fraction_digits, r.maximum_fraction_digits),
        (Some(0), Some(3))
    );
    assert_eq!(f.format(&1234.5.into()).unwrap(), "$1.235E3");
    let c = NumberFormat::new(
        &["en".into()],
        &NumberFormatOptions {
            notation: Some("compact".into()),
            style: Some("unit".into()),
            unit: Some("byte".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let r = c.resolved_options();
    assert_eq!(r.compact_display.as_deref(), Some("short"));
    assert_eq!(r.use_grouping, "min2");
    assert_eq!(r.rounding_priority, "morePrecision");
}

#[test]
fn plural_rules_rounding_increment() {
    let p = PluralRules::new(
        &["en".into()],
        &PluralRulesOptions {
            rounding_increment: Some(5),
            minimum_fraction_digits: Some(1),
            maximum_fraction_digits: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(p.resolved_options().rounding_increment, 5);
    assert!(matches!(
        PluralRules::new(
            &["en".into()],
            &PluralRulesOptions {
                rounding_increment: Some(5),
                maximum_significant_digits: Some(2),
                ..Default::default()
            },
        ),
        Err(FormatError::Type(_))
    ));
    assert!(matches!(
        p.select_range(&f64::NAN.into(), &1.0.into()),
        Err(FormatError::Range(_))
    ));
    assert_eq!(
        p.select_range(&"1".into(), &"12345678901234567890".into())
            .unwrap(),
        "other"
    );
}

/// Hostile input must error, never panic: a panic poisons the wasm instance.
#[test]
fn notations_units_and_ranges_never_panic() {
    let make = |pairs: &[(&str, &str)]| {
        let mut o = NumberFormatOptions::default();
        for (k, v) in pairs {
            let v = Some((*v).to_owned());
            match *k {
                "notation" => o.notation = v,
                "style" => o.style = v,
                "currency" => o.currency = v,
                "currencyDisplay" => o.currency_display = v,
                "unit" => o.unit = v,
                "unitDisplay" => o.unit_display = v,
                "compactDisplay" => o.compact_display = v,
                "signDisplay" => o.sign_display = v,
                _ => unreachable!(),
            }
        }
        NumberFormat::new(&["ar-EG".into()], &o).unwrap()
    };
    let formatters = [
        make(&[("notation", "scientific")]),
        make(&[("notation", "engineering"), ("signDisplay", "always")]),
        make(&[
            ("notation", "compact"),
            ("style", "currency"),
            ("currency", "USD"),
        ]),
        make(&[
            ("notation", "compact"),
            ("style", "currency"),
            ("currency", "EUR"),
            ("currencyDisplay", "name"),
        ]),
        make(&[("notation", "compact"), ("style", "percent")]),
        make(&[
            ("notation", "compact"),
            ("compactDisplay", "long"),
            ("style", "unit"),
            ("unit", "foot-per-mile-scandinavian"),
            ("unitDisplay", "long"),
        ]),
        make(&[
            ("notation", "scientific"),
            ("style", "unit"),
            ("unit", "percent"),
        ]),
        make(&[
            ("style", "currency"),
            ("currency", "XXX"),
            ("currencyDisplay", "name"),
        ]),
    ];
    let huge = "9".repeat(3_000);
    let values: Vec<NumberInput> = [
        f64::MAX,
        f64::MIN,
        5e-324,
        -0.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ]
    .into_iter()
    .map(NumberInput::from)
    .chain(
        [
            "9e32767",
            "-1e-32768",
            "9.99999e32766",
            "1e-32767",
            huge.as_str(),
        ]
        .map(NumberInput::from),
    )
    .collect();
    for f in &formatters {
        for a in &values {
            assert!(
                std::panic::catch_unwind(|| f.format_to_parts(a)).is_ok(),
                "{:?} panicked on {a:?}",
                f.resolved_options()
            );
            for b in &values {
                assert!(
                    std::panic::catch_unwind(|| f.format_range_to_parts(a, b)).is_ok(),
                    "{:?} range panicked on {a:?}–{b:?}",
                    f.resolved_options()
                );
            }
        }
    }
    let p = PluralRules::new(&["ar".into()], &PluralRulesOptions::default()).unwrap();
    for a in &values {
        for b in &values {
            assert!(std::panic::catch_unwind(|| p.select_range(a, b)).is_ok());
        }
    }
}
