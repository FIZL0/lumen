# B6: clipboard_http test failed under load

## What it raced

`unpinned_client_needs_pairing_first` builds a `HostClient` without installing the rustls crypto provider.
`HostClient::new` needs the process-wide provider (lumen-proto leaves installing it to the application), and
only `MockApollo::start` in the other six tests installed it. The tests run in parallel threads, so this test
passed only when another test's thread reached `install_default` first. On a loaded machine the order changes
and it panics.

## Before (main's code, 2026-12-14)

The test run on its own fails every time:

```
$ cargo test --locked -p lumen-proto --test clipboard_http unpinned_client_needs_pairing_first
test unpinned_client_needs_pairing_first ... FAILED
panicked at crates/lumen-proto/tests/clipboard_http.rs:279:70:
called `Result::unwrap()` on an `Err` value: Tls("no rustls crypto provider installed: the application must install one at start-up")
test result: FAILED. 0 passed; 1 failed
```

The B5 gate log kept no panic message, so it is not proven that this was the panic seen there. It is the one
race in the file that fails this way, though. The other candidates are checked below.

## Fix

A helper, `install_crypto_provider()`, that every test calls itself: `MockApollo::start` and the unpinned test.

## After

- The same single-test command passes.
- A load loop: the test binary run 20 times in a row while `cargo clean` and a cold `cargo build --workspace`
  (its own target dir) repeat alongside. The builds ran during all 20 runs; 3 cold builds ended in that time.
  Result: **passed 20, failed 0**.

## Tried, not enough

- Load from one cold debug build, then from one cold release build: each ended after 9 and 6 runs. Under that
  load a run takes about 15 s, because each process makes two RSA keys in a debug build. Both passed 20/20,
  but most of the runs had no load. The clean-and-rebuild loop above keeps the load going all the way.

## Other candidates looked at

- TLS server start: the listener is bound before `start` returns, so a connect cannot arrive before it.
- Shared identities: a `OnceLock`. Other tests block until it is made; nothing races.
- Port reuse: each mock binds port 0, and the client gets the port it got.
- The 5 s `REQUEST_TIMEOUT` on a TLS handshake under heavy load is a possible second cause. The load run
  above did not hit it.

## Not verified

none
