//! A description is text, not Markdown: the renderer escapes what rustdoc would read as syntax
//! (flyingrobots/wesley-parley-vous#20).

use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};
use wesley_core::WesleyIR;

/// Descriptions that rustdoc would read as something other than text: a field, the description
/// the SDL gives it, and the doc lines the renderer must write (an empty one is a blank `///`).
/// `rustdoc_reads_none_of_them_as_markup` documents each of them and reads rustdoc's HTML.
const CASES: &[(&str, &str, &[&str])] = &[
    (
        "url",
        "See https://example.com/spec for details.",
        &["See <https://example.com/spec> for details."],
    ),
    (
        "glued_url",
        "prefixhttps://example.com/x",
        &["prefix<https://example.com/x>"],
    ),
    (
        "url_in_parentheses",
        "(see https://example.com/a_b?x=1&y=2).",
        &["(see <https://example.com/a_b?x=1&y=2>)."],
    ),
    (
        "four_spaces",
        "A paragraph.\n\n    indented, not code",
        &["A paragraph.", "", "indented, not code"],
    ),
    (
        "tab",
        "A paragraph.\n\n\tindented, not code",
        &["A paragraph.", "", "indented, not code"],
    ),
    ("indented_heading", "  # x", &["\\# x"]),
    (
        "indented_bullet",
        "A line.\n\n  - x",
        &["A line.", "", "\\- x"],
    ),
    (
        "indented_number",
        "A line.\n\n   1. x",
        &["A line.", "", "1\\. x"],
    ),
    (
        "indented_plus",
        "A line.\n\n + x",
        &["A line.", "", "\\+ x"],
    ),
    ("setext_dashes", "Title\n---", &["Title", "\\---"]),
    ("setext_equals", "Title\n===", &["Title", "\\==="]),
    ("lone_dash", "Intro\n-", &["Intro", "\\-"]),
    ("rule", "Intro\n\n-----", &["Intro", "", "\\-----"]),
    ("spaced_rule", "Intro\n\n- - -", &["Intro", "", "\\- - -"]),
    ("dash_tab", "Intro\n\n-\tx", &["Intro", "", "\\- x"]),
    ("lone_number", "Intro\n\n1.", &["Intro", "", "1\\."]),
    ("lone_carriage_return", "Line\r# h", &["Line", "\\# h"]),
];

/// A message whose descriptions hold a bracket, an angle bracket and a backtick, and the cases.
fn described() -> Value {
    let mut fields = vec![
        json!({ "name": "event", "type": { "base": "String", "nullable": false, "isList": false }, "directives": { "parley_vous_const": { "string": "described" } } }),
        json!({ "name": "note", "description": "Holds [x], <y> and a backtick ` and a back\\slash.\n\nSecond paragraph: *stars* and snake_case and _lone_.", "type": { "base": "String", "nullable": true, "isList": false }, "directives": { "parley_vous_optional": true } }),
    ];
    for (name, description, _) in CASES {
        fields.push(json!({ "name": name, "description": description, "type": { "base": "String", "nullable": true, "isList": false }, "directives": { "parley_vous_optional": true } }));
    }
    fields.push(json!({ "name": "_schema", "type": { "base": "SchemaRef", "nullable": false, "isList": false }, "directives": { "parley_vous_message_ref": true } }));
    json!({
        "version": "1.0.0",
        "types": [
            { "name": "SchemaRef", "kind": "OBJECT", "directives": { "parley_vous_closed": true }, "fields": [
                { "name": "id", "type": { "base": "String", "nullable": false, "isList": false }, "directives": {} },
                { "name": "version", "type": { "base": "String", "nullable": false, "isList": false }, "directives": {} }
            ] },
            { "name": "Described", "kind": "OBJECT", "description": "A message with a [link], a <tag> and a `span`.",
              "directives": { "parley_vous_message": { "id": "parley-vous.described", "version": "1.0.0", "title": "parley-vous described" }, "parley_vous_open": true },
              "fields": fields }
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

/// The doc lines of every case are the ones the table names.
#[test]
fn each_case_is_written_as_the_lines_the_table_names() {
    let module = render();
    for (name, description, lines) in CASES {
        let block = lines
            .iter()
            .map(|l| {
                if l.is_empty() {
                    "    ///".to_string()
                } else {
                    format!("    /// {l}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            module.contains(&format!("{block}\n    #[serde")),
            "{name} ({description:?}) is not written as {lines:?} in\n{module}"
        );
    }
}

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn cargo() -> Command {
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

fn stderr(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// `cargo doc` with warnings denied, on the crate that includes the generated modules.
#[test]
fn rustdoc_accepts_the_generated_modules_without_a_warning() {
    let root = root();
    let out = cargo()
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
    assert!(out.status.success(), "{}", stderr(&out));
}

/// A description line is never code: `cargo test --doc` on the including crate finds no doctest.
#[test]
fn no_description_becomes_a_doctest() {
    let root = root();
    let out = cargo()
        .args(["test", "--doc", "--locked", "--offline", "--manifest-path"])
        .arg(root.join("Cargo.toml"))
        .args(["--package", "wesley-parley-vous-doc-check"])
        .env("CARGO_TARGET_DIR", root.join("target/doc-check"))
        .output()
        .expect("runs cargo");
    assert!(out.status.success(), "{}", stderr(&out));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("0 passed; 0 failed"), "{stdout}");
}

/// rustdoc's page for `Described` has no heading, list, rule, quote, table or code block in any
/// description, and links a bare URL.
#[test]
fn rustdoc_reads_none_of_them_as_markup() {
    rustdoc_accepts_the_generated_modules_without_a_warning();
    let page = root().join(
        "target/doc-check/doc/wesley_parley_vous_doc_check/escaped_docs/struct.Described.html",
    );
    let html = std::fs::read_to_string(&page).expect("rustdoc wrote the page");
    let mut docblocks = 0;
    for block in html.split("<div class=\"docblock\">").skip(1) {
        docblocks += 1;
        let block = &block[..block.find("</div>").expect("a docblock ends")];
        for tag in [
            "<h1",
            "<h2",
            "<h3",
            "<h4",
            "<h5",
            "<h6",
            "<ul",
            "<ol",
            "<li",
            "<hr",
            "<pre",
            "<blockquote",
            "<table",
        ] {
            assert!(!block.contains(tag), "{tag} in a description: {block}");
        }
    }
    assert!(docblocks > CASES.len(), "{docblocks} docblocks");
    assert!(html.contains("<a href=\"https://example.com/spec\">"));
}

/// Includes the goldens from outside the package, so a changed golden has to make a build that is
/// already warm fail (finding H-F-1): the package is copied beside copies of the goldens, built,
/// given a golden with a broken link, and built again in the same target directory.
#[test]
fn a_changed_golden_fails_the_doc_check_in_a_warm_target_directory() {
    let root = root();
    let work = root.join("target/warm-doc-check");
    let golden = work.join("crates/wesley-parley-vous/tests/golden");
    let member = work.join("crates/doc-check");
    std::fs::create_dir_all(&golden).expect("directories");
    std::fs::create_dir_all(member.join("src")).expect("directories");
    for name in ["messages.rs", "escaped_docs.rs"] {
        std::fs::copy(
            root.join("crates/wesley-parley-vous/tests/golden")
                .join(name),
            golden.join(name),
        )
        .expect("copies a golden");
    }
    for name in ["Cargo.toml", "build.rs", "src/lib.rs"] {
        let from = root.join("crates/doc-check").join(name);
        if from.exists() {
            std::fs::copy(from, member.join(name)).expect("copies the member");
        }
    }
    std::fs::write(
        work.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/doc-check\"]\nresolver = \"2\"\n",
    )
    .expect("workspace");
    std::fs::copy(root.join("Cargo.lock"), work.join("Cargo.lock")).expect("lockfile");

    let document = || {
        cargo()
            .args(["doc", "--offline", "--no-deps", "--manifest-path"])
            .arg(work.join("Cargo.toml"))
            .env("RUSTDOCFLAGS", "-D warnings")
            .env("CARGO_TARGET_DIR", work.join("target"))
            .output()
            .expect("runs cargo")
    };
    let good = std::fs::read_to_string(golden.join("escaped_docs.rs")).expect("golden");
    let warm = document();
    assert!(warm.status.success(), "{}", stderr(&warm));

    let bad = format!("{good}\n/// The literal [redacted].\npub struct Broken;\n");
    std::fs::write(golden.join("escaped_docs.rs"), bad).expect("golden changed");
    let after = document();
    // Put the good golden back before judging, so a failure leaves nothing broken behind.
    std::fs::write(golden.join("escaped_docs.rs"), good).expect("golden restored");
    assert!(
        !after.status.success(),
        "a changed golden passed in a warm target directory"
    );
    assert!(stderr(&after).contains("redacted"), "{}", stderr(&after));
}
