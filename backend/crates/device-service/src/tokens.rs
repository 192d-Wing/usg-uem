//! Enrollment token format helpers.
//!
//! Wire form: `usg1.<base32(token_id_bytes)>.<base32(secret_bytes)>`.
//! `secret_bytes` is 32 random bytes (256 bits).

use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine;
use rand::RngCore;
use uuid::Uuid;

const PREFIX: &str = "usg1.";

#[derive(Debug, Clone)]
pub struct ParsedToken {
    pub token_id: Uuid,
    pub secret: Vec<u8>,
}

#[derive(Debug, thiserror::Error)]
pub enum TokenParseError {
    #[error("missing prefix")]
    MissingPrefix,
    #[error("malformed token")]
    Malformed,
    #[error("invalid token id")]
    InvalidId,
    #[error("invalid secret length")]
    InvalidSecretLength,
}

/// Generate a fresh enrollment token; returns `(wire, token_id, secret_bytes)`.
pub fn generate(token_id: Uuid) -> (String, Uuid, [u8; 32]) {
    let mut secret = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut secret);
    let wire = format!(
        "{}{}.{}",
        PREFIX,
        B64.encode(token_id.as_bytes()),
        B64.encode(secret),
    );
    (wire, token_id, secret)
}

pub fn parse(wire: &str) -> Result<ParsedToken, TokenParseError> {
    let body = wire.strip_prefix(PREFIX).ok_or(TokenParseError::MissingPrefix)?;
    let mut parts = body.split('.');
    let id_b64 = parts.next().ok_or(TokenParseError::Malformed)?;
    let secret_b64 = parts.next().ok_or(TokenParseError::Malformed)?;
    if parts.next().is_some() {
        return Err(TokenParseError::Malformed);
    }
    let id_bytes = B64.decode(id_b64).map_err(|_| TokenParseError::InvalidId)?;
    if id_bytes.len() != 16 {
        return Err(TokenParseError::InvalidId);
    }
    let mut id = [0u8; 16];
    id.copy_from_slice(&id_bytes);
    let secret = B64
        .decode(secret_b64)
        .map_err(|_| TokenParseError::InvalidSecretLength)?;
    if secret.len() != 32 {
        return Err(TokenParseError::InvalidSecretLength);
    }
    Ok(ParsedToken {
        token_id: Uuid::from_bytes(id),
        secret,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let id = Uuid::new_v4();
        let (wire, parsed_id, secret) = generate(id);
        let p = parse(&wire).unwrap();
        assert_eq!(p.token_id, parsed_id);
        assert_eq!(p.secret, secret);
    }

    #[test]
    fn rejects_bad_prefix() {
        assert!(parse("foo.AAA.BBB").is_err());
    }
}
