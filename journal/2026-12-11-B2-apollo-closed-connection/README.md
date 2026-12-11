# B2 lumen-proto: first pairing request fails against Apollo 0.4.6

## What

lumen-proto could not pair with Apollo 0.4.6. Apollo closes each HTTP connection after its answer, without a
`Connection: close` header. lumen's reqwest client reused the dead pooled connection for the first pairing
request, which failed with "connection closed before message completed". Found by T20's live check.

## Reproduced

First, an offline test: `crates/lumen-proto/tests/host_closes_idle.rs` (new). A bare-TCP mock Host answers one
request per connection with no `Connection: close`. To avoid depending on timing, it closes a connection only
after the client sends another request on it (the worst timing, which Apollo's close hits), and logs "reused".
The test runs `pair()` (serverinfo, then the first `/pair` step, which the mock turns down with `paired=0`) and
asserts it ends with `PairError::Rejected` and no reuse.

On main's code it failed with:

```
Err(Host(Transport("error sending request: client error (SendRequest): connection closed before message completed")))
mock saw ["/serverinfo", "reused", "/pair"]
```

## Fix

`.pool_max_idle_per_host(0)` in `builder()` in `crates/lumen-proto/src/http.rs`, with a comment saying why. The
client no longer keeps idle connections, so no request is sent on a connection the Host has already closed.

After the fix, `cargo test --locked -p lumen-proto` passes: 13 unit tests, 1 `host_closes_idle`, 7 `pair_mock`.

`cargo fmt --check` reports diffs in files this task did not touch (`examples/pair_live.rs`). Left alone.

**Not verified**: pairing against a real Apollo host after the fix. This run did not run `pair_live` against the
Windows VM (no live host in this run). T20's brief said the same one line made `pair_live` pair through step 5
against Apollo. A person or a later live-check task can rerun the `pair_live` example against Apollo.
