//! `formatToParts` support: ICU4X's `Writeable` parts, renamed to the `type` strings `Intl` uses.

use core::fmt;

use writeable::{Part, PartsWrite, Writeable};

/// One piece of formatted output, as in `Intl.*.prototype.formatToParts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatPart {
    /// The `Intl` part type: `integer`, `group`, `currency`, `month`, `literal`, …
    pub kind: String,
    pub value: String,
    /// `Intl.RelativeTimeFormat` only: the unit a number part belongs to.
    pub unit: Option<String>,
    /// `formatRangeToParts` only: `startRange`, `endRange` or `shared`.
    pub source: Option<String>,
}

impl FormatPart {
    pub(crate) fn new(kind: &str, value: impl Into<String>) -> Self {
        Self {
            kind: kind.to_owned(),
            value: value.into(),
            unit: None,
            source: None,
        }
    }

    pub(crate) fn with_source(mut self, source: Option<&str>) -> Self {
        self.source = source.map(str::to_owned);
        self
    }
}

/// Appends `value` as a part, merging it into the previous part when that has the same type, the
/// way `Intl` reports a run of literal text as one part.
pub(crate) fn push(parts: &mut Vec<FormatPart>, kind: &str, value: &str) {
    push_from(parts, kind, value, None);
}

/// [`push`] for a part from one side of a range (`source`): parts only merge within a side.
pub(crate) fn push_from(
    parts: &mut Vec<FormatPart>,
    kind: &str,
    value: &str,
    source: Option<&str>,
) {
    if value.is_empty() {
        return;
    }
    if let Some(last) = parts.last_mut()
        && last.kind == kind
        && kind != "element"
        && last.source.as_deref() == source
    {
        last.value.push_str(value);
        return;
    }
    parts.push(FormatPart::new(kind, value).with_source(source));
}

/// Appends `value` as its own part, even after a part of the same type (`integer` runs split by
/// `group` separators stay separate, as in `Intl`).
pub(crate) fn push_new(parts: &mut Vec<FormatPart>, kind: &str, value: &str) {
    if !value.is_empty() {
        parts.push(FormatPart::new(kind, value));
    }
}

/// Collects ICU4X parts, innermost first, into `Intl` parts via `map`. Text with no part is literal.
struct Collector<'a, F: Fn(Part) -> Option<&'static str>> {
    out: &'a mut Vec<FormatPart>,
    stack: Vec<&'static str>,
    map: &'a F,
    nesting: Nesting,
    /// Which side of a range the text being written is on, and how to tell from a part.
    source: Option<&'static str>,
    source_of: &'a dyn Fn(Part) -> Option<&'static str>,
}

/// Which part names nested text when ICU4X nests parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Nesting {
    /// Numbers: `group` inside `integer` reports as `group`.
    Inner,
    /// Dates: `integer` inside `year` reports as `year`.
    Outer,
}

impl<F: Fn(Part) -> Option<&'static str>> fmt::Write for Collector<'_, F> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let kind = self.stack.last().copied().unwrap_or("literal");
        push_from(self.out, kind, s, self.source);
        Ok(())
    }
}

impl<F: Fn(Part) -> Option<&'static str>> PartsWrite for Collector<'_, F> {
    type SubPartsWrite = Self;

    fn with_part(
        &mut self,
        part: Part,
        mut f: impl FnMut(&mut Self::SubPartsWrite) -> fmt::Result,
    ) -> fmt::Result {
        if let Some(side) = (self.source_of)(part) {
            let outer = self.source.replace(side);
            let r = f(self);
            self.source = outer;
            return r;
        }
        // The innermost part that maps to an Intl type wins, e.g. a decimal formatter's `integer`
        // nested inside a datetime's `year` reports as `year`, as Intl does.
        let pushed = match ((self.map)(part), self.stack.last()) {
            (Some(kind), None) => {
                self.stack.push(kind);
                true
            }
            (Some(kind), Some(&outer)) => {
                let wins = self.nesting == Nesting::Inner
                    || outer == "literal"
                    || (outer == "element" && kind != "literal")
                    || (outer == "second" && matches!(kind, "literal" | "fractionalSecond"));
                if wins {
                    self.stack.push(kind);
                }
                wins
            }
            (None, _) => false,
        };
        let r = f(self);
        if pushed {
            self.stack.pop();
        }
        r
    }
}

/// Writes `w` and returns its parts, mapped to `Intl` types by `map`.
pub(crate) fn collect<W: Writeable + ?Sized>(
    w: &W,
    nesting: Nesting,
    map: &impl Fn(Part) -> Option<&'static str>,
) -> Vec<FormatPart> {
    collect_sourced(w, nesting, map, &|_| None)
}

/// [`collect`] for a range: text inside a part `source_of` names (`startRange`, `endRange`) gets
/// that `source`; the rest has none (`shared`).
pub(crate) fn collect_sourced<W: Writeable + ?Sized>(
    w: &W,
    nesting: Nesting,
    map: &impl Fn(Part) -> Option<&'static str>,
    source_of: &dyn Fn(Part) -> Option<&'static str>,
) -> Vec<FormatPart> {
    let mut out = Vec::new();
    let mut c = Collector {
        out: &mut out,
        stack: Vec::new(),
        map,
        nesting,
        source: None,
        source_of,
    };
    // Writing to a Vec can't fail; a formatter error leaves what was written so far.
    let _ = w.write_to_parts(&mut c);
    out
}

pub(crate) fn join(parts: &[FormatPart]) -> String {
    parts.iter().map(|p| p.value.as_str()).collect()
}
