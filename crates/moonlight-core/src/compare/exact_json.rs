//! JSON whose large integers keep every digit.
//!
//! `serde_json` reads an integer outside the 64-bit range as the nearest `f64`,
//! so two different identifiers can become equal. Such an integer is kept as a
//! marked string here, and [`to_string`] writes it as the number it was.

use serde_json::Value;

/// The start of a marked string: a quote and a private-use character, which no
/// real document is expected to start a string with.
const MARK: &str = "\"\u{E000}";

pub(super) fn parse(body: &[u8]) -> serde_json::Result<Value> {
    let value = serde_json::from_slice(body)?;
    match mark_inexact_integers(body) {
        Some(marked) => serde_json::from_str(&marked),
        None => Ok(value),
    }
}

pub(super) fn to_string(value: &Value) -> serde_json::Result<String> {
    let text = serde_json::to_string(value)?;
    Ok(if text.contains(MARK) {
        restore_integers(&text)
    } else {
        text
    })
}

/// The document with every inexact integer replaced, or `None` if it has none.
/// `body` must be valid JSON.
fn mark_inexact_integers(body: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(body).ok()?;
    let mut marked = String::new();
    let mut copied = 0;
    let mut position = 0;
    while position < body.len() {
        match body[position] {
            b'"' => {
                position += 1;
                while body[position] != b'"' {
                    position += if body[position] == b'\\' { 2 } else { 1 };
                }
                position += 1;
            }
            b'-' | b'0'..=b'9' => {
                let start = position;
                while body.get(position).is_some_and(|byte| {
                    matches!(byte, b'0'..=b'9' | b'+' | b'-' | b'.' | b'e' | b'E')
                }) {
                    position += 1;
                }
                let number = &text[start..position];
                if is_inexact_integer(number) {
                    marked.push_str(&text[copied..start]);
                    marked.push_str(MARK);
                    marked.push_str(number);
                    marked.push('"');
                    copied = position;
                }
            }
            _ => position += 1,
        }
    }
    (copied > 0).then(|| marked + &text[copied..])
}

fn is_inexact_integer(number: &str) -> bool {
    // Every integer of up to 18 digits fits into 64 bits.
    number.len() > 18
        && !number.contains(['.', 'e', 'E'])
        && number.parse::<i64>().is_err()
        && number.parse::<u64>().is_err()
        && number
            .parse::<f64>()
            .is_ok_and(|nearest| nearest.to_string() != number)
}

fn restore_integers(text: &str) -> String {
    let mut parts = text.split(MARK);
    let mut restored = parts.next().unwrap_or_default().to_string();
    for part in parts {
        match part.split_once('"') {
            Some((number, rest)) if is_inexact_integer(number) => {
                restored.push_str(number);
                restored.push_str(rest);
            }
            _ => {
                restored.push_str(MARK);
                restored.push_str(part);
            }
        }
    }
    restored
}
