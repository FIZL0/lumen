# C9 remove keyboard handle state

Removed KeyboardHandle, HandleSide, MobileKeys::handle/set_handle and their 5 tests; dropped unused W/H test consts. lumen-app tests pass, no warnings. Ran cargo fmt by mistake, reverted its unrelated changes.

**Not verified**: none (full workspace gate runs in done).
