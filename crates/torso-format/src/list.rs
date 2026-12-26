//! `Intl.ListFormat`.

use icu_list::options::{ListFormatterOptions, ListLength};
use icu_list::{ListFormatter, ListFormatterPreferences};

use writeable::Writeable;

use crate::data;
use crate::error::{Result, range};
use crate::locale as loc;
use crate::parts::{self, FormatPart, Nesting};

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ListFormatOptions {
    /// `"conjunction"` (default), `"disjunction"` or `"unit"`.
    pub kind: Option<String>,
    /// `"long"` (default), `"short"` or `"narrow"`.
    pub style: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedListFormatOptions {
    pub locale: String,
    pub kind: String,
    pub style: String,
}

/// A compiled `Intl.ListFormat`.
#[derive(Debug)]
pub struct ListFormat {
    formatter: ListFormatter,
    resolved: ResolvedListFormatOptions,
}

impl ListFormat {
    pub fn new(locales: &[String], options: &ListFormatOptions) -> Result<Self> {
        data::require("lists")?;
        let locale = loc::resolve(locales, &[])?;
        let kind = match options.kind.as_deref() {
            None | Some("conjunction") => "conjunction",
            Some("disjunction") => "disjunction",
            Some("unit") => "unit",
            Some(v) => {
                return Err(range(format!(
                    "Value {v} out of range for Intl.ListFormat options property type"
                )));
            }
        };
        let (style, length) = match options.style.as_deref() {
            None | Some("long") => ("long", ListLength::Wide),
            Some("short") => ("short", ListLength::Short),
            Some("narrow") => ("narrow", ListLength::Narrow),
            Some(v) => {
                return Err(range(format!(
                    "Value {v} out of range for Intl.ListFormat options property style"
                )));
            }
        };
        let provider = data::provider()?;
        let prefs = ListFormatterPreferences::from(&locale);
        let opts = ListFormatterOptions::default().with_length(length);
        let formatter = match kind {
            "disjunction" => ListFormatter::try_new_or_with_buffer_provider(provider, prefs, opts)?,
            "unit" => ListFormatter::try_new_unit_with_buffer_provider(provider, prefs, opts)?,
            _ => ListFormatter::try_new_and_with_buffer_provider(provider, prefs, opts)?,
        };
        let resolved = ResolvedListFormatOptions {
            locale: locale.to_string(),
            kind: kind.to_owned(),
            style: style.to_owned(),
        };
        Ok(Self {
            formatter,
            resolved,
        })
    }

    pub fn resolved_options(&self) -> &ResolvedListFormatOptions {
        &self.resolved
    }

    pub fn format(&self, items: &[String]) -> String {
        self.formatter
            .format(items.iter().map(String::as_str))
            .write_to_string()
            .into_owned()
    }

    pub fn format_to_parts(&self, items: &[String]) -> Vec<FormatPart> {
        let w = self.formatter.format(items.iter().map(String::as_str));
        parts::collect(&w, Nesting::Outer, &|p| {
            if p == icu_list::parts::ELEMENT {
                Some("element")
            } else if p == icu_list::parts::LITERAL {
                Some("literal")
            } else {
                None
            }
        })
    }
}
