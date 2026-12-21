# B72: a Stream on the person's iPhone shows its first picture and never changes (2026-12-21)

State: cause not found yet, nothing reproduced, no product code changed.

## Known from the evidence

- `sunshine.log`: the session ran from 13:47:14 to 13:47:31 at 2622x1206, HEVC, 60 fps, 23.4 Mbps, at least 30 fps. No
  encoder error. The 09:47 session had the same size, codec and bitrate.
- Between the two sessions main got B38b (three drawables, decoder catch-up), F64d (the connecting HUD), B40 (scene
  lifecycle), B41 (draw on arrival) and T97 (the IPA linked on Linux). So B41 is one of several candidates.

## Read in the code, not tested

- The pacer alone does not look able to stop a Stream: a picture the screen never reports is forgotten after 100 ms
  (LOST), and each new frame asks again.
- wgpu turns off the time limit of Metal's `nextDrawable`. If no drawable comes back, the main thread waits for ever.
  Nothing would be logged.
- `DecodeFeed::feed` only logs, at debug, an error that comes from `receive`. VideoToolbox can report a failed decode
  there (through its callback). Then no IDR frame is asked for, and every predicted frame after it may fail too: the
  first picture would stay.
- A failed `get_current_texture` is logged at debug only.

## Why B41's check missed it

B41 ran on the iPhone 15 Pro over the LAN, against the Test host with a busy terminal, at 2556x1178. Its journal lists
"Stream over Tailscale" as not verified. Whether that difference is the reason is not known until the cause is.

## Next

1. Take the iPhone 15 Pro (`ui-15.sh lock B72`). Its Tailscale was off: turn it on.
2. Test host with `TEST_HOST_ENCODER=vaapi`, a still desktop and then a moving one, over Tailscale, log at debug.
3. The same with `DRAW_ON_ARRIVAL` false, to compare.
4. Read which stage stops: "frame times" (presented), "frame on screen" (shown), "decode:" lines, IDR requests.

## Not verified

- Everything on the phone: B63a held the iPhone 15 Pro (from 14:36, still at 14:38).
