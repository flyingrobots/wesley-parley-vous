//! `@parley_vous_format(name:)` accepts seven names and renders them as JSON Schema `format`; no
//! regular expression is accepted anywhere (owner decision of 2026-12-02): `@parley_vous_pattern`
//! is refused and names its replacement.

use std::path::Path;

use serde_json::{json, Value};
use wesley_core::WesleyIR;
use wesley_parley_vous::{catalog, json_schema, rust, typescript};

const NAMES: [&str; 7] = [
    "parley-vous-sha256",
    "parley-vous-code",
    "parley-vous-startup-code",
    "parley-vous-semver",
    "parley-vous-absolute-path",
    "parley-vous-relative-path",
    "json-pointer",
];

fn fixture() -> wesley_parley_vous::model::Catalog {
    let sdl = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/formats/formats.graphql"),
    )
    .expect("sdl");
    catalog(&wesley_core::lower_schema_sdl(&sdl).expect("lowers")).expect("valid")
}

fn schema() -> Value {
    json_schema::documents(&fixture())
        .into_iter()
        .find(|d| d.id == "parley-vous.formats")
        .expect("formats")
        .value
}

#[test]
fn each_of_the_seven_names_is_rendered_as_a_format() {
    let s = schema();
    let props = &s["properties"];
    assert_eq!(props["release"]["format"], "parley-vous-semver");
    assert_eq!(props["digest"]["format"], "parley-vous-sha256");
    assert_eq!(props["code"]["format"], "parley-vous-code");
    assert_eq!(props["startup"]["format"], "parley-vous-startup-code");
    assert_eq!(props["where"]["format"], "parley-vous-absolute-path");
    assert_eq!(props["within"]["format"], "parley-vous-relative-path");
    assert_eq!(props["pointer"]["format"], "json-pointer");
    assert_eq!(
        props["paths"]["items"]["format"],
        "parley-vous-relative-path"
    );
}

#[test]
fn the_fixture_uses_every_name_and_no_pattern() {
    let text = serde_json::to_string(&schema()).expect("json");
    for name in NAMES {
        assert!(
            text.contains(&format!("\"format\":\"{name}\"")),
            "{name} is not used in {text}"
        );
    }
    assert!(!text.contains("pattern"), "{text}");
}

#[test]
fn a_format_adds_no_type_constraint_in_any_renderer() {
    let c = fixture();
    let module = rust::render(&c).expect("renders");
    assert!(
        module.contains("pub digest: ::alloc::string::String,"),
        "{module}"
    );
    assert!(module.contains("pub within: ::core::option::Option<::alloc::string::String>"));
    let ts = typescript::render(&c).expect("renders");
    assert!(ts.contains("digest: string"), "{ts}");
    let model = serde_json::to_string(&c).expect("model");
    assert!(
        model.contains("\"format\":\"parley-vous-sha256\""),
        "{model}"
    );
}

fn tiny(directives: Value) -> WesleyIR {
    serde_json::from_value(json!({
        "version": "1.0.0",
        "types": [
            { "name": "SchemaRef", "kind": "OBJECT", "directives": { "parley_vous_closed": true }, "fields": [
                { "name": "id", "type": { "base": "String", "nullable": false, "isList": false }, "directives": {} },
                { "name": "version", "type": { "base": "String", "nullable": false, "isList": false }, "directives": {} }
            ] },
            { "name": "Tiny", "kind": "OBJECT",
              "directives": { "parley_vous_message": { "id": "parley-vous.tiny", "version": "1.0.0", "title": "parley-vous tiny" }, "parley_vous_open": true },
              "fields": [
                { "name": "event", "type": { "base": "String", "nullable": false, "isList": false }, "directives": { "parley_vous_const": { "string": "tiny" } } },
                { "name": "text", "type": { "base": "String", "nullable": false, "isList": false }, "directives": directives },
                { "name": "_schema", "type": { "base": "SchemaRef", "nullable": false, "isList": false }, "directives": { "parley_vous_message_ref": true } }
            ] }
        ]
    }))
    .expect("a well-formed IR")
}

fn refusal(directives: Value) -> String {
    match catalog(&tiny(directives)) {
        Ok(_) => panic!("expected a refusal"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn another_name_is_refused_naming_it_and_the_seven() {
    for name in ["json-pointers", "uri", "", "Parley-vous-sha256"] {
        let e = refusal(json!({ "parley_vous_format": { "name": name } }));
        assert!(e.starts_with("Parley-vous vocabulary:"), "{e}");
        assert!(
            e.contains("Tiny.text") && e.contains("parley_vous_format"),
            "{e}"
        );
        for known in NAMES {
            assert!(e.contains(known), "{e}");
        }
        assert!(e.contains(&format!("{name:?}")), "{e}");
    }
}

#[test]
fn each_of_the_seven_names_is_accepted() {
    for name in NAMES {
        assert!(catalog(&tiny(json!({ "parley_vous_format": { "name": name } }))).is_ok());
    }
}

#[test]
fn the_pattern_directive_is_refused_naming_its_replacement() {
    let e = refusal(json!({ "parley_vous_pattern": { "regex": "^a$" } }));
    assert!(e.starts_with("Parley-vous vocabulary:"), "{e}");
    assert!(
        e.contains("Tiny.text") && e.contains("@parley_vous_pattern"),
        "{e}"
    );
    assert!(
        e.contains("@parley_vous_format") && e.contains("no regular expression"),
        "{e}"
    );
    assert!(!e.contains("unknown directive"), "{e}");
}

/// A message whose optional `detail` carries a rule on `detail.kind`, a field with a format.
fn when_on_a_formatted_field(rule: Value) -> WesleyIR {
    let mut ir = serde_json::to_value(tiny(json!({}))).expect("ir");
    let string =
        |nullable: bool| json!({ "base": "String", "nullable": nullable, "isList": false });
    ir["types"].as_array_mut().expect("types").push(json!({
        "name": "Detail", "kind": "OBJECT", "directives": { "parley_vous_open": true }, "fields": [
            { "name": "kind", "type": string(false), "directives": { "parley_vous_format": { "name": "parley-vous-code" } } },
            { "name": "reason", "type": string(true), "directives": { "parley_vous_optional": true, "parley_vous_format": { "name": "parley-vous-code" } } }
        ]
    }));
    ir["types"][1]["fields"]
        .as_array_mut()
        .expect("fields")
        .push(json!({
            "name": "detail", "type": { "base": "Detail", "nullable": true, "isList": false },
            "directives": { "parley_vous_optional": true }
        }));
    ir["types"][1]["directives"]["parley_vous_when"] = rule;
    serde_json::from_value(ir).expect("a well-formed IR")
}

/// The generator does not check a rule's literal against a format: the Parley-vous core checks
/// formats, and the generator has no regular expression to do it with.
#[test]
fn a_rule_may_compare_a_formatted_field_to_a_literal() {
    let equals = json!({ "path": ["detail", "kind"], "equals": "input.missing", "guarded": true,
                         "require": ["reason"], "forbidOtherwise": true });
    assert!(catalog(&when_on_a_formatted_field(equals)).is_ok());
    let set = json!({ "path": ["detail", "kind"], "equals": "input.missing", "guarded": true,
                      "forbidOtherwise": false, "set": { "reason": "input.missing" }, "require": [] });
    let rendered = catalog(&when_on_a_formatted_field(set))
        .expect("a literal is not checked against a format");
    let s = json_schema::documents(&rendered)
        .into_iter()
        .find(|d| d.id == "parley-vous.tiny")
        .expect("tiny")
        .value;
    assert_eq!(
        s["then"]["properties"]["detail"]["properties"]["reason"]["const"],
        "input.missing"
    );
}
