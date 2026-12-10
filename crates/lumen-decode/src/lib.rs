//! Video decoding behind a backend trait, one backend per platform.

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {
        assert_eq!(env!("CARGO_PKG_NAME"), "lumen-decode");
    }
}
