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

// ---- the compatibility checker (src/production.rs) ------------------------------------------
//
// Every counterexample the reviews found is here, with positive controls.

fn protocol_message(attrs: &str, body: &str) -> String {
    format!(
        r#"{HEAD}scalar Int64 @parley_vous_int64
type P @parley_vous_message(id: "parley-vous.x", version: "1.0.0", title: "p") {attrs} {{
  event: String! @parley_vous_const(string: "x")
{body}
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    )
}

#[test]
fn a_protocol_message_gets_a_reader_whatever_its_rules_say_of_stamped_fields() {
    // The emit function does not exist for it, so the emitter checks do not apply.
    let sdl = protocol_message(
        r#"@parley_vous_open @parley_vous_when(path: ["enabled"], equals: true, guarded: true, set: {seq: 0})"#,
        "  enabled: Boolean!\n  seq: Int @parley_vous_optional",
    );
    let ts = render(&sdl).expect("renders");
    assert!(ts.contains("function readP("), "{ts}");
    assert!(!ts.contains("function emitP("), "{ts}");
    // Nor does a closed protocol message have to declare the writer's keys.
    render(&protocol_message("@parley_vous_closed", "")).expect("renders");
}

#[test]
fn a_rule_whose_trigger_is_the_stamped_field_it_sets_is_compatible() {
    // The rule fires only when the stamped `seq` is already 42, so every stamp satisfies it.
    let sdl = gated(
        r#"@parley_vous_open @parley_vous_when(path: ["seq"], equals: 42, guarded: true, set: {seq: 42})"#,
        "  seq: Int!",
    );
    render(&sdl).expect("renders");
}

#[test]
fn an_exclusive_rule_counts_required_caller_fields() {
    for (rule_fields, body, refused) in [
        // `seq` is stamped; `note` is on every call.
        (
            r#"["seq", "note"]"#,
            "  seq: Int @parley_vous_optional\n  note: String!",
            true,
        ),
        (
            r#"["seq", "note"]"#,
            "  seq: Int @parley_vous_optional\n  note: String @parley_vous_optional",
            false,
        ),
        (
            r#"["seq", "run"]"#,
            "  seq: Int @parley_vous_optional\n  run: String @parley_vous_optional",
            true,
        ),
        // Two caller fields are the caller's own obligation.
        (r#"["a", "b"]"#, "  a: String!\n  b: String!", false),
    ] {
        let sdl = gated(
            &format!(r#"@parley_vous_open @parley_vous_exclusive(fields: {rule_fields})"#),
            body,
        );
        assert_eq!(render(&sdl).is_err(), refused, "{rule_fields} {body}");
    }
}

#[test]
fn a_closed_message_must_declare_all_four_envelope_keys() {
    let all = "  t: Int64!\n  seq: Int!\n  run: String!";
    render(&gated("@parley_vous_closed", all)).expect("the full envelope renders");
    // `_schema` is the one the vocabulary does not require; the writer adds it all the same.
    let sdl = format!(
        r#"{HEAD}scalar Int64 @parley_vous_int64
type M @parley_vous_message(id: "x.m", version: "1.0.0", title: "x m") @parley_vous_closed {{
  event: String! @parley_vous_const(string: "result")
{all}
}}"#
    );
    let err = render(&sdl).expect_err("refused").to_string();
    assert!(
        err.contains("M") && err.contains("closed") && err.contains("`_schema`"),
        "{err}"
    );
    for omitted in ["t", "seq", "run"] {
        let body: String = all
            .lines()
            .filter(|l| !l.trim_start().starts_with(&format!("{omitted}:")))
            .collect::<Vec<_>>()
            .join("\n");
        let err = render(&gated("@parley_vous_closed", &body))
            .expect_err("refused")
            .to_string();
        assert!(err.contains(&format!("`{omitted}`")), "{omitted}: {err}");
    }
}

#[test]
fn a_rule_that_forbids_a_constant_the_emitter_fills_is_refused() {
    let sdl = gated(
        r#"@parley_vous_open @parley_vous_when(path: ["enabled"], equals: true, guarded: true, require: ["marker"], forbidOtherwise: true)"#,
        "  enabled: Boolean!\n  marker: String! @parley_vous_const(string: \"on\")",
    );
    let err = render(&sdl).expect_err("refused").to_string();
    assert!(
        err.contains("M") && err.contains("`marker`") && err.contains("@parley_vous_when"),
        "{err}"
    );
}

#[test]
fn both_branches_of_a_rule_are_analysed_for_a_stamped_trigger() {
    // `seq` equals 1 on the first tool line only: both branches are reachable. The forbidding
    // branch would forbid `run`, which the writer always stamps.
    let sdl = gated(
        r#"@parley_vous_open @parley_vous_when(path: ["seq"], equals: 1, guarded: true, require: ["run"], forbidOtherwise: true)"#,
        "  seq: Int!\n  run: String @parley_vous_optional",
    );
    let err = render(&sdl).expect_err("refused").to_string();
    assert!(err.contains("`run`"), "{err}");
    // A trigger no stamp can satisfy has no holding branch, so its `set` never applies. `seq` is
    // stamped from 1, so `equals: 0` is unreachable, and `equals: 1` is reached on the first line.
    let rule = |equals: u8| {
        gated(
            &format!(
                r#"@parley_vous_open @parley_vous_when(path: ["seq"], equals: {equals}, guarded: true, set: {{seq: 5}})"#
            ),
            "  seq: Int!",
        )
    };
    render(&rule(0)).expect("no stamp makes the rule fire");
    let err = render(&rule(1)).expect_err("refused").to_string();
    assert!(
        err.contains("`seq`") && err.contains("@parley_vous_when"),
        "{err}"
    );
}

#[test]
fn harmless_constraints_on_stamped_fields_are_compatible() {
    for field in [
        "seq: Int! @parley_vous_not_equal(int: -1)",
        "seq: Int! @parley_vous_not_equal(int: 0)",
        "seq: Int! @parley_vous_minimum(value: 1)",
        "t: Int64! @parley_vous_minimum(value: 0) @parley_vous_maximum(value: 9007199254740991)",
        "run: String! @parley_vous_minLength(value: 1)",
        "seq: JSON!",
    ] {
        let body = format!("  {field}");
        let sdl = gated("@parley_vous_open", &body).replace(
            "scalar Int64 @parley_vous_int64",
            "scalar Int64 @parley_vous_int64\nscalar JSON @parley_vous_scalar(json: \"any\")",
        );
        render(&sdl).unwrap_or_else(|e| panic!("{field}: {e}"));
    }
}

#[test]
fn a_rule_inside_a_supplied_message_reference_type_is_unsupported() {
    let ref_type = r#"type SchemaRef @parley_vous_closed @parley_vous_exclusive(fields: ["id", "version"]) { id: String! version: String! }"#;
    let sdl = format!(
        r#"{ref_type}
type M @parley_vous_message(id: "x.m", version: "1.0.0", title: "x m") @parley_vous_open {{
  event: String! @parley_vous_const(string: "result")
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    );
    let err = render(&sdl).expect_err("refused").to_string();
    assert!(
        err.contains("M")
            && err.contains("unsupported")
            && err.contains("`_schema`")
            && err.contains("SchemaRef"),
        "{err}"
    );
    // The same reference type on a protocol message is read, not emitted.
    let sdl = r#"type SchemaRef @parley_vous_closed @parley_vous_exclusive(fields: ["id", "version"]) { id: String! version: String! }
type P @parley_vous_message(id: "parley-vous.x", version: "1.0.0", title: "p") @parley_vous_open {
  event: String! @parley_vous_const(string: "x")
  _schema: SchemaRef! @parley_vous_message_ref
}"#;
    render(sdl).expect("a reader only");
}

#[test]
fn an_unguarded_trigger_holds_when_an_optional_field_is_absent() {
    // `enabled` is an optional constant `true`: present it equals `true`, absent the unguarded `if`
    // holds too, so the rule always fires and `seq`, which the writer always stamps, is required.
    let rule = |guarded: &str| {
        gated(
            &format!(
                r#"@parley_vous_open @parley_vous_when(path: ["enabled"], equals: true, guarded: {guarded}, require: ["seq"], forbidOtherwise: true)"#
            ),
            "  enabled: Boolean @parley_vous_optional @parley_vous_const(bool: true)\n  seq: Int @parley_vous_optional",
        )
    };
    render(&rule("false")).expect("both ways the rule fires");
    // Guarded, an absent `enabled` takes the forbidding branch.
    let err = render(&rule("true")).expect_err("refused").to_string();
    assert!(
        err.contains("`seq`") && err.contains("@parley_vous_when"),
        "{err}"
    );
}

#[test]
fn a_conditional_assignment_on_a_stamped_field_through_an_optional_trigger_is_refused() {
    // `enabled` is an optional constant `true` and the rule sets the stamped `seq` to 5: a present
    // `true` reaches the holding branch, where the writer stamps any `seq`. (Absence is covered by
    // `an_unguarded_trigger_holds_when_an_optional_field_is_absent`.)
    let sdl = gated(
        r#"@parley_vous_open @parley_vous_when(path: ["enabled"], equals: true, guarded: false, set: {seq: 5})"#,
        "  enabled: Boolean @parley_vous_optional @parley_vous_const(bool: true)\n  seq: Int!",
    );
    let err = render(&sdl).expect_err("refused").to_string();
    assert!(
        err.contains("incompatible") && err.contains("`seq`") && err.contains("@parley_vous_when"),
        "{err}"
    );
}

#[test]
fn a_caller_enum_trigger_keeps_its_finite_domain() {
    let rule = |values: &str| {
        gated(
            r#"@parley_vous_open @parley_vous_when(path: ["mode"], equals: "only", guarded: true, require: ["seq"], forbidOtherwise: true)"#,
            &format!(
                "  mode: String! @parley_vous_enum(values: [{values}])\n  seq: Int @parley_vous_optional"
            ),
        )
    };
    // Every valid call selects the holding branch: `seq` is required there, and the writer stamps it.
    render(&rule(r#""only""#)).expect("the forbidding branch is unreachable");
    // A second value reaches the forbidding branch, which would forbid the stamped `seq`.
    let err = render(&rule(r#""only", "other""#))
        .expect_err("refused")
        .to_string();
    assert!(
        err.contains("`seq`") && err.contains("@parley_vous_when"),
        "{err}"
    );
}

#[test]
fn rules_that_could_not_hold_together_through_a_supplied_field_are_unsupported() {
    // An exclusive rule between the stamped `seq` and `note`, and a `when` that requires `note`
    // whenever `event` is `"result"`: no line passes both, though each alone looks compatible.
    let combined = gated(
        r#"@parley_vous_open @parley_vous_exclusive(fields: ["seq", "note"]) @parley_vous_when(path: ["event"], equals: "result", guarded: true, require: ["note"], forbidOtherwise: false)"#,
        "  seq: Int @parley_vous_optional\n  note: String @parley_vous_optional",
    );
    let err = render(&combined).expect_err("refused").to_string();
    assert!(
        err.contains("unsupported")
            && err.contains("@parley_vous_exclusive")
            && err.contains("@parley_vous_when"),
        "{err}"
    );
    // Each rule alone, and several rules among caller fields, are analysed as before.
    let one = gated(
        r#"@parley_vous_open @parley_vous_exclusive(fields: ["seq", "note"])"#,
        "  seq: Int @parley_vous_optional\n  note: String @parley_vous_optional",
    );
    render(&one).expect("one rule alone");
    let callers = gated(
        r#"@parley_vous_open @parley_vous_exclusive(fields: ["a", "b"]) @parley_vous_when(path: ["a"], equals: "x", guarded: true, require: ["b"], forbidOtherwise: false)"#,
        "  a: String @parley_vous_optional\n  b: String @parley_vous_optional",
    );
    render(&callers).expect("rules among caller fields");
}

#[test]
fn a_nested_rules_targets_are_resolved_in_the_trigger_parent_not_among_the_envelope() {
    // `details.seq` is not the envelope's `seq`: the `when` is about the nested object, so with an
    // exclusive rule among caller fields no rule concerns a supplied field.
    let nested = format!(
        r#"{HEAD}type Details @parley_vous_open {{
  mode: String @parley_vous_optional
  seq: Int @parley_vous_optional
}}
type M @parley_vous_message(id: "x.m", version: "1.0.0", title: "x m") @parley_vous_open @parley_vous_exclusive(fields: ["a", "b"]) @parley_vous_when(path: ["details", "mode"], equals: "x", guarded: true, require: ["seq"], forbidOtherwise: false) {{
  event: String! @parley_vous_const(string: "result")
  a: String @parley_vous_optional
  b: String @parley_vous_optional
  details: Details!
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    );
    render(&nested).expect("the nested rule concerns the nested object only");
    // A nested `set` whose key is the name of an envelope field is still about the nested object.
    let nested_set = format!(
        r#"{HEAD}type Details @parley_vous_open {{
  mode: String @parley_vous_optional
  seq: Int @parley_vous_optional
}}
type M @parley_vous_message(id: "x.m", version: "1.0.0", title: "x m") @parley_vous_open @parley_vous_exclusive(fields: ["a", "b"]) @parley_vous_when(path: ["details", "mode"], equals: "x", guarded: true, set: {{seq: 5}}) {{
  event: String! @parley_vous_const(string: "result")
  a: String @parley_vous_optional
  b: String @parley_vous_optional
  details: Details!
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    );
    render(&nested_set).expect("the nested `set` concerns the nested object only");
    // A rule on a CALLER-owned trigger whose `require` or `set` names the envelope's `seq`, beside
    // another rule, is unsupported: only resolving that one-step target shows it concerns a
    // supplied field.
    for rule in [
        r#"@parley_vous_when(path: ["trigger"], equals: "x", guarded: true, require: ["seq"], forbidOtherwise: false)"#,
        r#"@parley_vous_when(path: ["trigger"], equals: "x", guarded: true, set: {seq: 5})"#,
    ] {
        let envelope = gated(
            &format!(r#"@parley_vous_open @parley_vous_exclusive(fields: ["a", "b"]) {rule}"#),
            "  a: String @parley_vous_optional\n  b: String @parley_vous_optional\n  trigger: String @parley_vous_optional\n  seq: Int @parley_vous_optional",
        );
        let err = render(&envelope).expect_err("refused").to_string();
        assert!(
            err.contains("unsupported") && err.contains("@parley_vous_when"),
            "{rule}: {err}"
        );
    }
}

// ---- CodeRabbit's re-review of 01aef9b -------------------------------------------------------

#[test]
fn an_integer_with_equal_bounds_is_a_fixed_trigger() {
    let rule = |mode: &str| {
        gated(
            r#"@parley_vous_open @parley_vous_when(path: ["mode"], equals: 5, guarded: true, require: ["seq"], forbidOtherwise: true)"#,
            &format!("  mode: {mode}\n  seq: Int @parley_vous_optional"),
        )
    };
    // Every valid call has `mode` 5, so the forbidding branch is unreachable.
    render(&rule(
        "Int! @parley_vous_minimum(value: 5) @parley_vous_maximum(value: 5)",
    ))
    .expect("the trigger always holds");
    // Left out, `mode` reaches the forbidding branch.
    let err = render(&rule(
        "Int @parley_vous_optional @parley_vous_minimum(value: 5) @parley_vous_maximum(value: 5)",
    ))
    .expect_err("refused")
    .to_string();
    assert!(
        err.contains("`seq`") && err.contains("@parley_vous_when"),
        "{err}"
    );
}

#[test]
fn a_one_value_enum_is_fixed_so_a_matching_set_is_compatible() {
    let rule = |values: &str| {
        format!(
            r#"{HEAD}type M @parley_vous_message(id: "x.m", version: "1.0.0", title: "x m") @parley_vous_open @parley_vous_when(path: ["enabled"], equals: true, guarded: true, set: {{event: "result"}}) {{
  event: String! @parley_vous_enum(values: [{values}])
  enabled: Boolean!
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
        )
    };
    render(&rule(r#""result""#)).expect("the event can only be \"result\"");
    let err = render(&rule(r#""result", "other""#))
        .expect_err("refused")
        .to_string();
    assert!(
        err.contains("`event`") && err.contains("@parley_vous_when"),
        "{err}"
    );
}

#[test]
fn an_integer_field_the_reader_can_return_as_a_bigint_is_typed_to_say_so() {
    // `parley-vous/read` returns an integer beyond 2^53 - 1 as a `bigint`: an `Int64` whose bounds
    // do not keep it inside that range is `number | bigint` (the syntax library has no `bigint`
    // keyword; every bigint is assignable to the `BigInt` wrapper interface).
    let types = |field: &str| {
        let sdl = gated("@parley_vous_open", &format!("  {field}"));
        let ir = wesley_core::lower_schema_sdl(&sdl).expect("lowers");
        wesley_parley_vous::typescript::render(&catalog(&ir).expect("valid")).expect("renders")
    };
    assert!(types("amount: Int64!").contains("amount: number | bigint;"));
    assert!(
        types("amount: Int64! @parley_vous_minimum(value: 0)").contains("amount: number | bigint;")
    );
    assert!(types("amount: Int64! @parley_vous_maximum(value: 100)")
        .contains("amount: number | bigint;"));
    assert!(
        types("amount: Int64! @parley_vous_minimum(value: 0) @parley_vous_maximum(value: 9007199254740991)")
            .contains("amount: number;")
    );
    // The same rule for every integer kind: an unbounded `Int` can be read as a bigint too, and a
    // bounded one is a number.
    assert!(types("amount: Int!").contains("amount: number | bigint;"));
    assert!(
        types("amount: Int! @parley_vous_minimum(value: 0)").contains("amount: number | bigint;")
    );
    assert!(
        types("amount: Int! @parley_vous_minimum(value: 0) @parley_vous_maximum(value: 100)")
            .contains("amount: number;")
    );
}

#[test]
fn a_type_named_bigint_renders_beside_the_primitive_keyword() {
    // `bigint` is a keyword, not a name: a type called `BigInt` shadows nothing the module uses.
    let sdl = format!(
        r#"{HEAD}scalar Int64 @parley_vous_int64
type BigInt @parley_vous_open {{ a: String! }}
type M @parley_vous_message(id: "x.m", version: "1.0.0", title: "x m") @parley_vous_open {{
  event: String! @parley_vous_const(string: "result")
  inner: BigInt!
  amount: Int64!
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    );
    let ir = wesley_core::lower_schema_sdl(&sdl).expect("lowers");
    let ts =
        wesley_parley_vous::typescript::render(&catalog(&ir).expect("valid")).expect("renders");
    assert!(ts.contains("export interface BigInt {"), "{ts}");
    assert!(ts.contains("amount: number | bigint;"), "{ts}");
}
