# F46 pair with Apollo's one-time PIN

Task F46 pairs lumen with a Host when nobody sits at the Host, using Apollo's one-time PIN (OTP).

## What changed

- `crates/lumen-proto/src/pair_otp.rs` has `otp_auth` and `pair_otp`, and `crates/lumen-proto/src/pair.rs` gains `pair_with`, which takes an optional passphrase.
- The protocol, from `ref/apollo/src/nvhttp.cpp` (`pair`, `request_otp`): a person opens Apollo's web page, PIN, OTP Pairing tab, types a passphrase (at least 4 characters) and presses Generate PIN. Apollo shows a 4-digit PIN that lasts 3 minutes. The client pairs as usual with that PIN. The first `/pair` request (`phrase=getservercert`) also carries `otpauth`, the upper-case hex SHA-256 of the PIN, the salt hex text sent in the same request and the passphrase, in that order.
- A match makes Apollo answer at once. A mismatch makes Apollo answer with a random PIN, so pairing fails later as a wrong PIN. With no live OTP (expired or never made), Apollo sets 503 "OTP auth not available." but then falls through to the same random-PIN answer, which overwrites the status with 200; so an expired one-time PIN also fails as a wrong PIN, and the error the person sees says "did not match, or the PIN expired".
- `crates/lumen-proto/tests/pair_otp.rs` has 7 tests against an Apollo-like mock Host (plain HTTP plus mutual TLS): the known `otpauth` vector; pairing with the one-time PIN when nobody sits at the Host; a wrong passphrase and a wrong PIN, both ending as a wrong PIN (with the cancel request); no live one-time PIN ending as a wrong PIN; a non-digit PIN sending nothing; and the switch from a waiting PIN pairing to the one-time PIN, which sends the cancel request first.
- `crates/lumen-app/src/shell/ui/pair.rs` gets a collapsible "Nobody at the Host? Use Apollo's one-time PIN" section with One-time PIN and Passphrase fields and a Pair button. The button checks for 4 digits and at least 4 passphrase characters. Pressing it gives up the PIN pairing and starts a one-time PIN pairing on the same address: `start_one_time_pin_pairing` in `shell/mod.rs`, and `pair_host_otp` in `hosts.rs`.
- docs/ux.md: the one-time code line is marked as built.

## Decisions

- Apollo keeps one pairing session per uniqueid and reuses it. Sunshine answers a second pairing with a 409 instead, and Apollo does not.
- A pairing that is given up sends its cancel request from a background task. A late cancel could end the one-time PIN session after Apollo had used up the one-time PIN. So lumen-proto remembers those background cancel requests, and a new pairing waits for them before its first request.

## What failed along the way

- The first version mapped Apollo's 503 to its own error (`OtpNotAvailable`). The spec review found that Apollo overwrites that 503 with the random-PIN answer, so real Apollo never sends it; the error was removed and the mock now does what Apollo does.
- Known small race, left as is: if the PIN pairing finishes in the same moment the person presses Pair on the one-time PIN form, the first result is shown and the one-time PIN pairing runs on unseen (its result is ignored once the screen is back on the Host list).
- A new pairing waits for earlier background cancel requests; a cancel to a Host that does not answer holds the next pairing up to the 5 s request timeout.

 There is no headless display here (no Xvfb, weston or cage), so `shell/ui/pair.rs` got an ignored test, `pair_screen_pictures`, that draws the screen offscreen with egui-wgpu and writes PNGs (`LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib pair_screen_pictures -- --ignored`). The first pictures showed the fold-out half open (no time between frames) and pinned to the left edge; the test now steps time and the section is a centred column of at most 440 points, and the spinners sit above their labels. Looked at desktop (1000×700) and phone (390×844) pictures of the PIN, the open one-time PIN form and the one-time PIN pairing state: all readable, nothing cut off.

## Checks run

- `cargo test -p lumen-proto --test pair_otp --test pair_mock` passes.
- `cargo test -p lumen-app --lib pair` passes.
- Clippy is clean on both crates.

## Not verified

These need Apollo, a display or a person, so they are left for the by-hand check:

- Pairing against a real Apollo Host with a one-time PIN. It needs Apollo, and the windows-vm container must not be started by agents, so a person checks it.
- The form on a real phone (the soft keyboard over the fields, safe areas): only offscreen pictures at phone size were checked.
- Sunshine has no one-time PIN. A one-time PIN pairing to Sunshine waits like a normal PIN pairing until Cancel, because Sunshine ignores `otpauth`. This has not been tested live.
