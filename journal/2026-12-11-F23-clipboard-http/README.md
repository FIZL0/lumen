# F23: lumen-proto HostClient methods for Apollo's clipboard

Task F23 adds the HostClient methods for Apollo's HTTPS clipboard (`docs/protocol.md` section 9.5). Branch `task/F23`.

## What changed

- `crates/lumen-proto/src/http.rs`:
  - `HostClient::clipboard_text()` sends `GET /actions/clipboard?type=text` and returns the Host clipboard text.
  - `set_clipboard_text(&str)` sends `POST /actions/clipboard?type=text` with the text as a `text/plain` body.
  - Both use the pinned HTTPS client, a 5 s timeout, and a fresh connection per request, like the rest of the client.
  - New `HostError::ClipboardRefused(ClipboardRefusal)`: `NoPermission` for HTTP 401, `NoStream` for HTTP 403.
  - Any other non-2xx gives `HostError::Http(code)`. Sunshine has no clipboard route, so it gives `Http(404)`.
  - An unpinned client gives `NotPinned`.
- `docs/protocol.md` section 9.5: the Apollo source (`ref/apollo/src/nvhttp.cpp`) answers 401 when the permission is missing, not 403 as the doc said. Fixed the doc, and added the 400/500 cases and the raw-text GET reply.
- `GLOSSARY.md`: new term "Host clipboard".

## Tests

- `crates/lumen-proto/tests/clipboard_http.rs`: a mock Apollo HTTPS host with mutual TLS that accepts only the pinned Client certificate.
  - Covers: get; get of an empty clipboard; set with a body containing CRLF, `&`, `=`, `%` and non-ASCII; 403 (no Stream) on get and on set, where set leaves the clipboard unchanged; 401 (no permission); a read-only permission; and `NotPinned`.
  - 7 tests pass.

## Not verified

- Not run against a real Apollo host. AGENTS.md forbids real hosts in tests. A live check needs a person's Apollo host with a running Stream. F12 clipboard sync will exercise it.
