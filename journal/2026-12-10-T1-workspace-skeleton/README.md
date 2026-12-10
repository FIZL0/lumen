# T1: Workspace skeleton and CI

Date: 2026-12-10. Branch `task/T1`.

Spec review found nothing missing or wrong. It listed small extras, all kept: the three
shared external dependencies (the brief asks for "shared workspace.dependencies"), the
binary name `lumen`, a `main` that prints the version, and CI caching/permissions.

## What changed

- Six empty crates under `crates/`: `lumen-crypto`, `lumen-decode`, `lumen-render`,
  `lumen-input`, `lumen-audio`, `lumen-app`. Each has a `Cargo.toml` that takes version,
  edition and license from the workspace, and a `lib.rs` with a one-line doc comment and one
  trivial test that checks `CARGO_PKG_NAME`.
- `lumen-app` also has `src/main.rs`. Its binary is named `lumen` and prints its version.
- Root `Cargo.toml` gained `[workspace.dependencies]`: path entries for the six `lumen-*`
  crates, plus `thiserror` 2, `tracing` 0.1 and `bytes` 1. No crate uses the external ones
  yet. `Cargo.lock` gained only the six local packages, so no network access was needed.
- `.github/workflows/ci.yml` runs:
  - `cargo test --locked --workspace` on ubuntu, windows and macos (latest images).
  - `cargo check --locked --workspace --target aarch64-apple-ios` on macos.
  - `cargo check` for `aarch64-linux-android` on ubuntu. It finds the NDK through
    `ANDROID_NDK_LATEST_HOME`, falling back to `ANDROID_NDK_HOME`, and sets CC, AR and the
    linker for API 24 clang.

## Verification

- `cargo test --locked --workspace`: passes.
- `cargo fmt --check`: clean.
- `cargo check` passes locally for `aarch64-apple-ios`, `aarch64-linux-android`,
  `x86_64-pc-windows-msvc` and `aarch64-apple-darwin`. These are check-only builds with no
  linking and no C dependencies yet.
- actionlint: 0 errors. It is not installed locally, so I ran the `rhysd/actionlint` docker
  image, which bundles shellcheck.

## Problems

- The first actionlint docker call failed because of a wrong flag (`-color=never`). I fixed
  the call and reran it.

## Not verified

- The workflow has not run on GitHub Actions. It runs after push or merge.
- The Android NDK environment variable and toolchain path on the runner image are unproven.
  The Android check does not invoke the NDK yet because no crate has C dependencies. That
  will change once one does.
