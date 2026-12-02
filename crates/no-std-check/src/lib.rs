//! The generated Rust module, included unchanged into a `#![no_std]` crate that has `alloc` and
//! no alias for `std` (flyingrobots/wesley-parley-vous#18). If the module named a `::std::` path,
//! this crate would not compile.
//!
//! A crate that includes the module needs `extern crate alloc;` at its root, in a `std` crate as
//! well, because `alloc` is not in a crate's extern prelude on its own.

#![no_std]

extern crate alloc;

#[rustfmt::skip]
#[path = "../../wesley-parley-vous/tests/golden/messages.rs"]
#[allow(dead_code)]
pub mod messages;
