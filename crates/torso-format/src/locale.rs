//! Locale negotiation, shaped like ECMA-402's "best fit" matcher but deterministic: the same
//! request resolves to the same locale on every device, because it's decided by the pack, not the OS.

use std::sync::{OnceLock, RwLock};

use icu_locale::extensions::unicode::{Key, Value};
use icu_locale::{Locale, LocaleCanonicalizer, TransformResult, locale};

use crate::data::{self, Provider};
use crate::error::{Result, range};

static DEFAULT_LOCALE: RwLock<Option<Locale>> = RwLock::new(None);

/// Sets the locale used when a request names none, or none the pack supports. Bindings set this
/// to the device or browser locale at start-up; until then it's `en-US`.
///
/// A locale the pack has no data for (e.g. a browser locale missing from a trimmed pack) is
/// ignored, so the default always formats with real data. Returns the default now in effect.
pub fn set_default_locale(tag: &str) -> Result<String> {
    let locale = canonicalize(tag)?;
    if !is_supported(&locale)? {
        return Ok(default().to_string());
    }
    let resolved = locale.to_string();
    if let Ok(mut slot) = DEFAULT_LOCALE.write() {
        *slot = Some(locale);
    }
    Ok(resolved)
}

/// The current default locale.
pub fn default_locale() -> String {
    default().to_string()
}

fn default() -> Locale {
    DEFAULT_LOCALE
        .read()
        .ok()
        .and_then(|l| l.clone())
        .unwrap_or(locale!("en-US"))
}

fn canonicalizer() -> Result<&'static LocaleCanonicalizer> {
    static CANON: OnceLock<LocaleCanonicalizer> = OnceLock::new();
    if let Some(c) = CANON.get() {
        return Ok(c);
    }
    let provider: &Provider = data::provider()?;
    let c = LocaleCanonicalizer::try_new_extended_with_buffer_provider(provider)?;
    Ok(CANON.get_or_init(|| c))
}

/// Parses and canonicalizes one BCP 47 tag (`iw` → `he`, `en-us` → `en-US`). Invalid tags are a
/// `RangeError`, like `Intl.getCanonicalLocales`.
pub fn canonicalize(tag: &str) -> Result<Locale> {
    let mut locale = Locale::try_from_str(tag)
        .map_err(|_| range(format!("Incorrect locale information provided: {tag}")))?;
    if let TransformResult::Modified = canonicalizer()?.canonicalize(&mut locale) {
        // Already updated in place.
    }
    Ok(locale)
}

/// `Intl.getCanonicalLocales`: canonical, de-duplicated, in request order.
pub fn canonical_locales(tags: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::with_capacity(tags.len());
    for tag in tags {
        let s = canonicalize(tag)?.to_string();
        if !out.contains(&s) {
            out.push(s);
        }
    }
    Ok(out)
}

fn is_supported(locale: &Locale) -> Result<bool> {
    let pack = data::pack()?;
    Ok(pack.languages.contains(&locale.id.language))
}

/// `supportedLocalesOf`: the requested locales the pack can format in, canonicalized.
pub fn supported_locales_of(tags: &[String]) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for tag in canonical_locales(tags)? {
        if is_supported(&canonicalize(&tag)?)? {
            out.push(tag);
        }
    }
    Ok(out)
}

/// The locale a formatter will use: the first requested locale the pack supports, else the
/// default. Only the Unicode extension keys in `relevant` survive, so `resolvedOptions().locale`
/// says exactly what was honoured.
pub(crate) fn resolve(tags: &[String], relevant: &[Key]) -> Result<Locale> {
    let mut chosen = None;
    for tag in tags {
        let locale = canonicalize(tag)?;
        if chosen.is_none() && is_supported(&locale)? {
            chosen = Some(locale);
        }
    }
    let mut locale = chosen.unwrap_or_else(default);
    // Private use, transform and other extensions never affect formatting.
    let keywords = core::mem::take(&mut locale.extensions.unicode.keywords);
    locale.extensions = icu_locale::extensions::Extensions::default();
    for key in relevant {
        if let Some(value) = keywords.get(key) {
            locale.extensions.unicode.keywords.set(*key, value.clone());
        }
    }
    Ok(locale)
}

pub(crate) fn keyword(locale: &Locale, key: Key) -> Option<String> {
    locale
        .extensions
        .unicode
        .keywords
        .get(&key)
        .map(ToString::to_string)
        .filter(|v| !v.is_empty())
}

pub(crate) fn set_keyword(locale: &mut Locale, key: Key, value: Option<&str>) -> Result<()> {
    match value {
        None => {
            locale.extensions.unicode.keywords.remove(key);
        }
        Some(v) => {
            let value =
                Value::try_from_str(v).map_err(|_| range(format!("Invalid {key} value: {v}")))?;
            locale.extensions.unicode.keywords.set(key, value);
        }
    }
    Ok(())
}

fn expander() -> Result<&'static icu_locale::LocaleExpander> {
    static EXPANDER: OnceLock<icu_locale::LocaleExpander> = OnceLock::new();
    if let Some(e) = EXPANDER.get() {
        return Ok(e);
    }
    let e = icu_locale::LocaleExpander::try_new_extended_with_buffer_provider(data::provider()?)?;
    Ok(EXPANDER.get_or_init(|| e))
}

fn fallbacker() -> Result<&'static icu_locale::LocaleFallbacker> {
    static FALLBACKER: OnceLock<icu_locale::LocaleFallbacker> = OnceLock::new();
    if let Some(f) = FALLBACKER.get() {
        return Ok(f);
    }
    let f = icu_locale::LocaleFallbacker::try_new_with_buffer_provider(data::provider()?)?;
    Ok(FALLBACKER.get_or_init(|| f))
}

/// Adds likely subtags (`zh-TW` → `zh-Hant-TW`, `ar` → `ar-Arab-EG`), from CLDR's likely subtags
/// in the pack. Extensions are kept.
pub fn maximize_locale(tag: &str) -> Result<String> {
    let mut locale = canonicalize(tag)?;
    expander()?.maximize(&mut locale.id);
    Ok(locale.to_string())
}

/// The locales to try after `tag`, most specific first, by CLDR's parent locales and likely
/// subtags: `en-AU` → `["en-AU", "en-001", "en"]`, `zh-TW` → `["zh-TW", "zh-Hant-TW", "zh-Hant"]`
/// (Traditional Chinese never falls back to Simplified). Starts with `tag` itself, canonicalized
/// and without extensions; never includes the root (`und`).
pub fn locale_fallbacks(tag: &str) -> Result<Vec<String>> {
    use icu_locale::fallback::LocaleFallbackConfig;
    let locale = canonicalize(tag)?;
    let mut out = vec![locale.id.to_string()];
    let mut iter = fallbacker()?
        .for_config(LocaleFallbackConfig::default())
        .fallback_for((&locale).into());
    // Bounded: a chain is a handful of steps; the cap guards against malformed data.
    for _ in 0..16 {
        iter.step();
        let current = iter.get();
        if current.is_unknown() {
            break;
        }
        let s = current.to_string();
        if !out.contains(&s) {
            out.push(s);
        }
    }
    Ok(out)
}

/// Scripts written right to left (ISO 15924), per CLDR's script metadata.
const RTL_SCRIPTS: &[&str] = &[
    "Adlm", "Arab", "Aran", "Armi", "Avst", "Chrs", "Cprt", "Elym", "Hebr", "Hung", "Khar", "Lydi",
    "Mand", "Mani", "Mend", "Merc", "Mero", "Narb", "Nbat", "Nkoo", "Orkh", "Ougr", "Palm", "Phli",
    "Phlp", "Phnx", "Prti", "Rohg", "Samr", "Sarb", "Sogd", "Sogo", "Syrc", "Thaa", "Yezi",
];

/// `"rtl"` or `"ltr"`: the direction of the locale's (likely) script, so `ar`, `he`, `fa`,
/// `ur`, `ks-Arab` are `"rtl"` and `az-Latn`, `pa-Guru` are `"ltr"`.
pub fn character_direction(tag: &str) -> Result<&'static str> {
    let mut locale = canonicalize(tag)?;
    expander()?.maximize(&mut locale.id);
    let rtl = locale
        .id
        .script
        .is_some_and(|s| RTL_SCRIPTS.contains(&s.as_str()));
    Ok(if rtl { "rtl" } else { "ltr" })
}
