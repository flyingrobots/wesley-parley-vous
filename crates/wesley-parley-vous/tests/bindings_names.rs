//! What the bindings do with names and declarations a JavaScript object literal or a reader cannot
//! take as they are.

use std::path::Path;

use wesley_parley_vous::{bindings, catalog};

fn render(sdl: &str) -> Result<String, wesley_parley_vous::Error> {
    let ir = wesley_core::lower_schema_sdl(sdl).expect("lowers");
    bindings::render(&catalog(&ir).expect("valid"), "./m")
}

#[test]
fn a_proto_key_is_a_computed_property_not_a_prototype_setter() {
    let sdl = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tool/proto.graphql"),
    )
    .expect("sdl");
    let ts = render(&sdl).expect("renders");
    assert!(ts.contains("[\"__proto__\"]: {"), "{ts}");
    assert!(!ts.contains("    __proto__:"), "{ts}");
}

const HEAD: &str = r#"
type SchemaRef @parley_vous_closed { id: String! version: String! }
"#;

#[test]
fn a_message_without_an_event_is_refused_by_name() {
    let sdl = format!(
        r#"{HEAD}type NoEvent @parley_vous_message(id: "x.none", version: "1.0.0", title: "x none") @parley_vous_open {{
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    );
    let err = render(&sdl).expect_err("refused").to_string();
    assert!(err.contains("NoEvent") && err.contains("event"), "{err}");
}

#[test]
fn an_event_that_is_neither_a_constant_nor_an_enum_is_refused_by_name() {
    let sdl = format!(
        r#"{HEAD}type Free @parley_vous_message(id: "x.free", version: "1.0.0", title: "x free") @parley_vous_open {{
  event: String!
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    );
    let err = render(&sdl).expect_err("refused").to_string();
    assert!(err.contains("Free") && err.contains("event"), "{err}");
}

#[test]
fn an_event_enum_with_no_values_is_an_error_naming_the_message_not_a_panic() {
    let sdl = format!(
        r#"{HEAD}type Empty @parley_vous_message(id: "x.empty", version: "1.0.0", title: "x empty") @parley_vous_open {{
  event: String! @parley_vous_enum(values: [])
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    );
    let ir = wesley_core::lower_schema_sdl(&sdl).expect("lowers");
    // The vocabulary may refuse an empty enum itself; either way no panic, and the name is there.
    match catalog(&ir) {
        Err(e) => assert!(
            e.to_string().contains("Empty") || e.to_string().contains("enum"),
            "{e}"
        ),
        Ok(c) => {
            let err = bindings::render(&c, "./m")
                .expect_err("refused")
                .to_string();
            assert!(err.contains("Empty") && err.contains("event"), "{err}");
        }
    }
}

#[test]
fn every_field_is_read_once_through_the_one_helper() {
    let sdl = format!(
        r#"{HEAD}type Names @parley_vous_message(id: "x.names", version: "1.0.0", title: "x names") @parley_vous_open {{
  event: String! @parley_vous_const(string: "result")
  constructor: String @parley_vous_optional
  files: Int!
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    );
    let ts = render(&sdl).expect("renders");
    assert_eq!(ts.matches("function givenField(").count(), 1, "{ts}");
    assert!(
        ts.contains("const field1 = givenField(fields, \"constructor\");"),
        "{ts}"
    );
    assert!(
        ts.contains("const field2 = givenField(fields, \"files\");"),
        "{ts}"
    );
    assert!(!ts.contains("= fields."), "{ts}");
}

#[test]
fn a_when_rule_that_can_forbid_event_is_refused_naming_the_message_and_the_rule() {
    let when = format!(
        r#"{HEAD}type Gated @parley_vous_message(id: "x.gated", version: "1.0.0", title: "x gated") @parley_vous_open @parley_vous_when(path: ["enabled"], equals: true, guarded: true, require: ["event"], forbidOtherwise: true) {{
  event: String @parley_vous_optional @parley_vous_const(string: "result")
  enabled: Boolean!
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    );
    let err = render(&when).expect_err("refused").to_string();
    assert!(
        err.contains("Gated") && err.contains("@parley_vous_when") && err.contains("event"),
        "{err}"
    );
}

#[test]
fn a_rule_on_other_fields_leaves_event_alone() {
    let sdl = format!(
        r#"{HEAD}type Fine @parley_vous_message(id: "x.fine", version: "1.0.0", title: "x fine") @parley_vous_open @parley_vous_when(path: ["enabled"], equals: true, guarded: true, require: ["marker"], forbidOtherwise: true) {{
  event: String! @parley_vous_const(string: "result")
  enabled: Boolean!
  marker: String @parley_vous_optional
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    );
    render(&sdl).expect("renders");
}

#[test]
fn a_rule_whose_forbidding_branch_cannot_be_reached_is_allowed() {
    // The function always fills "result", so the trigger always holds and `event` is required.
    let sdl = format!(
        r#"{HEAD}type Always @parley_vous_message(id: "x.always", version: "1.0.0", title: "x always") @parley_vous_open @parley_vous_when(path: ["event"], equals: "result", guarded: true, require: ["event"], forbidOtherwise: true) {{
  event: String @parley_vous_optional @parley_vous_const(string: "result")
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    );
    render(&sdl).expect("renders");
    // An enum event the trigger does not cover in every member can reach the forbidding branch.
    let sdl = format!(
        r#"{HEAD}type Some @parley_vous_message(id: "x.some", version: "1.0.0", title: "x some") @parley_vous_open @parley_vous_when(path: ["event"], equals: "a", guarded: true, require: ["event"], forbidOtherwise: true) {{
  event: String @parley_vous_optional @parley_vous_enum(values: ["a", "b"])
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    );
    let err = render(&sdl).expect_err("refused").to_string();
    assert!(
        err.contains("Some") && err.contains("@parley_vous_when"),
        "{err}"
    );
}

fn tool_message(body: &str) -> String {
    format!(
        r#"{HEAD}scalar Int64 @parley_vous_int64
type M @parley_vous_message(id: "x.m", version: "1.0.0", title: "x m") @parley_vous_open {{
{body}
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    )
}

#[test]
fn an_empty_event_name_is_refused_naming_the_message() {
    for event in [
        r#"event: String! @parley_vous_const(string: "")"#,
        r#"event: String! @parley_vous_enum(values: ["a", ""])"#,
    ] {
        let err = render(&tool_message(event))
            .expect_err("refused")
            .to_string();
        assert!(
            err.contains("M") && err.contains("empty") && err.contains("event"),
            "{err}"
        );
    }
}

#[test]
fn a_schema_field_that_is_not_the_message_reference_is_refused() {
    let sdl = format!(
        r#"{HEAD}type M @parley_vous_message(id: "x.m", version: "1.0.0", title: "x m") @parley_vous_open {{
  event: String! @parley_vous_const(string: "result")
  _schema: String!
}}"#
    );
    let err = render(&sdl).expect_err("refused").to_string();
    assert!(err.contains("M") && err.contains("_schema"), "{err}");
}

#[test]
fn a_writer_stamped_field_declared_with_another_type_is_refused_naming_the_field() {
    for (field, name) in [
        ("run: Boolean!", "run"),
        ("seq: String!", "seq"),
        ("t: Boolean!", "t"),
    ] {
        let body = format!("  event: String! @parley_vous_const(string: \"result\")\n  {field}");
        let err = render(&tool_message(&body))
            .expect_err("refused")
            .to_string();
        assert!(
            err.contains("M") && err.contains(&format!("`{name}`")),
            "{err}"
        );
    }
    // A type that admits what the writer stamps is accepted: an unrestricted JSON value does.
    let any = format!(
        r#"{HEAD}scalar JSON @parley_vous_scalar(json: "any")
type M @parley_vous_message(id: "x.m", version: "1.0.0", title: "x m") @parley_vous_open {{
  event: String! @parley_vous_const(string: "result")
  seq: JSON!
  run: JSON!
  t: JSON!
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    );
    render(&any).expect("renders");
    // The types the writer stamps are accepted.
    let body = "  event: String! @parley_vous_const(string: \"result\")\n  run: String!\n  seq: Int!\n  t: Int64!";
    render(&tool_message(body)).expect("renders");
}

#[test]
fn parley_vouss_own_sdl_renders_its_bindings() {
    let sdl = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/parley-vous/parley-vous.graphql"),
    )
    .expect("sdl");
    render(&sdl).expect("renders");
}

#[test]
fn a_constant_or_a_constraint_that_excludes_stamped_values_is_refused() {
    for (field, name) in [
        (r#"seq: Int! @parley_vous_const(int: 42)"#, "seq"),
        (r#"seq: Int! @parley_vous_const(int: 1)"#, "seq"),
        (r#"seq: Int! @parley_vous_maximum(value: 100)"#, "seq"),
        (r#"seq: Int! @parley_vous_minimum(value: 2)"#, "seq"),
        (r#"seq: Int! @parley_vous_not_equal(int: 5)"#, "seq"),
        (r#"seq: Int! @parley_vous_not_equal(int: 1)"#, "seq"),
        (r#"t: Int64! @parley_vous_not_equal(int: 0)"#, "t"),
        (r#"t: Int64! @parley_vous_maximum(value: 100)"#, "t"),
        (r#"run: String! @parley_vous_const(string: "fixed")"#, "run"),
        (r#"run: String! @parley_vous_minLength(value: 5)"#, "run"),
    ] {
        let body = format!("  event: String! @parley_vous_const(string: \"result\")\n  {field}");
        let err = render(&tool_message(&body))
            .expect_err("refused")
            .to_string();
        assert!(
            err.contains("M") && err.contains(&format!("`{name}`")),
            "{field}: {err}"
        );
        // The diagnostic names the range of this field, not a shared one.
        let range = match name {
            "seq" => "stamp any integer from 1 through 2^53 - 1 on a tool line",
            "t" => "stamp any integer from 0 through 2^53 - 1,",
            _ => "stamp any non-empty string,",
        };
        assert!(err.contains(range), "{field}: {err}");
    }
    // What the writer may stamp is all admitted: any non-negative safe integer, any non-empty string.
    let body = "  event: String! @parley_vous_const(string: \"result\")\n  t: Int64! @parley_vous_minimum(value: 0) @parley_vous_maximum(value: 9007199254740991)\n  seq: Int! @parley_vous_minimum(value: 0)\n  run: String! @parley_vous_minLength(value: 1)";
    render(&tool_message(body)).expect("renders");
    // An exclusion outside what the writer stamps admits every stamped value: a tool line's `seq`
    // starts at 1 (the bootstrap is 0) and `t` at 0.
    for field in [
        "seq: Int! @parley_vous_not_equal(int: -1)",
        "seq: Int! @parley_vous_minimum(value: 1)",
        "t: Int64! @parley_vous_not_equal(int: -1)",
        // 0 is never stamped on a tool line's `seq`, but is a possible `t`.
        "seq: Int! @parley_vous_not_equal(int: 0)",
    ] {
        let body = format!("  event: String! @parley_vous_const(string: \"result\")\n  {field}");
        render(&tool_message(&body)).unwrap_or_else(|e| panic!("{field}: {e}"));
    }
}

#[test]
fn a_when_rule_that_can_forbid_a_writer_stamped_field_is_refused() {
    for stamped in ["seq", "t", "run"] {
        let kind = match stamped {
            "seq" => "Int",
            "t" => "Int64",
            _ => "String",
        };
        let sdl = format!(
            r#"{HEAD}scalar Int64 @parley_vous_int64
type Gated @parley_vous_message(id: "x.gated", version: "1.0.0", title: "x gated") @parley_vous_open @parley_vous_when(path: ["enabled"], equals: true, guarded: true, require: ["{stamped}"], forbidOtherwise: true) {{
  event: String! @parley_vous_const(string: "result")
  enabled: Boolean!
  {stamped}: {kind} @parley_vous_optional
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
        );
        let err = render(&sdl).expect_err("refused").to_string();
        assert!(
            err.contains("Gated")
                && err.contains(&format!("`{stamped}`"))
                && err.contains("@parley_vous_when"),
            "{stamped}: {err}"
        );
    }
}

#[test]
fn a_rule_whose_trigger_the_emitter_always_satisfies_is_allowed() {
    // `enabled` is a required constant the function fills, so the trigger always holds and `seq`
    // (stamped by the writer) is always required.
    let rule = |equals: &str| {
        format!(
            r#"{HEAD}type Always @parley_vous_message(id: "x.always", version: "1.0.0", title: "x always") @parley_vous_open @parley_vous_when(path: ["enabled"], equals: {equals}, guarded: true, require: ["seq"], forbidOtherwise: true) {{
  event: String! @parley_vous_const(string: "result")
  enabled: Boolean! @parley_vous_const(bool: true)
  seq: Int @parley_vous_optional
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
        )
    };
    render(&rule("true")).expect("the trigger always holds");
}

#[test]
fn a_when_rule_that_can_forbid_the_schema_stamp_is_refused() {
    let sdl = format!(
        r#"{HEAD}type Gated @parley_vous_message(id: "x.gated", version: "1.0.0", title: "x gated") @parley_vous_open @parley_vous_when(path: ["enabled"], equals: true, guarded: true, require: ["_schema"], forbidOtherwise: true) {{
  event: String! @parley_vous_const(string: "result")
  enabled: Boolean!
  _schema: SchemaRef @parley_vous_optional @parley_vous_message_ref
}}"#
    );
    let err = render(&sdl).expect_err("refused").to_string();
    assert!(
        err.contains("Gated") && err.contains("`_schema`") && err.contains("@parley_vous_when"),
        "{err}"
    );
}

#[test]
fn a_rule_on_an_optional_constant_trigger_is_refused_because_the_caller_can_omit_it() {
    let sdl = format!(
        r#"{HEAD}type Maybe @parley_vous_message(id: "x.maybe", version: "1.0.0", title: "x maybe") @parley_vous_open @parley_vous_when(path: ["enabled"], equals: true, guarded: true, require: ["seq"], forbidOtherwise: true) {{
  event: String! @parley_vous_const(string: "result")
  enabled: Boolean @parley_vous_optional @parley_vous_const(bool: true)
  seq: Int @parley_vous_optional
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    );
    let err = render(&sdl).expect_err("refused").to_string();
    assert!(
        err.contains("Maybe") && err.contains("`seq`") && err.contains("@parley_vous_when"),
        "{err}"
    );
}

fn gated(attrs: &str, body: &str) -> String {
    format!(
        r#"{HEAD}scalar Int64 @parley_vous_int64
type M @parley_vous_message(id: "x.m", version: "1.0.0", title: "x m") {attrs} {{
  event: String! @parley_vous_const(string: "result")
{body}
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    )
}

#[test]
fn a_conditional_constant_on_a_writer_stamped_field_is_refused() {
    let sdl = gated(
        r#"@parley_vous_open @parley_vous_when(path: ["enabled"], equals: true, guarded: true, set: {seq: 42})"#,
        "  enabled: Boolean!\n  seq: Int!",
    );
    let err = render(&sdl).expect_err("refused").to_string();
    assert!(
        err.contains("M") && err.contains("`seq`") && err.contains("@parley_vous_when"),
        "{err}"
    );
}

#[test]
fn a_closed_tool_message_without_the_envelope_keys_is_refused() {
    let sdl = gated("@parley_vous_closed", "");
    let err = render(&sdl).expect_err("refused").to_string();
    assert!(
        err.contains("M") && err.contains("closed") && err.contains("`t`"),
        "{err}"
    );
    // A closed message that declares the whole envelope is fine.
    let full = gated(
        "@parley_vous_closed",
        "  t: Int64!\n  seq: Int!\n  run: String!",
    );
    render(&full).expect("renders");
}

#[test]
fn an_exclusive_rule_between_two_always_supplied_fields_is_refused() {
    let sdl = gated(
        r#"@parley_vous_open @parley_vous_exclusive(fields: ["seq", "run"])"#,
        "  seq: Int @parley_vous_optional\n  run: String @parley_vous_optional",
    );
    let err = render(&sdl).expect_err("refused").to_string();
    assert!(
        err.contains("M") && err.contains("@parley_vous_exclusive") && err.contains("`seq`"),
        "{err}"
    );
    // One caller-controlled field is fine.
    let ok = gated(
        r#"@parley_vous_open @parley_vous_exclusive(fields: ["seq", "note"])"#,
        "  seq: Int @parley_vous_optional\n  note: String @parley_vous_optional",
    );
    render(&ok).expect("renders");
}
