//! The pack manifest: what a data pack was built with, so the engine can tell which locales it can
//! format in and name the component a formatter is missing.

use zerovec::VarZeroVec;

icu_provider::data_marker!(
    /// What the pack holds. Packs built before it existed have none.
    PackManifestV1,
    PackManifest<'static>,
    is_singleton = true
);

/// The markers in this module.
pub const MARKERS: &[icu_provider::DataMarkerInfo] =
    &[<PackManifestV1 as icu_provider::DataMarker>::INFO];

/// See [`PackManifestV1`].
#[derive(
    Debug, PartialEq, Clone, Default, yoke::Yokeable, zerofrom::ZeroFrom, serde::Deserialize,
)]
#[cfg_attr(feature = "datagen", derive(serde::Serialize, databake::Bake))]
#[cfg_attr(feature = "datagen", databake(path = torso_format::provider::pack))]
pub struct PackManifest<'data> {
    /// The components built in (`torso-format-datagen --components`), e.g. `numbers`.
    #[serde(borrow)]
    pub components: VarZeroVec<'data, str>,
    /// The languages (`en`, `fr`, …) with locale data, for locale negotiation. A component such as
    /// collation has data only for tailored locales, so its markers alone can't say this.
    #[serde(borrow)]
    pub languages: VarZeroVec<'data, str>,
}

icu_provider::data_struct!(PackManifest<'_>, #[cfg(feature = "datagen")]);
