//! The schema bundle `parley-vous.schema.json` (flyingrobots/wesley-parley-vous#7): one JSON Schema
//! 2020-12 document embedding every message, which the 2020-12 meta-schema accepts and from which a
//! validator resolves each message by its `$id`. The captured lines are `tests/rust_bindings.rs`'s
//! (real Parley-vous output; see its header for their provenance).

use serde_json::{json, Value};
use wesley_parley_vous::{catalog, json_schema};

const BOOTSTRAP: &str = r#"{"event":"run","t":1795352899887,"seq":0,"run":"01M81NYC9E28S33150VJB8ZP7E","tool":"count","v":"0.1.0","inv":"638c446f866624d00aed41b516d92549f87b0197871ae5db312b7edaa8051a16","paths":{"receipt":"/private/tmp/parley-emit-readme.Ra5U/work/.parley/receipts/01M81NYC9E28S33150VJB8ZP7E.jsonl"},"producer":{"tool":"count","v":"0.1.0","hostname":"localhost"},"_schema":{"id":"parley-vous.run.bootstrap","version":"1.0.0"}}"#;
const HEAD: &str = r#"{"event":"receipt.head","t":1795352899887,"seq":1,"run":"01M81NYC9E28S33150VJB8ZP7E","tool":"count","v":"0.1.0","inv":"638c446f866624d00aed41b516d92549f87b0197871ae5db312b7edaa8051a16","argv":["count","files"],"resolved":{"command":"files","args":[]},"inputs":[],"effects":{"reads":["<cwd>/*"],"writes":[],"network":false,"idempotent":true,"bookkeeping":[{"op":"create","scope":"/private/tmp/parley-emit-readme.Ra5U/work/.parley/receipts/"},{"op":"create","scope":"/private/tmp/parley-emit-readme.Ra5U/work/.parley/.gitignore"},{"op":"delete","scope":"/private/tmp/parley-emit-readme.Ra5U/work/.parley/receipts/"},{"op":"create","scope":"/tmp/parley-emit-readme.Ra5U/state/parley/4b10e884505764fd/receipts/"},{"op":"delete","scope":"/tmp/parley-emit-readme.Ra5U/state/parley/4b10e884505764fd/receipts/"}]},"producer":{"tool":"count","v":"0.1.0","hostname":"localhost"},"_schema":{"id":"parley-vous.receipt.head","version":"1.0.0"}}"#;
const STEP: &str = r#"{"event":"receipt.step","t":1795352899890,"seq":2,"run":"01M81NYC9E28S33150VJB8ZP7E","decision":"counted 2 regular file(s)","because":"directories and special files are not files; only regular files count","detail":{"names":["b.txt","a.txt"]},"producer":{"tool":"count","v":"0.1.0","hostname":"localhost"},"_schema":{"id":"parley-vous.receipt.step","version":"1.0.0"}}"#;
const END: &str = r#"{"event":"end","t":1795352899890,"seq":4,"run":"01M81NYC9E28S33150VJB8ZP7E","status":0,"receipt":"/private/tmp/parley-emit-readme.Ra5U/work/.parley/receipts/01M81NYC9E28S33150VJB8ZP7E.jsonl","redacted":false,"producer":{"tool":"count","v":"0.1.0","hostname":"localhost"},"_schema":{"id":"parley-vous.end","version":"1.0.0"}}"#;

fn parley_vous() -> wesley_parley_vous::model::Catalog {
    let sdl = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/parley-vous/parley-vous.graphql"),
    )
    .expect("sdl");
    let ir = wesley_core::lower_schema_sdl(&sdl).expect("lowers");
    catalog(&ir).expect("valid")
}

/// A validator for the message whose `$id` is `id`, resolved from the bundle alone.
fn resolved(bundle: &Value, id: &str) -> jsonschema::Validator {
    let wrapper = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$ref": id,
        "$defs": { "bundle": bundle }
    });
    jsonschema::draft202012::new(&wrapper).unwrap_or_else(|e| panic!("{id}: {e}"))
}

/// The bundle as a consumer sees it once its root `$id` is gone: only the messages' own `$id`s
/// identify anything. Built here from `json_schema::bundle` with the key removed, so these tests
/// hold for the bundle with and without the root `$id`.
fn rootless() -> Value {
    let mut bundle = json_schema::bundle(&parley_vous());
    bundle.as_object_mut().expect("object").remove("$id");
    bundle
}

#[test]
fn without_a_root_id_every_message_resolves_by_its_id_and_refuses_an_empty_object() {
    let c = parley_vous();
    let bundle = rootless();
    let documents = json_schema::documents(&c);
    assert_eq!(documents.len(), 20);
    for d in documents {
        let id = d.value["$id"].as_str().expect("$id").to_owned();
        assert!(!resolved(&bundle, &id).is_valid(&json!({})), "{id}");
    }
}

#[test]
fn without_a_root_id_real_lines_validate_and_a_broken_one_is_refused() {
    let bundle = rootless();
    for line in [BOOTSTRAP, HEAD, STEP, END] {
        let value: Value = serde_json::from_str(line).expect("json");
        let id = format!(
            "{}{}/{}",
            json_schema::ID_BASE,
            value["_schema"]["id"].as_str().expect("id"),
            value["_schema"]["version"].as_str().expect("version")
        );
        let errors: Vec<String> = resolved(&bundle, &id)
            .iter_errors(&value)
            .map(|e| e.to_string())
            .collect();
        assert!(errors.is_empty(), "{id}: {errors:?}");
    }
    let mut end: Value = serde_json::from_str(END).expect("json");
    end.as_object_mut().expect("object").remove("status");
    let id = format!("{}parley-vous.end/1.0.0", json_schema::ID_BASE);
    assert!(!resolved(&bundle, &id).is_valid(&end));
}

/// Every `$ref` and `$id` in `value`, with where it is.
fn collect(value: &Value, at: &str, refs: &mut Vec<String>, ids: &mut Vec<(String, String)>) {
    match value {
        Value::Object(map) => {
            for (key, member) in map {
                let here = format!("{at}/{key}");
                match (key.as_str(), member) {
                    ("$ref", _) => refs.push(here.clone()),
                    ("$id", Value::String(s)) => ids.push((here.clone(), s.clone())),
                    _ => {}
                }
                collect(member, &here, refs, ids);
            }
        }
        Value::Array(items) => {
            for (i, member) in items.iter().enumerate() {
                collect(member, &format!("{at}/{i}"), refs, ids);
            }
        }
        _ => {}
    }
}

#[test]
fn nothing_in_the_bundle_can_use_a_root_as_a_base_uri() {
    // A root `$id` matters only to a relative reference, or to an embedded `$id` that is itself
    // relative. The bundle holds no `$ref` at all, and every `$id` in it is absolute: a scheme, a
    // host and no fragment.
    let bundle = rootless();
    let (mut refs, mut ids) = (Vec::new(), Vec::new());
    collect(&bundle, "", &mut refs, &mut ids);
    assert!(refs.is_empty(), "$ref in the bundle at {refs:?}");
    assert_eq!(
        ids.len(),
        20,
        "every message has one $id and nothing else has: {ids:?}"
    );
    for (at, id) in ids {
        let rest = id
            .strip_prefix("https://")
            .unwrap_or_else(|| panic!("{at}: {id} is not an absolute https URI"));
        let host = rest.split('/').next().unwrap_or_default();
        assert!(!host.is_empty(), "{at}: {id} has no host");
        assert!(!id.contains('#'), "{at}: {id} has a fragment");
    }
}

#[test]
fn the_bundle_embeds_every_message_schema_unchanged_under_its_id() {
    let c = parley_vous();
    let bundle = json_schema::bundle(&c);
    let defs = bundle["$defs"].as_object().expect("$defs");
    let documents = json_schema::documents(&c);
    assert_eq!(defs.len(), documents.len());
    assert_eq!(defs.len(), 20);
    for d in documents {
        assert_eq!(defs.get(&d.id), Some(&d.value), "{}", d.id);
    }
}

#[test]
fn the_bundle_root_has_no_id_and_holds_only_prose_and_the_messages() {
    // Nothing at the root may constrain or alter a line: only the dialect, prose and $defs.
    let bundle = json_schema::bundle(&parley_vous());
    let keys: Vec<&str> = bundle
        .as_object()
        .expect("object")
        .keys()
        .map(String::as_str)
        .collect();
    let mut keys = keys;
    keys.sort_unstable();
    assert_eq!(keys, ["$defs", "$schema", "description", "title"]);
    assert_eq!(
        bundle["$schema"],
        json!("https://json-schema.org/draft/2020-12/schema")
    );
    // The bundle is packaging: the messages' own `$id`s are its only identities.
    assert!(bundle.get("$id").is_none(), "the bundle has a root $id");
}

#[test]
fn the_bundle_is_valid_under_the_2020_12_meta_schema() {
    let bundle = json_schema::bundle(&parley_vous());
    jsonschema::draft202012::meta::validate(&bundle).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn real_lines_validate_against_their_message_resolved_by_id_from_the_bundle() {
    let bundle = json_schema::bundle(&parley_vous());
    for line in [BOOTSTRAP, HEAD, STEP, END] {
        let value: Value = serde_json::from_str(line).expect("json");
        let id = format!(
            "{}{}/{}",
            json_schema::ID_BASE,
            value["_schema"]["id"].as_str().expect("id"),
            value["_schema"]["version"].as_str().expect("version")
        );
        let v = resolved(&bundle, &id);
        let errors: Vec<String> = v.iter_errors(&value).map(|e| e.to_string()).collect();
        assert!(errors.is_empty(), "{id}: {errors:?}");
    }
}

#[test]
fn every_message_resolves_by_id_from_the_bundle_to_its_own_schema() {
    // All 20, not only the four with captured lines: each $id resolves, and to the message's real
    // schema (it refuses an empty object, which every message's required members exclude).
    let c = parley_vous();
    let bundle = json_schema::bundle(&c);
    let documents = json_schema::documents(&c);
    assert_eq!(documents.len(), 20);
    for d in documents {
        let id = d.value["$id"].as_str().expect("$id").to_owned();
        assert!(!resolved(&bundle, &id).is_valid(&json!({})), "{id}");
    }
}

#[test]
fn a_line_that_breaks_its_message_is_refused_through_the_bundle() {
    // The control: resolution must reach the real schema, not an empty one that accepts anything.
    let bundle = json_schema::bundle(&parley_vous());
    let mut end: Value = serde_json::from_str(END).expect("json");
    end.as_object_mut().expect("object").remove("status");
    let id = format!("{}parley-vous.end/1.0.0", json_schema::ID_BASE);
    assert!(!resolved(&bundle, &id).is_valid(&end));
}

#[test]
fn the_bundle_is_printed_canonically() {
    let c = parley_vous();
    let printed = json_schema::print_bundle(&c);
    let parsed: Value = serde_json::from_str(&printed).expect("json");
    assert_eq!(parsed, json_schema::bundle(&c));
    assert!(printed.ends_with('\n'));
}
