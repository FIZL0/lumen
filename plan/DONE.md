# DONE

### Next
- [x] **T1** Workspace skeleton and CI. Add the empty crates AGENTS.md plans (lumen-crypto, lumen-decode, lumen-render, lumen-input, lumen-audio, lumen-app as a bin), each with a lib.rs that has a one-line doc comment and a trivial test, plus shared workspace.dependencies. Add .github/workflows/ci.yml: cargo test on ubuntu, windows and macos, and cargo check --target for aarch64-apple-ios and aarch64-linux-android (NDK from the runner image). Don't add real code. Check: cargo test --locked --workspace passes locally, and ci.yml validates (actionlint if it's available). | files: Cargo.toml, Cargo.lock, crates/lumen-crypto/**, crates/lumen-decode/**, crates/lumen-render/**, crates/lumen-input/**, crates/lumen-audio/**, crates/lumen-app/**, .github/workflows/ci.yml
