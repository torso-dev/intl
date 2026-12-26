//! Data for `Intl.DisplayNames` that ICU4X has no markers for, from CLDR's
//! `localeDisplayNames.json` (locale display patterns, calendar names) and `dateFields.json`
//! (date-time field names). Built by `torso-format-datagen`.

use std::borrow::Cow;

use zerovec::{VarZeroVec, ZeroMap};

icu_provider::data_marker!(
    /// How a locale's name is put together from its subtags' names: `English (Latin, Canada)`.
    DisplayNamesLocalePatternV1,
    LocaleDisplayPattern<'static>
);

icu_provider::data_marker!(
    /// Calendar names (`type: "calendar"`), keyed by BCP 47 calendar ID.
    DisplayNamesCalendarV1,
    CodeDisplayNames<'static>
);

icu_provider::data_marker!(
    /// Short region names (`GB` → UK, `US` → US), keyed by region code. ICU4X's region markers
    /// drop short names equal to the code, which would make `style: "short"` give the long name.
    DisplayNamesRegionShortV1,
    CodeDisplayNames<'static>
);

icu_provider::data_marker!(
    /// Date-time field names (`type: "dateTimeField"`), in [`DATE_TIME_FIELDS`] order.
    DisplayNamesDateTimeFieldV1,
    DateTimeFieldDisplayNames<'static>
);

/// The markers in this module.
pub const MARKERS: &[icu_provider::DataMarkerInfo] = &[
    <DisplayNamesLocalePatternV1 as icu_provider::DataMarker>::INFO,
    <DisplayNamesCalendarV1 as icu_provider::DataMarker>::INFO,
    <DisplayNamesRegionShortV1 as icu_provider::DataMarker>::INFO,
    <DisplayNamesDateTimeFieldV1 as icu_provider::DataMarker>::INFO,
];

/// CLDR's `localeDisplayPattern`.
#[derive(Debug, PartialEq, Clone, yoke::Yokeable, zerofrom::ZeroFrom, serde::Deserialize)]
#[cfg_attr(feature = "datagen", derive(serde::Serialize, databake::Bake))]
#[cfg_attr(feature = "datagen", databake(path = torso_format::provider::display_names))]
pub struct LocaleDisplayPattern<'data> {
    /// `localePattern`, e.g. `{0} ({1})`: `{0}` is the language, `{1}` the qualifiers.
    #[serde(borrow)]
    pub pattern: Cow<'data, str>,
    /// `localeSeparator`, e.g. `{0}, {1}`, joining qualifiers.
    #[serde(borrow)]
    pub separator: Cow<'data, str>,
}

icu_provider::data_struct!(LocaleDisplayPattern<'_>, #[cfg(feature = "datagen")]);

/// Names keyed by code: calendar names, region short names.
#[derive(
    Debug, PartialEq, Clone, Default, yoke::Yokeable, zerofrom::ZeroFrom, serde::Deserialize,
)]
#[cfg_attr(feature = "datagen", derive(serde::Serialize, databake::Bake))]
#[cfg_attr(feature = "datagen", databake(path = torso_format::provider::display_names))]
#[yoke(prove_covariance_manually)]
pub struct CodeDisplayNames<'data> {
    /// Code (a BCP 47 calendar ID such as `gregory`, a region such as `GB`) → name.
    #[serde(borrow)]
    pub names: ZeroMap<'data, str, str>,
}

icu_provider::data_struct!(CodeDisplayNames<'_>, #[cfg(feature = "datagen")]);

/// The `dateTimeField` codes, in the order [`DateTimeFieldDisplayNames::names`] stores them.
pub const DATE_TIME_FIELDS: [&str; 12] = [
    "era",
    "year",
    "quarter",
    "month",
    "weekOfYear",
    "weekday",
    "day",
    "dayPeriod",
    "hour",
    "minute",
    "second",
    "timeZoneName",
];

/// Date-time field display names.
#[derive(
    Debug, PartialEq, Clone, Default, yoke::Yokeable, zerofrom::ZeroFrom, serde::Deserialize,
)]
#[cfg_attr(feature = "datagen", derive(serde::Serialize, databake::Bake))]
#[cfg_attr(feature = "datagen", databake(path = torso_format::provider::display_names))]
pub struct DateTimeFieldDisplayNames<'data> {
    /// For each of [`DATE_TIME_FIELDS`], its long, short and narrow name: `3 * 12` entries.
    #[serde(borrow)]
    pub names: VarZeroVec<'data, str>,
}

icu_provider::data_struct!(DateTimeFieldDisplayNames<'_>, #[cfg(feature = "datagen")]);
