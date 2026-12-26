//! `Intl.supportedValuesOf(key)` (ECMA-402 §8.3.2): the calendars, collations, currencies,
//! numbering systems, time zones and units this engine and the loaded pack support, each list
//! sorted in code unit order and free of duplicates.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use icu_collator::provider::CollationMetadataV1;
use icu_decimal::provider::DecimalDigitsV1;
use icu_experimental::dimension::provider::currency::displayname::CurrencyDisplaynameV1;
use icu_experimental::dimension::provider::currency::extended::CurrencyExtendedDataV1;
use icu_provider::IterableDynamicDataProvider;
use icu_provider::prelude::*;
use icu_time::zone::iana::IanaParserExtended;

use crate::data;
use crate::datetime::{DateTimeFormat, DateTimeFormatOptions};
use crate::error::{Result, range};
use crate::number::supported_units;

/// ECMA-402's calendar types (the Intl era and monthCode table), in canonical form: no `islamic`
/// (which resolves to `islamic-tbla`) or `islamic-rgsa`. `supportedValuesOf` keeps those a
/// `DateTimeFormat` resolves to themselves, so the list is what `{ calendar }` really gives.
const CALENDARS: &[&str] = &[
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
];

/// `Intl.supportedValuesOf(key)`: `"calendar"`, `"collation"`, `"currency"`,
/// `"numberingSystem"`, `"timeZone"` or `"unit"`. Any other key is a `RangeError`.
pub fn supported_values_of(key: &str) -> Result<Vec<String>> {
    const KEYS: [&str; 6] = [
        "calendar",
        "collation",
        "currency",
        "numberingSystem",
        "timeZone",
        "unit",
    ];
    // The pack can't change once loaded, so each list is worked out once.
    static LISTS: [OnceLock<Vec<String>>; 6] = [const { OnceLock::new() }; 6];
    let index = KEYS
        .iter()
        .position(|k| *k == key)
        .ok_or_else(|| range(format!("Invalid key : {key}")))?;
    if let Some(list) = LISTS[index].get() {
        return Ok(list.clone());
    }
    let set = match key {
        "calendar" => calendars()?,
        "collation" => collations()?,
        "currency" => currencies()?,
        "numberingSystem" => numbering_systems()?,
        "timeZone" => time_zones()?,
        _ => supported_units().into_iter().collect(),
    };
    // A BTreeSet of Strings iterates in byte order, which for these ASCII identifiers is the
    // code unit order the spec asks for.
    let list: Vec<String> = set.into_iter().collect();
    Ok(LISTS[index].get_or_init(|| list).clone())
}

fn calendars() -> Result<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    for &calendar in CALENDARS {
        let options = DateTimeFormatOptions {
            calendar: Some(calendar.to_owned()),
            time_zone: Some("UTC".to_owned()),
            ..Default::default()
        };
        // A calendar the pack has no data for, or that resolves to another, is left out.
        if let Ok(f) = DateTimeFormat::new(&["und".to_owned()], &options)
            && f.resolved_options().calendar == calendar
        {
            out.insert(calendar.to_owned());
        }
    }
    // Fails only when the pack can't format dates at all.
    if out.is_empty() {
        DateTimeFormat::new(&["und".to_owned()], &DateTimeFormatOptions::default())?;
    }
    Ok(out)
}

/// The marker attributes of every entry the pack holds for `marker`, in any locale.
fn attributes(marker: DataMarkerInfo) -> Result<BTreeSet<String>> {
    let pack = data::pack()?;
    Ok(match pack.provider.inner().iter_ids_for_marker(marker) {
        Ok(ids) => ids
            .iter()
            .map(|id| id.marker_attributes.to_string())
            .filter(|a| !a.is_empty())
            .collect(),
        // A pack built without this component.
        Err(e) if e.kind == DataErrorKind::MarkerNotFound => BTreeSet::new(),
        Err(e) => return Err(e.into()),
    })
}

/// Collation types with a tailoring in the pack (`phonebk`, `pinyin`, …); `standard` and
/// `search` are never `co` values (ECMA-402 §10.2.3).
fn collations() -> Result<BTreeSet<String>> {
    let mut out = attributes(CollationMetadataV1::INFO)?;
    out.retain(|c| c != "standard" && c != "search");
    Ok(out)
}

/// ISO 4217 codes the pack has names for (and so `currencyDisplay: "name"` and
/// `DisplayNames` know), upper-cased.
fn currencies() -> Result<BTreeSet<String>> {
    let mut codes = attributes(CurrencyExtendedDataV1::INFO)?;
    codes.extend(attributes(CurrencyDisplaynameV1::INFO)?);
    Ok(codes
        .into_iter()
        .filter(|c| c.len() == 3 && c.bytes().all(|b| b.is_ascii_alphabetic()))
        .map(|c| c.to_ascii_uppercase())
        .collect())
}

/// Numbering systems with digits in the pack: every CLDR system with simple digits (ECMA-402's
/// table; the datagen exports them all, not only those locales use).
fn numbering_systems() -> Result<BTreeSet<String>> {
    attributes(DecimalDigitsV1::INFO)
}

/// ECMA-402's `AvailablePrimaryTimeZoneIdentifiers`: one IANA name per zone, the primary one
/// (see [`crate::datetime::primary_zone`]): `Asia/Kolkata`, not the `Asia/Calcutta` link; the
/// per-country links in `zone.tab`, such as `Africa/Accra`, count as their own; `UTC` for UTC.
/// Every name is one the bundled tz database (`jiff`, tzdb 2026f) resolves. In 2026f the System V
/// names with DST (`EST5EDT`) are Zones again (in `backward`, with their own rules), so they're
/// primary; `EST`, `CET` and the like are Links (`America/Panama`, `Europe/Brussels`).
fn time_zones() -> Result<BTreeSet<String>> {
    let parser = IanaParserExtended::try_new_with_buffer_provider(data::provider()?)?;
    let mut out = BTreeSet::new();
    for zone in parser.as_borrowed().iter() {
        if let Some(name) = crate::datetime::primary_zone(zone.canonical)? {
            out.insert(name.to_owned());
        }
    }
    Ok(out)
}
