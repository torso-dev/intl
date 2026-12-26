//! How fast the engine formats, with no bridge in the way: making a formatter, and formatting
//! one value, for the cases the JavaScript bench times. Compare with `packages/format`'s
//! `pnpm bench` to see what the bridge adds.
//!
//! ```sh
//! cargo run -p torso-format --example speed --release
//! SPEED_LOOP=number cargo run -p torso-format --example speed --release   # loop one case, to profile
//! ```
#![allow(clippy::print_stdout, clippy::cast_precision_loss)]

use std::hint::black_box;
use std::time::Instant;

use torso_format::{DateTimeFormat, DateTimeFormatOptions, NumberFormat, NumberFormatOptions};

const N: usize = 100_000;

#[allow(clippy::unnecessary_wraps)] // Shorthand for the many `Some("…".into())` options.
fn s(v: &str) -> Option<String> {
    Some(v.to_owned())
}

/// Nanoseconds per call of `f`, the median of seven runs of `n`.
fn per_op(n: usize, mut f: impl FnMut(usize)) -> f64 {
    for i in 0..n.min(1000) {
        f(i);
    }
    let mut runs: Vec<f64> = (0..7)
        .map(|_| {
            let t = Instant::now();
            for i in 0..n {
                f(i);
            }
            t.elapsed().as_nanos() as f64 / n as f64
        })
        .collect();
    runs.sort_by(f64::total_cmp);
    runs[3]
}

fn value(i: usize) -> f64 {
    ((i * 7_919) % 200_000_000) as f64 / 100.0 - 1_000_000.0
}

#[allow(clippy::too_many_lines)] // One timing per case.
fn main() {
    let en = ["en-GB".to_owned()];
    let de = ["de-DE".to_owned()];
    let india = ["en-IN".to_owned()];
    let egypt = ["ar-EG".to_owned()];
    let decimal = NumberFormatOptions::default();
    let euro = NumberFormatOptions {
        style: s("currency"),
        currency: s("EUR"),
        ..Default::default()
    };
    let clock = DateTimeFormatOptions {
        hour: s("2-digit"),
        minute: s("2-digit"),
        second: s("2-digit"),
        time_zone: s("UTC"),
        ..Default::default()
    };
    let medium = DateTimeFormatOptions {
        date_style: s("medium"),
        time_style: s("short"),
        time_zone: s("Europe/Berlin"),
        ..Default::default()
    };
    let t0 = 1_796_000_000_000.0;

    let nf = NumberFormat::new(&en, &decimal).unwrap();
    let ef = NumberFormat::new(&de, &euro).unwrap();
    let inf = NumberFormat::new(&india, &decimal).unwrap();
    let two = NumberFormatOptions {
        maximum_fraction_digits: Some(2),
        ..Default::default()
    };
    let arf = NumberFormat::new(&egypt, &two).unwrap();
    let compact = NumberFormatOptions {
        notation: s("compact"),
        ..Default::default()
    };
    let compact_f = NumberFormat::new(&india, &compact).unwrap();
    let compact_long = NumberFormat::new(
        &de,
        &NumberFormatOptions {
            notation: s("compact"),
            compact_display: s("long"),
            ..Default::default()
        },
    )
    .unwrap();
    let compact_euro = NumberFormat::new(
        &de,
        &NumberFormatOptions {
            notation: s("compact"),
            ..euro.clone()
        },
    )
    .unwrap();
    let scientific = NumberFormat::new(
        &en,
        &NumberFormatOptions {
            notation: s("scientific"),
            ..Default::default()
        },
    )
    .unwrap();
    let engineering = NumberFormat::new(
        &en,
        &NumberFormatOptions {
            notation: s("engineering"),
            ..Default::default()
        },
    )
    .unwrap();
    let cf = DateTimeFormat::new(&en, &clock).unwrap();
    let mf = DateTimeFormat::new(&en, &medium).unwrap();

    if let Ok(case) = std::env::var("SPEED_LOOP") {
        println!("looping {case}");
        loop {
            for i in 0..N {
                match case.as_str() {
                    "number" => drop(black_box(nf.format(&value(i).into()))),
                    "currency" => drop(black_box(ef.format(&value(i).into()))),
                    "arabic" => drop(black_box(arf.format(&value(i).into()))),
                    "compact" => drop(black_box(compact_f.format(&value(i).into()))),
                    "scientific" => drop(black_box(scientific.format(&value(i).into()))),
                    "date" => drop(black_box(mf.format(t0 + i as f64 * 61_000.0))),
                    "make-number" => drop(black_box(NumberFormat::new(&en, &decimal))),
                    "make-date" => drop(black_box(DateTimeFormat::new(&en, &clock))),
                    _ => panic!("SPEED_LOOP: number, currency, date, make-number or make-date"),
                }
            }
        }
    }

    println!(
        "per call, median of 7 runs ({N} calls; makes: {} calls)",
        N / 50
    );
    let make = |name: &str, ns: f64| println!("  {name:<34} {ns:>8.0} ns");
    make(
        "new NumberFormat en-GB",
        per_op(N / 50, |_| {
            drop(black_box(NumberFormat::new(&en, &decimal)));
        }),
    );
    make(
        "new NumberFormat de-DE EUR",
        per_op(N / 50, |_| drop(black_box(NumberFormat::new(&de, &euro)))),
    );
    make(
        "new DateTimeFormat en-GB h:m:s",
        per_op(N / 50, |_| {
            drop(black_box(DateTimeFormat::new(&en, &clock)));
        }),
    );
    make(
        "format number en-GB",
        per_op(N, |i| drop(black_box(nf.format(&value(i).into())))),
    );
    make(
        "format currency de-DE EUR",
        per_op(N, |i| drop(black_box(ef.format(&value(i).into())))),
    );
    make(
        "format number en-IN",
        per_op(N, |i| drop(black_box(inf.format(&value(i).into())))),
    );
    make(
        "format number ar-EG, 2 fraction digits",
        per_op(N, |i| drop(black_box(arf.format(&value(i).into())))),
    );
    make(
        "format compact short en-IN",
        per_op(N, |i| drop(black_box(compact_f.format(&value(i).into())))),
    );
    make(
        "format compact long de-DE",
        per_op(N, |i| {
            drop(black_box(compact_long.format(&value(i).into())));
        }),
    );
    make(
        "format compact currency EUR de-DE",
        per_op(N, |i| {
            drop(black_box(compact_euro.format(&value(i).into())));
        }),
    );
    make(
        "format scientific en-GB",
        per_op(N, |i| drop(black_box(scientific.format(&value(i).into())))),
    );
    make(
        "format engineering en-GB",
        per_op(N, |i| drop(black_box(engineering.format(&value(i).into())))),
    );
    make(
        "format date en-GB h:m:s",
        per_op(N, |i| drop(black_box(cf.format(t0 + i as f64 * 1000.0)))),
    );
    make(
        "format date en-GB medium/short",
        per_op(N, |i| drop(black_box(mf.format(t0 + i as f64 * 61_000.0)))),
    );
    println!(
        "  samples: {:?} {:?} {:?} {:?}",
        nf.format(&1234.5.into()).unwrap(),
        ef.format(&value(1).into()).unwrap(),
        cf.format(t0).unwrap(),
        mf.format(t0).unwrap()
    );
}
