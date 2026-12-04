//! Payload types that are not messages (flyingrobots/wesley-parley-vous#35): `@parley_vous_payload`
//! marks an object type that crosses Parley-vous's bridge (ADR 0001, Decision 1). It has no `event`,
//! no `_schema`, no id and no version, and it is in no `Line` union. The model, and every target,
//! renders a payload-only SDL; the goldens are under `tests/golden/payloads/`, and
//! `crates/lint-check` compiles and round-trips the Rust one. Regenerate the goldens with
//! `WESLEY_UPDATE_GOLDEN=1` and read the diff.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use wesley_core::WesleyIR;
use wesley_parley_vous::{catalog, rust, typescript};

fn manifest() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn golden(name: &str) -> PathBuf {
    manifest().join("tests/golden/payloads").join(name)
}

fn payloads_ir() -> WesleyIR {
    let sdl = std::fs::read_to_string(manifest().join("tests/fixtures/payloads/payloads.graphql"))
        .expect("sdl");
    wesley_core::lower_schema_sdl(&sdl).expect("lowers")
}

fn model() -> Value {
    serde_json::to_value(catalog(&payloads_ir()).expect("valid")).expect("serialises")
}

fn assert_golden(name: &str, printed: &str) {
    let path = golden(name);
    if std::env::var_os("WESLEY_UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("golden directory");
        std::fs::write(&path, printed).expect("golden written");
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}; run with WESLEY_UPDATE_GOLDEN=1", path.display()));
    assert_eq!(printed, expected, "{} differs", path.display());
}

#[test]
fn the_model_lists_each_payload_and_no_message() {
    let model = model();
    assert_eq!(model["messages"], json!([]));
    assert_eq!(
        model["payloads"],
        json!([{ "object": "EmitOutcome" }, { "object": "StartConfig" }])
    );
}

/// The reach rule: a payload, and every object type its fields reference at any depth. `Limit` is
/// reached through a list of `StartConfig`, `StartConfig` is also reached from `EmitOutcome`, and
/// `Unused`, which nothing references and no directive marks, is not in the model.
#[test]
fn a_payload_reaches_the_object_types_it_references_and_nothing_else() {
    let model = model();
    let names: Vec<&str> = model["objects"]
        .as_object()
        .expect("objects")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(names, ["EmitOutcome", "Limit", "StartConfig"]);
}

#[test]
fn a_payload_keeps_its_description() {
    let model = model();
    assert_eq!(
        model["objects"]["StartConfig"]["description"],
        json!("How a run starts.")
    );
}

#[test]
fn the_model_matches_its_golden_file() {
    let printed = wesley_json_schema::to_document_string(&model());
    assert_golden("model.json", &printed);
}

#[test]
fn the_model_of_an_sdl_without_payloads_has_no_payloads_member() {
    let sdl =
        std::fs::read_to_string(manifest().join("tests/fixtures/parley-vous/parley-vous.graphql"))
            .expect("sdl");
    let ir = wesley_core::lower_schema_sdl(&sdl).expect("lowers");
    let model = serde_json::to_value(catalog(&ir).expect("valid")).expect("serialises");
    assert_eq!(model.get("payloads"), None);
}

fn typescript() -> String {
    typescript::render(&catalog(&payloads_ir()).expect("valid")).expect("renders")
}

#[test]
fn the_typescript_module_matches_its_golden_file() {
    assert_golden("payloads.generated.ts", &typescript());
}

/// No `Line` union and no `_schema` identity: a payload is not a message.
#[test]
fn the_typescript_module_declares_no_line_and_no_schema_identity() {
    let ts = typescript();
    assert!(!ts.contains("Line"), "{ts}");
    assert!(!ts.contains("_schema"), "{ts}");
}

/// The exact-value rules of a message hold: an unbounded integer may be a `bigint`, a bounded one
/// is a `number`, an optional field is `?:` and never `null`.
#[test]
fn the_typescript_payload_keeps_the_exact_value_rules() {
    let ts = typescript();
    for needle in [
        "/** How a run starts. */\nexport interface StartConfig {",
        "    budget?: number | bigint;",
        "    retries: number;",
        "    most: number | bigint;",
        "    context?: unknown;",
        "    start?: StartConfig;",
    ] {
        assert!(ts.contains(needle), "missing {needle:?} in\n{ts}");
    }
}

fn rust_module() -> String {
    rust::render(&catalog(&payloads_ir()).expect("valid")).expect("renders")
}

#[test]
fn the_rust_module_matches_its_golden_file() {
    assert_golden("payloads.rs", &rust_module());
}

#[test]
fn the_rust_module_has_no_schema_identity_constants() {
    let module = rust_module();
    assert!(!module.contains("SCHEMA_ID"), "{module}");
    assert!(!module.contains("SCHEMA_VERSION"), "{module}");
    assert!(module.contains("pub struct StartConfig {"), "{module}");
}

fn schema_golden(name: &str) -> Value {
    let path = golden(name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}; run with WESLEY_UPDATE_GOLDEN=1", path.display()));
    serde_json::from_str(&text).expect("json")
}

/// The JSON Schema of a payload carries no identity: no `$id`, and no `_schema` property.
#[test]
fn a_payload_schema_has_no_id_and_no_schema_property() {
    let schema = schema_golden("StartConfig.schema.json");
    assert_eq!(schema.get("$id"), None);
    assert_eq!(schema["properties"].get("_schema"), None);
    assert_eq!(schema["title"], json!("StartConfig"));
}

fn start_config_validator() -> jsonschema::Validator {
    jsonschema::draft202012::new(&schema_golden("StartConfig.schema.json")).expect("compiles")
}

fn start(budget: Option<Value>) -> Value {
    let mut value = json!({ "tool": "count", "retries": 3 });
    if let Some(budget) = budget {
        value["budget"] = budget;
    }
    value
}

/// 2^53 + 1 is a valid budget: an integer beyond a double's exact range is still an integer, as in a
/// message (oracle: the SDL declares `budget` an unbounded `Int64`).
#[test]
fn a_payload_schema_accepts_an_integer_beyond_two_to_the_53() {
    let wide: Value = serde_json::from_str("9007199254740993").expect("a number");
    assert!(start_config_validator().is_valid(&start(Some(wide))));
}

#[test]
fn a_payload_schema_accepts_an_absent_optional_field() {
    assert!(start_config_validator().is_valid(&start(None)));
}

/// `null` is not absence: an optional field the schema types refuses it.
#[test]
fn a_payload_schema_refuses_null_in_an_optional_field() {
    assert!(!start_config_validator().is_valid(&start(Some(Value::Null))));
}

/// A closed payload refuses a member it does not name; an open one keeps it.
#[test]
fn a_closed_payload_schema_refuses_an_unknown_member() {
    let mut value = start(None);
    value["extra"] = json!(1);
    assert!(!start_config_validator().is_valid(&value));
}

fn refusal(sdl: &str) -> String {
    let ir = wesley_core::lower_schema_sdl(sdl).expect("lowers");
    match catalog(&ir) {
        Ok(_) => panic!("expected a refusal of\n{sdl}"),
        Err(e) => e.to_string(),
    }
}

const SCHEMA_REF: &str = "type SchemaRef @parley_vous_closed { id: String! version: String! }\n";

#[test]
fn a_type_that_is_both_a_message_and_a_payload_is_refused() {
    let e = refusal(&format!(
        "{SCHEMA_REF}type Both @parley_vous_message(id: \"x.both\", version: \"1.0.0\", title: \"x both\") @parley_vous_payload @parley_vous_open {{ event: String! @parley_vous_const(string: \"both\") _schema: SchemaRef! @parley_vous_message_ref }}"
    ));
    assert!(
        e.contains("Both: a type is a message or a payload, not both"),
        "{e}"
    );
}

/// The field is not named `_schema`, which a payload may not declare at all, so the reference
/// itself is what is refused.
#[test]
fn a_message_reference_in_a_payload_is_refused() {
    let e = refusal(&format!(
        "{SCHEMA_REF}type P @parley_vous_payload @parley_vous_closed {{ identity: SchemaRef! @parley_vous_message_ref }}"
    ));
    assert!(
        e.contains("P.identity: @parley_vous_message_ref outside a message"),
        "{e}"
    );
}

#[test]
fn a_message_that_nests_a_payload_is_refused() {
    let e = refusal(&format!(
        "{SCHEMA_REF}type P @parley_vous_payload @parley_vous_closed {{ x: String! }}\ntype M @parley_vous_message(id: \"x.m\", version: \"1.0.0\", title: \"x m\") @parley_vous_open {{ event: String! @parley_vous_const(string: \"m\") p: P! _schema: SchemaRef! @parley_vous_message_ref }}"
    ));
    assert!(
        e.contains("M.p: a message cannot nest the payload type P"),
        "{e}"
    );
}

#[test]
fn a_payload_that_nests_a_message_is_refused() {
    let e = refusal(&format!(
        "{SCHEMA_REF}type M @parley_vous_message(id: \"x.m\", version: \"1.0.0\", title: \"x m\") @parley_vous_open {{ event: String! @parley_vous_const(string: \"m\") _schema: SchemaRef! @parley_vous_message_ref }}\ntype P @parley_vous_payload @parley_vous_closed {{ m: M! }}"
    ));
    assert!(e.contains("P.m: a message type M cannot be nested"), "{e}");
}

/// A payload's schema file is `<Type>.schema.json` and a message's `<id>.schema.json`, so one name
/// for both would write one file over the other.
#[test]
fn a_payload_named_like_a_message_id_is_refused() {
    let e = refusal(&format!(
        "{SCHEMA_REF}type M @parley_vous_message(id: \"P\", version: \"1.0.0\", title: \"p\") @parley_vous_open {{ event: String! @parley_vous_const(string: \"m\") _schema: SchemaRef! @parley_vous_message_ref }}\ntype P @parley_vous_payload @parley_vous_closed {{ x: String! }}"
    ));
    assert!(
        e.contains("P: the payload is named like the message id P"),
        "{e}"
    );
}

#[test]
fn the_payload_directive_takes_no_arguments() {
    let e = refusal("type P @parley_vous_payload(id: \"p\") @parley_vous_closed { x: String! }");
    assert!(
        e.contains("P: @parley_vous_payload has no argument id"),
        "{e}"
    );
}

#[test]
fn the_payload_directive_belongs_on_an_object_type_only() {
    let e = refusal(
        "type P @parley_vous_payload @parley_vous_closed { x: String! @parley_vous_payload }",
    );
    assert!(
        e.contains("P.x: @parley_vous_payload does not belong on a field"),
        "{e}"
    );
}

/// With neither a message nor a payload there is nothing to declare, and an empty module would hide
/// an SDL that forgot its directives.
#[test]
fn typescript_refuses_an_sdl_with_no_message_and_no_payload() {
    let ir = wesley_core::lower_schema_sdl("type Unused { x: String! }").expect("lowers");
    let e = typescript::render(&catalog(&ir).expect("valid"))
        .expect_err("nothing to render")
        .to_string();
    assert!(
        e.contains("the SDL declares no message and no payload"),
        "{e}"
    );
}

const MIXED: &str = r#"
type SchemaRef @parley_vous_closed { id: String! version: String! }
type M @parley_vous_message(id: "x.m", version: "1.0.0", title: "x m") @parley_vous_open {
  event: String! @parley_vous_const(string: "m")
  _schema: SchemaRef! @parley_vous_message_ref
}
type P @parley_vous_payload @parley_vous_closed { x: String! }
"#;

/// Beside a message, a payload is still in no `Line`.
#[test]
fn in_an_sdl_with_a_message_line_holds_the_message_and_not_the_payload() {
    let ir = wesley_core::lower_schema_sdl(MIXED).expect("lowers");
    let ts = typescript::render(&catalog(&ir).expect("valid")).expect("renders");
    assert!(ts.contains("export type Line = M;"), "{ts}");
    assert!(ts.contains("export interface P {"), "{ts}");
}

#[test]
fn in_an_sdl_with_a_message_only_the_message_has_schema_constants() {
    let ir = wesley_core::lower_schema_sdl(MIXED).expect("lowers");
    let module = rust::render(&catalog(&ir).expect("valid")).expect("renders");
    assert_eq!(module.matches("pub const SCHEMA_ID").count(), 1, "{module}");
    assert!(module.contains("impl M {"), "{module}");
    assert!(!module.contains("impl P {"), "{module}");
}

#[test]
fn the_header_of_a_mixed_module_names_messages_and_payloads() {
    let ir = wesley_core::lower_schema_sdl(MIXED).expect("lowers");
    let ts = typescript::render(&catalog(&ir).expect("valid")).expect("renders");
    assert!(
        ts.starts_with("/** Parley-vous's message and payload types, generated"),
        "{ts}"
    );
}

/// The bundle is the messages' only: a payload has no `$id` to resolve it by.
#[test]
fn the_bundle_holds_the_message_and_not_the_payload() {
    let ir = wesley_core::lower_schema_sdl(MIXED).expect("lowers");
    let bundle = wesley_parley_vous::json_schema::bundle(&catalog(&ir).expect("valid"));
    let defs: Vec<&str> = bundle["$defs"]
        .as_object()
        .expect("$defs")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(defs, ["x.m"]);
}

/// A payload-only IR as JSON, as `--ir` or stdin delivers it: Wesley lowered nothing, so the type
/// name is whatever the JSON says.
fn raw_payload_ir(name: &str) -> WesleyIR {
    serde_json::from_value(json!({
        "version": "1.0.0",
        "types": [
            { "name": name, "kind": "OBJECT",
              "directives": { "parley_vous_payload": true, "parley_vous_closed": true },
              "fields": [
                { "name": "x", "type": { "base": "String", "nullable": false, "isList": false }, "directives": {} }
            ] }
        ]
    }))
    .expect("a well-formed IR")
}

fn raw_refusal(name: &str) -> String {
    match catalog(&raw_payload_ir(name)) {
        Ok(_) => panic!("expected a refusal of payload {name:?}"),
        Err(e) => e.to_string(),
    }
}

/// A payload's name becomes its schema's file name, so it must be a GraphQL name: one path
/// component that cannot leave `--out` (oracle: the GraphQL Name grammar, `[_A-Za-z][_0-9A-Za-z]*`).
#[test]
fn a_payload_name_that_is_not_a_graphql_name_is_refused() {
    for name in [
        "../escape",
        "/tmp/abs",
        "a/b",
        "a\\b",
        "..",
        "",
        "1st",
        "a-b",
        "a.b",
        "é",
    ] {
        let e = raw_refusal(name);
        assert!(
            e.contains(&format!("payload {name:?} is not a GraphQL name")),
            "{name:?}: {e}"
        );
    }
}

#[test]
fn a_payload_name_that_is_a_graphql_name_is_accepted() {
    for name in ["_", "A", "_a1", "Start_Config9"] {
        assert!(catalog(&raw_payload_ir(name)).is_ok(), "{name:?}");
    }
}

/// On a case-insensitive volume `start.schema.json` and `Start.schema.json` are one file.
#[test]
fn a_payload_named_like_a_message_id_but_for_case_is_refused() {
    let e = refusal(&format!(
        "{SCHEMA_REF}type M @parley_vous_message(id: \"start\", version: \"1.0.0\", title: \"start\") @parley_vous_open {{ event: String! @parley_vous_const(string: \"m\") _schema: SchemaRef! @parley_vous_message_ref }}\ntype Start @parley_vous_payload @parley_vous_closed {{ x: String! }}"
    ));
    assert!(
        e.contains("Start: the payload's schema file Start.schema.json is the message start's file but for case"),
        "{e}"
    );
}

#[test]
fn two_payloads_whose_names_differ_only_in_case_are_refused() {
    let e = refusal(
        "type START @parley_vous_payload @parley_vous_closed { x: String! }\ntype Start @parley_vous_payload @parley_vous_closed { x: String! }",
    );
    assert!(
        e.contains("Start: the payload's schema file Start.schema.json is the payload START's file but for case"),
        "{e}"
    );
}

/// A closed payload of exactly `id` and `version` has the shape of a `_schema` type; reaching it
/// through `@parley_vous_message_ref` is still a message nesting a payload.
#[test]
fn a_message_reference_typed_with_a_payload_is_refused() {
    let e = refusal(
        "type P @parley_vous_payload @parley_vous_closed { id: String! version: String! }\ntype M @parley_vous_message(id: \"x.m\", version: \"1.0.0\", title: \"x m\") @parley_vous_open { event: String! @parley_vous_const(string: \"m\") _schema: P! @parley_vous_message_ref }",
    );
    assert!(
        e.contains("M._schema: a message cannot nest the payload type P"),
        "{e}"
    );
}

/// A payload has no `event` and no `_schema` (ADR 0001, Decision 1), so it declares neither.
#[test]
fn a_payload_that_declares_event_or_schema_is_refused() {
    for field in ["event", "_schema"] {
        let e = refusal(&format!(
            "type P @parley_vous_payload @parley_vous_open {{ {field}: String! }}"
        ));
        assert!(
            e.contains(&format!(
                "P.{field}: a payload has no {field}; it is not a message"
            )),
            "{field}: {e}"
        );
    }
}
