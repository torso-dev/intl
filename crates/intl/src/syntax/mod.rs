//! MF2 syntax: the data model, parser, serializer and validator.

pub mod ast;
pub mod parse;
mod serialize;
pub mod validate;

pub use serialize::serialize;
