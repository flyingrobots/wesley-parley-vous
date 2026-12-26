//! Parley-vous's vocabulary refuses what it cannot render faithfully. Ported from flyingrobots/parley
//! `scripts/sdl-agreement.test.ts` (SDL-6) at `c80771c`, where the same rules were proven.

use serde_json::{json, Value};
use wesley_core::WesleyIR;
use wesley_parley_vous::{catalog, json_schema};

/// A minimal well-formed IR: one open message with a closed `_schema`.
fn tiny() -> Value {
    json!({
        "version": "1.0.0",
        "types": [
            { "name": "SchemaRef", "kind": "OBJECT", "directives": { "parley_vous_closed": true }, "fields": [
                { "name": "id", "type": { "base": "String", "nullable": false, "isList": false }, "directives": {} },
                { "name": "version", "type": { "base": "String", "nullable": false, "isList": false }, "directives": {} }
            ] },
            { "name": "Tiny", "kind": "OBJECT", "description": "A tiny message.",
              "directives": { "parley_vous_message": { "id": "parley-vous.tiny", "version": "1.0.0", "title": "parley-vous tiny" }, "parley_vous_open": true },
              "fields": [
                { "name": "event", "type": { "base": "String", "nullable": false, "isList": false }, "directives": { "parley_vous_const": { "string": "tiny" } } },
                { "name": "note", "type": { "base": "String", "nullable": true, "isList": false }, "directives": { "parley_vous_optional": true } },
                { "name": "_schema", "type": { "base": "SchemaRef", "nullable": false, "isList": false }, "directives": { "parley_vous_message_ref": true } }
            ] }
        ]
    })
}

fn ir(v: &Value) -> WesleyIR {
    serde_json::from_value(v.clone()).expect("a well-formed IR")
}

fn tiny_type(v: &mut Value) -> &mut Value {
    &mut v["types"][1]
}

fn refusal(v: &Value) -> String {
    match catalog(&ir(v)) {
        Ok(_) => panic!("expected a refusal"),
        Err(e) => e.to_string(),
    }
}

fn schema(v: &Value) -> Value {
    let docs = json_schema::documents(&catalog(&ir(v)).expect("valid"));
    docs.into_iter()
        .find(|d| d.id == "parley-vous.tiny")
        .expect("tiny")
        .value
}

#[test]
fn the_tiny_ir_is_valid_so_each_refusal_below_is_its_one_change() {
    let s = schema(&tiny());
    assert_eq!(s["properties"]["event"], json!({"const": "tiny"}));
    assert_eq!(s["required"], json!(["event", "_schema"]));
    assert_eq!(
        s["properties"]["_schema"]["properties"]["id"],
        json!({"const": "parley-vous.tiny"})
    );
}

#[test]
fn an_unknown_directive() {
    let mut v = tiny();
    tiny_type(&mut v)["fields"][1]["directives"]["parley_vous_maxLenght"] = json!({"value": 3});
    assert!(
        refusal(&v).contains("parley_vous_maxLenght"),
        "{}",
        refusal(&v)
    );
}

#[test]
fn the_old_parley_vocabulary_is_unknown() {
    // Oracle: Parley-vous renamed every directive to @parley_vous_* (flyingrobots/parley-vous#210);
    // an SDL still written in the old @parley_* names is not Parley-vous's vocabulary.
    let mut v = tiny();
    let directives = tiny_type(&mut v)["directives"]
        .as_object_mut()
        .expect("directives");
    directives.remove("parley_vous_open");
    directives.insert("parley_open".into(), json!(true));
    let e = refusal(&v);
    assert!(e.contains("Tiny: unknown directive @parley_open"), "{e}");
}

#[test]
fn the_old_parley_vocabulary_is_unknown_on_a_field() {
    // Oracle: as above (flyingrobots/parley-vous#210). A field still marked with the old
    // @parley_optional is refused by name, not read as optional.
    let mut v = tiny();
    let directives = tiny_type(&mut v)["fields"][1]["directives"]
        .as_object_mut()
        .expect("directives");
    directives.remove("parley_vous_optional");
    directives.insert("parley_optional".into(), json!(true));
    let e = refusal(&v);
    assert!(
        e.contains("Tiny.note: unknown directive @parley_optional"),
        "{e}"
    );
}

#[test]
fn a_nullable_field_not_marked_optional() {
    let mut v = tiny();
    tiny_type(&mut v)["fields"][1]["directives"] = json!({});
    let e = refusal(&v);
    assert!(
        e.contains("Tiny.note") && e.contains("@parley_vous_optional"),
        "{e}"
    );
}

#[test]
fn an_object_type_neither_open_nor_closed() {
    let mut v = tiny();
    tiny_type(&mut v)["directives"]
        .as_object_mut()
        .expect("map")
        .remove("parley_vous_open");
    let e = refusal(&v);
    assert!(
        e.contains("Tiny") && e.contains("@parley_vous_open") && e.contains("@parley_vous_closed"),
        "{e}"
    );
}

#[test]
fn a_rule_naming_a_field_the_type_does_not_have() {
    let mut v = tiny();
    tiny_type(&mut v)["directives"]["parley_vous_exclusive"] = json!({"fields": ["note", "nope"]});
    let e = refusal(&v);
    assert!(
        e.contains("@parley_vous_exclusive") && e.contains("Tiny.nope"),
        "{e}"
    );
}

#[test]
fn an_unknown_argument_on_a_known_directive() {
    let mut v = tiny();
    tiny_type(&mut v)["fields"][1]["directives"]["parley_vous_minLength"] =
        json!({"value": 2, "maximum": 3});
    let e = refusal(&v);
    assert!(
        e.contains("Tiny.note") && e.contains("@parley_vous_minLength") && e.contains("maximum"),
        "{e}"
    );
    tiny_type(&mut v)["fields"][1]["directives"]["parley_vous_minLength"] = json!({"value": 2});
    assert_eq!(schema(&v)["properties"]["note"]["minLength"], 2);
}

#[test]
fn a_field_declared_twice() {
    let mut v = tiny();
    let mut dup = tiny_type(&mut v)["fields"][1].clone();
    dup["directives"] =
        json!({"parley_vous_optional": true, "parley_vous_minLength": {"value": 2}});
    tiny_type(&mut v)["fields"]
        .as_array_mut()
        .expect("fields")
        .insert(0, dup);
    let e = refusal(&v);
    assert!(e.contains("Tiny.note") && e.contains("twice"), "{e}");
}

#[test]
fn a_nested_list_type() {
    let mut v = tiny();
    tiny_type(&mut v)["fields"][1] = json!({ "name": "note", "directives": {},
        "type": { "base": "String", "nullable": false, "isList": true, "listItemNullable": false,
                  "listWrappers": [{ "nullable": false }, { "nullable": false }] } });
    let e = refusal(&v);
    assert!(e.contains("Tiny.note") && e.contains("nested list"), "{e}");
}

#[test]
fn a_list_valued_message_ref() {
    let mut v = tiny();
    tiny_type(&mut v)["fields"][2]["type"] = json!({ "base": "SchemaRef", "nullable": false, "isList": true, "listItemNullable": false });
    let e = refusal(&v);
    assert!(
        e.contains("Tiny._schema") && e.contains("@parley_vous_message_ref") && e.contains("list"),
        "{e}"
    );
}

#[test]
fn a_list_typed_member_of_the_message_reference_type() {
    let mut v = tiny();
    v["types"][0]["fields"][0]["type"] =
        json!({ "base": "String", "nullable": false, "isList": true, "listItemNullable": false });
    let e = refusal(&v);
    assert!(
        e.contains("SchemaRef.id") && e.contains("bare String!"),
        "{e}"
    );
}

#[test]
fn exclusive_over_three_names_which_not_of_all_present_would_under_enforce() {
    let mut v = tiny();
    for n in ["a", "b", "c"] {
        tiny_type(&mut v)["fields"].as_array_mut().expect("fields").push(json!({
            "name": n, "type": { "base": "String", "nullable": true, "isList": false }, "directives": { "parley_vous_optional": true }
        }));
    }
    tiny_type(&mut v)["directives"]["parley_vous_exclusive"] = json!({"fields": ["a", "b"]});
    assert!(catalog(&ir(&v)).is_ok());
    tiny_type(&mut v)["directives"]["parley_vous_exclusive"] = json!({"fields": ["a", "b", "c"]});
    let e = refusal(&v);
    assert!(
        e.contains("@parley_vous_exclusive") && e.contains("Tiny") && e.contains("exactly two"),
        "{e}"
    );
}

/// A message whose optional `detail` object carries a rule on `detail.enabled`.
fn when_ir(rule: &Value) -> Value {
    let mut v = tiny();
    v["types"].as_array_mut().expect("types").push(json!({ "name": "Detail", "kind": "OBJECT", "directives": { "parley_vous_open": true }, "fields": [
        { "name": "enabled", "type": { "base": "Boolean", "nullable": false, "isList": false }, "directives": {} },
        { "name": "reason", "type": { "base": "String", "nullable": true, "isList": false }, "directives": { "parley_vous_optional": true } },
        { "name": "note2", "type": { "base": "String", "nullable": true, "isList": false }, "directives": { "parley_vous_optional": true } }
    ] }));
    tiny_type(&mut v)["fields"].as_array_mut().expect("fields").push(json!({
        "name": "detail", "type": { "base": "Detail", "nullable": true, "isList": false }, "directives": { "parley_vous_optional": true }
    }));
    let mut when = json!({ "path": ["detail", "enabled"], "equals": true, "guarded": true, "forbidOtherwise": true });
    for (k, val) in rule.as_object().expect("rule") {
        when[k] = val.clone();
    }
    tiny_type(&mut v)["directives"]["parley_vous_when"] = when;
    v
}

#[test]
fn a_guarded_forbid_rule_renders_if_then_else_with_the_parent_required() {
    let s = schema(&when_ir(&json!({"require": ["reason"]})));
    assert_eq!(
        s["if"],
        json!({"type": "object", "required": ["detail"], "properties": {"detail": {"type": "object", "required": ["enabled"], "properties": {"enabled": {"const": true}}}}})
    );
    assert_eq!(
        s["then"],
        json!({"type": "object", "properties": {"detail": {"type": "object", "required": ["reason"], "properties": {"reason": {"type": "string"}}}}})
    );
    assert_eq!(
        s["else"],
        json!({"not": {"type": "object", "required": ["detail"], "properties": {"detail": {"type": "object", "required": ["reason"], "properties": {"reason": {"type": "string"}}}}}})
    );
}

#[test]
fn forbid_otherwise_with_two_required_fields_which_not_of_both_would_under_enforce() {
    let e = refusal(&when_ir(&json!({"require": ["reason", "note2"]})));
    assert!(e.contains("forbidOtherwise") && e.contains("one"), "{e}");
}

#[test]
fn a_rule_literal_that_violates_the_fields_own_constraints() {
    let mut v = when_ir(
        &json!({"guarded": true, "forbidOtherwise": false, "set": {"n": -1}, "require": []}),
    );
    v["types"][2]["fields"]
        .as_array_mut()
        .expect("fields")
        .push(json!({
            "name": "n", "type": { "base": "Int", "nullable": true, "isList": false },
            "directives": { "parley_vous_optional": true, "parley_vous_minimum": { "value": 0 } }
        }));
    let e = refusal(&v);
    assert!(
        e.contains("set n") && e.contains("-1") && e.contains("cannot hold"),
        "{e}"
    );
    tiny_type(&mut v)["directives"]["parley_vous_when"]["set"] = json!({"n": 0});
    assert!(catalog(&ir(&v)).is_ok());
}

#[test]
fn an_ir_of_another_version_is_refused() {
    let mut v = tiny();
    v["version"] = json!("2.0.0");
    assert!(refusal(&v).contains("2.0.0"));
}

#[test]
fn a_cycle_of_nested_objects_is_refused_not_recursed() {
    let mut v = tiny();
    v["types"].as_array_mut().expect("types").push(json!({ "name": "Node", "kind": "OBJECT", "directives": { "parley_vous_open": true }, "fields": [
        { "name": "next", "type": { "base": "Node", "nullable": true, "isList": false }, "directives": { "parley_vous_optional": true } }
    ] }));
    tiny_type(&mut v)["fields"].as_array_mut().expect("fields").push(json!({
        "name": "node", "type": { "base": "Node", "nullable": true, "isList": false }, "directives": { "parley_vous_optional": true }
    }));
    let e = refusal(&v);
    assert!(e.contains("Node") && e.contains("cycle"), "{e}");
}

#[test]
fn a_message_id_that_is_not_a_single_path_component_is_refused() {
    for id in ["../victim", "/abs", "a/b", "a\\b", "..", ".", "", ".hidden"] {
        let mut v = tiny();
        tiny_type(&mut v)["directives"]["parley_vous_message"]["id"] = json!(id);
        let e = refusal(&v);
        assert!(e.contains("message id"), "{id:?}: {e}");
    }
}

#[test]
fn two_value_directives_on_one_field_are_refused() {
    let mut v = tiny();
    tiny_type(&mut v)["fields"][0]["directives"]["parley_vous_enum"] = json!({"values": ["b"]});
    let e = refusal(&v);
    assert!(
        e.contains("Tiny.event")
            && e.contains("@parley_vous_const")
            && e.contains("@parley_vous_enum"),
        "{e}"
    );
}

#[test]
fn a_rule_literal_is_measured_in_characters_as_json_schema_does() {
    let mut v = when_ir(
        &json!({"guarded": true, "forbidOtherwise": false, "set": {"label": "\u{1F600}"}, "require": []}),
    );
    v["types"][2]["fields"]
        .as_array_mut()
        .expect("fields")
        .push(json!({
            "name": "label", "type": { "base": "String", "nullable": true, "isList": false },
            "directives": { "parley_vous_optional": true, "parley_vous_minLength": { "value": 2 } }
        }));
    let e = refusal(&v);
    assert!(e.contains("set label") && e.contains("cannot hold"), "{e}");
}

#[test]
fn an_empty_any_non_empty_list_is_refused() {
    let mut v = tiny();
    tiny_type(&mut v)["directives"]["parley_vous_any_non_empty"] = json!({"fields": []});
    let e = refusal(&v);
    assert!(
        e.contains("@parley_vous_any_non_empty") && e.contains("at least one"),
        "{e}"
    );
}

#[test]
fn an_exclusive_rule_naming_one_field_twice_is_refused() {
    let mut v = tiny();
    tiny_type(&mut v)["directives"]["parley_vous_exclusive"] = json!({"fields": ["note", "note"]});
    let e = refusal(&v);
    assert!(
        e.contains("@parley_vous_exclusive") && e.contains("twice"),
        "{e}"
    );
}

#[test]
fn a_when_rule_requiring_one_field_twice_is_refused() {
    let e = refusal(&when_ir(
        &json!({"require": ["reason", "reason"], "forbidOtherwise": false}),
    ));
    assert!(
        e.contains("@parley_vous_when") && e.contains("reason") && e.contains("twice"),
        "{e}"
    );
}

#[test]
fn a_message_version_that_is_not_major_minor_patch_is_refused() {
    // Oracle: spec §4.5 versions every message as MAJOR.MINOR.PATCH.
    let mut v = tiny();
    tiny_type(&mut v)["directives"]["parley_vous_message"]["version"] = json!("1.0");
    let e = refusal(&v);
    assert!(
        e.contains("Tiny: message version \"1.0\" is not MAJOR.MINOR.PATCH"),
        "{e}"
    );
}

#[test]
fn a_message_version_that_would_move_its_id_outside_the_base_is_refused() {
    // Oracle: spec §4.5, as above. The input is the review's probe p3: Parley-vous's own SDL with
    // one message at "../../../evil/1.0.0", whose `$id` would start with the base as a string but
    // resolve outside it.
    let sdl = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/parley-vous/parley-vous.graphql"),
    )
    .expect("fixture");
    let probe = sdl.replacen(
        "id: \"parley-vous.end\", version: \"1.0.0\"",
        "id: \"parley-vous.end\", version: \"../../../evil/1.0.0\"",
        1,
    );
    assert_ne!(probe, sdl, "the probe changes the SDL");
    let ir = wesley_core::lower_schema_sdl(&probe).expect("lowers");
    let e = catalog(&ir).expect_err("refused").to_string();
    assert!(
        e.contains("End: message version \"../../../evil/1.0.0\" is not MAJOR.MINOR.PATCH"),
        "{e}"
    );
}

#[test]
fn foreign_generator_directives_are_ignored() {
    // A unified schema shares one Wesley IR across generators (@wes_table, @cliCommand, etc.);
    // directives outside Parley-vous's namespace must be ignored while unknown @parley_* /
    // @parley_vous_* directives remain refused.
    let mut v = tiny();
    let types = v["types"].as_array_mut().expect("types");
    types.push(json!({
        "name": "AccountSnapshot",
        "kind": "OBJECT",
        "description": null,
        "directives": {
            "wes_table": { "name": "account_snapshot", "strict": true },
            "wes_pk": { "columns": ["id"] }
        },
        "interfaces": [],
        "enumValues": [],
        "fields": [
            {
                "name": "id",
                "description": null,
                "directives": { "wes_pk": true },
                "type": { "base": "String", "nullable": false, "isList": false, "listItemNullable": null }
            }
        ]
    }));
    types.push(json!({
        "name": "AnalyzeArgs",
        "kind": "OBJECT",
        "description": null,
        "directives": {
            "cliCommand": { "name": "analyze" }
        },
        "interfaces": [],
        "enumValues": [],
        "fields": [
            {
                "name": "repo",
                "description": null,
                "directives": { "cliOption": { "long": "repo" } },
                "type": { "base": "String", "nullable": true, "isList": false, "listItemNullable": null }
            }
        ]
    }));
    let ir: wesley_core::WesleyIR = serde_json::from_value(v).expect("valid IR");
    let cat = catalog(&ir).expect("foreign directives are ignored");
    assert_eq!(cat.messages.len(), 1);
}

#[test]
fn repeatable_parley_vous_when_renders_all_of_and_serializes_as_array() {
    let mut v = tiny();
    tiny_type(&mut v)["fields"]
        .as_array_mut()
        .expect("fields")
        .extend([
            json!({ "name": "kind", "type": { "base": "String", "nullable": false, "isList": false }, "directives": { "parley_vous_enum": { "values": ["receipt", "artifact", "defect"] } } }),
            json!({ "name": "copy", "type": { "base": "String", "nullable": true, "isList": false }, "directives": { "parley_vous_optional": true } }),
            json!({ "name": "code", "type": { "base": "String", "nullable": true, "isList": false }, "directives": { "parley_vous_optional": true } }),
            json!({ "name": "id", "type": { "base": "String", "nullable": true, "isList": false }, "directives": { "parley_vous_optional": true } }),
        ]);
    tiny_type(&mut v)["directives"]["parley_vous_when"] = json!([
        { "path": ["kind"], "equals": "receipt", "guarded": true, "require": ["id"] },
        { "path": ["kind"], "equals": "artifact", "guarded": true, "require": ["copy", "id"] },
        { "path": ["kind"], "equals": "defect", "guarded": true, "require": ["code"] },
    ]);

    let cat = catalog(&ir(&v)).expect("repeatable @parley_vous_when is accepted");
    assert_eq!(cat.objects["Tiny"].rules.when.len(), 3);

    let model = serde_json::to_value(&cat).expect("serialises");
    assert_eq!(
        model["objects"]["Tiny"]["rules"]["when"]
            .as_array()
            .expect("array")
            .len(),
        3
    );

    let s = schema(&v);
    assert!(s.get("if").is_none(), "multiple rules live in allOf: {s}");
    let all_of = s["allOf"].as_array().expect("allOf array");
    assert_eq!(all_of.len(), 3);
    assert_eq!(
        all_of[0]["if"]["properties"]["kind"],
        json!({"const": "receipt"})
    );
    assert_eq!(all_of[0]["then"]["required"], json!(["id"]));
    assert_eq!(all_of[1]["then"]["required"], json!(["copy", "id"]));
    assert_eq!(all_of[2]["then"]["required"], json!(["code"]));
}

#[test]
fn invalid_repeated_parley_vous_when_is_still_refused() {
    let mut v = tiny();
    tiny_type(&mut v)["directives"]["parley_vous_when"] = json!([
        { "path": ["event"], "equals": "tiny", "guarded": true, "require": ["note"] },
        { "path": ["event"], "equals": "tiny", "guarded": true, "require": ["missing"] },
    ]);
    let e = refusal(&v);
    assert!(
        e.contains("@parley_vous_when") && e.contains("Tiny.missing"),
        "{e}"
    );
}

#[test]
fn repeated_non_repeatable_directive_is_still_refused() {
    let mut v = tiny();
    tiny_type(&mut v)["directives"]["parley_vous_exclusive"] = json!([
        { "fields": ["event", "note"] },
        { "fields": ["event", "note"] },
    ]);
    let e = refusal(&v);
    assert!(e.contains("@parley_vous_exclusive is repeated"), "{e}");
}
