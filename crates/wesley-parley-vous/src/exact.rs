//! This module owns the JSON value that Parley-vous's spec §4.5 rule (A) compares, and an exact
//! reader for it.
//!
//! Rule (A) (flyingrobots/parley-vous@3c69956) compares JSON values as JSON Schema 2020-12 core
//! §4.2.2 defines equality: objects by their member names and values, whatever the order; arrays
//! item by item; strings by their code points, however escaped; numbers by the mathematical value
//! their text states, however written. A text that repeats a member name within one object states
//! no single value. serde_json holds a number as a u64, an i64 or an f64, so `1` and `1.0` differ
//! there and `2^64` and `2^64 + 1` do not; this reader holds every number as an exact decimal.

use std::collections::BTreeMap;

/// The deepest nesting the reader accepts. A message schema is far shallower.
const MAX_DEPTH: usize = 256;

/// A JSON text's value, as rule (A) compares it: two values are equal exactly when rule (A) says
/// they are the same value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Exact {
    Null,
    Bool(bool),
    Number(Decimal),
    String(String),
    Array(Vec<Exact>),
    /// Members by name; a name appears once, and their order is not part of the value.
    Object(BTreeMap<String, Exact>),
}

/// A number by its mathematical value: `digits` (ASCII, no leading or trailing zero) times ten to
/// the power `exponent`, negated when `negative`. Equal values therefore have equal fields. Zero
/// has no digits, exponent 0, and is never negative.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Decimal {
    negative: bool,
    digits: Vec<u8>,
    exponent: i64,
}

impl Decimal {
    /// The value of `int.frac × 10^exponent`; `None` when the exponent cannot be held.
    fn new(negative: bool, int: &[u8], frac: &[u8], exponent: i64) -> Option<Self> {
        let mut exponent = exponent.checked_sub(i64::try_from(frac.len()).ok()?)?;
        let mut digits: Vec<u8> = int
            .iter()
            .chain(frac)
            .copied()
            .skip_while(|d| *d == b'0')
            .collect();
        while digits.last() == Some(&b'0') {
            digits.pop();
            exponent = exponent.checked_add(1)?;
        }
        if digits.is_empty() {
            return Some(Self {
                negative: false,
                digits,
                exponent: 0,
            });
        }
        Some(Self {
            negative,
            digits,
            exponent,
        })
    }
}

impl Exact {
    /// The value of a `serde_json` value, read again from its JSON text, so that its numbers are
    /// held exactly as it states them.
    ///
    /// # Errors
    ///
    /// As [`read`]; a `serde_json` value always reads.
    pub(crate) fn of(value: &serde_json::Value) -> Result<Self, String> {
        read(&value.to_string())
    }
}

/// Reads one JSON text (RFC 8259) into its rule (A) value.
///
/// # Errors
///
/// A message naming the byte offset when the text is not one JSON value, when an object repeats a
/// member name, when nesting is deeper than 256, when an exponent does not fit an `i64`, or when a
/// string escapes a lone surrogate (a code point no Rust string holds). Each is refused rather than
/// read approximately.
pub(crate) fn read(text: &str) -> Result<Exact, String> {
    let mut reader = Reader {
        bytes: text.as_bytes(),
        at: 0,
    };
    reader.skip_whitespace();
    let value = reader.value(0)?;
    reader.skip_whitespace();
    if reader.at != reader.bytes.len() {
        return Err(reader.error("text after the value"));
    }
    Ok(value)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn error(&self, what: &str) -> String {
        format!("{what} at byte {}", self.at)
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn value(&mut self, depth: usize) -> Result<Exact, String> {
        if depth > MAX_DEPTH {
            return Err(self.error("nesting deeper than 256"));
        }
        match self.peek() {
            Some(b'{') => self.object(depth),
            Some(b'[') => self.array(depth),
            Some(b'"') => self.string().map(Exact::String),
            Some(b't') => self.literal(b"true", Exact::Bool(true)),
            Some(b'f') => self.literal(b"false", Exact::Bool(false)),
            Some(b'n') => self.literal(b"null", Exact::Null),
            Some(b'-' | b'0'..=b'9') => self.number().map(Exact::Number),
            _ => Err(self.error("no JSON value")),
        }
    }

    fn literal(&mut self, text: &[u8], value: Exact) -> Result<Exact, String> {
        let end = self.at.saturating_add(text.len());
        if self.bytes.get(self.at..end) == Some(text) {
            self.at = end;
            Ok(value)
        } else {
            Err(self.error("an invalid literal"))
        }
    }

    fn object(&mut self, depth: usize) -> Result<Exact, String> {
        self.at += 1;
        let mut members = BTreeMap::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(Exact::Object(members));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(self.error("no member name"));
            }
            let name = self.string()?;
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return Err(self.error("no ':' after a member name"));
            }
            self.at += 1;
            self.skip_whitespace();
            let value = self.value(depth + 1)?;
            if members.contains_key(&name) {
                return Err(self.error(&format!(
                    "the object repeats the member name {name:?}, so the text states no single value (spec §4.5)"
                )));
            }
            members.insert(name, value);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    return Ok(Exact::Object(members));
                }
                _ => return Err(self.error("no ',' or '}' in an object")),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Exact, String> {
        self.at += 1;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.at += 1;
            return Ok(Exact::Array(items));
        }
        loop {
            self.skip_whitespace();
            items.push(self.value(depth + 1)?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b']') => {
                    self.at += 1;
                    return Ok(Exact::Array(items));
                }
                _ => return Err(self.error("no ',' or ']' in an array")),
            }
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.at += 1;
        let mut out = String::new();
        loop {
            let start = self.at;
            while let Some(b) = self.peek() {
                if b == b'"' || b == b'\\' || b < 0x20 {
                    break;
                }
                self.at += 1;
            }
            // The run stops only at ASCII bytes, so it is whole UTF-8 from a `&str`.
            let run = self
                .bytes
                .get(start..self.at)
                .ok_or_else(|| self.error("a string out of range"))?;
            out.push_str(std::str::from_utf8(run).map_err(|e| self.error(&e.to_string()))?);
            match self.peek() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.at += 1;
                    out.push(self.escape()?);
                }
                Some(_) => return Err(self.error("an unescaped control character in a string")),
                None => return Err(self.error("an unterminated string")),
            }
        }
    }

    fn escape(&mut self) -> Result<char, String> {
        let c = self
            .peek()
            .ok_or_else(|| self.error("an unterminated escape"))?;
        self.at += 1;
        Ok(match c {
            b'"' => '"',
            b'\\' => '\\',
            b'/' => '/',
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => return self.unicode_escape(),
            _ => return Err(self.error("an invalid escape")),
        })
    }

    fn unicode_escape(&mut self) -> Result<char, String> {
        let lone = |r: &Self| r.error("a lone surrogate escape, which no string here can hold");
        let high = self.hex4()?;
        let code = if (0xD800..0xDC00).contains(&high) {
            let end = self.at.saturating_add(2);
            if self.bytes.get(self.at..end) != Some(b"\\u".as_slice()) {
                return Err(lone(self));
            }
            self.at = end;
            let low = self.hex4()?;
            if !(0xDC00..0xE000).contains(&low) {
                return Err(lone(self));
            }
            0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00)
        } else if (0xDC00..0xE000).contains(&high) {
            return Err(lone(self));
        } else {
            high
        };
        char::from_u32(code).ok_or_else(|| self.error("an escape that is no code point"))
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let end = self.at.saturating_add(4);
        let hex = self
            .bytes
            .get(self.at..end)
            .filter(|h| h.iter().all(u8::is_ascii_hexdigit))
            .ok_or_else(|| self.error("a \\u escape without four hex digits"))?;
        let text = std::str::from_utf8(hex).map_err(|e| self.error(&e.to_string()))?;
        let value = u32::from_str_radix(text, 16).map_err(|e| self.error(&e.to_string()))?;
        self.at = end;
        Ok(value)
    }

    fn digits(&mut self) -> &'a [u8] {
        let start = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        self.bytes.get(start..self.at).unwrap_or_default()
    }

    fn number(&mut self) -> Result<Decimal, String> {
        let negative = self.peek() == Some(b'-');
        if negative {
            self.at += 1;
        }
        let int = self.digits();
        if int.is_empty() || (int.len() > 1 && int.first() == Some(&b'0')) {
            return Err(self.error("an invalid number"));
        }
        let mut frac: &[u8] = &[];
        if self.peek() == Some(b'.') {
            self.at += 1;
            frac = self.digits();
            if frac.is_empty() {
                return Err(self.error("no digits after a decimal point"));
            }
        }
        let mut exponent: i64 = 0;
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            let negative_exponent = match self.peek() {
                Some(b'-') => {
                    self.at += 1;
                    true
                }
                Some(b'+') => {
                    self.at += 1;
                    false
                }
                _ => false,
            };
            let digits = self.digits();
            if digits.is_empty() {
                return Err(self.error("no digits in an exponent"));
            }
            for d in digits {
                exponent = exponent
                    .checked_mul(10)
                    .and_then(|e| e.checked_add(i64::from(d - b'0')))
                    .ok_or_else(|| self.error("an exponent too large to hold"))?;
            }
            if negative_exponent {
                exponent = -exponent;
            }
        }
        Decimal::new(negative, int, frac, exponent)
            .ok_or_else(|| self.error("an exponent too large to hold"))
    }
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
