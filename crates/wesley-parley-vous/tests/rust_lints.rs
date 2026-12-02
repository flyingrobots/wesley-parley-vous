//! The generated modules pass clippy's `pedantic` group under `-D warnings`, as a strict consumer
//! such as Parley-vous's core builds them (flyingrobots/wesley-parley-vous#19, finding H-F-2:
//! the helper once wrote `format_args!("... {}", field)`, which `uninlined_format_args` refuses).

use std::path::Path;
use std::process::Command;

#[test]
fn clippy_pedantic_accepts_the_generated_modules() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["clippy", "--locked", "--offline", "--manifest-path"])
        .arg(root.join("Cargo.toml"))
        .args(["--package", "wesley-parley-vous-lint-check", "--"])
        .args(["-D", "warnings", "-W", "clippy::pedantic"])
        .env("CARGO_TARGET_DIR", root.join("target/lint-check"))
        .output()
        .expect("runs cargo clippy");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
