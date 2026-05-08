//! Cryptographic primitives used by the management plane.
//!
//! Currently routes through `ed25519-dalek` and `sha2`. When the `fips`
//! feature is enabled at build time, this crate will route through the
//! aws-lc-rs FIPS-140-3 validated module — see TODO markers.
//!
//! Security note: every public function is constant-time on secret inputs
//! where it matters. Compare HMACs only via `subtle::ConstantTimeEq`.

pub mod canonical;
pub mod hashing;
pub mod hmac_token;
pub mod sign;

pub use hashing::{sha256_hex, sha256};
pub use hmac_token::{hmac_token_hash, hmac_token_verify};
pub use sign::{Ed25519, SigningError};
