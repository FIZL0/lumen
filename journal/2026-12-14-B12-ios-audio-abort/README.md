# B12: iOS Stream with audio on aborted the app

Files in this folder: [stream-audio-on-35s.png](stream-audio-on-35s.png) (the picture at 35 s after the fix) and [AudioStreamUITests.swift](AudioStreamUITests.swift) (the throwaway XCUITest).

## Reproduced on main (before the fix)

- Mac (`ssh mba`, Xcode 26.3). Fresh iPhone 17 Simulator (iOS 26.3.1) named lumen-B12. Deleted at the end.
- Debug build of main, with the branch unchanged at c852948, for iphonesimulator. Built in `~/scratch-lumen-B12`. Deleted at the end.
- Test host started with `TEST_HOST_BIND=192.168.0.118` (this desktop's LAN address).
- Paired a fresh lumen config on the desktop with `lumen live-check --config <scratch dir>`, using `LUMEN_PAIR_PIN` and `scripts/test-host/pin.sh`.
- Copied that config (audio = true) into the Simulator app's `Library/Application Support/lumen`. No Pairing in the app was needed.
- The XCUITest taps Connect. It checks every 5 s for 35 s that the app is still in the foreground.
- It was added through a scratch xcodegen spec that included `ios/project.yml` and a LumenUITests target. Nothing was committed.
- Before the fix the test FAILED: "the app was not running 15 s after Connect".
- Simulator log: "Start: RPC timeout. Apparently deadlocked. Aborting now."
- Crash report: SIGABRT on thread `lumen-audio-output` in `AURemoteIO::Start`. It was called from cpal `build_output_stream`, from `lumen_audio::output::open_device`. T32 saw the same crash.

## Cause

- The Simulator plays sound through the Mac's own output. That output did not run.
- On the Mac itself, `afplay` failed with "AudioQueueStart failed (-66681)" after 15 s. The MacBook Air's lid is closed. coreaudiod logged the speaker IO stopping.
- In the app, a UI sound and the RemoteIO unit both waited for a first IO cycle that never came.
- RemoteIO's Start aborts the process after its RPC timeout, about 9 s. An audio queue returns an error after 15 s instead.
- lumen also set up no AVAudioSession.
- Adding one (playback category, 48 kHz preferred, setActive) did not stop the crash. It was tried first. setActive succeeded, and Start still aborted, so the test still failed the same way.
- The session is kept anyway. iOS wants it, and Voidlink does the same before its audio starts. The playback category also makes the sound play with the silent switch on.

## Fix

- `crates/lumen-audio/src/session.rs` (new). On iOS, before each output device opens, it sets the audio session (playback, 48 kHz, active). Then it starts and stops a silent AudioQueue.
- If either step fails, `AudioOutput::open` returns an error. Nothing starts the RemoteIO unit. The Stream goes on without sound, and lumen-app logs "audio output: …; no audio".
- On other platforms it does nothing. `output::open_device` calls it.
- `crates/lumen-app/src/session.rs`: the audio task used to wait for the output to open before it sent its first ping.
- With the slow failed check (about 30 s here: a UI sound's start waited out its own 15 s first, then the check's audio queue timed out after another 15 s), the Host ended the Stream after 10 s ("Initial Ping Timeout"). This showed on the second try. The app stayed up, but it showed "Stream with lumen-test-host ended: the control stream disconnected".
- The pings now start at once. The opened output is picked up when it is ready. Packets before then are dropped.
- `crates/lumen-audio/Cargo.toml`, iOS only: adds objc2-avf-audio, objc2-foundation, objc2-audio-toolbox and objc2-core-audio-types. All of them are already in the tree through cpal.
- `ios/Sources/main.swift` was not changed. The session is set up in Rust, right before the output opens. So the app does not take over other apps' sound at launch.

## After the fix

- Same XCUITest, same Simulator: PASSED. The app ran 35 s after Connect.
- No new crash report. No Ping Timeout in the Test host log.
- The picture at 35 s shows the Host desktop with the clock moved.
- The log shows the audio queue check timing out after 15 s. So this Stream played no sound.
- Desktop: `lumen live-check` against the Test host, with sound, for 15 s: OK, 60 fps.
- `cargo test -p lumen-audio -p lumen-app`: pass.
- `cargo clippy` for aarch64-apple-ios: clean.

## Spec review

- Fixed: the audio session was activated for each output but never given back. `AudioOutput`'s drop now deactivates it (iOS), so other apps' sound resumes when a Stream ends. Built and clippy-clean for aarch64-apple-ios; not rerun in the Simulator.
- Kept: the ping change in lumen-app's session.rs, outside the task's files, because without it the Host ends the Stream and the task's 30 s check cannot pass.
- Known limit: the check and RemoteIO's start are two steps; an output that stops between them could still abort. Nothing in-process can catch that abort.

## Not verified

- The session deactivation at Stream end (added after the Simulator run).

- Sound actually playing on iOS. The Mac's own output did not run, so the Simulator never played sound. This needs a real iPhone, or a Mac with working sound output (lid open).
- A real iPhone. The dev profile covers com.ryha.* only. `scripts/iphone-check.sh` signs as com.ryha.lumen, and could run it.
- How long the silent audio queue check takes on a real phone. Expected: a few ms.
- Interruptions (a call, Siri) and route changes during a Stream. Not handled by this task.
- Android: unchanged.
