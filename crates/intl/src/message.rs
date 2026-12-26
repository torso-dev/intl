//! One parsed, validated MF2 message.

use crate::error::{IntlError, Result};
use crate::format::{self, BidiIsolation, Context, Formatted};
use crate::syntax::{self, ast};
use crate::{Value, locale};

/// The longest message accepted, in bytes. Real UI strings are far shorter; the bound keeps a
/// hostile catalogue from costing more than a few milliseconds to parse.
pub const MAX_MESSAGE_LEN: usize = 64 * 1024;

/// The most declarations, selectors or variants a message may have.
const MAX_ITEMS: usize = 1024;

/// A parsed and validated `MessageFormat` 2 message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    model: ast::Message,
    arguments: Vec<String>,
}

impl Message {
    /// Parses MF2 source. A syntax error names the line and column; a message that parses but
    /// breaks a data model rule is [`IntlError::DataModel`].
    pub fn parse(source: &str) -> Result<Self> {
        if source.len() > MAX_MESSAGE_LEN {
            return Err(IntlError::Syntax {
                message: format!("the message is longer than {MAX_MESSAGE_LEN} bytes"),
                line: 1,
                column: 1,
            });
        }
        let model = syntax::parse::parse(source).map_err(|e| IntlError::syntax(source, &e))?;
        Self::from_model(model)
    }

    /// Validates a data model built elsewhere (by [`crate::mf1`], or by hand).
    pub fn from_model(model: ast::Message) -> Result<Self> {
        let too_many = match &model.body {
            ast::Body::Matcher {
                selectors,
                variants,
            } => selectors.len() > MAX_ITEMS || variants.len() > MAX_ITEMS,
            ast::Body::Pattern(_) => false,
        };
        if too_many || model.declarations.len() > MAX_ITEMS {
            return Err(IntlError::DataModel {
                code: "too-complex".to_owned(),
                message: format!(
                    "a message may have at most {MAX_ITEMS} declarations, selectors or variants"
                ),
            });
        }
        syntax::validate::validate(&model).map_err(IntlError::data_model)?;
        let arguments = model.arguments();
        Ok(Self { model, arguments })
    }

    /// The data model.
    pub fn model(&self) -> &ast::Message {
        &self.model
    }

    /// The message as canonical MF2 source.
    pub fn to_source(&self) -> String {
        syntax::serialize(&self.model)
    }

    /// The argument names the message reads, in first-use order.
    pub fn arguments(&self) -> &[String] {
        &self.arguments
    }

    /// Formats into parts in `locales` (best first). The message's direction is the first
    /// locale's.
    pub fn format(&self, locales: &[String], args: &[(String, Value)]) -> Formatted {
        let dir = locales
            .first()
            .and_then(|l| locale::direction(l).ok())
            .unwrap_or(format::Dir::Ltr);
        let ctx = Context { locales, dir };
        format::format(&self.model, args, &ctx)
    }

    /// Formats to a string with the default bidi isolation, and the errors met.
    pub fn format_to_string(
        &self,
        locales: &[String],
        args: &[(String, Value)],
    ) -> (String, Vec<format::MessageError>) {
        let f = self.format(locales, args);
        (f.to_string_with(BidiIsolation::Default), f.errors)
    }
}
