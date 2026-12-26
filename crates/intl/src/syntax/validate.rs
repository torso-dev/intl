//! The spec's data model errors: a message that parses but isn't _valid_.

use std::collections::HashSet;

use super::ast::{Body, Declaration, Expression, Key, Message, Opt, PatternPart};
use super::parse::nfc;

/// A data model error, named as in the spec's test suite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataModelError {
    VariantKeyMismatch,
    MissingFallbackVariant,
    MissingSelectorAnnotation,
    DuplicateDeclaration,
    DuplicateOptionName,
    DuplicateVariant,
}

impl DataModelError {
    /// The code, as the spec's test suite names it.
    pub fn code(self) -> &'static str {
        match self {
            Self::VariantKeyMismatch => "variant-key-mismatch",
            Self::MissingFallbackVariant => "missing-fallback-variant",
            Self::MissingSelectorAnnotation => "missing-selector-annotation",
            Self::DuplicateDeclaration => "duplicate-declaration",
            Self::DuplicateOptionName => "duplicate-option-name",
            Self::DuplicateVariant => "duplicate-variant",
        }
    }
}

impl core::fmt::Display for DataModelError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::VariantKeyMismatch => {
                "a variant has a different number of keys than there are selectors"
            }
            Self::MissingFallbackVariant => "no variant has `*` for every key",
            Self::MissingSelectorAnnotation => {
                "a selector's variable isn't declared with a function (`.input {$x :number}`)"
            }
            Self::DuplicateDeclaration => {
                "a variable is declared twice, or used before its `.local` declaration"
            }
            Self::DuplicateOptionName => "an option is set twice",
            Self::DuplicateVariant => "two variants have the same keys",
        })
    }
}

fn options_unique(options: &[Opt]) -> bool {
    let mut seen = HashSet::new();
    options.iter().all(|o| seen.insert(o.name.as_str()))
}

fn expression_ok(e: &Expression) -> bool {
    e.function
        .as_ref()
        .is_none_or(|f| options_unique(&f.options))
}

/// Checks the data model rules; the first one broken, in the spec's order of concern.
pub fn validate(m: &Message) -> Result<(), DataModelError> {
    // Declarations: no name declared twice, and no `.local` naming a variable already used.
    let mut declared: HashSet<&str> = HashSet::new();
    let mut used: HashSet<&str> = HashSet::new();
    for d in &m.declarations {
        let value = d.value();
        if !expression_ok(value) {
            return Err(DataModelError::DuplicateOptionName);
        }
        let name = d.name();
        match d {
            Declaration::Input { .. } => {
                // `.input {$x :f opt=$y}` uses `$y` but declares `$x` from its own operand.
                for v in value.variables().skip(1) {
                    used.insert(v);
                }
            }
            Declaration::Local { .. } => {
                for v in value.variables() {
                    used.insert(v);
                }
            }
        }
        if declared.contains(name) || used.contains(name) {
            return Err(DataModelError::DuplicateDeclaration);
        }
        declared.insert(name);
    }
    let pattern_ok = |p: &[PatternPart]| {
        p.iter().all(|part| match part {
            PatternPart::Text(_) => true,
            PatternPart::Expression(e) => expression_ok(e),
            PatternPart::Markup(mk) => options_unique(&mk.options),
        })
    };
    match &m.body {
        Body::Pattern(p) => {
            if !pattern_ok(p) {
                return Err(DataModelError::DuplicateOptionName);
            }
        }
        Body::Matcher {
            selectors,
            variants,
        } => {
            for s in selectors {
                if !annotated(m, s) {
                    return Err(DataModelError::MissingSelectorAnnotation);
                }
            }
            if variants.iter().any(|v| v.keys.len() != selectors.len()) {
                return Err(DataModelError::VariantKeyMismatch);
            }
            if !variants
                .iter()
                .any(|v| v.keys.iter().all(|k| *k == Key::CatchAll))
            {
                return Err(DataModelError::MissingFallbackVariant);
            }
            let mut seen = HashSet::new();
            for v in variants {
                let keys: Vec<Option<String>> = v
                    .keys
                    .iter()
                    .map(|k| match k {
                        Key::CatchAll => None,
                        Key::Literal(l) => Some(nfc(l).into_owned()),
                    })
                    .collect();
                if !seen.insert(keys) {
                    return Err(DataModelError::DuplicateVariant);
                }
                if !pattern_ok(&v.value) {
                    return Err(DataModelError::DuplicateOptionName);
                }
            }
        }
    }
    Ok(())
}

/// Whether `name` is declared with a function, directly or through a chain of `.local`s.
fn annotated(m: &Message, name: &str) -> bool {
    let mut name = name;
    // Each step moves to an earlier declaration, so this terminates.
    for _ in 0..=m.declarations.len() {
        let Some(d) = m.declarations.iter().rev().find(|d| d.name() == name) else {
            return false;
        };
        let value = d.value();
        if value.function.is_some() {
            return true;
        }
        match (d, &value.operand) {
            (Declaration::Local { .. }, Some(super::ast::Operand::Variable(v))) => name = v,
            _ => return false,
        }
    }
    false
}
