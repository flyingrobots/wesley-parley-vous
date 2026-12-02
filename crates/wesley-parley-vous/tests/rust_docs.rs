//! A description is text, not Markdown: the renderer escapes what rustdoc would read as syntax
//! (flyingrobots/wesley-parley-vous#20).

use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};
use wesley_core::WesleyIR;

/// A message whose descriptions hold a bracket, an angle bracket and a backtick.
fn described() -> Value {
    json!({
        "version": "1.0.0",
        "types": [
            { "name": "SchemaRef", "kind": "OBJECT", "directives": { "parley_vous_closed": true }, "fields": [
                { "name": "id", "type": { "base": "String", "nullable": false, "isList": false }, "directives": {} },
                { "name": "version", "type": { "base": "String", "nullable": false, "isList": false }, "directives": {} }
            ] },
            { "name": "Described", "kind": "OBJECT", "description": "A message with a [link], a <tag> and a `span`.",
              "directives": { "parley_vous_message": { "id": "parley-vous.described", "version": "1.0.0", "title": "parley-vous described" }, "parley_vous_open": true },
              "fields": [
                { "name": "event", "type": { "base": "String", "nullable": false, "isList": false }, "directives": { "parley_vous_const": { "string": "described" } } },
                { "name": "note", "description": "Holds [x], <y> and a backtick ` and a back\\slash.\n\nSecond paragraph: *stars* and snake_case and _lone_.", "type": { "base": "String", "nullable": true, "isList": false }, "directives": { "parley_vous_optional": true } },
                { "name": "_schema", "type": { "base": "SchemaRef", "nullable": false, "isList": false }, "directives": { "parley_vous_message_ref": true } }
            ] }
        ]
    })
}

fn render() -> String {
    let ir: WesleyIR = serde_json::from_value(described()).expect("a well-formed IR");
    wesley_parley_vous::rust::render(&wesley_parley_vous::catalog(&ir).expect("valid"))
        .expect("renders")
}

#[test]
fn a_description_is_escaped_so_it_reads_as_the_text_it_is() {
    let module = render();
    for line in [
        r"/// A message with a \[link\], a \<tag\> and a \`span\`.",
        r"/// Holds \[x\], \<y\> and a backtick \` and a back\\slash.",
        r"/// Second paragraph: \*stars\* and snake_case and \_lone\_.",
    ] {
        assert!(module.contains(line), "missing {line:?} in\n{module}");
    }
}

/// The whole module is a golden file, which `rustdoc_accepts_the_generated_modules_without_a_warning`
/// documents. Regenerate it with `WESLEY_UPDATE_GOLDEN=1`.
#[test]
fn the_described_module_matches_its_golden_file() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/escaped_docs.rs");
    let printed = render();
    if std::env::var_os("WESLEY_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &printed).expect("golden written");
    }
    assert_eq!(printed, std::fs::read_to_string(&path).expect("golden"));
}

#[test]
fn the_renderers_own_notes_stay_code() {
    assert!(render().contains(r#"/// Always `"described"`."#));
}

/// `cargo doc` with warnings denied, on the crate that includes the generated modules.
#[test]
fn rustdoc_accepts_the_generated_modules_without_a_warning() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args([
            "doc",
            "--locked",
            "--offline",
            "--no-deps",
            "--manifest-path",
        ])
        .arg(root.join("Cargo.toml"))
        .args(["--package", "wesley-parley-vous-doc-check"])
        .env("RUSTDOCFLAGS", "-D warnings")
        .env("CARGO_TARGET_DIR", root.join("target/doc-check"))
        .output()
        .expect("runs cargo");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
