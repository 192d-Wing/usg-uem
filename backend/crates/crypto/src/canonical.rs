//! RFC 8785 canonical JSON (JCS) — minimal implementation.
//!
//! Used to produce a deterministic byte representation of a JSON document
//! before hashing/signing. The output is a UTF-8 string with:
//!   * object keys sorted lexicographically (UTF-16 code units),
//!   * no insignificant whitespace,
//!   * numbers in shortest round-trip form (we delegate to serde_json which
//!     emits canonical decimal for integers within safe range).
//!
//! Limitations for MVP:
//!   * Only correct for object keys that are pure ASCII (sufficient here).
//!   * Numbers are passed through serde_json; full IEEE-754 canonicalization
//!     beyond serde's default is not implemented.

use serde_json::Value;

/// Returns the canonical-JSON byte representation of `value`.
pub fn canonicalize(value: &Value) -> Vec<u8> {
    let mut out = Vec::with_capacity(64);
    write_value(&mut out, value);
    out
}

fn write_value(out: &mut Vec<u8>, v: &Value) {
    match v {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(true) => out.extend_from_slice(b"true"),
        Value::Bool(false) => out.extend_from_slice(b"false"),
        Value::Number(n) => out.extend_from_slice(n.to_string().as_bytes()),
        Value::String(s) => {
            // serde_json's stringification escapes are JSON-compliant.
            let s = serde_json::to_string(s).expect("string serializes");
            out.extend_from_slice(s.as_bytes());
        }
        Value::Array(arr) => {
            out.push(b'[');
            for (i, item) in arr.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_value(out, item);
            }
            out.push(b']');
        }
        Value::Object(map) => {
            // Sort keys by code-unit order. ASCII-only keys: byte order == codepoint order.
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push(b'{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                let ks = serde_json::to_string(k).expect("key serializes");
                out.extend_from_slice(ks.as_bytes());
                out.push(b':');
                write_value(out, &map[*k]);
            }
            out.push(b'}');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keys_are_sorted() {
        let v = json!({ "b": 1, "a": [3, 2, { "z": null, "y": true }] });
        let s = String::from_utf8(canonicalize(&v)).unwrap();
        assert_eq!(s, r#"{"a":[3,2,{"y":true,"z":null}],"b":1}"#);
    }

    #[test]
    fn whitespace_stripped() {
        let v: Value = serde_json::from_str("  { \"a\" :  1  } ").unwrap();
        assert_eq!(String::from_utf8(canonicalize(&v)).unwrap(), r#"{"a":1}"#);
    }
}
