# R1: protocol map (2026-12-10)

## What was done

- `docs/protocol.md` (758 lines): the wire protocol as lumen needs it. Written by reading `ref/moonlight-common-c`,
  `ref/sunshine` and `ref/apollo`, plus `ref/moonlight-qt` and `ref/artemis` for client behaviour.
- Sections: ports, HTTP layer, pairing, serverinfo/applist/launch/resume/cancel, RTSP, video and RS FEC, ENet
  control, audio, input packets, Apollo extensions, host differences, version gates.

## Findings

- The Sunshine ref has a newer pairing-session store, with 409/408/503 responses and `/api/pin` keyed by `pairing_id`.
- Audio FEC uses a hard-coded 2x4 parity matrix. Video FEC uses a Cauchy matrix, `INV[(ps+i)^j]`, over GF(256)
  with polynomial 0x11d.
- FEC shards include the RTP header.
- Audio is AES-CBC. The rest of the protocol is AES-GCM.
- Apollo clipboard is HTTP only. Control type 0x3001 is a stub.

## What failed or changed

- Nothing failed.
- Two corrections after re-checking the source: the pen packet size is 28 bytes, and the RTSP encrypted sequence
  behaviour is as the source shows it, not as first written.

## Not verified

- Nothing was run against a live host, and no packets were captured. The document is from sources only.
- The ENet wire format is not documented. `docs/protocol.md` points to `ref/moonlight-common-c/enet` instead.
- Apollo launch and resume details are verified only for the parameters listed. The AV1 and MPEG-2 frame details
  were read only partly.
- Apollo control types 0x3000-0x3002: behaviour beyond the stubs is unverified.
