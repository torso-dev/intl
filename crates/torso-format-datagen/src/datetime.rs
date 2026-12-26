//! Builds `torso_format::provider::datetime` data from the CLDR JSON release ICU4X uses.

extern crate alloc;

use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::path::PathBuf;
use std::sync::OnceLock;

use icu_provider::prelude::*;
use icu_provider::{DataError, IterableDataProvider};
use serde_json::Value;
use torso_format::provider::datetime::{
    ABBR_MONTH_SKELETONS, CALENDARS, DATE_STYLES, DAY_PERIODS, DatetimeExtras, DatetimeExtrasV1,
    INTERVAL_SEPARATOR, NOON, TIME_SKELETONS,
};
use zerovec::{VarZeroVec, ZeroVec};

/// Serves [`DatetimeExtrasV1`] from the CLDR JSON zip in the ICU4X source cache.
#[derive(Debug)]
pub struct DatetimeProvider {
    zip: PathBuf,
    data: OnceLock<Result<BTreeMap<String, DatetimeExtras<'static>>, String>>,
}

impl DatetimeProvider {
    /// The CLDR JSON zip ICU4X's `SourceDataProvider` downloads for `tag` (it must already be
    /// cached: run any CLDR load through `SourceDataProvider` first).
    pub fn new(tag: &str) -> Self {
        let root = std::env::var_os("ICU4X_SOURCE_CACHE").map_or_else(
            || std::env::temp_dir().join("icu4x-source-cache/"),
            PathBuf::from,
        );
        let zip = root
            .join("github.com/unicode-org/cldr-json/releases/download")
            .join(tag)
            .join(format!("cldr-{tag}-json-full.zip"));
        Self {
            zip,
            data: OnceLock::new(),
        }
    }

    fn data(&self) -> Result<&BTreeMap<String, DatetimeExtras<'static>>, DataError> {
        self.data
            .get_or_init(|| build(&self.zip))
            .as_ref()
            .map_err(|e| DataError::custom("CLDR day periods").with_display_context(e))
    }
}

impl DataProvider<DatetimeExtrasV1> for DatetimeProvider {
    fn load(&self, req: DataRequest<'_>) -> Result<DataResponse<DatetimeExtrasV1>, DataError> {
        let key = req.id.locale.to_string();
        let extras = self.data()?.get(&key).ok_or_else(|| {
            DataErrorKind::IdentifierNotFound.with_req(DatetimeExtrasV1::INFO, req)
        })?;
        Ok(DataResponse {
            metadata: DataResponseMetadata::default(),
            payload: DataPayload::from_owned(extras.clone()),
        })
    }
}

impl IterableDataProvider<DatetimeExtrasV1> for DatetimeProvider {
    fn iter_ids(&self) -> Result<std::collections::BTreeSet<DataIdentifierCow<'_>>, DataError> {
        Ok(self
            .data()?
            .keys()
            .filter_map(|k| k.parse::<DataLocale>().ok())
            .map(DataIdentifierCow::from_locale)
            .collect())
    }
}

icu_provider::export::make_exportable_provider!(DatetimeProvider, [DatetimeExtrasV1,]);

type Zip = zip::ZipArchive<std::fs::File>;

fn read_json(zip: &mut Zip, name: &str) -> Result<Option<Value>, String> {
    let mut file = match zip.by_name(name) {
        Ok(f) => f,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(format!("{name}: {e}")),
    };
    let mut s = String::new();
    file.read_to_string(&mut s)
        .map_err(|e| format!("{name}: {e}"))?;
    serde_json::from_str(&s)
        .map(Some)
        .map_err(|e| format!("{name}: {e}"))
}

fn calendars_of<'a>(json: &'a Value, locale: &str) -> Option<&'a Value> {
    json.get("main")?
        .get(locale)?
        .get("dates")?
        .get("calendars")
}

/// "HH:MM" → hour, as CLDR's day period rules are all on the hour.
fn hour(s: &str) -> Option<usize> {
    s.split(':').next()?.parse().ok()
}

/// The hour → period table and whether `noon` is a rule, for one CLDR rule set.
fn rules_table(set: &Value) -> ([u8; 24], bool) {
    let mut table = [u8::MAX; 24];
    let mut noon = false;
    if let Some(map) = set.as_object() {
        for (name, rule) in map {
            let Some(index) = DAY_PERIODS.iter().position(|p| p == name) else {
                continue;
            };
            if rule.get("_at").is_some() {
                noon |= index == NOON;
                continue;
            }
            let (Some(from), Some(before)) = (
                rule.get("_from").and_then(Value::as_str).and_then(hour),
                rule.get("_before").and_then(Value::as_str).and_then(hour),
            ) else {
                continue;
            };
            let (mut h, end) = (from % 24, before % 24);
            for _ in 0..24 {
                #[allow(clippy::cast_possible_truncation)]
                if let Some(slot) = table.get_mut(h) {
                    *slot = index as u8;
                }
                h = (h + 1) % 24;
                if h == end {
                    break;
                }
            }
        }
    }
    // Hours no rule covers (only `und`, which has am/pm rules) fall back to am/pm.
    for (h, slot) in table.iter_mut().enumerate() {
        if *slot == u8::MAX {
            #[allow(clippy::cast_possible_truncation)]
            {
                *slot = if h < 12 {
                    torso_format::provider::datetime::AM as u8
                } else {
                    torso_format::provider::datetime::PM as u8
                };
            }
        }
    }
    (table, noon)
}

fn has_era(pattern: &Value) -> bool {
    let p = pattern
        .as_str()
        .or_else(|| pattern.get("_value").and_then(Value::as_str))
        .unwrap_or("");
    has_field(p, 'G')
}

/// Whether a UTS #35 pattern has field `symbol` outside quotes.
fn has_field(pattern: &str, symbol: char) -> bool {
    let mut quoted = false;
    for c in pattern.chars() {
        if c == '\'' {
            quoted = !quoted;
        } else if c == symbol && !quoted {
            return true;
        }
    }
    false
}

#[allow(clippy::too_many_lines)]
fn build(path: &PathBuf) -> Result<BTreeMap<String, DatetimeExtras<'static>>, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("{}: {e}", path.display()))?;
    let rules_json = read_json(&mut zip, "cldr-core/supplemental/dayPeriods.json")?
        .ok_or("dayPeriods.json missing from the CLDR zip")?;
    let rule_sets = rules_json
        .get("supplemental")
        .and_then(|s| s.get("dayPeriodRuleSet"))
        .ok_or("dayPeriods.json has no dayPeriodRuleSet")?
        .clone();

    // Every CLDR file for a (locale, calendar), indexed so each locale's files are read once.
    let names: Vec<String> = zip
        .file_names()
        .filter_map(|n| n.ok().map(std::borrow::Cow::into_owned))
        .collect();
    let mut files: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for name in &names {
        let mut it = name.split('/');
        let (Some(_package), Some("main"), Some(locale), Some(file), None) =
            (it.next(), it.next(), it.next(), it.next(), it.next())
        else {
            continue;
        };
        let Some(cal) = file
            .strip_prefix("ca-")
            .and_then(|f| f.strip_suffix(".json"))
        else {
            continue;
        };
        if cal == "generic" {
            continue;
        }
        files
            .entry(locale.to_owned())
            .or_default()
            .push((cal.to_owned(), name.clone()));
    }

    let mut out = BTreeMap::new();
    let mut seen = HashSet::new();
    for (locale, cal_files) in &files {
        let mut extras_names: Vec<String> = Vec::new();
        let mut patterns: Vec<String> = Vec::new();
        let mut style_eras = vec![0u8; CALENDARS.len()];
        let mut intervals: Vec<String> = Vec::new();
        let mut cyclic = vec![String::new(); 6];
        let mut abbr_month: Vec<String> = Vec::new();
        let mut time_patterns: Vec<String> = Vec::new();
        for (cal, file) in cal_files {
            let Some(json) = read_json(&mut zip, file)? else {
                continue;
            };
            let Some(calendars) = calendars_of(&json, locale) else {
                continue;
            };
            let Some(data) = calendars.get(cal.as_str()) else {
                continue;
            };
            if let Some(i) = CALENDARS.iter().position(|c| c == cal)
                && let Some(formats) = data.get("dateFormats")
            {
                for (bit, style) in DATE_STYLES.iter().enumerate() {
                    if formats.get(*style).is_some_and(has_era) {
                        style_eras[i] |= 1 << bit;
                    }
                }
            }
            if let Some(c) = ["chinese", "dangi"].iter().position(|c| c == cal)
                && let Some(formats) = data.get("dateFormats")
            {
                for (i, style) in ["full", "long", "medium"].iter().enumerate() {
                    let p = formats.get(*style);
                    let p = p
                        .and_then(Value::as_str)
                        .or_else(|| p.and_then(|p| p.get("_value")).and_then(Value::as_str))
                        .unwrap_or("");
                    if has_field(p, 'U') {
                        p.clone_into(&mut cyclic[c * 3 + i]);
                    }
                }
            }
            if cal != "gregorian" {
                continue;
            }
            let format = data.get("dayPeriods").and_then(|d| d.get("format"));
            for width in ["narrow", "abbreviated", "wide"] {
                for period in DAY_PERIODS {
                    let name = format
                        .and_then(|f| f.get(width))
                        .and_then(|w| w.get(period))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    extras_names.push(name.to_owned());
                }
            }
            let available = data
                .get("dateTimeFormats")
                .and_then(|d| d.get("availableFormats"));
            if let Some(formats) = data
                .get("dateTimeFormats")
                .and_then(|d| d.get("intervalFormats"))
                .and_then(Value::as_object)
            {
                let sep = INTERVAL_SEPARATOR;
                let fallback = formats
                    .get("intervalFormatFallback")
                    .and_then(Value::as_str)
                    .unwrap_or("{0} – {1}");
                let mut entries = Vec::new();
                for (skeleton, by_field) in formats {
                    let Some(by_field) = by_field.as_object() else {
                        continue;
                    };
                    for (field, pattern) in by_field {
                        if let Some(p) = pattern.as_str() {
                            entries.push(format!("{skeleton}{sep}{field}{sep}{p}"));
                        }
                    }
                }
                entries.sort();
                intervals.push(format!("{sep}{sep}{fallback}"));
                intervals.extend(entries);
            }
            for skeleton in ABBR_MONTH_SKELETONS {
                let p = available
                    .and_then(|a| a.get(skeleton))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                abbr_month.push(p.to_owned());
            }
            let glue = data.get("dateTimeFormats");
            let text = |v: Option<&Value>| {
                v.and_then(|p| {
                    p.as_str()
                        .or_else(|| p.get("_value").and_then(Value::as_str))
                })
                .unwrap_or("")
                .to_owned()
            };
            for skeleton in TIME_SKELETONS {
                time_patterns.push(text(available.and_then(|a| a.get(skeleton))));
            }
            for style in DATE_STYLES {
                time_patterns.push(text(glue.and_then(|g| g.get(style))));
            }
            time_patterns.push(text(
                glue.and_then(|g| g.get("appendItems"))
                    .and_then(|a| a.get("Timezone")),
            ));
            let at_time = data
                .get("dateTimeFormats-atTime")
                .and_then(|d| d.get("standard"));
            for style in DATE_STYLES {
                time_patterns.push(text(at_time.and_then(|g| g.get(style))));
            }
            for skeleton in ["Bh", "Bhm", "Bhms"] {
                let p = available
                    .and_then(|a| a.get(skeleton))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                patterns.push(p.to_owned());
            }
        }
        if extras_names.is_empty() {
            // No Gregorian data: not a locale the pack formats dates in.
            continue;
        }
        let tag = if locale == "root" { "und" } else { locale };
        let Ok(data_locale) = tag.parse::<DataLocale>() else {
            continue;
        };
        // Rule sets are keyed by language, sometimes with script or region ("es-CO").
        let mut candidate = tag.to_owned();
        let set = loop {
            if let Some(set) = rule_sets.get(&candidate) {
                break Some(set);
            }
            match candidate.rfind('-') {
                Some(i) => candidate.truncate(i),
                None => break rule_sets.get("und"),
            }
        };
        let (table, has_noon) = set.map_or_else(|| rules_table(&Value::Null), rules_table);
        let key = data_locale.to_string();
        if !seen.insert(key.clone()) {
            continue;
        }
        out.insert(
            key,
            DatetimeExtras {
                day_period_rules: ZeroVec::alloc_from_slice(&table),
                has_noon,
                day_period_names: VarZeroVec::from(&extras_names),
                flexible_patterns: VarZeroVec::from(&patterns),
                style_eras: ZeroVec::alloc_from_slice(&style_eras),
                interval_formats: VarZeroVec::from(&intervals),
                cyclic_patterns: VarZeroVec::from(&cyclic),
                abbr_month_patterns: VarZeroVec::from(&abbr_month),
                time_patterns: VarZeroVec::from(&time_patterns),
            },
        );
    }
    if !out.contains_key("und") {
        return Err("CLDR zip has no root (und) Gregorian data".into());
    }
    Ok(out)
}
