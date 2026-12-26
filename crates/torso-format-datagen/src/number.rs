//! Builds `torso_format::provider::number` from the CLDR JSON release ICU4X's `SourceDataProvider`
//! reads: exponent and range symbols, compact currency patterns, and unit patterns.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use icu_provider::prelude::*;
use icu_provider::{DataError, IterableDataProvider};
use serde_json::Value;
use torso_format::provider::number::{
    CurrencyCompact, NumberMisc, SANCTIONED_UNITS, TorsoCurrencyCompactV1, TorsoNumberMiscV1,
    TorsoUnitPatternsV1, UnitPatterns, split_per,
};
use zerovec::{VarZeroVec, ZeroMap};

const PLURALS: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];
const LENGTHS: [&str; 3] = ["long", "short", "narrow"];

/// Reads `cldr-{tag}-json-full.zip` from ICU4X's source cache, where `SourceDataProvider` puts it.
pub struct CldrNumbers {
    zip: Mutex<zip::ZipArchive<File>>,
    names: Vec<String>,
    cache: Mutex<HashMap<String, Option<Arc<Value>>>>,
}

fn err(msg: impl core::fmt::Display) -> DataError {
    DataError::custom("CLDR JSON").with_display_context(&msg)
}

/// A locale directory name in the CLDR JSON release, as a `DataLocale` (`und` is the root).
fn data_locale(dir: &str) -> Option<DataLocale> {
    dir.parse::<DataLocale>().ok()
}

impl CldrNumbers {
    pub fn new(tag: &str) -> Result<Self, String> {
        let root = std::env::var_os("ICU4X_SOURCE_CACHE").map_or_else(
            || std::env::temp_dir().join("icu4x-source-cache"),
            PathBuf::from,
        );
        let path = root.join(format!(
            "github.com/unicode-org/cldr-json/releases/download/{tag}/cldr-{tag}-json-full.zip"
        ));
        let file = File::open(&path).map_err(|e| {
            format!(
                "opening {} ({e}); fetch it with scripts/format-data-sources.sh",
                path.display()
            )
        })?;
        let zip = zip::ZipArchive::new(file).map_err(|e| format!("{}: {e}", path.display()))?;
        let names = zip
            .file_names()
            .filter_map(Result::ok)
            .map(Cow::into_owned)
            .collect();
        Ok(Self {
            zip: Mutex::new(zip),
            names,
            cache: Mutex::new(HashMap::new()),
        })
    }

    /// Locale directories that have `{package}/main/{locale}/{file}`.
    fn locales(&self, package: &str, file: &str) -> Vec<String> {
        let prefix = format!("{package}/main/");
        let suffix = format!("/{file}");
        self.names
            .iter()
            .filter_map(|n| n.strip_prefix(&prefix)?.strip_suffix(&suffix))
            .filter(|l| !l.contains('/'))
            .map(str::to_owned)
            .collect()
    }

    /// `main/{locale}/{section}` of a CLDR JSON file, parsed once.
    fn section(
        &self,
        package: &str,
        file: &str,
        locale: &str,
    ) -> Result<Option<Arc<Value>>, DataError> {
        let name = format!("{package}/main/{locale}/{file}");
        if let Some(v) = self.cache.lock().map_err(err)?.get(&name) {
            return Ok(v.clone());
        }
        let parsed = {
            let mut zip = self.zip.lock().map_err(err)?;
            match zip.by_name(&name) {
                Ok(mut entry) => {
                    let mut text = String::new();
                    entry.read_to_string(&mut text).map_err(err)?;
                    let mut json: Value = serde_json::from_str(&text).map_err(err)?;
                    let key = file.trim_end_matches(".json");
                    Some(Arc::new(json["main"][locale][key].take()))
                }
                Err(_) => None,
            }
        };
        self.cache.lock().map_err(err)?.insert(name, parsed.clone());
        Ok(parsed)
    }

    fn locale_dir(id: DataIdentifierBorrowed<'_>) -> String {
        id.locale.to_string()
    }

    fn numbers(&self, id: DataIdentifierBorrowed<'_>) -> Result<Arc<Value>, DataError> {
        self.section("cldr-numbers-full", "numbers.json", &Self::locale_dir(id))?
            .ok_or_else(|| {
                DataErrorKind::IdentifierNotFound
                    .with_req(TorsoNumberMiscV1::INFO, DataRequest::default())
            })
    }

    fn units(&self, id: DataIdentifierBorrowed<'_>) -> Result<Arc<Value>, DataError> {
        self.section("cldr-units-full", "units.json", &Self::locale_dir(id))?
            .ok_or_else(|| {
                DataErrorKind::IdentifierNotFound
                    .with_req(TorsoUnitPatternsV1::INFO, DataRequest::default())
            })
    }

    /// `(locale, numbering system)` for every numbering system a locale has symbols for.
    fn number_ids(&self) -> BTreeSet<DataIdentifierCow<'static>> {
        let mut out = BTreeSet::new();
        for dir in self.locales("cldr-numbers-full", "numbers.json") {
            let Some(locale) = data_locale(&dir) else {
                continue;
            };
            let Ok(Some(numbers)) = self.section("cldr-numbers-full", "numbers.json", &dir) else {
                continue;
            };
            let Some(obj) = numbers.as_object() else {
                continue;
            };
            for key in obj.keys() {
                if let Some(ns) = key.strip_prefix("symbols-numberSystem-")
                    && let Ok(attrs) = DataMarkerAttributes::try_from_string(ns.to_owned())
                {
                    out.insert(DataIdentifierCow::from_owned(attrs, locale));
                }
            }
        }
        out
    }

    /// The CLDR key (`length-kilometer`) of a unit or precomposed compound unit, if CLDR has one.
    fn unit_key(lengths: &Value, unit: &str) -> Option<String> {
        if let Some((_, category)) = SANCTIONED_UNITS.iter().find(|(u, _)| *u == unit) {
            return Some(format!("{category}-{unit}"));
        }
        lengths
            .as_object()?
            .keys()
            .find(|k| k.split_once('-').is_some_and(|(_, name)| name == unit))
            .cloned()
    }

    /// Precomposed `X-per-Y` units CLDR has patterns for (`kilometer-per-hour`), from root.
    fn precomposed(&self) -> Vec<String> {
        let Ok(Some(root)) = self.section("cldr-units-full", "units.json", "und") else {
            return Vec::new();
        };
        let mut out: Vec<String> = root["short"]
            .as_object()
            .map(|o| {
                o.keys()
                    .filter_map(|k| k.split_once('-').map(|(_, name)| name))
                    .filter(|name| split_per(name).is_some())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        out.sort();
        out.dedup();
        out
    }

    fn unit_ids(&self) -> BTreeSet<DataIdentifierCow<'static>> {
        let mut units: Vec<String> = SANCTIONED_UNITS
            .iter()
            .map(|(u, _)| (*u).to_owned())
            .collect();
        units.extend(self.precomposed());
        let mut out = BTreeSet::new();
        for dir in self.locales("cldr-units-full", "units.json") {
            let Some(locale) = data_locale(&dir) else {
                continue;
            };
            let Ok(Some(data)) = self.section("cldr-units-full", "units.json", &dir) else {
                continue;
            };
            for length in LENGTHS {
                let lengths = &data[length];
                let mut push = |attr: String| {
                    if let Ok(a) = DataMarkerAttributes::try_from_string(attr) {
                        out.insert(DataIdentifierCow::from_owned(a, locale));
                    }
                };
                if lengths["per"]["compoundUnitPattern"].is_string() {
                    push(format!("{length}-per"));
                }
                for unit in &units {
                    if Self::unit_key(lengths, unit)
                        .is_some_and(|k| lengths[k.as_str()].is_object())
                    {
                        push(format!("{length}-{unit}"));
                    }
                }
            }
        }
        out
    }
}

fn text<'a>(v: &'a Value, fallback: &'a Value) -> Cow<'static, str> {
    Cow::Owned(
        v.as_str()
            .or_else(|| fallback.as_str())
            .unwrap_or_default()
            .to_owned(),
    )
}

impl DataProvider<TorsoNumberMiscV1> for CldrNumbers {
    fn load(&self, req: DataRequest<'_>) -> Result<DataResponse<TorsoNumberMiscV1>, DataError> {
        let numbers = self.numbers(req.id)?;
        let ns = req.id.marker_attributes.as_str();
        let symbols = &numbers[format!("symbols-numberSystem-{ns}").as_str()];
        let latn = &numbers["symbols-numberSystem-latn"];
        let misc = &numbers[format!("miscPatterns-numberSystem-{ns}").as_str()];
        let misc_latn = &numbers["miscPatterns-numberSystem-latn"];
        if !symbols.is_object() {
            return Err(DataErrorKind::IdentifierNotFound.with_req(TorsoNumberMiscV1::INFO, req));
        }
        Ok(DataResponse {
            metadata: DataResponseMetadata::default(),
            payload: DataPayload::from_owned(NumberMisc {
                exponential: text(&symbols["exponential"], &latn["exponential"]),
                approximately_sign: text(&symbols["approximatelySign"], &latn["approximatelySign"]),
                range_pattern: text(&misc["range"], &misc_latn["range"]),
                percent_sign: text(&symbols["percentSign"], &latn["percentSign"]),
                currency_patterns: {
                    let own = &numbers[format!("currencyFormats-numberSystem-{ns}").as_str()];
                    let latn = &numbers["currencyFormats-numberSystem-latn"];
                    let patterns: Vec<String> = PLURALS
                        .iter()
                        .map(|p| {
                            let key = format!("unitPattern-count-{p}");
                            text(&own[key.as_str()], &latn[key.as_str()]).into_owned()
                        })
                        .collect();
                    VarZeroVec::from(&patterns)
                },
            }),
        })
    }
}

impl IterableDataProvider<TorsoNumberMiscV1> for CldrNumbers {
    fn iter_ids(&self) -> Result<BTreeSet<DataIdentifierCow<'_>>, DataError> {
        Ok(self.number_ids())
    }
}

impl DataProvider<TorsoCurrencyCompactV1> for CldrNumbers {
    fn load(
        &self,
        req: DataRequest<'_>,
    ) -> Result<DataResponse<TorsoCurrencyCompactV1>, DataError> {
        let numbers = self.numbers(req.id)?;
        let ns = req.id.marker_attributes.as_str();
        // A numbering system without its own compact patterns uses latn's, as ICU does.
        let own =
            &numbers[format!("currencyFormats-numberSystem-{ns}").as_str()]["short"]["standard"];
        let short = if own.is_object() {
            own
        } else {
            &numbers["currencyFormats-numberSystem-latn"]["short"]["standard"]
        };
        let mut patterns: Vec<(u16, String)> = Vec::new();
        for (key, pattern) in short.as_object().into_iter().flatten() {
            // `1000-count-one` or `1000-count-one-alt-alphaNextToNumber`.
            let (kind, rest) = key.split_once("-count-").unwrap_or_default();
            let (count, alt) = match rest.split_once("-alt-") {
                Some((c, "alphaNextToNumber")) => (c, true),
                Some(_) => continue,
                None => (rest, false),
            };
            let Some(plural) = PLURALS.iter().position(|p| *p == count) else {
                continue;
            };
            let digits = kind.len().saturating_sub(1);
            if kind.is_empty() || !kind.bytes().all(|b| b == b'0' || b == b'1') {
                continue;
            }
            let (Ok(magnitude), Ok(plural), Some(pattern)) =
                (u8::try_from(digits), u8::try_from(plural), pattern.as_str())
            else {
                continue;
            };
            patterns.push((
                CurrencyCompact::key(magnitude, plural, alt),
                pattern.to_owned(),
            ));
        }
        let patterns: ZeroMap<'static, u16, str> =
            patterns.iter().map(|(k, v)| (*k, v.as_str())).collect();
        Ok(DataResponse {
            metadata: DataResponseMetadata::default(),
            payload: DataPayload::from_owned(CurrencyCompact { patterns }),
        })
    }
}

impl IterableDataProvider<TorsoCurrencyCompactV1> for CldrNumbers {
    fn iter_ids(&self) -> Result<BTreeSet<DataIdentifierCow<'_>>, DataError> {
        Ok(self.number_ids())
    }
}

impl DataProvider<TorsoUnitPatternsV1> for CldrNumbers {
    fn load(&self, req: DataRequest<'_>) -> Result<DataResponse<TorsoUnitPatternsV1>, DataError> {
        let not_found =
            || DataErrorKind::IdentifierNotFound.with_req(TorsoUnitPatternsV1::INFO, req);
        let units = self.units(req.id)?;
        let (length, unit) = req
            .id
            .marker_attributes
            .as_str()
            .split_once('-')
            .ok_or_else(not_found)?;
        let lengths = &units[length];
        let patterns: Vec<String> = if unit == "per" {
            vec![
                lengths["per"]["compoundUnitPattern"]
                    .as_str()
                    .ok_or_else(not_found)?
                    .to_owned(),
            ]
        } else {
            let key = Self::unit_key(lengths, unit).ok_or_else(not_found)?;
            let entry = &lengths[key.as_str()];
            if !entry.is_object() {
                return Err(not_found());
            }
            PLURALS
                .iter()
                .map(|p| format!("unitPattern-count-{p}"))
                .chain(["perUnitPattern".to_owned()])
                .map(|k| entry[k.as_str()].as_str().unwrap_or_default().to_owned())
                .collect()
        };
        let patterns: VarZeroVec<'static, str> = VarZeroVec::from(&patterns);
        Ok(DataResponse {
            metadata: DataResponseMetadata::default(),
            payload: DataPayload::from_owned(UnitPatterns { patterns }),
        })
    }
}

impl IterableDataProvider<TorsoUnitPatternsV1> for CldrNumbers {
    fn iter_ids(&self) -> Result<BTreeSet<DataIdentifierCow<'_>>, DataError> {
        Ok(self.unit_ids())
    }
}

icu_provider::export::make_exportable_provider!(
    CldrNumbers,
    [
        TorsoNumberMiscV1,
        TorsoCurrencyCompactV1,
        TorsoUnitPatternsV1,
    ]
);

/// The markers this module adds to the pack.
pub fn markers() -> [DataMarkerInfo; 3] {
    [
        TorsoNumberMiscV1::INFO,
        TorsoCurrencyCompactV1::INFO,
        TorsoUnitPatternsV1::INFO,
    ]
}
