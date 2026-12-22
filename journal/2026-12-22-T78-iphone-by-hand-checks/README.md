# T78: by-hand checks on the iPhone 15 Pro (2026-12-22)

Result: three checks passed on the phone: B30 Portrait while streaming, B37 Ctrl+Alt+Del from the Edge menu, and B29 a Host restart during a Stream. F64c's PIN skeleton was not seen; see Not verified.

## What was done

The run was `IPHONE_ME=T78 KEEP_HOST=1 scripts/iphone-check.sh all`, on the iPhone 15 Pro rig against the Test host (Sunshine, 1920x1080 desktop). It went in three tries:

1. First try, slot s1. The Mac built the app, but the default Test host belonged to another worktree, so the host step refused. A second Test host was started beside it (TEST_HOST_NAME and TEST_HOST_PORT=59989). Then the phone was held by T99, and the task waited for the phone.
2. Resumed in worktree s2, at main's 7fa0ca5, which has B29, B30 and B37 (B37 is 2f36380). The Mac (mba) did not answer, so the app was built on Linux. Over Tailscale, pairing failed: the PIN showed, but the Test host got no pairing request in 30 s ("No pairing request is waiting after 30s"). The phone was on Wi-Fi and could not reach the desktop's Tailscale address. With TEST_HOST_BIND set to the desktop's LAN address, the whole phone step passed: PIN read, 10 s Stream, 69 pointer moves, 2 button events, and typed text decoded by the Host.
3. The by-hand checks ran after that. The phone's lock was taken by hand (`ui-15.sh lock T78`), and the script was sourced for its helpers.

Left behind: nothing. The Test host was stopped, and the phone's lock was released with `ui-15.sh unlock`, which closes apps and locks the screen. lumen stays installed on the phone, as after every rig run.

## Results per check

### B30: Portrait while streaming (passed)

Picture: [b30-portrait.jpg](b30-portrait.jpg) (before, after the first tap, after the second tap).

With the phone upright and a Stream of the Sunshine Test host, the ⋯ panel was opened from the "•••" button at the end of the Keyboard toolbar row (the row was scrolled first). Its row was scrolled to Portrait, and Portrait was tapped. The desktop turned a quarter and filled the tall screen. Tapped again, the picture was upright and fitted again, with black bars above and below.

### B37: Ctrl+Alt+Del from the Edge menu (passed)

Picture: [b37-edge-menu.jpg](b37-edge-menu.jpg). Log: [b37-host-keys.log](b37-host-keys.log).

A swipe in from the left edge opened the Edge menu: End Stream, Next display, Stats, Paste as typing, Ctrl+Alt+Del, Portrait, Fit picture, Cancel. A tap on Ctrl+Alt+Del closed the menu. The Test host's debug log showed six keyboard packets at 06:40:50.150 UTC:

- key down (keyAction 3): LCtrl 0xA2, then LAlt 0xA4 (modifiers 0x02), then Delete 0x2E (modifiers 0x16, which is Ctrl+Alt plus the extended flag);
- key up (keyAction 4): Delete, Alt, Ctrl.

### B29: Host restart during a Stream (passed)

Picture: [b29-host-restart.jpg](b29-host-restart.jpg).

`docker restart lumen-test-host` ran at 01:41:02.6 local (finished 01:41:04.5), while 45 screenshots were taken about every 0.34 s. From 01:41:05.26 to 01:41:12.39 (about 7 s, 22 screenshots), lumen showed "The Host stopped answering (it restarted, or the network changed): reconnecting…". It never showed "This computer was too busy". The Stream then came back by itself, and the xterm showed the restarted desktop's new date.

### F64c: PIN skeleton on a first Pairing (not seen)

Picture: [f64c-first-pairing.jpg](f64c-first-pairing.jpg).

lumen was uninstalled and installed fresh, then Add by address, the address was typed, and Pair was tapped. A burst of 20 screenshots, about every 0.37 s, was taken. The frame at 01:41:59.33 shows the Pair button held down. The next, at 01:41:59.80, already shows the sheet sliding up with the PIN digits and "Waiting for the computer…". The skeleton ("Making a PIN…", shown until the client certificate is made; crates/lumen-app/src/shell/host_list.rs:89) therefore lasted under about half a second, during the sheet's slide-in, and no screenshot caught it. Most likely this is not a bug, only a certificate made faster than the rig's screenshot rate; that was not measured. A screen recording (not available through go-ios here) or a slower device would be needed to see it.

## What failed along the way

- The default Test host belonged to another worktree, so the host step refused (see What was done, try 1).
- The Mac (mba) did not answer, so the app was built on Linux.
- The phone was held by T99, so the task waited for it.
- Over Tailscale, pairing failed: the phone on Wi-Fi could not reach the desktop's Tailscale address. TEST_HOST_BIND set to the LAN address fixed the run.

## Not verified

- F64c's PIN skeleton: it was not seen (see above), so the skeleton on a fresh first Pairing is not confirmed.
- The run over Tailscale: the phone was not on the tailnet.
- The Mac reaching the Test host: the Mac was off.
