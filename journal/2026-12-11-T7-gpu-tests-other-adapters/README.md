# T7: GPU tests on other adapters

Date: 2026-12-11. Runs the F8 check that was skipped earlier: the lumen-render GPU tests
(`crates/lumen-render/tests/convert.rs`) on Windows, macOS and mobile adapters.

## What was done

- Windows: cross-compiled the test binary on this Linux machine with
  `cargo test --locked -p lumen-render --test convert --target x86_64-pc-windows-gnu --no-run`
  (mingw gcc already installed here). Copied it by scp to the Windows Server 2025 VM
  (Docker container `windows-vm`, no GPU). Ran it with `LUMEN_REQUIRE_GPU=1`, so a skip
  fails the test, and `--test-threads=1`. The VM was stopped before and after the run.
- macOS: not run. The MacBook Air (`ssh mba`) was offline on Tailscale.
- Mobile: not run. The iPhones and the Android phone (ryans-s25) were offline on Tailscale.
  The tests run as a cargo test binary, so iOS and Android need an app wrapper.

## Results

- Windows VM: all 9 tests pass in 1.49 s. The tests are `auto_rotate_turns_landscape_for_a_portrait_window`,
  `chroma_420_is_interpolated_at_the_right_site`, `every_layout_matrix_and_range_converts`,
  `every_rotation_turns_the_picture`, `integer_scaling_doubles_pixels`, `letterbox_fills_bars_with_black`,
  `one_to_one_keeps_sharp_edges`, `srgb_target_keeps_values` and `wrong_matrix_gives_wrong_colours`.
- The adapter name was not printed. The VM has no GPU, so it is almost certainly DX12 WARP
  (Microsoft Basic Render Driver), a software adapter.

To repeat on a Mac:
`LUMEN_REQUIRE_GPU=1 cargo test --locked -p lumen-render --test convert -- --test-threads=1`

## Not verified

- macOS Metal run: the MacBook Air was offline, so no Metal run happened.
- Mobile runs: the phones were offline, and the tests need an app wrapper on iOS and Android.
- A real Windows GPU: the VM has no GPU, so only the software adapter ran.
- The adapter name on Windows: it was not printed, so WARP is inferred, not confirmed.
