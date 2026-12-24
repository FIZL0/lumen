# T119 Sound from the Apollo test host

## What was done

- Started the Apollo test host with `scripts/apollo-host/up.sh`.
- Installed VB-CABLE in the VM over ssh, as step 2 of the clipboard section says (VBCABLE_Driver_Pack45.zip, signer
  certificate added to TrustedPublisher, `VBCABLE_Setup_x64.exe -i -h`, then a restart of ApolloService). It worked the
  first time. The endpoints are "CABLE Input (VB-Audio Virtual Cable)" (default, Apollo's selected sink) and
  "CABLE In 16ch".
- VB-CABLE is left installed on purpose, so later Apollo checks have sound. Its setup files are in `C:\lumen-apollo\vbcable`
  in the VM, for its uninstall.
- Paired a fresh identity with `audio_tone_live` and a PIN, then `scripts/apollo-host/pin.sh <PIN> lumen-live-check`.
- Played a 1000 Hz tone in the VM's console session, and ran `cargo run -p lumen-proto --example audio_tone_live -- <APOLLO_HOST_ADDR> 27989 <pairing-dir> 1000`. It passed: the first audio packet came 43 ms after the start, and the tone was heard at -9.3 dBFS, with 0.975 of the energy at 1000 Hz on both channels (13 of 14 windows had the tone). Several passes over the session.
- Negative control: 1500 Hz while the VM played 1000 Hz. It failed, as it must: 309 windows of 100 ms, all "other sound", none with the 1500 Hz tone.
- Afterwards: the debug log setting was reverted, the tone was stopped, the scheduled tasks were deleted, the scratch files were deleted from `C:\lumen-apollo`, and `scripts/apollo-host/down.sh` stopped the VM (`tool.sh` gave 69).

## What failed along the way

- A tone played from the ssh session (Windows session 0) with `System.Media.SoundPlayer` never reached Apollo. Apollo sent no audio packets at all: on Windows it sends no audio while nothing plays there, and its capture just times out. Playing it in the console session works. The user `runner` is logged in on the console (session 1), so a scheduled task run as `runner` plays it there (`schtasks /Create ... /IT /RU runner`, then `schtasks /Run`; deleted afterwards with `schtasks /Delete /F`).
- The first run after pairing got 403 on `/launch`, because the permission grant lands after the launch. Running it again without the PIN passed.
- About half the runs got no audio packets at all (with about 210 video events), or audio with almost no video. Apollo's debug log (`min_log_level = debug`, set temporarily, then reverted) showed the AUDIO and the VIDEO ping "from" the same Client port (`RAISE: 172.17.0.1:58865 :: AUDIO` and `:: VIDEO`), while lumen's sockets had distinct ports (`ss` showed 58865 for video and 52439 for audio). Apollo 0.4.6's UDP listener (`ref/apollo/src/stream.cpp`, `recv_func_init`) shares one `peer` endpoint between the video and audio sockets; Sunshine fixed this with peers[0] and peers[1]. lumen's first video and audio pings leave at the same instant, so Apollo records one port for both, and that Stream gets only one of them. Runs where Apollo saw two different ports got both. The VM's network is not the cause: the container does no source NAT on the way in. The lumen app opens its two sockets a little apart, so it likely hits this less often, but it can. Filed as B80.
- `lumen-crypto` and `lumen-proto` both have a `pair_live` example with the same binary name. `target/debug/examples/pair_live` is lumen-proto's and takes other arguments, so run the lumen-crypto one with `cargo run -p lumen-crypto --example pair_live`.

## Not verified

- The B80 fix itself: it is filed, not done.
- The lumen app (not the example) against Apollo with sound was not run.
- `APOLLO_HOST_BIND` with a non-loopback address: nothing needed it.

## Left in place

- VB-CABLE is installed in the VM.
- Apollo keeps the Pairing named `lumen-live-check`.
