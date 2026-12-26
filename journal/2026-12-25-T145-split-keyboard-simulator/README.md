# T145 split and floating Soft keyboard: not checked yet

## Purpose

Rerun B88's floating Soft keyboard check in the iPad Simulator with main's code as it is, since B88's runs had extra logging. Also try the iPad mini's Split keyboard, which nobody has tried.

## State

Not checked yet; waiting for the Simulator.

## Build

The Simulator app was built from this branch at commit d8aa8dd, with no code changes and no extra logging: `IOS_SDK=~/.local/share/hst-ios/iPhoneSimulator.sdk scripts/build-ios-linux.sh --simulator` exited 0 and made target/ios-linux-sim/Lumen.app.

The Simulator lock was held by another project's task (CO-F33a) before, during and after the build, so no device was created and no Test host was started.

## Next

- Take the lock as lumen-T145.
- Create an iPad Pro 13 and an iPad mini device.
- Start this worktree's Test host with TEST_HOST_LOG_LEVEL=debug on a port of its own, and pair.
- In a Stream, tap letters on the docked, floating and split Soft keyboard. Each should give 2 key packets, with lumen still running.
- Save screenshots in this folder.

## Not verified

Everything in the check (docked, floating, split), because the Simulator was busy.

## Left in place

Nothing.
