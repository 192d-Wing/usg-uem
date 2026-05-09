//! Agent-side mirror of the canonical-JSON + Ed25519 verify path.
//!
//! Backend signs policy bundles and (TODO: prod) check-in responses.
//! The agent must reproduce RFC 8785-style canonicalization byte-for-byte
//! to verify the signature.

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("invalid signature encoding")]
    BadSignatureEncoding,
    #[error("invalid public key encoding")]
    BadKeyEncoding,
    #[error("signature mismatch")]
    SignatureMismatch,
    #[error("hash mismatch (expected {expected}, got {got})")]
    HashMismatch { expected: String, got: String },
    #[error("canonicalization failed: {0}")]
    Canonicalize(String),
}

/// SHA-256 of `bytes`, returned as lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    hex::encode(h.finalize())
}

/// Verify a SHA-256 hash. `expected_hex` and the computed hash are compared
/// case-insensitively; on mismatch the error carries both for diagnostics.
pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> Result<(), CryptoError> {
    let got = sha256_hex(bytes);
    if got.eq_ignore_ascii_case(expected_hex) {
        Ok(())
    } else {
        Err(CryptoError::HashMismatch {
            expected: expected_hex.to_lowercase(),
            got,
        })
    }
}

/// Canonicalize a `serde_json::Value` per RFC 8785: keys sorted at every
/// object, no insignificant whitespace, numbers in shortest round-trip
/// form. We delegate to `serde_json::to_string` after recursively sorting
/// object keys, which covers the hash-preimage case for our policy bundles.
pub fn canonicalize(value: &serde_json::Value) -> Result<Vec<u8>, CryptoError> {
    fn sort(v: &serde_json::Value) -> serde_json::Value {
        match v {
            serde_json::Value::Object(m) => {
                let mut keys: Vec<&String> = m.keys().collect();
                keys.sort();
                let mut out = serde_json::Map::with_capacity(m.len());
                for k in keys {
                    out.insert(k.clone(), sort(&m[k]));
                }
                serde_json::Value::Object(out)
            }
            serde_json::Value::Array(a) => {
                serde_json::Value::Array(a.iter().map(sort).collect())
            }
            other => other.clone(),
        }
    }
    let sorted = sort(value);
    serde_json::to_vec(&sorted).map_err(|e| CryptoError::Canonicalize(e.to_string()))
}

/// Verify an Ed25519 signature over a canonical JSON document.
/// Both `pubkey_b64` and `sig_b64` are standard base64 (no URL-safe alphabet).
pub fn verify_ed25519_canonical(
    body: &serde_json::Value,
    pubkey_b64: &str,
    sig_b64: &str,
) -> Result<(), CryptoError> {
    use base64::Engine;
    let key_bytes = base64::engine::general_purpose::STANDARD
        .decode(pubkey_b64.trim())
        .map_err(|_| CryptoError::BadKeyEncoding)?;
    let sig_bytes = base64::engine::general_purpose::STANDARD
        .decode(sig_b64.trim())
        .map_err(|_| CryptoError::BadSignatureEncoding)?;

    let key_arr: [u8; 32] = key_bytes
        .try_into()
        .map_err(|_| CryptoError::BadKeyEncoding)?;
    let sig_arr: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| CryptoError::BadSignatureEncoding)?;

    let vk = VerifyingKey::from_bytes(&key_arr).map_err(|_| CryptoError::BadKeyEncoding)?;
    let sig = Signature::from_bytes(&sig_arr);

    let msg = canonicalize(body)?;
    vk.verify(&msg, &sig)
        .map_err(|_| CryptoError::SignatureMismatch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sha256_known_vector() {
        // sha256("abc")
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn canonicalize_sorts_keys_recursively() {
        let v = json!({"b":1,"a":{"y":2,"x":1}});
        assert_eq!(canonicalize(&v).unwrap(), br#"{"a":{"x":1,"y":2},"b":1}"#);
    }

    #[test]
    fn verify_sha256_mismatch_returns_pair() {
        let err = verify_sha256(b"abc", &"f".repeat(64)).unwrap_err();
        match err {
            CryptoError::HashMismatch { expected, got } => {
                assert_eq!(expected, "f".repeat(64));
                assert!(!got.is_empty());
            }
            _ => panic!("wrong variant"),
        }
    }
}
