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
fn a_field_is_read_once_and_a_function_is_absent() {
    let sdl = format!(
        r#"{HEAD}type Names @parley_vous_message(id: "x.names", version: "1.0.0", title: "x names") @parley_vous_open {{
  event: String! @parley_vous_const(string: "result")
  constructor: String @parley_vous_optional
  files: Int!
  _schema: SchemaRef! @parley_vous_message_ref
}}"#
    );
    let ts = render(&sdl).expect("renders");
    assert!(!ts.contains("givenField"), "{ts}");
    assert!(ts.contains("const raw1 = fields.constructor;"), "{ts}");
    assert!(
        ts.contains("const field1 = typeof raw1 === \"function\" ||"),
        "{ts}"
    );
    assert!(ts.contains("const raw2 = fields.files;"), "{ts}");
    assert!(ts.contains("const descriptor1 = Object.getOwnPropertyDescriptor(Object.prototype, \"constructor\");"), "{ts}");
    assert!(ts.contains("!Object.hasOwn(fields, \"constructor\") && descriptor1 !== undefined && \"value\" in descriptor1 && descriptor1.value === raw1"), "{ts}");
}
