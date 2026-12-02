//! The generated Rust modules, included unchanged, so that rustdoc reads their doc comments
//! (flyingrobots/wesley-parley-vous#20). `tests/rust_docs.rs` of `wesley-parley-vous` runs
//! `cargo doc` on this crate with `RUSTDOCFLAGS=-D warnings`.

// The modules name `::alloc::` paths, so the crate that includes them declares `alloc`.
extern crate alloc;

/// The module for Parley-vous's SDL.
#[rustfmt::skip]
#[path = "../../wesley-parley-vous/tests/golden/messages.rs"]
pub mod messages;

/// A module whose descriptions hold brackets, angle brackets and backticks.
#[rustfmt::skip]
#[path = "../../wesley-parley-vous/tests/golden/escaped_docs.rs"]
pub mod escaped_docs;
