//! The names the renderer adds beside the types cannot collide with each other, whatever the SDL
//! calls its types and fields (flyingrobots/wesley-parley-vous#19, finding M-F-1: a type `Not` with
//! an optional field `null` once made two `deserialize_not_null`).

use std::collections::BTreeSet;

use serde_json::{json, Value};
use wesley_core::WesleyIR;

/// A message `Not` with an optional string field `null`.
fn awkward() -> Value {
    json!({
        "version": "1.0.0",
        "types": [
            { "name": "SchemaRef", "kind": "OBJECT", "directives": { "parley_vous_closed": true }, "fields": [
                { "name": "id", "type": { "base": "String", "nullable": false, "isList": false }, "directives": {} },
                { "name": "version", "type": { "base": "String", "nullable": false, "isList": false }, "directives": {} }
            ] },
            { "name": "Not", "kind": "OBJECT",
              "directives": { "parley_vous_message": { "id": "parley-vous.not", "version": "1.0.0", "title": "parley-vous not" }, "parley_vous_open": true },
              "fields": [
                { "name": "event", "type": { "base": "String", "nullable": false, "isList": false }, "directives": { "parley_vous_const": { "string": "not" } } },
                { "name": "null", "type": { "base": "String", "nullable": true, "isList": false }, "directives": { "parley_vous_optional": true } },
                { "name": "_schema", "type": { "base": "SchemaRef", "nullable": false, "isList": false }, "directives": { "parley_vous_message_ref": true } }
            ] }
        ]
    })
}

pub fn render() -> String {
    let ir: WesleyIR = serde_json::from_value(awkward()).expect("a well-formed IR");
    wesley_parley_vous::rust::render(&wesley_parley_vous::catalog(&ir).expect("valid"))
        .expect("renders")
}

#[test]
fn no_two_functions_of_the_module_share_a_name() {
    let module = render();
    let file = syn::parse_file(&module).expect("the module parses");
    let mut seen = BTreeSet::new();
    for item in &file.items {
        if let syn::Item::Fn(f) = item {
            assert!(
                seen.insert(f.sig.ident.to_string()),
                "{} is defined twice in\n{module}",
                f.sig.ident
            );
        }
    }
    assert!(seen.len() >= 2, "the helper and the reader: {seen:?}");
}
