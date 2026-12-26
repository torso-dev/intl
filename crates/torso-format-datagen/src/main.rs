//! Builds the Torso Format data pack: CLDR locale data for exactly the markers the engine loads,
//! at the CLDR version ICU4X was tested against and the tzdb version `jiff` bundles, so zone names
//! and zone offsets always come from the same tz release.
//!
//! ```sh
//! cargo run --release -p torso-format-datagen -- crates/torso-format/data/torso-format.postcard
//! cargo run --release -p torso-format-datagen -- web.postcard --locales en,fr,de-CH
//! cargo run --release -p torso-format-datagen -- web.postcard --components numbers,dates
//! ```
//!
//! `--components` picks which formatters the pack serves (default: all of them; see
//! [`components`]), plus the components those formatters are built on (`durations` brings
//! `numbers`, `lists` and `plurals`). A formatter whose component was left out throws a
//! `DataError` naming it.
//!
//! Sources are downloaded on first run and cached under `$ICU4X_SOURCE_CACHE` (default: the system
//! temp dir). Where the network can't reach unicode.org or iana.org, prefill that cache with
//! `scripts/format-data-sources.sh`.

// A command-line tool: stderr is its output.
#![allow(clippy::print_stderr)]

extern crate alloc;

mod components;
mod datetime;
mod digits;
mod display_names;
mod manifest;
mod number;

use std::collections::BTreeSet;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::process::ExitCode;

use icu_provider::DataMarkerInfo;
use icu_provider::export::ExportableProvider;
use icu_provider::prelude::*;
use icu_provider_adapters::fork::ForkByMarkerProvider;
use icu_provider_export::blob_exporter::BlobExporter;
use icu_provider_export::prelude::*;
use icu_provider_source::SourceDataProvider;

use crate::components::{COMPONENTS, components_for_marker, with_dependencies};
use crate::display_names::DisplayNamesProvider;
use crate::manifest::ManifestProvider;

/// Every marker the engine can load. [`components::MARKER_COMPONENTS`] says which component each
/// belongs to; `--components` keeps those of the chosen ones.
fn markers() -> Vec<DataMarkerInfo> {
    let experimental = icu_experimental::provider::MARKERS
        .iter()
        .copied()
        .filter(|m| {
            let name = m.id.name();
            [
                "Currency",
                "DecimalPercent",
                // Number formatting no longer reads these (units come from
                // `TorsoUnitPatternsV1`); they're about 1 MB of the pack, so drop them unless
                // another formatter needs them.
                "UnitsNames",
                "UnitsEssentials",
                "DatetimeRelative",
                // Intl.DurationFormat's digital clock: separator and hour padding.
                "UnitsDurationDigital",
                // Intl.DisplayNames: the zero-map markers (one payload per locale).
                "LocaleNames",
            ]
            .iter()
            .any(|p| name.starts_with(p))
        });
    let collation = [
        icu_collator::provider::CollationRootV1::INFO,
        icu_collator::provider::CollationTailoringV1::INFO,
        icu_collator::provider::CollationDiacriticsV1::INFO,
        icu_collator::provider::CollationJamoV1::INFO,
        icu_collator::provider::CollationMetadataV1::INFO,
        icu_collator::provider::CollationReorderingV1::INFO,
        icu_collator::provider::CollationSpecialPrimariesV1::INFO,
        icu_normalizer::provider::NormalizerNfdDataV1::INFO,
        icu_normalizer::provider::NormalizerNfdTablesV1::INFO,
    ];
    // Rule-based grapheme, word and sentence breaking, plus the dictionaries word breaking uses
    // for scripts without spaces. Line breaking and the LSTM models aren't used.
    let segmentation = [
        icu_segmenter::provider::SegmenterBreakGraphemeClusterV1::INFO,
        icu_segmenter::provider::SegmenterBreakWordV1::INFO,
        icu_segmenter::provider::SegmenterBreakWordOverrideV1::INFO,
        icu_segmenter::provider::SegmenterBreakSentenceV1::INFO,
        icu_segmenter::provider::SegmenterBreakSentenceOverrideV1::INFO,
        icu_segmenter::provider::SegmenterDictionaryAutoV2::INFO,
        icu_segmenter::provider::SegmenterDictionaryExtendedV2::INFO,
    ];
    icu_decimal::provider::MARKERS
        .iter()
        // Not the range markers: `formatRange` uses CLDR intervalFormats (DatetimeExtrasV1).
        .chain(
            icu_datetime::provider::MARKERS
                .iter()
                .filter(|m| !m.id.name().starts_with("DatetimePatternsRange")),
        )
        .chain(icu_time::provider::MARKERS)
        .chain(icu_calendar::provider::MARKERS)
        .chain(icu_plurals::provider::MARKERS)
        .chain(icu_list::provider::MARKERS)
        .copied()
        // Canonicalization and fallback only; no exemplar characters or display names.
        .chain(icu_locale::provider::MARKERS.iter().copied().filter(|m| {
            let name = m.id.name();
            name.starts_with("LocaleAliases") || name.starts_with("LocaleLikelySubtags")
        }))
        .chain([
            icu_locale_fallback::provider::LocaleLikelySubtagsLanguageV1::INFO,
            icu_locale_fallback::provider::LocaleParentsV1::INFO,
        ])
        .chain(experimental)
        .chain(collation)
        .chain(segmentation)
        .chain(torso_format::provider::display_names::MARKERS.iter().copied())
        .chain([torso_format::provider::datetime::DatetimeExtrasV1::INFO])
        .chain(number::markers())
        .collect()
}

/// The word-break dictionaries ICU uses (Chinese/Japanese, Burmese, Khmer, Lao, Thai), with the
/// languages they're for. They're root data, so `--locales` alone wouldn't drop them; a pack
/// built for other languages leaves them out (2.9 MB, mostly `cjdict`), and text in those
/// scripts then breaks by rule (per character) instead.
const SEGMENTER_MODELS: [(&str, &[&str]); 5] = [
    ("cjdict", &["ja", "zh", "yue"]),
    ("burmesedict", &["my"]),
    ("khmerdict", &["km"]),
    ("laodict", &["lo"]),
    ("thaidict", &["th"]),
];

fn segmenter_models(args: &Args) -> Vec<String> {
    let requested: Option<Vec<String>> = args.locales.as_ref().map(|list| {
        list.iter()
            .filter_map(|l| l.parse::<DataLocale>().ok())
            .map(|l| l.language.to_string())
            .collect()
    });
    SEGMENTER_MODELS
        .iter()
        .filter(|(_, languages)| {
            requested
                .as_ref()
                .is_none_or(|r| r.iter().any(|l| languages.contains(&l.as_str())))
        })
        .map(|(model, _)| (*model).to_owned())
        .collect()
}

/// Collation tailorings beyond the default ones: `usage: "search"` uses the locale's search
/// collation, as ICU does. (`searchjl`, Korean initial-consonant search, isn't reachable from
/// `Intl`.)
const ADDITIONAL_COLLATIONS: [&str; 1] = ["search"];

struct Args {
    out: PathBuf,
    locales: Option<Vec<String>>,
    components: Vec<String>,
}

fn parse_components(list: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for c in list.split(',').map(str::trim).filter(|c| !c.is_empty()) {
        if c == "all" {
            out.extend(COMPONENTS.iter().map(|c| (*c).to_owned()));
        } else if COMPONENTS.contains(&c) {
            out.push(c.to_owned());
        } else {
            return Err(format!(
                "unknown component {c}; expected some of {}",
                COMPONENTS.join(",")
            ));
        }
    }
    if out.is_empty() {
        return Err("--components needs at least one component".into());
    }
    // Canonical order, no duplicates, with what the chosen components' formatters build on.
    Ok(with_dependencies(&out))
}

fn parse_args() -> Result<Args, String> {
    let mut out = None;
    let mut locales = None;
    let mut components = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--locales" => {
                let list = args
                    .next()
                    .ok_or("--locales needs a comma-separated list")?;
                locales = Some(list.split(',').map(|s| s.trim().to_owned()).collect());
            }
            "--components" => {
                let list = args
                    .next()
                    .ok_or("--components needs a comma-separated list")?;
                components = Some(parse_components(&list)?);
            }
            "-h" | "--help" => return Err(String::new()),
            _ if out.is_none() => out = Some(PathBuf::from(arg)),
            _ => return Err(format!("unexpected argument {arg}")),
        }
    }
    Ok(Args {
        out: out.ok_or("missing output path")?,
        locales,
        components: components
            .unwrap_or_else(|| COMPONENTS.iter().map(|c| (*c).to_owned()).collect()),
    })
}

/// Where ICU4X's downloader caches the CLDR JSON release (see `icu_provider_source`).
fn cldr_zip() -> PathBuf {
    let tag = SourceDataProvider::TESTED_CLDR_TAG;
    std::env::var_os("ICU4X_SOURCE_CACHE")
        .map_or_else(
            || std::env::temp_dir().join("icu4x-source-cache"),
            PathBuf::from,
        )
        .join(format!(
            "github.com/unicode-org/cldr-json/releases/download/{tag}/cldr-{tag}-json-full.zip"
        ))
}

/// The chosen components' markers. Fails on a marker [`components::MARKER_COMPONENTS`] doesn't
/// map, so a new formatter can't silently end up in every pack (or none).
fn selected_markers(components: &[String]) -> Result<Vec<DataMarkerInfo>, String> {
    let mut out = Vec::new();
    let mut unmapped = Vec::new();
    for marker in markers() {
        match components_for_marker(marker.id.name()) {
            None => unmapped.push(marker.id.name()),
            Some(needed) => {
                if needed.is_empty() || needed.iter().any(|c| components.iter().any(|s| s == c)) {
                    out.push(marker);
                }
            }
        }
    }
    if !unmapped.is_empty() {
        return Err(format!(
            "no component for markers {}: add them to MARKER_COMPONENTS in \
             crates/torso-format-datagen/src/components.rs",
            unmapped.join(", ")
        ));
    }
    Ok(out)
}

/// Languages with data in the pack, for the manifest: every language some chosen marker has
/// locale data for, limited to `--locales`. Collation and segmentation are mostly root data, so
/// with those every CLDR locale counts, as it does for `Intl` in browsers.
fn languages(
    provider: &impl ExportableProvider,
    markers: &[DataMarkerInfo],
    args: &Args,
) -> Result<BTreeSet<String>, String> {
    let mut probe: Vec<DataMarkerInfo> = markers.to_vec();
    if args
        .components
        .iter()
        .any(|c| c == "collation" || c == "segmentation")
    {
        probe.push(icu_decimal::provider::DecimalSymbolsV1::INFO);
        probe.push(icu_plurals::provider::PluralsCardinalV1::INFO);
    }
    let requested: Option<BTreeSet<String>> = args.locales.as_ref().map(|list| {
        list.iter()
            .filter_map(|l| l.parse::<DataLocale>().ok())
            .map(|l| l.language.to_string())
            .collect()
    });
    let mut out = BTreeSet::new();
    for marker in probe {
        if marker.is_singleton {
            continue;
        }
        let ids = provider
            .iter_ids_for_marker(marker)
            .map_err(|e| format!("listing {:?}: {e}", marker.id))?;
        for id in ids {
            let language = id.locale.language;
            if language.is_unknown() {
                continue;
            }
            let language = language.to_string();
            if requested.as_ref().is_none_or(|r| r.contains(&language)) {
                out.insert(language);
            }
        }
    }
    Ok(out)
}

fn run(args: &Args) -> Result<(), String> {
    if SourceDataProvider::TESTED_CLDR_TAG != torso_format::CLDR_VERSION {
        return Err(format!(
            "torso_format::CLDR_VERSION is {} but ICU4X is tested against CLDR {}; update it",
            torso_format::CLDR_VERSION,
            SourceDataProvider::TESTED_CLDR_TAG
        ));
    }
    // Have ICU4X fetch (or find) the CLDR JSON zip, which the custom markers are built from too.
    let icu = SourceDataProvider::new().with_tzdb_for_tag(torso_format::TZDB_VERSION);
    DataProvider::<icu_plurals::provider::PluralsCardinalV1>::load(
        &icu,
        DataRequest {
            id: DataIdentifierBorrowed::for_locale(&DataLocale::default()),
            ..Default::default()
        },
    )
    .map_err(|e| format!("loading CLDR: {e}"))?;
    let fallbacker = LocaleFallbacker::try_new_unstable(&icu)
        .map_err(|e| format!("loading fallback data: {e}"))?;
    let families: Vec<DataLocaleFamily> = match &args.locales {
        None => vec![DataLocaleFamily::FULL],
        Some(list) => list
            .iter()
            .map(|l| {
                l.parse::<DataLocale>()
                    .map(|l| DataLocaleFamily::with_descendants(l.into_locale().into()))
                    .map_err(|e| format!("bad locale {l}: {e}"))
            })
            .collect::<Result<_, _>>()?,
    };
    let mut markers = selected_markers(&args.components)?;
    let names = if args.components.iter().any(|c| c == "displaynames") {
        DisplayNamesProvider::from_cldr_zip(&cldr_zip())?
    } else {
        DisplayNamesProvider::default()
    };
    // Torso Format's own markers first; everything else is ICU4X's.
    // Digits for every simple-digit numbering system ahead of ICU4X's, which has only the
    // systems locales use.
    let digits = digits::AllDigits::new(&cldr_zip())?;
    let source = ForkByMarkerProvider::new(
        number::CldrNumbers::new(SourceDataProvider::TESTED_CLDR_TAG)?,
        ForkByMarkerProvider::new(
            digits,
            ForkByMarkerProvider::new(
                icu,
                datetime::DatetimeProvider::new(SourceDataProvider::TESTED_CLDR_TAG),
            ),
        ),
    );
    let data = ForkByMarkerProvider::new(source, names);
    let manifest = ManifestProvider {
        components: args.components.clone(),
        languages: languages(&data, &markers, args)?,
    };
    let provider = ForkByMarkerProvider::new(data, manifest);
    markers.extend(torso_format::provider::pack::MARKERS);

    let file =
        File::create(&args.out).map_err(|e| format!("creating {}: {e}", args.out.display()))?;
    ExportDriver::new(
        families,
        // Maximal: the pack is read in place, so smaller beats faster to build.
        DeduplicationStrategy::Maximal.into(),
        fallbacker,
    )
    .with_markers(markers)
    .with_additional_collations(ADDITIONAL_COLLATIONS.map(String::from))
    .with_segmenter_models(segmenter_models(args))
    .export(
        &provider,
        BlobExporter::new_with_sink(Box::new(BufWriter::new(file))),
    )
    .map_err(|e| format!("export failed: {e}"))?;
    Ok(())
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("{e}");
            }
            eprintln!(
                "usage: torso-format-datagen <out.postcard> [--locales en,fr,…] \
                 [--components {}]",
                COMPONENTS.join(",")
            );
            return ExitCode::FAILURE;
        }
    };
    match run(&args) {
        Ok(()) => {
            eprintln!(
                "wrote {} (CLDR {}, tzdb {}; components: {})",
                args.out.display(),
                torso_format::CLDR_VERSION,
                torso_format::TZDB_VERSION,
                args.components.join(",")
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_marker_has_a_component() {
        let all: Vec<String> = COMPONENTS.iter().map(|c| (*c).to_owned()).collect();
        assert_eq!(selected_markers(&all).unwrap().len(), markers().len());
        // Core markers (fallback, aliases) are in every pack.
        let lists = selected_markers(&["lists".to_owned()]).unwrap();
        let names: Vec<&str> = lists.iter().map(|m| m.id.name()).collect();
        assert!(names.contains(&"ListAndV1"));
        assert!(names.contains(&"LocaleParentsV1"));
        assert!(!names.iter().any(|n| n.starts_with("Collation")));
    }

    #[test]
    fn dictionaries_follow_locales() {
        let args = |locales: Option<&[&str]>| Args {
            out: PathBuf::new(),
            locales: locales.map(|l| l.iter().map(|s| (*s).to_owned()).collect()),
            components: vec!["segmentation".into()],
        };
        assert_eq!(segmenter_models(&args(None)).len(), SEGMENTER_MODELS.len());
        assert_eq!(
            segmenter_models(&args(Some(&["en", "th-TH"]))),
            ["thaidict"]
        );
        assert_eq!(segmenter_models(&args(Some(&["zh-Hant"]))), ["cjdict"]);
        assert_eq!(
            segmenter_models(&args(Some(&["en", "fr"]))),
            Vec::<String>::new()
        );
    }

    #[test]
    fn components_parse() {
        assert_eq!(
            parse_components("segmentation, numbers,numbers").unwrap(),
            ["numbers", "segmentation"]
        );
        assert_eq!(parse_components("all").unwrap().len(), COMPONENTS.len());
        assert!(parse_components("numbers,bogus").is_err());
        // Formatters built on others bring those components' data along.
        assert_eq!(
            parse_components("durations").unwrap(),
            ["numbers", "plurals", "lists", "durations"]
        );
        assert_eq!(
            parse_components("messages").unwrap(),
            ["numbers", "dates", "plurals", "messages"]
        );
        assert_eq!(
            parse_components("relative").unwrap(),
            ["numbers", "plurals", "relative"]
        );
        assert_eq!(parse_components("lists").unwrap(), ["lists"]);
        assert!(parse_components("").is_err());
    }
}
