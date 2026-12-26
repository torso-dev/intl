//! Data model → MF2 source. The output parses back to an equal data model (a tested invariant),
//! and is the canonical spelling the CLI writes: simple messages stay simple when they can, and
//! complex ones put each declaration and variant on its own line.

use core::fmt::Write as _;

use super::ast::{
    Attribute, Body, Declaration, Expression, Key, Markup, MarkupKind, Message, Operand, Opt,
    Pattern, PatternPart,
};
use super::parse;

fn is_unquoted(s: &str) -> bool {
    !s.is_empty() && s.chars().all(parse::is_name_char)
}

fn literal(out: &mut String, s: &str) {
    if is_unquoted(s) {
        out.push_str(s);
        return;
    }
    out.push('|');
    for c in s.chars() {
        if matches!(c, '\\' | '|') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('|');
}

fn operand(out: &mut String, o: &Operand) {
    match o {
        Operand::Literal(l) => literal(out, l),
        Operand::Variable(v) => {
            out.push('$');
            out.push_str(v);
        }
    }
}

fn options(out: &mut String, options: &[Opt]) {
    for o in options {
        let _ = write!(out, " {}=", o.name);
        operand(out, &o.value);
    }
}

fn attributes(out: &mut String, attributes: &[Attribute]) {
    for a in attributes {
        let _ = write!(out, " @{}", a.name);
        if let Some(v) = &a.value {
            out.push('=');
            literal(out, v);
        }
    }
}

fn expression(out: &mut String, e: &Expression) {
    out.push('{');
    if let Some(o) = &e.operand {
        operand(out, o);
    }
    if let Some(f) = &e.function {
        if e.operand.is_some() {
            out.push(' ');
        }
        let _ = write!(out, ":{}", f.name);
        options(out, &f.options);
    }
    attributes(out, &e.attributes);
    out.push('}');
}

fn markup(out: &mut String, m: &Markup) {
    out.push('{');
    out.push(if m.kind == MarkupKind::Close {
        '/'
    } else {
        '#'
    });
    out.push_str(&m.name);
    options(out, &m.options);
    attributes(out, &m.attributes);
    if m.kind == MarkupKind::Standalone {
        out.push_str(" /");
    }
    out.push('}');
}

fn pattern(out: &mut String, p: &Pattern) {
    for part in p {
        match part {
            PatternPart::Text(t) => {
                for c in t.chars() {
                    if matches!(c, '\\' | '{' | '}') {
                        out.push('\\');
                    }
                    out.push(c);
                }
            }
            PatternPart::Expression(e) => expression(out, e),
            PatternPart::Markup(m) => markup(out, m),
        }
    }
}

/// Writes a message as MF2 source.
pub fn serialize(m: &Message) -> String {
    let mut out = String::new();
    if m.declarations.is_empty()
        && let Body::Pattern(p) = &m.body
    {
        pattern(&mut out, p);
        // A simple message can't start, after whitespace, with `.` or `{{`: that would read as
        // a complex message (and its leading whitespace would be dropped).
        let rest = out.trim_start_matches(|c| parse::is_ws(c) || parse::is_bidi(c));
        if !rest.starts_with('.') && !rest.starts_with("{{") {
            return out;
        }
        out.clear();
    }
    for d in &m.declarations {
        match d {
            Declaration::Input { value, .. } => {
                out.push_str(".input ");
                expression(&mut out, value);
            }
            Declaration::Local { name, value } => {
                let _ = write!(out, ".local ${name} = ");
                expression(&mut out, value);
            }
        }
        out.push('\n');
    }
    match &m.body {
        Body::Pattern(p) => {
            out.push_str("{{");
            pattern(&mut out, p);
            out.push_str("}}");
        }
        Body::Matcher {
            selectors,
            variants,
        } => {
            out.push_str(".match");
            for s in selectors {
                let _ = write!(out, " ${s}");
            }
            for v in variants {
                out.push('\n');
                for (i, k) in v.keys.iter().enumerate() {
                    if i > 0 {
                        out.push(' ');
                    }
                    match k {
                        Key::CatchAll => out.push('*'),
                        Key::Literal(l) => literal(&mut out, l),
                    }
                }
                out.push_str(" {{");
                pattern(&mut out, &v.value);
                out.push_str("}}");
            }
        }
    }
    out
}
