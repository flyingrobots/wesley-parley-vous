//! The generated module builds in a `#![no_std]` crate with `alloc` and no alias for `std`
//! (flyingrobots/wesley-parley-vous#18). `crates/no-std-check` includes the golden file that
//! `tests/rust.rs` holds to the renderer's output. It is checked on its own here, so that its
//! dependencies keep their `no_std` features: inside `cargo test --workspace` another member's
//! `std` features would be switched on for it too.

use std::path::Path;
use std::process::Command;

#[test]
fn the_golden_module_builds_in_a_no_std_crate_without_an_alias() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["check", "--locked", "--offline", "--manifest-path"])
        .arg(root.join("Cargo.toml"))
        .args(["--package", "wesley-parley-vous-no-std-check", "--lib"])
        .env("CARGO_TARGET_DIR", root.join("target/no-std-check"))
        .output()
        .expect("runs cargo");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
