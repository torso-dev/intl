//! Formatting: expression resolution, pattern selection, fallback and bidi isolation, as the
//! spec's `formatting.md` defines them.
//!
//! Formatting never fails. Every problem is reported as a [`MessageError`] beside the output,
//! and the affected placeholder formats as its fallback (`{$count}`), so a broken translation
//! degrades to readable text instead of an exception in someone's UI.

pub(crate) mod functions;
mod value;

use std::collections::HashMap;

use torso_format::MessageValue;

use crate::syntax::ast::{
    Body, Declaration, Expression, Key, MarkupKind, Message, Operand, Opt, Pattern, PatternPart,
};
use crate::syntax::parse::nfc;
pub use value::Dir;
use value::{DateKind, Kind, Num, NumberKind, OptValue, Options, Resolved, Rv};

/// A formatting error kind, named as in the spec's test suite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    UnresolvedVariable,
    UnknownFunction,
    BadOperand,
    BadOption,
    BadSelector,
    BadVariantKey,
    /// Anything else a function reports (`message-function-error`).
    Function,
    /// Torso Intl: no locale in the chain has the message ID.
    MissingMessage,
    /// Torso Intl: a locale's message doesn't parse, so the next locale's was used.
    BadMessage,
}

impl ErrorKind {
    /// The code, as the spec's test suite names it (`bad-operand`).
    pub fn code(self) -> &'static str {
        match self {
            Self::UnresolvedVariable => "unresolved-variable",
            Self::UnknownFunction => "unknown-function",
            Self::BadOperand => "bad-operand",
            Self::BadOption => "bad-option",
            Self::BadSelector => "bad-selector",
            Self::BadVariantKey => "bad-variant-key",
            Self::Function => "message-function-error",
            Self::MissingMessage => "missing-message",
            Self::BadMessage => "bad-message",
        }
    }
}

/// A problem met while formatting. The output is still produced, with fallbacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageError {
    /// What kind of problem.
    pub kind: ErrorKind,
    /// What went wrong, in English, for logs.
    pub message: String,
}

#[derive(Debug, Default)]
pub(crate) struct Errors(pub(crate) Vec<MessageError>);

impl Errors {
    pub(crate) fn push(&mut self, kind: ErrorKind, message: impl Into<String>) {
        self.0.push(MessageError {
            kind,
            message: message.into(),
        });
    }
}

/// How placeholders are isolated in string output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BidiIsolation {
    /// The spec's Default Bidi Strategy: FSI/LRI/RLI … PDI around placeholders that need it.
    #[default]
    Default,
    /// No control characters (for logs, tests, or a UI layer that isolates itself).
    None,
}

/// One piece of a formatted message.
///
/// `kind` is `text`, `string`, `number`, `datetime`, `fallback` or `markup`. For values, `name`
/// is the variable the value came from (when it came from one); for markup it's the tag and
/// `markup` says `open`, `close` or `standalone`. `dir` is set when the value needs isolation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// `text`, `string`, `number`, `datetime`, `fallback` or `markup`.
    pub kind: &'static str,
    /// The text: formatted, literal, or (for a fallback) the source without braces.
    pub value: String,
    /// The variable a value came from, or the markup tag.
    pub name: Option<String>,
    /// For markup: open, close or standalone.
    pub markup: Option<MarkupKind>,
    /// Markup options, as strings.
    pub options: Vec<(String, String)>,
    /// For values: their direction, for isolation.
    pub dir: Option<Dir>,
    /// Whether `u:dir` asked for isolation even where the direction matches the message's.
    pub isolate: bool,
    /// `u:id`.
    pub id: Option<String>,
}

impl Part {
    fn text(value: String) -> Self {
        Self {
            kind: "text",
            value,
            name: None,
            markup: None,
            options: Vec::new(),
            dir: None,
            isolate: false,
            id: None,
        }
    }
}

/// The formatted parts and anything that went wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Formatted {
    /// The message, piece by piece.
    pub parts: Vec<Part>,
    /// Problems met; the parts use fallbacks for them.
    pub errors: Vec<MessageError>,
    /// The message's own direction, from its locale.
    pub dir: Dir,
}

impl Formatted {
    /// The parts as one string: markup is dropped and placeholders are isolated per `bidi`.
    pub fn to_string_with(&self, bidi: BidiIsolation) -> String {
        let mut out = String::new();
        for p in &self.parts {
            match p.kind {
                "text" => out.push_str(&p.value),
                "markup" => {}
                kind => {
                    let value = if kind == "fallback" {
                        format!("{{{}}}", p.value)
                    } else {
                        p.value.clone()
                    };
                    let isolate = match (bidi, p.dir) {
                        // No direction: the whole message (a missing one's `{id}`).
                        (BidiIsolation::None, _) | (_, None) => None,
                        (BidiIsolation::Default, Some(Dir::Ltr))
                            if self.dir == Dir::Ltr && !p.isolate =>
                        {
                            None
                        }
                        (BidiIsolation::Default, Some(Dir::Ltr)) => Some('\u{2066}'),
                        (BidiIsolation::Default, Some(Dir::Rtl)) => Some('\u{2067}'),
                        (BidiIsolation::Default, _) => Some('\u{2068}'),
                    };
                    if let Some(open) = isolate {
                        out.push(open);
                        out.push_str(&value);
                        out.push('\u{2069}');
                    } else {
                        out.push_str(&value);
                    }
                }
            }
        }
        out
    }
}

/// Everything formatting needs besides the message and its arguments.
#[derive(Debug, Clone)]
pub struct Context<'a> {
    /// The locale chain to format in, best first (`["fr-CA", "fr"]`).
    pub locales: &'a [String],
    /// The message's direction; usually the locale's.
    pub dir: Dir,
}

struct Resolver<'a> {
    msg: &'a Message,
    args: HashMap<std::borrow::Cow<'a, str>, &'a MessageValue>,
    ctx: &'a Context<'a>,
    errors: Errors,
    /// Declaration results, evaluated on first use (call-by-need, as the spec requires).
    memo: Vec<Option<Rv>>,
}

fn escape_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('|');
    for c in s.chars() {
        if matches!(c, '\\' | '|') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('|');
    out
}

fn plain(kind: Kind) -> Rv {
    Rv::Value(Resolved {
        kind,
        options: Options::new(),
        dir: None,
        id: None,
    })
}

impl Resolver<'_> {
    /// A variable's value as seen by code at declaration index `before` (or the body).
    fn variable(&mut self, name: &str, before: usize) -> Rv {
        if let Some(i) = self.msg.declarations[..before]
            .iter()
            .rposition(|d| d.name() == name)
        {
            if let Some(rv) = &self.memo[i] {
                return rv.clone();
            }
            let rv = match &self.msg.declarations[i] {
                Declaration::Input { value, .. } | Declaration::Local { value, .. } => {
                    self.expression(value, i)
                }
            };
            // A local whose value failed formats as its own name: `{$var}`.
            let rv = if let Rv::Fallback(_) = rv {
                Rv::Fallback(format!("${name}"))
            } else {
                rv
            };
            self.memo[i] = Some(rv.clone());
            return rv;
        }
        match self.args.get(name) {
            None => {
                self.errors.push(
                    ErrorKind::UnresolvedVariable,
                    format!("no value was given for `${name}`"),
                );
                Rv::Fallback(format!("${name}"))
            }
            Some(MessageValue::String(s)) => plain(Kind::Text(s.clone())),
            Some(MessageValue::Number(n)) => plain(Kind::Number {
                kind: NumberKind::Number,
                value: Num::from_f64(*n),
                select: Some("plural"),
            }),
            Some(MessageValue::Decimal(d)) => match torso_format::Decimal::parse(d) {
                Some(d) => plain(Kind::Number {
                    kind: NumberKind::Number,
                    value: Num::Exact(d),
                    select: Some("plural"),
                }),
                None => plain(Kind::Text(d.clone())),
            },
            Some(MessageValue::Date(ms)) => plain(Kind::Date {
                kind: DateKind::DateTime,
                ms: *ms,
                floating: false,
            }),
        }
    }

    fn operand(&mut self, o: &Operand, before: usize) -> Rv {
        match o {
            Operand::Literal(l) => plain(Kind::Text(l.clone())),
            Operand::Variable(v) => self.variable(v, before),
        }
    }

    fn options(&mut self, options: &[Opt], before: usize) -> Options {
        let mut out = Options::new();
        for o in options {
            let literal = matches!(o.value, Operand::Literal(_));
            match self.operand(&o.value, before) {
                Rv::Fallback(_) => self.errors.push(
                    ErrorKind::BadOption,
                    format!("the value of `{}` couldn't be resolved", o.name),
                ),
                Rv::Value(r) => {
                    let (text, number) = match &r.kind {
                        Kind::Text(s) | Kind::String(s) => (s.clone(), None),
                        Kind::Number { value, .. } => (
                            functions::exact(value),
                            match value {
                                Num::Exact(d) => Some(d.clone()),
                                Num::NonFinite(_) => None,
                            },
                        ),
                        Kind::Date { .. } => {
                            self.errors.push(
                                ErrorKind::BadOption,
                                format!("`{}` can't take a date", o.name),
                            );
                            continue;
                        }
                    };
                    out.insert(
                        o.name.clone(),
                        OptValue {
                            text,
                            number,
                            literal,
                        },
                    );
                }
            }
        }
        out
    }

    /// Applies and removes the `u:` options.
    fn unicode_options(
        &mut self,
        opts: &mut Options,
        markup: bool,
    ) -> (Option<Dir>, Option<String>) {
        let id = opts.remove("u:id").map(|v| v.text);
        opts.remove("u:locale");
        let dir = match opts.remove("u:dir") {
            None => None,
            Some(_) if markup => {
                self.errors
                    .push(ErrorKind::BadOption, "`u:dir` can't be set on markup");
                None
            }
            Some(v) => match v.text.as_str() {
                "ltr" => Some(Dir::Ltr),
                "rtl" => Some(Dir::Rtl),
                "auto" => Some(Dir::Auto),
                "inherit" => None,
                _ => {
                    self.errors.push(
                        ErrorKind::BadOption,
                        "`u:dir` must be ltr, rtl, auto or inherit",
                    );
                    None
                }
            },
        };
        (dir, id)
    }

    fn expression(&mut self, e: &Expression, before: usize) -> Rv {
        const KNOWN: &[&str] = &[
            "string", "number", "integer", "percent", "currency", "unit", "offset", "date", "time",
            "datetime",
        ];
        let source = match &e.operand {
            Some(Operand::Literal(l)) => escape_literal(l),
            Some(Operand::Variable(v)) => format!("${v}"),
            None => format!(":{}", e.function.as_ref().map_or("", |f| f.name.as_str())),
        };
        let operand = e.operand.as_ref().map(|o| self.operand(o, before));
        let Some(function) = &e.function else {
            return operand.unwrap_or(Rv::Fallback(source));
        };
        let mut opts = self.options(&function.options, before);
        let (dir, id) = self.unicode_options(&mut opts, false);
        if !KNOWN.contains(&function.name.as_str()) {
            self.errors.push(
                ErrorKind::UnknownFunction,
                format!("there is no function `:{}`", function.name),
            );
            return Rv::Fallback(match operand {
                Some(Rv::Fallback(f)) => f,
                _ => source,
            });
        }
        let operand = match operand {
            Some(Rv::Fallback(f)) => {
                if function.name != "string" {
                    self.errors.push(
                        ErrorKind::BadOperand,
                        format!("`:{}` has no value to work on", function.name),
                    );
                }
                return Rv::Fallback(f);
            }
            Some(Rv::Value(r)) => Some(r),
            None => None,
        };
        let result = match function.name.as_str() {
            "string" => functions::string(operand.as_ref()),
            "number" => functions::number(
                NumberKind::Number,
                operand.as_ref(),
                &opts,
                &mut self.errors,
            ),
            "integer" => functions::number(
                NumberKind::Integer,
                operand.as_ref(),
                &opts,
                &mut self.errors,
            ),
            "percent" => functions::number(
                NumberKind::Percent,
                operand.as_ref(),
                &opts,
                &mut self.errors,
            ),
            "currency" => functions::number(
                NumberKind::Currency,
                operand.as_ref(),
                &opts,
                &mut self.errors,
            ),
            "unit" => {
                functions::number(NumberKind::Unit, operand.as_ref(), &opts, &mut self.errors)
            }
            "offset" => functions::offset(operand.as_ref(), &opts),
            "date" => functions::datetime(DateKind::Date, operand.as_ref(), &opts),
            "time" => functions::datetime(DateKind::Time, operand.as_ref(), &opts),
            "datetime" => functions::datetime(DateKind::DateTime, operand.as_ref(), &opts),
            _ => unreachable!("checked against KNOWN"),
        };
        match result {
            Ok(mut r) => {
                r.dir = dir;
                r.id = id;
                Rv::Value(r)
            }
            Err(kind) => {
                let what = match kind {
                    ErrorKind::BadOperand => {
                        format!("`:{}` can't format this value", function.name)
                    }
                    _ => format!("`:{}` has invalid options", function.name),
                };
                self.errors.push(kind, what);
                Rv::Fallback(source)
            }
        }
    }

    /// Match(rv, key) and the key's rank: 2 for an exact number, 1 for a category or string,
    /// `None` for no match.
    fn key_match(&mut self, rv: &Rv, key: &str) -> Option<u8> {
        let Rv::Value(r) = rv else { return None };
        match &r.kind {
            Kind::String(s) => (nfc(s) == nfc(key)).then_some(1),
            Kind::Number {
                kind,
                value,
                select: Some(mode),
            } => {
                let value = if *kind == NumberKind::Percent {
                    if let Num::Exact(d) = value {
                        d.clone().shifted(2).map_or(value.clone(), Num::Exact)
                    } else {
                        value.clone()
                    }
                } else {
                    value.clone()
                };
                if functions::number_literal(key).is_some() {
                    let key = torso_format::Decimal::parse(key)
                        .map(|d| d.to_plain())
                        .unwrap_or_default();
                    return (functions::exact(&value) == key).then_some(2);
                }
                if ["zero", "one", "two", "few", "many", "other"].contains(&key) {
                    if *mode == "exact" {
                        return None;
                    }
                    let category = functions::category(
                        self.ctx.locales,
                        &value,
                        *mode == "ordinal",
                        &r.options,
                    );
                    return (category.as_deref() == Some(key)).then_some(1);
                }
                self.errors.push(
                    ErrorKind::BadVariantKey,
                    format!("`{key}` isn't a number or a plural category"),
                );
                None
            }
            _ => None,
        }
    }

    fn select<'m>(
        &mut self,
        selectors: &[String],
        variants: &'m [crate::syntax::ast::Variant],
    ) -> &'m Pattern {
        let before = self.msg.declarations.len();
        let mut resolved = Vec::with_capacity(selectors.len());
        for s in selectors {
            let errors_before = self.errors.0.len();
            let rv = self.variable(s, before);
            // A selector that failed only because an argument is missing has already said so.
            let unresolved = self.errors.0[errors_before..]
                .iter()
                .any(|e| e.kind == ErrorKind::UnresolvedVariable);
            let selectable = match &rv {
                Rv::Value(Resolved {
                    kind: Kind::String(_),
                    ..
                }) => true,
                Rv::Value(Resolved {
                    kind: Kind::Number { select, .. },
                    ..
                }) => select.is_some(),
                Rv::Fallback(_)
                | Rv::Value(Resolved {
                    kind: Kind::Text(_) | Kind::Date { .. },
                    ..
                }) => false,
            };
            if !selectable && !unresolved {
                self.errors.push(
                    ErrorKind::BadSelector,
                    format!("`${s}` can't be used to select"),
                );
            }
            resolved.push(if selectable {
                rv
            } else {
                Rv::Fallback(String::new())
            });
        }
        // Rank every variant: keys compared left to right, exact > category > `*`.
        let mut best: Option<(Vec<u8>, &Pattern)> = None;
        let mut cache: HashMap<(usize, &str), Option<u8>> = HashMap::new();
        'variants: for v in variants {
            let mut rank = Vec::with_capacity(v.keys.len());
            for (i, k) in v.keys.iter().enumerate() {
                match k {
                    Key::CatchAll => rank.push(0),
                    Key::Literal(l) => {
                        let m = if let Some(m) = cache.get(&(i, l.as_str())) {
                            *m
                        } else {
                            let m = self.key_match(&resolved[i], l);
                            cache.insert((i, l.as_str()), m);
                            m
                        };
                        match m {
                            Some(r) => rank.push(r),
                            None => continue 'variants,
                        }
                    }
                }
            }
            if best.as_ref().is_none_or(|(b, _)| rank > *b) {
                best = Some((rank, &v.value));
            }
        }
        // Validation guarantees a variant of all `*`, which always matches.
        best.map_or(&variants[variants.len() - 1].value, |(_, p)| p)
    }

    fn format_value(&mut self, rv: Rv, name: Option<String>) -> Part {
        let mut part = Part::text(String::new());
        part.name = name;
        let r = match rv {
            Rv::Fallback(source) => {
                part.kind = "fallback";
                part.value = source;
                part.dir = Some(Dir::Auto);
                return part;
            }
            Rv::Value(r) => r,
        };
        let locale_dir = self.ctx.dir;
        let (kind, value, dir) = match &r.kind {
            Kind::Text(s) | Kind::String(s) => ("string", Some(s.clone()), Dir::Auto),
            Kind::Number { kind, value, .. } => (
                "number",
                functions::format_number(
                    self.ctx.locales,
                    *kind,
                    value,
                    &r.options,
                    &mut self.errors,
                ),
                locale_dir,
            ),
            Kind::Date { kind, ms, floating } => {
                let options =
                    functions::date_options(*kind, *floating, &r.options, &mut self.errors);
                let out = match torso_format::date_time_format(self.ctx.locales, &options)
                    .and_then(|f| f.format(*ms))
                {
                    Ok(s) => Some(s),
                    Err(e) => {
                        self.errors.push(ErrorKind::BadOption, e.to_string());
                        None
                    }
                };
                ("datetime", out, locale_dir)
            }
        };
        if let Some(v) = value {
            part.kind = kind;
            part.value = v;
            part.dir = Some(r.dir.unwrap_or(dir));
            part.isolate = r.dir.is_some();
            part.id = r.id;
        } else {
            part.kind = "fallback";
            part.value = String::from("\u{FFFD}");
            part.dir = Some(Dir::Auto);
        }
        part
    }

    fn pattern(&mut self, pattern: &Pattern) -> Vec<Part> {
        let before = self.msg.declarations.len();
        let mut parts = Vec::with_capacity(pattern.len());
        for p in pattern {
            match p {
                PatternPart::Text(t) => match parts.last_mut() {
                    Some(Part {
                        kind: "text",
                        value,
                        ..
                    }) => value.push_str(t),
                    _ => parts.push(Part::text(t.clone())),
                },
                PatternPart::Expression(e) => {
                    let name = match &e.operand {
                        Some(Operand::Variable(v)) => Some(v.clone()),
                        _ => None,
                    };
                    let rv = self.expression(e, before);
                    let part = self.format_value(rv, name);
                    parts.push(part);
                }
                PatternPart::Markup(m) => {
                    let mut opts = self.options(&m.options, before);
                    let (_, id) = self.unicode_options(&mut opts, true);
                    parts.push(Part {
                        kind: "markup",
                        value: String::new(),
                        name: Some(m.name.clone()),
                        markup: Some(m.kind),
                        options: opts.into_iter().map(|(k, v)| (k, v.text)).collect(),
                        dir: None,
                        isolate: false,
                        id,
                    });
                }
            }
        }
        parts
    }
}

/// Formats a valid message.
pub fn format(msg: &Message, args: &[(String, MessageValue)], ctx: &Context<'_>) -> Formatted {
    let mut r = Resolver {
        msg,
        args: args.iter().map(|(k, v)| (nfc(k), v)).collect(),
        ctx,
        errors: Errors::default(),
        memo: vec![None; msg.declarations.len()],
    };
    let parts = match &msg.body {
        Body::Pattern(p) => r.pattern(p),
        Body::Matcher {
            selectors,
            variants,
        } => {
            let chosen = r.select(selectors, variants);
            r.pattern(chosen)
        }
    };
    Formatted {
        parts,
        errors: r.errors.0,
        dir: ctx.dir,
    }
}
