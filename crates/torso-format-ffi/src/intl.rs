//! Torso Intl's bindings, in Format's binary so they share its ICU4X build and data pack.
//! `@torso/intl` wraps these; nothing here is meant to be called directly.

use std::sync::Arc;

use torso_intl as ti;

use crate::{FormatError, MessageArgument, Result};

impl From<ti::IntlError> for FormatError {
    fn from(e: ti::IntlError) -> Self {
        Self::Intl {
            code: e.code().to_owned(),
            message: e.to_string(),
        }
    }
}

fn values(args: Vec<MessageArgument>) -> Result<Vec<(String, ti::Value)>> {
    args.into_iter()
        .map(|a| {
            let a: torso_format::MessageArgument = a.try_into()?;
            Ok((a.name, a.value))
        })
        .collect()
}

/// A markup option, as a string.
#[derive(Debug, uniffi::Record)]
pub struct IntlOption {
    pub name: String,
    pub value: String,
}

/// One piece of a formatted message: `kind` is `text`, `string`, `number`, `datetime`,
/// `fallback` or `markup`.
#[derive(Debug, uniffi::Record)]
pub struct IntlPart {
    pub kind: String,
    pub value: String,
    /// The variable a value came from, or the markup's tag name.
    pub name: Option<String>,
    /// `open`, `close` or `standalone`, for markup.
    pub markup: Option<String>,
    pub options: Vec<IntlOption>,
    /// `ltr`, `rtl` or `auto`, for values.
    pub dir: Option<String>,
    /// Whether `u:dir` asked for isolation.
    pub isolate: bool,
    /// `u:id`.
    pub id: Option<String>,
}

/// A formatting problem; the output was still produced, with fallbacks.
#[derive(Debug, uniffi::Record)]
pub struct IntlMessageError {
    pub code: String,
    pub message: String,
}

/// A formatted message.
#[derive(Debug, uniffi::Record)]
pub struct IntlFormatted {
    /// The message as a string, with bidi isolation if it was asked for.
    pub text: String,
    pub parts: Vec<IntlPart>,
    pub errors: Vec<IntlMessageError>,
    /// The message's direction: `ltr` or `rtl`.
    pub dir: String,
    /// The locale whose catalogue had the message (bundles only).
    pub locale: Option<String>,
}

fn formatted(f: &ti::Formatted, isolate: bool, locale: Option<String>) -> IntlFormatted {
    let bidi = if isolate {
        ti::BidiIsolation::Default
    } else {
        ti::BidiIsolation::None
    };
    IntlFormatted {
        text: f.to_string_with(bidi),
        parts: f
            .parts
            .iter()
            .map(|p| IntlPart {
                kind: p.kind.to_owned(),
                value: p.value.clone(),
                name: p.name.clone(),
                markup: p.markup.map(|m| m.as_str().to_owned()),
                options: p
                    .options
                    .iter()
                    .map(|(name, value)| IntlOption {
                        name: name.clone(),
                        value: value.clone(),
                    })
                    .collect(),
                dir: p.dir.map(|d| d.as_str().to_owned()),
                isolate: p.isolate,
                id: p.id.clone(),
            })
            .collect(),
        errors: f
            .errors
            .iter()
            .map(|e| IntlMessageError {
                code: e.kind.code().to_owned(),
                message: e.message.clone(),
            })
            .collect(),
        dir: f.dir.as_str().to_owned(),
        locale,
    }
}

/// One MF2 (or MF1, converted) message.
#[derive(Debug, uniffi::Object)]
pub struct IntlMessage(ti::Message);

#[uniffi::export]
impl IntlMessage {
    /// Parses `source`; `syntax` is `mf2` or `mf1`.
    #[uniffi::constructor]
    pub fn new(source: String, syntax: String) -> Result<Arc<Self>> {
        Ok(Arc::new(Self(parse(&source, &syntax)?)))
    }

    pub fn format(
        &self,
        locales: Vec<String>,
        values: Vec<MessageArgument>,
        isolate: bool,
    ) -> Result<IntlFormatted> {
        let f = self.0.format(&locales, &self::values(values)?);
        Ok(formatted(&f, isolate, None))
    }

    /// The message as canonical MF2 source.
    pub fn source(&self) -> String {
        self.0.to_source()
    }

    /// The arguments the message reads.
    pub fn arguments(&self) -> Vec<String> {
        self.0.arguments().to_vec()
    }
}

/// Catalogues for a chain of locales.
#[derive(Debug, uniffi::Object)]
pub struct IntlBundle(std::sync::RwLock<ti::Bundle>);

#[uniffi::export]
impl IntlBundle {
    /// A bundle for `locales` (best first), with each one's CLDR fallbacks after it.
    #[uniffi::constructor]
    pub fn new(locales: Vec<String>) -> Result<Arc<Self>> {
        Ok(Arc::new(Self(std::sync::RwLock::new(ti::Bundle::new(
            &locales,
        )?))))
    }

    /// Adds a catalogue (compiled or source JSON) for one of the bundle's locales.
    pub fn add(&self, json: String) -> Result<()> {
        let cat = ti::Catalogue::from_json(&json)?;
        self.0
            .write()
            .map_err(|_| FormatError::Data {
                message: "bundle lock poisoned".into(),
            })?
            .add(cat)?;
        Ok(())
    }

    pub fn locales(&self) -> Vec<String> {
        self.0
            .read()
            .map(|b| b.locales().to_vec())
            .unwrap_or_default()
    }

    /// `ltr` or `rtl`.
    pub fn dir(&self) -> String {
        self.0.read().map_or("ltr", |b| b.dir().as_str()).to_owned()
    }

    pub fn has(&self, id: String) -> bool {
        self.0.read().is_ok_and(|b| b.has(&id))
    }

    pub fn format(
        &self,
        id: String,
        values: Vec<MessageArgument>,
        isolate: bool,
    ) -> Result<IntlFormatted> {
        let values = self::values(values)?;
        let b = self.0.read().map_err(|_| FormatError::Data {
            message: "bundle lock poisoned".into(),
        })?;
        let f = b.format(&id, &values);
        Ok(formatted(&f.formatted, isolate, f.locale))
    }
}

/// A problem with one catalogue entry, for `torso-intl check`.
#[derive(Debug, uniffi::Record)]
pub struct IntlDiagnostic {
    pub id: String,
    pub code: String,
    pub message: String,
}

/// What a message needs, for `torso-intl check`: its arguments, and for each selector its
/// function and the keys its variants use.
#[derive(Debug, uniffi::Record)]
pub struct IntlMessageInfo {
    pub source: String,
    pub arguments: Vec<String>,
    pub selectors: Vec<IntlSelector>,
}

#[derive(Debug, uniffi::Record)]
pub struct IntlSelector {
    pub name: String,
    /// The selector's function (`number`, `integer`, `string`, …), through `.local`s.
    pub function: Option<String>,
    /// `select=ordinal` or `select=exact`, when set.
    pub select: Option<String>,
    /// The literal keys used for this selector (not `*`).
    pub keys: Vec<String>,
}

fn info(m: &ti::Message) -> IntlMessageInfo {
    use ti::syntax::ast::{Body, Key, Operand};
    let model = m.model();
    let mut selectors = Vec::new();
    if let Body::Matcher {
        selectors: names,
        variants,
    } = &model.body
    {
        for (i, name) in names.iter().enumerate() {
            // Follow `.local $a = {$b}` to the expression with the function.
            let mut current = name.clone();
            let mut function = None;
            let mut select = None;
            for d in model.declarations.iter().rev() {
                if d.name() != current {
                    continue;
                }
                if let Some(f) = &d.value().function {
                    function = Some(f.name.clone());
                    select = f.options.iter().find(|o| o.name == "select").and_then(|o| {
                        match &o.value {
                            Operand::Literal(l) => Some(l.clone()),
                            Operand::Variable(_) => None,
                        }
                    });
                    break;
                }
                if let Some(Operand::Variable(v)) = &d.value().operand {
                    current.clone_from(v);
                }
            }
            let mut keys: Vec<String> = Vec::new();
            for v in variants {
                if let Some(Key::Literal(k)) = v.keys.get(i)
                    && !keys.contains(k)
                {
                    keys.push(k.clone());
                }
            }
            selectors.push(IntlSelector {
                name: name.clone(),
                function,
                select,
                keys,
            });
        }
    }
    IntlMessageInfo {
        source: m.to_source(),
        arguments: m.arguments().to_vec(),
        selectors,
    }
}

fn parse(source: &str, syntax: &str) -> Result<ti::Message> {
    match syntax {
        #[cfg(feature = "intl-tooling")]
        "mf1" => Ok(ti::mf1::convert(source)?),
        #[cfg(not(feature = "intl-tooling"))]
        "mf1" => Err(FormatError::Intl {
            code: "syntax-error".into(),
            message: "MF1 is converted at build time (`torso-intl compile`); this engine reads MF2"
                .into(),
        }),
        _ => Ok(ti::Message::parse(source)?),
    }
}

/// Parses a message without formatting it: its canonical source, arguments and selectors.
#[uniffi::export]
pub fn intl_message_info(source: String, syntax: String) -> Result<IntlMessageInfo> {
    Ok(info(&parse(&source, &syntax)?))
}

/// Checks every message in a catalogue; one diagnostic per message that doesn't parse.
#[uniffi::export]
pub fn intl_check_catalogue(json: String) -> Result<Vec<IntlDiagnostic>> {
    let cat = ti::Catalogue::from_json(&json)?;
    Ok(cat
        .check()
        .into_iter()
        .map(|(id, e)| IntlDiagnostic {
            id,
            code: e.code().to_owned(),
            message: e.to_string(),
        })
        .collect())
}

/// Compiles a catalogue: every message as canonical MF2, MF1 converted, keeping only `keep`
/// when given. Fails on the first message that doesn't parse.
#[cfg(feature = "intl-tooling")]
#[uniffi::export]
pub fn intl_compile_catalogue(json: String, keep: Option<Vec<String>>) -> Result<String> {
    let cat = ti::Catalogue::from_json(&json)?;
    Ok(cat.compile(keep.as_deref())?)
}

/// Converts one MF1 message to MF2 source.
#[cfg(feature = "intl-tooling")]
#[uniffi::export]
pub fn intl_convert_mf1(source: String) -> Result<String> {
    Ok(ti::mf1::convert(&source)?.to_source())
}

/// A pseudo-localised copy of a catalogue: `style` is `accented` (`en-XA`) or `rtl` (`ar-XB`).
#[cfg(feature = "intl-tooling")]
#[uniffi::export]
pub fn intl_pseudo_catalogue(json: String, style: String) -> Result<String> {
    let style = match style.as_str() {
        "rtl" => ti::pseudo::Style::Rtl,
        _ => ti::pseudo::Style::Accented,
    };
    let cat = ti::Catalogue::from_json(&json)?;
    let (out, _) = ti::pseudo::catalogue(&cat, style)?;
    Ok(out.compile(None)?)
}

/// The best of `available` for `requested` (best first), if any.
#[uniffi::export]
pub fn intl_negotiate(requested: Vec<String>, available: Vec<String>) -> Option<String> {
    ti::negotiate(&requested, &available)
}

/// The CLDR fallback chain for a locale: `en-AU` → `[en-AU, en-001, en]`.
#[uniffi::export]
pub fn intl_fallback_chain(locale: String) -> Result<Vec<String>> {
    Ok(ti::fallback_chain(&locale)?)
}

/// `ltr` or `rtl`, from the locale's script.
#[uniffi::export]
pub fn intl_direction(locale: String) -> Result<String> {
    Ok(ti::direction(&locale)?.as_str().to_owned())
}

/// The CLDR plural categories a locale uses (`ordinal` for ordinals), for `torso-intl check`.
#[uniffi::export]
pub fn intl_plural_categories(locale: String, ordinal: bool) -> Result<Vec<String>> {
    Ok(ti::plural_categories(&locale, ordinal)?)
}
