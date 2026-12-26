//! Catalogues (one locale's messages, usually one namespace of them) and bundles (catalogues for
//! a fallback chain of locales, looked up in order).
//!
//! The format is JSON, the same for source and compiled catalogues:
//!
//! ```json
//! { "v": 1, "locale": "fr", "ns": "cart",
//!   "messages": { "cart.items": ".input {$n :integer} …", "legacy": { "message": "…", "syntax": "mf1" } } }
//! ```
//!
//! A message is either its MF2 source or `{ message, description?, syntax? }`. Compiling turns
//! every entry into normalised MF2 source. Messages are parsed on first use and cached, so a
//! large catalogue costs nothing for the keys a screen never shows.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use serde_json::Value as Json;

use crate::error::{IntlError, Result};
use crate::format::{BidiIsolation, ErrorKind, Formatted, MessageError, Part};
use crate::message::{MAX_MESSAGE_LEN, Message};
use crate::{Dir, Value, locale};

/// The largest catalogue accepted, in bytes of JSON.
pub const MAX_CATALOGUE_BYTES: usize = 8 * 1024 * 1024;
/// The longest message ID.
const MAX_ID_LEN: usize = 256;
/// The catalogue format version this build reads and writes.
const VERSION: u64 = 1;

/// One entry of a catalogue, as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogueEntry {
    /// The message ID.
    pub id: String,
    /// The message as written (MF2, or MF1 when `mf1`).
    pub source: String,
    /// For translators: where the string appears and what its arguments are.
    pub description: Option<String>,
    /// The entry is ICU `MessageFormat` 1, converted to MF2 when parsed.
    pub mf1: bool,
}

#[derive(Debug)]
struct Entry {
    source: String,
    description: Option<String>,
    mf1: bool,
    parsed: OnceLock<std::result::Result<Arc<Message>, IntlError>>,
}

impl Entry {
    fn message(&self) -> std::result::Result<Arc<Message>, IntlError> {
        self.parsed
            .get_or_init(|| {
                let m = if self.mf1 {
                    #[cfg(feature = "tooling")]
                    {
                        crate::mf1::convert(&self.source)?
                    }
                    #[cfg(not(feature = "tooling"))]
                    return Err(IntlError::Catalogue {
                        message: "MF1 messages are converted when a catalogue is compiled; compile it with `torso-intl compile`".into(),
                    });
                } else {
                    Message::parse(&self.source)?
                };
                Ok(Arc::new(m))
            })
            .clone()
    }
}

/// One locale's messages.
#[derive(Debug)]
pub struct Catalogue {
    locale: String,
    namespace: Option<String>,
    entries: HashMap<String, Entry>,
    /// IDs in the order the file lists them, for writing back out.
    order: Vec<String>,
}

fn bad(message: impl Into<String>) -> IntlError {
    IntlError::Catalogue {
        message: message.into(),
    }
}

/// A message ID: 1–256 characters, no control characters.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().count() <= MAX_ID_LEN && !id.chars().any(char::is_control)
}

impl Catalogue {
    /// An empty catalogue for `locale` (canonicalised).
    pub fn new(locale: &str, namespace: Option<&str>) -> Result<Self> {
        let locale = canonical(locale)?;
        Ok(Self {
            locale,
            namespace: namespace.map(str::to_owned),
            entries: HashMap::new(),
            order: Vec::new(),
        })
    }

    /// Reads a catalogue from JSON. The structure, sizes and IDs are checked here; message
    /// syntax is checked when a message is first used (or all at once with [`Self::check`]).
    pub fn from_json(json: &str) -> Result<Self> {
        if json.len() > MAX_CATALOGUE_BYTES {
            return Err(bad(format!(
                "the catalogue is larger than {MAX_CATALOGUE_BYTES} bytes"
            )));
        }
        let root: Json = serde_json::from_str(json)
            .map_err(|e| bad(format!("the catalogue isn't JSON: {e}")))?;
        let obj = root
            .as_object()
            .ok_or_else(|| bad("a catalogue is a JSON object"))?;
        match obj.get("v").and_then(Json::as_u64) {
            Some(VERSION) => {}
            Some(v) => {
                return Err(bad(format!(
                    "catalogue format version {v} is newer than this engine reads ({VERSION})"
                )));
            }
            None => return Err(bad("the catalogue has no format version (`\"v\": 1`)")),
        }
        let locale = obj
            .get("locale")
            .and_then(Json::as_str)
            .ok_or_else(|| bad("the catalogue has no `locale`"))?;
        let namespace = obj.get("ns").and_then(Json::as_str);
        let mut cat = Self::new(locale, namespace)?;
        let messages = obj
            .get("messages")
            .and_then(Json::as_object)
            .ok_or_else(|| bad("the catalogue has no `messages` object"))?;
        for (id, v) in messages {
            let (source, description, mf1) = match v {
                Json::String(s) => (s.clone(), None, false),
                Json::Object(o) => {
                    let source = o
                        .get("message")
                        .and_then(Json::as_str)
                        .ok_or_else(|| bad(format!("`{id}` has no `message` string")))?;
                    let syntax = o.get("syntax").and_then(Json::as_str).unwrap_or("mf2");
                    if !matches!(syntax, "mf1" | "mf2") {
                        return Err(bad(format!("`{id}` has unknown syntax `{syntax}`")));
                    }
                    (
                        source.to_owned(),
                        o.get("description")
                            .and_then(Json::as_str)
                            .map(str::to_owned),
                        syntax == "mf1",
                    )
                }
                _ => return Err(bad(format!("`{id}` must be a string or an object"))),
            };
            cat.insert(CatalogueEntry {
                id: id.clone(),
                source,
                description,
                mf1,
            })?;
        }
        Ok(cat)
    }

    /// Adds or replaces a message.
    pub fn insert(&mut self, entry: CatalogueEntry) -> Result<()> {
        if !valid_id(&entry.id) {
            return Err(bad(format!(
                "`{}` isn't a valid message ID (1–{MAX_ID_LEN} characters, no control characters)",
                entry.id.escape_debug()
            )));
        }
        if entry.source.len() > MAX_MESSAGE_LEN {
            return Err(bad(format!(
                "`{}` is longer than {MAX_MESSAGE_LEN} bytes",
                entry.id
            )));
        }
        if !self.entries.contains_key(&entry.id) {
            self.order.push(entry.id.clone());
        }
        self.entries.insert(
            entry.id,
            Entry {
                source: entry.source,
                description: entry.description,
                mf1: entry.mf1,
                parsed: OnceLock::new(),
            },
        );
        Ok(())
    }

    /// The catalogue's locale, canonicalised.
    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// The namespace, if the catalogue has one.
    pub fn namespace(&self) -> Option<&str> {
        self.namespace.as_deref()
    }

    /// How many messages it has.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it has no messages.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether it has `id`.
    pub fn contains(&self, id: &str) -> bool {
        self.entries.contains_key(id)
    }

    /// The IDs, in file order.
    pub fn ids(&self) -> &[String] {
        &self.order
    }

    /// An entry as written.
    pub fn entry(&self, id: &str) -> Option<CatalogueEntry> {
        self.entries.get(id).map(|e| CatalogueEntry {
            id: id.to_owned(),
            source: e.source.clone(),
            description: e.description.clone(),
            mf1: e.mf1,
        })
    }

    /// The parsed message for `id`: `None` if there is none, an error if it doesn't parse.
    pub fn message(&self, id: &str) -> Option<Result<Arc<Message>>> {
        self.entries.get(id).map(Entry::message)
    }

    /// Parses every message; the IDs that fail, with why.
    pub fn check(&self) -> Vec<(String, IntlError)> {
        self.order
            .iter()
            .filter_map(|id| match self.entries[id].message() {
                Ok(_) => None,
                Err(e) => Some((id.clone(), e)),
            })
            .collect()
    }

    /// The compiled form: every message as canonical MF2 source, keeping only `keep` when
    /// given. Fails on the first message that doesn't parse.
    #[cfg(feature = "tooling")]
    pub fn compile(&self, keep: Option<&[String]>) -> Result<String> {
        let mut messages = serde_json::Map::new();
        for id in &self.order {
            if keep.is_some_and(|k| !k.iter().any(|x| x == id)) {
                continue;
            }
            let m = self.entries[id].message().map_err(|e| match e {
                IntlError::Syntax {
                    message,
                    line,
                    column,
                } => IntlError::Syntax {
                    message: format!("{id}: {message}"),
                    line,
                    column,
                },
                IntlError::DataModel { code, message } => IntlError::DataModel {
                    code,
                    message: format!("{id}: {message}"),
                },
                other => other,
            })?;
            messages.insert(id.clone(), Json::String(m.to_source()));
        }
        let mut root = serde_json::Map::new();
        root.insert("v".into(), Json::from(VERSION));
        root.insert("locale".into(), Json::String(self.locale.clone()));
        if let Some(ns) = &self.namespace {
            root.insert("ns".into(), Json::String(ns.clone()));
        }
        root.insert("messages".into(), Json::Object(messages));
        Ok(Json::Object(root).to_string())
    }

    /// The source form, with descriptions and MF1 entries as written.
    #[cfg(feature = "tooling")]
    pub fn to_json(&self) -> String {
        let mut messages = serde_json::Map::new();
        for id in &self.order {
            let e = &self.entries[id];
            let v = if e.description.is_none() && !e.mf1 {
                Json::String(e.source.clone())
            } else {
                let mut o = serde_json::Map::new();
                o.insert("message".into(), Json::String(e.source.clone()));
                if let Some(d) = &e.description {
                    o.insert("description".into(), Json::String(d.clone()));
                }
                if e.mf1 {
                    o.insert("syntax".into(), Json::String("mf1".into()));
                }
                Json::Object(o)
            };
            messages.insert(id.clone(), v);
        }
        let mut root = serde_json::Map::new();
        root.insert("v".into(), Json::from(VERSION));
        root.insert("locale".into(), Json::String(self.locale.clone()));
        if let Some(ns) = &self.namespace {
            root.insert("ns".into(), Json::String(ns.clone()));
        }
        root.insert("messages".into(), Json::Object(messages));
        serde_json::to_string_pretty(&Json::Object(root)).unwrap_or_default()
    }
}

fn canonical(tag: &str) -> Result<String> {
    torso_format::canonical_locales(&[tag.to_owned()])?
        .into_iter()
        .next()
        .ok_or_else(|| IntlError::Locale {
            message: format!("`{tag}` isn't a locale"),
        })
}

/// A message formatted from a bundle, with the locale it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormattedMessage {
    /// The parts, errors and direction.
    pub formatted: Formatted,
    /// The locale whose catalogue had the message; differs from the bundle's first locale when
    /// it fell back (a UI should then mark the text with this `lang`).
    pub locale: Option<String>,
}

impl FormattedMessage {
    /// The message as one string.
    pub fn to_string_with(&self, bidi: BidiIsolation) -> String {
        self.formatted.to_string_with(bidi)
    }
}

/// Catalogues for a fallback chain of locales.
#[derive(Debug)]
pub struct Bundle {
    locales: Vec<String>,
    catalogues: Vec<Vec<Catalogue>>,
    dir: Dir,
}

impl Bundle {
    /// A bundle for `locales`, best first. Each locale's CLDR fallbacks are appended after it
    /// (`["fr-CA"]` looks in `fr-CA`, then `fr`), without repeats.
    pub fn new(locales: &[String]) -> Result<Self> {
        let mut chain: Vec<String> = Vec::new();
        for l in locales {
            for c in locale::fallback_chain(l)? {
                if !chain.contains(&c) {
                    chain.push(c);
                }
            }
        }
        if chain.is_empty() {
            return Err(IntlError::Locale {
                message: "a bundle needs at least one locale".into(),
            });
        }
        let dir = locale::direction(&chain[0])?;
        Ok(Self {
            catalogues: chain.iter().map(|_| Vec::new()).collect(),
            locales: chain,
            dir,
        })
    }

    /// The lookup chain.
    pub fn locales(&self) -> &[String] {
        &self.locales
    }

    /// The direction of the first locale.
    pub fn dir(&self) -> Dir {
        self.dir
    }

    /// Adds a catalogue. It must be for one of the bundle's locales; later catalogues for the
    /// same locale win over earlier ones for the same ID.
    pub fn add(&mut self, catalogue: Catalogue) -> Result<()> {
        let Some(i) = self
            .locales
            .iter()
            .position(|l| l.eq_ignore_ascii_case(&catalogue.locale))
        else {
            return Err(bad(format!(
                "a `{}` catalogue doesn't belong in a bundle for {}",
                catalogue.locale,
                self.locales.join(", ")
            )));
        };
        self.catalogues[i].insert(0, catalogue);
        Ok(())
    }

    /// Whether any locale in the chain has `id`.
    pub fn has(&self, id: &str) -> bool {
        self.catalogues.iter().flatten().any(|c| c.contains(id))
    }

    /// Formats `id` from the first locale that has a message for it that parses. A missing
    /// message formats as `{id}` with a `missing-message` error; a broken one is skipped (with
    /// a `bad-message` error) in favour of the next locale's.
    pub fn format(&self, id: &str, args: &[(String, Value)]) -> FormattedMessage {
        let mut errors = Vec::new();
        for (i, cats) in self.catalogues.iter().enumerate() {
            for c in cats {
                match c.message(id) {
                    None => {}
                    Some(Ok(m)) => {
                        let mut f = m.format(&self.locales[i..], args);
                        errors.append(&mut f.errors);
                        f.errors = errors;
                        // The text keeps the direction of the locale it's written in.
                        f.dir = locale::direction(&self.locales[i]).unwrap_or(self.dir);
                        return FormattedMessage {
                            formatted: f,
                            locale: Some(self.locales[i].clone()),
                        };
                    }
                    Some(Err(e)) => errors.push(MessageError {
                        kind: ErrorKind::BadMessage,
                        message: format!("`{id}` in {}: {e}", self.locales[i]),
                    }),
                }
            }
        }
        errors.push(MessageError {
            kind: ErrorKind::MissingMessage,
            message: format!("no locale in {} has `{id}`", self.locales.join(", ")),
        });
        let mut part = Part {
            kind: "fallback",
            value: id.to_owned(),
            name: None,
            markup: None,
            options: Vec::new(),
            dir: None,
            isolate: false,
            id: None,
        };
        part.value.truncate(MAX_ID_LEN * 4);
        FormattedMessage {
            formatted: Formatted {
                parts: vec![part],
                errors,
                dir: self.dir,
            },
            locale: None,
        }
    }
}
