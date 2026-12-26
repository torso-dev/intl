//! `Intl.Collator` (ECMA-402 §10): locale-aware string comparison with ICU4X's collator.

use core::cmp::Ordering;

use icu_collator::options::{
    AlternateHandling, CaseLevel, CollatorOptions as IcuOptions, Strength,
};
use icu_collator::preferences::{CollationCaseFirst, CollationNumericOrdering, CollationType};
use icu_collator::provider::CollationMetadataV1;
use icu_collator::{Collator as IcuCollator, CollatorPreferences};
use icu_locale::Locale;
use icu_locale::extensions::unicode::{Key, Value, key};
use icu_provider::buf::AsDeserializingBufferProvider;
use icu_provider::prelude::*;

use crate::data;
use crate::error::{Result, in_component, range};
use crate::locale as loc;

const COMPONENT: &str = "collation";

/// The options bag of `new Intl.Collator(locales, options)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct CollatorOptions {
    /// `"sort"` (default) or `"search"`.
    pub usage: Option<String>,
    /// `"base"`, `"accent"`, `"case"` or `"variant"` (default).
    pub sensitivity: Option<String>,
    /// Defaults to the locale's (true for Thai).
    pub ignore_punctuation: Option<bool>,
    /// A `-u-co` collation type, e.g. `"phonebk"`; overrides the locale's.
    pub collation: Option<String>,
    /// Compare digit runs by value; overrides the locale's `-u-kn`.
    pub numeric: Option<bool>,
    /// `"upper"`, `"lower"` or `"false"`; overrides the locale's `-u-kf`.
    pub case_first: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCollatorOptions {
    pub locale: String,
    pub usage: String,
    pub sensitivity: String,
    pub ignore_punctuation: bool,
    pub collation: String,
    pub numeric: bool,
    pub case_first: String,
}

/// A compiled `Intl.Collator`.
#[derive(Debug)]
pub struct Collator {
    collator: IcuCollator,
    resolved: ResolvedCollatorOptions,
}

/// The Unicode `type` production: `alphanum{3,8}` subtags joined by `-`.
fn is_type(v: &str) -> bool {
    !v.is_empty()
        && v.split('-')
            .all(|s| (3..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// The value of `key` in the locale: `Some("true")` for a bare `-u-kn`.
fn keyword(locale: &Locale, key: Key) -> Option<String> {
    locale.extensions.unicode.keywords.get(&key).map(|v| {
        let s = v.to_string();
        if s.is_empty() { "true".to_owned() } else { s }
    })
}

/// ECMA-402 `ResolveLocale` for one key: the locale's value if supported, unless the option asks
/// for a different supported value. The keyword stays in the resolved locale only when it was
/// both honoured and not overridden.
fn resolve_key(
    requested: Option<String>,
    option: Option<&str>,
    mut supported: impl FnMut(&str) -> bool,
) -> (Option<String>, Option<String>) {
    let mut value = None;
    let mut keyword = None;
    if let Some(r) = requested
        && supported(&r)
    {
        value = Some(r.clone());
        keyword = Some(r);
    }
    if let Some(o) = option
        && value.as_deref() != Some(o)
        && supported(o)
    {
        value = Some(o.to_owned());
        keyword = None;
    }
    (value, keyword)
}

/// Whether the pack has a `collation` tailoring of this type for the locale or its ancestors.
fn has_collation(locale: &Locale, collation: &str) -> Result<bool> {
    if collation == "standard" || collation == "search" {
        // ECMA-402 §10.2.3: never valid `co` values.
        return Ok(false);
    }
    let Ok(attrs) = DataMarkerAttributes::try_from_str(collation) else {
        return Ok(false);
    };
    let provider = data::provider()?;
    let data_locale = DataLocale::from(locale);
    let response: Result<DataResponse<CollationMetadataV1>, DataError> =
        provider.as_deserializing().load(DataRequest {
            id: DataIdentifierBorrowed::for_marker_attributes_and_locale(attrs, &data_locale),
            metadata: {
                let mut m = DataRequestMetadata::default();
                m.silent = true;
                m
            },
        });
    match response {
        Ok(_) => Ok(true),
        Err(e) if e.kind == DataErrorKind::IdentifierNotFound => Ok(false),
        Err(e) => Err(in_component(COMPONENT)(e)),
    }
}

impl Collator {
    /// `new Intl.Collator(locales, options)`, ECMA-402 §10.1.2 `InitializeCollator`.
    // One function, step for step with the spec.
    #[allow(clippy::too_many_lines)]
    pub fn new(locales: &[String], options: &CollatorOptions) -> Result<Self> {
        data::require("collation")?;
        let o = options;
        let usage = match o.usage.as_deref() {
            None | Some("sort") => "sort",
            Some("search") => "search",
            Some(v) => {
                return Err(range(format!(
                    "Value {v} out of range for Intl.Collator options property usage"
                )));
            }
        };
        if let Some(c) = o.collation.as_deref()
            && !is_type(c)
        {
            return Err(range(format!("Invalid collation : {c}")));
        }
        // ResolveLocale lower-cases option values before matching them (`PHONEBK` is `phonebk`).
        let collation_option = o.collation.as_deref().map(str::to_ascii_lowercase);
        let numeric_option = o.numeric.map(|n| if n { "true" } else { "false" });
        if let Some(v) = o.case_first.as_deref()
            && !["upper", "lower", "false"].contains(&v)
        {
            return Err(range(format!(
                "Value {v} out of range for Intl.Collator options property caseFirst"
            )));
        }

        let mut locale = loc::resolve(locales, &[key!("co"), key!("kn"), key!("kf")])?;
        let asked_co = keyword(&locale, key!("co"));
        let asked_numeric = keyword(&locale, key!("kn"));
        let asked_case_first = keyword(&locale, key!("kf"));
        locale.extensions.unicode.keywords.clear();

        // Search collations stand in for the locale's own; `co` doesn't apply (as in V8).
        let (collation, collation_keyword) = if usage == "search" {
            (None, None)
        } else {
            let base = locale.clone();
            let mut probe_error = None;
            let resolved = resolve_key(asked_co, collation_option.as_deref(), |c| {
                has_collation(&base, c).unwrap_or_else(|e| {
                    probe_error = Some(e);
                    false
                })
            });
            if let Some(e) = probe_error {
                return Err(e);
            }
            resolved
        };
        let (numeric, numeric_keyword) = resolve_key(asked_numeric, numeric_option, |v| {
            v == "true" || v == "false"
        });
        let (case_first, case_first_keyword) =
            resolve_key(asked_case_first, o.case_first.as_deref(), |v| {
                ["upper", "lower", "false"].contains(&v)
            });

        let mut prefs = CollatorPreferences::from(&locale);
        prefs.collation_type = if usage == "search" {
            Some(CollationType::Search)
        } else {
            collation
                .as_deref()
                .and_then(|c| Value::try_from_str(c).ok())
                .and_then(|v| CollationType::try_from(&v).ok())
        };
        prefs.numeric_ordering = numeric.as_deref().map(|n| {
            if n == "true" {
                CollationNumericOrdering::True
            } else {
                CollationNumericOrdering::False
            }
        });
        prefs.case_first = case_first.as_deref().map(|c| match c {
            "upper" => CollationCaseFirst::Upper,
            "lower" => CollationCaseFirst::Lower,
            _ => CollationCaseFirst::False,
        });

        let sensitivity = match o.sensitivity.as_deref() {
            None | Some("variant") => "variant",
            Some(s @ ("base" | "accent" | "case")) => s,
            Some(v) => {
                return Err(range(format!(
                    "Value {v} out of range for Intl.Collator options property sensitivity"
                )));
            }
        };
        let mut icu_options = IcuOptions::default();
        icu_options.strength = Some(match sensitivity {
            "base" | "case" => Strength::Primary,
            "accent" => Strength::Secondary,
            _ => Strength::Tertiary,
        });
        icu_options.case_level = Some(if sensitivity == "case" {
            CaseLevel::On
        } else {
            CaseLevel::Off
        });
        icu_options.alternate_handling = o.ignore_punctuation.map(|p| {
            if p {
                AlternateHandling::Shifted
            } else {
                AlternateHandling::NonIgnorable
            }
        });

        let provider = data::provider()?;
        let collator = IcuCollator::try_new_with_buffer_provider(provider, prefs, icu_options)
            .map_err(in_component(COMPONENT))?;
        let actual = collator.as_borrowed().resolved_options();

        for (k, v) in [
            (key!("co"), collation_keyword),
            (key!("kf"), case_first_keyword),
            (key!("kn"), numeric_keyword),
        ] {
            if let Some(v) = v {
                loc::set_keyword(&mut locale, k, Some(&v))?;
            }
        }
        let resolved = ResolvedCollatorOptions {
            locale: locale.to_string(),
            usage: usage.to_owned(),
            sensitivity: sensitivity.to_owned(),
            ignore_punctuation: actual.alternate_handling == AlternateHandling::Shifted,
            collation: collation.unwrap_or_else(|| "default".to_owned()),
            numeric: actual.numeric == CollationNumericOrdering::True,
            case_first: match actual.case_first {
                CollationCaseFirst::Upper => "upper",
                CollationCaseFirst::Lower => "lower",
                _ => "false",
            }
            .to_owned(),
        };
        Ok(Self { collator, resolved })
    }

    pub fn resolved_options(&self) -> &ResolvedCollatorOptions {
        &self.resolved
    }

    /// `compare(x, y)`: negative, zero or positive.
    pub fn compare(&self, x: &str, y: &str) -> i8 {
        match self.collator.as_borrowed().compare(x, y) {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        }
    }

    /// Appends the sort key of `s` to `out`: bytes that compare (bytewise) as the strings compare
    /// at this collator's strength. At `sensitivity: "base"` it is the string's primary weights,
    /// which folds case, accents and width the way the locale does (Turkish
    /// `ı` stays apart from `i`, German `ß` meets `ss`, kana match across scripts).
    ///
    /// Keys change with the ICU4X and CLDR versions: store them only beside those versions.
    pub fn write_sort_key(&self, s: &str, out: &mut Vec<u8>) {
        let Ok(()) = self.collator.as_borrowed().write_sort_key_to(s, out);
    }

    /// Like [`compare`](Self::compare) on UTF-16, so JavaScript strings with lone surrogates
    /// compare as the engine would see them rather than after replacement.
    pub fn compare_utf16(&self, x: &[u16], y: &[u16]) -> i8 {
        match self.collator.as_borrowed().compare_utf16(x, y) {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        }
    }
}
