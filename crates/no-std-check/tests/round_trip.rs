//! The module that `src/lib.rs` compiled without `std` still reads and writes lines.

use wesley_parley_vous_no_std_check::messages::End;

#[test]
fn a_line_round_trips_through_the_no_std_build() {
    let line = r#"{"event":"end","t":1,"seq":4,"run":"r","status":0,"receipt":"p","redacted":false,"producer":{"tool":"count","v":"0.1.0","hostname":"localhost"},"_schema":{"id":"parley-vous.end","version":"1.0.0"}}"#;
    let end: End = serde_json::from_str(line).expect("parses");
    assert_eq!(end.status, 0);
    assert_eq!(
        serde_json::to_value(&end).expect("serialises"),
        serde_json::from_str::<serde_json::Value>(line).expect("json")
    );
}
