//! `Intl.supportedValuesOf`, against the pinned pack (CLDR 49) and the bundled tzdb (2026f).

use torso_format::{
    Collator, CollatorOptions, DateTimeFormat, DateTimeFormatOptions, FormatError, NumberFormat,
    NumberFormatOptions, NumberInput, supported_values_of,
};

fn values(key: &str) -> Vec<String> {
    supported_values_of(key).unwrap()
}

#[test]
fn every_list_is_sorted_and_unique() {
    for key in [
        "calendar",
        "collation",
        "currency",
        "numberingSystem",
        "timeZone",
        "unit",
    ] {
        let list = values(key);
        assert!(!list.is_empty(), "{key}");
        // Code unit order, which for these ASCII identifiers is byte order.
        assert!(list.windows(2).all(|w| w[0] < w[1]), "{key}: {list:?}");
        // Asked again, the same list (it's worked out once).
        assert_eq!(values(key), list);
    }
}

#[test]
fn bad_keys_are_range_errors() {
    for key in ["", "calendars", "Calendar", "timezone", "locale", "x\u{0}"] {
        assert!(
            matches!(supported_values_of(key), Err(FormatError::Range(_))),
            "{key:?}"
        );
    }
}

#[test]
fn calendars_resolve_to_themselves() {
    let list = values("calendar");
    assert_eq!(
        list,
        [
            "buddhist",
            "chinese",
            "coptic",
            "dangi",
            "ethioaa",
            "ethiopic",
            "gregory",
            "hebrew",
            "indian",
            "islamic-civil",
            "islamic-tbla",
            "islamic-umalqura",
            "iso8601",
            "japanese",
            "persian",
            "roc",
        ]
    );
    // ECMA-402's calendar table (Intl era and monthCode) has neither `islamic` nor
    // `islamic-rgsa`: `islamic` resolves to `islamic-tbla`, and `islamic-rgsa` isn't supported.
    let resolved = |tag: &str| {
        let f = DateTimeFormat::new(&[tag.into()], &DateTimeFormatOptions::default()).unwrap();
        let r = f.resolved_options();
        (r.locale.clone(), r.calendar.clone())
    };
    assert_eq!(
        resolved("en-u-ca-islamic"),
        ("en-u-ca-islamic".into(), "islamic-tbla".into())
    );
    assert_eq!(
        resolved("en-u-ca-islamic-rgsa"),
        ("en".into(), "gregory".into())
    );
    // Aliases are canonicalized (as in Node).
    assert_eq!(
        resolved("en-u-ca-islamicc"),
        ("en-u-ca-islamic-civil".into(), "islamic-civil".into())
    );
    assert_eq!(
        resolved("en-u-ca-ethiopic-amete-alem"),
        ("en-u-ca-ethioaa".into(), "ethioaa".into())
    );
    for calendar in &list {
        let f = DateTimeFormat::new(
            &["en".into()],
            &DateTimeFormatOptions {
                calendar: Some(calendar.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(&f.resolved_options().calendar, calendar);
    }
}

#[test]
fn collations_are_usable() {
    let list = values("collation");
    assert_eq!(
        list,
        [
            "compat", "dict", "emoji", "eor", "phonebk", "phonetic", "pinyin", "stroke", "trad",
            "unihan", "zhuyin"
        ]
    );
    // Each is honoured for some locale (`-u-co` is per locale: `phonebk` is German's).
    for (locale, co) in [
        ("de", "phonebk"),
        ("zh", "pinyin"),
        ("es", "trad"),
        ("und", "emoji"),
    ] {
        let c = Collator::new(
            &[locale.into()],
            &CollatorOptions {
                collation: Some(co.into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(c.resolved_options().collation, co);
    }
}

#[test]
fn currencies_and_numbering_systems_come_from_the_pack() {
    let currencies = values("currency");
    for code in ["EUR", "USD", "JPY", "XXX", "DEM", "ZWG", "XCG"] {
        assert!(currencies.iter().any(|c| c == code), "{code}");
    }
    assert!(
        currencies
            .iter()
            .all(|c| c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase()))
    );
    assert_eq!(currencies.len(), 307);
    // Every one has a name for currencyDisplay: "name".
    let name = |code: &str| {
        NumberFormat::new(
            &["en".into()],
            &NumberFormatOptions {
                style: Some("currency".into()),
                currency: Some(code.into()),
                currency_display: Some("name".into()),
                ..Default::default()
            },
        )
        .unwrap()
        .format(&NumberInput::Float(1.0))
        .unwrap()
    };
    assert_eq!(name("EUR"), "1.00 euros");

    // Every CLDR numbering system with simple digits (ECMA-402's table), as in Node 22.
    let systems = values("numberingSystem");
    assert_eq!(systems.len(), 78);
    for nu in [
        "latn", "arab", "deva", "thai", "hanidec", "mathbold", "fullwide", "adlm", "bali",
        "segment", "outlined",
    ] {
        assert!(systems.iter().any(|s| s == nu), "{nu}");
    }
    // Algorithmic systems aren't.
    for nu in ["roman", "hans", "jpan", "armn"] {
        assert!(!systems.iter().any(|s| s == nu), "{nu}");
    }
    for nu in &systems {
        let f = NumberFormat::new(
            &["en".into()],
            &NumberFormatOptions {
                numbering_system: Some(nu.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(&f.resolved_options().numbering_system, nu);
    }
}

#[test]
fn time_zones_are_primary_iana_names() {
    let zones = values("timeZone");
    assert_eq!(zones.len(), 449);
    for zone in [
        "UTC",
        "America/New_York",
        "Asia/Kolkata",
        "Europe/Kyiv",
        "America/Nuuk",
        "Pacific/Kanton",
        "America/Ciudad_Juarez",
        "America/Coyhaique",
        // Links listed in zone.tab are primary (one per country).
        "Africa/Accra",
        "Europe/Vatican",
        "Etc/GMT+5",
        // Zones again in tzdb 2026 (`backward`, with their own rules), so primary.
        "EST5EDT",
        "PST8PDT",
    ] {
        assert!(zones.iter().any(|z| z == zone), "{zone}");
    }
    // Links that aren't: legacy spellings and UTC's aliases.
    for zone in [
        "Asia/Calcutta",
        "Europe/Kiev",
        "US/Pacific",
        "Etc/UTC",
        "Etc/GMT",
        "GMT",
        "Etc/Unknown",
        // Links since tzdb 2024b.
        "EST",
        "CET",
        "MET",
    ] {
        assert!(!zones.iter().any(|z| z == zone), "{zone}");
    }
    // `resolvedOptions().timeZone` is the primary identifier (ECMA-402 CreateDateTimeFormat:
    // [[PrimaryIdentifier]]); Node 22 reports CLDR's older spellings (`Asia/Calcutta`).
    for (given, primary) in [
        ("Asia/Calcutta", "Asia/Kolkata"),
        ("asia/calcutta", "Asia/Kolkata"),
        ("US/Eastern", "America/New_York"),
        ("Europe/Kiev", "Europe/Kyiv"),
        ("Europe/Uzhgorod", "Europe/Kyiv"),
        ("America/Godthab", "America/Nuuk"),
        ("Pacific/Enderbury", "Pacific/Kanton"),
        ("Antarctica/South_Pole", "Antarctica/McMurdo"),
        ("EST", "America/Panama"),
        ("CET", "Europe/Brussels"),
        ("HST", "Pacific/Honolulu"),
        ("Etc/UTC", "UTC"),
        ("Etc/GMT0", "UTC"),
        ("Etc/Zulu", "UTC"),
        ("est5edt", "EST5EDT"),
        ("Europe/Vatican", "Europe/Vatican"),
        ("Etc/GMT+5", "Etc/GMT+5"),
    ] {
        let f = DateTimeFormat::new(
            &["en".into()],
            &DateTimeFormatOptions {
                time_zone: Some(given.into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(f.resolved_options().time_zone, primary, "{given}");
    }
    // Every one formats, and resolves to itself.
    for zone in &zones {
        let f = DateTimeFormat::new(
            &["en".into()],
            &DateTimeFormatOptions {
                time_zone: Some(zone.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(&f.resolved_options().time_zone, zone);
    }
}

#[test]
fn units_are_the_sanctioned_ones() {
    let units = values("unit");
    assert_eq!(units.len(), 45);
    assert_eq!(units.first().map(String::as_str), Some("acre"));
    assert_eq!(units.last().map(String::as_str), Some("year"));
}

/// Each simple-digit numbering system in every formatter that writes numbers, with the locale's
/// symbols (CLDR: a system the locale has no symbols for uses its `latn` ones), as in Node 22.
#[test]
fn numbering_systems_in_every_formatter() {
    use torso_format::{
        DurationFormat, DurationFormatOptions, DurationRecord, RelativeTimeFormat,
        RelativeTimeFormatOptions,
    };
    let nf = |tag: &str| {
        NumberFormat::new(&[tag.into()], &NumberFormatOptions::default())
            .unwrap()
            .format(&NumberInput::Float(-1_234_567.891))
            .unwrap()
    };
    assert_eq!(nf("en-u-nu-mathbold"), "-𝟏,𝟐𝟑𝟒,𝟓𝟔𝟕.𝟖𝟗𝟏");
    assert_eq!(nf("en-u-nu-fullwide"), "-１,２３４,５６７.８９１");
    assert_eq!(nf("de-u-nu-adlm"), "-𞥑.𞥒𞥓𞥔.𞥕𞥖𞥗,𞥘𞥙𞥑");
    // ar has no `bali` symbols, so its Latin ones (with the LRM), not its Arabic ones.
    assert_eq!(nf("ar-u-nu-bali"), "\u{200e}-᭑,᭒᭓᭔,᭕᭖᭗.᭘᭙᭑");
    assert_eq!(nf("ar-EG"), "\u{61c}-١٬٢٣٤٬٥٦٧٫٨٩١");
    assert_eq!(nf("ar-u-nu-latn"), "\u{200e}-1,234,567.891");
    assert_eq!(nf("hi-u-nu-tamldec"), "-௧௨,௩௪,௫௬௭.௮௯௧");
    // Algorithmic systems fall back to the locale's own.
    assert_eq!(nf("en-u-nu-roman"), "-1,234,567.891");
    let option = NumberFormat::new(
        &["en".into()],
        &NumberFormatOptions {
            numbering_system: Some("mathbold".into()),
            style: Some("percent".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(option.format(&NumberInput::Float(0.25)).unwrap(), "𝟐𝟓%");
    assert_eq!(option.resolved_options().numbering_system, "mathbold");

    let date = DateTimeFormat::new(
        &["en-u-nu-mathbold".into()],
        &DateTimeFormatOptions {
            time_zone: Some("UTC".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(date.format(0.0).unwrap(), "𝟏/𝟏/𝟏𝟗𝟕𝟎");
    assert_eq!(date.resolved_options().numbering_system, "mathbold");

    let rtf = |tag: &str| {
        RelativeTimeFormat::new(&[tag.into()], &RelativeTimeFormatOptions::default())
            .unwrap()
            .format(&NumberInput::Float(-12.0), "day")
            .unwrap()
    };
    assert_eq!(rtf("en-u-nu-mathbold"), "𝟏𝟐 days ago");
    assert_eq!(rtf("de-u-nu-adlm"), "vor 𞥑𞥒 Tagen");

    let duration = DurationFormat::new(
        &["en-u-nu-fullwide".into()],
        &DurationFormatOptions {
            style: Some("digital".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let d = DurationRecord {
        hours: 1.0,
        minutes: 2.0,
        seconds: 3.0,
        ..Default::default()
    };
    assert_eq!(duration.format(&d).unwrap(), "１:０２:０３");
}
