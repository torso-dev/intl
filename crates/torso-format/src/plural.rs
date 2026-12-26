//! `Intl.PluralRules`.

use icu_plurals::{
    PluralCategory, PluralRules as IcuPluralRules, PluralRulesPreferences, PluralRulesWithRanges,
};

use crate::data;
use crate::error::{Result, range};
use crate::locale as loc;
use crate::number::{NumberFormat, NumberFormatOptions, NumberInput, plural_operands};

/// The options bag of `new Intl.PluralRules(locales, options)`. Digit options round the number
/// before its category is chosen, exactly as `Intl.NumberFormat` would display it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct PluralRulesOptions {
    /// `"cardinal"` (default) or `"ordinal"`.
    pub kind: Option<String>,
    /// `"standard"` (default), `"scientific"`, `"engineering"` or `"compact"` (ES2025): the
    /// category is chosen from the number as that notation displays it, so French `1.2M` is
    /// `"many"` where 1,200,000 in standard notation is `"other"`.
    pub notation: Option<String>,
    /// `"short"` (default) or `"long"`, for `notation: "compact"`.
    pub compact_display: Option<String>,
    pub minimum_integer_digits: Option<u32>,
    pub minimum_fraction_digits: Option<u32>,
    pub maximum_fraction_digits: Option<u32>,
    pub minimum_significant_digits: Option<u32>,
    pub maximum_significant_digits: Option<u32>,
    pub rounding_mode: Option<String>,
    pub rounding_priority: Option<String>,
    pub trailing_zero_display: Option<String>,
    /// 1, 2, 5, 10, 20, 25, 50, 100, … 5000, as in `Intl.NumberFormat`.
    pub rounding_increment: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPluralRulesOptions {
    pub locale: String,
    pub kind: String,
    pub notation: String,
    /// Only for `notation: "compact"`.
    pub compact_display: Option<String>,
    pub minimum_integer_digits: u32,
    pub minimum_fraction_digits: Option<u32>,
    pub maximum_fraction_digits: Option<u32>,
    pub minimum_significant_digits: Option<u32>,
    pub maximum_significant_digits: Option<u32>,
    pub plural_categories: Vec<String>,
    pub rounding_mode: String,
    pub rounding_priority: String,
    pub trailing_zero_display: String,
    pub rounding_increment: u32,
}

/// A compiled `Intl.PluralRules`.
#[derive(Debug)]
pub struct PluralRules {
    rules: PluralRulesWithRanges<IcuPluralRules>,
    rounding: NumberFormat,
    resolved: ResolvedPluralRulesOptions,
}

fn category_name(c: PluralCategory) -> &'static str {
    match c {
        PluralCategory::Zero => "zero",
        PluralCategory::One => "one",
        PluralCategory::Two => "two",
        PluralCategory::Few => "few",
        PluralCategory::Many => "many",
        PluralCategory::Other => "other",
    }
}

impl PluralRules {
    pub fn new(locales: &[String], options: &PluralRulesOptions) -> Result<Self> {
        data::require("plurals")?;
        let locale = loc::resolve(locales, &[])?;
        let kind = match options.kind.as_deref() {
            None | Some("cardinal") => "cardinal",
            Some("ordinal") => "ordinal",
            Some(v) => {
                return Err(range(format!(
                    "Value {v} out of range for Intl.PluralRules options property type"
                )));
            }
        };
        // ECMA-402 InitializePluralRules reads notation and compactDisplay next, then the digits.
        let option = |name: &str, value: Option<&str>, allowed: &[&'static str]| match value {
            None => Ok(allowed[0]),
            Some(v) => allowed.iter().find(|a| **a == v).copied().ok_or_else(|| {
                range(format!(
                    "Value {v} out of range for Intl.PluralRules options property {name}"
                ))
            }),
        };
        let notation = option(
            "notation",
            options.notation.as_deref(),
            &["standard", "scientific", "engineering", "compact"],
        )?;
        let compact_display = option(
            "compactDisplay",
            options.compact_display.as_deref(),
            &["short", "long"],
        )?;
        let provider = data::provider()?;
        let prefs = PluralRulesPreferences::from(&locale);
        let rules = if kind == "ordinal" {
            PluralRulesWithRanges::try_new_ordinal_with_buffer_provider(provider, prefs)?
        } else {
            PluralRulesWithRanges::try_new_cardinal_with_buffer_provider(provider, prefs)?
        };
        let rounding = NumberFormat::new(
            &[locale.to_string()],
            &NumberFormatOptions {
                minimum_integer_digits: options.minimum_integer_digits,
                minimum_fraction_digits: options.minimum_fraction_digits,
                maximum_fraction_digits: options.maximum_fraction_digits,
                minimum_significant_digits: options.minimum_significant_digits,
                maximum_significant_digits: options.maximum_significant_digits,
                rounding_mode: options.rounding_mode.clone(),
                rounding_priority: options.rounding_priority.clone(),
                trailing_zero_display: options.trailing_zero_display.clone(),
                rounding_increment: options.rounding_increment,
                notation: Some(notation.to_owned()),
                compact_display: Some(compact_display.to_owned()),
                ..Default::default()
            },
        )?;
        // ECMA-402 order.
        let order = [
            PluralCategory::Zero,
            PluralCategory::One,
            PluralCategory::Two,
            PluralCategory::Few,
            PluralCategory::Many,
            PluralCategory::Other,
        ];
        let present: Vec<PluralCategory> = rules.rules().categories().collect();
        let plural_categories = order
            .iter()
            .filter(|c| present.contains(c))
            .map(|c| category_name(*c).to_owned())
            .collect();
        let r = rounding.resolved_options();
        let resolved = ResolvedPluralRulesOptions {
            locale: locale.to_string(),
            kind: kind.to_owned(),
            notation: notation.to_owned(),
            compact_display: (notation == "compact").then(|| compact_display.to_owned()),
            minimum_integer_digits: r.minimum_integer_digits,
            minimum_fraction_digits: r.minimum_fraction_digits,
            maximum_fraction_digits: r.maximum_fraction_digits,
            minimum_significant_digits: r.minimum_significant_digits,
            maximum_significant_digits: r.maximum_significant_digits,
            plural_categories,
            rounding_mode: r.rounding_mode.clone(),
            rounding_priority: r.rounding_priority.clone(),
            trailing_zero_display: r.trailing_zero_display.clone(),
            rounding_increment: r.rounding_increment,
        };
        Ok(Self {
            rules,
            rounding,
            resolved,
        })
    }

    pub fn resolved_options(&self) -> &ResolvedPluralRulesOptions {
        &self.resolved
    }

    /// `select(n)`: `"zero"`, `"one"`, `"two"`, `"few"`, `"many"` or `"other"`.
    pub fn select(&self, value: &NumberInput) -> Result<String> {
        Ok(category_name(self.resolve(value)?.0).to_owned())
    }

    /// ECMA-402's `ResolvePlural`: the category, and the value it was chosen from as the
    /// notation displays it (`None` for NaN and infinities, which are `"other"`).
    fn resolve(&self, value: &NumberInput) -> Result<(PluralCategory, Option<String>)> {
        let Some((significand, exponent)) = self.rounding.displayed(value)? else {
            return Ok((PluralCategory::Other, None));
        };
        let category = self
            .rules
            .rules()
            .category_for(plural_operands(&significand, exponent));
        Ok((category, Some(format!("{significand}e{exponent}"))))
    }

    /// `selectRange(start, end)`: the category of the range, from CLDR's plural ranges. Ends that
    /// round to the same value take that value's category.
    pub fn select_range(&self, start: &NumberInput, end: &NumberInput) -> Result<String> {
        let is_nan = |v: &NumberInput| matches!(v, NumberInput::Float(f) if f.is_nan());
        if is_nan(start) || is_nan(end) {
            return Err(range(format!(
                "Invalid {} : NaN",
                if is_nan(start) {
                    "startRange"
                } else {
                    "endRange"
                }
            )));
        }
        let (x, xs) = self.resolve(start)?;
        let (y, ys) = self.resolve(end)?;
        let same = match (start, end, &xs, &ys) {
            (_, _, Some(a), Some(b)) => a == b,
            // Both infinite: equal when they have the same sign.
            (NumberInput::Float(a), NumberInput::Float(b), None, None) => {
                a.is_sign_negative() == b.is_sign_negative()
            }
            _ => false,
        };
        if same {
            return Ok(category_name(x).to_owned());
        }
        // CLDR's plural ranges are for cardinals; ICU (and so every browser) answers "other" for
        // ordinal ranges.
        if self.resolved.kind == "ordinal" {
            return Ok("other".to_owned());
        }
        Ok(category_name(self.rules.resolve_range(x, y)).to_owned())
    }

    pub fn select_many(&self, values: &[NumberInput]) -> Result<Vec<String>> {
        values.iter().map(|v| self.select(v)).collect()
    }
}
