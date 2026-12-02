//! An optional field whose schema does not allow `null` refuses an explicit `null`, and names the
//! field; an absent field is `None`. A field whose schema allows `null` keeps it
//! (flyingrobots/wesley-parley-vous#19; owner ruling of 2026-12-02 on flyingrobots/parley-vous#256).

use std::collections::BTreeSet;
use std::path::Path;

use wesley_parley_vous::model::Value;

#[rustfmt::skip]
#[path = "golden/messages.rs"]
#[allow(dead_code)]
mod messages;

use messages::*;

/// Every optional field of Parley-vous's SDL whose schema does not allow `null`, as a type and the
/// field's wire name. `the_table_is_every_such_field_of_the_sdl` holds this list to the SDL.
macro_rules! non_nullable_optional_fields {
    ($($ty:ident, $field:literal;)*) => {
        fn table() -> BTreeSet<(String, String)> {
            [$((stringify!($ty).to_string(), $field.to_string())),*].into_iter().collect()
        }

        #[test]
        fn an_explicit_null_is_refused_naming_the_field() {
            $(
                {
                    let line = format!("{{\"{}\":null}}", $field);
                    let err = serde_json::from_str::<$ty>(&line)
                        .expect_err(&format!("{} accepted null for {}", stringify!($ty), $field))
                        .to_string();
                    assert!(
                        err.contains(&format!("`{}`", $field)) && err.contains("null"),
                        "{}: {err}",
                        stringify!($ty)
                    );
                }
            )*
        }
    };
}

non_nullable_optional_fields! {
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
    Page, "cursor";
    QueryAsker, "cwd";
    QueryAsker, "task";
    QueryBudget, "bytes";
    QueryBudget, "ms";
    ReadQuery, "session";
    ReadQuery, "note";
    ReadQuery, "fold";
    ReadQuery, "records";
    ReceiptHead, "inv";
    ReceiptHead, "session";
    ReceiptHead, "effects";
    ReceiptHead, "redacted";
    ReceiptHead, "dry_run";
    ReceiptInputs, "inv";
    ReceiptStep, "detail";
    RecordRef, "event";
    RecordRef, "t";
    RecordRef, "code";
    RunBootstrap, "inv";
    RunBootstrap, "session";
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
                .filter(|f| !f.required && !matches!(f.value, Value::Any))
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
    let line = r#"{"event":"error","t":1,"seq":3,"run":"r","code":"x.y","problem":"p","measured":null,"_schema":{"id":"parley-vous.error","version":"1.0.0"}}"#;
    let parsed: Error = serde_json::from_str(line).expect("parses");
    assert_eq!(parsed.measured, Some(serde_json::Value::Null));
}
