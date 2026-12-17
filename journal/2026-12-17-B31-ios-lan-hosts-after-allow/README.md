# B31 iOS finds no Hosts on the LAN: the rest of B22 (B22a)

B22 moved iOS LAN discovery to the system's Bonjour. B22a ran the Bonjour code on the Mac and found both LAN
Hosts, but never did the phone run, because WebDriverAgent would not start. This is the phone run's result,
and a fix for what it showed.

## Reproduce (before, on main's code)

The before capture already existed. T56 ran on the iPhone 15 Pro on 2026-12-16, with main's code merged in
(it includes B22, commit 78186f6), on the home Wi-Fi. Two Hosts were announcing `_nvstream._tcp`:
omarchy-desktop and omarchy-corsairai. `avahi-browse` on the desktop lists both today too.

- `fresh-install-empty.png` (T56's `01-hosts.png`, 12:17) is the script's fresh install. It uninstalls,
  installs, launches, accepts the Local Network permission prompt, waits 4 s, then takes the screenshot.
  Found nearby is empty, with only Look again. This is the bug the person reported. Moonlight on the same
  phone shows the Hosts.
- `look-again-found.png` (T56's `ot6.png`, 12:16, the same build a minute earlier) was taken after Look again
  ran discovery again. Found nearby lists omarchy-corsairai and omarchy-desktop as "Local network".

So Bonjour on iOS works, and B22's fix is right. What fails is the first look. lumen looks for Hosts once at
launch, for 2 s. On a first launch that runs while the Local Network permission prompt is still up, so it
finds nothing. Nothing looked again after Allow until the person tapped Look again. Moonlight's iOS client
(ref/voidlink MDNSManager.m) restarts its browse every 5 s, so it never shows this.

This session's phone try (iPhone 15 Pro) failed before any screen was checked. `ui-15.sh B31 wake` gave
WebDriverAgent's "failed to get PID ... could not get pid from response", the same error as B22a. The cause
was found this time: WebDriverAgent's Apple Development certificate (the "Created via API" one in the rig's
WDA.ipa profile) is revoked. Apple's OCSP (ocsp03-wwdrg304) says revoked on 2026-11-29, reason keyCompromise.
The newer development certificate in the signing folder's ifizbox-links is revoked too. So
`ios launch com.ryha.wda.xctrunner` times out. lumen, signed for ad hoc distribution, launches fine with
`ios launch com.ryha.lumen`. Launched that way, the phone showed the installed lumen (B22a's old before
build) with the Local Network prompt up. With no WebDriverAgent, nothing can tap Allow.
pymobiledevice3's accessibility service lists the prompt's Allow button, but its perform_press did not close
the prompt. pymobiledevice3 says it needs task_for_pid-allow.

I did not make a new certificate on the team's Apple account. That is the person's call, and the rig belongs
to iFizBox. The runner refused a `plan add` into iFizBox from this slot, so the finding is written here and
in the hand-off.

## What I did (the fix)

- New `crates/lumen-app/src/shell/look_again.rs`, with `LookAgain`. When lumen is in front again and the Host
  list shows, it looks for Hosts again. If a look is still running, the new one waits until that look ends,
  so an empty answer from the earlier look cannot replace the later one.
  There is a second way to look again, on iOS only. After a look that found no Host on the LAN (no address
  from Bonjour, source Mdns), lumen looks again 5 s later, at most 6 times after launch. This works like
  Moonlight's 5 s re-browse, but it is bounded. A Host found on the LAN ends these extra looks. It is there
  in case the Local Network prompt closes without iOS calling `resumed`.
  Unit tests are in the same file (7): back on the Host list looks again; back during a Stream or pairing
  does not; back while a look runs looks again once, after it ends; a look asked for is dropped once the
  Host list is gone; none nearby after launch looks again a bounded number of times; a Host found nearby
  ends the extra looks; off iOS no extra looks.
- `crates/lumen-app/src/shell/mod.rs`: `resumed` calls `LookAgain` once the window exists, and asks for a
  redraw so the searching state shows. winit 0.30 on iOS calls `resumed` on every "did become active",
  including when a system prompt closes and when the person comes back from another app. The Discovered
  handler starts the waiting look. The new `UserEvent::LookAgain` is sent after the 5 s wait from a tokio
  task. `after_look()` runs when a look ends, and decides on the extra looks. A look asked for while one
  ran is dropped if the Host list is no longer showing (a Stream or pairing). Desktop winit calls `resumed`
  once only, and Android comes back with no window (the window-creating path). So in practice this changes
  iOS only.
- Checks run: `cargo test -p lumen-app --lib look_again` (7 passed). `cargo clippy -p lumen-app --tests` is
  clean. The iOS app with the fix builds on the Mac.

## Not verified

- The after run on an iPhone: fresh install, tap Allow, and see both Hosts under Found nearby without tapping
  Look again. It needs WebDriverAgent re-signed with a new development certificate on the iPhone 15 Pro (to
  tap Allow), or the person's own iPhone (iphone192) on the home Wi-Fi.
- That iOS's Local Network prompt makes lumen inactive and active again, which is what `resumed` relies on.
  System prompts do this as a rule, and winit's iOS backend sends `resumed` on "did become active". Nobody
  saw it happen on this prompt. If it does not, coming back to lumen from another app still looks again.
  And if it does not, the extra looks every 5 s for up to 30 s after launch still find the Hosts once Allow
  is tapped, provided Allow is tapped within that time.

## Review

What the spec review found:

- (c) Three things, all fixed (see above): the waiting look could start after leaving the Host list; there
  was no redraw after a look started from `resumed`; and the fix relied on `resumed` alone.
- (b) The fix is in lumen-app, not in the lumen-proto files the task listed. Kept: the bug is in when the
  app looks, not in Bonjour, and T56's screenshot shows Bonjour working.
- (a) The phone run was not done. It needs WebDriverAgent re-signed, or the person's iPhone. It is left as
  a check for a person.

## Left behind

- The iPhone 15 Pro still has B22a's old "before" lumen build, with its Local Network prompt open. The app
  was launched by me, so the prompt is up now. The phone's lock is released.
