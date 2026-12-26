//! `Intl.DisplayNames`, `Intl.Collator` and `Intl.Segmenter`, pinned against CLDR 49 / ICU4X 2.4
//! data. Unless noted, each value was checked against Node 22's `Intl` (ICU 77, CLDR 48).

use torso_format::{
    Collator, CollatorOptions, DisplayNames, DisplayNamesOptions, FormatError, Segmenter,
    SegmenterOptions,
};

#[allow(clippy::unnecessary_wraps)]
fn s(v: &str) -> Option<String> {
    Some(v.to_owned())
}

fn names(locale: &str, kind: &str, style: Option<&str>) -> DisplayNames {
    DisplayNames::new(
        &[locale.to_owned()],
        &DisplayNamesOptions {
            kind: s(kind),
            style: style.map(str::to_owned),
            ..Default::default()
        },
    )
    .unwrap()
}

fn of(d: &DisplayNames, code: &str) -> String {
    d.of(code)
        .unwrap()
        .unwrap_or_else(|| "undefined".to_owned())
}

#[test]
fn language_names() {
    let en = names("en", "language", None);
    for (code, name) in [
        ("en-GB", "British English"),
        ("EN-gb", "British English"),
        ("zh-Hant", "Traditional Chinese"),
        // Dialect names only replace an exact language-script-region match, as in ICU.
        ("zh-Hant-TW", "Chinese (Traditional, Taiwan)"),
        ("en-Latn-US", "English (Latin, United States)"),
        (
            "sr-Latn-RS-fonipa",
            "Serbian (Latin, Serbia, IPA Phonetics)",
        ),
        (
            "de-CH-1996",
            "Swiss High German (German orthography of 1996)",
        ),
        (
            "en-GB-oxendict",
            "British English (Oxford English Dictionary spelling)",
        ),
        // Canonicalized first.
        ("sh", "Serbian (Latin)"),
        ("iw", "Hebrew"),
        ("cmn", "Chinese"),
        ("art-lojban", "Lojban"),
        ("sgn-GR", "gss"),
        // Parentheses inside a qualifier become brackets.
        ("my-MM", "Burmese (Myanmar [Burma])"),
        ("en-BU", "English (Myanmar [Burma])"),
        // Unknown subtags fall back to their codes.
        ("xx-US", "xx (United States)"),
        ("en-XY", "English (XY)"),
        ("abcdefgh", "abcdefgh"),
        // CLDR's name; ICU says "root".
        ("und", "Unknown language"),
    ] {
        assert_eq!(of(&en, code), name, "{code}");
    }
    let short = names("en", "language", Some("short"));
    assert_eq!(of(&short, "en-GB"), "UK English");
    assert_eq!(of(&short, "fr-US"), "French (US)");
    assert_eq!(
        of(&names("en", "language", Some("narrow")), "en-GB"),
        "UK English"
    );
    let standard = DisplayNames::new(
        &["en".into()],
        &DisplayNamesOptions {
            kind: s("language"),
            language_display: s("standard"),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(of(&standard, "en-GB"), "English (United Kingdom)");
    // The locale's own pattern and separator.
    assert_eq!(
        of(&names("zh", "language", None), "en-Latn-GB"),
        "英语（拉丁文，英国）"
    );
    assert_eq!(
        of(&names("ja", "language", None), "en-Latn-US"),
        "英語 (ラテン文字、アメリカ合衆国)"
    );
    assert_eq!(
        of(&names("de", "language", None), "de-AT"),
        "Österreichisches Deutsch"
    );
    assert_eq!(
        of(&names("fr", "language", None), "en-US"),
        "anglais américain"
    );
}

#[test]
fn malformed_codes_are_range_errors() {
    let cases = [
        (
            "language",
            &[
                "en_US",
                "root",
                "Latn",
                "en-u-ca-gregory",
                "en-x-foo",
                "",
                " en",
                "en-",
                "en-GB-oxendict-oxendict",
                "en-Latn-Cyrl",
                "i-klingon",
                "abcd",
            ][..],
        ),
        ("region", &["", "U", "USA", "1234", "U1"][..]),
        ("script", &["Lat", "Latin", "L4tn"][..]),
        ("currency", &["US", "USDD", "U$D"][..]),
        (
            "calendar",
            &[
                "gregorian",
                "ab",
                "ca-gregory",
                "gregory-x",
                "abcdefghi",
                "gregory_x",
            ][..],
        ),
        ("dateTimeField", &["foo", "Year", "week"][..]),
    ];
    for (kind, codes) in cases {
        let d = names("en", kind, None);
        for code in codes {
            assert!(
                matches!(d.of(code), Err(FormatError::Range(_))),
                "{kind} {code:?} should be a RangeError, got {:?}",
                d.of(code)
            );
        }
    }
}

#[test]
fn other_names() {
    let region = names("en", "region", None);
    for (code, name) in [
        ("US", "United States"),
        // ECMA-402 upper-cases region codes (V8 doesn't, and says "us").
        ("us", "United States"),
        ("419", "Latin America"),
        ("001", "world"),
        ("UK", "United Kingdom"),
        ("DD", "Germany"),
        ("SU", "Russia"),
        ("830", "830"),
        ("ZZ", "Unknown Region"),
        ("XY", "XY"),
    ] {
        assert_eq!(of(&region, code), name, "{code}");
    }
    let short = names("en", "region", Some("short"));
    assert_eq!(of(&short, "GB"), "UK");
    assert_eq!(of(&short, "US"), "US");
    assert_eq!(of(&names("fr", "region", Some("short")), "US"), "É.-U.");
    assert_eq!(of(&names("fr", "region", None), "419"), "Amérique latine");

    let script = names("en", "script", None);
    assert_eq!(of(&script, "Latn"), "Latin");
    assert_eq!(of(&script, "latn"), "Latin");
    assert_eq!(of(&script, "Hant"), "Traditional");
    assert_eq!(of(&script, "Zsye"), "Emoji");
    assert_eq!(of(&script, "Qaai"), "Qaai");

    let currency = names("en", "currency", None);
    assert_eq!(of(&currency, "USD"), "US Dollar");
    assert_eq!(of(&currency, "usd"), "US Dollar");
    assert_eq!(of(&currency, "EUR"), "Euro");
    assert_eq!(of(&currency, "XYZ"), "XYZ");
    assert_eq!(
        of(&names("fr", "currency", None), "USD"),
        "dollar des États-Unis"
    );
    assert_eq!(of(&names("ja", "currency", None), "JPY"), "日本円");

    let calendar = names("en", "calendar", None);
    for (code, name) in [
        ("gregory", "Gregorian Calendar"),
        ("islamic-civil", "Hijri Calendar (tabular, civil epoch)"),
        // ECMA-402 lower-cases calendar codes (V8 doesn't).
        ("ISLAMIC-civil", "Hijri Calendar (tabular, civil epoch)"),
        ("ethioaa", "Ethiopic Amete Alem Calendar"),
        ("ethiopic-amete-alem", "Ethiopic Amete Alem Calendar"),
        ("roc", "Minguo Calendar"),
        ("iso8601", "Gregorian Calendar (ISO 8601 Weeks)"),
        ("islamicc", "islamicc"),
    ] {
        assert_eq!(of(&calendar, code), name, "{code}");
    }
    assert_eq!(
        of(&names("de", "calendar", None), "japanese"),
        "Japanischer Kalender"
    );

    let fields = names("en", "dateTimeField", None);
    assert_eq!(of(&fields, "weekOfYear"), "week");
    assert_eq!(of(&fields, "weekday"), "day of the week");
    assert_eq!(of(&fields, "timeZoneName"), "time zone");
    assert_eq!(of(&fields, "dayPeriod"), "AM/PM");
    assert_eq!(
        of(&names("en", "dateTimeField", Some("short")), "weekOfYear"),
        "wk."
    );
    assert_eq!(
        of(&names("en", "dateTimeField", Some("narrow")), "year"),
        "yr"
    );
    assert_eq!(
        of(&names("fr", "dateTimeField", None), "dayPeriod"),
        "cadran"
    );
    assert_eq!(
        of(&names("ja", "dateTimeField", None), "dayPeriod"),
        "午前/午後"
    );
}

#[test]
fn fallback_none_and_options() {
    let none = |kind: &str| {
        DisplayNames::new(
            &["en".into()],
            &DisplayNamesOptions {
                kind: s(kind),
                fallback: s("none"),
                ..Default::default()
            },
        )
        .unwrap()
    };
    assert_eq!(none("region").of("XY").unwrap(), None);
    assert_eq!(
        none("region").of("ZZ").unwrap().as_deref(),
        Some("Unknown Region")
    );
    assert_eq!(none("language").of("xx").unwrap(), None);
    assert_eq!(none("language").of("xx-US").unwrap(), None);
    assert_eq!(none("language").of("en-XY").unwrap(), None);
    assert_eq!(none("currency").of("XYZ").unwrap(), None);
    assert_eq!(none("calendar").of("islamicc").unwrap(), None);

    let r = names("en-GB", "region", None);
    let o = r.resolved_options();
    assert_eq!(
        (
            o.locale.as_str(),
            o.style.as_str(),
            o.kind.as_str(),
            o.fallback.as_str()
        ),
        ("en-GB", "long", "region", "code")
    );
    assert_eq!(o.language_display, None);
    assert_eq!(
        names("en", "language", None)
            .resolved_options()
            .language_display
            .as_deref(),
        Some("dialect")
    );

    let bad = |o: DisplayNamesOptions| DisplayNames::new(&["en".into()], &o);
    assert!(matches!(
        bad(DisplayNamesOptions::default()),
        Err(FormatError::Type(_))
    ));
    for o in [
        DisplayNamesOptions {
            kind: s("foo"),
            ..Default::default()
        },
        DisplayNamesOptions {
            kind: s("region"),
            style: s("menu"),
            ..Default::default()
        },
        DisplayNamesOptions {
            kind: s("region"),
            fallback: s("x"),
            ..Default::default()
        },
        DisplayNamesOptions {
            kind: s("language"),
            language_display: s("x"),
            ..Default::default()
        },
        // Style is read (and rejected) before type, as in the spec.
        DisplayNamesOptions {
            style: s("menu"),
            ..Default::default()
        },
    ] {
        assert!(matches!(bad(o), Err(FormatError::Range(_))));
    }
}

fn collator(locale: &str, o: CollatorOptions) -> Collator {
    #![allow(clippy::needless_pass_by_value)] // Struct-literal call sites read better.
    Collator::new(&[locale.to_owned()], &o).unwrap()
}

fn sorted(c: &Collator, words: &str) -> String {
    let mut w: Vec<&str> = words.split(' ').collect();
    w.sort_by(|a, b| c.compare(a, b).cmp(&0));
    w.join("|")
}

const WORDS: &str = "a A b B ä Ä z Z ö o 10 9 2 _a -b é e E ß ss aa Å";

#[test]
fn collation_orders() {
    let d = CollatorOptions::default;
    for (locale, options, expected) in [
        (
            "en",
            d(),
            "_a|-b|10|2|9|a|A|Å|ä|Ä|aa|b|B|e|E|é|o|ö|ss|ß|z|Z",
        ),
        (
            "sv",
            d(),
            "_a|-b|10|2|9|a|A|aa|b|B|e|E|é|o|ss|ß|z|Z|Å|ä|Ä|ö",
        ),
        (
            "da",
            d(),
            "_a|-b|10|2|9|A|a|B|b|E|e|é|o|ss|ß|Z|z|Ä|ä|ö|Å|aa",
        ),
        (
            "de-u-co-phonebk",
            d(),
            "_a|-b|10|2|9|a|A|Å|aa|ä|Ä|b|B|e|E|é|o|ö|ss|ß|z|Z",
        ),
        (
            "en",
            CollatorOptions {
                sensitivity: s("base"),
                ..d()
            },
            "_a|-b|10|2|9|a|A|ä|Ä|Å|aa|b|B|é|e|E|ö|o|ß|ss|z|Z",
        ),
        (
            "en",
            CollatorOptions {
                sensitivity: s("case"),
                ..d()
            },
            "_a|-b|10|2|9|a|ä|A|Ä|Å|aa|b|B|é|e|E|ö|o|ß|ss|z|Z",
        ),
        (
            "en",
            CollatorOptions {
                ignore_punctuation: Some(true),
                ..d()
            },
            "10|2|9|a|_a|A|Å|ä|Ä|aa|b|-b|B|e|E|é|o|ö|ss|ß|z|Z",
        ),
        (
            "en",
            CollatorOptions {
                numeric: Some(true),
                ..d()
            },
            "_a|-b|2|9|10|a|A|Å|ä|Ä|aa|b|B|e|E|é|o|ö|ss|ß|z|Z",
        ),
        (
            "en",
            CollatorOptions {
                case_first: s("upper"),
                ..d()
            },
            "_a|-b|10|2|9|A|a|Å|Ä|ä|aa|B|b|E|e|é|o|ö|ss|ß|Z|z",
        ),
    ] {
        assert_eq!(
            sorted(&collator(locale, options), WORDS),
            expected,
            "{locale}"
        );
    }
    let base = collator(
        "en",
        CollatorOptions {
            sensitivity: s("base"),
            ..d()
        },
    );
    assert_eq!(base.compare("a", "á"), 0);
    assert_eq!(base.compare("a", "A"), 0);
    let accent = collator(
        "en",
        CollatorOptions {
            sensitivity: s("accent"),
            ..d()
        },
    );
    assert_eq!(accent.compare("a", "A"), 0);
    assert_eq!(accent.compare("a", "á"), -1);
    let search = collator(
        "de",
        CollatorOptions {
            usage: s("search"),
            sensitivity: s("base"),
            ..d()
        },
    );
    assert_eq!(search.compare("Straße", "strasse"), 0);
}

#[test]
#[allow(clippy::too_many_lines)] // One table of cases.
fn collator_resolved_options() {
    let r = |locale: &str, o: CollatorOptions| {
        let c = collator(locale, o);
        let r = c.resolved_options().clone();
        (
            r.locale,
            r.collation,
            r.numeric,
            r.case_first,
            r.ignore_punctuation,
        )
    };
    let d = CollatorOptions::default;
    let t = |l: &str, c: &str, n: bool, f: &str, p: bool| {
        (l.to_owned(), c.to_owned(), n, f.to_owned(), p)
    };
    assert_eq!(r("en", d()), t("en", "default", false, "false", false));
    assert_eq!(
        r("en-u-kn-true", d()),
        t("en-u-kn", "default", true, "false", false)
    );
    assert_eq!(
        r("en-u-kn", d()),
        t("en-u-kn", "default", true, "false", false)
    );
    assert_eq!(
        r("en-u-kf-upper", d()),
        t("en-u-kf-upper", "default", false, "upper", false)
    );
    // ECMA-402 drops a keyword an option overrides (V8 keeps it in the locale).
    assert_eq!(
        r(
            "en-u-kf-upper",
            CollatorOptions {
                case_first: s("lower"),
                ..d()
            }
        ),
        t("en", "default", false, "lower", false)
    );
    assert_eq!(
        r(
            "en-u-kn-false",
            CollatorOptions {
                numeric: Some(true),
                ..d()
            }
        ),
        t("en", "default", true, "false", false)
    );
    assert_eq!(r("da", d()), t("da", "default", false, "upper", false));
    assert_eq!(r("th", d()), t("th", "default", false, "false", true));
    assert_eq!(
        r("de-u-co-phonebk", d()),
        t("de-u-co-phonebk", "phonebk", false, "false", false)
    );
    assert_eq!(
        r(
            "de",
            CollatorOptions {
                // Option values are lower-cased. ECMA-402 leaves an option-chosen collation out
                // of the locale (V8 adds `-u-co-phonebk`).
                collation: s("PhoneBk"),
                ..d()
            }
        ),
        t("de", "phonebk", false, "false", false)
    );
    assert_eq!(
        r(
            "de-u-co-phonebk",
            CollatorOptions {
                collation: s("eor"),
                ..d()
            }
        ),
        t("de", "eor", false, "false", false)
    );
    // Unsupported for the locale, or never allowed as `co` values.
    assert_eq!(
        r("en-u-co-phonebk", d()),
        t("en", "default", false, "false", false)
    );
    assert_eq!(
        r("en-u-co-search", d()),
        t("en", "default", false, "false", false)
    );
    assert_eq!(
        r("en-u-co-standard", d()),
        t("en", "default", false, "false", false)
    );
    assert_eq!(
        r("en-u-co-emoji", d()),
        t("en-u-co-emoji", "emoji", false, "false", false)
    );
    assert_eq!(
        r("es-u-co-trad", d()),
        t("es-u-co-trad", "trad", false, "false", false)
    );
    assert_eq!(
        r("zh-u-co-stroke", d()),
        t("zh-u-co-stroke", "stroke", false, "false", false)
    );
    // pinyin is zh's default; ECMA-402 reports it (V8 says "default").
    assert_eq!(
        r("zh-u-co-pinyin", d()),
        t("zh-u-co-pinyin", "pinyin", false, "false", false)
    );
    assert_eq!(
        r("en-u-ca-gregory-co-emoji-kn", d()),
        t("en-u-co-emoji-kn", "emoji", true, "false", false)
    );
    assert_eq!(
        r("en-u-kf-foo", d()),
        t("en", "default", false, "false", false)
    );
    // Search collations ignore `co`, as in V8.
    let search = collator(
        "de-u-co-phonebk",
        CollatorOptions {
            usage: s("search"),
            ..d()
        },
    );
    assert_eq!(search.resolved_options().locale, "de");
    assert_eq!(search.resolved_options().usage, "search");
    assert_eq!(search.resolved_options().sensitivity, "variant");

    let bad = |o: CollatorOptions| Collator::new(&["en".into()], &o);
    for o in [
        CollatorOptions {
            usage: s("x"),
            ..d()
        },
        CollatorOptions {
            sensitivity: s("x"),
            ..d()
        },
        CollatorOptions {
            case_first: s("x"),
            ..d()
        },
        CollatorOptions {
            collation: s("a"),
            ..d()
        },
        CollatorOptions {
            collation: s("phone book"),
            ..d()
        },
    ] {
        assert!(matches!(bad(o), Err(FormatError::Range(_))));
    }
}

fn segments(locale: &str, granularity: &str, text: &str) -> (Vec<u32>, Vec<bool>) {
    let s = Segmenter::new(
        &[locale.to_owned()],
        &SegmenterOptions {
            granularity: Some(granularity.to_owned()),
        },
    )
    .unwrap()
    .segment(text);
    (s.boundaries, s.word_like)
}

#[test]
fn segmentation() {
    let text = "Hello, world! It's 3.14 o'clock. Mr. Smith left.";
    let (b, w) = segments("en", "word", text);
    assert_eq!(
        b,
        [
            0, 5, 6, 7, 12, 13, 14, 18, 19, 23, 24, 31, 32, 33, 35, 36, 37, 42, 43, 47, 48
        ]
    );
    assert_eq!(
        w,
        [
            true, false, false, true, false, false, true, false, true, false, true, false, false,
            true, false, false, true, false, true, false
        ]
    );
    assert_eq!(segments("en", "sentence", text).0, [0, 14, 33, 37, 48]);
    assert_eq!(segments("en", "grapheme", text).0.len(), 49);
    // Emoji ZWJ sequences, combining marks and flags are one grapheme each (UTF-16 offsets).
    assert_eq!(
        segments("en", "grapheme", "👨‍👩‍👧 e\u{301} 🇫🇷").0,
        [0, 8, 9, 11, 12, 16]
    );
    // Dictionary-based words for scripts without spaces.
    assert_eq!(
        segments("th", "word", "ภาษาไทยง่ายนิดเดียว").0,
        [0, 4, 7, 11, 14, 19]
    );
    assert_eq!(segments("zh", "word", "我爱北京天安门").0, [0, 1, 2, 4, 7]);
    // ICU's cjdict differs here in places (Node: 分割|し|ます, 東京タワー).
    assert_eq!(
        segments("ja", "word", "日本語の文章を分割します。東京タワー").0,
        [0, 3, 4, 6, 7, 9, 11, 12, 13, 15, 18]
    );
    assert_eq!(segments("en", "word", "").0, [0]);
    // A word ending in a combining mark is still a word (ICU4X alone says otherwise).
    assert_eq!(
        segments("en", "word", "cafe\u{301} e\u{301} \u{301}"),
        (vec![0, 5, 6, 8, 10], vec![true, false, true, false])
    );
    assert_eq!(segments("en", "word", "").1, Vec::<bool>::new());

    let r = Segmenter::new(&["fr-CA".into()], &SegmenterOptions::default()).unwrap();
    assert_eq!(r.resolved_options().locale, "fr-CA");
    assert_eq!(r.resolved_options().granularity, "grapheme");
    assert!(matches!(
        Segmenter::new(
            &["en".into()],
            &SegmenterOptions {
                granularity: s("line")
            }
        ),
        Err(FormatError::Range(_))
    ));
}

#[test]
fn hostile_text_input_errors_instead_of_panicking() {
    let huge = "a".repeat(200_000);
    let long_tag = format!("en-{}", "a".repeat(10_000));
    let mixed: String = "क्षि👩🏽‍🚀\u{0}\u{FFFF}\u{10FFFF}ـــ\u{202E}abc".repeat(500);
    for kind in [
        "language",
        "region",
        "script",
        "currency",
        "calendar",
        "dateTimeField",
    ] {
        for style in ["long", "short", "narrow"] {
            let d = names("en", kind, Some(style));
            for code in [
                "",
                "-",
                "--",
                "a-",
                "\u{0}",
                "ü",
                "en-GB-",
                huge.as_str(),
                long_tag.as_str(),
                "x-private",
                "en-u-",
                "{0}",
                "{1}",
                "419-419",
                "en-Latn-US-fonipa-fonipa",
                "aaaa-bbbb",
                "1",
                "123",
                "zz-Zzzz-ZZ-zzzzz",
            ] {
                assert!(
                    std::panic::catch_unwind(|| d.of(code)).is_ok(),
                    "DisplayNames {kind} panicked on {:?}",
                    &code[..code.len().min(20)]
                );
            }
        }
    }
    for tag in [
        long_tag.as_str(),
        "",
        "en-u-co-",
        "en-u-co-x",
        "en-u-kn-maybe",
        "und-u-co-search",
    ] {
        let r = std::panic::catch_unwind(|| {
            Collator::new(&[tag.to_owned()], &CollatorOptions::default())
        });
        assert!(
            r.is_ok(),
            "Collator panicked on {:?}",
            &tag[..tag.len().min(20)]
        );
    }
    let c = collator(
        "en",
        CollatorOptions {
            numeric: Some(true),
            ..CollatorOptions::default()
        },
    );
    let digits = "9".repeat(100_000);
    for (a, b) in [
        (huge.as_str(), mixed.as_str()),
        (digits.as_str(), "1"),
        ("", ""),
        ("\u{0}", ""),
    ] {
        assert!(std::panic::catch_unwind(|| c.compare(a, b)).is_ok());
    }
    let lone = [0xD800_u16, 0x61, 0xDC00, 0xDBFF];
    assert!(std::panic::catch_unwind(|| c.compare_utf16(&lone, &[0x61])).is_ok());
    for g in ["grapheme", "word", "sentence"] {
        for locale in ["en", "th", "ja", "zh", "km", "my", "lo"] {
            let seg =
                Segmenter::new(&[locale.into()], &SegmenterOptions { granularity: s(g) }).unwrap();
            for text in [huge.as_str(), mixed.as_str(), "", "\u{0}"] {
                let r = std::panic::catch_unwind(|| seg.segment(text));
                assert!(r.is_ok(), "{g} {locale} panicked");
                let out = r.unwrap();
                assert_eq!(out.boundaries.first(), Some(&0));
                let len = u32::try_from(text.encode_utf16().count()).unwrap();
                assert_eq!(out.boundaries.last(), Some(&len));
            }
            assert!(std::panic::catch_unwind(|| seg.segment_utf16(&lone)).is_ok());
        }
    }
}
