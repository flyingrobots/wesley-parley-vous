//! An optional field of every kind the model has refuses an explicit `null`, not only the kinds
//! Parley-vous's SDL happens to use (flyingrobots/wesley-parley-vous#19, follow-up: a renderer that
//! skipped an optional message reference passed every test). The module for a message with one
//! optional field of each kind is a golden file; `crates/lint-check/tests/optional_kinds.rs`
//! compiles it and reads a `null` into each field.

use std::path::Path;

use serde_json::{json, Value};
use wesley_core::WesleyIR;

/// The optional fields of the message, by wire name, one for each kind the model has.
const KINDS: &[&str] = &[
    "text", "small", "flag", "big", "object", "choice", "color", "list", "nested", "identity",
    "fixed",
];

fn optional(name: &str, base: &str, extra: Value) -> Value {
    json!({ "name": name, "type": { "base": base, "nullable": true, "isList": false },
            "directives": extra })
}

fn kinds() -> Value {
    let mut optional_fields = vec![
        optional("text", "String", json!({ "parley_vous_optional": true })),
        optional("small", "Int", json!({ "parley_vous_optional": true })),
        optional("flag", "Boolean", json!({ "parley_vous_optional": true })),
        optional("big", "Big", json!({ "parley_vous_optional": true })),
        optional("object", "Obj", json!({ "parley_vous_optional": true })),
        optional(
            "choice",
            "String",
            json!({ "parley_vous_optional": true, "parley_vous_enum": { "values": ["a", "b"] } }),
        ),
        optional("color", "Color", json!({ "parley_vous_optional": true })),
        optional("nested", "Inner", json!({ "parley_vous_optional": true })),
        optional(
            "identity",
            "SchemaRef",
            json!({ "parley_vous_optional": true, "parley_vous_message_ref": true }),
        ),
        optional(
            "fixed",
            "String",
            json!({ "parley_vous_optional": true, "parley_vous_const": { "string": "k" } }),
        ),
    ];
    optional_fields.push(json!({ "name": "list",
        "type": { "base": "String", "nullable": true, "isList": true, "listItemNullable": false },
        "directives": { "parley_vous_optional": true } }));
    let mut fields = vec![json!({ "name": "event",
        "type": { "base": "String", "nullable": false, "isList": false },
        "directives": { "parley_vous_const": { "string": "kinds" } } })];
    fields.extend(optional_fields);
    json!({
        "version": "1.0.0",
        "types": [
            { "name": "SchemaRef", "kind": "OBJECT", "directives": { "parley_vous_closed": true }, "fields": [
                { "name": "id", "type": { "base": "String", "nullable": false, "isList": false }, "directives": {} },
                { "name": "version", "type": { "base": "String", "nullable": false, "isList": false }, "directives": {} }
            ] },
            { "name": "Big", "kind": "SCALAR", "directives": { "parley_vous_int64": true }, "fields": [] },
            { "name": "Obj", "kind": "SCALAR", "directives": { "parley_vous_scalar": { "json": "object" } }, "fields": [] },
            { "name": "Color", "kind": "ENUM", "enumValues": ["red", "blue"], "directives": {}, "fields": [] },
            { "name": "Inner", "kind": "OBJECT", "directives": { "parley_vous_open": true }, "fields": [
                { "name": "x", "type": { "base": "String", "nullable": false, "isList": false }, "directives": {} }
            ] },
            { "name": "Kinds", "kind": "OBJECT",
              "directives": { "parley_vous_message": { "id": "parley-vous.kinds", "version": "1.0.0", "title": "parley-vous kinds" }, "parley_vous_open": true },
              "fields": fields }
        ]
    })
}

fn render() -> String {
    let ir: WesleyIR = serde_json::from_value(kinds()).expect("a well-formed IR");
    wesley_parley_vous::rust::render(&wesley_parley_vous::catalog(&ir).expect("valid"))
        .expect("renders")
}

#[test]
fn every_optional_field_has_a_refuser() {
    let module = render();
    for wire in KINDS {
        assert!(
            module.contains(&format!("refuse_null_field(deserializer, \"{wire}\")")),
            "no refuser for {wire} in\n{module}"
        );
    }
}

/// Regenerate with `WESLEY_UPDATE_GOLDEN=1`.
#[test]
fn the_module_matches_its_golden_file() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/optional_kinds.rs");
    let printed = render();
    if std::env::var_os("WESLEY_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &printed).expect("golden written");
    }
    assert_eq!(printed, std::fs::read_to_string(&path).expect("golden"));
}
