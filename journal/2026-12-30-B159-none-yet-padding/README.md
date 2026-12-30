# B159 Space around the "None yet" text in the Host list

On a phone's first start, the text under My computers now has space above and below it in its group card.

## Cause

A group's custom row is at least 44 points high but adds no space of its own. On a phone the "None yet" text wraps to two lines, which fills the whole row, so it touches the card's edges. The two-line "No computers found nearby" text did not show this, because its row has a larger minimum height.

## Fix

`plain_text` in `crates/lumen-app/src/shell/ui/hosts.rs` puts 10 points above and below its text. Found nearby's card keeps its height.

## Tests

Reproduced before the fix, on main's `hosts.rs` plus only the new test:

- `cargo test --locked -p lumen-app --lib -- --include-ignored text_in_a_card host_list_pictures`
- `text_in_a_card_keeps_off_its_edges` FAILED: "None yet. 1.5 above, 1.5 below" (points between the text and the card's edges, 393x852 phone screen; it wants at least 8).

After the fix, the same test passes, and all 31 `shell::ui::hosts` tests pass, picture tests included.

`host_list_pictures` now also draws the first start (no Hosts). `before-after.jpg` shows the phone first start, before on the left and after on the right. Looked at by eye.

## Tried and failed

None.

## Not verified

- iPhone Simulator and the UI lab window were not run. The picture is the same Host list code drawn offscreen at the iPhone's size. Dark look only; the light look was not drawn.
- The whole workspace test gate is left to the merge.
