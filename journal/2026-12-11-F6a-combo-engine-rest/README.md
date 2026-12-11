# F6a: the rest of F6 (key combo engine)

Date: 2026-12-11. Finishes F6 in `crates/lumen-input`. F6's code is commit c94ff07; its session ended
before the spec review, and its journal and glossary entry were left uncommitted on `leftover/F6`.

## What was done

- Brought the F6 journal (`journal/2026-12-11-F6-key-combo-engine/README.md`) over from `leftover/F6`
  unchanged, and added the glossary term "Touch gesture" that F6 had written.
- Ran the spec review that F6 skipped: a fresh reviewer, given the F6 brief and commit c94ff07. Nothing
  in the brief was missing.

## The bug the review found

On a Key combo, and when Input grab drops, the engine sends a key-up for every key the Host holds. Keys still
physically held kept sending key-repeat presses, and each repeat pressed the key on the Host again. On
Windows that includes the prefix modifiers, which repeat. This undid the rule that every held key gets
a key-up.

Fix in `crates/lumen-input/src/combos.rs`: `release_host_keys` remembers keys still physically held in
a new `swallowed` set. Their key-repeat presses are dropped until the physical key-up. `focus_lost`
clears the set. A fresh press after the release goes to the Host again.

## Minor review findings

- Action, gesture and click names in the bindings file now match case-insensitively, as key and
  modifier names already did (`action.rs`, `gestures.rs`).
- One action given twice (in the file, e.g. "stats" and "STATS", or to `Bindings::new`) is now the
  error `ConfigError::DuplicateAction`: "quit is given more than once; give each action one key".

## Left as is, on purpose

- An unbound key pressed while the prefix is still held after a Key combo reaches the Host without
  modifiers, because they were released for the combo. The reviewer called it minor and arguably
  intended.
- Extras the reviewer listed as not asked were kept, since they landed with F6 and are sensible: Super
  stays local without grab, the GrabUnbound error, "none" to unbind, the middle-click gesture, and
  `focus_lost`.

## Tests

- 4 new tests in `crates/lumen-input/tests/combos.rs`: repeat after a grab drop, prefix repeat after a
  combo, case-insensitive names, duplicate action.
- `cargo test -p lumen-input`: 22 pass in 0.00 s. Clippy is clean.

## Not verified

- Real keyboard repeat behaviour per OS (which keys repeat, e.g. Windows modifiers). The engine is pure
  logic; wiring to real keyboards is lumen-app's job (F10, F13).
