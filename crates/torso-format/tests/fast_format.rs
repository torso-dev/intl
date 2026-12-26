//! `format` takes a fast path for standard notation: the text around the digits, cached per sign
//! and plural category, with the digits written straight in. These hold it to the full path's
//! output (`formatToParts`, joined) across locales, styles, options and values.

use torso_format::{NumberFormat, NumberFormatOptions, NumberInput};

#[allow(clippy::unnecessary_wraps)] // Shorthand for the many `Some("…".into())` options.
fn s(v: &str) -> Option<String> {
    Some(v.to_owned())
}

const LOCALES: &[&str] = &[
    "en-US",
    "en-GB",
    "en-IN",
    "de-DE",
    "de-CH",
    "fr-FR",
    "fr-CH",
    "es-ES",
    "es-MX",
    "pt-BR",
    "it-IT",
    "nl-NL",
    "pl-PL",
    "ru-RU",
    "uk-UA",
    "cs-CZ",
    "sv-SE",
    "fi-FI",
    "tr-TR",
    "ar-EG",
    "ar",
    "ar-SA",
    "he-IL",
    "fa-IR",
    "ur-PK",
    "hi-IN",
    "bn-IN",
    "mr-IN",
    "th-TH",
    "th-TH-u-nu-thai",
    "ja-JP",
    "zh-CN",
    "zh-TW",
    "ko-KR",
    "my-MM",
    "sw",
    "lt",
    "cy",
    "ga",
    "sl",
];

#[allow(clippy::too_many_lines)] // One entry per case.
fn options() -> Vec<(&'static str, NumberFormatOptions)> {
    let o = NumberFormatOptions::default;
    let currency = |code: &str, display: Option<&str>| NumberFormatOptions {
        style: s("currency"),
        currency: s(code),
        currency_display: display.and_then(s),
        ..o()
    };
    let unit = |u: &str, display: &str| NumberFormatOptions {
        style: s("unit"),
        unit: s(u),
        unit_display: s(display),
        ..o()
    };
    vec![
        ("decimal", o()),
        ("EUR", currency("EUR", None)),
        ("USD code", currency("USD", Some("code"))),
        ("JPY", currency("JPY", None)),
        ("INR narrow", currency("INR", Some("narrowSymbol"))),
        ("GBP name", currency("GBP", Some("name"))),
        ("CHF name", currency("CHF", Some("name"))),
        (
            "USD accounting",
            NumberFormatOptions {
                currency_sign: s("accounting"),
                ..currency("USD", None)
            },
        ),
        (
            "percent",
            NumberFormatOptions {
                style: s("percent"),
                ..o()
            },
        ),
        ("km/h long", unit("kilometer-per-hour", "long")),
        ("km/h short", unit("kilometer-per-hour", "short")),
        ("day long", unit("day", "long")),
        ("byte narrow", unit("byte", "narrow")),
        ("celsius", unit("celsius", "short")),
        (
            "signs always",
            NumberFormatOptions {
                sign_display: s("always"),
                ..o()
            },
        ),
        (
            "signs exceptZero",
            NumberFormatOptions {
                sign_display: s("exceptZero"),
                ..o()
            },
        ),
        (
            "signs negative",
            NumberFormatOptions {
                sign_display: s("negative"),
                ..o()
            },
        ),
        (
            "signs never",
            NumberFormatOptions {
                sign_display: s("never"),
                ..o()
            },
        ),
        (
            "EUR signs always",
            NumberFormatOptions {
                sign_display: s("always"),
                ..currency("EUR", None)
            },
        ),
        (
            "percent exceptZero",
            NumberFormatOptions {
                style: s("percent"),
                sign_display: s("exceptZero"),
                ..o()
            },
        ),
        (
            "grouping always",
            NumberFormatOptions {
                use_grouping: s("always"),
                ..o()
            },
        ),
        (
            "grouping min2",
            NumberFormatOptions {
                use_grouping: s("min2"),
                ..o()
            },
        ),
        (
            "grouping off",
            NumberFormatOptions {
                use_grouping: s("false"),
                ..o()
            },
        ),
        (
            "2 fraction digits",
            NumberFormatOptions {
                minimum_fraction_digits: Some(2),
                maximum_fraction_digits: Some(2),
                ..o()
            },
        ),
        (
            "3 significant",
            NumberFormatOptions {
                maximum_significant_digits: Some(3),
                ..o()
            },
        ),
        (
            "increment 5",
            NumberFormatOptions {
                maximum_fraction_digits: Some(2),
                minimum_fraction_digits: Some(2),
                rounding_increment: Some(5),
                ..o()
            },
        ),
        (
            "3 integer digits",
            NumberFormatOptions {
                minimum_integer_digits: Some(3),
                ..o()
            },
        ),
        (
            "strip if integer",
            NumberFormatOptions {
                trailing_zero_display: s("stripIfInteger"),
                ..currency("EUR", None)
            },
        ),
        (
            "arab digits",
            NumberFormatOptions {
                numbering_system: s("arab"),
                ..o()
            },
        ),
        (
            "compact",
            NumberFormatOptions {
                notation: s("compact"),
                ..o()
            },
        ),
        (
            "scientific",
            NumberFormatOptions {
                notation: s("scientific"),
                ..o()
            },
        ),
        (
            "engineering",
            NumberFormatOptions {
                notation: s("engineering"),
                ..o()
            },
        ),
        (
            "compact long",
            NumberFormatOptions {
                notation: s("compact"),
                compact_display: s("long"),
                ..o()
            },
        ),
        (
            "compact signs always",
            NumberFormatOptions {
                notation: s("compact"),
                sign_display: s("always"),
                ..o()
            },
        ),
        (
            "compact EUR",
            NumberFormatOptions {
                notation: s("compact"),
                ..currency("EUR", None)
            },
        ),
        (
            "compact USD long",
            NumberFormatOptions {
                notation: s("compact"),
                compact_display: s("long"),
                ..currency("USD", None)
            },
        ),
        (
            "compact JPY code",
            NumberFormatOptions {
                notation: s("compact"),
                ..currency("JPY", Some("code"))
            },
        ),
        (
            "compact INR name",
            NumberFormatOptions {
                notation: s("compact"),
                ..currency("INR", Some("name"))
            },
        ),
        (
            "compact EUR signs always",
            NumberFormatOptions {
                notation: s("compact"),
                sign_display: s("always"),
                ..currency("EUR", None)
            },
        ),
        (
            "compact km",
            NumberFormatOptions {
                notation: s("compact"),
                ..unit("kilometer", "short")
            },
        ),
        (
            "compact percent",
            NumberFormatOptions {
                notation: s("compact"),
                style: s("percent"),
                ..o()
            },
        ),
        (
            "scientific 3 significant",
            NumberFormatOptions {
                notation: s("scientific"),
                maximum_significant_digits: Some(3),
                ..o()
            },
        ),
        (
            "scientific EUR",
            NumberFormatOptions {
                notation: s("scientific"),
                ..currency("EUR", None)
            },
        ),
        (
            "engineering km/h long",
            NumberFormatOptions {
                notation: s("engineering"),
                ..unit("kilometer-per-hour", "long")
            },
        ),
        (
            "scientific signs exceptZero",
            NumberFormatOptions {
                notation: s("scientific"),
                sign_display: s("exceptZero"),
                ..o()
            },
        ),
    ]
}

fn values() -> Vec<NumberInput> {
    let mut v: Vec<NumberInput> = [
        0.0,
        -0.0,
        1.0,
        -1.0,
        2.0,
        3.0,
        5.0,
        11.0,
        21.0,
        100.0,
        0.5,
        -0.5,
        1.5,
        0.1,
        0.004,
        0.000_123,
        12.5,
        999.995,
        1234.5,
        -1234.5,
        12_345.678,
        -1_234_567.891,
        1e21,
        -1e21,
        123_456_789_012.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ]
    .into_iter()
    .map(NumberInput::from)
    .collect();
    // A spread of magnitudes and fractions, both signs.
    let mut seed = 7u64;
    for _ in 0..40 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_wrap)]
        let x = ((seed >> 11) as i64 % 2_000_000_000) as f64 / 10f64.powi((seed % 7) as i32);
        v.push(NumberInput::from(x - 100_000.0));
    }
    v.extend(["12345678901234567890.123456", "-0.000000001", "42"].map(NumberInput::from));
    v
}

#[test]
fn fast_format_matches_the_parts_for_every_case() {
    let values = values();
    let mut checked = 0;
    let mut mismatches = Vec::new();
    for locale in LOCALES {
        for (name, options) in options() {
            let Ok(f) = NumberFormat::new(&[(*locale).to_owned()], &options) else {
                continue;
            };
            // Twice: the first call of each sign and category lays its frame out, the second
            // reuses it.
            for _ in 0..2 {
                for value in &values {
                    let fast = f.format(value).unwrap();
                    let full: String = f
                        .format_to_parts(value)
                        .unwrap()
                        .iter()
                        .map(|p| p.value.as_str())
                        .collect();
                    checked += 1;
                    if fast != full {
                        mismatches.push(format!("{locale} {name} {value:?}: {fast:?} ≠ {full:?}"));
                    }
                }
            }
        }
    }
    assert!(checked > 50_000, "only {checked} cases");
    assert!(
        mismatches.is_empty(),
        "{} of {checked} differ, first:\n{}",
        mismatches.len(),
        mismatches[..mismatches.len().min(20)].join("\n")
    );
}
