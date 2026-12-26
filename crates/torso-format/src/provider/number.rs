//! Number-formatting data ICU4X doesn't carry, built by `torso-format-datagen` from CLDR JSON:
//! scientific and range symbols, compact currency patterns, and unit patterns for every unit
//! ECMA-402 sanctions.

use std::borrow::Cow;

use icu_provider::prelude::*;
use zerovec::{VarZeroVec, ZeroMap};

icu_provider::data_marker!(
    /// [`NumberMisc`], keyed by locale with the numbering system (`latn`, `arab`, …) as the marker
    /// attribute.
    TorsoNumberMiscV1,
    NumberMisc<'static>
);

icu_provider::data_marker!(
    /// [`CurrencyCompact`], keyed by locale with the numbering system as the marker attribute.
    TorsoCurrencyCompactV1,
    CurrencyCompact<'static>
);

icu_provider::data_marker!(
    /// [`UnitPatterns`], keyed by locale with `{length}-{unit}` (`short-kilometer`,
    /// `long-kilometer-per-hour`) or `{length}-per` as the marker attribute.
    TorsoUnitPatternsV1,
    UnitPatterns<'static>
);

/// CLDR `numbers/symbols-numberSystem-*` and `miscPatterns-numberSystem-*` entries that ICU4X's
/// decimal symbols leave out.
#[derive(Debug, Clone, PartialEq, yoke::Yokeable, zerofrom::ZeroFrom, serde::Deserialize)]
#[cfg_attr(feature = "datagen", derive(serde::Serialize, databake::Bake))]
#[cfg_attr(feature = "datagen", databake(path = torso_format::provider::number))]
pub struct NumberMisc<'data> {
    /// The scientific exponent separator, `E` in most locales.
    #[serde(borrow)]
    pub exponential: Cow<'data, str>,
    /// The sign `formatRange` puts in front of a range whose ends format the same, `~` in `en`.
    #[serde(borrow)]
    pub approximately_sign: Cow<'data, str>,
    /// The range pattern, `{0}–{1}` in most locales.
    #[serde(borrow)]
    pub range_pattern: Cow<'data, str>,
    /// The percent sign. ICU4X's percent data only has the `latn` one (`ar-EG` writes `٪؜`).
    #[serde(borrow)]
    pub percent_sign: Cow<'data, str>,
    /// `currencyFormats/unitPattern-count-{zero,one,two,few,many,other}` (`{0} {1}`, `{0}{1}` in
    /// `ja`), each empty when CLDR has none. ICU4X only applies root's.
    #[serde(borrow)]
    pub currency_patterns: VarZeroVec<'data, str>,
}

icu_provider::data_struct!(NumberMisc<'_>, #[cfg(feature = "datagen")]);

/// CLDR `currencyFormats-numberSystem-*/short/standard`: compact currency patterns such as
/// `¤0K`, which aren't always the decimal compact pattern wrapped in the currency pattern.
#[derive(Debug, Clone, PartialEq, yoke::Yokeable, zerofrom::ZeroFrom, serde::Deserialize)]
#[cfg_attr(feature = "datagen", derive(serde::Serialize, databake::Bake))]
#[cfg_attr(feature = "datagen", databake(path = torso_format::provider::number))]
#[yoke(prove_covariance_manually)]
pub struct CurrencyCompact<'data> {
    /// Patterns keyed by [`CurrencyCompact::key`]: the magnitude of the CLDR type (`1000` → 3),
    /// the plural category, and whether it's the `alt-alphaNextToNumber` variant.
    #[serde(borrow)]
    pub patterns: ZeroMap<'data, u16, str>,
}

icu_provider::data_struct!(CurrencyCompact<'_>, #[cfg(feature = "datagen")]);

impl CurrencyCompact<'_> {
    /// The key of a pattern: magnitude, plural category index (`zero`…`other` = 0…5) and whether
    /// it's the variant for an alphabetic currency symbol next to the number.
    pub fn key(magnitude: u8, plural: u8, alpha: bool) -> u16 {
        (u16::from(magnitude) << 4) | (u16::from(plural) << 1) | u16::from(alpha)
    }
}

/// One unit's CLDR patterns at one length (`units/{long,short,narrow}/{category}-{unit}`).
#[derive(Debug, Clone, PartialEq, yoke::Yokeable, zerofrom::ZeroFrom, serde::Deserialize)]
#[cfg_attr(feature = "datagen", derive(serde::Serialize, databake::Bake))]
#[cfg_attr(feature = "datagen", databake(path = torso_format::provider::number))]
pub struct UnitPatterns<'data> {
    /// For a unit: `unitPattern-count-{zero,one,two,few,many,other}` then `perUnitPattern`, each
    /// empty when CLDR has none. For the `{length}-per` attribute: only `compoundUnitPattern`.
    #[serde(borrow)]
    pub patterns: VarZeroVec<'data, str>,
}

icu_provider::data_struct!(UnitPatterns<'_>, #[cfg(feature = "datagen")]);

/// Index of `perUnitPattern` in [`UnitPatterns::patterns`].
pub const PER_UNIT_PATTERN: usize = 6;

/// The units ECMA-402 sanctions (`IsSanctionedSingleUnitIdentifier`), with their CLDR category.
pub const SANCTIONED_UNITS: &[(&str, &str)] = &[
    ("acre", "area"),
    ("bit", "digital"),
    ("byte", "digital"),
    ("celsius", "temperature"),
    ("centimeter", "length"),
    ("day", "duration"),
    ("degree", "angle"),
    ("fahrenheit", "temperature"),
    ("fluid-ounce", "volume"),
    ("foot", "length"),
    ("gallon", "volume"),
    ("gigabit", "digital"),
    ("gigabyte", "digital"),
    ("gram", "mass"),
    ("hectare", "area"),
    ("hour", "duration"),
    ("inch", "length"),
    ("kilobit", "digital"),
    ("kilobyte", "digital"),
    ("kilogram", "mass"),
    ("kilometer", "length"),
    ("liter", "volume"),
    ("megabit", "digital"),
    ("megabyte", "digital"),
    ("meter", "length"),
    ("microsecond", "duration"),
    ("mile", "length"),
    ("mile-scandinavian", "length"),
    ("milliliter", "volume"),
    ("millimeter", "length"),
    ("millisecond", "duration"),
    ("minute", "duration"),
    ("month", "duration"),
    ("nanosecond", "duration"),
    ("ounce", "mass"),
    ("percent", "concentr"),
    ("petabyte", "digital"),
    ("pound", "mass"),
    ("second", "duration"),
    ("stone", "mass"),
    ("terabit", "digital"),
    ("terabyte", "digital"),
    ("week", "duration"),
    ("yard", "length"),
    ("year", "duration"),
];

/// Splits a well-formed `X-per-Y` unit identifier into its sanctioned parts.
pub fn split_per(unit: &str) -> Option<(&str, &str)> {
    let i = unit.find("-per-")?;
    let (num, den) = (&unit[..i], &unit[i + 5..]);
    let ok = |u: &str| SANCTIONED_UNITS.iter().any(|(name, _)| *name == u);
    (ok(num) && ok(den)).then_some((num, den))
}
