//! Pseudo-localisation: catalogues that look translated, to find hard-coded strings, truncation
//! and mirroring bugs before real translations arrive.
//!
//! - [`Style::Accented`] (`en-XA`): `[Ŷöûûŕ ƀåššķéţ]`. Every letter is swapped for an accented
//!   look-alike, vowels are doubled to make the text about 35% longer (German and Finnish often
//!   run 30–40% longer than English), and the text is bracketed so clipping is obvious.
//! - [`Style::Rtl`] (`ar-XB`): the English text, mirrored with right-to-left overrides, in an RTL
//!   locale, so layouts flip as they would in Arabic or Hebrew while staying readable.
//!
//! Only text is changed. Placeholders, markup, selectors and keys are kept, so a pseudo
//! catalogue formats with the same arguments and selects the same variants.

use crate::catalogue::{Catalogue, CatalogueEntry};
use crate::error::Result;
use crate::message::Message;
use crate::syntax::ast::{Body, Pattern, PatternPart};

/// Which pseudo-locale to make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Accented,
    Rtl,
}

impl Style {
    /// The pseudo-locale each style is written for, as Android and Chromium name them.
    pub fn locale(self) -> &'static str {
        match self {
            Self::Accented => "en-XA",
            Self::Rtl => "ar-XB",
        }
    }
}

fn accent(c: char) -> char {
    const FROM: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const TO: &str = "åƀçđéƒĝĥîĵķļɱñöþǫŕšţûṽŵẋýžÅƁÇĐÉƑĜĤÎĴĶĻṀÑÖÞǪŔŠŢÛṼŴẊÝŽ";
    FROM.chars()
        .position(|f| f == c)
        .and_then(|i| TO.chars().nth(i))
        .unwrap_or(c)
}

fn text(s: &str, style: Style) -> String {
    match style {
        Style::Accented => {
            let mut out = String::with_capacity(s.len() * 2);
            for c in s.chars() {
                out.push(accent(c));
                if "aeiouAEIOU".contains(c) {
                    out.push(accent(c));
                }
            }
            out
        }
        // RLO … PDF around each run: the letters display mirrored, as RTL text would flow.
        Style::Rtl if s.chars().any(char::is_alphabetic) => format!("\u{202E}{s}\u{202C}"),
        Style::Rtl => s.to_owned(),
    }
}

fn pattern(p: &Pattern, style: Style) -> Pattern {
    let mut out: Pattern = p
        .iter()
        .map(|part| match part {
            PatternPart::Text(t) => PatternPart::Text(text(t, style)),
            other => other.clone(),
        })
        .collect();
    if style == Style::Accented && !out.is_empty() {
        out.insert(0, PatternPart::Text("[".into()));
        out.push(PatternPart::Text("]".into()));
    }
    out
}

/// Pseudo-localises one message.
pub fn message(m: &Message, style: Style) -> Result<Message> {
    let mut model = m.model().clone();
    match &mut model.body {
        Body::Pattern(p) => *p = pattern(p, style),
        Body::Matcher { variants, .. } => {
            for v in variants {
                v.value = pattern(&v.value, style);
            }
        }
    }
    Message::from_model(model)
}

/// Pseudo-localises a whole catalogue (usually the source locale's) into the style's locale.
/// Messages that don't parse are skipped and returned with their errors.
pub fn catalogue(source: &Catalogue, style: Style) -> Result<(Catalogue, Vec<String>)> {
    let mut out = Catalogue::new(style.locale(), source.namespace())?;
    let mut failed = Vec::new();
    for id in source.ids() {
        let Some(Ok(m)) = source.message(id) else {
            failed.push(id.clone());
            continue;
        };
        let pseudo = message(&m, style)?;
        out.insert(CatalogueEntry {
            id: id.clone(),
            source: pseudo.to_source(),
            description: source.entry(id).and_then(|e| e.description),
            mf1: false,
        })?;
    }
    Ok((out, failed))
}
