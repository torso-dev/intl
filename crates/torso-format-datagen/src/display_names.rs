//! Torso's own `Intl.DisplayNames` markers ([`torso_format::provider::display_names`]), read from
//! the CLDR JSON release ICU4X builds its data from: `localeDisplayPattern` and calendar names
//! from `localeDisplayNames.json`, field names from `dateFields.json`.
//!
//! CLDR JSON is resolved (each locale's file holds its inherited values), so every locale's
//! payload is complete and the exporter's deduplication drops the ones equal to their parent's.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::Path;

use icu_provider::prelude::*;
use serde_json::Value;
use torso_format::provider::display_names::{
    CodeDisplayNames, DATE_TIME_FIELDS, DateTimeFieldDisplayNames, DisplayNamesCalendarV1,
    DisplayNamesDateTimeFieldV1, DisplayNamesLocalePatternV1, DisplayNamesRegionShortV1,
    LocaleDisplayPattern,
};
use zerovec::{VarZeroVec, ZeroMap};

/// CLDR's `dates/fields` key for each of [`DATE_TIME_FIELDS`].
const CLDR_FIELDS: [&str; 12] = [
    "era",
    "year",
    "quarter",
    "month",
    "week",
    "weekday",
    "day",
    "dayperiod",
    "hour",
    "minute",
    "second",
    "zone",
];

#[derive(Debug, Default)]
pub struct DisplayNamesProvider {
    patterns: BTreeMap<String, (String, String)>,
    calendars: BTreeMap<String, BTreeMap<String, String>>,
    region_short: BTreeMap<String, BTreeMap<String, String>>,
    fields: BTreeMap<String, Vec<String>>,
}

fn locale_of(path: &str, file: &str) -> Option<String> {
    let dir = path.strip_suffix(file)?.strip_suffix('/')?;
    let name = dir.rsplit('/').next()?;
    if name == "root" {
        return Some(DataLocale::default().to_string());
    }
    name.parse::<DataLocale>().ok().map(|l| l.to_string())
}

/// Calendar keys in CLDR are its legacy names; `Intl` takes BCP 47 IDs.
fn bcp47_calendar(cldr: &str) -> &str {
    match cldr {
        "gregorian" => "gregory",
        "ethiopic-amete-alem" => "ethioaa",
        other => other,
    }
}

impl DisplayNamesProvider {
    /// Reads every locale's names from the CLDR JSON zip.
    pub fn from_cldr_zip(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("opening {}: {e}", path.display()))?;
        let mut zip =
            zip::ZipArchive::new(file).map_err(|e| format!("reading {}: {e}", path.display()))?;
        let mut out = Self::default();
        let names: Vec<String> = zip
            .file_names()
            .filter_map(Result::ok)
            .map(Cow::into_owned)
            .collect();
        for name in names {
            let file_name = if name.starts_with("cldr-localenames-full/main/") {
                ["localeDisplayNames.json", "territories.json"]
                    .into_iter()
                    .find(|f| name.ends_with(&format!("/{f}")))
            } else if name.starts_with("cldr-dates-full/main/") {
                Some("dateFields.json").filter(|f| name.ends_with(&format!("/{f}")))
            } else {
                None
            };
            let Some(file_name) = file_name else {
                continue;
            };
            let Some(locale) = locale_of(&name, file_name) else {
                continue;
            };
            let mut text = String::new();
            zip.by_name(&name)
                .map_err(|e| format!("{name}: {e}"))?
                .read_to_string(&mut text)
                .map_err(|e| format!("{name}: {e}"))?;
            let json: Value = serde_json::from_str(&text).map_err(|e| format!("{name}: {e}"))?;
            let Some(main) = json
                .get("main")
                .and_then(Value::as_object)
                .and_then(|m| m.values().next())
            else {
                continue;
            };
            match file_name {
                "localeDisplayNames.json" => out.read_locale_names(locale, main),
                "territories.json" => out.read_region_short(locale, main),
                _ => out.read_fields(locale, main),
            }
        }
        if out.patterns.is_empty() || out.fields.is_empty() {
            return Err(format!(
                "{} has no localeDisplayNames.json/dateFields.json",
                path.display()
            ));
        }
        Ok(out)
    }

    /// `GB-alt-short` → (`GB`, UK).
    fn read_region_short(&mut self, locale: String, main: &Value) {
        let mut short = BTreeMap::new();
        if let Some(map) = main["localeDisplayNames"]["territories"].as_object() {
            for (k, v) in map {
                if let (Some(code), Some(v)) = (k.strip_suffix("-alt-short"), v.as_str()) {
                    short.insert(code.to_owned(), v.to_owned());
                }
            }
        }
        self.region_short.insert(locale, short);
    }

    fn read_locale_names(&mut self, locale: String, main: &Value) {
        let names = &main["localeDisplayNames"];
        let pattern = &names["localeDisplayPattern"];
        let p = pattern["localePattern"].as_str().unwrap_or("{0} ({1})");
        let s = pattern["localeSeparator"].as_str().unwrap_or("{0}, {1}");
        self.patterns
            .insert(locale.clone(), (p.to_owned(), s.to_owned()));
        let mut calendars = BTreeMap::new();
        if let Some(map) = names["types"]["calendar"].as_object() {
            for (k, v) in map {
                // `_core` holds the names without "Calendar"; `-alt-` keys are variants.
                if k.starts_with('_') || k.contains("-alt-") {
                    continue;
                }
                if let Some(v) = v.as_str() {
                    calendars.insert(bcp47_calendar(k).to_owned(), v.to_owned());
                }
            }
        }
        self.calendars.insert(locale, calendars);
    }

    fn read_fields(&mut self, locale: String, main: &Value) {
        let fields = &main["dates"]["fields"];
        let name = |key: &str| {
            fields[key]["displayName"]
                .as_str()
                .map(str::to_owned)
                .filter(|s| !s.is_empty())
        };
        let mut out = Vec::with_capacity(DATE_TIME_FIELDS.len() * 3);
        for cldr in CLDR_FIELDS {
            let long = name(cldr).unwrap_or_default();
            let short = name(&format!("{cldr}-short")).unwrap_or_else(|| long.clone());
            let narrow = name(&format!("{cldr}-narrow")).unwrap_or_else(|| short.clone());
            out.extend([long, short, narrow]);
        }
        self.fields.insert(locale, out);
    }
}

fn not_found<M: DataMarker>(req: DataRequest<'_>) -> DataError {
    DataErrorKind::IdentifierNotFound.with_req(M::INFO, req)
}

fn ids<V>(map: &BTreeMap<String, V>) -> HashSet<DataIdentifierCow<'static>> {
    map.keys()
        .filter_map(|l| l.parse::<DataLocale>().ok())
        .map(DataIdentifierCow::from_locale)
        .collect()
}

impl DataProvider<DisplayNamesLocalePatternV1> for DisplayNamesProvider {
    fn load(
        &self,
        req: DataRequest<'_>,
    ) -> Result<DataResponse<DisplayNamesLocalePatternV1>, DataError> {
        if !req.id.marker_attributes.is_empty() {
            return Err(not_found::<DisplayNamesLocalePatternV1>(req));
        }
        let (p, s) = self
            .patterns
            .get(&req.id.locale.to_string())
            .ok_or_else(|| not_found::<DisplayNamesLocalePatternV1>(req))?;
        Ok(DataResponse {
            metadata: DataResponseMetadata::default(),
            payload: DataPayload::from_owned(LocaleDisplayPattern {
                pattern: Cow::Owned(p.clone()),
                separator: Cow::Owned(s.clone()),
            }),
        })
    }
}

impl IterableDataProvider<DisplayNamesLocalePatternV1> for DisplayNamesProvider {
    fn iter_ids(&self) -> Result<std::collections::BTreeSet<DataIdentifierCow<'_>>, DataError> {
        Ok(ids(&self.patterns).into_iter().collect())
    }
}

/// Markers holding a [`CodeDisplayNames`] map, read from the field of the same data.
macro_rules! code_names {
    ($marker:ty, $field:ident) => {
        impl DataProvider<$marker> for DisplayNamesProvider {
            fn load(&self, req: DataRequest<'_>) -> Result<DataResponse<$marker>, DataError> {
                if !req.id.marker_attributes.is_empty() {
                    return Err(not_found::<$marker>(req));
                }
                let names = self
                    .$field
                    .get(&req.id.locale.to_string())
                    .ok_or_else(|| not_found::<$marker>(req))?;
                let map: ZeroMap<'static, str, str> = names
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_str()))
                    .collect();
                Ok(DataResponse {
                    metadata: DataResponseMetadata::default(),
                    payload: DataPayload::from_owned(CodeDisplayNames { names: map }),
                })
            }
        }

        impl IterableDataProvider<$marker> for DisplayNamesProvider {
            fn iter_ids(
                &self,
            ) -> Result<std::collections::BTreeSet<DataIdentifierCow<'_>>, DataError> {
                Ok(ids(&self.$field).into_iter().collect())
            }
        }
    };
}

code_names!(DisplayNamesCalendarV1, calendars);
code_names!(DisplayNamesRegionShortV1, region_short);

impl DataProvider<DisplayNamesDateTimeFieldV1> for DisplayNamesProvider {
    fn load(
        &self,
        req: DataRequest<'_>,
    ) -> Result<DataResponse<DisplayNamesDateTimeFieldV1>, DataError> {
        if !req.id.marker_attributes.is_empty() {
            return Err(not_found::<DisplayNamesDateTimeFieldV1>(req));
        }
        let names = self
            .fields
            .get(&req.id.locale.to_string())
            .ok_or_else(|| not_found::<DisplayNamesDateTimeFieldV1>(req))?;
        let names: VarZeroVec<'static, str> = VarZeroVec::from(names.as_slice());
        Ok(DataResponse {
            metadata: DataResponseMetadata::default(),
            payload: DataPayload::from_owned(DateTimeFieldDisplayNames { names }),
        })
    }
}

impl IterableDataProvider<DisplayNamesDateTimeFieldV1> for DisplayNamesProvider {
    fn iter_ids(&self) -> Result<std::collections::BTreeSet<DataIdentifierCow<'_>>, DataError> {
        Ok(ids(&self.fields).into_iter().collect())
    }
}

icu_provider::export::make_exportable_provider!(
    DisplayNamesProvider,
    [
        DisplayNamesLocalePatternV1,
        DisplayNamesCalendarV1,
        DisplayNamesRegionShortV1,
        DisplayNamesDateTimeFieldV1,
    ]
);
