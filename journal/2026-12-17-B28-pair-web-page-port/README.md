# B28: pairing sheet names the Host's own web page port

The pairing sheet showed the fixed address `https://localhost:47990` for every Host. The Test host's HTTP port is
57989, so its web page is on 57990 (HTTP port + 1, docs/protocol.md's port table, from Sunshine's
`confighttp.cpp`). Found by T56 on the iPhone.

## What I did

- `crates/lumen-app/src/shell/ui/pair.rs`: the fixed `WEB_PAGE` constant is replaced by `web_page(address)`, which
  reads the HTTP port from the Host's address with `lumen_proto::discover::parse_address` (47989 when none is
  written or the address cannot be read) and adds one. `show` takes the address; the sheet shows and copies it.
- `crates/lumen-app/src/shell/mod.rs`: the pairing screen passes the address it pairs with to `show` (one line;
  needed because the sheet only had the Host's name).

## Reproduced (before the fix)

Kind: obvious code fix (a fixed constant where the Host's port belongs), shown with a test. Step 1 added
`web_page(address)` returning the old constant, and the test `web_page_port_is_the_hosts_http_port_plus_one`.
On that (main's behaviour) it failed:

```
test shell::ui::pair::tests::web_page_port_is_the_hosts_http_port_plus_one ... FAILED
assertion `left == right` failed
  left: "https://localhost:47990"
 right: "https://localhost:57990"
```

## After the fix

The same test passes: a Host on 57989 gets `https://localhost:57990`, a default Host (47989, or no port written)
gets `https://localhost:47990`. `pairing_sheet_fits_a_portrait_phone` still passes with a long address.
`pair_screen_pictures` (GPU, run here) drew the phone sheet for a Host on 57989: it reads
`https://localhost:57990` beside Copy, laid out as before.

## Not verified

- The sheet on the iPhone itself: not rerun here; the same egui sheet was drawn offscreen at phone size above,
  and the iPhone group of docs/checks.md covers the device.
