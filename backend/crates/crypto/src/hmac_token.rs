//! HMAC-based token verification used for enrollment tokens.
//!
//! We never store a token's secret directly. We store
//!   stored = HMAC-SHA256(secret, pepper)
//! where `pepper` is a server-wide value (env). This means a database
//! exfiltration alone is insufficient to forge a valid token.

use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

/// Compute the storage hash of an enrollment-token secret.
pub fn hmac_token_hash(pepper: &[u8], secret: &[u8]) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(pepper).expect("HMAC accepts any length");
    mac.update(secret);
    let mut out = [0u8; 32];
    out.copy_from_slice(&mac.finalize().into_bytes());
    out
}

/// Constant-time verification of a presented secret against a stored hash.
pub fn hmac_token_verify(pepper: &[u8], secret: &[u8], stored: &[u8]) -> bool {
    let computed = hmac_token_hash(pepper, secret);
    bool::from(computed.ct_eq(stored))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_roundtrip() {
        let pepper = b"pepper";
        let secret = b"secret-bytes";
        let stored = hmac_token_hash(pepper, secret);
        assert!(hmac_token_verify(pepper, secret, &stored));
        assert!(!hmac_token_verify(pepper, b"different", &stored));
        assert!(!hmac_token_verify(b"wrong-pepper", secret, &stored));
    }
}
