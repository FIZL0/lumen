//! The Client identity: an RSA key pair and a self-signed X.509 certificate.
//!
//! Generated once and kept, as Moonlight clients do (RSA 2048, SHA-256 with RSA, 20-year validity,
//! CN "NVIDIA GameStream Client"; docs/protocol.md section 2.1). The Host stores the certificate at
//! pairing and later accepts only TLS connections that present it.

use std::fmt;
use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use rand_core::{CryptoRngCore, OsRng};
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::{DecodePrivateKey, EncodePrivateKey, LineEnding};
use rsa::{RsaPrivateKey, RsaPublicKey};
use sha2::Sha256;
use x509_cert::builder::{Builder, CertificateBuilder, Profile};
use x509_cert::der::{Decode, DecodePem, Encode, EncodePem};
use x509_cert::name::Name;
use x509_cert::serial_number::SerialNumber;
use x509_cert::spki::SubjectPublicKeyInfoOwned;
use x509_cert::time::Validity;
use x509_cert::Certificate;
use zeroize::Zeroizing;

use crate::CryptoError;

/// Key size Moonlight clients use, and the one lumen generates.
pub const CLIENT_KEY_BITS: usize = 2048;
/// Subject common name Moonlight clients put in their certificate.
pub const CLIENT_CERT_CN: &str = "NVIDIA GameStream Client";
/// Certificate validity: 20 years.
const VALIDITY: Duration = Duration::from_secs(20 * 365 * 24 * 60 * 60);

/// File names used by [`ClientIdentity::save`] and [`ClientIdentity::load`].
pub const CERT_FILE: &str = "client-cert.pem";
pub const KEY_FILE: &str = "client-key.pem";

/// The Client's key pair and certificate. `Debug` never prints the key.
#[derive(Clone)]
pub struct ClientIdentity {
    key: RsaPrivateKey,
    cert_der: Vec<u8>,
}

impl fmt::Debug for ClientIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientIdentity")
            .field("key", &"[redacted]")
            .field("cert_der_len", &self.cert_der.len())
            .finish()
    }
}

impl ClientIdentity {
    /// Generate a new 2048-bit identity with the operating system's random source.
    pub fn generate() -> Result<Self, CryptoError> {
        Self::generate_with(&mut OsRng, CLIENT_KEY_BITS, CLIENT_CERT_CN)
    }

    /// Generate an identity with a given random source, key size and common name.
    ///
    /// Use [`ClientIdentity::generate`] for a real Client; this exists so tests and a test Host can make
    /// their own certificates (smaller keys keep debug-build tests fast).
    pub fn generate_with(
        rng: &mut impl CryptoRngCore,
        bits: usize,
        common_name: &str,
    ) -> Result<Self, CryptoError> {
        let key = RsaPrivateKey::new(rng, bits)?;
        let cert_der = self_signed_cert(rng, &key, common_name)?;
        Ok(Self { key, cert_der })
    }

    /// Rebuild an identity from its PEM texts (certificate, PKCS#8 private key).
    pub fn from_pem(cert_pem: &str, key_pem: &str) -> Result<Self, CryptoError> {
        let key = RsaPrivateKey::from_pkcs8_pem(key_pem)
            .map_err(|e| CryptoError::KeyEncoding(e.to_string()))?;
        let cert = Certificate::from_pem(cert_pem.as_bytes())
            .map_err(|e| CryptoError::Certificate(e.to_string()))?;
        let cert_der = cert.to_der().map_err(|e| CryptoError::Certificate(e.to_string()))?;
        let identity = Self { key, cert_der };
        let cert_key = crate::pairing::cert_public_key(&identity.cert_der)?;
        if cert_key != identity.public_key() {
            return Err(CryptoError::Certificate(
                "certificate does not match the private key".into(),
            ));
        }
        Ok(identity)
    }

    /// The certificate as PEM text (what the Client sends, hex-encoded, in pairing step 1).
    pub fn cert_pem(&self) -> String {
        Certificate::from_der(&self.cert_der)
            .and_then(|c| c.to_pem(LineEnding::LF))
            .expect("a certificate this type built always re-encodes")
    }

    /// The certificate in DER.
    pub fn cert_der(&self) -> &[u8] {
        &self.cert_der
    }

    /// The private key as PKCS#8 PEM. Secret: store it, never log it.
    pub fn key_pem(&self) -> Result<Zeroizing<String>, CryptoError> {
        self.key
            .to_pkcs8_pem(LineEnding::LF)
            .map_err(|e| CryptoError::KeyEncoding(e.to_string()))
    }

    /// The private key in PKCS#8 DER (for a TLS client config). Secret.
    pub fn key_pkcs8_der(&self) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
        let doc = self
            .key
            .to_pkcs8_der()
            .map_err(|e| CryptoError::KeyEncoding(e.to_string()))?;
        Ok(Zeroizing::new(doc.as_bytes().to_vec()))
    }

    /// The private key, for signing in the pairing handshake.
    pub fn private_key(&self) -> &RsaPrivateKey {
        &self.key
    }

    /// The public key.
    pub fn public_key(&self) -> RsaPublicKey {
        self.key.to_public_key()
    }

    /// The certificate's own signature bytes, which the pairing hashes mix in.
    pub fn cert_signature(&self) -> Vec<u8> {
        crate::pairing::cert_signature(&self.cert_der)
            .expect("a certificate this type built always parses")
    }

    /// Write the certificate and key as PEM files into `dir` (created if missing).
    ///
    /// The directory is the caller's choice (the platform's private app-data folder); the key file holds a
    /// secret, so the caller keeps that folder private to the user.
    pub fn save(&self, dir: &Path) -> Result<(), CryptoError> {
        std::fs::create_dir_all(dir)?;
        std::fs::write(dir.join(CERT_FILE), self.cert_pem())?;
        std::fs::write(dir.join(KEY_FILE), self.key_pem()?.as_bytes())?;
        Ok(())
    }

    /// Read an identity written by [`ClientIdentity::save`].
    pub fn load(dir: &Path) -> Result<Self, CryptoError> {
        let cert = std::fs::read_to_string(dir.join(CERT_FILE))?;
        let key = Zeroizing::new(std::fs::read_to_string(dir.join(KEY_FILE))?);
        Self::from_pem(&cert, &key)
    }

    /// Load the identity from `dir`, or generate and save a new one when none is stored there yet.
    ///
    /// A stored identity that fails to parse is an error, not a reason to replace it: replacing it would
    /// silently unpair every Host.
    pub fn load_or_generate(dir: &Path) -> Result<Self, CryptoError> {
        if dir.join(CERT_FILE).exists() || dir.join(KEY_FILE).exists() {
            return Self::load(dir);
        }
        let identity = Self::generate()?;
        identity.save(dir)?;
        Ok(identity)
    }
}

fn self_signed_cert(
    rng: &mut impl CryptoRngCore,
    key: &RsaPrivateKey,
    common_name: &str,
) -> Result<Vec<u8>, CryptoError> {
    let cert_err = |e: &dyn fmt::Display| CryptoError::Certificate(e.to_string());
    let signer = SigningKey::<Sha256>::new(key.clone());
    let spki = SubjectPublicKeyInfoOwned::from_key(key.to_public_key()).map_err(|e| cert_err(&e))?;
    let subject = Name::from_str(&format!("CN={common_name}")).map_err(|e| cert_err(&e))?;
    // A positive random serial (top bit cleared so the DER integer stays 16 bytes).
    let mut serial = [0u8; 16];
    rng.fill_bytes(&mut serial);
    serial[0] &= 0x7f;
    serial[0] |= 0x01;
    let serial = SerialNumber::new(&serial).map_err(|e| cert_err(&e))?;
    let validity = Validity::from_now(VALIDITY).map_err(|e| cert_err(&e))?;
    let builder = CertificateBuilder::new(Profile::Root, serial, validity, subject, spki, &signer)
        .map_err(|e| cert_err(&e))?;
    let cert = builder
        .build::<rsa::pkcs1v15::Signature>()
        .map_err(|e| cert_err(&e))?;
    cert.to_der().map_err(|e| cert_err(&e))
}
