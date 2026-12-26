//! The `MessageFormat` 2 data model, as the spec's `data-model/message.json` describes it.
//!
//! Names are stored NFC-normalised, with any bidi marks around them removed, so equal names
//! compare equal as plain strings. Literal values are stored as written (after unescaping);
//! keys are normalised when they're compared.

/// A whole message: its declarations, then a pattern or a matcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// `.input` and `.local`, in order.
    pub declarations: Vec<Declaration>,
    /// The pattern or matcher.
    pub body: Body,
}

/// `.input {$x …}` or `.local $x = {…}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Declaration {
    /// `.input {$name …}`: the expression's operand is always the variable `name`.
    Input { name: String, value: Expression },
    /// `.local $name = {…}`.
    Local { name: String, value: Expression },
}

impl Declaration {
    /// The variable it declares.
    pub fn name(&self) -> &str {
        match self {
            Self::Input { name, .. } | Self::Local { name, .. } => name,
        }
    }

    /// The expression it binds.
    pub fn value(&self) -> &Expression {
        match self {
            Self::Input { value, .. } | Self::Local { value, .. } => value,
        }
    }
}

/// A message's body: one pattern, or a matcher choosing between several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// A simple message or a quoted pattern.
    Pattern(Pattern),
    /// `.match $a $b` and its variants.
    Matcher {
        selectors: Vec<String>,
        variants: Vec<Variant>,
    },
}

/// One case of a matcher: a key per selector, and its pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    /// One key per selector.
    pub keys: Vec<Key>,
    /// The pattern used when the keys match.
    pub value: Pattern,
}

/// A variant key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    Literal(String),
    /// `*`.
    CatchAll,
}

/// Text and placeholders, in order.
pub type Pattern = Vec<PatternPart>;

/// One piece of a pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatternPart {
    Text(String),
    Expression(Expression),
    Markup(Markup),
}

/// `{operand :function options @attributes}`: at least one of operand and function is present.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expression {
    /// A literal or a variable.
    pub operand: Option<Operand>,
    /// `:name option=value …`.
    pub function: Option<FunctionRef>,
    /// `@name=value`, which never affect formatting.
    pub attributes: Vec<Attribute>,
}

/// A literal (`|text|`, `42`) or a variable (`$name`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operand {
    Literal(String),
    Variable(String),
}

/// A function annotation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionRef {
    /// `number`, or `ns:name` with a namespace.
    pub name: String,
    /// Its options, in source order.
    pub options: Vec<Opt>,
}

/// `name=value`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opt {
    /// The option's identifier.
    pub name: String,
    /// A literal or a variable.
    pub value: Operand,
}

/// Open (`{#b}`), standalone (`{#br/}`) or close (`{/b}`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkupKind {
    Open,
    Standalone,
    Close,
}

impl MarkupKind {
    /// `open`, `standalone` or `close`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Standalone => "standalone",
            Self::Close => "close",
        }
    }
}

/// `{#b}`, `{#img/}` or `{/b}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Markup {
    /// Which kind of tag.
    pub kind: MarkupKind,
    /// The tag name.
    pub name: String,
    /// Its options.
    pub options: Vec<Opt>,
    /// Its attributes.
    pub attributes: Vec<Attribute>,
}

/// `@name` or `@name=literal`. Attributes never affect formatting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    /// The attribute's identifier.
    pub name: String,
    /// Its literal value, if any.
    pub value: Option<String>,
}

impl Message {
    /// Every variable the message reads from its arguments (not its `.local`s), in first-use
    /// order: what a caller has to pass.
    pub fn arguments(&self) -> Vec<String> {
        let mut locals = Vec::new();
        let mut out: Vec<String> = Vec::new();
        let seen = |name: &str, locals: &[String], out: &mut Vec<String>| {
            if !locals.iter().any(|l| l == name) && !out.iter().any(|o| o == name) {
                out.push(name.to_owned());
            }
        };
        for d in &self.declarations {
            for v in d.value().variables() {
                seen(v, &locals, &mut out);
            }
            if let Declaration::Local { name, .. } = d {
                locals.push(name.clone());
            }
        }
        let pattern = |p: &Pattern, out: &mut Vec<String>| {
            for part in p {
                match part {
                    PatternPart::Text(_) => {}
                    PatternPart::Expression(e) => {
                        for v in e.variables() {
                            seen(v, &locals, out);
                        }
                    }
                    PatternPart::Markup(m) => {
                        for o in &m.options {
                            if let Operand::Variable(v) = &o.value {
                                seen(v, &locals, out);
                            }
                        }
                    }
                }
            }
        };
        match &self.body {
            Body::Pattern(p) => pattern(p, &mut out),
            Body::Matcher {
                selectors,
                variants,
            } => {
                for s in selectors {
                    seen(s, &locals, &mut out);
                }
                for v in variants {
                    pattern(&v.value, &mut out);
                }
            }
        }
        out
    }
}

impl Expression {
    /// The variables this expression reads: its operand, then its option values.
    pub fn variables(&self) -> impl Iterator<Item = &str> {
        let operand = match &self.operand {
            Some(Operand::Variable(v)) => Some(v.as_str()),
            _ => None,
        };
        let options = self.function.iter().flat_map(|f| {
            f.options.iter().filter_map(|o| match &o.value {
                Operand::Variable(v) => Some(v.as_str()),
                Operand::Literal(_) => None,
            })
        });
        operand.into_iter().chain(options)
    }
}
