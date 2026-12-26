# T156 Trackpad pointer stays in view on a phone: in progress

- Built the app of main b80c93f for the Simulator and the iPhone on this desktop (the Mac does not answer ssh).
- The iPhone 15 Pro and the Simulator were both held by other tasks at the start, so this waits for the phone.
- scripts/iphone-check.sh counted only relative moves as pointer moves. Since B98 Trackpad mode sends absolute ones, so
  the check would have failed for the wrong reason. It counts both now.
