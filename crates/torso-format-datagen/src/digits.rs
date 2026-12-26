//! Digits for every CLDR numbering system with simple digits, not only those some locale uses.
//!
//! ECMA-402 requires every numbering system of its "simple digits" table (`mathbold`,
//! `fullwide`, `adlm`, …): the `numeric` systems of CLDR's `numberingSystems.json`. ICU4X's
//! datagen exports (and loads) `DecimalDigitsV1` only for the systems some locale's numbers use,
//! so this serves them all, from the same file.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::Path;

use icu_decimal::provider::DecimalDigitsV1;
use icu_provider::prelude::*;
use icu_provider::{DataError, IterableDataProvider};

pub struct AllDigits {
    systems: BTreeMap<String, [char; 10]>,
}

/// The digits of the `numeric` numbering systems of CLDR's `numberingSystems.json`.
fn numeric_systems(zip: &Path) -> Result<BTreeMap<String, [char; 10]>, String> {
    let file = std::fs::File::open(zip).map_err(|e| format!("{}: {e}", zip.display()))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("{e}"))?;
    let mut text = String::new();
    zip.by_name("cldr-core/supplemental/numberingSystems.json")
        .map_err(|e| format!("numberingSystems.json: {e}"))?
        .read_to_string(&mut text)
        .map_err(|e| format!("numberingSystems.json: {e}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("numberingSystems.json: {e}"))?;
    let systems = json
        .pointer("/supplemental/numberingSystems")
        .and_then(serde_json::Value::as_object)
        .ok_or("numberingSystems.json has no numberingSystems")?;
    let mut out = BTreeMap::new();
    for (name, system) in systems {
        if system.get("_type").and_then(serde_json::Value::as_str) != Some("numeric") {
            continue;
        }
        let digits: Vec<char> = system
            .get("_digits")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .chars()
            .collect();
        let digits: [char; 10] = digits
            .try_into()
            .map_err(|d: Vec<char>| format!("{name} has {} digits, not 10", d.len()))?;
        out.insert(name.clone(), digits);
    }
    Ok(out)
}

impl AllDigits {
    pub fn new(cldr_zip: &Path) -> Result<Self, String> {
        let systems = numeric_systems(cldr_zip)?;
        if !systems.contains_key("latn") || systems.len() < 70 {
            return Err(format!(
                "numberingSystems.json lists only {} numeric systems",
                systems.len()
            ));
        }
        Ok(Self { systems })
    }
}

impl DataProvider<DecimalDigitsV1> for AllDigits {
    fn load(&self, req: DataRequest<'_>) -> Result<DataResponse<DecimalDigitsV1>, DataError> {
        match self.systems.get(req.id.marker_attributes.as_str()) {
            Some(digits) if req.id.locale.is_unknown() => Ok(DataResponse {
                metadata: DataResponseMetadata::default(),
                payload: DataPayload::from_owned(*digits),
            }),
            _ => Err(DataErrorKind::IdentifierNotFound.with_req(DecimalDigitsV1::INFO, req)),
        }
    }
}

impl IterableDataProvider<DecimalDigitsV1> for AllDigits {
    fn iter_ids(&self) -> Result<BTreeSet<DataIdentifierCow<'_>>, DataError> {
        Ok(self
            .systems
            .keys()
            .filter_map(|s| DataMarkerAttributes::try_from_str(s).ok())
            .map(|a| DataIdentifierCow::from_marker_attributes_owned(a.to_owned()))
            .collect())
    }
}

icu_provider::export::make_exportable_provider!(AllDigits, [DecimalDigitsV1,]);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_simple_digit_system() {
        let Ok(digits) = AllDigits::new(&crate::cldr_zip()) else {
            // No CLDR zip in this checkout's source cache.
            return;
        };
        assert_eq!(digits.systems.len(), 78);
        assert_eq!(digits.systems["mathbold"][1], '𝟏');
        assert_eq!(digits.systems["fullwide"][9], '９');
        assert_eq!(digits.systems["hanidec"][0], '〇');
        assert!(!digits.systems.contains_key("roman"));
    }
}
