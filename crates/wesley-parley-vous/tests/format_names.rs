//! The format names the generator accepts (`vocab::FORMAT_NAMES`) are the format names Parley-vous
//! defines in spec §4.7, as its conformance file `conformance/formats/cases.jsonl` lists them
//! (flyingrobots/wesley-parley-vous#31). A failure names each name only one side has.
//!
//! Two comparisons:
//! - against a copy of the file pinned in `tests/fixtures/parley-vous/conformance/formats/`
//!   (`PROVENANCE.md` has the commit and the digest), which runs everywhere;
//! - against the file in a Parley-vous checkout, when `PARLEY_VOUS_DIR` names one. The e2e check
//!   sets it to the checkout it builds. With `PARLEY_VOUS_REQUIRE_CHECKOUT=1` a missing or empty
//!   variable, or a checkout without the file, fails the test instead of skipping it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use wesley_parley_vous::vocab::FORMAT_NAMES;

/// The distinct `format` members of a `cases.jsonl` text.
fn format_names(jsonl: &str) -> BTreeSet<String> {
    jsonl
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let case: serde_json::Value =
                serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {line}"));
            case["format"]
                .as_str()
                .unwrap_or_else(|| panic!("a case without a format: {line}"))
                .to_string()
        })
        .collect()
}

/// `None` when the two agree; otherwise what each side has that the other lacks.
fn drift(generator: &[&str], parley_vous: &BTreeSet<String>) -> Option<String> {
    let generator: BTreeSet<String> = generator.iter().map(ToString::to_string).collect();
    let only_generator: Vec<_> = generator.difference(parley_vous).collect();
    let only_parley_vous: Vec<_> = parley_vous.difference(&generator).collect();
    if only_generator.is_empty() && only_parley_vous.is_empty() {
        return None;
    }
    Some(format!(
        "the generator's format names and Parley-vous's differ. Only in the generator \
         (vocab::FORMAT_NAMES): {only_generator:?}. Only in Parley-vous's conformance/formats/cases.jsonl: {only_parley_vous:?}"
    ))
}

fn assert_same(file: &Path) {
    let names = format_names(&std::fs::read_to_string(file).unwrap_or_else(|e| {
        panic!("{}: {e}", file.display());
    }));
    if let Some(message) = drift(&FORMAT_NAMES, &names) {
        panic!("{message} ({})", file.display());
    }
}

#[test]
fn the_generators_names_equal_the_pinned_conformance_files() {
    assert_same(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/parley-vous/conformance/formats/cases.jsonl"),
    );
}

#[test]
fn the_generators_names_equal_the_checkouts_conformance_file() {
    let required = std::env::var("PARLEY_VOUS_REQUIRE_CHECKOUT").is_ok_and(|v| v == "1");
    let dir = std::env::var_os("PARLEY_VOUS_DIR").filter(|v| !v.is_empty());
    let Some(dir) = dir else {
        assert!(
            !required,
            "PARLEY_VOUS_REQUIRE_CHECKOUT=1, but PARLEY_VOUS_DIR is not set"
        );
        return;
    };
    let file = PathBuf::from(dir).join("conformance/formats/cases.jsonl");
    assert!(
        file.is_file() || !required,
        "{} is not a file",
        file.display()
    );
    if file.is_file() {
        assert_same(&file);
    }
}

#[test]
fn a_name_only_one_side_has_is_named() {
    let theirs = format_names(
        "{\"format\":\"a\",\"valid\":true}\n\n{\"format\":\"b\",\"valid\":false}\n{\"format\":\"a\",\"valid\":false}\n",
    );
    assert_eq!(theirs.len(), 2);
    assert_eq!(drift(&["a", "b"], &theirs), None);
    let removed = drift(&["a"], &theirs).expect("a name removed from the generator");
    assert!(
        removed.contains("Only in the generator (vocab::FORMAT_NAMES): []"),
        "{removed}"
    );
    assert!(removed.contains("cases.jsonl: [\"b\"]"), "{removed}");
    let added = drift(&["a", "b", "c"], &theirs).expect("a name added to the generator");
    assert!(added.contains("FORMAT_NAMES): [\"c\"]"), "{added}");
}
