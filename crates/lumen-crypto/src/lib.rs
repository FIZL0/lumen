//! Cryptography for pairing and stream encryption: keys, certificates, AES.
//!
//! Everything here is pure Rust (RustCrypto crates, no OpenSSL). Secrets (the PIN, the AES key, private keys)
//! are never logged: their types print as `[redacted]`.
//!
//! * [`identity`]: the Client's RSA 2048 key and self-signed certificate, generated once and stored.
//! * [`pairing`]: the primitives of the pairing handshake (docs/protocol.md section 2) and a Client-side
//!   [`pairing::ClientPairing`] that walks the four HTTP steps.

pub mod identity;
pub mod pairing;
pub mod private_file;

pub use identity::ClientIdentity;
pub use pairing::{AesKey, ClientPairing, PairingError};

/// Errors from building, parsing or storing keys and certificates.
#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    #[error("RSA key error: {0}")]
    Rsa(#[from] rsa::Error),
    #[error("certificate error: {0}")]
    Certificate(String),
    #[error("key encoding error: {0}")]
    KeyEncoding(String),
    #[error("identity storage error: {0}")]
    Io(#[from] std::io::Error),
}

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {
        assert_eq!(env!("CARGO_PKG_NAME"), "lumen-crypto");
    }
}
