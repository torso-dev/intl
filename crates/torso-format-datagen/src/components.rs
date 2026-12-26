//! Data-pack components: the groups of data markers an app can choose to ship
//! (`torso-format-datagen --components numbers,dates`), so a pack holds only what the app formats.
//!
//! [`MARKER_COMPONENTS`] is the one table that maps every marker the engine loads to the
//! components that need it. The datagen refuses to build a pack containing a marker the table
//! doesn't know, so adding a formatter means adding its markers here (and to `markers()` in
//! `main.rs`), and tagging its constructor's data errors with the component name in the engine
//! (`error::in_component`), so a pack built without it says what to add.

/// Every component, in the order `--components` documents them.
pub const COMPONENTS: &[&str] = &[
    "numbers",
    "dates",
    "plurals",
    "lists",
    "relative",
    "durations",
    "messages",
    "displaynames",
    "collation",
    "segmentation",
];

/// Components whose formatters are built on other components' formatters, and so need their
/// data too: `--components durations` also builds in `numbers`, `lists` and `plurals`.
/// [`with_dependencies`] applies this; the engine checks the pack's component list.
pub const DEPENDENCIES: &[(&str, &[&str])] = &[
    // Intl.RelativeTimeFormat formats its number with an Intl.NumberFormat.
    ("relative", &["numbers", "plurals"]),
    // Intl.DurationFormat: a NumberFormat per unit, joined by a ListFormat.
    ("durations", &["numbers", "lists", "plurals"]),
    // MessageFormat: `number`, `date`/`time` and `plural`/`selectordinal` arguments.
    ("messages", &["numbers", "dates", "plurals"]),
];

/// `components` plus every component they depend on ([`DEPENDENCIES`]), in [`COMPONENTS`] order.
pub fn with_dependencies(components: &[String]) -> Vec<String> {
    let needed = |c: &str| {
        components.iter().any(|s| s == c)
            || DEPENDENCIES
                .iter()
                .any(|(of, deps)| deps.contains(&c) && components.iter().any(|s| s == of))
    };
    COMPONENTS
        .iter()
        .filter(|c| needed(c))
        .map(|c| (*c).to_owned())
        .collect()
}

/// Locale canonicalization and fallback: in every pack, whatever the components.
const CORE: &[&str] = &[];

/// Marker-name prefixes and the components that need markers starting with them. The first
/// matching prefix wins, so more specific prefixes come first. An empty list means the marker is
/// part of every pack (locale canonicalization and fallback).
///
/// To add a formatter: list its markers' prefixes (or full names) with the components that use
/// them. A marker shared by several components (decimal symbols, plural rules) lists them all,
/// and is included when any of them is.
pub const MARKER_COMPONENTS: &[(&str, &[&str])] = &[
    // Locale canonicalization, likely subtags and fallback parents.
    ("LocaleAliases", CORE),
    ("LocaleLikelySubtags", CORE),
    ("LocaleParents", CORE),
    ("PackManifest", CORE),
    // Intl.DisplayNames (ICU4X's experimental zero-map markers plus Torso's own).
    ("LocaleNames", &["displaynames"]),
    ("CurrencyDisplayname", &["displaynames"]),
    ("DisplayNames", &["displaynames"]),
    // Intl.NumberFormat.
    ("Currency", &["numbers"]),
    ("DecimalPercent", &["numbers"]),
    ("DecimalCompact", &["numbers"]),
    ("Units", &["numbers"]),
    // Torso's own number data: exponent symbols, compact currency patterns and unit patterns.
    // DurationFormat and MessageFormat format numbers and units through NumberFormat.
    ("TorsoNumberMisc", &["numbers", "durations", "messages"]),
    ("TorsoCurrencyCompact", &["numbers", "messages"]),
    ("TorsoUnitPatterns", &["numbers", "durations", "messages"]),
    // Digits and symbols: anything that prints a number.
    (
        "Decimal",
        &["numbers", "dates", "relative", "durations", "messages"],
    ),
    // Plural rules: PluralRules itself, and plural-dependent names.
    (
        "Plurals",
        &["plurals", "numbers", "relative", "durations", "messages"],
    ),
    // Intl.RelativeTimeFormat.
    ("DatetimeRelative", &["relative"]),
    // Intl.DateTimeFormat.
    ("Datetime", &["dates"]),
    ("Timezone", &["dates"]),
    ("Calendar", &["dates"]),
    // Intl.ListFormat.
    ("List", &["lists"]),
    // Intl.Collator (with the NFD data it normalizes through).
    ("Collation", &["collation"]),
    ("Normalizer", &["collation"]),
    // Intl.Segmenter.
    ("Segmenter", &["segmentation"]),
];

/// The components that need the marker named `name` (e.g. `DecimalSymbolsV1`): an empty slice
/// for markers every pack has, `None` for a marker missing from [`MARKER_COMPONENTS`].
pub fn components_for_marker(name: &str) -> Option<&'static [&'static str]> {
    MARKER_COMPONENTS
        .iter()
        .find(|(prefix, _)| name.starts_with(prefix))
        .map(|(_, components)| *components)
}
