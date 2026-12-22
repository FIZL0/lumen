# T107: B72's slow-link check on the iPhone 15 Pro over Tailscale (2026-12-22)

Result: the check passed on the rig. Over Tailscale, a clean link kept the picture moving with no Slow link notice. On a slow link (netem, 18 Mbps) the picture froze for 4.4 of 52.3 s. Then the notice showed, and the picture moved again. This matches B72. The person's own iPhone on the network where it froze is not checked.

## What was done

The build was main at afb284a, built and signed with `scripts/iphone-check.sh all` (KEEP_HOST=1, IPHONE_ME=T107). The run passed over Tailscale. The Test host was at this desktop's Tailscale address, port 57989. It did a fresh install, pairing, a 10 s Stream that changed, and trackpad and keyboard input that reached the Host. The Test host used its default software encoder, not HEVC on the GPU as B72 had.

Then B72's own scripts ran on the phone, at its own size (no LUMEN_SIZE build): journal/2026-12-21-B72-frozen-stream/freeze-run.sh (8 s of a still desktop, then a fast-scrolling xterm), and gaps.py on the log.

- Clean link (run t107-clean, 70 s): 4955 frames in 82.8 s. The picture was still for 0.0 s. The longest gap was 0.10 s. Screenshots 5 s apart changed 2.71% (after 11 s, and after about 70 s). The screen dropped 0 frames. No Slow link notice showed, and the bitrate was not lowered.
- Slow link (run t107-slow, 40 s): netem in the Test host's container (rate 18mbit, limit 60, delay 15ms), set with an alpine image that has iproute2-tc, run with --network container:lumen-test-host --cap-add NET_ADMIN. 2860 frames came in 52.3 s. The picture was still for 4.4 s. The longest freezes were 3.38 s at 8.3 s and 1.04 s at 11.7 s, and then it moved for the rest of the run. lumen logged at warn: "the picture stands still: the link loses every IDR frame; starting the Stream again at a lower bitrate from_kbps=35451 to_kbps=17725", then /resume. OCR (tesseract) read the notice "The connection is too slow for this picture: starting it again at a lower bitrate…" on slow-a.jpg. Screenshots 5 s apart changed 3.58% (early) and 2.66% (at about 40 s).

B72 measured 4.2 of 40.0 s, with the longest freeze at 3.39 s. This run measured 4.4 of 52.3 s, with the longest at 3.38 s.

The pictures are in this folder: slow-a.jpg (the slow-link Stream moving, with the notice read by OCR), slow-c.jpg (the slow link later, still moving), and clean-c.jpg and clean-d.jpg (the clean link, 5 s apart, about 70 s in).

Afterwards the link limit was removed, the Test host was stopped (scripts/test-host/down.sh), the phone's lock was released, and the netem image was removed.

Nothing failed on the way. One small slip: `ui-15.sh unlock` needs the lock holder's id, so the unlock is `ui-15.sh unlock T107`.

## Not verified

- The person's own iPhone (120 Hz, 2622x1206) on the network where it froze. A Stream from the person's own Sunshine is not checked either.
- The rig's phone is a different phone, and its slow link is simulated with netem. Whether the person's network was slow is still not proven (see B72).
- HEVC on the GPU encoder was not run. The default encoder was used.
