//! Parley-vous's message types in TypeScript (flyingrobots/parley#120), rendered from the model through
//! wesley-typescript's swc syntax tree, and type-checked by the real TypeScript compiler.

use std::path::{Path, PathBuf};
use std::process::Command;

use wesley_parley_vous::{catalog, typescript};

fn manifest() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn generated() -> String {
    let sdl =
        std::fs::read_to_string(manifest().join("tests/fixtures/parley-vous/parley-vous.graphql"))
            .expect("sdl");
    let ir = wesley_core::lower_schema_sdl(&sdl).expect("lowers");
    typescript::render(&catalog(&ir).expect("valid")).expect("renders")
}

#[test]
fn the_module_matches_its_golden_file() {
    let path = manifest().join("tests/golden/messages.generated.ts");
    let printed = generated();
    if std::env::var_os("WESLEY_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &printed).expect("golden written");
    }
    assert_eq!(printed, std::fs::read_to_string(&path).expect("golden"));
}

#[test]
fn rendering_is_deterministic() {
    assert_eq!(generated(), generated());
}

#[test]
fn the_shapes_parley_needs_are_there() {
    let ts = generated();
    for needle in [
        "export interface End {",
        "    event: \"end\";",
        "    _schema: {\n        id: \"parley-vous.end\";\n        /** Full validation is against the schema for this exact id and version (spec §4.5, §4.6). */\n        version: \"1.0.0\";\n    };",
        "    dry_run?: boolean;",
        "export type Line = ",
        "export interface InputDescriptor {",
    ] {
        assert!(ts.contains(needle), "missing {needle:?}");
    }
}

/// The one TypeScript every run uses, exact so a new release cannot change the result.
const TYPESCRIPT: &str = "typescript@5.9.3";

/// Held while `npx` runs: the tests run in parallel threads, and two `npx -p` installing into one
/// cache at once most likely left one of them without `tsc` (both tsc tests failed together and one
/// printed `sh: 1: tsc: not found`, CI run 46757579145 attempt 1 on wesley-parley-vous#16; not
/// reproduced locally).
static NPX: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Runs `tsc --noEmit --strict` over the given files; `None` when no TypeScript toolchain is
/// available off CI.
fn tsc(files: &[PathBuf]) -> Option<std::process::Output> {
    // A test that panicked while holding the lock leaves nothing to repair: the guard only orders.
    let _one_at_a_time = NPX
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let has_npx = Command::new("npx")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    if !has_npx {
        assert!(
            std::env::var_os("CI").is_none(),
            "CI must type-check the generated TypeScript; npx is missing"
        );
        eprintln!("skipping the tsc check: npx is not on PATH");
        return None;
    }
    let mut cmd = Command::new("npx");
    cmd.args([
        "--yes",
        "-p",
        TYPESCRIPT,
        "tsc",
        "--noEmit",
        "--strict",
        "--target",
        "es2022",
        "--module",
        "es2022",
        "--moduleResolution",
        "bundler",
    ]);
    cmd.args(files);
    Some(cmd.output().expect("tsc runs"))
}

#[test]
fn the_golden_module_and_its_valid_uses_type_check() {
    let files = [
        manifest().join("tests/golden/messages.generated.ts"),
        manifest().join("tests/typescript/pass/uses.ts"),
    ];
    if let Some(o) = tsc(&files) {
        assert!(
            o.status.success(),
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
    }
}

#[test]
fn each_invalid_use_is_a_type_error() {
    for (fixture, code) in [
        ("missing_required.ts", "TS2741"),
        ("wrong_event.ts", "TS2322"),
        ("null_optional.ts", "TS2322"),
    ] {
        let files = [
            manifest().join("tests/golden/messages.generated.ts"),
            manifest().join("tests/typescript/fail").join(fixture),
        ];
        if let Some(o) = tsc(&files) {
            let out = String::from_utf8_lossy(&o.stdout);
            assert!(
                !o.status.success() && out.contains(code),
                "{fixture}: expected {code}, got:\n{out}"
            );
        }
    }
}

/// The payload golden (flyingrobots/wesley-parley-vous#35), which `tests/payloads.rs` holds to the
/// renderer's output, and its valid uses.
#[test]
fn the_payload_golden_module_and_its_valid_uses_type_check() {
    let files = [
        manifest().join("tests/golden/payloads/payloads.generated.ts"),
        manifest().join("tests/typescript/payloads/pass/uses.ts"),
    ];
    if let Some(o) = tsc(&files) {
        assert!(
            o.status.success(),
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
    }
}

#[test]
fn a_null_in_an_optional_payload_field_is_a_type_error() {
    let files = [
        manifest().join("tests/golden/payloads/payloads.generated.ts"),
        manifest().join("tests/typescript/payloads/fail/null_optional.ts"),
    ];
    if let Some(o) = tsc(&files) {
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(
            !o.status.success() && out.contains("TS2322") && out.contains("null_optional.ts"),
            "expected TS2322 in null_optional.ts, got:\n{out}"
        );
    }
}

#[test]
fn a_reference_type_also_used_by_an_ordinary_field_is_declared() {
    let sdl = r#"
type SchemaRef @parley_vous_closed { id: String! version: String! }
"A tiny message."
type Tiny @parley_vous_message(id: "parley-vous.tiny", version: "1.0.0", title: "parley-vous tiny") @parley_vous_open {
  event: String! @parley_vous_const(string: "tiny")
  previous: SchemaRef!
  _schema: SchemaRef! @parley_vous_message_ref
}
"#;
    let ir = wesley_core::lower_schema_sdl(sdl).expect("lowers");
    let ts = typescript::render(&catalog(&ir).expect("valid")).expect("renders");
    assert!(ts.contains("export interface SchemaRef {"), "{ts}");
    assert!(ts.contains("    previous: SchemaRef;"), "{ts}");
}

#[test]
fn a_type_named_line_is_refused_rather_than_duplicated() {
    let sdl = r#"
type SchemaRef @parley_vous_closed { id: String! version: String! }
type Line @parley_vous_message(id: "parley-vous.line", version: "1.0.0", title: "parley-vous line") @parley_vous_open {
  event: String! @parley_vous_const(string: "line")
  _schema: SchemaRef! @parley_vous_message_ref
}
"#;
    let ir = wesley_core::lower_schema_sdl(sdl).expect("lowers");
    let e = typescript::render(&catalog(&ir).expect("valid")).expect_err("a collision");
    assert!(e.to_string().contains("Line"), "{e}");
}
