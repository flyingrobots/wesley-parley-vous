//! A Wesley target for Parley-vous.
//!
//! Wesley compiles GraphQL SDL to an IR and attaches no meaning to directives. Parley-vous
//! declares its own vocabulary, the `@parley_vous_*` directives, in its own SDL; this crate is the
//! one place that vocabulary means something. [`catalog`] interprets it into a [`model::Catalog`], and each
//! renderer reads only that model.

#![deny(missing_docs)]

pub mod bindings;
mod exact;
pub mod json_schema;
pub mod model;
mod production;
pub mod rust;
// A copy of the published crate's printer: its unused variants stay as published.
#[allow(dead_code)]
mod ts_syntax;
pub mod typescript;
pub mod versions;
pub mod vocab;

pub use vocab::catalog;

/// Why a Parley-vous SDL could not be interpreted.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    /// The SDL breaks a rule of Parley-vous's vocabulary.
    #[error("Parley-vous vocabulary: {0}")]
    Vocabulary(String),
    /// A syntax library refused what a renderer built.
    #[error("rendering: {0}")]
    Render(String),
    /// A released snapshot could not be read.
    #[error("released snapshots: {0}")]
    Released(String),
}
