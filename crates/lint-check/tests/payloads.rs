//! The generated payload types (flyingrobots/wesley-parley-vous#35) keep the exact-value rules of a
//! message: an integer beyond 2^53 - 1 round-trips exactly, an absent optional field is written
//! absent and never `null`, a `null` in an optional field the schema types is refused naming the
//! field, and a `null` in an optional field of any JSON value is kept.

use serde_json::{json, Value};
use wesley_parley_vous_lint_check::payloads::StartConfig;

/// 2^53 + 1, which a double cannot hold.
const WIDE: i64 = 9_007_199_254_740_993;

#[test]
fn an_integer_beyond_two_to_the_53_round_trips_exactly() {
    let text = r#"{"tool":"count","budget":9007199254740993,"retries":0}"#;
    let start: StartConfig = serde_json::from_str(text).expect("parses");
    assert_eq!(start.budget, Some(WIDE));
    assert_eq!(serde_json::to_string(&start).expect("writes"), text);
}

#[test]
fn an_absent_optional_field_is_written_absent() {
    let start: StartConfig =
        serde_json::from_value(json!({"tool": "count", "retries": 1})).expect("parses");
    assert_eq!(
        serde_json::to_value(&start).expect("writes"),
        json!({"tool": "count", "retries": 1})
    );
}

#[test]
fn a_null_in_a_typed_optional_field_is_refused_naming_it() {
    let err = serde_json::from_value::<StartConfig>(
        json!({"tool": "count", "retries": 1, "budget": null}),
    )
    .expect_err("null accepted for budget")
    .to_string();
    assert!(
        err.contains("the field `budget` must be absent or not null"),
        "{err}"
    );
}

#[test]
fn a_null_in_an_optional_any_value_field_is_kept() {
    let line = json!({"tool": "count", "retries": 1, "context": null});
    let start: StartConfig = serde_json::from_value(line.clone()).expect("parses");
    assert_eq!(start.context, Some(Value::Null));
    assert_eq!(serde_json::to_value(&start).expect("writes"), line);
}
