//! Locale negotiation, fallback chains and direction, on CLDR data in Format's pack.

use crate::error::Result;
use crate::format::Dir;

/// The chain of locales to look messages up in for `tag`: itself, then its CLDR parents
/// (`en-AU` → `en-AU`, `en-001`, `en`; `pt-AO` → `pt-AO`, `pt-PT`, `pt`).
pub fn fallback_chain(tag: &str) -> Result<Vec<String>> {
    Ok(torso_format::locale_fallbacks(tag)?)
}

/// The writing direction of a locale's script.
pub fn direction(tag: &str) -> Result<Dir> {
    Ok(match torso_format::character_direction(tag)? {
        "rtl" => Dir::Rtl,
        _ => Dir::Ltr,
    })
}

/// Picks the best of `available` for a user who asked for `requested` (best first), or `None`.
///
/// Each requested locale is tried in order, first through its own fallback chain (so `fr-CA`
/// takes `fr-CA`, then `fr`), then by language and script (so `fr` takes `fr-CA` if that's all
/// there is, but `zh-TW` never takes `zh-CN`). Invalid tags in `requested` are skipped.
pub fn negotiate(requested: &[String], available: &[String]) -> Option<String> {
    let canonical: Vec<(String, String)> = available
        .iter()
        .filter_map(|a| {
            let c = torso_format::canonical_locales(std::slice::from_ref(a)).ok()?;
            Some((c.into_iter().next()?, a.clone()))
        })
        .collect();
    let find = |tag: &str| {
        canonical
            .iter()
            .find(|(c, _)| c.eq_ignore_ascii_case(tag))
            .map(|(_, a)| a.clone())
    };
    for r in requested {
        let Ok(chain) = fallback_chain(r) else {
            continue;
        };
        if let Some(hit) = chain.iter().find_map(|c| find(c)) {
            return Some(hit);
        }
        let Ok(max) = torso_format::maximize_locale(r) else {
            continue;
        };
        let lang_script =
            |t: &str| -> String { t.split('-').take(2).collect::<Vec<_>>().join("-") };
        let want = lang_script(&max);
        for (c, a) in &canonical {
            if torso_format::maximize_locale(c).is_ok_and(|m| lang_script(&m) == want) {
                return Some(a.clone());
            }
        }
    }
    None
}

/// The CLDR plural categories `locale` uses, cardinal or ordinal (`pl` → `few`, `many`, `one`,
/// `other`): what a translation's numeric selector should have variants for.
pub fn plural_categories(locale: &str, ordinal: bool) -> Result<Vec<String>> {
    let rules = torso_format::plural_rules(
        &[locale.to_owned()],
        &torso_format::PluralRulesOptions {
            kind: Some(if ordinal { "ordinal" } else { "cardinal" }.to_owned()),
            ..Default::default()
        },
    )?;
    Ok(rules.resolved_options().plural_categories.clone())
}
