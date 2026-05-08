//! Ed25519 signing/verification.
//!
//! In production the signing key lives in an HSM/KMS. For dev we accept a
//! 32-byte seed via `Ed25519::from_seed_bytes`. Verification only ever needs
//! the public key.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey, SECRET_KEY_LENGTH};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SigningError {
    #[error("invalid signing key length")]
    InvalidKeyLength,
    #[error("invalid signature length")]
    InvalidSignatureLength,
    #[error("verification failed")]
    VerificationFailed,
    #[error("invalid public key")]
    InvalidPublicKey,
}

pub struct Ed25519 {
    key: SigningKey,
}

impl Ed25519 {
    pub fn from_seed_bytes(seed: &[u8]) -> Result<Self, SigningError> {
        if seed.len() != SECRET_KEY_LENGTH {
            return Err(SigningError::InvalidKeyLength);
        }
        let mut s = [0u8; SECRET_KEY_LENGTH];
        s.copy_from_slice(seed);
        Ok(Self { key: SigningKey::from_bytes(&s) })
    }

    pub fn public_key_bytes(&self) -> [u8; 32] {
        self.key.verifying_key().to_bytes()
    }

    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.key.sign(message).to_bytes()
    }

    pub fn verify(public_key: &[u8], message: &[u8], signature: &[u8]) -> Result<(), SigningError> {
        if public_key.len() != 32 {
            return Err(SigningError::InvalidPublicKey);
        }
        if signature.len() != 64 {
            return Err(SigningError::InvalidSignatureLength);
        }
        let mut pk = [0u8; 32];
        pk.copy_from_slice(public_key);
        let vk = VerifyingKey::from_bytes(&pk).map_err(|_| SigningError::InvalidPublicKey)?;
        let mut sig = [0u8; 64];
        sig.copy_from_slice(signature);
        let s = Signature::from_bytes(&sig);
        vk.verify(message, &s).map_err(|_| SigningError::VerificationFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_and_verify() {
        let seed = [7u8; 32];
        let signer = Ed25519::from_seed_bytes(&seed).unwrap();
        let pk = signer.public_key_bytes();
        let msg = b"hello, world";
        let sig = signer.sign(msg);
        Ed25519::verify(&pk, msg, &sig).unwrap();
        assert!(Ed25519::verify(&pk, b"tampered", &sig).is_err());
    }
}
