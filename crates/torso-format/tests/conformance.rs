//! Output pinned against CLDR 49 / tzdb 2026f. Where Node's ICU (CLDR 48) agrees it was checked
//! against `Intl`; the rest are ICU4X's CLDR 49 output. A failure after a data-pack upgrade is the
//! reviewable diff the pack exists to produce.

use torso_format::{
    DateTimeFormat, DateTimeFormatOptions, FormatError, ListFormat, ListFormatOptions,
    NumberFormat, NumberFormatOptions, NumberInput, PluralRules, PluralRulesOptions,
    RelativeTimeFormat, RelativeTimeFormatOptions,
};

#[allow(clippy::unnecessary_wraps)] // Shorthand for the many `Some("…".into())` options.
fn s(v: &str) -> Option<String> {
    Some(v.to_owned())
}

fn nf(locale: &str, options: &NumberFormatOptions, value: impl Into<NumberInput>) -> String {
    NumberFormat::new(&[locale.to_owned()], options)
        .unwrap()
        .format(&value.into())
        .unwrap()
}

fn currency(code: &str) -> NumberFormatOptions {
    NumberFormatOptions {
        style: s("currency"),
        currency: s(code),
        ..Default::default()
    }
}

#[test]
fn decimals() {
    let d = NumberFormatOptions::default();
    assert_eq!(nf("en-US", &d, 1234.5), "1,234.5");
    assert_eq!(nf("fr-FR", &d, 1234.5), "1\u{202f}234,5");
    assert_eq!(nf("de-DE", &d, -1_234_567.891), "-1.234.567,891");
    assert_eq!(nf("en-IN", &d, 1_234_567.891), "12,34,567.891");
    assert_eq!(nf("ar-EG", &d, 1234.5), "١٬٢٣٤٫٥");
    assert_eq!(nf("he-IL", &d, -5.0), "\u{200e}-5");
    assert_eq!(nf("en-US", &d, -0.0), "-0");
    assert_eq!(nf("en-US", &d, f64::NAN), "NaN");
    assert_eq!(nf("en-US", &d, 1e21), "1,000,000,000,000,000,000,000");
    assert_eq!(nf("en-US", &d, 0.1), "0.1");
}

#[test]
fn decimal_strings_are_exact() {
    let d = NumberFormatOptions::default();
    assert_eq!(
        nf("en-US", &d, "12345678901234567890.123456"),
        "12,345,678,901,234,567,890.123"
    );
    let many = NumberFormatOptions {
        maximum_fraction_digits: Some(20),
        ..Default::default()
    };
    assert_eq!(nf("en-US", &many, "0.1"), "0.1");
    assert_eq!(nf("en-US", &many, "1e-7"), "0.0000001");
    assert!(matches!(
        NumberFormat::new(&["en".into()], &d)
            .unwrap()
            .format(&"12abc".into()),
        Err(FormatError::Range(_))
    ));
}

#[test]
fn grouping() {
    let g = |v: &str| NumberFormatOptions {
        use_grouping: s(v),
        ..Default::default()
    };
    assert_eq!(nf("es-ES", &NumberFormatOptions::default(), 1234.0), "1234");
    assert_eq!(nf("es-ES", &g("always"), 1234.0), "1.234");
    assert_eq!(nf("pl-PL", &g("always"), 1234.0), "1\u{a0}234");
    assert_eq!(nf("en-US", &g("min2"), 1234.0), "1234");
    assert_eq!(nf("en-US", &g("min2"), 12345.0), "12,345");
    assert_eq!(nf("en-US", &g("false"), 12345.0), "12345");
}

#[test]
fn rounding_and_digits() {
    let o = |f: fn(&mut NumberFormatOptions)| {
        let mut o = NumberFormatOptions::default();
        f(&mut o);
        o
    };
    assert_eq!(
        nf(
            "en-US",
            &o(|o| o.maximum_significant_digits = Some(3)),
            123_456.0
        ),
        "123,000"
    );
    assert_eq!(
        nf("en-US", &o(|o| o.minimum_fraction_digits = Some(2)), 5.0),
        "5.00"
    );
    assert_eq!(
        nf("en-US", &o(|o| o.minimum_integer_digits = Some(3)), 7.0),
        "007"
    );
    assert_eq!(
        nf(
            "en-US",
            &o(|o| {
                o.rounding_mode = s("floor");
                o.maximum_fraction_digits = Some(0);
            }),
            -1.5
        ),
        "-2"
    );
    assert_eq!(
        nf("en-US", &o(|o| o.rounding_mode = s("halfEven")), "2.0005"),
        "2"
    );
    assert_eq!(
        nf(
            "en-US",
            &o(|o| {
                o.minimum_fraction_digits = Some(2);
                o.trailing_zero_display = s("stripIfInteger");
            }),
            5.0
        ),
        "5"
    );
    assert_eq!(nf("en-US", &o(|o| o.sign_display = s("always")), 5.0), "+5");
    assert_eq!(
        nf("en-US", &o(|o| o.sign_display = s("exceptZero")), 0.0),
        "0"
    );
    assert_eq!(
        nf("en-US", &o(|o| o.sign_display = s("negative")), -0.0),
        "0"
    );
}

#[test]
fn currencies() {
    assert_eq!(nf("en-US", &currency("EUR"), 1234.5), "€1,234.50");
    assert_eq!(
        nf("fr-FR", &currency("EUR"), 1234.5),
        "1\u{202f}234,50\u{a0}€"
    );
    assert_eq!(nf("ja-JP", &currency("JPY"), 1234.5), "￥1,235");
    let accounting = NumberFormatOptions {
        currency_sign: s("accounting"),
        ..currency("USD")
    };
    assert_eq!(nf("en-US", &accounting, -5.0), "($5.00)");
    let name = NumberFormatOptions {
        currency_display: s("name"),
        ..currency("USD")
    };
    assert_eq!(nf("en-US", &name, 1.0), "1.00 US dollars");
    let code = NumberFormatOptions {
        currency_display: s("code"),
        ..currency("USD")
    };
    assert_eq!(nf("en-US", &code, 1234.5), "USD\u{a0}1,234.50");
    let ungrouped = NumberFormatOptions {
        use_grouping: s("false"),
        ..currency("USD")
    };
    assert_eq!(nf("en-US", &ungrouped, 1_234_567.5), "$1234567.50");
    assert!(matches!(
        NumberFormat::new(&["en".into()], &currency("EU")),
        Err(FormatError::Range(_))
    ));
    let missing = NumberFormatOptions {
        style: s("currency"),
        ..Default::default()
    };
    assert!(matches!(
        NumberFormat::new(&["en".into()], &missing),
        Err(FormatError::Type(_))
    ));
}

#[test]
fn percent_compact_units() {
    let pct = NumberFormatOptions {
        style: s("percent"),
        ..Default::default()
    };
    assert_eq!(nf("en-US", &pct, 0.256), "26%");
    assert_eq!(nf("fr-FR", &pct, 0.256), "26\u{a0}%");
    assert_eq!(nf("en-US", &pct, f64::NEG_INFINITY), "-∞%");
    let compact = NumberFormatOptions {
        notation: s("compact"),
        ..Default::default()
    };
    assert_eq!(nf("en-US", &compact, 1234.0), "1.2K");
    assert_eq!(nf("en-US", &compact, 999_950.0), "1M");
    assert_eq!(nf("de-DE", &compact, 1_500_000.0), "1,5\u{a0}Mio.");
    let long = NumberFormatOptions {
        compact_display: s("long"),
        ..compact
    };
    assert_eq!(nf("en-US", &long, 12345.0), "12 thousand");
    let km = NumberFormatOptions {
        style: s("unit"),
        unit: s("kilometer"),
        ..Default::default()
    };
    assert_eq!(nf("en-US", &km, 12.5), "12.5 km");
    let km_long = NumberFormatOptions {
        unit_display: s("long"),
        ..km
    };
    assert_eq!(nf("en-US", &km_long, 1.0), "1 kilometer");
    let liter = NumberFormatOptions {
        style: s("unit"),
        unit: s("liter"),
        unit_display: s("long"),
        ..Default::default()
    };
    assert_eq!(nf("de-DE", &liter, 1234.5), "1.234,5 Liter");
}

#[test]
fn number_parts() {
    let f = NumberFormat::new(&["fr-FR".into()], &currency("EUR")).unwrap();
    let parts: Vec<(String, String)> = f
        .format_to_parts(&(-1234.5).into())
        .unwrap()
        .into_iter()
        .map(|p| (p.kind, p.value))
        .collect();
    let expected = [
        ("minusSign", "-"),
        ("integer", "1"),
        ("group", "\u{202f}"),
        ("integer", "234"),
        ("decimal", ","),
        ("fraction", "50"),
        ("literal", "\u{a0}"),
        ("currency", "€"),
    ];
    assert_eq!(parts, expected.map(|(k, v)| (k.to_owned(), v.to_owned())));
}

#[test]
fn locale_negotiation() {
    let r = |l: &str| NumberFormat::new(&[l.to_owned()], &NumberFormatOptions::default()).unwrap();
    assert_eq!(r("iw").resolved_options().locale, "he");
    assert_eq!(r("xx").resolved_options().locale, "en-US");
    assert_eq!(
        r("en-US-u-nu-arab").resolved_options().numbering_system,
        "arab"
    );
    assert!(matches!(
        NumberFormat::new(&["not a locale".into()], &NumberFormatOptions::default()),
        Err(FormatError::Range(_))
    ));
}

const T: f64 = 1_765_381_500_123.0; // 2025-12-10T15:45:00.123Z

fn df(locale: &str, o: &DateTimeFormatOptions) -> String {
    DateTimeFormat::new(&[locale.to_owned()], o)
        .unwrap()
        .format(T)
        .unwrap()
}

fn zoned(zone: &str) -> DateTimeFormatOptions {
    DateTimeFormatOptions {
        time_zone: s(zone),
        ..Default::default()
    }
}

#[test]
fn dates() {
    assert_eq!(df("en-US", &zoned("UTC")), "12/10/2025");
    assert_eq!(
        df(
            "en-GB",
            &DateTimeFormatOptions {
                date_style: s("long"),
                ..zoned("UTC")
            }
        ),
        "10 December 2025"
    );
    assert_eq!(
        df(
            "en-US",
            &DateTimeFormatOptions {
                date_style: s("full"),
                time_style: s("full"),
                ..zoned("America/New_York")
            }
        ),
        "Wednesday, December 10, 2025 at 10:45:00\u{202f}AM Eastern Standard Time"
    );
    assert_eq!(
        df(
            "en-US",
            &DateTimeFormatOptions {
                time_style: s("short"),
                ..zoned("UTC")
            }
        ),
        "3:45\u{202f}PM"
    );
    assert_eq!(
        df(
            "fr-FR",
            &DateTimeFormatOptions {
                date_style: s("medium"),
                time_style: s("short"),
                ..zoned("Europe/Paris")
            }
        ),
        "10 déc. 2025, 16:45"
    );
    assert_eq!(
        df(
            "ja-JP",
            &DateTimeFormatOptions {
                date_style: s("long"),
                ..zoned("Asia/Tokyo")
            }
        ),
        "2025年12月11日"
    );
    assert_eq!(
        df(
            "th-TH",
            &DateTimeFormatOptions {
                date_style: s("long"),
                ..zoned("UTC")
            }
        ),
        "10 ธันวาคม 2568"
    );
    assert_eq!(
        df(
            "en-US-u-ca-japanese",
            &DateTimeFormatOptions {
                date_style: s("long"),
                ..zoned("UTC")
            }
        ),
        "December 10, 7 Reiwa"
    );
    assert_eq!(
        df(
            "de-DE",
            &DateTimeFormatOptions {
                weekday: s("long"),
                month: s("long"),
                day: s("numeric"),
                ..zoned("UTC")
            }
        ),
        "Mittwoch, 10. Dezember"
    );
}

#[test]
fn times_and_zones() {
    let hm = |hour12: Option<bool>, zone: &str| DateTimeFormatOptions {
        hour: s("numeric"),
        minute: s("2-digit"),
        hour12,
        ..zoned(zone)
    };
    assert_eq!(df("ja-JP", &hm(Some(true), "Asia/Tokyo")), "午前0:45");
    assert_eq!(df("en-US", &hm(Some(false), "UTC")), "15:45");
    let f = DateTimeFormat::new(&["ja-JP".into()], &hm(Some(true), "Asia/Tokyo")).unwrap();
    assert_eq!(f.resolved_options().hour_cycle.as_deref(), Some("h11"));
    assert_eq!(
        df(
            "en-US",
            &DateTimeFormatOptions {
                hour: s("numeric"),
                time_zone_name: s("short"),
                ..zoned("America/Los_Angeles")
            }
        ),
        "7\u{202f}AM PST"
    );
    assert_eq!(
        df(
            "en-US",
            &DateTimeFormatOptions {
                hour: s("numeric"),
                time_zone_name: s("shortOffset"),
                ..zoned("Asia/Kolkata")
            }
        ),
        "9\u{202f}PM GMT+5:30"
    );
    assert_eq!(
        df(
            "en-US",
            &DateTimeFormatOptions {
                time_style: s("long"),
                ..zoned("+05:30")
            }
        ),
        "9:15:00\u{202f}PM GMT+5:30"
    );
    assert!(matches!(
        DateTimeFormat::new(&["en".into()], &zoned("Mars/Olympus")),
        Err(FormatError::Range(_))
    ));
    let f = DateTimeFormat::new(&["en".into()], &zoned("UTC")).unwrap();
    assert!(matches!(f.format(f64::NAN), Err(FormatError::Range(_))));
}

#[test]
fn date_parts() {
    let o = DateTimeFormatOptions {
        hour: s("numeric"),
        minute: s("numeric"),
        second: s("numeric"),
        fractional_second_digits: Some(3),
        ..zoned("UTC")
    };
    let f = DateTimeFormat::new(&["en-US".into()], &o).unwrap();
    let kinds: Vec<String> = f
        .format_to_parts(T)
        .unwrap()
        .into_iter()
        .map(|p| p.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            "hour",
            "literal",
            "minute",
            "literal",
            "second",
            "literal",
            "fractionalSecond",
            "literal",
            "dayPeriod"
        ]
    );
    let styled_with_fields = DateTimeFormatOptions {
        date_style: s("short"),
        hour: s("numeric"),
        ..Default::default()
    };
    assert!(matches!(
        DateTimeFormat::new(&["en".into()], &styled_with_fields),
        Err(FormatError::Type(_))
    ));
}

#[test]
fn plurals() {
    let p = |l: &str, kind: Option<String>| {
        PluralRules::new(
            &[l.to_owned()],
            &PluralRulesOptions {
                kind,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let en = p("en", None);
    assert_eq!(en.select(&1.0.into()).unwrap(), "one");
    assert_eq!(en.select(&2.0.into()).unwrap(), "other");
    assert_eq!(en.resolved_options().plural_categories, ["one", "other"]);
    let ordinal = p("en", s("ordinal"));
    assert_eq!(ordinal.select(&22.0.into()).unwrap(), "two");
    assert_eq!(ordinal.select(&13.0.into()).unwrap(), "other");
    let ar = p("ar", None);
    assert_eq!(
        ar.resolved_options().plural_categories,
        ["zero", "one", "two", "few", "many", "other"]
    );
    let fr = PluralRules::new(
        &["en".into()],
        &PluralRulesOptions {
            minimum_fraction_digits: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(fr.select(&1.0.into()).unwrap(), "other");
}

/// ES2025 `notation` and `compactDisplay`: the category of the number as the notation shows it,
/// with CLDR's `c` operand for the exponent, as `NumberFormat` picks unit and currency plurals.
#[test]
fn plurals_by_notation() {
    let p = |l: &str, notation: &str, display: Option<String>| {
        PluralRules::new(
            &[l.to_owned()],
            &PluralRulesOptions {
                notation: s(notation),
                compact_display: display,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let sel = |r: &PluralRules, v: f64| r.select(&v.into()).unwrap();
    let fr = p("fr", "standard", None);
    let fr_compact = p("fr", "compact", None);
    // fr "many": `e = 0 and i != 0 and i % 1000000 = 0 and v = 0 or e != 0..5`.
    assert_eq!(sel(&fr, 1_200_000.0), "other");
    assert_eq!(sel(&fr_compact, 1_200_000.0), "many"); // "1,2 M"
    assert_eq!(sel(&fr, 1_000_000.0), "many");
    assert_eq!(sel(&fr_compact, 1_000_000.0), "many"); // "1 M"
    assert_eq!(sel(&fr_compact, 1200.0), "other"); // "1,2 k"
    assert_eq!(sel(&fr_compact, 1.0), "one");
    assert_eq!(sel(&p("fr", "compact", s("long")), 1_500_000.0), "many");
    // Compact rounding: 1.04 shows as "1", so it's "one" in English.
    let en_compact = p("en", "compact", None);
    assert_eq!(sel(&en_compact, 1.04), "one");
    assert_eq!(sel(&p("en", "standard", None), 1.04), "other");
    assert_eq!(sel(&en_compact, 1000.0), "other"); // "1K"
    // Scientific and engineering: "1E3" is `1c3`, so "other", as ICU's unit plurals have it
    // ("1E3 kilometers"); "1E0" is "one".
    let en_sci = p("en", "scientific", None);
    assert_eq!(sel(&en_sci, 1000.0), "other");
    assert_eq!(sel(&en_sci, 1.0), "one");
    assert_eq!(sel(&p("fr", "engineering", None), 1_200_000.0), "many");
    assert_eq!(sel(&en_compact, f64::NAN), "other");
    assert_eq!(sel(&en_compact, f64::NEG_INFINITY), "other");
    // Ranges compare the displayed values: 1000 and 1040 are both "1K".
    assert_eq!(
        en_compact
            .select_range(&1000.0.into(), &1040.0.into())
            .unwrap(),
        "other"
    );
    assert_eq!(
        en_compact.select_range(&1.0.into(), &1.04.into()).unwrap(),
        "one"
    );

    let r = fr_compact.resolved_options();
    assert_eq!(
        (r.notation.as_str(), r.compact_display.as_deref()),
        ("compact", Some("short"))
    );
    // Compact rounding, as NumberFormat resolves it.
    assert_eq!(
        (
            r.minimum_fraction_digits,
            r.maximum_fraction_digits,
            r.minimum_significant_digits,
            r.maximum_significant_digits,
            r.rounding_priority.as_str()
        ),
        (Some(0), Some(0), Some(1), Some(2), "morePrecision")
    );
    let r = p("fr", "scientific", s("long")).resolved_options().clone();
    assert_eq!(
        (r.notation.as_str(), r.compact_display),
        ("scientific", None)
    );
    let r = PluralRules::new(&["en".into()], &PluralRulesOptions::default()).unwrap();
    assert_eq!(r.resolved_options().notation, "standard");

    for (notation, display) in [(s("bogus"), None), (None, s("medium"))] {
        let e = PluralRules::new(
            &["en".into()],
            &PluralRulesOptions {
                notation,
                compact_display: display,
                ..Default::default()
            },
        );
        assert!(matches!(e, Err(FormatError::Range(_))), "{e:?}");
    }
    // Huge and tiny values in every notation give a category, never a panic.
    for notation in ["compact", "scientific", "engineering"] {
        let r = p("ar", notation, None);
        for v in [f64::MAX, f64::MIN_POSITIVE, -1e300, 5e-324, 0.0, -0.0] {
            assert!(r.select(&v.into()).is_ok());
        }
        for v in ["9e32767", "1e-32768", "-0", "99999999999999999999999999"] {
            let _ = r.select(&NumberInput::Decimal(v.to_owned()));
        }
    }
}

#[test]
fn lists() {
    let items: Vec<String> = ["A", "B", "C"].map(str::to_owned).to_vec();
    let l = |loc: &str, kind: Option<String>, style: Option<String>| {
        ListFormat::new(&[loc.to_owned()], &ListFormatOptions { kind, style }).unwrap()
    };
    assert_eq!(l("en", None, None).format(&items), "A, B, and C");
    assert_eq!(l("en-GB", None, None).format(&items), "A, B and C");
    assert_eq!(l("en", s("disjunction"), None).format(&items), "A, B, or C");
    assert_eq!(l("de", None, None).format(&items), "A, B und C");
    let parts = l("en", None, None).format_to_parts(&items);
    assert_eq!(parts.iter().filter(|p| p.kind == "element").count(), 3);
}

#[test]
fn relative_time() {
    let r = |numeric: Option<String>| {
        RelativeTimeFormat::new(
            &["en".into()],
            &RelativeTimeFormatOptions {
                numeric,
                ..Default::default()
            },
        )
        .unwrap()
    };
    assert_eq!(r(None).format(&3.0.into(), "day").unwrap(), "in 3 days");
    assert_eq!(
        r(None).format(&(-2.0).into(), "hours").unwrap(),
        "2 hours ago"
    );
    assert_eq!(
        r(s("auto")).format(&(-1.0).into(), "day").unwrap(),
        "yesterday"
    );
    assert_eq!(
        r(s("auto")).format(&1.0.into(), "week").unwrap(),
        "next week"
    );
    let parts = r(None).format_to_parts(&1234.0.into(), "day").unwrap();
    assert_eq!(parts[0].value, "in ");
    assert_eq!(parts[1].unit.as_deref(), Some("day"));
    assert!(matches!(
        r(None).format(&1.0.into(), "fortnight"),
        Err(FormatError::Range(_))
    ));
}

#[test]
fn cache_shares_formatters() {
    let a = torso_format::number_format(&["en".into()], &NumberFormatOptions::default()).unwrap();
    let b = torso_format::number_format(&["en".into()], &NumberFormatOptions::default()).unwrap();
    assert!(std::sync::Arc::ptr_eq(&a, &b));
}

#[test]
fn version() {
    let v = torso_format::data_version();
    assert_eq!(v.cldr, "49.0.0");
    assert_eq!(v.tzdb, "2026f");
    assert!(v.pack_bytes > 1_000_000);
}

/// Hostile input must error, never panic: a panic poisons the wasm instance.
#[test]
fn hostile_input_errors_instead_of_panicking() {
    let f = NumberFormat::new(&["en".into()], &NumberFormatOptions::default()).unwrap();
    let huge = "9".repeat(100_000);
    for input in [
        "9e32767",
        "1e-32768",
        "1e99999",
        "-",
        ".",
        "",
        "1e",
        "0x10",
        "١٢",
        huge.as_str(),
        "1.2.3",
        "--1",
        "+-1",
    ] {
        let r = std::panic::catch_unwind(|| f.format(&input.into()));
        assert!(r.is_ok(), "panicked on {:?}", &input[..input.len().min(20)]);
    }
    for v in [f64::MAX, f64::MIN, f64::MIN_POSITIVE, 5e-324, -5e-324] {
        assert!(
            std::panic::catch_unwind(|| f.format(&v.into())).is_ok(),
            "panicked on {v}"
        );
    }
    let wide = NumberFormat::new(
        &["en".into()],
        &NumberFormatOptions {
            minimum_fraction_digits: Some(100),
            maximum_fraction_digits: Some(100),
            minimum_integer_digits: Some(21),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(std::panic::catch_unwind(|| wide.format(&f64::MAX.into())).is_ok());
    let compact = NumberFormat::new(
        &["en".into()],
        &NumberFormatOptions {
            notation: s("compact"),
            ..Default::default()
        },
    )
    .unwrap();
    for v in [f64::MAX, 1e300, -1e300, 5e-324] {
        assert!(
            std::panic::catch_unwind(|| compact.format(&v.into())).is_ok(),
            "compact panicked on {v}"
        );
    }
    let sig = NumberFormat::new(
        &["en".into()],
        &NumberFormatOptions {
            minimum_significant_digits: Some(21),
            maximum_significant_digits: Some(21),
            ..Default::default()
        },
    )
    .unwrap();
    let more = NumberFormat::new(
        &["en".into()],
        &NumberFormatOptions {
            rounding_priority: s("morePrecision"),
            ..Default::default()
        },
    )
    .unwrap();
    for f in [&sig, &more, &compact] {
        for input in ["9e32767", "1e-32767", "9.99999e32766", "-1e-32768"] {
            assert!(
                std::panic::catch_unwind(|| f.format(&input.into())).is_ok(),
                "rounding panicked on {input}"
            );
        }
    }
    let dt = DateTimeFormat::new(&["en".into()], &zoned("Pacific/Kiritimati")).unwrap();
    for ms in [8.64e15, -8.64e15, 8.64e15 + 1.0, f64::INFINITY, -0.0] {
        assert!(
            std::panic::catch_unwind(|| dt.format(ms)).is_ok(),
            "datetime panicked on {ms}"
        );
    }
    let rt =
        RelativeTimeFormat::new(&["en".into()], &RelativeTimeFormatOptions::default()).unwrap();
    assert!(std::panic::catch_unwind(|| rt.format(&f64::MAX.into(), "day")).is_ok());
    // Ranges too; notations, units and ranges have their own in `conformance_number.rs`.
    let range = |a: &str, b: f64| std::panic::catch_unwind(|| f.format_range(&a.into(), &b.into()));
    assert!(
        ["9e32767", "-1e-32768"]
            .iter()
            .all(|a| range(a, f64::NAN).is_ok() && range(a, 1.0).is_ok())
    );
    let long_tag = format!("en-{}", "a".repeat(10_000));
    assert!(
        std::panic::catch_unwind(|| NumberFormat::new(
            std::slice::from_ref(&long_tag),
            &NumberFormatOptions::default()
        ))
        .is_ok()
    );
}

#[test]
fn default_locale_must_have_data() {
    let before = torso_format::default_locale();
    assert_eq!(torso_format::set_default_locale("xx").unwrap(), before);
    assert_eq!(torso_format::default_locale(), before);
    assert!(matches!(
        torso_format::set_default_locale("not a locale"),
        Err(FormatError::Range(_))
    ));
}
