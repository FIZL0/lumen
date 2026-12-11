//! The crypto of the pairing handshake (docs/protocol.md section 2.2).
//!
//! Hash H is SHA-256 throughout: Sunshine and Apollo report app version 7.x, and lumen supports only
//! Gen 7+ Hosts (section 12). The steps, with the HTTP requests left to lumen-proto:
//!
//! 1. `salt` (16 random bytes) goes to the Host; both sides derive `aesKey = H(salt || pin)[..16]`.
//! 2. The Client sends `AES-ECB(aesKey, challenge)`; the Host replies
//!    `AES-ECB(aesKey, H(challenge || hostCertSignature || hostSecret) || hostChallenge)`.
//! 3. The Client sends `AES-ECB(aesKey, H(hostChallenge || clientCertSignature || clientSecret))`; the Host
//!    replies `hostSecret || RSA-SHA256-sign(hostKey, hostSecret)`.
//! 4. The Client checks that signature (else: someone in the middle) and the Host's hash (else: wrong PIN),
//!    then sends `clientSecret || RSA-SHA256-sign(clientKey, clientSecret)`.
//!
//! `CertSignature` is a certificate's own outer signature value, not a hash of the certificate.

use std::fmt;

use aes::cipher::generic_array::GenericArray;
use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use aes::Aes128;
use rand_core::{CryptoRngCore, OsRng};
use rsa::pkcs1v15::{Signature, SigningKey, VerifyingKey};
use rsa::pkcs8::DecodePublicKey;
use rsa::signature::{SignatureEncoding, Signer, Verifier};
use rsa::{RsaPrivateKey, RsaPublicKey};
use sha2::{Digest, Sha256};
use x509_cert::der::{Decode, DecodePem, Encode};
use x509_cert::Certificate;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::{ClientIdentity, CryptoError};

/// Length of the salt, challenges and secrets: 16 bytes each.
pub const NONCE_LEN: usize = 16;
/// Length of H's output (SHA-256).
pub const HASH_LEN: usize = 32;
const BLOCK: usize = 16;

/// The AES-128 key both sides derive from the salt and the PIN. `Debug` never prints it; wiped on drop.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct AesKey([u8; 16]);

impl fmt::Debug for AesKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AesKey([redacted])")
    }
}

impl AesKey {
    /// A key from raw bytes (pairing derives its key with [`derive_aes_key`]).
    pub fn from_bytes(key: [u8; 16]) -> Self {
        Self(key)
    }

    /// The raw key bytes. Secret.
    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    /// AES-128-ECB encrypt, zero-padding `data` to a whole number of 16-byte blocks (as the Host expects).
    pub fn encrypt(&self, data: &[u8]) -> Vec<u8> {
        let cipher = Aes128::new(GenericArray::from_slice(&self.0));
        let mut out = data.to_vec();
        out.resize(data.len().div_ceil(BLOCK).max(1) * BLOCK, 0);
        for block in out.as_chunks_mut::<BLOCK>().0 {
            cipher.encrypt_block(GenericArray::from_mut_slice(block));
        }
        out
    }

    /// AES-128-ECB decrypt. `data` must be a whole number of 16-byte blocks.
    pub fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>, PairingError> {
        if data.is_empty() || !data.len().is_multiple_of(BLOCK) {
            return Err(PairingError::Malformed("ciphertext is not whole AES blocks"));
        }
        let cipher = Aes128::new(GenericArray::from_slice(&self.0));
        let mut out = data.to_vec();
        for block in out.as_chunks_mut::<BLOCK>().0 {
            cipher.decrypt_block(GenericArray::from_mut_slice(block));
        }
        Ok(out)
    }
}

/// Why a pairing step failed.
#[derive(Debug, thiserror::Error)]
pub enum PairingError {
    #[error("the PIN must be digits only")]
    InvalidPin,
    #[error("the Host is already pairing with another Client (empty certificate in its reply)")]
    AlreadyPairing,
    #[error("the Host's pairing signature does not match its certificate: someone may be in the middle")]
    HostSignatureInvalid,
    #[error("the Host's answer does not match: the PIN was probably wrong")]
    WrongPin,
    #[error("pairing step called out of order: {0}")]
    OutOfOrder(&'static str),
    #[error("malformed pairing data: {0}")]
    Malformed(&'static str),
    #[error(transparent)]
    Crypto(#[from] CryptoError),
}

/// H over the concatenation of `parts` (SHA-256).
pub fn hash(parts: &[&[u8]]) -> [u8; HASH_LEN] {
    let mut h = Sha256::new();
    for p in parts {
        h.update(p);
    }
    h.finalize().into()
}

/// `aesKey = H(salt || pin)[..16]`, the PIN as its ASCII digits.
pub fn derive_aes_key(salt: &[u8; NONCE_LEN], pin: &str) -> AesKey {
    let mut digest = hash(&[salt, pin.as_bytes()]);
    let mut key = [0u8; 16];
    key.copy_from_slice(&digest[..16]);
    digest.zeroize();
    AesKey(key)
}

/// `H(challenge || certSignature || secret)`: the hash each side sends to prove it knows the PIN.
pub fn challenge_hash(challenge: &[u8], cert_signature: &[u8], secret: &[u8]) -> [u8; HASH_LEN] {
    hash(&[challenge, cert_signature, secret])
}

/// RSA PKCS#1 v1.5 signature over SHA-256 of `data`.
pub fn sign_sha256(key: &RsaPrivateKey, data: &[u8]) -> Vec<u8> {
    SigningKey::<Sha256>::new(key.clone()).sign(data).to_vec()
}

/// Check an RSA PKCS#1 v1.5 SHA-256 signature.
pub fn verify_sha256(key: &RsaPublicKey, data: &[u8], signature: &[u8]) -> bool {
    let Ok(sig) = Signature::try_from(signature) else {
        return false;
    };
    VerifyingKey::<Sha256>::new(key.clone()).verify(data, &sig).is_ok()
}

/// A certificate's outer signature value (the BIT STRING contents), from its DER.
pub fn cert_signature(cert_der: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let cert = Certificate::from_der(cert_der).map_err(|e| CryptoError::Certificate(e.to_string()))?;
    cert.signature
        .as_bytes()
        .map(<[u8]>::to_vec)
        .ok_or_else(|| CryptoError::Certificate("signature has unused bits".into()))
}

/// The RSA public key inside a certificate (DER).
pub fn cert_public_key(cert_der: &[u8]) -> Result<RsaPublicKey, CryptoError> {
    let cert = Certificate::from_der(cert_der).map_err(|e| CryptoError::Certificate(e.to_string()))?;
    let spki = cert
        .tbs_certificate
        .subject_public_key_info
        .to_der()
        .map_err(|e| CryptoError::Certificate(e.to_string()))?;
    RsaPublicKey::from_public_key_der(&spki).map_err(|e| CryptoError::Certificate(e.to_string()))
}

/// A PEM certificate to DER.
pub fn cert_pem_to_der(pem: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let cert = Certificate::from_pem(pem).map_err(|e| CryptoError::Certificate(e.to_string()))?;
    cert.to_der().map_err(|e| CryptoError::Certificate(e.to_string()))
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn random_nonce(rng: &mut impl CryptoRngCore) -> [u8; NONCE_LEN] {
    let mut n = [0u8; NONCE_LEN];
    rng.fill_bytes(&mut n);
    n
}

/// The Client's side of one pairing, step by step. `Debug` prints no secrets.
///
/// Call in order: [`salt`](Self::salt) for step 1, [`set_host_cert`](Self::set_host_cert) with its reply,
/// [`client_challenge`](Self::client_challenge) for step 2, [`answer_challenge_response`](Self::answer_challenge_response)
/// with its reply (gives step 3's data), then [`client_pairing_secret`](Self::client_pairing_secret) with
/// step 3's reply (checks the Host, gives step 4's data). Afterwards [`host_cert_der`](Self::host_cert_der) is
/// the certificate to pin for HTTPS.
pub struct ClientPairing<'a> {
    identity: &'a ClientIdentity,
    aes: AesKey,
    salt: [u8; NONCE_LEN],
    challenge: [u8; NONCE_LEN],
    client_secret: [u8; NONCE_LEN],
    host_cert_der: Option<Vec<u8>>,
    host_response: Option<[u8; HASH_LEN]>,
}

impl fmt::Debug for ClientPairing<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientPairing")
            .field("has_host_cert", &self.host_cert_der.is_some())
            .field("has_host_response", &self.host_response.is_some())
            .finish_non_exhaustive()
    }
}

impl Drop for ClientPairing<'_> {
    fn drop(&mut self) {
        self.challenge.zeroize();
        self.client_secret.zeroize();
    }
}

impl<'a> ClientPairing<'a> {
    /// Start a pairing with the operating system's random source.
    pub fn new(identity: &'a ClientIdentity, pin: &str) -> Result<Self, PairingError> {
        Self::new_with_rng(identity, pin, &mut OsRng)
    }

    /// Start a pairing with a given random source (tests use a seeded one).
    pub fn new_with_rng(
        identity: &'a ClientIdentity,
        pin: &str,
        rng: &mut impl CryptoRngCore,
    ) -> Result<Self, PairingError> {
        if pin.is_empty() || !pin.bytes().all(|b| b.is_ascii_digit()) {
            return Err(PairingError::InvalidPin);
        }
        let salt = random_nonce(rng);
        Ok(Self {
            identity,
            aes: derive_aes_key(&salt, pin),
            salt,
            challenge: random_nonce(rng),
            client_secret: random_nonce(rng),
            host_cert_der: None,
            host_response: None,
        })
    }

    /// Step 1's `salt`.
    pub fn salt(&self) -> [u8; NONCE_LEN] {
        self.salt
    }

    /// Step 1's reply: the Host's certificate (`plaincert`, already hex-decoded) as PEM.
    pub fn set_host_cert(&mut self, plaincert_pem: &[u8]) -> Result<(), PairingError> {
        if plaincert_pem.is_empty() {
            return Err(PairingError::AlreadyPairing);
        }
        let der = cert_pem_to_der(plaincert_pem)?;
        cert_public_key(&der)?;
        self.host_cert_der = Some(der);
        Ok(())
    }

    /// Step 2's `clientchallenge`: the encrypted challenge (16 bytes).
    pub fn client_challenge(&self) -> Vec<u8> {
        self.aes.encrypt(&self.challenge)
    }

    /// Step 2's reply (`challengeresponse`, hex-decoded) in; step 3's `serverchallengeresp` out.
    pub fn answer_challenge_response(&mut self, challenge_response: &[u8]) -> Result<Vec<u8>, PairingError> {
        if self.host_cert_der.is_none() {
            return Err(PairingError::OutOfOrder("set_host_cert comes first"));
        }
        let plain = self.aes.decrypt(challenge_response)?;
        if plain.len() < HASH_LEN + NONCE_LEN {
            return Err(PairingError::Malformed("challenge response too short"));
        }
        let mut host_response = [0u8; HASH_LEN];
        host_response.copy_from_slice(&plain[..HASH_LEN]);
        let host_challenge = &plain[HASH_LEN..HASH_LEN + NONCE_LEN];
        self.host_response = Some(host_response);
        let client_hash = challenge_hash(host_challenge, &self.identity.cert_signature(), &self.client_secret);
        Ok(self.aes.encrypt(&client_hash))
    }

    /// Step 3's reply (`pairingsecret`, hex-decoded) in; step 4's `clientpairingsecret` out.
    ///
    /// Checks first that the Host signed its secret with the key of the certificate it sent, then that the
    /// Host's hash from step 2 matches (which only happens when both sides used the same PIN).
    pub fn client_pairing_secret(&self, pairing_secret: &[u8]) -> Result<Vec<u8>, PairingError> {
        let (Some(cert), Some(host_response)) = (&self.host_cert_der, &self.host_response) else {
            return Err(PairingError::OutOfOrder("answer_challenge_response comes first"));
        };
        if pairing_secret.len() <= NONCE_LEN {
            return Err(PairingError::Malformed("pairing secret too short"));
        }
        let (host_secret, signature) = pairing_secret.split_at(NONCE_LEN);
        if !verify_sha256(&cert_public_key(cert)?, host_secret, signature) {
            return Err(PairingError::HostSignatureInvalid);
        }
        let expected = challenge_hash(&self.challenge, &cert_signature(cert)?, host_secret);
        if !ct_eq(&expected, host_response) {
            return Err(PairingError::WrongPin);
        }
        let mut out = self.client_secret.to_vec();
        out.extend(sign_sha256(self.identity.private_key(), &self.client_secret));
        Ok(out)
    }

    /// The Host certificate received in step 1 (DER): pin it for HTTPS once pairing succeeds.
    pub fn host_cert_der(&self) -> Option<&[u8]> {
        self.host_cert_der.as_deref()
    }
}
