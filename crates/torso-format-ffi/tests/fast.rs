//! The JSI fast path's C entry points format as the uniffi methods do, and fall back (-1) on
//! anything they don't handle.

use std::sync::Arc;

use torso_format::{DateTimeFormatOptions, NumberFormatOptions};
use torso_format_ffi::fast::{torso_format_fast_date_time_format, torso_format_fast_number_format};
use torso_format_ffi::{DateTimeFormat, NumberFormat, set_pack_file};

fn setup() {
    let pack = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../torso-format/data/torso-format.postcard"
    );
    let len = std::fs::metadata(pack).unwrap().len();
    set_pack_file(pack.into(), 0, len).unwrap();
}

/// Calls `f` as the C++ side does: the handle as it is (no clone), a `cap`-byte buffer.
fn fast<T>(
    object: &Arc<T>,
    value: f64,
    cap: usize,
    f: unsafe extern "C" fn(u64, f64, *mut u8, usize) -> i64,
) -> Option<String> {
    let mut buf = vec![0u8; cap];
    let handle = Arc::as_ptr(object) as u64;
    // SAFETY: `object` is alive for the call and `buf` holds `cap` bytes.
    let n = unsafe { f(handle, value, buf.as_mut_ptr(), cap) };
    let n = usize::try_from(n).ok()?;
    Some(String::from_utf8(buf[..n].to_vec()).unwrap())
}

#[test]
fn numbers_and_dates_format_as_the_methods_do() {
    setup();
    for locale in ["en-US", "de-DE", "ar-EG", "hi-IN"] {
        let nf = NumberFormat::new(vec![locale.into()], NumberFormatOptions::default()).unwrap();
        for v in [
            0.0,
            -0.0,
            1234.5,
            -1_234_567.891,
            1e21,
            f64::NAN,
            f64::INFINITY,
        ] {
            let got = fast(&nf, v, 256, torso_format_fast_number_format);
            assert_eq!(got, Some(nf.format(v).unwrap()), "{locale} {v}");
        }
        let o = DateTimeFormatOptions {
            date_style: Some("full".into()),
            time_style: Some("long".into()),
            time_zone: Some("Asia/Kolkata".into()),
            ..Default::default()
        };
        let df = DateTimeFormat::new(vec![locale.into()], o).unwrap();
        for t in [0.0, 1_796_000_000_000.0, -1e12] {
            let got = fast(&df, t, 256, torso_format_fast_date_time_format);
            assert_eq!(got, Some(df.format(t).unwrap()), "{locale} {t}");
        }
    }
}

#[test]
fn falls_back_on_errors_long_text_and_no_object() {
    setup();
    let nf = NumberFormat::new(vec!["en-US".into()], NumberFormatOptions::default()).unwrap();
    assert_eq!(fast(&nf, 1234.5, 3, torso_format_fast_number_format), None);
    let df = DateTimeFormat::new(vec!["en-US".into()], DateTimeFormatOptions::default()).unwrap();
    // An invalid time value: the method throws a RangeError, so the fast path declines.
    assert!(df.format(f64::NAN).is_err());
    assert_eq!(
        fast(&df, f64::NAN, 256, torso_format_fast_date_time_format),
        None
    );
    let mut buf = [0u8; 16];
    // SAFETY: a null handle is checked before use.
    let n = unsafe { torso_format_fast_number_format(0, 1.0, buf.as_mut_ptr(), buf.len()) };
    assert_eq!(n, -1);
}

/// Calls an entry taking one string and returning text, as the C++ side does.
fn fast_text(
    handle: u64,
    arg: &str,
    f: unsafe extern "C" fn(u64, *const u8, usize, *mut u8, usize) -> i64,
) -> Result<String, i64> {
    let mut buf = vec![0u8; 1024];
    // SAFETY: the callers pass live handles; `arg` and `buf` outlive the call.
    let n = unsafe { f(handle, arg.as_ptr(), arg.len(), buf.as_mut_ptr(), buf.len()) };
    let len = usize::try_from(n).map_err(|_| n)?;
    Ok(String::from_utf8(buf[..len].to_vec()).unwrap())
}

#[test]
fn the_other_entries_answer_as_their_methods_do() {
    use torso_format::{
        CollatorOptions, DisplayNamesOptions, ListFormatOptions, PluralRulesOptions,
        RelativeTimeFormatOptions,
    };
    use torso_format_ffi::fast::{
        NONE, torso_format_fast_collator_compare, torso_format_fast_display_names_of,
        torso_format_fast_list_format, torso_format_fast_number_format_decimal,
        torso_format_fast_plural_rules_select, torso_format_fast_relative_time_format,
    };
    use torso_format_ffi::{Collator, DisplayNames, ListFormat, PluralRules, RelativeTimeFormat};
    setup();

    let nf = NumberFormat::new(vec!["de-DE".into()], NumberFormatOptions::default()).unwrap();
    let h = Arc::as_ptr(&nf) as u64;
    for v in ["12345678901234567890.123456", "-0", "42", "0.000001"] {
        let got = fast_text(h, v, torso_format_fast_number_format_decimal);
        assert_eq!(got, Ok(nf.format_decimal(v.into()).unwrap()), "{v}");
    }
    assert_eq!(
        fast_text(h, "not a number", torso_format_fast_number_format_decimal),
        Err(-1)
    );

    let pr = PluralRules::new(vec!["pl".into()], PluralRulesOptions::default()).unwrap();
    for v in [0.0, 1.0, 2.0, 5.0, 22.0, 1.5] {
        let mut buf = [0u8; 64];
        let h = Arc::as_ptr(&pr) as u64;
        // SAFETY: `pr` and `buf` outlive the call.
        let n = unsafe { torso_format_fast_plural_rules_select(h, v, buf.as_mut_ptr(), 64) };
        let got = std::str::from_utf8(&buf[..usize::try_from(n).unwrap()]).unwrap();
        assert_eq!(got, pr.select(v).unwrap(), "{v}");
    }

    let rt = RelativeTimeFormat::new(
        vec!["en-GB".into()],
        RelativeTimeFormatOptions {
            numeric: Some("auto".into()),
            ..Default::default()
        },
    )
    .unwrap();
    for (v, unit) in [(-1.0, "day"), (3.0, "week"), (0.0, "year"), (-2.5, "hour")] {
        let mut buf = [0u8; 256];
        let h = Arc::as_ptr(&rt) as u64;
        // SAFETY: `rt`, `unit` and `buf` outlive the call.
        let n = unsafe {
            torso_format_fast_relative_time_format(
                h,
                v,
                unit.as_ptr(),
                unit.len(),
                buf.as_mut_ptr(),
                256,
            )
        };
        let got = std::str::from_utf8(&buf[..usize::try_from(n).unwrap()]).unwrap();
        assert_eq!(got, rt.format(v, unit.into()).unwrap(), "{v} {unit}");
    }

    let dn = DisplayNames::new(
        vec!["en".into()],
        DisplayNamesOptions {
            kind: Some("region".into()),
            fallback: Some("none".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let h = Arc::as_ptr(&dn) as u64;
    assert_eq!(
        fast_text(h, "DE", torso_format_fast_display_names_of),
        Ok(dn.of("DE".into()).unwrap().unwrap())
    );
    assert_eq!(dn.of("XZ".into()).unwrap(), None);
    assert_eq!(
        fast_text(h, "XZ", torso_format_fast_display_names_of),
        Err(NONE)
    );

    let lf = ListFormat::new(vec!["en-US".into()], ListFormatOptions::default()).unwrap();
    let items = ["apples", "pears", "plums \u{1F}x"];
    let mut packed = Vec::new();
    for i in items {
        packed.extend(u32::try_from(i.len()).unwrap().to_le_bytes());
        packed.extend(i.as_bytes());
    }
    let mut buf = [0u8; 256];
    let h = Arc::as_ptr(&lf) as u64;
    // SAFETY: `lf`, `packed` and `buf` outlive the call.
    let n = unsafe {
        torso_format_fast_list_format(h, packed.as_ptr(), packed.len(), buf.as_mut_ptr(), 256)
    };
    let got = std::str::from_utf8(&buf[..usize::try_from(n).unwrap()]).unwrap();
    assert_eq!(got, lf.format(items.map(str::to_owned).to_vec()));

    let co = Collator::new(vec!["de".into()], CollatorOptions::default()).unwrap();
    let h = Arc::as_ptr(&co) as u64;
    for (x, y) in [
        ("a", "b"),
        ("Äpfel", "apple"),
        ("same", "same"),
        ("Zoë", "zoe"),
    ] {
        // SAFETY: `co`, `x` and `y` outlive the call.
        let got = unsafe {
            torso_format_fast_collator_compare(h, x.as_ptr(), x.len(), y.as_ptr(), y.len())
        };
        assert_eq!(got, i32::from(co.compare(x.into(), y.into())), "{x} {y}");
    }
}
