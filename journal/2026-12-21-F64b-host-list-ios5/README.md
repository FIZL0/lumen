# F64b: the Host list in the iOS 5 kit (2026-12-21)

Done: the Host list in `crates/lumen-app/src/shell/ui/hosts.rs` is drawn in the iOS 5 kit. It has a fixed nav bar, grouped tables, and skeleton rows while it searches.

![Phone, light: searching, found, nothing found](phone-390x844-light.jpg)

![Phone, dark: searching, found, nothing found](phone-390x844-dark.jpg)

![Desktop, light: searching, found, nothing found, top to bottom](desktop-1280x800-light.jpg)

![Desktop, dark: searching, found, nothing found, top to bottom](desktop-1280x800-dark.jpg)

## What was done

- The nav bar has the gear on the left and + on the right. It stays at the top, and the list scrolls under it. Before, the bar scrolled away.
- My computers and Found nearby are grouped tables.
- While lumen searches and no Host has answered, Found nearby shows 2 skeleton rows.
- A saved Host that is not known to be on shows a small spinner where its dot goes.
- Found rows fade in over 0.25 s. Under reduce motion they appear at once. Saved Hosts are there at once.
- Nothing found: plain text, in a table the same height as the 2 skeleton rows.
- Look again is a glossy button now, not a table row. While a search runs it is dimmed, shows a spinner, and takes no taps.

## Decisions

- Found nearby always keeps at least the height of its skeleton rows (plus saved unpaired Hosts). So with one Host found there is a gap above Look again. That is the price of nothing jumping. More than two new Hosts still make the list longer, so Look again and Add by address move down then; the saved Hosts' rows stay put.
- Until the first search since launch ends, a saved Host says "Looking…", not Offline. It offers no Wake, and a tap on a paired one connects. Later searches keep the last answer's words and only swap the dot for a spinner.
- The gear is on the left, as iOS 5 has one button a side.
- Scrolling momentum is egui's own kinetic scrolling. It was kept, and it now has a test: a flick goes on over 100 points, slows, and stops, with the nav bar staying put.

## Code

- `hosts.rs`
- `look.rs`: `Mark`, `Group::marked_row` and `secondary_working` are new. `title_bar` and `Icon::Refresh` are removed, as nothing uses them now.
- `look/ios5.rs`: `paint_spinner`.
- `host_list.rs` sets `looked` when a search ends.
- `phone_shots.rs`: `host_list_search` (the pictures) and `HostListRun` (frames without a GPU, for tests).

## Tests

- `tests/phone_layout.rs`: the places of saved rows, Look again and Add by address are identical through searching, found and nothing found, at 390x844 and 1280x800. No frames are asked for once the search is over. A saved Host is not called Offline before the first search ends. Momentum. Pictures.
- Unit tests in `hosts.rs` for the fade and the tap.

## What failed on the way

- A test that jumped its clock forward and back made egui panic on a negative animation. The test now keeps time moving forward.

## How to make the pictures

`LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --test phone_layout drawn_light`

## Not verified

- On a real iPhone, Android phone, Mac or Windows machine: the look, the feel of the flick, and `scripts/iphone-check.sh` end to end. The script taps "Add by address" and the Host's name by reading the screen. Both are still there.
