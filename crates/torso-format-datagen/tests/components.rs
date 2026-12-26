//! Single-component packs: each builds in the components its formatters are built on, and a
//! formatter whose component is missing says which one to add.
//!
//! Builds small `--locales en` packs with the datagen binary (skipped when the CLDR source cache
//! isn't there), then checks each in a child process, since a process loads one pack.

use std::path::{Path, PathBuf};
use std::process::Command;

use torso_format::{
    Collator, CollatorOptions, DateTimeFormat, DateTimeFormatOptions, DurationFormat,
    DurationFormatOptions, DurationRecord, FormatError, ListFormat, ListFormatOptions,
    MessageArgument, MessageFormat, MessageFormatOptions, MessageValue, NumberFormat,
    NumberFormatOptions, NumberInput, RelativeTimeFormat, RelativeTimeFormatOptions,
};

const PACK_ENV: &str = "TORSO_COMPONENT_PACK";

fn source_cache() -> Option<PathBuf> {
    let cache = std::env::var_os("ICU4X_SOURCE_CACHE").map(PathBuf::from)?;
    let tag = icu_provider_source::SourceDataProvider::TESTED_CLDR_TAG;
    cache
        .join(format!(
            "github.com/unicode-org/cldr-json/releases/download/{tag}/cldr-{tag}-json-full.zip"
        ))
        .exists()
        .then_some(cache)
}

fn build(cache: &Path, dir: &Path, component: &str) -> PathBuf {
    let out = dir.join(format!("{component}.postcard"));
    let status = Command::new(env!("CARGO_BIN_EXE_torso-format-datagen"))
        .arg(&out)
        .args(["--locales", "en", "--components", component])
        .env("ICU4X_SOURCE_CACHE", cache)
        .status()
        .expect("running the datagen");
    assert!(status.success(), "building the {component} pack");
    out
}

/// Runs [`check_pack`] on `pack` in a child process.
fn check_in_child(pack: &Path, component: &str) {
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["check_pack", "--exact", "--nocapture", "--test-threads=1"])
        .env(PACK_ENV, format!("{component}={}", pack.display()))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{component} pack:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn single_component_packs_work_alone() {
    let Some(cache) = source_cache() else {
        eprintln!("skipped: ICU4X_SOURCE_CACHE has no CLDR zip");
        return;
    };
    let dir = std::env::temp_dir().join(format!("torso-component-packs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for component in ["durations", "messages", "relative", "numbers"] {
        let pack = build(&cache, &dir, component);
        check_in_child(&pack, component);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn missing(e: &FormatError, component: &str) -> bool {
    matches!(e, FormatError::Data(m) if m.contains(&format!("without the `{component}` component")))
}

fn en() -> Vec<String> {
    vec!["en".to_owned()]
}

/// The child side of [`single_component_packs_work_alone`]; does nothing in a normal run.
#[test]
fn check_pack() {
    let Ok(spec) = std::env::var(PACK_ENV) else {
        return;
    };
    let (component, path) = spec.split_once('=').unwrap();
    assert!(torso_format::load_pack(std::fs::read(path).unwrap()).unwrap());

    let dates = DateTimeFormat::new(
        &en(),
        &DateTimeFormatOptions {
            time_zone: Some("UTC".into()),
            ..Default::default()
        },
    );
    let collator = Collator::new(&en(), &CollatorOptions::default());
    assert!(missing(&collator.unwrap_err(), "collation"));
    let relative = || {
        RelativeTimeFormat::new(&en(), &RelativeTimeFormatOptions::default())?
            .format(&NumberInput::Float(-1.0), "day")
    };
    match component {
        "durations" => {
            let d = DurationFormat::new(&en(), &DurationFormatOptions::default()).unwrap();
            let record = DurationRecord {
                hours: 1.0,
                minutes: 30.0,
                ..Default::default()
            };
            assert_eq!(d.format(&record).unwrap(), "1 hr, 30 min");
            // What it's built on works too.
            NumberFormat::new(&en(), &NumberFormatOptions::default()).unwrap();
            ListFormat::new(&en(), &ListFormatOptions::default()).unwrap();
            assert!(missing(&dates.unwrap_err(), "dates"));
            assert!(missing(&relative().unwrap_err(), "relative"));
        }
        "messages" => {
            let m = MessageFormat::new(
                "{n, number, ::percent} on {d, date, medium}",
                &en(),
                &MessageFormatOptions::default(),
            )
            .unwrap();
            let args = [
                MessageArgument {
                    name: "n".into(),
                    value: MessageValue::Number(0.5),
                },
                MessageArgument {
                    name: "d".into(),
                    value: MessageValue::Date(0.0),
                },
            ];
            let out = m.format(&args).unwrap();
            assert!(out.starts_with("50% on "), "{out}");
            assert!(out.contains("1970"), "{out}");
            dates.unwrap();
            assert!(missing(&relative().unwrap_err(), "relative"));
        }
        "relative" => {
            assert_eq!(relative().unwrap(), "1 day ago");
            assert!(missing(&dates.unwrap_err(), "dates"));
        }
        "numbers" => {
            assert!(missing(&relative().unwrap_err(), "relative"));
            assert!(missing(&dates.unwrap_err(), "dates"));
            let list = ListFormat::new(&en(), &ListFormatOptions::default());
            assert!(missing(&list.unwrap_err(), "lists"));
        }
        other => panic!("no checks for {other}"),
    }
}
