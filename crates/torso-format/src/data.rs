//! The data pack: one ICU4X postcard blob holding every locale the engine can format in.
//!
//! The pack is loaded once per process. On native targets it's compiled in (`embedded-data`) and
//! read in place: the OS maps the binary's read-only data, so only the pages a formatter touches
//! are ever read. On the web it's fetched separately and handed over with [`load_pack`].
//!
//! Native builds without `embedded-data` (React Native) read
//! the pack file `@torso/intl-data` ships instead: [`set_pack_file`] says where it
//! is, and the first formatter maps it in place, as it would the compiled-in copy. Every library
//! that maps the same file shares the same pages of memory.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use icu_locale::LocaleFallbacker;
use icu_locale_core::subtags::Language;
use icu_provider::prelude::*;
use icu_provider_adapters::fallback::LocaleFallbackProvider;
use icu_provider_blob::BlobDataProvider;

use crate::error::{FormatError, Result};
use crate::provider::pack::PackManifestV1;

/// The provider every formatter is built from: the pack, with locale fallback (`fr-CA` → `fr` →
/// `und`) applied at load time, since the pack is deduplicated against parent locales.
///
/// It also applies CLDR's rule for number symbols in a numbering system a locale has none for
/// (`ar-u-nu-bali`): root aliases them to the locale's `latn` symbols, so those are used, with
/// the requested system's digits (ICU4X alone would use the locale's default symbols, `arab`).
#[derive(Debug)]
pub(crate) struct Provider(LocaleFallbackProvider<BlobDataProvider>);

impl Provider {
    /// The pack itself, without fallback (to list what it holds).
    pub(crate) fn inner(&self) -> &BlobDataProvider {
        self.0.inner()
    }

    /// The `latn` symbols to use for `req`, a request for symbols in a numbering system the
    /// locale has none for, or `None` where the locale's own default is right.
    fn latn_symbols(&self, req: DataRequest<'_>) -> Option<DataResponse<BufferMarker>> {
        use icu_decimal::provider::DecimalSymbolsV1;
        use icu_provider::buf::AsDeserializingBufferProvider;
        let requested = req.id.marker_attributes.as_str();
        if requested.is_empty() || requested == "latn" {
            return None;
        }
        let default: DataResponse<DecimalSymbolsV1> = self
            .0
            .as_deserializing()
            .load(DataRequest {
                id: DataIdentifierBorrowed::for_locale(req.id.locale),
                ..req
            })
            .ok()?;
        // The locale's default system (ar-EG: arab) has its symbols without an attribute.
        if default.payload.get().numsys() == requested {
            return None;
        }
        let latn = DataMarkerAttributes::from_str_or_panic("latn");
        self.0
            .load_data(
                DecimalSymbolsV1::INFO,
                DataRequest {
                    id: DataIdentifierBorrowed::for_marker_attributes_and_locale(
                        latn,
                        req.id.locale,
                    ),
                    ..req
                },
            )
            .ok()
    }
}

impl DynamicDataProvider<BufferMarker> for Provider {
    fn load_data(
        &self,
        marker: DataMarkerInfo,
        req: DataRequest<'_>,
    ) -> core::result::Result<DataResponse<BufferMarker>, DataError> {
        let response = self.0.load_data(marker, req);
        if marker.id == icu_decimal::provider::DecimalSymbolsV1::INFO.id
            && matches!(&response, Err(e) if e.kind == DataErrorKind::IdentifierNotFound)
            && let Some(latn) = self.latn_symbols(req)
        {
            return Ok(latn);
        }
        response
    }
}

pub(crate) struct Pack {
    pub(crate) provider: Provider,
    /// Languages with any locale data in the pack, for locale negotiation.
    pub(crate) languages: BTreeSet<Language>,
    /// The components the pack was built with (`numbers`, `dates`, …), from its manifest; `None`
    /// for a pack from before manifests listed them.
    pub(crate) components: Option<BTreeSet<String>>,
    pub(crate) size: usize,
}

impl core::fmt::Debug for Pack {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Pack")
            .field("languages", &self.languages.len())
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

static PACK: OnceLock<Pack> = OnceLock::new();

/// Where the pack is on disk, for builds without `embedded-data`: mapped on first use.
#[cfg(not(target_arch = "wasm32"))]
static PACK_FILE: OnceLock<PackFile> = OnceLock::new();

/// Serialises mapping [`PACK_FILE`], so two first uses don't both map it.
#[cfg(not(target_arch = "wasm32"))]
static MAPPING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A pack inside a file: the whole file (an iOS bundle resource), or a range of one (an asset
/// stored uncompressed inside an Android APK).
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
struct PackFile {
    path: std::path::PathBuf,
    offset: u64,
    length: usize,
}

#[cfg(feature = "embedded-data")]
static EMBEDDED: &[u8] = include_bytes!("../data/torso-format.postcard");

fn build(blob: BlobDataProvider, size: usize) -> Result<Pack> {
    let languages = languages_in(&blob);
    let components = components_in(&blob);
    let fallbacker = LocaleFallbacker::try_new_with_buffer_provider(&blob)
        .map_err(|e| FormatError::Data(format!("pack has no locale fallback data: {e}")))?;
    Ok(Pack {
        provider: Provider(LocaleFallbackProvider::new(blob, fallbacker)),
        languages,
        components,
        size,
    })
}

/// The components the pack's manifest lists.
fn components_in(blob: &BlobDataProvider) -> Option<BTreeSet<String>> {
    use icu_provider::buf::AsDeserializingBufferProvider;
    let manifest: Result<DataResponse<PackManifestV1>, DataError> =
        blob.as_deserializing().load(DataRequest::default());
    let m = manifest.ok()?;
    let components: BTreeSet<String> = m
        .payload
        .get()
        .components
        .iter()
        .map(str::to_owned)
        .collect();
    (!components.is_empty()).then_some(components)
}

/// Fails, naming the component, when the pack was built without `component` (`torso-format-datagen
/// --components`), so a formatter says what to add rather than which data it's missing. A pack
/// whose manifest doesn't list its components, or no pack yet, passes (the formatter then fails
/// as it would anyway).
pub(crate) fn require(component: &str) -> Result<()> {
    match pack() {
        Ok(Pack {
            components: Some(c),
            ..
        }) if !c.contains(component) => Err(FormatError::missing_component(component)),
        _ => Ok(()),
    }
}

/// Markers whose locales together cover every language in the pack. Deduplication drops a locale
/// whose data equals its parent's for one marker, so no single marker lists every language.
fn languages_in(blob: &BlobDataProvider) -> BTreeSet<Language> {
    use icu_provider::IterableDynamicDataProvider;
    use icu_provider::buf::AsDeserializingBufferProvider;
    let mut out = BTreeSet::new();
    // The manifest lists every language the pack was built for, even ones a component holds
    // no locale-specific data for (collation is mostly root data).
    let manifest: Result<DataResponse<PackManifestV1>, DataError> =
        blob.as_deserializing().load(DataRequest::default());
    if let Ok(m) = manifest {
        out.extend(
            m.payload
                .get()
                .languages
                .iter()
                .filter_map(|l| Language::try_from_str(l).ok())
                .filter(|l| !l.is_unknown()),
        );
    }
    let markers = [
        icu_decimal::provider::DecimalSymbolsV1::INFO,
        icu_plurals::provider::PluralsCardinalV1::INFO,
        icu_list::provider::ListAndV1::INFO,
        icu_datetime::provider::names::DatetimeNamesMonthGregorianV1::INFO,
        icu_datetime::provider::names::DatetimeNamesWeekdayV1::INFO,
        icu_datetime::provider::semantic_skeletons::DatetimePatternsDateGregorianV1::INFO,
        icu_experimental::displaynames::provider::LocaleNamesLanguageV0::INFO,
    ];
    for marker in markers {
        if let Ok(ids) = blob.iter_ids_for_marker(marker) {
            out.extend(
                ids.iter()
                    .map(|id| id.locale.language)
                    .filter(|l| !l.is_unknown()),
            );
        }
    }
    out
}

/// Loads a pack the caller owns (e.g. fetched over the network on the web).
///
/// Returns `false`, changing nothing, if a pack is already loaded: formatters already built hold
/// on to the first pack's data, so swapping it mid-run would make output depend on timing.
pub fn load_pack(bytes: Vec<u8>) -> Result<bool> {
    if PACK.get().is_some() {
        return Ok(false);
    }
    let size = bytes.len();
    let blob = BlobDataProvider::try_new_from_blob(bytes.into_boxed_slice())
        .map_err(|e| FormatError::Data(format!("not a Torso Format data pack: {e}")))?;
    let pack = build(blob, size)?;
    Ok(PACK.set(pack).is_ok())
}

/// Loads a pack that lives for the rest of the process (compiled in, or memory-mapped) without
/// copying it.
pub fn load_static_pack(bytes: &'static [u8]) -> Result<bool> {
    if PACK.get().is_some() {
        return Ok(false);
    }
    let blob = BlobDataProvider::try_new_from_static_blob(bytes)
        .map_err(|e| FormatError::Data(format!("not a Torso Format data pack: {e}")))?;
    let pack = build(blob, bytes.len())?;
    Ok(PACK.set(pack).is_ok())
}

/// Says where the pack is on disk: `length` bytes of the file at `path`, from byte `offset` (which
/// needn't be page-aligned). Nothing is read yet; the first formatter maps that range in place,
/// unless a pack was loaded before then ([`load_pack`] with a trimmed one, say), which wins.
///
/// Checks that the file exists and holds the range. Returns `false`, changing nothing, if a file
/// was already set (each library that links Torso Format keeps its own setting). With
/// `embedded-data` the compiled-in pack is used and the file never is. Not available on the web,
/// which has no files: use [`load_pack`].
pub fn set_pack_file(path: &str, offset: u64, length: u64) -> Result<bool> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (path, offset, length);
        Err(FormatError::Data(
            "the web has no files to map: load the data pack with loadPack".into(),
        ))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let file = pack_file(path, offset, length)?;
        if PACK_FILE.get().is_some() {
            return Ok(false);
        }
        Ok(PACK_FILE.set(file).is_ok())
    }
}

/// Maps the pack at once from `length` bytes of the file at `path`, from byte `offset`, instead
/// of on first use ([`set_pack_file`]). Returns `false`, changing nothing, if a pack is already
/// loaded. The mapping lasts for the rest of the process. Not available on the web.
pub fn load_pack_file(path: &str, offset: u64, length: u64) -> Result<bool> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (path, offset, length);
        Err(FormatError::Data(
            "the web has no files to map: load the data pack with loadPack".into(),
        ))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if PACK.get().is_some() {
            return Ok(false);
        }
        let file = pack_file(path, offset, length)?;
        let _guard = MAPPING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if PACK.get().is_some() {
            return Ok(false);
        }
        load_static_pack(map(&file)?)
    }
}

/// Maps the file [`set_pack_file`] set, unless a pack is loaded by the time it holds the lock.
#[cfg(all(not(feature = "embedded-data"), not(target_arch = "wasm32")))]
fn load_pack_file_at(file: &PackFile) -> Result<bool> {
    let _guard = MAPPING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if PACK.get().is_some() {
        return Ok(false);
    }
    load_static_pack(map(file)?)
}

/// Checks that `path` is a file holding `length` bytes from `offset`.
#[cfg(not(target_arch = "wasm32"))]
fn pack_file(path: &str, offset: u64, length: u64) -> Result<PackFile> {
    let bad = |why: String| FormatError::Data(format!("can't use the data pack at {path}: {why}"));
    if length == 0 {
        return Err(bad("the length is 0".into()));
    }
    let size = std::fs::metadata(path)
        .map_err(|e| bad(e.to_string()))?
        .len();
    let fits = offset.checked_add(length).is_some_and(|end| end <= size);
    if !fits {
        return Err(bad(format!(
            "bytes {offset}..+{length} run past the end of the file ({size} bytes)"
        )));
    }
    let length = usize::try_from(length).map_err(|_| bad("too large to map".into()))?;
    Ok(PackFile {
        path: path.into(),
        offset,
        length,
    })
}

/// Maps `file`'s range read-only for the rest of the process.
#[cfg(not(target_arch = "wasm32"))]
fn map(file: &PackFile) -> Result<&'static [u8]> {
    let bad = |e: std::io::Error| {
        FormatError::Data(format!(
            "can't map the data pack at {}: {e}",
            file.path.display()
        ))
    };
    let handle = std::fs::File::open(&file.path).map_err(bad)?;
    // SAFETY: the map is read-only, and the file is data the app ships and never writes while it
    // runs (a bundle resource, an asset inside the installed APK, or a copy `@torso/intl-data`
    // writes once, to a temporary name, before renaming it into place). `pack_file` checked that
    // the range is inside the file. The same holds for the compiled-in pack, which the OS maps
    // from the library the same way.
    let mapping = unsafe {
        memmap2::MmapOptions::new()
            .offset(file.offset)
            .len(file.length)
            .map(&handle)
    }
    .map_err(bad)?;
    // Formatters borrow from the pack for the rest of the process, as they do from the
    // compiled-in one: the mapping is never unmapped.
    Ok(&**Box::leak(Box::new(mapping)))
}

/// Whether a pack is loaded (always true with `embedded-data` after first use).
pub fn is_loaded() -> bool {
    pack().is_ok()
}

pub(crate) fn pack() -> Result<&'static Pack> {
    if let Some(p) = PACK.get() {
        return Ok(p);
    }
    #[cfg(feature = "embedded-data")]
    {
        load_static_pack(EMBEDDED)?;
    }
    #[cfg(all(not(feature = "embedded-data"), not(target_arch = "wasm32")))]
    if let Some(file) = PACK_FILE.get() {
        load_pack_file_at(file)?;
    }
    PACK.get().ok_or(FormatError::NotLoaded)
}

pub(crate) fn provider() -> Result<&'static Provider> {
    Ok(&pack()?.provider)
}
