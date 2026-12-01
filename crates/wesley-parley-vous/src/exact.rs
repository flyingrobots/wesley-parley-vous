//! This module owns the JSON value that Parley-vous's spec §4.5 rule (A) compares: an exact reader
//! for a JSON text, and the value it reads.
//!
//! RED STUB: the reader is serde_json's, which is what `versions` compares with today. The tests
//! below state rule (A); the green change replaces this body.

/// A JSON text's value, as rule (A) compares it.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "red stub: `versions` reads through it in the green change"
    )
)]
pub(crate) struct Exact(serde_json::Value);

/// Reads one JSON text.
///
/// # Errors
///
/// A message when the text is not one JSON value.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "red stub: `versions` reads through it in the green change"
    )
)]
pub(crate) fn read(text: &str) -> Result<Exact, String> {
    serde_json::from_str(text)
        .map(Exact)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    //! Oracle for every test: Parley-vous spec §4.5 rule (A) at flyingrobots/parley-vous@3c69956,
    //! which compares JSON values as JSON Schema 2020-12 core §4.2.2 defines equality, numbers by
    //! the mathematical value their text states, and refuses a repeated member name.

    use super::read;

    fn same(a: &str, b: &str) -> bool {
        read(a).expect(a) == read(b).expect(b)
    }

    #[test]
    fn one_one_point_zero_and_one_e_zero_are_one_value() {
        assert!(same("1", "1.0"), "1 and 1.0");
        assert!(same("1", "1e0"), "1 and 1e0");
        assert!(same("100", "1E+2"), "100 and 1E+2");
    }

    #[test]
    fn the_integers_either_side_of_two_to_the_sixty_fourth_are_two_values() {
        assert!(!same("18446744073709551616", "18446744073709551617"));
    }

    #[test]
    fn integers_a_double_cannot_tell_apart_are_two_values() {
        assert!(!same("9007199254740992", "9007199254740993"));
    }

    #[test]
    fn decimals_are_compared_by_their_decimal_value() {
        assert!(same("0.1", "0.10"), "0.1 and 0.10");
        assert!(same("0.1", "1e-1"), "0.1 and 1e-1");
        assert!(
            !same("0.1", "0.10000000000000001"),
            "0.1 and 0.10000000000000001"
        );
    }

    #[test]
    fn zero_is_one_value_however_it_is_written() {
        assert!(same("0", "-0"), "0 and -0");
        assert!(same("0", "0.0e7"), "0 and 0.0e7");
    }

    #[test]
    fn a_string_is_its_code_points_however_escaped() {
        assert!(
            same(r#""\u00a7""#, "\"\u{a7}\""),
            "an escaped and a literal section sign"
        );
        assert!(
            same(r#""\ud83d\ude00""#, "\"\u{1f600}\""),
            "a surrogate pair and the literal character"
        );
    }

    #[test]
    fn member_order_is_not_part_of_the_value() {
        assert!(same(r#"{"a":1,"b":[2,3]}"#, r#"{"b":[2,3],"a":1}"#));
    }

    #[test]
    fn a_repeated_member_name_is_refused() {
        let e = read(r#"{"a":1,"a":2}"#).expect_err("refused");
        assert!(e.contains("repeats the member name \"a\""), "{e}");
    }

    #[test]
    fn a_repeated_member_name_in_a_nested_object_is_refused() {
        let e = read(r#"{"p":{"m":1,"m":1}}"#).expect_err("refused");
        assert!(e.contains("repeats the member name \"m\""), "{e}");
    }
}
