//! Each optional field of the module for every kind refuses `null`, naming the field, in a line
//! that is otherwise valid, and reads the line without it (flyingrobots/wesley-parley-vous#19).

use serde_json::json;
use wesley_parley_vous_lint_check::optional_kinds::Kinds;

#[test]
fn a_null_in_an_optional_field_of_any_kind_is_refused_naming_it() {
    let fields = [
        "text", "small", "flag", "big", "object", "choice", "color", "list", "nested", "identity",
        "fixed",
    ];
    let control: Kinds = serde_json::from_value(json!({"event": "kinds"})).expect("parses");
    assert_eq!(control.text, None);
    for field in fields {
        let mut line = json!({"event": "kinds"});
        line[field] = serde_json::Value::Null;
        let err = serde_json::from_value::<Kinds>(line)
            .expect_err(&format!("null accepted for {field}"))
            .to_string();
        assert!(
            err.contains(&format!("the field `{field}` must be absent or not null")),
            "{field}: {err}"
        );
    }
}
