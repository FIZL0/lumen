# F55 phone UI

Task F55 built concept K3 option B for the phone screens: the Host list as a grouped list, the pairing sheet, and a Settings screen of its own. The approved concept is the K3 page; option B is the grouped list.

## What was done

- Host list (`crates/lumen-app/src/shell/ui/hosts.rs`): the title is "lumen", with + (Add a computer) and a gear (Settings). Three groups:
  - My computers: the paired Hosts.
  - Found nearby: the other Hosts. While searching, a spinner row says "Looking on the local network and Tailscale…". Otherwise a "Look again" row searches again. This replaces the old Refresh button.
  - Add by address.
- A row shows the name and one plain line: Local network, Tailscale, Added by address, Offline, "Offline · can be woken", or "… · streaming to someone". No IP or port is shown.
- A tap on a row does what the row offers: Connect a paired online Host, Pair an unpaired online one, or Wake an offline one with a saved MAC. Otherwise the tap opens Host details.
- Host details opens from the ⋯ button, a long press or a right click. It shows Found by, the addresses (selectable), the Host's own Virtual display choice, a Connect, Pair or Wake button, Forget and Close.
- Add a computer (or Add by address) is a sheet with the Address field, focused at once so the phone keyboard shows. It has a note that a port is only needed if the Host does not use 47989. It has Pair, "Pair with Apollo's one-time PIN" and Save without pairing. The one-time PIN button starts pairing with the typed address and opens the pairing sheet straight on the one-time PIN form (`HostsAction::PairOneTimePin`, `pair::open_one_time_pin_form`). A tap beside it or Escape closes it. The old address field at the top of the Host list is gone.
- Pairing sheet (`shell/ui/pair.rs`): it slides over the Host list, which is drawn behind it. Four PIN digits sit in boxes. Step 1 says to open the Host's web page (Sunshine or Apollo) at https://localhost:47990, with a Copy button. Step 2 says to go to PIN and type the four digits. A "Waiting for the computer…" spinner shows, with Cancel. "Nobody there? Use Apollo's one-time PIN" swaps the PIN and steps for the one-time PIN form: One-time PIN, Passphrase, "Pair with the one-time PIN", and Cancel.
- Settings screen (`shell/ui/settings.rs`, new file): its own screen with a back button. Its groups are:
  - Display: Resolution, Portrait, Frame rate, Scaling, Virtual display switch.
  - Quality: Codec, Colour (4:4:4 when able, or 4:2:0 only), Automatic bitrate (a slider when it is off).
  - Input: Touch, Input grab (desktop only), Key combo prefix.
  - Sound and clipboard: Play sound, Clipboard sync.
  - Finding computers: Local network, Tailscale.
  The four rows up front and the folded "More" section are gone.
- Shared look (`shell/ui/look.rs`, new file): body text is 17 pt and titles are 28 pt. Touch targets are 44 points. Groups are rounded. On a phone, sheets hang from the bottom of the safe area. While a text field has the keyboard, they move to the top, because the shell has no keyboard inset. In a wide window a sheet is a centred dialog. On a desktop window the content is a centred column at most 620 points wide. Icons are drawn with lines, not font glyphs. Row text is not selectable, so a tap on a row's name is a tap on the row.
- Test helpers in `shell/ui/shots.rs` lay a screen out on an iPhone-sized screen with its safe area, and draw it offscreen with egui-wgpu.
- New tests: rows tap to Connect, Pair or Wake; ⋯ opens Host details; the gear opens Settings and Back returns; sheets and screens fit a portrait phone.
- Picture tests (ignored, they need a GPU): `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib pictures -- --ignored` writes hosts-*.png and pair-*.png. The pictures from this run are in this folder.
- `scripts/iphone-check.sh` `phone` step: it taps "Add by address", types into the field that already has focus (retries tap the field 38 points under the "Address" label), taps the sheet's Pair, then taps the Host's name in My computers (the second "lumen-test-host" on screen; the first is the "Paired with lumen-test-host" message). It checks that the Stream started by the "computers" heading going away, where it used to check for "Address".
- The Wake message now says "Tap Look again once it has started." It used to say Refresh.
- The glossary's Host entry now names the on-screen words: computer (My computers, Found nearby, Add a computer).

## Decisions the brief left open

- (a) The on-screen "computer" wording and the group names follow the approved concept. The glossary's Host entry was updated to say so.
- (b) The mockup's "Share clipboard" became "Clipboard sync". The glossary avoids "clipboard sharing".
- (c) Rows show no ping. lumen measures none before a Stream, so a row shows the route only.
- (d) A tap beside the pairing sheet does nothing. Only Cancel or Escape gives the pairing up, so a stray tap cannot end a pairing.
- (e) Sheets move to the top while typing, since there is no keyboard inset.
- (f) The one-time PIN form replaces the PIN and steps in the sheet, so the sheet stays short for the keyboard.
- (g) Virtual display per Host moved into Host details. The Settings screen keeps only the switch.

## What failed on the way

- The first sheet used a scroll area inside an egui Area. The Area shrank to last frame's size and clipped the sheet. The sheet now has no scroll area. It asks for one more frame when its size changes.
- The veil was clipped to the safe area until it got its own clip rect.
- Selectable labels took taps from the rows. Row text is no longer selectable.
- The centred column added stray item spacing and overflowed a phone's width.

## Spec review

Fixed:

- The Add a computer sheet has a third button, "Pair with Apollo's one-time PIN" (see What was done).
- The note that the Android Back button does not work was stale. It is now under Not verified.

Kept on purpose:

- No ping in rows. lumen measures none before a Stream, and the concept page said pings were sample content.
- "Offline" rather than the mockup's "Asleep". lumen cannot tell asleep from switched off or unreachable.
- The Wake pill on the row and tap-to-wake. The concept's own mock rows have them.
- The new files `shell/ui/look.rs` and `shell/ui/shots.rs`, and the glossary, docs and script edits. The change needs them.

## Checks run

- `cargo test -p lumen-app`: all pass.
- Clippy is clean.
- The picture tests were drawn, and the pictures were looked at. They are in this folder: hosts-phone-list.png, hosts-phone-add.png, hosts-phone-details.png, hosts-phone-settings.png, hosts-desktop-list-idle.png, pair-phone-pin.png and pair-phone-one-time-pin-form.png.
- `scripts/iphone-check.sh build` built the iOS app on the Mac. It passed.

![Host list on a phone](hosts-phone-list.png)

![Add a computer sheet on a phone](hosts-phone-add.png)

![Host details on a phone](hosts-phone-details.png)

![Settings screen on a phone](hosts-phone-settings.png)

![Host list on the desktop, idle](hosts-desktop-list-idle.png)

![Pairing sheet with the PIN](pair-phone-pin.png)

![One-time PIN form](pair-phone-one-time-pin-form.png)

## Not verified

- The iPhone live check (`scripts/iphone-check.sh phone`) was not run. `scripts/iphone-tool.sh` exited 69: "the iPhone 15 isn't on USB, or isn't trusted". So the updated script steps are untested on the phone: the tap offsets, the OCR of "lumen-test-host", and the 38-point field offset.
- The Android cross-compile (`cargo check --target aarch64-linux-android -p lumen-app`) failed in ring's build script. This machine has no Android C compiler. The failure is not in lumen code.
- Android's Back button is handled as the browser Back key, but it was not checked on an Android phone that GameActivity hands that key to lumen instead of closing the app.
- The soft keyboard over a sheet on a real phone was not seen.
