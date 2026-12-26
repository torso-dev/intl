//! ICU `MessageFormat` 1 → `MessageFormat` 2.
//!
//! The MF1 message is parsed by Torso Format's own parser (`torso_format::mf1`, the one behind
//! `@torso/format`'s `MessageFormat`), so a legacy string means here exactly what it meant there.
//! MF1 nests `plural` and `select` anywhere in the text. MF2 has one `.match` at the top, so the
//! selectors are hoisted and the text around them is copied into every variant:
//!
//! ```text
//! You have {n, plural, one {# message} other {# messages}}.
//! ```
//! becomes
//! ```text
//! .local $n_plural = {$n :number}
//! .match $n_plural
//! one {{You have {$n_plural} message.}}
//! * {{You have {$n_plural} messages.}}
//! ```
//!
//! `offset:` becomes `:offset`, `=N` an exact key, `other` the catch-all `*`, `selectordinal`
//! `select=ordinal`, and number and date styles and skeletons the equivalent options.

use torso_format::mf1::{DateStyle, Element, NumberStyle, Selector};
use torso_format::{DateTimeFormatOptions, NumberFormatOptions};

use crate::error::{IntlError, Result};
use crate::message::Message;
use crate::syntax::ast::{
    Body, Declaration, Expression, FunctionRef, Key, Markup, MarkupKind, Operand, Opt, Pattern,
    PatternPart, Variant,
};
use crate::syntax::parse;

/// One expanded case: the key chosen for each selector so far, and the pattern.
type Case = (Vec<(usize, Key)>, Pattern);

/// The most variants a converted message may expand to (the product of its selectors' cases).
const MAX_VARIANTS: usize = 256;

fn err(message: impl Into<String>) -> IntlError {
    IntlError::Syntax {
        message: message.into(),
        line: 1,
        column: 1,
    }
}

/// One hoisted selector.
#[derive(Debug, Clone, PartialEq)]
struct Sel {
    /// The MF1 argument.
    arg: String,
    kind: SelKind,
    /// The MF2 local it's bound to.
    local: String,
    /// For a plural with an offset: the local holding the exact value, for `=N` keys.
    exact_local: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
enum SelKind {
    Plural { ordinal: bool, offset: i64 },
    Select,
}

struct Converter {
    selectors: Vec<Sel>,
    names: Vec<String>,
}

fn is_name(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| {
        c.is_ascii_alphabetic() || c == '_' || (!c.is_ascii() && parse::is_name_char(c))
    }) && chars.all(parse::is_name_char)
}

/// The argument's MF2 name, normalised as the MF2 parser does.
fn arg_name(name: &str) -> Result<String> {
    let normalised = parse::nfc(name);
    if is_name(&normalised) {
        Ok(normalised.into_owned())
    } else {
        Err(err(format!(
            "`{{{name}}}` can't be an MF2 variable name; rename the argument (`{{count}}`) first"
        )))
    }
}

fn lit(name: &str, value: impl Into<String>) -> Opt {
    Opt {
        name: name.to_owned(),
        value: Operand::Literal(value.into()),
    }
}

fn call(arg: &str, function: &str, options: Vec<Opt>) -> Expression {
    Expression {
        operand: Some(Operand::Variable(arg.to_owned())),
        function: Some(FunctionRef {
            name: function.to_owned(),
            options,
        }),
        attributes: Vec::new(),
    }
}

/// Number options as `:number`/`:currency`/`:unit` options, and which function they need.
fn number_options(o: &NumberFormatOptions) -> (&'static str, Vec<Opt>) {
    let mut opts = Vec::new();
    let mut push = |name: &str, v: &Option<String>| {
        if let Some(v) = v {
            opts.push(lit(name, v.clone()));
        }
    };
    push("numberingSystem", &o.numbering_system);
    push("notation", &o.notation);
    push("compactDisplay", &o.compact_display);
    push("signDisplay", &o.sign_display);
    push(
        "useGrouping",
        &o.use_grouping.as_ref().map(|g| match g.as_str() {
            "false" => "never".to_owned(),
            "true" => "always".to_owned(),
            other => other.to_owned(),
        }),
    );
    push("roundingMode", &o.rounding_mode);
    push("roundingPriority", &o.rounding_priority);
    push("trailingZeroDisplay", &o.trailing_zero_display);
    let style = o.style.as_deref().unwrap_or("decimal");
    let function = match style {
        "percent" => "percent",
        "currency" => {
            push("currency", &o.currency);
            push("currencyDisplay", &o.currency_display);
            push("currencySign", &o.currency_sign);
            "currency"
        }
        "unit" => {
            push("unit", &o.unit);
            push("unitDisplay", &o.unit_display);
            "unit"
        }
        _ => "number",
    };
    let mut digits = |name: &str, v: Option<u32>| {
        if let Some(v) = v {
            opts.push(lit(name, v.to_string()));
        }
    };
    digits("minimumIntegerDigits", o.minimum_integer_digits);
    digits("minimumSignificantDigits", o.minimum_significant_digits);
    digits("maximumSignificantDigits", o.maximum_significant_digits);
    digits("roundingIncrement", o.rounding_increment);
    if function == "currency" {
        // `:currency` has one `fractionDigits`; MF1 currency skeletons set both or neither.
        if let (Some(min), Some(max)) = (o.minimum_fraction_digits, o.maximum_fraction_digits)
            && min == max
        {
            digits("fractionDigits", Some(min));
        }
    } else {
        digits("minimumFractionDigits", o.minimum_fraction_digits);
        digits("maximumFractionDigits", o.maximum_fraction_digits);
    }
    (function, opts)
}

/// Intl.DateTimeFormat options as `:datetime` component options.
fn date_options(o: &DateTimeFormatOptions) -> Vec<Opt> {
    let mut opts = Vec::new();
    for (name, v) in [
        ("calendar", &o.calendar),
        ("numberingSystem", &o.numbering_system),
        ("timeZone", &o.time_zone),
        ("hourCycle", &o.hour_cycle),
        ("dateStyle", &o.date_style),
        ("timeStyle", &o.time_style),
        ("weekday", &o.weekday),
        ("era", &o.era),
        ("year", &o.year),
        ("month", &o.month),
        ("day", &o.day),
        ("dayPeriod", &o.day_period),
        ("hour", &o.hour),
        ("minute", &o.minute),
        ("second", &o.second),
        ("timeZoneName", &o.time_zone_name),
    ] {
        if let Some(v) = v {
            opts.push(lit(name, v.clone()));
        }
    }
    if let Some(h) = o.hour12 {
        opts.push(lit("hour12", h.to_string()));
    }
    if let Some(f) = o.fractional_second_digits {
        opts.push(lit("fractionalSecondDigits", f.to_string()));
    }
    opts
}

/// MF1's named date and time styles (intl-messageformat's), as component options.
fn named_date(name: &str, time: bool) -> Vec<Opt> {
    let pairs: &[(&str, &str)] = match (time, name) {
        (false, "short") => &[
            ("month", "numeric"),
            ("day", "numeric"),
            ("year", "2-digit"),
        ],
        (false, "long") => &[("month", "long"), ("day", "numeric"), ("year", "numeric")],
        (false, "full") => &[
            ("weekday", "long"),
            ("month", "long"),
            ("day", "numeric"),
            ("year", "numeric"),
        ],
        (false, "medium") => &[("month", "short"), ("day", "numeric"), ("year", "numeric")],
        // Unknown date style names format with no options, as in intl-messageformat.
        (false, _) => &[
            ("year", "numeric"),
            ("month", "numeric"),
            ("day", "numeric"),
        ],
        (true, "short") => &[("hour", "numeric"), ("minute", "numeric")],
        (true, "long" | "full") => &[
            ("hour", "numeric"),
            ("minute", "numeric"),
            ("second", "numeric"),
            ("timeZoneName", "short"),
        ],
        (true, _) => &[
            ("hour", "numeric"),
            ("minute", "numeric"),
            ("second", "numeric"),
        ],
    };
    pairs.iter().map(|(k, v)| lit(k, *v)).collect()
}

impl Converter {
    fn fresh(&mut self, base: &str, suffix: &str) -> String {
        let mut name = format!("{base}_{suffix}");
        let mut n = 2;
        while self.names.contains(&name) {
            name = format!("{base}_{suffix}{n}");
            n += 1;
        }
        self.names.push(name.clone());
        name
    }

    /// The hoisted selector for a plural or select, made once per distinct argument and kind.
    fn selector(&mut self, arg: &str, kind: SelKind) -> Result<usize> {
        let arg = arg_name(arg)?;
        if let Some(i) = self
            .selectors
            .iter()
            .position(|s| s.arg == arg && s.kind == kind)
        {
            return Ok(i);
        }
        let suffix = match kind {
            SelKind::Plural { ordinal: true, .. } => "ordinal",
            SelKind::Plural { .. } => "plural",
            SelKind::Select => "select",
        };
        let local = self.fresh(&arg, suffix);
        let exact_local = match kind {
            SelKind::Plural { offset, .. } if offset != 0 => Some(self.fresh(&arg, "exact")),
            _ => None,
        };
        self.selectors.push(Sel {
            arg,
            kind,
            local,
            exact_local,
        });
        Ok(self.selectors.len() - 1)
    }

    /// Expands elements into (keys by selector, pattern) cases.
    fn expand(&mut self, elements: &[Element], pound: Option<&str>) -> Result<Vec<Case>> {
        let mut cases: Vec<Case> = vec![(Vec::new(), Vec::new())];
        for e in elements {
            match e {
                Element::Plural {
                    name,
                    ordinal,
                    offset,
                    options,
                } => {
                    let i = self.selector(
                        name,
                        SelKind::Plural {
                            ordinal: *ordinal,
                            offset: *offset,
                        },
                    )?;
                    let pound_local = self.selectors[i].local.clone();
                    let mut branches = Vec::new();
                    for (selector, children) in options {
                        let key = match selector {
                            Selector::Exact(n) => Key::Literal(n.to_string()),
                            Selector::Category(c) if c == "other" => Key::CatchAll,
                            Selector::Category(c) => Key::Literal(c.clone()),
                        };
                        for (keys, pattern) in self.expand(children, Some(&pound_local))? {
                            let mut k = vec![(i, key.clone())];
                            k.extend(keys);
                            branches.push((k, pattern));
                        }
                    }
                    cases = Self::product(&cases, &branches)?;
                }
                Element::Select { name, options } => {
                    let i = self.selector(name, SelKind::Select)?;
                    let mut branches = Vec::new();
                    for (key, children) in options {
                        let key = if key == "other" {
                            Key::CatchAll
                        } else {
                            Key::Literal(key.clone())
                        };
                        // `#` doesn't reach into a select.
                        for (keys, pattern) in self.expand(children, None)? {
                            let mut k = vec![(i, key.clone())];
                            k.extend(keys);
                            branches.push((k, pattern));
                        }
                    }
                    cases = Self::product(&cases, &branches)?;
                }
                Element::Tag { name, children } => {
                    let name = arg_name(name)?;
                    let inner = self.expand(children, pound)?;
                    let open = PatternPart::Markup(Markup {
                        kind: MarkupKind::Open,
                        name: name.clone(),
                        options: Vec::new(),
                        attributes: Vec::new(),
                    });
                    let close = PatternPart::Markup(Markup {
                        kind: MarkupKind::Close,
                        name,
                        options: Vec::new(),
                        attributes: Vec::new(),
                    });
                    let wrapped: Vec<Case> = inner
                        .into_iter()
                        .map(|(k, mut p)| {
                            p.insert(0, open.clone());
                            p.push(close.clone());
                            (k, p)
                        })
                        .collect();
                    cases = Self::product(&cases, &wrapped)?;
                }
                other => {
                    let part = Self::part(other, pound)?;
                    for (_, p) in &mut cases {
                        push(p, part.clone());
                    }
                }
            }
        }
        Ok(cases)
    }

    fn product(left: &[Case], right: &[Case]) -> Result<Vec<Case>> {
        let mut out = Vec::new();
        for (lk, lp) in left {
            for (rk, rp) in right {
                // A selector already keyed on the left must agree on the right.
                let conflict = rk
                    .iter()
                    .any(|(i, k)| lk.iter().any(|(j, l)| i == j && l != k));
                if conflict {
                    continue;
                }
                let mut keys = lk.clone();
                for (i, k) in rk {
                    if !keys.iter().any(|(j, _)| j == i) {
                        keys.push((*i, k.clone()));
                    }
                }
                let mut p = lp.clone();
                for part in rp {
                    push(&mut p, part.clone());
                }
                out.push((keys, p));
                if out.len() > MAX_VARIANTS {
                    return Err(err(format!(
                        "the message expands to more than {MAX_VARIANTS} MF2 variants; split it"
                    )));
                }
            }
        }
        Ok(out)
    }

    fn part(e: &Element, pound: Option<&str>) -> Result<PatternPart> {
        Ok(match e {
            Element::Literal(t) => PatternPart::Text(t.clone()),
            Element::Pound => match pound {
                Some(local) => PatternPart::Expression(Expression {
                    operand: Some(Operand::Variable(local.to_owned())),
                    function: None,
                    attributes: Vec::new(),
                }),
                None => PatternPart::Text("#".into()),
            },
            Element::Argument(name) => PatternPart::Expression(Expression {
                operand: Some(Operand::Variable(arg_name(name)?)),
                function: None,
                attributes: Vec::new(),
            }),
            Element::Number { name, style } => {
                let name = arg_name(name)?;
                let (function, options) = match style {
                    None => ("number", Vec::new()),
                    Some(NumberStyle::Named(n)) => match n.as_str() {
                        "integer" => ("integer", Vec::new()),
                        "percent" => ("percent", Vec::new()),
                        "currency" => ("currency", Vec::new()),
                        _ => ("number", Vec::new()),
                    },
                    Some(NumberStyle::Skeleton(sk)) => {
                        if sk.scale.is_some() {
                            return Err(err(
                                "number skeletons with `scale/` have no MF2 equivalent",
                            ));
                        }
                        number_options(&sk.options)
                    }
                };
                PatternPart::Expression(call(&name, function, options))
            }
            Element::Date { name, time, style } => {
                let name = arg_name(name)?;
                let options = match style {
                    None => named_date(if *time { "medium" } else { "" }, *time),
                    Some(DateStyle::Named(n)) => named_date(n, *time),
                    Some(DateStyle::Skeleton(o)) => date_options(o),
                };
                PatternPart::Expression(call(&name, "datetime", options))
            }
            Element::Plural { .. } | Element::Select { .. } | Element::Tag { .. } => {
                unreachable!("handled by expand")
            }
        })
    }
}

/// Appends a part, merging adjacent text.
fn push(p: &mut Pattern, part: PatternPart) {
    if let (Some(PatternPart::Text(a)), PatternPart::Text(b)) = (p.last_mut(), &part) {
        a.push_str(b);
        return;
    }
    p.push(part);
}

fn collect_names(elements: &[Element], out: &mut Vec<String>) {
    for e in elements {
        match e {
            Element::Argument(n)
            | Element::Number { name: n, .. }
            | Element::Date { name: n, .. } => {
                out.push(parse::nfc(n).into_owned());
            }
            Element::Plural { name, options, .. } => {
                out.push(parse::nfc(name).into_owned());
                for (_, c) in options {
                    collect_names(c, out);
                }
            }
            Element::Select { name, options } => {
                out.push(parse::nfc(name).into_owned());
                for (_, c) in options {
                    collect_names(c, out);
                }
            }
            Element::Tag { children, .. } => collect_names(children, out),
            Element::Literal(_) | Element::Pound => {}
        }
    }
}

/// Converts an MF1 message (with intl-messageformat's syntax, tags included) to MF2.
#[allow(clippy::too_many_lines)] // Declarations, then the key table: one pass, kept together.
pub fn convert(source: &str) -> Result<Message> {
    if source.len() > crate::MAX_MESSAGE_LEN {
        return Err(err(format!(
            "the message is longer than {} bytes",
            crate::MAX_MESSAGE_LEN
        )));
    }
    if source.contains('\0') {
        return Err(err("MF2 text can't contain a NUL character"));
    }
    let elements = torso_format::mf1::parse(source, false).map_err(|e| {
        let before: String = source.chars().take(e.offset).collect();
        IntlError::Syntax {
            message: format!("MF1 {}: {}", e.kind, e.hint),
            line: before.matches('\n').count() + 1,
            column: before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1,
        }
    })?;
    let mut names = Vec::new();
    collect_names(&elements, &mut names);
    let mut c = Converter {
        selectors: Vec::new(),
        names,
    };
    let cases = c.expand(&elements, None)?;
    let model = if c.selectors.is_empty() {
        crate::syntax::ast::Message {
            declarations: Vec::new(),
            body: Body::Pattern(cases.into_iter().next().map(|(_, p)| p).unwrap_or_default()),
        }
    } else {
        let mut declarations = Vec::new();
        let mut selectors = Vec::new();
        for s in &c.selectors {
            match s.kind {
                SelKind::Select => {
                    declarations.push(Declaration::Local {
                        name: s.local.clone(),
                        value: call(&s.arg, "string", Vec::new()),
                    });
                    selectors.push(s.local.clone());
                }
                SelKind::Plural { ordinal, offset } => {
                    let select = if ordinal {
                        vec![lit("select", "ordinal")]
                    } else {
                        Vec::new()
                    };
                    if let Some(exact) = &s.exact_local {
                        declarations.push(Declaration::Local {
                            name: exact.clone(),
                            value: call(&s.arg, "number", vec![lit("select", "exact")]),
                        });
                        declarations.push(Declaration::Local {
                            name: s.local.clone(),
                            value: Expression {
                                operand: Some(Operand::Variable(s.arg.clone())),
                                function: Some(FunctionRef {
                                    name: "offset".into(),
                                    options: vec![lit("subtract", offset.to_string())],
                                }),
                                attributes: Vec::new(),
                            },
                        });
                        if ordinal {
                            return Err(err(
                                "`selectordinal` with `offset:` has no MF2 equivalent",
                            ));
                        }
                        selectors.push(exact.clone());
                        selectors.push(s.local.clone());
                    } else {
                        declarations.push(Declaration::Local {
                            name: s.local.clone(),
                            value: call(&s.arg, "number", select),
                        });
                        selectors.push(s.local.clone());
                    }
                }
            }
        }
        // Map each case's keys onto the selector columns; a plural with an offset has two
        // columns: `=N` goes in the exact one, categories in the offset one.
        let mut variants: Vec<Variant> = Vec::new();
        for (keys, value) in cases {
            let mut row = Vec::with_capacity(selectors.len());
            for (i, s) in c.selectors.iter().enumerate() {
                let key = keys
                    .iter()
                    .find(|(j, _)| *j == i)
                    .map_or(Key::CatchAll, |(_, k)| k.clone());
                if s.exact_local.is_some() {
                    let exact = matches!(&key, Key::Literal(l) if l.parse::<i64>().is_ok());
                    if exact {
                        row.push(key);
                        row.push(Key::CatchAll);
                    } else {
                        row.push(Key::CatchAll);
                        row.push(key);
                    }
                } else {
                    row.push(key);
                }
            }
            if !variants.iter().any(|v| v.keys == row) {
                variants.push(Variant { keys: row, value });
            }
        }
        // MF1 requires `other`, so a catch-all row always exists; keep it last for readers.
        if let Some(i) = variants
            .iter()
            .position(|v| v.keys.iter().all(|k| *k == Key::CatchAll))
        {
            let all = variants.remove(i);
            variants.push(all);
        }
        crate::syntax::ast::Message {
            declarations,
            body: Body::Matcher {
                selectors,
                variants,
            },
        }
    };
    let message = Message::from_model(model)?;
    // The text around a selector is repeated in every variant, so a message can outgrow the limit.
    if message.to_source().len() > crate::MAX_MESSAGE_LEN {
        return Err(err(format!(
            "converted to MF2, the message is longer than {} bytes",
            crate::MAX_MESSAGE_LEN
        )));
    }
    Ok(message)
}
