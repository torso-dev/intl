//! `MessageFormat`, pinned against CLDR 49. Outputs were cross-checked against
//! `intl-messageformat` 12.2 on Node 22 (CLDR 48, `TZ=UTC`); they agree except where noted.

use torso_format::{
    DateTimeFormatOptions, FormatError, MessageArgument, MessageDateTimeStyle, MessageFormat,
    MessageFormatOptions, MessageNumberStyle, MessagePart, MessageValue, NumberFormatOptions,
};

fn num(name: &str, v: f64) -> MessageArgument {
    MessageArgument {
        name: name.to_owned(),
        value: MessageValue::Number(v),
    }
}

fn text(name: &str, v: &str) -> MessageArgument {
    MessageArgument {
        name: name.to_owned(),
        value: MessageValue::String(v.to_owned()),
    }
}

fn dec(name: &str, v: &str) -> MessageArgument {
    MessageArgument {
        name: name.to_owned(),
        value: MessageValue::Decimal(v.to_owned()),
    }
}

fn date(name: &str, ms: f64) -> MessageArgument {
    MessageArgument {
        name: name.to_owned(),
        value: MessageValue::Date(ms),
    }
}

fn mf(message: &str, locale: &str) -> MessageFormat {
    MessageFormat::new(
        message,
        &[locale.to_owned()],
        &MessageFormatOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{message}: {e}"))
}

fn fmt(message: &str, locale: &str, values: &[MessageArgument]) -> String {
    mf(message, locale)
        .format(values)
        .unwrap_or_else(|e| panic!("{message}: {e}"))
}

fn syntax(message: &str) -> String {
    match MessageFormat::new(message, &["en".into()], &MessageFormatOptions::default()) {
        Err(FormatError::Syntax(m)) => m,
        other => panic!("{message}: expected a syntax error, got {other:?}"),
    }
}

const ITEMS: &str = "{n, plural, =0 {none} one {# item} other {# items}}";
const GUESTS: &str = "{n, plural, offset:1 =0 {nobody} =1 {just {name}} one {{name} and # other} other {{name} and # others}}";

#[test]
fn plurals() {
    assert_eq!(fmt(ITEMS, "en", &[num("n", 0.0)]), "none");
    assert_eq!(fmt(ITEMS, "en", &[num("n", 1.0)]), "1 item");
    assert_eq!(fmt(ITEMS, "en", &[num("n", 1234.5)]), "1,234.5 items");
    assert_eq!(fmt(ITEMS, "de", &[num("n", 1234.5)]), "1.234,5 items");
    assert_eq!(
        fmt(GUESTS, "en", &[num("n", 1.0), text("name", "Ann")]),
        "just Ann"
    );
    assert_eq!(
        fmt(GUESTS, "en", &[num("n", 2.0), text("name", "Ann")]),
        "Ann and 1 other"
    );
    assert_eq!(
        fmt(GUESTS, "en", &[num("n", 5.0), text("name", "Ann")]),
        "Ann and 4 others"
    );
    let ordinal = "{n, selectordinal, one {#st} two {#nd} few {#rd} other {#th}}";
    for (n, s) in [
        (1.0, "1st"),
        (2.0, "2nd"),
        (3.0, "3rd"),
        (4.0, "4th"),
        (11.0, "11th"),
        (22.0, "22nd"),
    ] {
        assert_eq!(fmt(ordinal, "en", &[num("n", n)]), s);
    }
    // Polish has few/many.
    let pl = "{n, plural, one {# plik} few {# pliki} many {# plików} other {# pliku}}";
    assert_eq!(fmt(pl, "pl", &[num("n", 2.0)]), "2 pliki");
    assert_eq!(fmt(pl, "pl", &[num("n", 5.0)]), "5 plików");
    assert_eq!(fmt(pl, "pl", &[num("n", 1.5)]), "1,5 pliku");
    // -0 keeps its sign through `#`, as in intl-messageformat.
    assert_eq!(fmt("{n, plural, other {#}}", "en", &[num("n", -0.0)]), "-0");
    // Bigints stay exact (intl-messageformat converts them to a float: 12,345,678,901,234,567,000).
    assert_eq!(
        fmt(
            "{n, plural, offset:1 one {#} other {#}}",
            "en",
            &[dec("n", "12345678901234567891")]
        ),
        "12,345,678,901,234,567,890"
    );
    assert_eq!(fmt(ITEMS, "en", &[dec("n", "0")]), "none");
    assert_eq!(fmt(ITEMS, "en", &[text("n", "1")]), "1 item");
    assert_eq!(fmt(ITEMS, "en", &[num("n", f64::NAN)]), "NaN items");
    // Nested plurals: `#` is the innermost plural's value.
    let nested = "{a, plural, other {{b, plural, one {# b} other {# bs}} of #}}";
    assert_eq!(
        fmt(nested, "en", &[num("a", 3.0), num("b", 1.0)]),
        "1 b of 3"
    );
}

#[test]
fn selects_and_arguments() {
    let g = "{g, select, female {She} male {He} other {They}} left";
    assert_eq!(fmt(g, "en", &[text("g", "female")]), "She left");
    assert_eq!(fmt(g, "en", &[text("g", "x")]), "They left");
    // `{n}` is String(n), not a formatted number, as in intl-messageformat.
    assert_eq!(fmt("{n}", "en", &[num("n", 12345.0)]), "12345");
    assert_eq!(fmt("{n}", "en", &[num("n", 1e21)]), "1e+21");
    assert_eq!(
        fmt("{n}", "en", &[dec("n", "12345678901234567890")]),
        "12345678901234567890"
    );
    assert_eq!(fmt("{ x }", "en", &[num("x", 1.0)]), "1");
    let sel = "{n, select, 1 {one} other {other}}";
    assert_eq!(fmt(sel, "en", &[num("n", 1.0)]), "one");
    // A select inside a plural doesn't see `#`.
    assert_eq!(
        fmt(
            "{n, plural, other {{g, select, other {# x}}}}",
            "en",
            &[num("n", 2.0), text("g", "a")]
        ),
        "# x"
    );
    // Dates in a plain argument: short date and time.
    assert_eq!(
        fmt("{d}", "en", &[date("d", 1_700_000_000_000.0)]),
        "11/14/23, 10:13\u{202f}PM"
    );
    let missing = mf("{x}", "en").format(&[]);
    assert!(matches!(missing, Err(FormatError::Type(_))), "{missing:?}");
}

#[test]
fn quoting() {
    assert_eq!(
        fmt(
            "It''s '{'quoted'}' and '#' {n, plural, other {'#' is #}}",
            "en",
            &[num("n", 3.0)]
        ),
        "It's {quoted} and '#' # is 3"
    );
    assert_eq!(fmt("a'b {n}", "en", &[num("n", 1234.0)]), "a'b 1234");
    assert_eq!(
        fmt("{a} '{a}' '' ''' '{''}'", "en", &[text("a", "x")]),
        "x {a} ' '' {'}"
    );
    assert_eq!(fmt("x}y", "en", &[]), "x}y");
    assert_eq!(fmt("'}' '<' '>' a'<b>'c", "en", &[]), "} < > a<b>c");
    assert_eq!(
        fmt("{n, plural, one {# '#'} other {#}}", "en", &[num("n", 1.0)]),
        "1 #"
    );
    assert_eq!(fmt("'{unterminated", "en", &[]), "{unterminated");
    assert_eq!(fmt("", "en", &[]), "");
}

#[test]
fn numbers() {
    let n = |m: &str, l: &str, v: f64| fmt(m, l, &[num("n", v)]);
    assert_eq!(n("{n, number}", "de", 1234.5), "1.234,5");
    assert_eq!(n("{n, number, integer}", "en", 1234.5), "1,235");
    assert_eq!(n("{n, number, percent}", "en", 0.25), "25%");
    assert_eq!(
        n("{n, number, ::currency/EUR}", "de", 1234.5),
        "1.234,50\u{a0}€"
    );
    assert_eq!(n("{n, number, ::percent .0}", "en", 0.256), "25.6%");
    assert_eq!(n("{n, number, ::.00}", "en", 3.0), "3.00");
    assert_eq!(n("{n, number, ::compact-short}", "en", 12345.0), "12K");
    assert_eq!(n("{n, number, ::K}", "en", 1_500_000.0), "1.5M");
    assert_eq!(
        n("{n, number, ::compact-long}", "en", 1_500_000.0),
        "1.5 million"
    );
    assert_eq!(
        n(
            "{n, number, ::unit/kilometer unit-width-full-name}",
            "en",
            12.0
        ),
        "12 kilometers"
    );
    assert_eq!(
        n("{n, number, ::measure-unit/length-meter}", "en", 12.0),
        "12 m"
    );
    assert_eq!(
        n("{n, number, ::sign-always group-off}", "en", 12345.0),
        "+12345"
    );
    assert_eq!(n("{n, number, ::precision-integer}", "en", 2.5), "3");
    assert_eq!(n("{n, number, ::scale/100}", "en", 0.5), "50");
    assert_eq!(n("{n, number, ::integer-width/*000}", "en", 5.0), "005");
    assert_eq!(n("{n, number, ::000}", "en", 5.0), "005");
    assert_eq!(n("{n, number, ::@@#}", "en", 1.2345), "1.23");
    assert_eq!(n("{n, number, ::@@@}", "en", 1.0), "1.00");
    assert_eq!(n("{n, number, ::.00/w}", "en", 3.0), "3");
    assert_eq!(n("{n, number, ::.##}", "en", 1.23456), "1.23");
    assert_eq!(n("{n, number, ::.0#}", "en", 3.0), "3.0");
    assert_eq!(
        n("{n, number, ::currency/USD sign-accounting}", "en", -5.0),
        "($5.00)"
    );
    // ICU's meaning, where intl-messageformat swaps these two: iso-code shows the code.
    assert_eq!(
        n("{n, number, ::currency/EUR unit-width-iso-code}", "en", 1.0),
        "EUR\u{a0}1.00"
    );
    assert_eq!(
        n("{n, number, ::rounding-mode-floor .0}", "en", 1.29),
        "1.2"
    );
    assert_eq!(n("{n, number, ::numbering-system/arab}", "en", 12.0), "١٢");
    // An unknown style word formats as the default, as in intl-messageformat.
    assert_eq!(n("{n, number, foo}", "en", 1.0), "1");
    assert_eq!(
        fmt("{n, number, ::scale/100}", "en", &[dec("n", "0.125")]),
        "12.5"
    );
    assert_eq!(
        fmt("{n, number}", "en", &[dec("n", "12345678901234567890.5")]),
        "12,345,678,901,234,567,890.5"
    );
    // `currency` without a code is Intl's TypeError.
    assert!(matches!(
        MessageFormat::new(
            "{n, number, currency}",
            &["en".into()],
            &MessageFormatOptions::default()
        ),
        Err(FormatError::Type(_))
    ));
}

#[test]
fn dates() {
    let d = |m: &str| fmt(m, "en", &[date("d", 1_700_000_000_000.0)]);
    assert_eq!(d("{d, date, short}"), "11/14/23");
    assert_eq!(d("{d, date, medium}"), "Nov 14, 2023");
    assert_eq!(d("{d, date, long}"), "November 14, 2023");
    assert_eq!(d("{d, date, full}"), "Tuesday, November 14, 2023");
    assert_eq!(d("{d, date}"), "11/14/2023");
    assert_eq!(d("{d, time, short}"), "10:13\u{202f}PM");
    assert_eq!(d("{d, time}"), "10:13:20\u{202f}PM");
    assert_eq!(d("{d, time, long}"), "10:13:20\u{202f}PM UTC");
    assert_eq!(d("{d, date, ::yyyyMMMd}"), "Nov 14, 2023");
    assert_eq!(d("{d, time, ::Hmm}"), "22:13");
    assert_eq!(
        fmt("{d, date, long}", "fr", &[num("d", 1_700_000_000_000.0)]),
        "14 novembre 2023"
    );
    let bad = mf("{d, date}", "en").format(&[text("d", "tomorrow")]);
    assert!(matches!(bad, Err(FormatError::Range(_))), "{bad:?}");
}

fn number_style(name: &str, options: NumberFormatOptions) -> MessageNumberStyle {
    MessageNumberStyle {
        name: name.to_owned(),
        options,
    }
}

fn date_style(name: &str, options: DateTimeFormatOptions) -> MessageDateTimeStyle {
    MessageDateTimeStyle {
        name: name.to_owned(),
        options,
    }
}

#[allow(clippy::unnecessary_wraps)] // Shorthand for `Some("…".into())` options.
fn s(v: &str) -> Option<String> {
    Some(v.to_owned())
}

/// `intl-messageformat`'s custom `formats`: new names, and built-in names merged option by option.
#[test]
#[allow(clippy::too_many_lines)] // One table of cases.
fn custom_formats() {
    let options = MessageFormatOptions {
        number_formats: vec![
            number_style(
                "money",
                NumberFormatOptions {
                    style: s("currency"),
                    currency: s("EUR"),
                    ..Default::default()
                },
            ),
            number_style(
                "integer",
                NumberFormatOptions {
                    style: s("percent"),
                    ..Default::default()
                },
            ),
            number_style(
                "currency",
                NumberFormatOptions {
                    currency: s("JPY"),
                    ..Default::default()
                },
            ),
        ],
        date_formats: vec![
            date_style(
                "short",
                DateTimeFormatOptions {
                    year: s("numeric"),
                    ..Default::default()
                },
            ),
            date_style(
                "mine",
                DateTimeFormatOptions {
                    date_style: s("long"),
                    time_zone: s("Asia/Tokyo"),
                    ..Default::default()
                },
            ),
        ],
        time_formats: vec![
            date_style(
                "short",
                DateTimeFormatOptions {
                    hour12: Some(false),
                    ..Default::default()
                },
            ),
            date_style(
                "medium",
                DateTimeFormatOptions {
                    hour: s("2-digit"),
                    ..Default::default()
                },
            ),
        ],
        ..Default::default()
    };
    let f = |m: &str, l: &str, v: &[MessageArgument]| {
        MessageFormat::new(m, &[l.to_owned()], &options)
            .unwrap()
            .format(v)
            .unwrap()
    };
    let d = date("d", 1_700_000_000_000.0);
    assert_eq!(
        f("{n, number, money}", "en", &[num("n", 1234.5)]),
        "€1,234.50"
    );
    assert_eq!(
        f("{n, number, money}", "de", &[num("n", 1234.5)]),
        "1.234,50\u{a0}€"
    );
    // Merged over the built-in `integer` (maximumFractionDigits: 0) and `currency` styles.
    assert_eq!(f("{n, number, integer}", "en", &[num("n", 2.5)]), "250%");
    assert_eq!(f("{n, number, currency}", "en", &[num("n", 5.0)]), "¥5");
    // Built-in styles nobody overrode, and unknown names (no options), still work.
    assert_eq!(f("{n, number, percent}", "en", &[num("n", 0.25)]), "25%");
    assert_eq!(
        f("{n, number, unknown}", "en", &[num("n", 1234.5)]),
        "1,234.5"
    );
    assert_eq!(
        f("{d, date, short}", "en", core::slice::from_ref(&d)),
        "11/14/2023"
    );
    assert_eq!(
        f("{d, date, mine}", "en", core::slice::from_ref(&d)),
        "November 15, 2023"
    );
    assert_eq!(
        f("{d, time, short}", "en", core::slice::from_ref(&d)),
        "22:13"
    );
    // `{d, time}` is the (merged) `medium` time style.
    assert_eq!(
        f("{d, time}", "en", core::slice::from_ref(&d)),
        "10:13:20\u{202f}PM"
    );
    // Styles are per type: `mine` is a date style only, and unknown names have no options.
    assert_eq!(
        f("{d, time, mine}", "en", core::slice::from_ref(&d)),
        "11/14/2023"
    );
    assert_eq!(
        f("{d, time, bogus}", "en", core::slice::from_ref(&d)),
        "11/14/2023"
    );
    // `#` keeps the default number format.
    assert_eq!(
        f(
            "{n, plural, one {# m} other {# ms}} {n, number, money}",
            "en",
            &[num("n", 1.0)]
        ),
        "1 m €1.00"
    );
    // Bad custom options are the errors `NumberFormat`/`DateTimeFormat` would give.
    let bad = |number_formats, date_formats| {
        MessageFormat::new(
            "{n, number, bad} {d, date, bad}",
            &["en".into()],
            &MessageFormatOptions {
                number_formats,
                date_formats,
                ..Default::default()
            },
        )
        .unwrap_err()
    };
    assert!(matches!(
        bad(
            vec![number_style(
                "bad",
                NumberFormatOptions {
                    style: s("bogus"),
                    ..Default::default()
                }
            )],
            vec![]
        ),
        FormatError::Range(_)
    ));
    assert!(matches!(
        bad(
            vec![number_style(
                "bad",
                NumberFormatOptions {
                    style: s("currency"),
                    ..Default::default()
                }
            )],
            vec![]
        ),
        FormatError::Type(_)
    ));
    assert!(matches!(
        bad(
            vec![],
            vec![date_style(
                "bad",
                DateTimeFormatOptions {
                    time_zone: s("Nowhere/Zone"),
                    ..Default::default()
                }
            )]
        ),
        FormatError::Range(_)
    ));
}

fn part(kind: &str, value: &str, name: Option<&str>) -> MessagePart {
    MessagePart {
        kind: kind.to_owned(),
        value: value.to_owned(),
        name: name.map(str::to_owned),
    }
}

#[test]
fn parts_and_tags() {
    let m = mf(
        "Hi <b>{name}</b>, you have {n, plural, one {# message} other {# messages}}<br/>",
        "en",
    );
    let parts = m
        .format_to_parts(&[text("name", "Ann"), num("n", 1200.0)])
        .unwrap();
    assert_eq!(
        parts,
        [
            part("literal", "Hi ", None),
            part("openTag", "<b>", Some("b")),
            part("argument", "Ann", Some("name")),
            part("closeTag", "</b>", Some("b")),
            part("literal", ", you have ", None),
            part("argument", "1,200", Some("n")),
            part("literal", " messages<br/>", None),
        ]
    );
    assert_eq!(
        m.format(&[text("name", "Ann"), num("n", 1.0)]).unwrap(),
        "Hi <b>Ann</b>, you have 1 message<br/>"
    );
    let ignored = MessageFormat::new(
        "<b>{n}</b> <i>x",
        &["en".into()],
        &MessageFormatOptions {
            ignore_tag: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        ignored.format_to_parts(&[num("n", 1.0)]).unwrap(),
        [
            part("literal", "<b>", None),
            part("argument", "1", Some("n")),
            part("literal", "</b> <i>x", None),
        ]
    );
    assert_eq!(fmt("a < b > c", "en", &[]), "a < b > c");
    assert_eq!(mf("x", "fr-CA").resolved_options().locale, "fr-CA");
}

#[test]
fn syntax_errors() {
    for (message, expected) in [
        (
            "{x, plural, one {a}}",
            "MISSING_OTHER_CLAUSE: plural and select arguments need an `other {…}` option (at line 1, column 20)",
        ),
        (
            "{x, select, a {a}}",
            "MISSING_OTHER_CLAUSE: plural and select arguments need an `other {…}` option (at line 1, column 18)",
        ),
        (
            "{x, foo}",
            "INVALID_ARGUMENT_TYPE: unknown argument type `foo` (at line 1, column 5)",
        ),
        (
            "hello {x",
            "EXPECT_ARGUMENT_CLOSING_BRACE: argument isn't closed by `}` (at line 1, column 7)",
        ),
        (
            "a\nb {}",
            "EMPTY_ARGUMENT: `{}` names no argument (at line 2, column 3)",
        ),
        (
            "{first-name}",
            "MALFORMED_ARGUMENT: an argument name can't contain spaces or syntax characters (at line 1, column 1)",
        ),
        (
            "{n, plural, =1.5 {a} other {b}}",
            "EXPECT_PLURAL_ARGUMENT_SELECTOR_FRAGMENT: expected `{` after `=1` (at line 1, column 15)",
        ),
        (
            "{n, plural, one {a} one {b} other {c}}",
            "DUPLICATE_PLURAL_ARGUMENT_SELECTOR: `one` appears twice (at line 1, column 21)",
        ),
        (
            "{n, plural, offset:x other {a}}",
            "EXPECT_PLURAL_ARGUMENT_OFFSET_VALUE: expected an integer (at line 1, column 20)",
        ),
        (
            "{n, number, ::currency/EUR bogus}",
            "INVALID_NUMBER_SKELETON: unknown or unsupported stem `bogus` (at line 1, column 13)",
        ),
        (
            "{d, date, ::Q}",
            "INVALID_DATE_TIME_SKELETON: unsupported date field `Q` (at line 1, column 11)",
        ),
        (
            "<b>bold",
            "UNCLOSED_TAG: `<b>` has no `</b>` (at line 1, column 1)",
        ),
        (
            "<b>bold</i>",
            "UNMATCHED_CLOSING_TAG: `</i>` closes `<b>` (at line 1, column 10)",
        ),
        (
            "bold</b>",
            "UNMATCHED_CLOSING_TAG: closing tag without an opening tag (at line 1, column 5)",
        ),
        (
            "{n, plural}",
            "EXPECT_SELECT_ARGUMENT_OPTIONS: expected `,` and options after `plural` (at line 1, column 11)",
        ),
        (
            "{n, plural, }",
            "EXPECT_PLURAL_ARGUMENT_SELECTOR: expected plural options such as `one {…} other {…}` (at line 1, column 13)",
        ),
        (
            "{n, number, }",
            "EXPECT_ARGUMENT_STYLE: expected a style (at line 1, column 13)",
        ),
        (
            "{n, number, 'x}",
            "UNCLOSED_QUOTE_IN_ARGUMENT_STYLE: quote in a style isn't closed (at line 1, column 14)",
        ),
    ] {
        assert_eq!(syntax(message), expected, "{message}");
    }
    let deep = "{a, select, other {".repeat(100) + &"}}".repeat(100);
    assert!(syntax(&deep).starts_with("MAX_DEPTH_EXCEEDED"));
    let tags = "<a>".repeat(100) + &"</a>".repeat(100);
    assert!(syntax(&tags).starts_with("MAX_DEPTH_EXCEEDED"));
    // Just inside the limit is fine.
    let ok = "{a, plural, other {".repeat(60) + "#" + &"}}".repeat(60);
    assert_eq!(fmt(&ok, "en", &[num("a", 7.0)]), "7");
}

/// Random messages built from syntax fragments, and hostile values, either format or return an
/// error; none panics (a panic would poison the wasm instance).
#[test]
fn hostile_input_errors_instead_of_panicking() {
    const PIECES: &[&str] = &[
        "{",
        "}",
        "'",
        "''",
        "#",
        "<",
        ">",
        "</",
        "/>",
        ",",
        " ",
        "\n",
        "a",
        "b",
        "n",
        "x",
        "plural",
        "selectordinal",
        "select",
        "number",
        "date",
        "time",
        "::",
        "=0",
        "=1",
        "=-1",
        "one",
        "other",
        "few",
        "offset:",
        "offset:1",
        "offset:99999999999999999",
        "currency/EUR",
        "percent",
        ".00",
        "@@#",
        "scale/",
        "scale/1e999",
        "integer-width/*",
        "unit/",
        "yMMMd",
        "j",
        "<b>",
        "</b>",
        "é",
        "😀",
        "\u{0}",
        "\u{200e}",
        "{n}",
        "{n, plural, other {#}}",
    ];
    let values = [
        num("n", f64::NAN),
        num("a", f64::INFINITY),
        dec("b", "1e16000"),
        dec("x", "-0.000000000000000000000000000001"),
        text("other", "{"),
        date("d", 1e300),
    ];
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % (n as u64)).unwrap_or(0)
    };
    // Custom styles named like pieces, valid and not, merged over built-in ones and alone.
    let hostile_formats = MessageFormatOptions {
        number_formats: vec![
            number_style(
                "percent",
                NumberFormatOptions {
                    maximum_fraction_digits: Some(u32::MAX),
                    ..Default::default()
                },
            ),
            number_style(
                "x",
                NumberFormatOptions {
                    style: Some("unit".into()),
                    unit: Some("{".into()),
                    ..Default::default()
                },
            ),
            number_style(
                "n",
                NumberFormatOptions {
                    notation: Some("compact".into()),
                    rounding_increment: Some(5000),
                    maximum_fraction_digits: Some(100),
                    ..Default::default()
                },
            ),
        ],
        date_formats: vec![date_style(
            "a",
            DateTimeFormatOptions {
                time_zone: Some("+99:99".into()),
                ..Default::default()
            },
        )],
        time_formats: vec![date_style(
            "j",
            DateTimeFormatOptions {
                calendar: Some("chinese".into()),
                hour_cycle: Some("h24".into()),
                fractional_second_digits: Some(u32::MAX),
                ..Default::default()
            },
        )],
        ..Default::default()
    };
    for _ in 0..20_000 {
        let len = next(24);
        let message: String = (0..len).map(|_| PIECES[next(PIECES.len())]).collect();
        for ignore_tag in [None, Some(true)] {
            let options = MessageFormatOptions {
                ignore_tag,
                ..hostile_formats.clone()
            };
            if let Ok(m) = MessageFormat::new(&message, &["ar-EG".into()], &options) {
                let _ = m.format(&values);
                let _ = m.format_to_parts(&[]);
            }
        }
    }
    for value in [
        dec("n", "9".repeat(10_000).as_str()),
        dec("n", "1e16000"),
        dec("n", "-1e-16000"),
        dec("n", "1e99999999999999999999"),
        dec("n", "garbage"),
        text("n", "  12.5  "),
        num("n", f64::MAX),
        num("n", -f64::MIN_POSITIVE),
        date("n", f64::NAN),
    ] {
        for message in [
            "{n, plural, offset:9007199254740991 =9007199254740991 {a} one {#} other {#}}",
            "{n, selectordinal, other {#}}",
            "{n, number, ::scale/0.001 .00}",
            "{n, number, ::scale/3 compact-long}",
            "{n, number, ::currency/EUR}",
            "{n, date, ::yMMMdjms}",
            "{n, time}",
            "{n, select, other {{n}}}",
        ] {
            let _ = mf(message, "en").format(core::slice::from_ref(&value));
        }
    }
}
