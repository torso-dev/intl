//! A recursive-descent parser for the `MessageFormat` 2 syntax (`message.abnf`), producing the
//! data model in [`super::ast`].
//!
//! The only recursion is markup-free and bounded: patterns don't nest in MF2 (a variant holds a
//! pattern, a pattern holds placeholders, and placeholders hold no patterns), so hostile input
//! can't overflow the stack. Input size is bounded by the caller ([`super::MAX_MESSAGE_LEN`]).

use std::borrow::Cow;

use super::ast::{
    Attribute, Body, Declaration, Expression, FunctionRef, Key, Markup, MarkupKind, Message,
    Operand, Opt, Pattern, PatternPart, Variant,
};

/// Why a message doesn't parse, and where (in characters from the start).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxError {
    /// Where, in characters from the start.
    pub offset: usize,
    /// What the parser expected there.
    pub expected: &'static str,
}

type Result<T> = core::result::Result<T, SyntaxError>;

/// NFC, without allocating for the (usual) already-normalised case.
#[cfg(feature = "nfc")]
pub(crate) fn nfc(s: &str) -> Cow<'_, str> {
    use unicode_normalization::{IsNormalized, UnicodeNormalization, is_nfc_quick};
    if is_nfc_quick(s.chars()) == IsNormalized::Yes {
        Cow::Borrowed(s)
    } else {
        Cow::Owned(s.nfc().collect())
    }
}

/// Without the `nfc` feature, names and keys are compared as written.
#[cfg(not(feature = "nfc"))]
pub(crate) fn nfc(s: &str) -> Cow<'_, str> {
    Cow::Borrowed(s)
}

pub(crate) fn is_bidi(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{2066}'..='\u{2069}'
    )
}

pub(crate) fn is_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n' | '\u{3000}')
}

fn is_name_start(c: char) -> bool {
    let u = c as u32;
    c.is_ascii_alphabetic()
        || c == '+'
        || c == '_'
        || matches!(u,
            0xA1..=0x61B
            | 0x61D..=0x167F
            | 0x1681..=0x1FFF
            | 0x200B..=0x200D
            | 0x2010..=0x2027
            | 0x2030..=0x205E
            | 0x2060..=0x2065
            | 0x206A..=0x2FFF
            | 0x3001..=0xD7FF
            | 0xE000..=0xFDCF
            | 0xFDF0..=0xFFFD)
        // Supplementary planes, minus each plane's last two code points (noncharacters).
        || (0x10000..=0x10_FFFF).contains(&u) && (u & 0xFFFE) != 0xFFFE
}

pub(crate) fn is_name_char(c: char) -> bool {
    is_name_start(c) || c.is_ascii_digit() || c == '-' || c == '.'
}

fn is_key_start(c: char) -> bool {
    c == '*' || c == '|' || is_name_char(c)
}

/// `text-char` (and `simple-start-char`, minus the extra exclusions checked by the caller).
fn is_text_char(c: char) -> bool {
    !matches!(c, '\0' | '\\' | '{' | '}')
}

fn is_quoted_char(c: char) -> bool {
    !matches!(c, '\0' | '\\' | '|')
}

struct Parser<'a> {
    src: &'a str,
    /// Byte position.
    pos: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn peek_at(&self, n: usize) -> Option<char> {
        self.src[self.pos..].chars().nth(n)
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn starts_with(&self, s: &str) -> bool {
        self.src[self.pos..].starts_with(s)
    }

    fn error<T>(&self, expected: &'static str) -> Result<T> {
        Err(SyntaxError {
            offset: self.src[..self.pos].chars().count(),
            expected,
        })
    }

    fn expect(&mut self, c: char, expected: &'static str) -> Result<()> {
        if self.peek() == Some(c) {
            self.pos += c.len_utf8();
            Ok(())
        } else {
            self.error(expected)
        }
    }

    /// `o = *(ws / bidi)`.
    fn o(&mut self) {
        while let Some(c) = self.peek() {
            if is_ws(c) || is_bidi(c) {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
    }

    /// `s = *bidi ws o`. Returns whether it matched; on no match the position is unchanged.
    fn s(&mut self) -> bool {
        let start = self.pos;
        while self.peek().is_some_and(is_bidi) {
            self.bump();
        }
        if self.peek().is_some_and(is_ws) {
            self.o();
            true
        } else {
            self.pos = start;
            false
        }
    }

    fn message(&mut self) -> Result<Message> {
        let start = self.pos;
        self.o();
        if self.peek() == Some('.') || self.starts_with("{{") {
            return self.complex();
        }
        // A simple message: the leading whitespace belongs to the pattern.
        self.pos = start;
        let pattern = self.pattern()?;
        if self.pos < self.src.len() {
            return self.error("text, `{` or the end of the message");
        }
        Ok(Message {
            declarations: Vec::new(),
            body: Body::Pattern(pattern),
        })
    }

    fn keyword(&mut self) -> Result<&'static str> {
        for k in [".input", ".local", ".match"] {
            if self.starts_with(k) {
                // A keyword is followed by something that can't continue a name: `.inputs` or
                // `.local$x` aren't keywords (the second needs whitespace anyway).
                self.pos += k.len();
                return Ok(k);
            }
        }
        self.error("`.input`, `.local`, `.match` or `{{`")
    }

    fn complex(&mut self) -> Result<Message> {
        let mut declarations = Vec::new();
        loop {
            self.o();
            if self.starts_with("{{") {
                let pattern = self.quoted_pattern()?;
                self.o();
                return self.finish(declarations, Body::Pattern(pattern));
            }
            if self.peek() != Some('.') {
                return self.error("a declaration, `.match` or `{{`");
            }
            match self.keyword()? {
                ".input" => {
                    self.o();
                    let start = self.pos;
                    let value = self.placeholder_expression()?;
                    let Some(Operand::Variable(name)) = value.operand.clone() else {
                        self.pos = start;
                        return self.error("a variable expression after `.input`");
                    };
                    declarations.push(Declaration::Input { name, value });
                }
                ".local" => {
                    if !self.s() {
                        return self.error("whitespace after `.local`");
                    }
                    let name = self.variable()?;
                    self.o();
                    self.expect('=', "`=`")?;
                    self.o();
                    let value = self.placeholder_expression()?;
                    declarations.push(Declaration::Local { name, value });
                }
                _ => {
                    let body = self.matcher()?;
                    self.o();
                    return self.finish(declarations, body);
                }
            }
        }
    }

    fn finish(&self, declarations: Vec<Declaration>, body: Body) -> Result<Message> {
        if self.pos < self.src.len() {
            return self.error("the end of the message");
        }
        Ok(Message { declarations, body })
    }

    fn matcher(&mut self) -> Result<Body> {
        let mut selectors = Vec::new();
        loop {
            let at = self.pos;
            if self.s() && self.peek() == Some('$') {
                selectors.push(self.variable()?);
            } else {
                self.pos = at;
                break;
            }
        }
        if selectors.is_empty() {
            return self.error("a selector variable after `.match`");
        }
        if !self.s() {
            return self.error("whitespace before the first variant");
        }
        let mut variants = vec![self.variant()?];
        loop {
            let at = self.pos;
            self.o();
            if self.peek().is_some_and(is_key_start) {
                variants.push(self.variant()?);
            } else {
                self.pos = at;
                break;
            }
        }
        Ok(Body::Matcher {
            selectors,
            variants,
        })
    }

    fn variant(&mut self) -> Result<Variant> {
        let mut keys = vec![self.key()?];
        loop {
            let at = self.pos;
            if self.s() && self.peek().is_some_and(is_key_start) {
                keys.push(self.key()?);
            } else {
                self.pos = at;
                break;
            }
        }
        self.o();
        let value = self.quoted_pattern()?;
        Ok(Variant { keys, value })
    }

    fn key(&mut self) -> Result<Key> {
        if self.peek() == Some('*') {
            self.bump();
            return Ok(Key::CatchAll);
        }
        Ok(Key::Literal(self.literal()?))
    }

    fn quoted_pattern(&mut self) -> Result<Pattern> {
        if !self.starts_with("{{") {
            return self.error("`{{`");
        }
        self.pos += 2;
        let pattern = self.pattern()?;
        if !self.starts_with("}}") {
            return self.error("`}}`");
        }
        self.pos += 2;
        Ok(pattern)
    }

    /// `*(text-char / escaped-char / placeholder)`, stopping at `}` or the end.
    fn pattern(&mut self) -> Result<Pattern> {
        let mut parts = Vec::new();
        let mut text = String::new();
        while let Some(c) = self.peek() {
            match c {
                '\\' => text.push(self.escape()?),
                '{' => {
                    if !text.is_empty() {
                        parts.push(PatternPart::Text(core::mem::take(&mut text)));
                    }
                    parts.push(self.placeholder()?);
                }
                '}' => break,
                c if is_text_char(c) => {
                    text.push(c);
                    self.bump();
                }
                _ => return self.error("text"),
            }
        }
        if !text.is_empty() {
            parts.push(PatternPart::Text(text));
        }
        Ok(parts)
    }

    fn escape(&mut self) -> Result<char> {
        self.bump();
        match self.peek() {
            Some(c @ ('\\' | '{' | '|' | '}')) => {
                self.bump();
                Ok(c)
            }
            _ => self.error("`\\\\`, `\\{`, `\\|` or `\\}` after a backslash"),
        }
    }

    /// An expression or markup, from its `{`.
    fn placeholder(&mut self) -> Result<PatternPart> {
        let start = self.pos;
        self.expect('{', "`{`")?;
        self.o();
        if matches!(self.peek(), Some('#' | '/')) {
            return Ok(PatternPart::Markup(self.markup()?));
        }
        self.pos = start;
        Ok(PatternPart::Expression(self.placeholder_expression()?))
    }

    fn markup(&mut self) -> Result<Markup> {
        let close = self.bump() == Some('/');
        let name = self.identifier()?;
        let options = self.options()?;
        let attributes = self.attributes()?;
        self.o();
        let kind = if close {
            MarkupKind::Close
        } else if self.peek() == Some('/') {
            self.bump();
            MarkupKind::Standalone
        } else {
            MarkupKind::Open
        };
        self.expect('}', "`}`")?;
        Ok(Markup {
            kind,
            name,
            options,
            attributes,
        })
    }

    /// `{` o (literal / variable) [s function] / function, attributes, o `}`.
    fn placeholder_expression(&mut self) -> Result<Expression> {
        self.expect('{', "`{`")?;
        self.o();
        let operand = match self.peek() {
            Some('$') => Some(Operand::Variable(self.variable()?)),
            Some(':') => None,
            Some(c) if c == '|' || is_name_char(c) => Some(Operand::Literal(self.literal()?)),
            _ => return self.error("a literal, a variable or a function"),
        };
        let function = if operand.is_none() {
            Some(self.function()?)
        } else {
            let at = self.pos;
            if self.s() && self.peek() == Some(':') {
                Some(self.function()?)
            } else {
                self.pos = at;
                None
            }
        };
        let attributes = self.attributes()?;
        self.o();
        self.expect('}', "`}`")?;
        Ok(Expression {
            operand,
            function,
            attributes,
        })
    }

    fn function(&mut self) -> Result<FunctionRef> {
        self.expect(':', "`:`")?;
        let name = self.identifier()?;
        let options = self.options()?;
        Ok(FunctionRef { name, options })
    }

    /// `*(s option)`.
    fn options(&mut self) -> Result<Vec<Opt>> {
        let mut options = Vec::new();
        loop {
            let at = self.pos;
            if self.s() && self.peek().is_some_and(|c| is_name_start(c) || is_bidi(c)) {
                let name = self.identifier()?;
                self.o();
                self.expect('=', "`=` after an option name")?;
                self.o();
                let value = if self.peek() == Some('$') {
                    Operand::Variable(self.variable()?)
                } else {
                    Operand::Literal(self.literal()?)
                };
                options.push(Opt { name, value });
            } else {
                self.pos = at;
                return Ok(options);
            }
        }
    }

    /// `*(s attribute)`.
    fn attributes(&mut self) -> Result<Vec<Attribute>> {
        let mut attributes = Vec::new();
        loop {
            let at = self.pos;
            if self.s() && self.peek() == Some('@') {
                self.bump();
                let name = self.identifier()?;
                let before_value = self.pos;
                self.o();
                let value = if self.peek() == Some('=') {
                    self.bump();
                    self.o();
                    Some(self.literal()?)
                } else {
                    self.pos = before_value;
                    None
                };
                attributes.push(Attribute { name, value });
            } else {
                self.pos = at;
                return Ok(attributes);
            }
        }
    }

    fn variable(&mut self) -> Result<String> {
        self.expect('$', "`$`")?;
        self.name()
    }

    /// `[namespace ":"] name`.
    fn identifier(&mut self) -> Result<String> {
        let first = self.name()?;
        if self.peek() == Some(':') {
            self.bump();
            let second = self.name()?;
            return Ok(format!("{first}:{second}"));
        }
        Ok(first)
    }

    /// `[bidi] name-start *name-char [bidi]`, normalised, without the marks.
    fn name(&mut self) -> Result<String> {
        if self.peek().is_some_and(is_bidi) {
            self.bump();
        }
        if !self.peek().is_some_and(is_name_start) {
            return self.error("a name");
        }
        let start = self.pos;
        while self.peek().is_some_and(is_name_char) {
            self.bump();
        }
        let name = nfc(&self.src[start..self.pos]).into_owned();
        // A few characters normalise to one that can't be in a name (U+037E to `;`).
        if !name.chars().all(is_name_char) {
            self.pos = start;
            return self.error("a name");
        }
        // One trailing mark, unless it's really the start of `s` (`$x\u{200F} :f` is still
        // fine: `s` allows marks before its whitespace, so consuming it here is equivalent).
        if self.peek().is_some_and(is_bidi) && !self.peek_at(1).is_some_and(is_name_char) {
            self.bump();
        }
        Ok(name)
    }

    fn literal(&mut self) -> Result<String> {
        if self.peek() == Some('|') {
            self.bump();
            let mut value = String::new();
            loop {
                match self.peek() {
                    Some('|') => {
                        self.bump();
                        return Ok(value);
                    }
                    Some('\\') => value.push(self.escape()?),
                    Some(c) if is_quoted_char(c) => {
                        value.push(c);
                        self.bump();
                    }
                    _ => return self.error("`|` to close the literal"),
                }
            }
        }
        let start = self.pos;
        while self.peek().is_some_and(is_name_char) {
            self.bump();
        }
        if start == self.pos {
            return self.error("a literal");
        }
        Ok(self.src[start..self.pos].to_owned())
    }
}

/// Parses MF2 syntax into the data model. Only syntax is checked here; [`super::validate`]
/// checks the data model rules.
pub fn parse(src: &str) -> core::result::Result<Message, SyntaxError> {
    let mut p = Parser { src, pos: 0 };
    p.message()
}
