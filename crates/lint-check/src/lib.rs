//! The generated Rust modules, included unchanged, for `cargo clippy` with the `pedantic` group
//! (flyingrobots/wesley-parley-vous#19). A consumer such as Parley-vous's core builds with
//! `-D warnings` and `clippy::pedantic`, so the code the renderer adds beside the types must pass.
//! `tests/rust_lints.rs` of `wesley-parley-vous` runs it.
//!
//! The module-level allows are for lints about the shape of the generated types, which a consumer
//! allows on the module too; none of them concerns the helpers.

#![allow(clippy::module_name_repetitions)]

// The modules name `::alloc::` paths, so the crate that includes them declares `alloc`.
extern crate alloc;

/// The module for Parley-vous's SDL.
#[rustfmt::skip]
#[path = "../../wesley-parley-vous/tests/golden/messages.rs"]
#[allow(clippy::struct_excessive_bools, clippy::doc_markdown)]
pub mod messages;

/// A message `Not` with a field `null`, the pair that once made the reader take the helper's name.
#[rustfmt::skip]
#[path = "../../wesley-parley-vous/tests/golden/awkward_names.rs"]
#[allow(clippy::struct_excessive_bools, clippy::doc_markdown)]
pub mod awkward_names;

/// A message with one optional field of every kind.
#[rustfmt::skip]
#[path = "../../wesley-parley-vous/tests/golden/optional_kinds.rs"]
#[allow(clippy::struct_excessive_bools, clippy::doc_markdown)]
pub mod optional_kinds;

/// A message whose descriptions were escaped for rustdoc, which must not trip a pedantic lint.
#[rustfmt::skip]
#[path = "../../wesley-parley-vous/tests/golden/escaped_docs.rs"]
#[allow(clippy::struct_excessive_bools, clippy::doc_markdown)]
pub mod escaped_docs;

/// The payload types of a payload-only SDL (flyingrobots/wesley-parley-vous#35).
#[rustfmt::skip]
#[path = "../../wesley-parley-vous/tests/golden/payloads/payloads.rs"]
#[allow(clippy::struct_excessive_bools, clippy::doc_markdown)]
pub mod payloads;
