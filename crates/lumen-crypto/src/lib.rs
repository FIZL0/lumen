//! Cryptography for pairing and stream encryption: keys, certificates, AES.

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {
        assert_eq!(env!("CARGO_PKG_NAME"), "lumen-crypto");
    }
}
