//! An optional field whose schema does not allow `null` refuses an explicit `null`, and names the
//! field; an absent field is `None`. A field whose schema allows `null` keeps it
//! (flyingrobots/wesley-parley-vous#19; owner ruling of 2026-12-02 on flyingrobots/parley-vous#256).

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{json, Map};
use wesley_parley_vous::model::{Catalog, Object, Value as Model};

// The module names `::alloc::` paths, so a crate that includes it declares `alloc`.
extern crate alloc;

#[rustfmt::skip]
#[path = "golden/messages.rs"]
#[allow(dead_code)]
mod messages;

use messages::*;

fn catalog() -> Catalog {
    let sdl = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/parley-vous/parley-vous.graphql"),
    )
    .expect("sdl");
    let ir = wesley_core::lower_schema_sdl(&sdl).expect("lowers");
    wesley_parley_vous::catalog(&ir).expect("valid")
}

/// The smallest line the types accept: every required field, none of the optional ones.
fn minimal_object(catalog: &Catalog, object: &Object) -> Map<String, serde_json::Value> {
    object
        .fields
        .iter()
        .filter(|f| f.required)
        .map(|f| (f.name.clone(), minimal(catalog, &f.value)))
        .collect()
}

fn minimal(catalog: &Catalog, value: &Model) -> serde_json::Value {
    match value {
        Model::String(_) => json!("x"),
        Model::Integer { .. } => json!(0),
        Model::Boolean => json!(false),
        Model::Any => json!(0),
        Model::JsonObject { .. } => json!({}),
        Model::Const { value } => value.clone(),
        Model::StringEnum { values, .. } => json!(values[0]),
        Model::MessageRef { id, version, .. } => json!({"id": id, "version": version}),
        Model::Object { name, .. } => {
            serde_json::Value::Object(minimal_object(catalog, &catalog.objects[name]))
        }
        Model::List { .. } => json!([]),
    }
}

/// Every optional field of Parley-vous's SDL whose schema does not allow `null`, as a type and the
/// field's wire name. `the_table_is_every_such_field_of_the_sdl` holds this list to the SDL.
macro_rules! non_nullable_optional_fields {
    ($($ty:ident, $field:literal;)*) => {
        fn table() -> BTreeSet<(String, String)> {
            [$((stringify!($ty).to_string(), $field.to_string())),*].into_iter().collect()
        }

        #[test]
        fn an_explicit_null_is_refused_in_an_otherwise_valid_line() {
            let catalog = catalog();
            $(
                {
                    let object = catalog
                        .objects
                        .values()
                        .find(|o| wesley_rust_syntax::naming::type_name(&o.name) == stringify!($ty))
                        .expect("the type is in the SDL");
                    let valid = serde_json::Value::Object(minimal_object(&catalog, object));
                    // Control: without the field the line parses, so what follows is the null's doing.
                    let read = serde_json::from_value::<$ty>(valid.clone());
                    assert!(read.is_ok(), "{}: {read:?}", stringify!($ty));
                    let mut with_null = valid;
                    with_null[$field] = serde_json::Value::Null;
                    let refused = serde_json::from_value::<$ty>(with_null);
                    let err = refused
                        .as_ref()
                        .err()
                        .unwrap_or_else(|| panic!("{} accepted null for {}", stringify!($ty), $field))
                        .to_string();
                    assert!(
                        err.contains(&format!("the field `{}` must be absent or not null", $field)),
                        "{} {}: {err}",
                        stringify!($ty),
                        $field
                    );
                }
            )*
        }
    };
}

non_nullable_optional_fields! {
    DoctorSummary, "capture";
    DoctorSummary, "status";
    Error, "remedy";
    Error, "remedy_target";
    Error, "retryable";
    HeadEffects, "reads";
    HeadEffects, "writes";
    HeadEffects, "network";
    HeadEffects, "idempotent";
    HeadRedacted, "argv";
    HeadRedacted, "resolved";
    HeadRedacted, "env";
    HeadRedacted, "inputs";
    HeadRedacted, "sources";
    InputDescriptor, "from";
    InputDescriptor, "origin";
    InputDescriptor, "role";
    InputDescriptor, "sha256";
    InputDescriptor, "error";
    Lens, "session";
    Lens, "fold";
    Lens, "runs";
    LensAsker, "cwd";
    LensAsker, "task";
    LensBudget, "bytes";
    LensBudget, "ms";
    LensLoss, "folded";
    OccurrenceRef, "seq";
    OutputDescriptor, "bytes";
    OutputDescriptor, "sha256";
    OutputDescriptor, "state";
    Page, "cursor";
    Producer, "instance";
    Producer, "pid";
    QueryAsker, "cwd";
    QueryAsker, "task";
    QueryBudget, "bytes";
    QueryBudget, "ms";
    ReadQuery, "session";
    ReadQuery, "note";
    ReadQuery, "fold";
    ReadQuery, "records";
    ReceiptHead, "inv";
    ReceiptHead, "inv_derivation";
    ReceiptHead, "session";
    ReceiptHead, "triggered_by";
    ReceiptHead, "inputs_complete";
    ReceiptHead, "effects";
    ReceiptHead, "redacted";
    ReceiptHead, "dry_run";
    ReceiptInputs, "inv";
    ReceiptInputs, "inv_derivation";
    ReceiptInputs, "complete";
    ReceiptOutputs, "complete";
    ReceiptStep, "detail";
    RecordRef, "event";
    RecordRef, "t";
    RecordRef, "code";
    RunBootstrap, "inv";
    RunBootstrap, "inv_derivation";
    RunBootstrap, "session";
    RunBootstrap, "triggered_by";
    RunBootstrap, "dry_run";
    RunFolded, "stands_for";
    RunSection, "tool";
    RunSection, "v";
    RunSection, "argv";
    RunSection, "resolved";
    RunSection, "inv";
    RunSection, "outcome";
    RunSection, "reason";
    RunSection, "head";
    RunSection, "folded";
    RunSection, "dropped";
    StartupFailed, "remedy";
    StartupFailed, "remedy_target";
    Warning, "remedy";
    Warning, "remedy_target";
}

#[test]
fn the_table_is_every_such_field_of_the_sdl() {
    let sdl = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/parley-vous/parley-vous.graphql"),
    )
    .expect("sdl");
    let ir = wesley_core::lower_schema_sdl(&sdl).expect("lowers");
    let catalog = wesley_parley_vous::catalog(&ir).expect("valid");
    let from_sdl: BTreeSet<(String, String)> = catalog
        .objects
        .values()
        .flat_map(|o| {
            o.fields
                .iter()
                .filter(|f| !f.required && !matches!(f.value, Model::Any))
                .map(|f| {
                    (
                        wesley_rust_syntax::naming::type_name(&o.name),
                        f.name.clone(),
                    )
                })
        })
        .collect();
    assert_eq!(table(), from_sdl);
}

#[test]
fn an_absent_optional_field_is_none() {
    let effects: HeadEffects = serde_json::from_str("{}").expect("parses");
    assert_eq!(
        (
            effects.reads,
            effects.writes,
            effects.network,
            effects.idempotent
        ),
        (None, None, None, None)
    );
}

#[test]
fn a_field_whose_schema_allows_null_keeps_it() {
    let line = r#"{"event":"error","t":1,"seq":3,"run":"r","code":"x.y","problem":"p","measured":null,"producer":{"tool":"count","v":"0.1.0","hostname":"localhost"},"_schema":{"id":"parley-vous.error","version":"1.0.0"}}"#;
    let parsed: Error = serde_json::from_str(line).expect("parses");
    assert_eq!(parsed.measured, Some(serde_json::Value::Null));
}
