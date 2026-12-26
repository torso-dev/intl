//! `Intl.DateTimeFormat` beyond ICU4X: hour cycles, flexible day periods, the full ECMAScript
//! time range, `formatRange`, `formatToParts` types and `resolvedOptions`.
//!
//! Outputs are pinned. Unless a comment says otherwise each one matches Node 22 (ICU 78,
//! CLDR 48); where CLDR 49 changed the data, or this engine deliberately differs, the comment says
//! so.

use torso_format::{DateTimeFormat, DateTimeFormatOptions, FormatError};

#[allow(clippy::unnecessary_wraps)]
fn s(v: &str) -> Option<String> {
    Some(v.to_owned())
}

/// Options in `Intl` spelling: `"hour=numeric;hourCycle=h24"`, in UTC unless `timeZone` is set.
fn opts(spec: &str) -> DateTimeFormatOptions {
    let mut o = DateTimeFormatOptions {
        time_zone: s("UTC"),
        ..Default::default()
    };
    for kv in spec.split(';').filter(|kv| !kv.is_empty()) {
        let (k, v) = kv.split_once('=').unwrap();
        let v = s(v);
        match k {
            "timeZone" => o.time_zone = v,
            "hour12" => o.hour12 = Some(v.as_deref() == Some("true")),
            "hourCycle" => o.hour_cycle = v,
            "dateStyle" => o.date_style = v,
            "timeStyle" => o.time_style = v,
            "weekday" => o.weekday = v,
            "era" => o.era = v,
            "year" => o.year = v,
            "month" => o.month = v,
            "day" => o.day = v,
            "dayPeriod" => o.day_period = v,
            "hour" => o.hour = v,
            "minute" => o.minute = v,
            "second" => o.second = v,
            "fractionalSecondDigits" => o.fractional_second_digits = v.and_then(|n| n.parse().ok()),
            "timeZoneName" => o.time_zone_name = v,
            "calendar" => o.calendar = v,
            "numberingSystem" => o.numbering_system = v,
            _ => panic!("unknown option {k}"),
        }
    }
    o
}

fn dtf(locale: &str, spec: &str) -> DateTimeFormat {
    DateTimeFormat::new(&[locale.to_owned()], &opts(spec)).unwrap()
}

fn fmt(locale: &str, spec: &str, ms: f64) -> String {
    dtf(locale, spec).format(ms).unwrap()
}

/// `type:value` parts, joined by `|`.
fn parts(locale: &str, spec: &str, ms: f64) -> String {
    dtf(locale, spec)
        .format_to_parts(ms)
        .unwrap()
        .iter()
        .map(|p| format!("{}:{}", p.kind, p.value))
        .collect::<Vec<_>>()
        .join("|")
}

fn range(locale: &str, spec: &str, a: f64, b: f64) -> String {
    dtf(locale, spec).format_range(a, b).unwrap()
}

/// `type:value:source` parts of a range, joined by `|`.
fn range_parts(locale: &str, spec: &str, a: f64, b: f64) -> String {
    dtf(locale, spec)
        .format_range_to_parts(a, b)
        .unwrap()
        .iter()
        .map(|p| {
            format!(
                "{}:{}:{}",
                p.kind,
                p.value,
                p.source.as_deref().unwrap_or("")
            )
        })
        .collect::<Vec<_>>()
        .join("|")
}

const H: f64 = 3_600_000.0;
const D: f64 = 86_400_000.0;
/// 2025-12-10T15:45:00.123Z
const T: f64 = 1_765_381_500_123.0;
/// 2026-01-10T10:00:00Z
const R: f64 = 1_768_039_200_000.0;

#[test]
fn hour_cycles() {
    // h24: ICU4X has no `k`, so hour 0 is written as 24.
    assert_eq!(fmt("en-US", "hour=numeric;hourCycle=h24", 0.0), "24");
    assert_eq!(
        fmt("en-US", "hour=numeric;minute=numeric;hourCycle=h24", 0.0),
        "24:00"
    );
    assert_eq!(fmt("en-US", "timeStyle=short;hourCycle=h24", 0.0), "24:00");
    assert_eq!(
        fmt(
            "en-US",
            "hour=numeric;minute=numeric;hourCycle=h24",
            13.0 * H
        ),
        "13:00"
    );
    assert_eq!(
        fmt("ar-EG", "hour=numeric;minute=numeric;hourCycle=h24", 0.0),
        "٢٤:٠٠"
    );
    assert_eq!(fmt("en-US-u-hc-h24", "hour=numeric", 0.0), "24");
    // h11
    assert_eq!(
        fmt("en-US", "hour=numeric;hourCycle=h11", 0.0),
        "0\u{202f}AM"
    );
    assert_eq!(
        fmt("en-US", "timeStyle=short;hourCycle=h11", 0.0),
        "0:00\u{202f}AM"
    );
    assert_eq!(
        fmt("en-US", "hour=numeric;hourCycle=h11", 12.0 * H),
        "0\u{202f}PM"
    );
    // hour12 overrides hourCycle and picks the locale's own 12- or 24-hour cycle.
    assert_eq!(fmt("ja-JP", "hour=numeric;hour12=true", 0.0), "午前0時");
    assert_eq!(fmt("ja", "hour=numeric;hour12=true", 0.0), "午前12時");
    assert_eq!(
        fmt("en-US", "hour=numeric;hour12=false;hourCycle=h24", 0.0),
        "00"
    );
    assert_eq!(
        fmt("en-US", "hour=numeric;hour12=true;hourCycle=h23", 0.0),
        "12\u{202f}AM"
    );

    let cycle = |locale: &str, spec: &str| {
        let r = dtf(locale, spec).resolved_options().clone();
        (r.hour_cycle, r.hour12, r.hour, r.locale)
    };
    assert_eq!(
        cycle("en-US", "hour=numeric;hourCycle=h24"),
        (s("h24"), Some(false), s("2-digit"), "en-US".into())
    );
    assert_eq!(
        cycle("en-US", "hour=numeric;hourCycle=h11"),
        (s("h11"), Some(true), s("numeric"), "en-US".into())
    );
    assert_eq!(
        cycle("ja-JP", "hour=numeric;hour12=true"),
        (s("h11"), Some(true), s("numeric"), "ja-JP".into())
    );
    assert_eq!(
        cycle("en-US", "hour=numeric;hour12=false;hourCycle=h24"),
        (s("h23"), Some(false), s("2-digit"), "en-US".into())
    );
    // `-u-hc` stays in the locale only when it's the cycle used.
    assert_eq!(
        cycle("en-u-hc-h23", "hour=numeric;hourCycle=h23").3,
        "en-u-hc-h23"
    );
    assert_eq!(cycle("en-u-hc-h23", "hour=numeric;hourCycle=h12").3, "en");
    assert_eq!(cycle("en-US-u-hc-h24", "hour=numeric").0, s("h24"));
    // No hour shown: no hour cycle reported.
    assert_eq!(
        cycle("en-US", "dateStyle=short;hourCycle=h11"),
        (None, None, None, "en-US".into())
    );
    assert!(matches!(
        DateTimeFormat::new(&["en".into()], &opts("hour=numeric;hourCycle=h25")),
        Err(FormatError::Range(_))
    ));
}

#[test]
fn flexible_day_periods() {
    let short = "hour=numeric;dayPeriod=short";
    assert_eq!(fmt("en-US", short, 0.0), "12 in the morning");
    assert_eq!(fmt("en-US", short, 12.0 * H), "12 noon");
    assert_eq!(fmt("en-US", short, 15.0 * H), "3 in the afternoon");
    assert_eq!(fmt("en-US", short, 18.0 * H), "6 in the evening");
    assert_eq!(fmt("en-US", short, 21.0 * H), "9 at night");
    // Noon only at exactly 12:00 as shown.
    assert_eq!(
        fmt(
            "en-US",
            "hour=numeric;minute=numeric;dayPeriod=long",
            12.0 * H + 60_000.0
        ),
        "12:01 in the afternoon"
    );
    assert_eq!(fmt("en-US", "dayPeriod=narrow", 12.0 * H), "n");
    assert_eq!(fmt("en-US", "dayPeriod=long", 15.0 * H), "in the afternoon");
    assert_eq!(fmt("fr", "dayPeriod=long", 15.0 * H), "de l’après-midi");
    assert_eq!(fmt("de", "dayPeriod=long", 15.0 * H), "nachmittags");
    // The locale's Bh pattern: de "h 'Uhr' B", ja "BK時".
    assert_eq!(
        fmt("de", "hour=numeric;dayPeriod=short;hour12=true", 15.0 * H),
        "3 Uhr nachm."
    );
    assert_eq!(
        fmt(
            "ja-JP",
            "hour=numeric;dayPeriod=short;hour12=true",
            15.0 * H
        ),
        "昼3時"
    );
    // A 24-hour clock has no day period.
    assert_eq!(
        fmt(
            "en-US",
            "hour=numeric;dayPeriod=short;hour12=false",
            15.0 * H
        ),
        "15"
    );
    assert_eq!(fmt("de", short, 15.0 * H), "15 Uhr");
    assert_eq!(
        fmt(
            "en-US",
            "weekday=long;hour=numeric;dayPeriod=short",
            15.0 * H
        ),
        "Thursday 3 in the afternoon"
    );
    assert_eq!(
        parts(
            "en",
            "hour=numeric;minute=numeric;second=numeric;fractionalSecondDigits=2;dayPeriod=short",
            15.0 * H
        ),
        "hour:3|literal::|minute:00|literal::|second:00|literal:.|fractionalSecond:00|literal: |dayPeriod:in the afternoon"
    );
    assert_eq!(
        parts(
            "en",
            "hour=numeric;dayPeriod=short;timeZoneName=short",
            15.0 * H
        ),
        "hour:3|literal: |dayPeriod:in the afternoon|literal: |timeZoneName:UTC"
    );

    let resolved = |locale: &str, spec: &str| {
        let r = dtf(locale, spec).resolved_options().clone();
        (r.day_period, r.hour, r.hour_cycle)
    };
    assert_eq!(
        resolved("en-US", short),
        (s("short"), s("numeric"), s("h12"))
    );
    assert_eq!(resolved("en-US", "dayPeriod=long"), (s("long"), None, None));
    assert_eq!(resolved("de", short), (None, s("2-digit"), s("h23")));
}

#[test]
fn full_ecmascript_range() {
    assert_eq!(fmt("en", "", 8.64e15), "9/13/275760");
    // Node gives "4/20/271822": ICU4X shows the era where the year needs it.
    assert_eq!(fmt("en", "", -8.64e15), "4/20/271822 BC");
    // Past the tz database the zone's own rules continue: New York's DST in 275760 (Node names
    // the zone "GMT-04:00"), its local mean time in 271822 BC (as Node).
    assert_eq!(
        fmt(
            "en",
            "dateStyle=full;timeStyle=full;timeZone=America/New_York",
            8.64e15
        ),
        "Friday, September 12, 275760 at 8:00:00\u{202f}PM Eastern Daylight Time"
    );
    assert_eq!(
        fmt(
            "en",
            "dateStyle=full;timeStyle=full;timeZone=America/New_York",
            -8.64e15
        ),
        "Monday, April 19, 271822 BC at 7:03:58\u{202f}PM GMT-04:56:02"
    );
    assert_eq!(
        fmt("en", "timeStyle=long;timeZone=Europe/London", -8.64e15),
        "11:58:45\u{202f}PM GMT-0:01:15"
    );
    let f = dtf("en", "");
    for ms in [8.64e15 + 1.0, -8.64e15 - 1.0, f64::NAN, f64::INFINITY] {
        assert!(matches!(f.format(ms), Err(FormatError::Range(_))), "{ms}");
        assert!(
            matches!(f.format_range(0.0, ms), Err(FormatError::Range(_))),
            "{ms}"
        );
    }
}

#[test]
fn era_and_cyclic_years_follow_cldr_patterns() {
    // CLDR's th Buddhist full pattern has G ("EEEEที่ d MMMM G y"); ICU4X's "Auto" year hid it.
    assert_eq!(
        fmt("th-TH", "dateStyle=full", T),
        "วันพุธที่ 10 ธันวาคม พ.ศ. 2568"
    );
    assert_eq!(fmt("th-TH", "dateStyle=long", T), "10 ธันวาคม 2568");
    // CLDR's Chinese long pattern shows the cyclic year ("rU年MMMd"); ICU4X's skeleton didn't.
    assert_eq!(
        fmt("zh-u-ca-chinese", "dateStyle=long", T),
        "2025乙巳年十月廿一"
    );
    assert_eq!(
        parts("zh-u-ca-chinese", "dateStyle=long", T),
        "relatedYear:2025|yearName:乙巳|literal:年|month:十月|day:廿一"
    );
    assert_eq!(
        fmt("ko-u-ca-dangi", "dateStyle=long", T),
        "을사년 10월 21일"
    );
    assert_eq!(
        fmt("fr-u-ca-chinese", "dateStyle=long", T),
        "21 shíyuè yi-si"
    );
    assert_eq!(
        fmt("en-u-ca-chinese", "dateStyle=long", T),
        "Tenth Month 21, 2025(yi-si)"
    );
    // CLDR 49 changed en-IN's AM/PM to uppercase (CLDR 48 and Node: "3:45 pm").
    assert_eq!(fmt("en-IN", "timeStyle=short", T), "3:45\u{202f}PM");
}

#[test]
fn part_types() {
    assert_eq!(
        parts(
            "en",
            "hour=numeric;minute=numeric;second=numeric;fractionalSecondDigits=3;timeZoneName=short",
            T
        ),
        "hour:3|literal::|minute:45|literal::|second:00|literal:.|fractionalSecond:123|literal:\u{202f}|dayPeriod:PM|literal: |timeZoneName:UTC"
    );
    assert_eq!(
        parts("en", "year=numeric;era=short", T),
        "year:2025|literal: |era:AD"
    );
    assert_eq!(
        parts("zh-u-ca-chinese", "year=numeric", T),
        "relatedYear:2025|yearName:乙巳|literal:年"
    );
}

#[test]
fn resolved_options() {
    let r = dtf("en", "").resolved_options().clone();
    assert_eq!(
        (r.year, r.month, r.day, r.hour, r.hour_cycle),
        (s("numeric"), s("numeric"), s("numeric"), None, None)
    );
    // The default numbering system is the locale's.
    assert_eq!(dtf("ar-EG", "").resolved_options().numbering_system, "arab");
    // A Chinese-calendar year is a related year and a cyclic name, not `year`.
    assert_eq!(
        dtf("zh-u-ca-chinese", "year=numeric")
            .resolved_options()
            .year,
        None
    );
    let r = dtf("en", "dateStyle=short;timeStyle=short")
        .resolved_options()
        .clone();
    assert_eq!(
        (r.hour_cycle, r.hour12, r.date_style, r.time_style, r.hour),
        (s("h12"), Some(true), s("short"), s("short"), None)
    );
    let r = dtf(
        "en",
        "weekday=short;hour=2-digit;minute=numeric;second=numeric;fractionalSecondDigits=1;timeZoneName=shortGeneric",
    )
    .resolved_options()
    .clone();
    assert_eq!(
        (
            r.weekday,
            r.hour,
            r.minute,
            r.second,
            r.fractional_second_digits,
            r.time_zone_name
        ),
        (
            s("short"),
            s("2-digit"),
            s("2-digit"),
            s("2-digit"),
            Some(1),
            s("shortGeneric")
        )
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn ranges() {
    let ymd = "month=short;day=numeric;year=numeric";
    assert_eq!(
        range("en-US", ymd, R, R + 10.0 * D),
        "Jan 10\u{2009}–\u{2009}20, 2026"
    );
    assert_eq!(
        range_parts("en-US", ymd, R, R + 10.0 * D),
        "month:Jan:shared|literal: :shared|day:10:startRange|literal:\u{2009}–\u{2009}:shared|day:20:endRange|literal:, :shared|year:2026:shared"
    );
    let hm = "hour=numeric;minute=numeric";
    assert_eq!(
        range("en-US", hm, R, R + 1.5 * H),
        "10:00\u{2009}–\u{2009}11:30\u{202f}AM"
    );
    assert_eq!(
        range_parts("en-US", hm, R, R + 1.5 * H),
        "hour:10:startRange|literal:::startRange|minute:00:startRange|literal:\u{2009}–\u{2009}:shared|hour:11:endRange|literal:::endRange|minute:30:endRange|literal:\u{202f}:shared|dayPeriod:AM:shared"
    );
    assert_eq!(
        range("en-US", hm, R, R + 3.5 * H),
        "10:00\u{202f}AM\u{2009}–\u{2009}1:30\u{202f}PM"
    );
    let dt = "dateStyle=medium;timeStyle=short";
    assert_eq!(
        range("en-US", dt, R, R + H),
        "Jan 10, 2026, 10:00\u{2009}–\u{2009}11:00\u{202f}AM"
    );
    assert_eq!(
        range_parts("en-US", dt, R, R + H),
        "month:Jan:shared|literal: :shared|day:10:shared|literal:, :shared|year:2026:shared|literal:, :shared|hour:10:startRange|literal:::startRange|minute:00:startRange|literal:\u{2009}–\u{2009}:shared|hour:11:endRange|literal:::endRange|minute:00:endRange|literal:\u{202f}:shared|dayPeriod:AM:shared"
    );
    assert_eq!(
        range("en-US", dt, R, R + D),
        "Jan 10, 2026, 10:00\u{202f}AM\u{2009}–\u{2009}Jan 11, 2026, 10:00\u{202f}AM"
    );
    assert_eq!(
        range("en-US", "dateStyle=long", R, R + 40.0 * D),
        "January 10\u{2009}–\u{2009}February 19, 2026"
    );
    assert_eq!(
        range("en-US", "dateStyle=long", R, R + 400.0 * D),
        "January 10, 2026\u{2009}–\u{2009}February 14, 2027"
    );
    assert_eq!(
        range("de", "dateStyle=medium", R, R + 5.0 * D),
        "10.–15.01.2026"
    );
    assert_eq!(
        range("ja", "dateStyle=full", R, R + 2.0 * D),
        "2026/01/10(土曜日)～2026/01/12(月曜日)"
    );
    // CLDR 49 changed ru's range dash to an em dash (CLDR 48 and Node: "10–13 янв. 2026 г.").
    assert_eq!(
        range("ru", "dateStyle=medium", R, R + 3.0 * D),
        "10—13 янв. 2026\u{202f}г."
    );
    // Equal in every shown field: one date, all shared.
    assert_eq!(
        range_parts("en-US", "month=long;day=numeric", R, R + H),
        "month:January:shared|literal: :shared|day:10:shared"
    );
    // Dates the format doesn't show still differ: the date or year is added, as in ICU.
    assert_eq!(
        range("en-US", "timeStyle=short", R, R + 3.0 * D),
        "1/10/2026, 10:00\u{202f}AM\u{2009}–\u{2009}1/13/2026, 10:00\u{202f}AM"
    );
    assert_eq!(
        range("en-US", "month=short;day=numeric", R, R + 400.0 * D),
        "Jan 10, 2026\u{2009}–\u{2009}Feb 14, 2027"
    );
    // Hour cycles, day periods and zones work in ranges too.
    assert_eq!(
        range(
            "en-US",
            "hour=numeric;hourCycle=h24",
            R - 10.0 * H,
            R - 8.0 * H
        ),
        "24\u{2009}–\u{2009}02"
    );
    assert_eq!(
        range("en-US", "hour=numeric;dayPeriod=short", R, R + 3.0 * H),
        "10 in the morning\u{2009}–\u{2009}1 in the afternoon"
    );
    assert_eq!(
        range(
            "en-US",
            "hour=numeric;minute=numeric;dayPeriod=short",
            R + 3.0 * H,
            R + 9.0 * H
        ),
        "1:00\u{2009}–\u{2009}7:00 in the evening"
    );
    assert_eq!(
        range(
            "en-US",
            "hour=numeric;minute=numeric;timeZoneName=short;timeZone=America/New_York",
            R,
            R + H
        ),
        "5:00\u{2009}–\u{2009}6:00\u{202f}AM EST"
    );
    // The end may come first.
    assert_eq!(
        range("en-US", "dateStyle=medium", R + 5.0 * D, R),
        "Jan 15\u{2009}–\u{2009}10, 2026"
    );
    // Other calendars: both dates whole (CLDR's intervalFormats are Gregorian).
    assert_eq!(
        range("en-u-ca-hebrew", "dateStyle=medium", R, R + 3.0 * D),
        "21 Tevet 5786\u{2009}–\u{2009}24 Tevet 5786"
    );
}

#[test]
fn hostile_dates_never_panic() {
    let calendars = [
        "gregory",
        "buddhist",
        "chinese",
        "coptic",
        "dangi",
        "ethiopic",
        "ethioaa",
        "hebrew",
        "indian",
        "islamic-civil",
        "islamic-tbla",
        "islamic-umalqura",
        "iso8601",
        "japanese",
        "persian",
        "roc",
        // Not ECMA-402 calendars, or aliases.
        "islamic",
        "islamic-rgsa",
        "islamicc",
        "ethiopic-amete-alem",
    ];
    let specs = [
        "",
        "dateStyle=full;timeStyle=full;timeZone=America/New_York",
        "era=long;year=numeric;month=long;day=numeric;weekday=long",
        "hour=numeric;dayPeriod=narrow;hourCycle=h11",
        "dayPeriod=long",
        "hour=numeric;minute=numeric;hourCycle=h24;timeZoneName=longGeneric;timeZone=Australia/Lord_Howe",
        // Formats written from CLDR patterns or joined from a date and a time.
        "year=numeric;hour=numeric;timeZoneName=long;timeZone=America/New_York",
        "weekday=narrow;hour=2-digit;minute=2-digit;second=2-digit;hourCycle=h24",
        "era=narrow;month=narrow;hour=numeric;fractionalSecondDigits=3;numberingSystem=mathbold",
        "year=2-digit;timeZoneName=shortOffset;numberingSystem=adlm",
        "dateStyle=short;timeStyle=full;hourCycle=h11;numberingSystem=fullwide",
        "minute=numeric;second=numeric",
    ];
    let extremes = [
        8.64e15,
        -8.64e15,
        -0.0,
        0.0,
        253_402_300_800_000.0,
        -62_198_755_200_000.0,
        f64::NAN,
    ];
    for ca in calendars {
        for spec in specs {
            let spec = format!("{spec};calendar={ca}");
            let Ok(f) = DateTimeFormat::new(&["en".into()], &opts(spec.trim_start_matches(';')))
            else {
                continue;
            };
            for &a in &extremes {
                let r = std::panic::catch_unwind(|| {
                    let _ = f.format(a);
                    let _ = f.format_to_parts(a);
                    for &b in &extremes {
                        let _ = f.format_range_to_parts(a, b);
                    }
                });
                assert!(r.is_ok(), "panicked: {ca} {spec} {a}");
            }
        }
    }
}

#[test]
fn abbreviated_months_follow_cldr_skeletons() {
    // ICU4X maps `month: "short"` to its medium length, which is numeric in some locales; Intl
    // uses CLDR's `yMMMd`-style skeletons. 2023-11-14T22:13:20Z.
    let t = 1_700_000_000_000.0;
    let ymd = "year=numeric;month=short;day=numeric";
    assert_eq!(fmt("ja", ymd, t), "2023年11月14日");
    assert_eq!(fmt("ja", "year=numeric;month=short", t), "2023年11月");
    assert_eq!(fmt("ko", ymd, t), "2023년 11월 14일");
    assert_eq!(fmt("zh", ymd, t), "2023年11月14日");
    assert_eq!(fmt("de", ymd, t), "14. Nov. 2023");
    assert_eq!(fmt("de", "year=numeric;month=short", t), "Nov. 2023");
    assert_eq!(
        fmt(
            "de",
            "weekday=short;year=numeric;month=short;day=numeric",
            t
        ),
        "Di., 14. Nov. 2023"
    );
    assert_eq!(fmt("ar", ymd, t), "14 نوفمبر 2023");
    assert_eq!(fmt("en", ymd, t), "Nov 14, 2023");
    // Where CLDR's skeleton pattern is numeric, so is Intl's.
    assert_eq!(fmt("fi", ymd, t), "14.11.2023");
    assert_eq!(fmt("cs", ymd, t), "14. 11. 2023");
    assert_eq!(fmt("fi", "year=numeric;month=short", t), "marras 2023");
    assert_eq!(
        dtf("ja", ymd).resolved_options().month.as_deref(),
        Some("numeric")
    );
    assert_eq!(
        dtf("de", ymd).resolved_options().month.as_deref(),
        Some("short")
    );
}

#[test]
#[allow(clippy::too_many_lines)] // A table of pinned outputs.
fn component_bags_join_date_and_time_as_icu_does() {
    // ICU's pattern generator matches a weekday with a time to CLDR's own pattern (`Ehm`) and
    // otherwise writes the date and the time each alone, joined by the date length's
    // `dateTimeFormats` glue. ICU4X's field sets have no year with an hour (it adds a month and a
    // day), and joined these with a fixed glue: de `{weekday, hour}` was "Samstag, 10 AM".
    // 2026-01-10T10:00Z, a Saturday; ranges to 11:00. Each matches Node 22 unless noted.
    // A weekday and an hour alone: the locale's 24-hour clock, joined by its glue.
    assert_eq!(fmt("de", "weekday=long;hour=numeric", R), "Samstag, 10 Uhr");
    assert_eq!(
        range("de", "weekday=long;hour=numeric", R, R + H),
        "Samstag, 10–11 Uhr"
    );
    assert_eq!(fmt("en-GB", "weekday=long;hour=numeric", R), "Saturday, 10");
    assert_eq!(
        range("en-GB", "weekday=long;hour=numeric", R, R + H),
        "Saturday, 10–11"
    );
    // CLDR's `Eh` pattern; a range is the weekday once, then the hours.
    assert_eq!(
        fmt("en", "weekday=long;hour=numeric", R),
        "Saturday 10\u{202f}AM"
    );
    assert_eq!(
        range("en", "weekday=long;hour=numeric", R, R + H),
        "Saturday, 10\u{2009}–\u{2009}11\u{202f}AM"
    );
    assert_eq!(
        fmt("en", "weekday=long;hour=numeric;minute=numeric", R),
        "Saturday 10:00\u{202f}AM"
    );
    assert_eq!(
        range("en", "weekday=long;hour=numeric;minute=numeric", R, R + H),
        "Saturday, 10:00\u{2009}–\u{2009}11:00\u{202f}AM"
    );
    assert_eq!(
        fmt(
            "en",
            "weekday=short;hour=numeric;minute=numeric;second=numeric",
            R
        ),
        "Sat 10:00:00\u{202f}AM"
    );
    assert_eq!(
        range(
            "en",
            "weekday=short;hour=numeric;minute=numeric;second=numeric",
            R,
            R + H
        ),
        "Sat, 10:00:00\u{202f}AM\u{2009}–\u{2009}11:00:00\u{202f}AM"
    );
    // No field set has a year and an hour: the year, then the hour.
    assert_eq!(fmt("de", "year=numeric;hour=numeric", R), "2026, 10 Uhr");
    assert_eq!(
        range("de", "year=numeric;hour=numeric", R, R + H),
        "2026, 10–11 Uhr"
    );
    assert_eq!(
        fmt("en", "era=short;year=numeric;hour=numeric", R),
        "2026 AD, 10\u{202f}AM"
    );
    assert_eq!(
        range("en", "era=short;year=numeric;hour=numeric", R, R + H),
        "2026 AD, 10\u{2009}–\u{2009}11\u{202f}AM"
    );
    assert_eq!(
        fmt(
            "en",
            "month=numeric;year=numeric;hour=numeric;minute=numeric",
            R
        ),
        "1/2026, 10:00\u{202f}AM"
    );
    assert_eq!(
        range(
            "en",
            "month=numeric;year=numeric;hour=numeric;minute=numeric",
            R,
            R + H
        ),
        "1/2026, 10:00\u{2009}–\u{2009}11:00\u{202f}AM"
    );
    // A date and a zone without a time.
    assert_eq!(
        fmt(
            "en",
            "year=numeric;timeZoneName=long;timeZone=America/New_York",
            R
        ),
        "2026, Eastern Standard Time"
    );
    assert_eq!(
        range(
            "en",
            "year=numeric;timeZoneName=long;timeZone=America/New_York",
            R,
            R + H
        ),
        "2026, Eastern Standard Time"
    );
    assert_eq!(
        fmt(
            "en",
            "year=numeric;month=numeric;day=numeric;timeZoneName=long",
            R
        ),
        "1/10/2026, Coordinated Universal Time"
    );
    assert_eq!(
        range(
            "en",
            "year=numeric;month=numeric;day=numeric;timeZoneName=long",
            R,
            R + H
        ),
        "1/10/2026, Coordinated Universal Time"
    );
    assert_eq!(
        fmt("en", "weekday=long;hour=numeric;timeZoneName=short", R),
        "Saturday, 10\u{202f}AM UTC"
    );
    assert_eq!(
        range(
            "en",
            "weekday=long;hour=numeric;timeZoneName=short",
            R,
            R + H
        ),
        "Saturday, 10\u{2009}–\u{2009}11\u{202f}AM UTC"
    );
    // Long dates take the `atTime` glue; ranges the medium one.
    assert_eq!(
        fmt(
            "en",
            "year=numeric;month=long;day=numeric;hour=numeric;minute=numeric",
            R
        ),
        "January 10, 2026 at 10:00\u{202f}AM"
    );
    assert_eq!(
        range(
            "en",
            "year=numeric;month=long;day=numeric;hour=numeric;minute=numeric",
            R,
            R + H
        ),
        "January 10, 2026, 10:00\u{2009}–\u{2009}11:00\u{202f}AM"
    );
    assert_eq!(
        fmt(
            "de",
            "year=numeric;month=long;day=numeric;hour=numeric;minute=numeric",
            R
        ),
        "10. Januar 2026 um 10:00"
    );
    assert_eq!(
        range(
            "de",
            "year=numeric;month=long;day=numeric;hour=numeric;minute=numeric",
            R,
            R + H
        ),
        "10. Januar 2026, 10:00–11:00 Uhr"
    );
    assert_eq!(
        fmt(
            "en",
            "year=numeric;month=short;day=numeric;hour=numeric;minute=numeric",
            R
        ),
        "Jan 10, 2026, 10:00\u{202f}AM"
    );
    assert_eq!(
        range(
            "en",
            "year=numeric;month=short;day=numeric;hour=numeric;minute=numeric",
            R,
            R + H
        ),
        "Jan 10, 2026, 10:00\u{2009}–\u{2009}11:00\u{202f}AM"
    );
    // CLDR 49 dropped fr's `H` pattern's "h" ("HH"); Node (CLDR 48) has "10 h".
    assert_eq!(fmt("fr", "day=numeric;hour=numeric", R), "10 10");
    assert_eq!(
        range("fr", "day=numeric;hour=numeric", R, R + H),
        "10, 10\u{2009}–\u{2009}11"
    );
    assert_eq!(fmt("ja", "weekday=short;hour=numeric", R), "土 10時");
    assert_eq!(
        range("ja", "weekday=short;hour=numeric", R, R + H),
        "土 10時～11時"
    );
    assert_eq!(
        fmt(
            "ko",
            "year=numeric;month=short;day=numeric;hour=numeric;minute=numeric",
            R
        ),
        "2026년 1월 10일 오전 10:00"
    );
    assert_eq!(
        range(
            "ko",
            "year=numeric;month=short;day=numeric;hour=numeric;minute=numeric",
            R,
            R + H
        ),
        "2026년 1월 10일 오전 10:00~11:00"
    );
    let f = dtf("de", "weekday=long;hour=numeric");
    assert_eq!(f.resolved_options().hour_cycle.as_deref(), Some("h23"));
    assert_eq!(f.resolved_options().weekday.as_deref(), Some("long"));
    assert_eq!(f.resolved_options().hour.as_deref(), Some("2-digit"));
    assert_eq!(
        parts("de", "year=numeric;hour=numeric", R),
        "year:2026|literal:, |hour:10|literal: Uhr"
    );
    assert_eq!(
        range_parts("en-GB", "weekday=long;hour=numeric", R, R + H),
        "weekday:Saturday:shared|literal:, :shared|hour:10:startRange|literal:\u{2013}:shared|hour:11:endRange"
    );
    // Different days: both whole.
    assert_eq!(
        range("de", "year=numeric;hour=numeric", R, R + 400.0 * D),
        "2026, 10 Uhr\u{2009}\u{2013}\u{2009}2027, 10 Uhr"
    );
    assert_eq!(
        fmt(
            "de",
            "year=numeric;hour=numeric;hourCycle=h24",
            R - 10.0 * H
        ),
        "2026, 24 Uhr"
    );
}

#[test]
#[allow(clippy::too_many_lines)] // A table of pinned outputs.
fn iso8601_calendar() {
    // 2026-01-10T10:00Z.
    // CLDR root's `iso8601` patterns with the locale's names and digits.
    assert_eq!(fmt("en-u-ca-iso8601", "dateStyle=short", R), "2026-01-10");
    // Node 22 (ICU 78) loses the month name here ("2026  10").
    assert_eq!(fmt("en-u-ca-iso8601", "dateStyle=medium", R), "2026 Jan 10");
    assert_eq!(
        fmt("en-u-ca-iso8601", "dateStyle=long", R),
        "2026 January 10"
    );
    assert_eq!(
        fmt("en-u-ca-iso8601", "dateStyle=full", R),
        "2026 January 10, Saturday"
    );
    assert_eq!(
        fmt("de-u-ca-iso8601", "dateStyle=full", R),
        "2026 Januar 10, Samstag"
    );
    // The locale's hour cycle, as Node: "10:00 AM" in en.
    assert_eq!(
        fmt("en-u-ca-iso8601", "timeStyle=short", R),
        "10:00\u{202f}AM"
    );
    assert_eq!(
        fmt("de-u-ca-iso8601", "timeStyle=full", R),
        "10:00:00 Koordinierte Weltzeit"
    );
    // Root's `{1} {0}` glue (Node uses the locale's, "2026-01-10, 10:00 AM").
    assert_eq!(
        fmt("en-u-ca-iso8601", "dateStyle=short;timeStyle=short", R),
        "2026-01-10 10:00\u{202f}AM"
    );
    assert_eq!(fmt("en-u-ca-iso8601", "", R), "2026-01-10");
    assert_eq!(fmt("ar-u-ca-iso8601", "dateStyle=short", R), "2026-01-10");
    assert_eq!(
        fmt("en-u-ca-iso8601-nu-mathbold", "dateStyle=short", R),
        "𝟐𝟎𝟐𝟔-𝟎𝟏-𝟏𝟎"
    );
    assert_eq!(
        fmt("en-u-ca-iso8601", "year=numeric;month=2-digit", R),
        "2026-01"
    );
    assert_eq!(
        fmt(
            "en-u-ca-iso8601",
            "year=numeric;month=short;day=numeric;weekday=short",
            R
        ),
        "2026 Jan 10, Sat"
    );
    assert_eq!(
        fmt("en-u-ca-iso8601", "month=long;day=numeric", R),
        "January 10"
    );
    assert_eq!(
        fmt(
            "en-u-ca-iso8601",
            "era=short;year=numeric;month=numeric;day=numeric",
            R
        ),
        "AD 2026-01-10"
    );
    assert_eq!(
        fmt(
            "en-u-ca-iso8601",
            "weekday=short;hour=numeric;minute=numeric",
            R
        ),
        "Sat 10:00\u{202f}AM"
    );
    assert_eq!(fmt("de-u-ca-iso8601", "hour=numeric", R), "10");
    assert_eq!(
        fmt(
            "en-u-ca-iso8601",
            "hour=numeric;minute=numeric;second=numeric;fractionalSecondDigits=2",
            R
        ),
        "10:00:00.00\u{202f}AM"
    );
    assert_eq!(
        fmt(
            "en-u-ca-iso8601",
            "year=numeric;month=numeric;day=numeric;hour=numeric;minute=numeric;timeZoneName=short",
            R
        ),
        "2026-01-10 10:00\u{202f}AM UTC"
    );
    assert_eq!(
        fmt(
            "ja-u-ca-iso8601",
            "hour=numeric;minute=numeric;hourCycle=h11",
            R
        ),
        "10:00\u{202f}午前"
    );
    assert_eq!(
        fmt("th-u-ca-iso8601", "dateStyle=long", R),
        "2026 มกราคม 10"
    );
    let f = dtf("en-u-ca-iso8601", "dateStyle=short");
    assert_eq!(f.resolved_options().calendar, "iso8601");
    assert_eq!(f.resolved_options().locale, "en-u-ca-iso8601");
    let f = dtf(
        "en",
        "calendar=iso8601;year=numeric;month=numeric;day=numeric",
    );
    assert_eq!(f.resolved_options().calendar, "iso8601");
    assert_eq!(f.resolved_options().month.as_deref(), Some("2-digit"));
    assert_eq!(f.resolved_options().day.as_deref(), Some("2-digit"));
    assert_eq!(
        parts("en-u-ca-iso8601", "dateStyle=short", R),
        "year:2026|literal:-|month:01|literal:-|day:10"
    );
    // A range writes both dates whole (root's interval formats aren't used).
    assert_eq!(
        range("en-u-ca-iso8601", "dateStyle=short", R, R + D),
        "2026-01-10\u{2009}\u{2013}\u{2009}2026-01-11"
    );
    // A time range across days shows the dates too.
    assert_eq!(
        range("de-u-ca-iso8601", "hour=numeric;minute=numeric", R, R + D),
        "2026-01-10 10:00\u{2009}\u{2013}\u{2009}2026-01-11 10:00"
    );
}
