//! `Intl.DisplayNames` (ECMA-402 §12): the localized name of a language, region, script,
//! currency, calendar or date-time field.
//!
//! Language, region, script and variant names come from ICU4X's display-name markers, currency
//! names from its currency markers, and the rest (locale display patterns, calendar and field
//! names) from Torso's own markers in [`crate::provider::display_names`].

use icu_experimental::dimension::provider::currency::displayname::CurrencyDisplaynameV1;
use icu_experimental::displaynames::provider::{
    LocaleNamesLanguageV0, LocaleNamesLocaleV0, LocaleNamesRegionV0, LocaleNamesScriptV0,
    LocaleNamesVariantV0,
};
use icu_locale::LanguageIdentifier;
use icu_locale::subtags::{Region, Script};
use icu_provider::buf::AsDeserializingBufferProvider;
use icu_provider::prelude::*;

use crate::data;
use crate::error::{FormatError, Result, range, type_error};
use crate::locale as loc;
use crate::provider::display_names::{
    DATE_TIME_FIELDS, DisplayNamesCalendarV1, DisplayNamesDateTimeFieldV1,
    DisplayNamesLocalePatternV1, DisplayNamesRegionShortV1,
};

const COMPONENT: &str = "displaynames";

/// The options bag of `new Intl.DisplayNames(locales, options)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct DisplayNamesOptions {
    /// `type`: `"language"`, `"region"`, `"script"`, `"currency"`, `"calendar"` or
    /// `"dateTimeField"`. Required.
    pub kind: Option<String>,
    /// `"long"` (default), `"short"` or `"narrow"`.
    pub style: Option<String>,
    /// `"code"` (default) or `"none"`.
    pub fallback: Option<String>,
    /// `"dialect"` (default) or `"standard"`; only used for `type: "language"`.
    pub language_display: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedDisplayNamesOptions {
    pub locale: String,
    pub style: String,
    pub kind: String,
    pub fallback: String,
    /// Only for `type: "language"`.
    pub language_display: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Long,
    Short,
    Narrow,
}

impl Style {
    fn short(self) -> bool {
        self != Self::Long
    }
}

#[derive(Debug)]
struct LanguageData {
    languages: DataPayload<LocaleNamesLanguageV0>,
    locales: DataPayload<LocaleNamesLocaleV0>,
    scripts: DataPayload<LocaleNamesScriptV0>,
    regions: RegionData,
    variants: DataPayload<LocaleNamesVariantV0>,
    pattern: DataPayload<DisplayNamesLocalePatternV1>,
}

#[derive(Debug)]
struct RegionData {
    names: DataPayload<LocaleNamesRegionV0>,
    short: DataPayload<DisplayNamesRegionShortV1>,
}

impl RegionData {
    fn load(locale: &DataLocale) -> Result<Self> {
        Ok(Self {
            names: load(locale)?,
            short: load(locale)?,
        })
    }
}

#[derive(Debug)]
enum Data {
    Language(Box<LanguageData>),
    Region(Box<RegionData>),
    Script(DataPayload<LocaleNamesScriptV0>),
    Currency(DataLocale),
    Calendar(DataPayload<DisplayNamesCalendarV1>),
    DateTimeField(DataPayload<DisplayNamesDateTimeFieldV1>),
}

/// A compiled `Intl.DisplayNames`.
#[derive(Debug)]
pub struct DisplayNames {
    data: Data,
    style: Style,
    fallback_code: bool,
    dialect: bool,
    resolved: ResolvedDisplayNamesOptions,
}

fn option<'a>(name: &str, value: Option<&'a str>, allowed: &[&'a str]) -> Result<Option<&'a str>> {
    match value {
        None => Ok(None),
        Some(v) => allowed
            .iter()
            .find(|a| **a == v)
            .map(|a| Some(*a))
            .ok_or_else(|| {
                range(format!(
                    "Value {v} out of range for Intl.DisplayNames options property {name}"
                ))
            }),
    }
}

fn load<M: DataMarker>(locale: &DataLocale) -> Result<DataPayload<M>>
where
    M::DataStruct: for<'de> yoke::Yokeable<'de>,
    for<'de> <M::DataStruct as yoke::Yokeable<'de>>::Output: serde::Deserialize<'de>,
{
    let provider = data::provider()?;
    let response: DataResponse<M> = provider
        .as_deserializing()
        .load(DataRequest {
            id: DataIdentifierBorrowed::for_locale(locale),
            ..Default::default()
        })
        .map_err(crate::error::in_component(COMPONENT))?;
    Ok(response.payload)
}

impl DisplayNames {
    /// `new Intl.DisplayNames(locales, options)`, ECMA-402 §12.1.1. Options are read in the
    /// spec's order (style, type, fallback, languageDisplay) so the first bad one is reported.
    pub fn new(locales: &[String], options: &DisplayNamesOptions) -> Result<Self> {
        data::require("displaynames")?;
        let locale = loc::resolve(locales, &[])?;
        let style = match option(
            "style",
            options.style.as_deref(),
            &["long", "short", "narrow"],
        )? {
            Some("short") => Style::Short,
            Some("narrow") => Style::Narrow,
            _ => Style::Long,
        };
        let kind = option(
            "type",
            options.kind.as_deref(),
            &[
                "language",
                "region",
                "script",
                "currency",
                "calendar",
                "dateTimeField",
            ],
        )?
        .ok_or_else(|| type_error("Intl.DisplayNames needs a type option"))?;
        let fallback =
            option("fallback", options.fallback.as_deref(), &["code", "none"])?.unwrap_or("code");
        let language_display = option(
            "languageDisplay",
            options.language_display.as_deref(),
            &["dialect", "standard"],
        )?
        .unwrap_or("dialect");

        let data_locale = DataLocale::from(&locale);
        let data = match kind {
            "language" => Data::Language(Box::new(LanguageData {
                languages: load(&data_locale)?,
                locales: load(&data_locale)?,
                scripts: load(&data_locale)?,
                regions: RegionData::load(&data_locale)?,
                variants: load(&data_locale)?,
                pattern: load(&data_locale)?,
            })),
            "region" => Data::Region(Box::new(RegionData::load(&data_locale)?)),
            "script" => Data::Script(load(&data_locale)?),
            "currency" => Data::Currency(data_locale),
            "calendar" => Data::Calendar(load(&data_locale)?),
            _ => Data::DateTimeField(load(&data_locale)?),
        };
        let resolved = ResolvedDisplayNamesOptions {
            locale: locale.to_string(),
            style: match style {
                Style::Long => "long",
                Style::Short => "short",
                Style::Narrow => "narrow",
            }
            .to_owned(),
            kind: kind.to_owned(),
            fallback: fallback.to_owned(),
            language_display: (kind == "language").then(|| language_display.to_owned()),
        };
        Ok(Self {
            data,
            style,
            fallback_code: fallback == "code",
            dialect: language_display == "dialect",
            resolved,
        })
    }

    pub fn resolved_options(&self) -> &ResolvedDisplayNamesOptions {
        &self.resolved
    }

    /// `Intl.DisplayNames.prototype.of(code)`: the name, the canonical code when there's none and
    /// `fallback` is `"code"`, or `None` (`undefined`). A code that isn't well-formed for the
    /// type is a `RangeError` (ECMA-402 `CanonicalCodeForDisplayNames`).
    pub fn of(&self, code: &str) -> Result<Option<String>> {
        let (name, canonical) = match &self.data {
            Data::Language(d) => return self.language(d, code),
            Data::Region(d) => {
                let code = canonical_region(code)?;
                (self.region(d, &code), code)
            }
            Data::Script(d) => {
                let code = canonical_script(code)?;
                let names = d.get();
                let key = Script::try_from_str(&code)
                    .ok()
                    .map(|s| s.to_tinystr().to_unvalidated());
                let name = key.and_then(|k| {
                    self.style
                        .short()
                        .then(|| names.short_names.get(&k))
                        .flatten()
                        .or_else(|| names.names.get(&k))
                        .map(str::to_owned)
                });
                (name, code)
            }
            Data::Currency(locale) => {
                let code = canonical_currency(code)?;
                (currency_name(locale, &code)?, code)
            }
            Data::Calendar(d) => {
                let code = canonical_calendar(code)?;
                let key = if code == "ethiopic-amete-alem" {
                    "ethioaa"
                } else {
                    &code
                };
                (d.get().names.get(key).map(str::to_owned), code)
            }
            Data::DateTimeField(d) => {
                let index = DATE_TIME_FIELDS
                    .iter()
                    .position(|f| *f == code)
                    .ok_or_else(|| range(format!("Invalid dateTimeField code: {code}")))?;
                let offset = match self.style {
                    Style::Long => 0,
                    Style::Short => 1,
                    Style::Narrow => 2,
                };
                let name = d
                    .get()
                    .names
                    .get(index * 3 + offset)
                    .filter(|n| !n.is_empty())
                    .map(str::to_owned);
                (name, code.to_owned())
            }
        };
        Ok(name.or_else(|| self.fallback_code.then_some(canonical)))
    }

    fn region(&self, d: &RegionData, code: &str) -> Option<String> {
        let (names, short) = (d.names.get(), d.short.get());
        let lookup = |region: Region| {
            let key = region.to_tinystr().to_unvalidated();
            self.style
                .short()
                .then(|| {
                    short
                        .names
                        .get(region.as_str())
                        .or_else(|| names.short_names.get(&key))
                })
                .flatten()
                .or_else(|| names.names.get(&key))
                .map(str::to_owned)
        };
        let region = Region::try_from_str(code).ok()?;
        lookup(region).or_else(|| {
            // Deprecated codes name their replacement (`UK` → United Kingdom, `SU` → Russia), as
            // in ICU; numeric ones (`830`, Channel Islands) stand for groups and keep the code.
            if !region.is_alphabetic() {
                return None;
            }
            let canonical = loc::canonicalize(&format!("und-{code}")).ok()?.id.region?;
            (canonical != region).then(|| lookup(canonical)).flatten()
        })
    }

    /// The locale display name algorithm (UTS #35 Part 2 §1.4) as ICU applies it for
    /// `Intl.DisplayNames`: in dialect mode a name for the exact language-script-region
    /// combination (`en-GB` → British English) replaces those subtags; every other subtag
    /// becomes a qualifier in the locale's pattern.
    fn language(&self, d: &LanguageData, code: &str) -> Result<Option<String>> {
        validate_language_id(code)?;
        let locale = match loc::canonicalize(code) {
            Ok(l) => l,
            // Well-formed but beyond ICU4X's parser (5–8 letter language subtags): no data.
            Err(FormatError::Range(_)) => {
                return Ok(self.fallback_code.then(|| code.to_ascii_lowercase()));
            }
            Err(e) => return Err(e),
        };
        let id: &LanguageIdentifier = &locale.id;
        let short = self.style.short();

        let mut script = id.script;
        let mut region = id.region;
        let mut base = None;
        if self.dialect && (script.is_some() || region.is_some()) {
            let key = LanguageIdentifier::from((id.language, id.script, id.region)).to_string();
            let names = d.locales.get();
            let found = short
                .then(|| names.short_names.get_by(|k| k.0.cmp(key.as_bytes())))
                .flatten()
                .or_else(|| names.names.get_by(|k| k.0.cmp(key.as_bytes())));
            if let Some(name) = found {
                base = Some(name.to_owned());
                script = None;
                region = None;
            }
        }
        let base = if let Some(b) = base {
            b
        } else {
            let names = d.languages.get();
            let key = id.language.to_tinystr().to_unvalidated();
            match short
                .then(|| names.short_names.get(&key))
                .flatten()
                .or_else(|| names.names.get(&key))
            {
                Some(n) => n.to_owned(),
                None if self.fallback_code => id.language.to_string(),
                None => return Ok(None),
            }
        };

        let mut qualifiers: Vec<String> = Vec::new();
        if let Some(script) = script {
            let names = d.scripts.get();
            let key = script.to_tinystr().to_unvalidated();
            match short
                .then(|| names.short_names.get(&key))
                .flatten()
                .or_else(|| names.names.get(&key))
            {
                Some(n) => qualifiers.push(n.to_owned()),
                None if self.fallback_code => qualifiers.push(script.to_string()),
                None => return Ok(None),
            }
        }
        if let Some(region) = region {
            let names = &d.regions;
            match self.region(names, region.as_str()) {
                Some(n) => qualifiers.push(n),
                None if self.fallback_code => qualifiers.push(region.to_string()),
                None => return Ok(None),
            }
        }
        for variant in id.variants.iter() {
            let names = d.variants.get();
            match names.names.get(&variant.to_tinystr().to_unvalidated()) {
                Some(n) => qualifiers.push(n.to_owned()),
                None if self.fallback_code => qualifiers.push(variant.to_string()),
                None => return Ok(None),
            }
        }
        if qualifiers.is_empty() {
            return Ok(Some(base));
        }
        let pattern = d.pattern.get();
        // Parentheses inside a name would read as the pattern's own (UTS #35: use brackets).
        let fullwidth = pattern.pattern.contains('（');
        let bracket = |s: &str| {
            if fullwidth {
                s.replace('（', "［").replace('）', "］")
            } else {
                s.replace('(', "[").replace(')', "]")
            }
        };
        let mut joined = bracket(&qualifiers[0]);
        for q in &qualifiers[1..] {
            joined = substitute(&pattern.separator, &joined, &bracket(q));
        }
        Ok(Some(substitute(&pattern.pattern, &bracket(&base), &joined)))
    }
}

/// Fills a CLDR `{0}`/`{1}` pattern in one pass, so placeholders inside the values stay as typed.
fn substitute(pattern: &str, zero: &str, one: &str) -> String {
    let mut out = String::with_capacity(pattern.len() + zero.len() + one.len());
    let mut rest = pattern;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        if let Some(after) = tail.strip_prefix("{0}") {
            out.push_str(zero);
            rest = after;
        } else if let Some(after) = tail.strip_prefix("{1}") {
            out.push_str(one);
            rest = after;
        } else {
            out.push('{');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

fn currency_name(locale: &DataLocale, code: &str) -> Result<Option<String>> {
    let provider = data::provider()?;
    let Ok(attrs) = DataMarkerAttributes::try_from_str(code) else {
        return Ok(None);
    };
    let response: Result<DataResponse<CurrencyDisplaynameV1>, DataError> =
        provider.as_deserializing().load(DataRequest {
            id: DataIdentifierBorrowed::for_marker_attributes_and_locale(attrs, locale),
            metadata: {
                let mut m = DataRequestMetadata::default();
                m.silent = true;
                m
            },
        });
    match response {
        Ok(r) => Ok(Some(r.payload.get().to_string())),
        Err(e) if e.kind == DataErrorKind::IdentifierNotFound => Ok(None),
        Err(e) => Err(FormatError::from(e).in_component(COMPONENT)),
    }
}

fn invalid(code: &str) -> FormatError {
    range(format!(
        "invalid code for Intl.DisplayNames.prototype.of: {code}"
    ))
}

fn alpha(s: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphabetic())
}

fn canonical_region(code: &str) -> Result<String> {
    if alpha(code, 2, 2) || (code.len() == 3 && code.bytes().all(|b| b.is_ascii_digit())) {
        Ok(code.to_ascii_uppercase())
    } else {
        Err(invalid(code))
    }
}

fn canonical_script(code: &str) -> Result<String> {
    if !alpha(code, 4, 4) {
        return Err(invalid(code));
    }
    let lower = code.to_ascii_lowercase();
    Ok(lower[..1].to_ascii_uppercase() + &lower[1..])
}

fn canonical_currency(code: &str) -> Result<String> {
    if alpha(code, 3, 3) {
        Ok(code.to_ascii_uppercase())
    } else {
        Err(invalid(code))
    }
}

/// The Unicode `type` production: `alphanum{3,8}` subtags joined by `-`.
fn canonical_calendar(code: &str) -> Result<String> {
    let ok = !code.is_empty()
        && code
            .split('-')
            .all(|s| (3..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()));
    if ok {
        Ok(code.to_ascii_lowercase())
    } else {
        Err(invalid(code))
    }
}

/// ECMA-402 requires `unicode_language_id` (no extensions, no private use, no `root`, no
/// script-first IDs, no underscores) and no duplicate variants.
fn validate_language_id(code: &str) -> Result<()> {
    let mut subtags = code.split('-');
    let language = subtags.next().unwrap_or_default();
    if !(alpha(language, 2, 3) || alpha(language, 5, 8)) {
        return Err(invalid(code));
    }
    let mut stage = 0; // 0: script next, 1: region next, 2: variants
    let mut variants: Vec<String> = Vec::new();
    for subtag in subtags {
        if stage == 0 && alpha(subtag, 4, 4) {
            stage = 1;
            continue;
        }
        if stage <= 1
            && (alpha(subtag, 2, 2)
                || (subtag.len() == 3 && subtag.bytes().all(|b| b.is_ascii_digit())))
        {
            stage = 2;
            continue;
        }
        let alnum = subtag.bytes().all(|b| b.is_ascii_alphanumeric());
        let variant = alnum
            && ((5..=8).contains(&subtag.len())
                || (subtag.len() == 4 && subtag.as_bytes()[0].is_ascii_digit()));
        if !variant {
            return Err(invalid(code));
        }
        let lower = subtag.to_ascii_lowercase();
        if variants.contains(&lower) {
            return Err(invalid(code));
        }
        variants.push(lower);
        stage = 2;
    }
    Ok(())
}
