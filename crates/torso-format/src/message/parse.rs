//! A recursive-descent parser for ICU `MessageFormat` 1 as `intl-messageformat` reads it: the same
//! grammar, apostrophe rules, error kinds and tag handling as `@formatjs/icu-messageformat-parser`
//! (with `requiresOtherClause`), so a message that parses there parses here and means the same.
//! Nesting is bounded, so hostile input is an error, never a stack overflow.

use super::skeleton::{self, NumberSkeleton};
use crate::DateTimeFormatOptions;

/// How deep plural/select options and tags may nest.
pub const MAX_DEPTH: usize = 64;

#[derive(Debug)]
pub enum Element {
    Literal(String),
    /// `#` inside a plural: the plural's value minus its offset.
    Pound,
    /// `{name}`.
    Argument(String),
    Number {
        name: String,
        style: Option<NumberStyle>,
    },
    Date {
        name: String,
        time: bool,
        style: Option<DateStyle>,
    },
    Plural {
        name: String,
        ordinal: bool,
        offset: i64,
        options: Vec<(Selector, Vec<Element>)>,
    },
    Select {
        name: String,
        options: Vec<(String, Vec<Element>)>,
    },
    Tag {
        name: String,
        children: Vec<Element>,
    },
}

#[derive(Debug)]
pub enum NumberStyle {
    /// `integer`, `percent`, `currency` or any other word (which formats as the default).
    Named(String),
    Skeleton(Box<NumberSkeleton>),
}

#[derive(Debug)]
pub enum DateStyle {
    /// `short`, `medium`, `long`, `full` or any other word (the default).
    Named(String),
    Skeleton(Box<DateTimeFormatOptions>),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Selector {
    /// `=3`.
    Exact(i64),
    /// `one`, `few`, `other`, …
    Category(String),
}

/// A syntax error: the formatjs error kind, a hint, and where (in characters).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxError {
    pub kind: &'static str,
    pub hint: String,
    pub offset: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Parent {
    None,
    Plural,
    Select,
}

type Parsed<T> = Result<T, SyntaxError>;

pub fn parse(message: &str, ignore_tag: bool) -> Parsed<Vec<Element>> {
    let mut p = Parser {
        chars: message.chars().collect(),
        pos: 0,
        ignore_tag,
    };
    p.message(0, Parent::None, false)
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    ignore_tag: bool,
}

/// ICU's `Pattern_White_Space`, which separates the parts of an argument.
fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r' | ' ' | '\u{85}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}'
    )
}

/// Unicode `White_Space`, which can't appear in an argument name.
fn is_white_space(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r'
            | ' '
            | '\u{85}'
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

/// Unicode `Pattern_Syntax` (a stable, closed set), which can't appear in an argument name.
fn is_pattern_syntax(c: char) -> bool {
    matches!(
        c,
        '!'..='/'
            | ':'..='@'
            | '['..='^'
            | '`'
            | '{'..='~'
            | '\u{a1}'..='\u{a7}'
            | '\u{a9}'
            | '\u{ab}'
            | '\u{ac}'
            | '\u{ae}'
            | '\u{b0}'
            | '\u{b1}'
            | '\u{b6}'
            | '\u{bb}'
            | '\u{bf}'
            | '\u{d7}'
            | '\u{f7}'
            | '\u{2010}'..='\u{2027}'
            | '\u{2030}'..='\u{203e}'
            | '\u{2041}'..='\u{2053}'
            | '\u{2055}'..='\u{205e}'
            | '\u{2190}'..='\u{245f}'
            | '\u{2500}'..='\u{2775}'
            | '\u{2794}'..='\u{2bff}'
            | '\u{2e00}'..='\u{2e7f}'
            | '\u{3001}'..='\u{3003}'
            | '\u{3008}'..='\u{3020}'
            | '\u{3030}'
            | '\u{fd3e}'
            | '\u{fd3f}'
            | '\u{fe45}'
            | '\u{fe46}'
    )
}

/// Characters after the first in a tag name (HTML's `PENChars`, plus ASCII uppercase).
fn is_tag_name_char(c: char) -> bool {
    matches!(c,
        '-' | '.' | '0'..='9' | '_' | 'a'..='z' | 'A'..='Z' | '\u{b7}'
        | '\u{c0}'..='\u{d6}' | '\u{d8}'..='\u{f6}' | '\u{f8}'..='\u{37d}'
        | '\u{37f}'..='\u{1fff}' | '\u{200c}'..='\u{200d}' | '\u{203f}'..='\u{2040}'
        | '\u{2070}'..='\u{218f}' | '\u{2c00}'..='\u{2fef}' | '\u{3001}'..='\u{d7ff}'
        | '\u{f900}'..='\u{fdcf}' | '\u{fdf0}'..='\u{fffd}' | '\u{10000}'..='\u{effff}')
}

impl Parser {
    #[allow(clippy::unused_self)] // Reads as `self.error(…)` at every call site.
    fn error<T>(&self, kind: &'static str, hint: impl Into<String>, offset: usize) -> Parsed<T> {
        Err(SyntaxError {
            kind,
            hint: hint.into(),
            offset,
        })
    }

    fn eof(&self) -> bool {
        self.pos >= self.chars.len()
    }

    fn char(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos + 1).copied()
    }

    fn bump(&mut self) {
        if !self.eof() {
            self.pos += 1;
        }
    }

    fn bump_if(&mut self, prefix: &str) -> bool {
        let n = prefix.chars().count();
        if self.pos + n <= self.chars.len()
            && self.chars[self.pos..self.pos + n]
                .iter()
                .copied()
                .eq(prefix.chars())
        {
            self.pos += n;
            true
        } else {
            false
        }
    }

    fn skip_space(&mut self) {
        while self.char().is_some_and(is_space) {
            self.pos += 1;
        }
    }

    fn slice(&self, from: usize, to: usize) -> String {
        self.chars[from..to].iter().collect()
    }

    fn identifier(&mut self) -> String {
        let start = self.pos;
        while self
            .char()
            .is_some_and(|c| !is_white_space(c) && !is_pattern_syntax(c))
        {
            self.pos += 1;
        }
        self.slice(start, self.pos)
    }

    fn in_plural(parent: Parent) -> bool {
        parent == Parent::Plural
    }

    fn message(&mut self, depth: usize, parent: Parent, in_tag: bool) -> Parsed<Vec<Element>> {
        if depth > MAX_DEPTH {
            return self.error(
                "MAX_DEPTH_EXCEEDED",
                format!("arguments and tags nest more than {MAX_DEPTH} deep"),
                self.pos,
            );
        }
        let mut out = Vec::new();
        while let Some(c) = self.char() {
            match c {
                '{' => out.push(self.argument(depth, in_tag)?),
                '}' if depth > 0 => break,
                '#' if Self::in_plural(parent) => {
                    self.bump();
                    out.push(Element::Pound);
                }
                '<' if !self.ignore_tag && self.peek() == Some('/') => {
                    if in_tag {
                        break;
                    }
                    return self.error(
                        "UNMATCHED_CLOSING_TAG",
                        "closing tag without an opening tag",
                        self.pos,
                    );
                }
                '<' if !self.ignore_tag && self.peek().is_some_and(|c| c.is_ascii_alphabetic()) => {
                    out.push(self.tag(depth, parent)?);
                }
                _ => {
                    let text = self.literal(depth, parent);
                    match out.last_mut() {
                        Some(Element::Literal(prev)) => prev.push_str(&text),
                        _ => out.push(Element::Literal(text)),
                    }
                }
            }
        }
        Ok(out)
    }

    fn tag(&mut self, depth: usize, parent: Parent) -> Parsed<Element> {
        let start = self.pos;
        self.bump();
        let name = self.tag_name();
        self.skip_space();
        if self.bump_if("/>") {
            // Self-closing tags stay as text, as in intl-messageformat.
            return Ok(Element::Literal(format!("<{name}/>")));
        }
        if !self.bump_if(">") {
            return self.error(
                "INVALID_TAG",
                format!("`<{name}` isn't closed by `>`"),
                start,
            );
        }
        let children = self.message(depth + 1, parent, true)?;
        let end = self.pos;
        if !self.bump_if("</") {
            return self.error(
                "UNCLOSED_TAG",
                format!("`<{name}>` has no `</{name}>`"),
                start,
            );
        }
        if !self.char().is_some_and(|c| c.is_ascii_alphabetic()) {
            return self.error("INVALID_TAG", "expected a tag name after `</`", end);
        }
        let close_start = self.pos;
        let close = self.tag_name();
        if close != name {
            return self.error(
                "UNMATCHED_CLOSING_TAG",
                format!("`</{close}>` closes `<{name}>`"),
                close_start,
            );
        }
        self.skip_space();
        if !self.bump_if(">") {
            return self.error(
                "INVALID_TAG",
                format!("`</{name}` isn't closed by `>`"),
                end,
            );
        }
        Ok(Element::Tag { name, children })
    }

    /// The caller has checked the first character is an ASCII letter.
    fn tag_name(&mut self) -> String {
        let start = self.pos;
        self.bump();
        while self.char().is_some_and(is_tag_name_char) {
            self.pos += 1;
        }
        self.slice(start, self.pos)
    }

    fn literal(&mut self, depth: usize, parent: Parent) -> String {
        let mut value = String::new();
        loop {
            if let Some(quoted) = self.quote(parent) {
                value.push_str(&quoted);
                continue;
            }
            let Some(c) = self.char() else { break };
            let stop = c == '{'
                || (c == '#' && Self::in_plural(parent))
                || (c == '}' && depth > 0)
                || (c == '<'
                    && !self.ignore_tag
                    && self
                        .peek()
                        .is_some_and(|n| n.is_ascii_alphabetic() || n == '/'));
            if stop {
                break;
            }
            value.push(c);
            self.bump();
        }
        value
    }

    /// An apostrophe quotes only before a character that needs it (`{`, `}`, `<`, `>`, and `#` in
    /// a plural); `''` is always one apostrophe. An unterminated quote runs to the end.
    fn quote(&mut self, parent: Parent) -> Option<String> {
        if self.char() != Some('\'') {
            return None;
        }
        match self.peek()? {
            '\'' => {
                self.pos += 2;
                return Some("'".to_owned());
            }
            '{' | '<' | '>' | '}' => {}
            '#' if Self::in_plural(parent) => {}
            _ => return None,
        }
        self.bump();
        let mut out = String::new();
        out.extend(self.char());
        self.bump();
        while let Some(c) = self.char() {
            if c == '\'' {
                if self.peek() == Some('\'') {
                    out.push('\'');
                    self.bump();
                } else {
                    self.bump();
                    break;
                }
            } else {
                out.push(c);
            }
            self.bump();
        }
        Some(out)
    }

    fn argument(&mut self, depth: usize, in_tag: bool) -> Parsed<Element> {
        let open = self.pos;
        self.bump();
        self.skip_space();
        let unclosed = |p: &Self| {
            p.error(
                "EXPECT_ARGUMENT_CLOSING_BRACE",
                "argument isn't closed by `}`",
                open,
            )
        };
        match self.char() {
            None => return unclosed(self),
            Some('}') => {
                self.bump();
                return self.error("EMPTY_ARGUMENT", "`{}` names no argument", open);
            }
            Some(_) => {}
        }
        let name = self.identifier();
        if name.is_empty() {
            return self.error(
                "MALFORMED_ARGUMENT",
                "an argument name can't contain spaces or syntax characters",
                open,
            );
        }
        self.skip_space();
        match self.char() {
            None => unclosed(self),
            Some('}') => {
                self.bump();
                Ok(Element::Argument(name))
            }
            Some(',') => {
                self.bump();
                self.skip_space();
                if self.eof() {
                    return unclosed(self);
                }
                self.argument_options(depth, in_tag, name, open)
            }
            Some(_) => self.error(
                "MALFORMED_ARGUMENT",
                "an argument name can't contain spaces or syntax characters",
                open,
            ),
        }
    }

    fn close_argument(&mut self, open: usize) -> Parsed<()> {
        if self.char() == Some('}') {
            self.bump();
            Ok(())
        } else {
            self.error(
                "EXPECT_ARGUMENT_CLOSING_BRACE",
                "argument isn't closed by `}`",
                open,
            )
        }
    }

    fn argument_options(
        &mut self,
        depth: usize,
        in_tag: bool,
        name: String,
        open: usize,
    ) -> Parsed<Element> {
        let type_start = self.pos;
        let kind = self.identifier();
        match kind.as_str() {
            "" => self.error(
                "EXPECT_ARGUMENT_TYPE",
                "expected an argument type (number, date, time, plural, selectordinal, select)",
                type_start,
            ),
            "number" | "date" | "time" => {
                self.skip_space();
                let mut style = None;
                if self.bump_if(",") {
                    self.skip_space();
                    let style_start = self.pos;
                    let text = self.simple_style()?;
                    let text = text.trim_end_matches(is_white_space);
                    if text.is_empty() {
                        return self.error("EXPECT_ARGUMENT_STYLE", "expected a style", self.pos);
                    }
                    style = Some((text.to_owned(), style_start));
                }
                self.close_argument(open)?;
                self.simple_argument(&kind, name, style, open)
            }
            "plural" | "selectordinal" | "select" => {
                let after_type = self.pos;
                self.skip_space();
                if !self.bump_if(",") {
                    return self.error(
                        "EXPECT_SELECT_ARGUMENT_OPTIONS",
                        format!("expected `,` and options after `{kind}`"),
                        after_type,
                    );
                }
                self.skip_space();
                let mut first = (self.identifier(), self.pos);
                let mut offset = 0;
                if kind != "select" && first.0 == "offset" {
                    if !self.bump_if(":") {
                        return self.error(
                            "EXPECT_PLURAL_ARGUMENT_OFFSET_VALUE",
                            "expected `:` after `offset`",
                            self.pos,
                        );
                    }
                    self.skip_space();
                    offset = self.integer(
                        "EXPECT_PLURAL_ARGUMENT_OFFSET_VALUE",
                        "INVALID_PLURAL_ARGUMENT_OFFSET_VALUE",
                    )?;
                    self.skip_space();
                    first = (self.identifier(), self.pos);
                }
                let plural = kind != "select";
                let parent = if plural {
                    Parent::Plural
                } else {
                    Parent::Select
                };
                let options = self.options(depth, parent, in_tag, first)?;
                self.close_argument(open)?;
                if plural {
                    let options = options
                        .into_iter()
                        .map(|(selector, nodes)| {
                            let selector = match selector.strip_prefix('=') {
                                Some(n) => {
                                    Selector::Exact(n.trim_start_matches('+').parse().unwrap_or(0))
                                }
                                None => Selector::Category(selector),
                            };
                            (selector, nodes)
                        })
                        .collect();
                    Ok(Element::Plural {
                        name,
                        ordinal: kind == "selectordinal",
                        offset,
                        options,
                    })
                } else {
                    Ok(Element::Select { name, options })
                }
            }
            _ => self.error(
                "INVALID_ARGUMENT_TYPE",
                format!("unknown argument type `{kind}`"),
                type_start,
            ),
        }
    }

    fn simple_argument(
        &self,
        kind: &str,
        name: String,
        style: Option<(String, usize)>,
        open: usize,
    ) -> Parsed<Element> {
        let Some((text, at)) = style else {
            return Ok(if kind == "number" {
                Element::Number { name, style: None }
            } else {
                Element::Date {
                    name,
                    time: kind == "time",
                    style: None,
                }
            });
        };
        let Some(sk) = text.strip_prefix("::") else {
            return Ok(if kind == "number" {
                Element::Number {
                    name,
                    style: Some(NumberStyle::Named(text)),
                }
            } else {
                Element::Date {
                    name,
                    time: kind == "time",
                    style: Some(DateStyle::Named(text)),
                }
            });
        };
        let sk = sk.trim_start_matches(is_white_space);
        if kind == "number" {
            let parsed = skeleton::number(sk)
                .or_else(|hint| self.error("INVALID_NUMBER_SKELETON", hint, at))?;
            Ok(Element::Number {
                name,
                style: Some(NumberStyle::Skeleton(Box::new(parsed))),
            })
        } else {
            if sk.is_empty() {
                return self.error(
                    "EXPECT_DATE_TIME_SKELETON",
                    "expected a date skeleton",
                    open,
                );
            }
            let parsed = skeleton::date(sk)
                .or_else(|hint| self.error("INVALID_DATE_TIME_SKELETON", hint, at))?;
            Ok(Element::Date {
                name,
                time: kind == "time",
                style: Some(DateStyle::Skeleton(Box::new(parsed))),
            })
        }
    }

    /// An argument's style text, up to the `}` that closes the argument (quotes and balanced
    /// braces may appear inside).
    fn simple_style(&mut self) -> Parsed<String> {
        let start = self.pos;
        let mut nested = 0usize;
        while let Some(c) = self.char() {
            match c {
                '\'' => {
                    self.bump();
                    let quote = self.pos;
                    match self.chars[self.pos..].iter().position(|c| *c == '\'') {
                        Some(i) => self.pos += i + 1,
                        None => {
                            return self.error(
                                "UNCLOSED_QUOTE_IN_ARGUMENT_STYLE",
                                "quote in a style isn't closed",
                                quote,
                            );
                        }
                    }
                }
                '{' => {
                    nested += 1;
                    self.bump();
                }
                '}' if nested == 0 => break,
                '}' => {
                    nested -= 1;
                    self.bump();
                }
                _ => self.bump(),
            }
        }
        Ok(self.slice(start, self.pos))
    }

    fn options(
        &mut self,
        depth: usize,
        parent: Parent,
        in_tag: bool,
        first: (String, usize),
    ) -> Parsed<Vec<(String, Vec<Element>)>> {
        let plural = parent == Parent::Plural;
        let mut options: Vec<(String, Vec<Element>)> = Vec::new();
        let at = first.1 - first.0.chars().count();
        let (mut selector, mut at) = (first.0, at);
        loop {
            if selector.is_empty() {
                let start = self.pos;
                if plural && self.bump_if("=") {
                    self.integer(
                        "EXPECT_PLURAL_ARGUMENT_SELECTOR",
                        "INVALID_PLURAL_ARGUMENT_SELECTOR",
                    )?;
                    selector = self.slice(start, self.pos);
                    at = start;
                } else {
                    break;
                }
            }
            if options.iter().any(|(s, _)| *s == selector) {
                return if plural {
                    self.error(
                        "DUPLICATE_PLURAL_ARGUMENT_SELECTOR",
                        format!("`{selector}` appears twice"),
                        at,
                    )
                } else {
                    self.error(
                        "DUPLICATE_SELECT_ARGUMENT_SELECTOR",
                        format!("`{selector}` appears twice"),
                        at,
                    )
                };
            }
            self.skip_space();
            let open = self.pos;
            if !self.bump_if("{") {
                let hint = format!("expected `{{` after `{selector}`");
                return if plural {
                    self.error("EXPECT_PLURAL_ARGUMENT_SELECTOR_FRAGMENT", hint, open)
                } else {
                    self.error("EXPECT_SELECT_ARGUMENT_SELECTOR_FRAGMENT", hint, open)
                };
            }
            let nodes = self.message(depth + 1, parent, in_tag)?;
            self.close_argument(open)?;
            options.push((selector, nodes));
            self.skip_space();
            at = self.pos;
            selector = self.identifier();
        }
        if options.is_empty() {
            return if plural {
                self.error(
                    "EXPECT_PLURAL_ARGUMENT_SELECTOR",
                    "expected plural options such as `one {…} other {…}`",
                    self.pos,
                )
            } else {
                self.error(
                    "EXPECT_SELECT_ARGUMENT_SELECTOR",
                    "expected select options such as `male {…} other {…}`",
                    self.pos,
                )
            };
        }
        if !options.iter().any(|(s, _)| s == "other") {
            return self.error(
                "MISSING_OTHER_CLAUSE",
                "plural and select arguments need an `other {…}` option",
                self.pos,
            );
        }
        Ok(options)
    }

    /// An optionally signed decimal integer within ±(2^53 − 1).
    fn integer(&mut self, expect: &'static str, invalid: &'static str) -> Parsed<i64> {
        let start = self.pos;
        let negative = if self.bump_if("-") {
            true
        } else {
            self.bump_if("+");
            false
        };
        let digits_start = self.pos;
        while self.char().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.pos == digits_start {
            return self.error(expect, "expected an integer", start);
        }
        let digits = self.slice(digits_start, self.pos);
        let value: i64 = digits
            .parse()
            .ok()
            .filter(|v| *v < (1i64 << 53))
            .map_or_else(|| self.error(invalid, "integer is too large", start), Ok)?;
        Ok(if negative { -value } else { value })
    }
}
