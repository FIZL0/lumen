# B40: iOS scene lifecycle, so the app opens on iOS 27 (2026-12-21)

Done: the iOS app has a scene lifecycle, so built with the iOS 27 SDK it opens on iOS 27.

## What was done

- ios/Sources/SceneDelegate.swift is new. ios/project.yml has a UIApplicationSceneManifest that names it.
- The delegate puts winit's window into the scene when the window becomes visible, and again if iOS connects a new scene later.
- It matches the window by its class name WinitUIWindow, so iOS's own windows (the soft keyboard's) are left alone.
- ios/Sources/main.swift changed to install the observer before lumen_main.
- docs/mobile.md: one bullet on the scene lifecycle, under the iOS section.

## Reproduced before the fix

- main's code (a44e784), linked on Linux with -platform_version ios 17.0 27.1, on the iPhone 15 Pro (iOS 27.0.1).
- It fails at launch: WebDriverAgent app state 1 (not running). New crash report 12:38:41, EXC_BREAKPOINT/SIGTRAP.
- Top frame: UIKitCore ___UIApplicationEvaluateRuntimeIssueForNoSceneLifecycleAdoption_block_invoke, called from -[UIApplication workspace:didCreateScene:withTransitionContext:completion:].

## After the fix

- Same build recipe and same check: state 4 (in front), the Host list shows, no new crash report.
- after-iphone.jpg: launch, the Add a computer sheet with typed text, after Home and back, sideways, then upright again. The names of the person's computers are painted over.
- The same code linked with SDK version 26.0 (as Xcode 26.3 on the Mac does) also launches and stays in front (state 4).

- After the spec review, a new winit window replaces the remembered one. The final code, linked as SDK 27.1, passed the same phone check again (launch, typing, Home and back, turning both ways).

## Decisions

- Adopt the scene lifecycle rather than pin the SDK version, because a pin only postpones the break.
- A Swift host rather than patching winit, so there is no fork of winit. winit keeps working from UIApplication notifications, which iOS still posts with scenes.

## What failed on the way

- The first phone run launched nothing. A leftover WebDriverAgent process from 11:35 (its go-ios driver stopped at 11:49) made ui-15.sh think it was running. Killing that process on the phone with go-ios fixed it.
- The Mac did not answer ssh (timed out), so the app was built on Linux, as in B39.

## Noted

- winit logs many "processing non RedrawRequested event after the main event loop: AboutToWait" warnings. They were in B39's log from before this change too, so they are not new.
- The build recipe is B39's. The build script was scratch and is not committed; a follow-up task is filed for it.
- Left behind: the phone's shared lock is released and its screen is off. lumen (the final code, linked as SDK 27.1) is installed over the earlier one. Saved data is kept.

## Not verified

- An Xcode build (the Mac did not answer). So `$(PRODUCT_MODULE_NAME)` in the manifest was filled in by the build script, not by Xcode.
- A Stream on this build. No Test host was started, and no Rust code changed.
- iOS dropping the scene of a backgrounded app and connecting a new one. This cannot be forced from here.
- An iPad.
- iOS versions before 27.
