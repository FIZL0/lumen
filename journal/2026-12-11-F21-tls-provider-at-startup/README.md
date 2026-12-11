# F21 TLS provider at start-up

Task F21 was to make lumen-app install the rustls crypto provider once, at start-up, before any lumen_proto::HostClient is built. lumen-proto picks no backend itself (F2), so the Client has to choose one.

## What changed

- `crates/lumen-app/Cargo.toml`: depends on lumen-proto, and on rustls 0.23 with features `ring`, `std`, `tls12`. The rustls line sits under `[target.'cfg(not(target_os = "ios"))'.dependencies]`, because ring's C code needs the Apple SDK, which the iOS check on Linux does not have.
- `crates/lumen-app/src/lib.rs`: new `pub fn install_tls_provider() -> bool`. It returns true when the provider is installed, and also when one is already installed. On iOS it returns false, since no backend is linked there yet.
- `crates/lumen-app/src/main.rs`: calls `install_tls_provider()` first.

## Why ring, not aws-lc-rs

rustls marks `ring::default_provider` as deprecated, because it has no post-quantum key exchange. The call has `#[allow(deprecated)]` and a comment saying so. aws-lc-rs would avoid that, but it needs cmake and more C code.

## Checks

- `cargo test -p lumen-app` passes, including `host_client_builds_after_provider_install`. It installs twice and then builds `HostClient::new("127.0.0.1", 47989, UniqueId::random())`.
- `scripts/check-targets.sh` passes for the host, aarch64-apple-ios and aarch64-linux-android checks.

## Not verified

- No iOS build has talked to a Host. iOS has no provider yet, so the iOS app shell needs a choice when it is built. That needs Xcode and a Mac, which this Linux machine does not have.
- Windows and macOS builds were not compiled here. Only the targets in `scripts/check-targets.sh` were.
