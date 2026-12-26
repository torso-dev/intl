//! `Intl.DurationFormat`, pinned against CLDR 49. Node 22 has no `Intl.DurationFormat`; outputs
//! were cross-checked against the spec algorithm as run by `@formatjs/intl-durationformat` 0.13
//! over Node's `Intl.NumberFormat`/`Intl.ListFormat` (CLDR 48), which agree except where noted.

use torso_format::{DurationFormat, DurationFormatOptions, DurationRecord, FormatError};

#[allow(clippy::unnecessary_wraps)]
fn s(v: &str) -> Option<String> {
    Some(v.to_owned())
}

fn style(v: &str) -> DurationFormatOptions {
    DurationFormatOptions {
        style: s(v),
        ..Default::default()
    }
}

fn hms(h: f64, m: f64, sec: f64) -> DurationRecord {
    DurationRecord {
        hours: h,
        minutes: m,
        seconds: sec,
        ..Default::default()
    }
}

fn df(locale: &str, o: &DurationFormatOptions, d: &DurationRecord) -> String {
    DurationFormat::new(&[locale.to_owned()], o)
        .unwrap()
        .format(d)
        .unwrap()
}

#[test]
fn styles() {
    let d = hms(1.0, 2.0, 3.0);
    assert_eq!(df("en", &style("digital"), &d), "1:02:03");
    assert_eq!(
        df("en", &DurationFormatOptions::default(), &d),
        "1 hr, 2 min, 3 sec"
    );
    assert_eq!(df("en", &style("long"), &d), "1 hour, 2 minutes, 3 seconds");
    let long = DurationRecord {
        years: 1.0,
        months: 2.0,
        days: 3.0,
        hours: 4.0,
        ..Default::default()
    };
    assert_eq!(
        df("en", &style("long"), &long),
        "1 year, 2 months, 3 days, 4 hours"
    );
    let ms = DurationRecord {
        milliseconds: 4.0,
        ..hms(1.0, 2.0, 3.0)
    };
    assert_eq!(df("en", &style("narrow"), &ms), "1h 2m 3s 4ms");
    assert_eq!(df("en", &style("digital"), &ms), "1:02:03.004");
    assert_eq!(
        df("de", &style("long"), &d),
        "1 Stunde, 2 Minuten und 3 Sekunden"
    );
    assert_eq!(
        df("fr", &style("short"), &d),
        "1\u{202f}h, 2\u{a0}min et 3\u{202f}s"
    );
}

fn all_units() -> DurationRecord {
    DurationRecord {
        years: 1.0,
        months: 2.0,
        weeks: 3.0,
        days: 4.0,
        hours: 5.0,
        minutes: 6.0,
        seconds: 7.0,
        milliseconds: 8.0,
        microseconds: 9.0,
        nanoseconds: 10.0,
    }
}

#[test]
fn every_unit() {
    let d = all_units();
    assert_eq!(
        df("en", &style("long"), &d),
        "1 year, 2 months, 3 weeks, 4 days, 5 hours, 6 minutes, 7 seconds, 8 milliseconds, \
         9 microseconds, 10 nanoseconds"
    );
    assert_eq!(
        df("en", &style("short"), &d),
        "1 yr, 2 mths, 3 wks, 4 days, 5 hr, 6 min, 7 sec, 8 ms, 9 μs, 10 ns"
    );
    assert_eq!(
        df("en", &style("narrow"), &d),
        "1y 2m 3w 4d 5h 6m 7s 8ms 9μs 10ns"
    );
    assert_eq!(
        df("en", &style("digital"), &d),
        "1 yr, 2 mths, 3 wks, 4 days, 5:06:07.00800901"
    );
}

#[test]
fn digital() {
    let d = hms(1.0, 2.0, 3.0);
    // CLDR's durationUnit patterns: Danish and Finnish use a period.
    assert_eq!(df("da", &style("digital"), &d), "1.02.03");
    assert_eq!(df("fi", &style("digital"), &d), "1.02.03");
    assert_eq!(df("de", &style("digital"), &d), "1:02:03");
    let fd = |n: u32| DurationFormatOptions {
        style: s("digital"),
        fractional_digits: Some(n),
        ..Default::default()
    };
    let ms = DurationRecord {
        milliseconds: 456.0,
        ..d
    };
    assert_eq!(df("en", &fd(2), &ms), "1:02:03.45");
    assert_eq!(df("en", &fd(0), &ms), "1:02:03");
    assert_eq!(df("en", &fd(4), &d), "1:02:03.0000");
    assert_eq!(df("en", &style("digital"), &hms(0.0, 0.0, 0.0)), "0:00:00");
    assert_eq!(
        df("en", &style("digital"), &hms(123_456.0, 0.0, 0.0)),
        "123456:00:00"
    );
    let auto = DurationFormatOptions {
        style: s("digital"),
        hours_display: s("auto"),
        ..Default::default()
    };
    assert_eq!(df("en", &auto, &hms(0.0, 2.0, 3.0)), "02:03");
    let days = DurationRecord { days: 1.0, ..d };
    let numeric_hours = DurationFormatOptions {
        hours: s("numeric"),
        ..Default::default()
    };
    assert_eq!(df("en", &numeric_hours, &days), "1 day, 1:02:03");
    let numeric_seconds = DurationFormatOptions {
        style: s("long"),
        seconds: s("numeric"),
        ..Default::default()
    };
    assert_eq!(df("en", &numeric_seconds, &d), "1 hour, 2 minutes, 3");
    let arab = DurationFormatOptions {
        style: s("digital"),
        numbering_system: s("arab"),
        ..Default::default()
    };
    assert_eq!(df("en", &arab, &d), "١:٠٢:٠٣");
    let arab = DurationFormatOptions {
        style: s("long"),
        numbering_system: s("arab"),
        ..Default::default()
    };
    assert_eq!(df("en", &arab, &d), "١ hour, ٢ minutes, ٣ seconds");
}

#[test]
fn fractional_units() {
    let o = DurationFormatOptions {
        style: s("short"),
        milliseconds: s("numeric"),
        ..Default::default()
    };
    let d = DurationRecord {
        seconds: 3.0,
        milliseconds: 4.0,
        microseconds: 5.0,
        ..Default::default()
    };
    assert_eq!(df("en", &o, &d), "3.004005 sec");
    let o = DurationFormatOptions {
        style: s("long"),
        microseconds: s("numeric"),
        ..Default::default()
    };
    let d = DurationRecord {
        milliseconds: 4.0,
        microseconds: 5.0,
        nanoseconds: 6.0,
        ..Default::default()
    };
    assert_eq!(df("en", &o, &d), "4.005006 milliseconds");
    // Exact, even past a float's precision.
    let big = DurationRecord {
        seconds: 9_007_199_254.0,
        nanoseconds: 999_999_999.0,
        ..Default::default()
    };
    assert_eq!(
        df("en", &style("digital"), &big),
        "0:00:9007199254.999999999"
    );
}

#[test]
fn signs() {
    let neg = hms(-1.0, -2.0, -3.0);
    assert_eq!(df("en", &style("digital"), &neg), "-1:02:03");
    assert_eq!(
        df("en", &style("long"), &neg),
        "-1 hour, 2 minutes, 3 seconds"
    );
    let m = DurationRecord {
        minutes: -2.0,
        ..Default::default()
    };
    // Hours are shown as -0, carrying the duration's sign.
    assert_eq!(df("en", &style("digital"), &m), "-0:02:00");
    let o = DurationFormatOptions {
        style: s("long"),
        hours_display: s("always"),
        ..Default::default()
    };
    assert_eq!(df("en", &o, &m), "-0 hours, 2 minutes");
}

#[test]
fn display() {
    let five = DurationRecord {
        minutes: 5.0,
        ..Default::default()
    };
    let o = DurationFormatOptions {
        style: s("long"),
        years_display: s("always"),
        ..Default::default()
    };
    assert_eq!(df("en", &o, &five), "0 years, 5 minutes");
    assert_eq!(df("en", &style("long"), &DurationRecord::default()), "");
    assert_eq!(
        df("ja", &style("long"), &hms(1.0, 2.0, 3.0)),
        "1 時間 2 分 3 秒"
    );
    let d = DurationRecord {
        days: 1.0,
        hours: 2.0,
        ..Default::default()
    };
    assert_eq!(df("es", &style("long"), &d), "1 día y 2 horas");
}

#[test]
fn parts() {
    let f = DurationFormat::new(&["en".into()], &style("long")).unwrap();
    let parts: Vec<(String, String, Option<String>)> = f
        .format_to_parts(&hms(1.0, 2.0, 0.0))
        .unwrap()
        .into_iter()
        .map(|p| (p.kind, p.value, p.unit))
        .collect();
    let p = |k: &str, v: &str, u: Option<&str>| (k.to_owned(), v.to_owned(), u.map(str::to_owned));
    assert_eq!(
        parts,
        [
            p("integer", "1", Some("hour")),
            p("literal", " ", Some("hour")),
            p("unit", "hour", Some("hour")),
            p("literal", ", ", None),
            p("integer", "2", Some("minute")),
            p("literal", " ", Some("minute")),
            p("unit", "minutes", Some("minute")),
        ]
    );
    let f = DurationFormat::new(&["en".into()], &style("digital")).unwrap();
    let d = DurationRecord {
        milliseconds: 5.0,
        ..hms(1.0, 2.0, 3.0)
    };
    let kinds: Vec<(String, Option<String>)> = f
        .format_to_parts(&d)
        .unwrap()
        .into_iter()
        .map(|p| (p.kind, p.unit))
        .collect();
    let k = |k: &str, u: Option<&str>| (k.to_owned(), u.map(str::to_owned));
    assert_eq!(
        kinds,
        [
            k("integer", Some("hour")),
            k("literal", None),
            k("integer", Some("minute")),
            k("literal", None),
            k("integer", Some("second")),
            k("decimal", Some("second")),
            k("fraction", Some("second")),
        ]
    );
}

#[test]
fn resolved_options() {
    let f = DurationFormat::new(&["en".into()], &style("digital")).unwrap();
    let r = f.resolved_options();
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(pair(&r.locale, &r.numbering_system), pair("en", "latn"));
    assert_eq!(r.style, "digital");
    assert_eq!(pair(&r.years, &r.years_display), pair("short", "auto"));
    assert_eq!(pair(&r.hours, &r.hours_display), pair("numeric", "always"));
    assert_eq!(
        pair(&r.minutes, &r.minutes_display),
        pair("2-digit", "always")
    );
    assert_eq!(
        pair(&r.seconds, &r.seconds_display),
        pair("2-digit", "always")
    );
    // "fractional" reports as "numeric".
    assert_eq!(
        pair(&r.milliseconds, &r.milliseconds_display),
        pair("numeric", "auto")
    );
    assert_eq!(r.fractional_digits, None);
    let f =
        DurationFormat::new(&["en-u-nu-arab".into()], &DurationFormatOptions::default()).unwrap();
    let r = f.resolved_options();
    assert_eq!(
        pair(&r.locale, &r.numbering_system),
        pair("en-u-nu-arab", "arab")
    );
    let f = DurationFormat::new(&["de".into()], &DurationFormatOptions::default()).unwrap();
    let r = f.resolved_options();
    assert_eq!(r.style, "short");
    assert_eq!(pair(&r.hours, &r.hours_display), pair("short", "auto"));
}

#[test]
fn errors() {
    let new = |o: DurationFormatOptions| DurationFormat::new(&["en".into()], &o);
    let range = |o: DurationFormatOptions| matches!(new(o), Err(FormatError::Range(_)));
    assert!(range(style("bogus")));
    assert!(range(DurationFormatOptions {
        fractional_digits: Some(10),
        ..Default::default()
    }));
    assert!(range(DurationFormatOptions {
        years: s("numeric"),
        ..Default::default()
    }));
    // A unit after a numeric one must be numeric.
    assert!(range(DurationFormatOptions {
        hours: s("numeric"),
        minutes: s("long"),
        ..Default::default()
    }));
    assert!(range(DurationFormatOptions {
        seconds: s("numeric"),
        milliseconds: s("long"),
        ..Default::default()
    }));
    // Sub-second units under a numeric unit are fractional and can't be "always" displayed.
    assert!(range(DurationFormatOptions {
        milliseconds: s("numeric"),
        milliseconds_display: s("always"),
        ..Default::default()
    }));
    assert!(range(DurationFormatOptions {
        hours_display: s("sometimes"),
        ..Default::default()
    }));
    assert!(range(DurationFormatOptions {
        numbering_system: s("not a numbering system"),
        ..Default::default()
    }));

    let f = new(DurationFormatOptions::default()).unwrap();
    let bad = |d: DurationRecord| matches!(f.format(&d), Err(FormatError::Range(_)));
    assert!(bad(hms(1.0, -1.0, 0.0)));
    assert!(bad(hms(1.5, 0.0, 0.0)));
    assert!(bad(hms(f64::NAN, 0.0, 0.0)));
    assert!(bad(hms(f64::INFINITY, 0.0, 0.0)));
    let years = |y: f64| DurationRecord {
        years: y,
        ..Default::default()
    };
    assert!(bad(years(4_294_967_296.0)));
    assert!(f.format(&years(4_294_967_295.0)).is_ok());
    assert!(bad(hms(0.0, 0.0, 9_007_199_254_740_992.0)));
    assert!(f.format(&hms(0.0, 0.0, 9_007_199_254_740_991.0)).is_ok());
    assert!(bad(DurationRecord {
        days: 1e300,
        ..Default::default()
    }));
    assert!(bad(DurationRecord {
        nanoseconds: -1e25,
        ..Default::default()
    }));
}

/// Every option and value combination either formats or returns an error; none panics.
#[test]
fn hostile_input_errors_instead_of_panicking() {
    let styles = [
        None,
        s("long"),
        s("short"),
        s("narrow"),
        s("numeric"),
        s("2-digit"),
        s("x"),
    ];
    let displays = [None, s("auto"), s("always"), s("")];
    let values = [
        0.0,
        -0.0,
        1.0,
        -1.0,
        59.0,
        1e9,
        1e15,
        -1e15,
        1e25,
        f64::MAX,
        f64::NAN,
        0.5,
    ];
    for base in [None, s("long"), s("digital"), s("narrow")] {
        for (i, st) in styles.iter().enumerate() {
            for display in &displays {
                let o = DurationFormatOptions {
                    style: base.clone(),
                    hours: styles[(i + 1) % styles.len()].clone(),
                    seconds: st.clone(),
                    milliseconds: st.clone(),
                    nanoseconds_display: display.clone(),
                    microseconds: styles[(i + 3) % styles.len()].clone(),
                    fractional_digits: u32::try_from(i * 2).ok(),
                    ..Default::default()
                };
                let Ok(f) = DurationFormat::new(&["ar-EG".into()], &o) else {
                    continue;
                };
                for v in values {
                    let sub = DurationRecord {
                        milliseconds: v,
                        microseconds: v,
                        nanoseconds: v,
                        ..Default::default()
                    };
                    let big = DurationRecord {
                        years: v,
                        weeks: v,
                        ..Default::default()
                    };
                    for d in [hms(v, v, v), sub, big] {
                        let _ = f.format(&d);
                        let _ = f.format_to_parts(&d);
                    }
                }
            }
        }
    }
}
