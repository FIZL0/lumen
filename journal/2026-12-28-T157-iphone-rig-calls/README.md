# T157 iPhone rig calls: pinch and turn, hardware keys, Home swipe

In progress: waiting for the iPhone 15 Pro, held by another project (owl-F26b) at 02:36 to 02:39 on 2026-12-28.

Ready: lumen's IPA is built and signed in target/iphone-check/. A Test host at 1280x1024 on the LAN address, port 29989,
started and was reached from the Mac; it is stopped for the wait. `phone.sh` has the steps. It has not run yet.

To go on:

1. `export IPHONE_ME=T157 TEST_HOST_NAME=lumen-test-host-t157 TEST_HOST_PORT=29989 TEST_HOST_BIND=<LAN address> TEST_HOST_RES=1280x1024`
2. `scripts/iphone-check.sh host`, then install xdotool in the container (apt-get, as root).
3. `bash phone.sh setup`, `connect`, `pointer`, `keys`, `home`, and always `unlock` at the end.

## Not verified

- All three checks: the phone was not free yet.
