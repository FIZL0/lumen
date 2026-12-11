# T4 iPhone 15 Pro live check — waiting for the iOS build

What happened: T4 needs an installable iOS build of lumen-app. R3 landed (docs/mobile.md) and queued the iOS build path as follow-up tasks, none done yet:

- F26: mobile shell refactor, iOS entry point
- F27: touch-as-trackpad recogniser
- F28: Annex B NAL splitter
- F30: VideoToolbox decoder
- F32: iOS xcodegen project, Swift host, soft-keyboard bridge (needs Xcode on the Mac `mba`)
- F33: soft keyboard toggle and extra-keys row

Without them there is nothing to install on the phone, and the trackpad mode and keyboard toolbar the check drives do not exist yet. So T4 is blocked with `--after F26,F27,F28,F30,F32,F33` and reopens when they merge. F34 (zero-copy import, parked as later) is not waited on: the CPU-download path of F30 is enough for a live check.

Not written yet: `scripts/iphone-check.sh` and `docs/iphone.md`. Writing them now would mean guessing the app's bundle id, UI element names and build commands that F32/F33 decide; they are written when T4 reopens.

Not verified: everything in the task's check (install with go-ios, WebDriverAgent drive, pair, 10 s stream, typing, screenshots). No iOS build exists. The phone was not touched.
