# T204: Cmd+C and Cmd+V with Command key sends on Ctrl, on the iPhone 15 Pro

## So far

- The released 0.7.0 IPA was downloaded from the GitHub release and re-signed for the test iPhone as com.ryha.lumen
  (`scripts/iphone-check.sh sign`): version 0.7.0, build 21.
- T157 found that a held key cannot be sent with `performIoHidEvent`, and that `/wda/keyboardInput` is unknown.
  WebDriverAgent has that call per element, `/wda/element/0/keyboardInput`, which takes modifier flags. `chords.sh`
  here sends Cmd+C and Cmd+V with it. Not tried yet.
- The phone was locked by another project (veil-T6), so the session waits for it.

## Not verified

- Everything on the phone, until it is free.
