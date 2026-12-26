//! `MessageFormat`: ICU `MessageFormat` 1 messages (`{count, plural, one {# item} other {# items}}`),
//! with the syntax and semantics of `intl-messageformat` (react-intl, formatjs).
//!
//! A message is parsed once, when it's constructed, by a hand-written parser (`message::parse`)
//! that behaves the same on every platform. The number, date and plural formatters its arguments
//! need are built then too, through the shared formatter cache, so `format` only looks values up
//! and lays them out.

pub(crate) mod decimal;
pub(crate) mod parse;
pub(crate) mod skeleton;

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use decimal::Dec;
use parse::{DateStyle, Element, NumberStyle, Selector};

use crate::cache;
use crate::error::{FormatError, Result, range, type_error};
use crate::locale as loc;
use crate::{
    DateTimeFormat, DateTimeFormatOptions, NumberFormat, NumberFormatOptions, NumberInput,
    PluralRules, PluralRulesOptions,
};

/// Options for `new MessageFormat(message, locales, options)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct MessageFormatOptions {
    /// Treat `<b>…</b>` as plain text instead of tags (default `false`).
    pub ignore_tag: Option<bool>,
    /// Named styles for `{n, number, name}`, as `intl-messageformat`'s `formats.number`. A style
    /// named like a built-in one (`integer`, `percent`, `currency`) is merged over it, option by
    /// option; a later entry with the same name wins.
    pub number_formats: Vec<MessageNumberStyle>,
    /// Named styles for `{d, date, name}` (`formats.date`), merged over `short` … `full` likewise.
    pub date_formats: Vec<MessageDateTimeStyle>,
    /// Named styles for `{d, time, name}` (`formats.time`), merged over `short` … `full` likewise.
    pub time_formats: Vec<MessageDateTimeStyle>,
}

/// A named `number` style: `{ name: "money", options: { style: "currency", currency: "EUR" } }`
/// makes `{n, number, money}` format as `new Intl.NumberFormat(locales, options)` would.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct MessageNumberStyle {
    pub name: String,
    pub options: NumberFormatOptions,
}

/// A named `date` or `time` style, formatting as `new Intl.DateTimeFormat(locales, options)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct MessageDateTimeStyle {
    pub name: String,
    pub options: DateTimeFormatOptions,
}

/// `{...base, ...top}` for an options bag: every option `top` sets replaces `base`'s.
trait Overlay: Sized {
    fn overlay(self, top: &Self) -> Self;
}

macro_rules! overlay {
    ($ty:ident { $($field:ident),* $(,)? }) => {
        impl Overlay for $ty {
            fn overlay(mut self, top: &Self) -> Self {
                // Exhaustive, so an option added to the bag can't be forgotten here.
                let $ty { $($field),* } = top;
                $(if $field.is_some() {
                    self.$field.clone_from($field);
                })*
                self
            }
        }
    };
}

overlay!(NumberFormatOptions {
    numbering_system,
    style,
    currency,
    currency_display,
    currency_sign,
    unit,
    unit_display,
    notation,
    compact_display,
    use_grouping,
    sign_display,
    minimum_integer_digits,
    minimum_fraction_digits,
    maximum_fraction_digits,
    minimum_significant_digits,
    maximum_significant_digits,
    rounding_mode,
    rounding_priority,
    rounding_increment,
    trailing_zero_display,
});

overlay!(DateTimeFormatOptions {
    calendar,
    numbering_system,
    time_zone,
    hour12,
    hour_cycle,
    date_style,
    time_style,
    weekday,
    era,
    year,
    month,
    day,
    day_period,
    hour,
    minute,
    second,
    fractional_second_digits,
    time_zone_name,
});

/// A named style: the built-in one, the custom one merged over it, or the custom one alone.
/// `None` when neither exists, which `intl-messageformat` formats with no options.
fn named<T: Overlay + Clone>(builtin: Option<T>, custom: Option<&T>) -> Option<T> {
    match (builtin, custom) {
        (Some(b), Some(c)) => Some(b.overlay(c)),
        (b, c) => b.or_else(|| c.cloned()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedMessageFormatOptions {
    pub locale: String,
}

/// A value for one of a message's arguments.
#[derive(Debug, Clone, PartialEq)]
pub enum MessageValue {
    /// A JavaScript number.
    Number(f64),
    /// A bigint or decimal string, kept exact (`"12345678901234567890"`, `"0.10"`).
    Decimal(String),
    /// A date, as epoch milliseconds.
    Date(f64),
    String(String),
}

/// A named argument value.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageArgument {
    pub name: String,
    pub value: MessageValue,
}

/// One piece of a formatted message.
///
/// `kind` is `literal` (message text), `argument` (a formatted value; `name` says which),
/// `openTag` or `closeTag` (a rich-text tag boundary, `name` being the tag and `value` the tag as
/// written, so joining every `value` gives `format`'s output).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessagePart {
    pub kind: String,
    pub value: String,
    pub name: Option<String>,
}

/// A parsed message with its formatters.
#[derive(Debug)]
pub struct MessageFormat {
    nodes: Vec<Node>,
    locales: Vec<String>,
    resolved: ResolvedMessageFormatOptions,
    /// `#`'s formatter, the default `NumberFormat`.
    pound: Option<Arc<NumberFormat>>,
    /// For dates in a `{name}` argument, built on first use.
    plain_date: OnceLock<Arc<DateTimeFormat>>,
}

#[derive(Debug)]
enum Node {
    Literal(String),
    Pound,
    Argument(String),
    Number {
        name: String,
        format: Arc<NumberFormat>,
        scale: Option<Dec>,
    },
    Date {
        name: String,
        format: Arc<DateTimeFormat>,
    },
    Plural {
        name: String,
        offset: i64,
        rules: Arc<PluralRules>,
        exact: Vec<(i64, Vec<Node>)>,
        categories: Vec<(String, Vec<Node>)>,
    },
    Select {
        name: String,
        options: Vec<(String, Vec<Node>)>,
    },
    Tag {
        name: String,
        children: Vec<Node>,
    },
}

fn syntax_error(message: &str, e: &parse::SyntaxError) -> FormatError {
    let before: String = message.chars().take(e.offset).collect();
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    FormatError::Syntax(format!(
        "{}: {} (at line {line}, column {column})",
        e.kind, e.hint
    ))
}

#[allow(clippy::unnecessary_wraps)] // Shorthand for the many `Some("…".into())` options.
fn s(v: &str) -> Option<String> {
    Some(v.to_owned())
}

/// intl-messageformat's built-in `number` styles.
fn number_style(name: &str) -> Option<NumberFormatOptions> {
    let mut o = NumberFormatOptions::default();
    match name {
        "integer" => o.maximum_fraction_digits = Some(0),
        "percent" => o.style = s("percent"),
        // As in intl-messageformat: a TypeError unless a currency is given, in a skeleton
        // (`::currency/EUR`) or a custom `currency` style.
        "currency" => o.style = s("currency"),
        _ => return None,
    }
    Some(o)
}

/// intl-messageformat's built-in `date` styles.
fn date_style(name: &str) -> Option<DateTimeFormatOptions> {
    let mut o = DateTimeFormatOptions::default();
    match name {
        "short" => {
            (o.month, o.day, o.year) = (s("numeric"), s("numeric"), s("2-digit"));
        }
        "medium" => (o.month, o.day, o.year) = (s("short"), s("numeric"), s("numeric")),
        "long" => (o.month, o.day, o.year) = (s("long"), s("numeric"), s("numeric")),
        "full" => {
            (o.weekday, o.month, o.day, o.year) =
                (s("long"), s("long"), s("numeric"), s("numeric"));
        }
        _ => return None,
    }
    Some(o)
}

/// intl-messageformat's built-in `time` styles; `{t, time}` is `medium`.
fn time_style(name: &str) -> Option<DateTimeFormatOptions> {
    let mut o = DateTimeFormatOptions {
        hour: s("numeric"),
        minute: s("numeric"),
        ..Default::default()
    };
    match name {
        "short" => {}
        "medium" => o.second = s("numeric"),
        "long" | "full" => {
            o.second = s("numeric");
            o.time_zone_name = s("short");
        }
        _ => return None,
    }
    Some(o)
}

struct Compiler<'a> {
    locales: &'a [String],
    options: &'a MessageFormatOptions,
    pound: Option<Arc<NumberFormat>>,
}

impl Compiler<'_> {
    /// `{n, number, name}`'s options: `formats.number[name]` over the built-in style.
    fn number_named(&self, name: &str) -> NumberFormatOptions {
        let custom = self
            .options
            .number_formats
            .iter()
            .rev()
            .find(|f| f.name == name);
        named(number_style(name), custom.map(|f| &f.options)).unwrap_or_default()
    }

    /// `{d, date, name}` and `{d, time, name}`'s options, likewise.
    fn date_named(&self, name: &str, time: bool) -> DateTimeFormatOptions {
        let (styles, builtin) = if time {
            (&self.options.time_formats, time_style(name))
        } else {
            (&self.options.date_formats, date_style(name))
        };
        let custom = styles.iter().rev().find(|f| f.name == name);
        named(builtin, custom.map(|f| &f.options)).unwrap_or_default()
    }
}

impl Compiler<'_> {
    fn nodes(&mut self, elements: Vec<Element>) -> Result<Vec<Node>> {
        elements.into_iter().map(|e| self.node(e)).collect()
    }

    fn node(&mut self, element: Element) -> Result<Node> {
        Ok(match element {
            Element::Literal(text) => Node::Literal(text),
            Element::Pound => Node::Pound,
            Element::Argument(name) => Node::Argument(name),
            Element::Number { name, style } => {
                let (options, scale) = match style {
                    None => (NumberFormatOptions::default(), None),
                    Some(NumberStyle::Named(n)) => (self.number_named(&n), None),
                    Some(NumberStyle::Skeleton(sk)) => {
                        let scale = match &sk.scale {
                            Some(v) => Some(
                                Dec::parse(v).ok_or_else(|| range(format!("Invalid scale {v}")))?,
                            ),
                            None => None,
                        };
                        (sk.options, scale)
                    }
                };
                Node::Number {
                    name,
                    format: cache::number_format(self.locales, &options)?,
                    scale,
                }
            }
            Element::Date { name, time, style } => {
                // As in intl-messageformat, `{t, time}` is the `medium` time style (custom
                // `formats.time.medium` included) and an unknown style name formats with no
                // options at all.
                let options = match style {
                    None if time => self.date_named("medium", true),
                    None => DateTimeFormatOptions::default(),
                    Some(DateStyle::Named(n)) => self.date_named(&n, time),
                    Some(DateStyle::Skeleton(o)) => *o,
                };
                Node::Date {
                    name,
                    format: cache::date_time_format(self.locales, &options)?,
                }
            }
            Element::Plural {
                name,
                ordinal,
                offset,
                options,
            } => {
                if self.pound.is_none() {
                    self.pound = Some(cache::number_format(
                        self.locales,
                        &NumberFormatOptions::default(),
                    )?);
                }
                let rules = cache::plural_rules(
                    self.locales,
                    &PluralRulesOptions {
                        kind: s(if ordinal { "ordinal" } else { "cardinal" }),
                        ..Default::default()
                    },
                )?;
                let mut exact = Vec::new();
                let mut categories = Vec::new();
                for (selector, nodes) in options {
                    let nodes = self.nodes(nodes)?;
                    match selector {
                        Selector::Exact(n) => exact.push((n, nodes)),
                        Selector::Category(c) => categories.push((c, nodes)),
                    }
                }
                Node::Plural {
                    name,
                    offset,
                    rules,
                    exact,
                    categories,
                }
            }
            Element::Select { name, options } => Node::Select {
                name,
                options: options
                    .into_iter()
                    .map(|(k, v)| Ok((k, self.nodes(v)?)))
                    .collect::<Result<_>>()?,
            },
            Element::Tag { name, children } => Node::Tag {
                name,
                children: self.nodes(children)?,
            },
        })
    }
}

/// A numeric reading of an argument value, for `number`, `plural` and `#`.
#[derive(Debug, Clone)]
enum Numeric {
    Float(f64),
    Exact(Dec),
}

impl Numeric {
    fn of(value: &MessageValue) -> Self {
        match value {
            MessageValue::Number(n) | MessageValue::Date(n) => Self::Float(*n),
            MessageValue::Decimal(s) => Dec::parse(s).map_or(Self::Float(f64::NAN), Self::Exact),
            // ToNumber on a string: decimal literals exactly, blank as 0, ±Infinity, else NaN.
            MessageValue::String(s) => {
                let t = s.trim();
                match t {
                    "" => Self::Float(0.0),
                    "Infinity" | "+Infinity" => Self::Float(f64::INFINITY),
                    "-Infinity" => Self::Float(f64::NEG_INFINITY),
                    _ => Dec::parse(t).map_or(Self::Float(f64::NAN), Self::Exact),
                }
            }
        }
    }

    fn minus(&self, offset: i64) -> Self {
        match self {
            #[allow(clippy::cast_precision_loss)] // |offset| < 2^53.
            Self::Float(f) => Self::Float(f - offset as f64),
            Self::Exact(d) => Self::Exact(d.minus(&Dec::from_i64(offset))),
        }
    }

    fn equals(&self, n: i64) -> bool {
        match self {
            // Exact equality is the point: `=1` matches 1, not 1.0000000000000002.
            #[allow(clippy::cast_precision_loss, clippy::float_cmp)]
            Self::Float(f) => *f == n as f64,
            Self::Exact(d) => d.equals(&Dec::from_i64(n)),
        }
    }

    fn scaled(self, scale: &Dec) -> Self {
        // Powers of ten (`scale/100`, `scale/0.001`) stay exact; other multipliers go through
        // a float, as in intl-messageformat.
        let power = scale.power_of_ten();
        match (self, power) {
            (Self::Exact(d), Some(p)) => d
                .clone()
                .shifted(p)
                .map_or(Self::Float(f64::NAN), Self::Exact),
            (Self::Exact(d), None) => Self::Float(d.to_f64() * scale.to_f64()),
            (Self::Float(f), _) => Self::Float(f * scale.to_f64()),
        }
    }

    fn input(&self) -> NumberInput {
        match self {
            Self::Float(f) => NumberInput::Float(*f),
            Self::Exact(d) => NumberInput::Decimal(d.to_literal()),
        }
    }
}

/// JavaScript's `Number.prototype.toString()`: what `{n}` and `select` see for a number.
fn js_number(v: f64) -> String {
    if v.is_nan() {
        return "NaN".to_owned();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    if v == 0.0 {
        return "0".to_owned();
    }
    let sign = if v < 0.0 { "-" } else { "" };
    // `{:e}` prints the shortest round-tripping digits, as ECMAScript's Number::toString does.
    let sci = format!("{:e}", v.abs());
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    // In the spec's terms: `count` digits, with the decimal point after `point` of them.
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let count = i64::try_from(digits.len()).unwrap_or(0);
    let point = exp.parse::<i64>().unwrap_or(0) + 1;
    let zeros = |c: i64| "0".repeat(usize::try_from(c).unwrap_or(0));
    let body = if count <= point && point <= 21 {
        format!("{digits}{}", zeros(point - count))
    } else if 0 < point && point <= 21 {
        let (int, frac) = digits.split_at(usize::try_from(point).unwrap_or(0));
        format!("{int}.{frac}")
    } else if -6 < point && point <= 0 {
        format!("0.{}{digits}", zeros(-point))
    } else {
        let (first, rest) = digits.split_at(1);
        let exponent = point - 1;
        let e = if exponent >= 0 {
            format!("+{exponent}")
        } else {
            exponent.to_string()
        };
        if rest.is_empty() {
            format!("{first}e{e}")
        } else {
            format!("{first}.{rest}e{e}")
        }
    };
    format!("{sign}{body}")
}

/// What `{name}` and `select` see: the value as a string, as JavaScript's `String(value)` gives.
fn text_of(value: &MessageValue) -> String {
    match value {
        MessageValue::Number(n) | MessageValue::Date(n) => js_number(*n),
        MessageValue::Decimal(s) | MessageValue::String(s) => s.clone(),
    }
}

struct Writer {
    parts: Vec<MessagePart>,
}

impl Writer {
    fn literal(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if let Some(last) = self.parts.last_mut()
            && last.kind == "literal"
        {
            last.value.push_str(text);
            return;
        }
        self.parts.push(MessagePart {
            kind: "literal".to_owned(),
            value: text.to_owned(),
            name: None,
        });
    }

    fn part(&mut self, kind: &str, value: String, name: &str) {
        self.parts.push(MessagePart {
            kind: kind.to_owned(),
            value,
            name: Some(name.to_owned()),
        });
    }
}

/// The plural value in scope for `#`: the argument's name and its value minus the offset.
type PoundValue<'a> = Option<(&'a str, &'a Numeric)>;

impl MessageFormat {
    /// `new MessageFormat(message, locales, options)`: parses the message (a syntax error is a
    /// [`FormatError::Syntax`] naming the line and column) and builds its formatters.
    pub fn new(message: &str, locales: &[String], options: &MessageFormatOptions) -> Result<Self> {
        crate::data::require("messages")?;
        let locale = loc::resolve(locales, &[])?;
        let elements = parse::parse(message, options.ignore_tag.unwrap_or(false))
            .map_err(|e| syntax_error(message, &e))?;
        let mut compiler = Compiler {
            locales,
            options,
            pound: None,
        };
        let nodes = compiler.nodes(elements)?;
        Ok(Self {
            nodes,
            locales: locales.to_vec(),
            resolved: ResolvedMessageFormatOptions {
                locale: locale.to_string(),
            },
            pound: compiler.pound,
            plain_date: OnceLock::new(),
        })
    }

    pub fn resolved_options(&self) -> &ResolvedMessageFormatOptions {
        &self.resolved
    }

    /// Formats the message. Tags are kept as written; use `format_to_parts` to render them.
    pub fn format(&self, values: &[MessageArgument]) -> Result<String> {
        Ok(self
            .format_to_parts(values)?
            .into_iter()
            .map(|p| p.value)
            .collect())
    }

    /// Formats the message into literal text, formatted arguments and tag boundaries.
    pub fn format_to_parts(&self, values: &[MessageArgument]) -> Result<Vec<MessagePart>> {
        let map: HashMap<&str, &MessageValue> =
            values.iter().map(|a| (a.name.as_str(), &a.value)).collect();
        let mut w = Writer { parts: Vec::new() };
        self.write(&self.nodes, &map, None, &mut w)?;
        Ok(w.parts)
    }

    fn write(
        &self,
        nodes: &[Node],
        values: &HashMap<&str, &MessageValue>,
        pound: PoundValue<'_>,
        w: &mut Writer,
    ) -> Result<()> {
        let get = |name: &str| {
            values.get(name).copied().ok_or_else(|| {
                type_error(format!(
                    "The value for argument \"{name}\" was not provided to the message"
                ))
            })
        };
        for node in nodes {
            match node {
                Node::Literal(text) => w.literal(text),
                Node::Pound => {
                    if let (Some((name, value)), Some(nf)) = (pound, &self.pound) {
                        w.part("argument", nf.format(&value.input())?, name);
                    }
                }
                Node::Argument(name) => {
                    let value = get(name)?;
                    let text = match value {
                        MessageValue::Date(ms) => self.plain_date()?.format(*ms)?,
                        v => text_of(v),
                    };
                    w.part("argument", text, name);
                }
                Node::Number {
                    name,
                    format,
                    scale,
                } => {
                    let mut n = Numeric::of(get(name)?);
                    if let Some(scale) = scale {
                        n = n.scaled(scale);
                    }
                    w.part("argument", format.format(&n.input())?, name);
                }
                Node::Date { name, format } => {
                    let ms = match Numeric::of(get(name)?) {
                        Numeric::Float(f) => f,
                        Numeric::Exact(d) => d.to_f64(),
                    };
                    if !ms.is_finite() {
                        return Err(range("Invalid time value"));
                    }
                    w.part("argument", format.format(ms)?, name);
                }
                Node::Plural {
                    name,
                    offset,
                    rules,
                    exact,
                    categories,
                } => {
                    let value = Numeric::of(get(name)?);
                    let shifted = value.minus(*offset);
                    // `=N` matches the value itself; categories match it minus the offset.
                    let chosen =
                        if let Some((_, nodes)) = exact.iter().find(|(n, _)| value.equals(*n)) {
                            nodes
                        } else {
                            pick(categories, &rules.select(&shifted.input())?)?
                        };
                    self.write(chosen, values, Some((name.as_str(), &shifted)), w)?;
                }
                Node::Select { name, options } => {
                    let key = text_of(get(name)?);
                    // `#` doesn't reach into a select, as in intl-messageformat.
                    self.write(pick(options, &key)?, values, None, w)?;
                }
                Node::Tag { name, children } => {
                    w.part("openTag", format!("<{name}>"), name);
                    self.write(children, values, pound, w)?;
                    w.part("closeTag", format!("</{name}>"), name);
                }
            }
        }
        Ok(())
    }

    /// The formatter for a date passed to a plain `{name}`: short date and time.
    fn plain_date(&self) -> Result<Arc<DateTimeFormat>> {
        if let Some(f) = self.plain_date.get() {
            return Ok(Arc::clone(f));
        }
        let f = cache::date_time_format(
            &self.locales,
            &DateTimeFormatOptions {
                date_style: s("short"),
                time_style: s("short"),
                ..Default::default()
            },
        )?;
        Ok(Arc::clone(self.plain_date.get_or_init(|| f)))
    }
}

/// The option for `key`, else `other` (which the parser guarantees).
fn pick<'n>(options: &'n [(String, Vec<Node>)], key: &str) -> Result<&'n [Node]> {
    options
        .iter()
        .find(|(k, _)| k == key)
        .or_else(|| options.iter().find(|(k, _)| k == "other"))
        .map(|(_, nodes)| nodes.as_slice())
        .ok_or_else(|| FormatError::Data("message option has no `other`".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::js_number;

    #[test]
    fn numbers_print_like_javascript() {
        for (v, s) in [
            (1.0, "1"),
            (-1.5, "-1.5"),
            (0.1, "0.1"),
            (1e21, "1e+21"),
            (123_456_789_012_345_680_000.0, "123456789012345680000"),
            (1e-7, "1e-7"),
            (0.000_001, "0.000001"),
            (1.5e-10, "1.5e-10"),
            (-0.0, "0"),
            (f64::NAN, "NaN"),
            (5e-324, "5e-324"),
            (1.797_693_134_862_315_7e308, "1.7976931348623157e+308"),
        ] {
            assert_eq!(js_number(v), s);
        }
    }
}
