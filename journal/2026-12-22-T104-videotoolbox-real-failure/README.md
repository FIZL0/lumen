# T104: a real VideoToolbox failure on the iPhone 15 Pro

Result: VideoToolbox does not hide damaged frames. Each damaged frame failed with an error and no picture. B76 and B77 ran with a real decoder error: the IDR frame was asked for, and the decoder was reset, then replaced, as B77 describes. The screenshots stood still during the burst and moved again after it.

## What was done

The throwaway patch (never committed) added a function in crates/lumen-decode/src/videotoolbox.rs. It is called in `send` after the frame is made length-prefixed. With LUMEN_DAMAGE="8,20,4" in lumen's environment, it XORs every NAL unit's bytes after the NAL header with a pseudo-random sequence. Parameter sets are already taken out by then, so the session is still made from good ones. It damages one frame 8 s after the first frame, then every frame from 20 s to 24 s, and logs "T104 damaged frame". A second throwaway line in crates/lumen-app/src/session.rs logged each IDR request at warn, since lumen logs it nowhere else.

The build was made on Linux, since the Mac did not answer, and signed. The Test host was bound to the desktop's LAN address, since the rig's phone does not reach it over Tailscale. The normal `scripts/iphone-check.sh phone` step installed and paired lumen (passed). Then a scratch script that sources iphone-check.sh relaunched lumen through WebDriverAgent with LUMEN_LOG=debug and LUMEN_DAMAGE=8,20,4, tapped the Host, and took a screenshot about every 1.4 s for 45 s.

## Results

- The damaged frames (202 in all) each failed with "VideoToolbox decode failed: OSStatus -12909" (kVTVideoDecoderBadDataErr), in place of a picture. VideoToolbox does not hide them.
- The single damaged frame was a predicted frame (NAL types 1, 1). The log shows it at 07:26:50.704 as damaged, and at .707 as "-12909 in place of a picture". lumen asked for an IDR frame and did not reset the decoder. The Host got the request at .714. The picture went on (B76).
- In the burst, the first damaged frame was a predicted one (error, IDR asked). After that, every frame sent was an IDR frame (NAL type 5). The first IDR failure gave "resetting the decoder". The next gave "again after a reset; making a new decoder", and so on, alternating: 100 resets and 100 new decoders in the 4 s. A new decoder starts as not reset, so each new decoder is reset once before it is replaced again. That is B77's design (its journal's Limits), not a fault.
- The Host answered each IDR request with an IDR frame within about 30 ms. It sent about 50 IDR frames a second while every one failed. This is worth knowing, but it is not filed.
- The screenshots stood still during the burst (21.7 s and 23.0 s after Connect). After 24 s the next IDR frame decoded, and the picture moved again from 24.3 s. The clock moved over the next 20 s.
- Pictures: before-burst.jpg, during-burst.jpg, after-burst.jpg, after-burst-2.jpg. The lumen log excerpt is lumen-log-excerpt.txt.

## Method notes for T112 (MediaCodec)

- Use the same scramble, after the NAL header, and gate it by a setting so the normal pairing step is not damaged.
- Time the damage by seconds since the first frame, not by frame count. lumen drops predicted frames while it waits for an IDR frame, so a frame count would not match what was sent.

## Put back

The patch was reverted (git restore of the two files). A normal build from this branch was built, signed, installed and checked with `scripts/iphone-check.sh phone`. It passed: the Stream showed a moving desktop, and the Host got 67 pointer moves, 2 button events and the typed text. The build has no "T104 damage" string in it. The Test host was stopped afterwards.

## Not verified

- HEVC and AV1 Streams with damaged frames. Only H.264 ran, from the Test host's default software encoder.
- The Mac's VideoToolbox. The Mac did not answer ssh.
- Nobody looked at the phone by eye. Only the screenshots were checked.
