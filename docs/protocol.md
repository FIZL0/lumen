# Protocol map for lumen

What a Rust client must speak to stream from a Sunshine or Apollo host. Written from reading `ref/`
(run `scripts/fetch-refs.sh`); no code is copied from there. Every part cites the file and function it came
from, relative to `ref/`.

Short names used for citations:

| Short | Path |
|---|---|
| **MCC** | `ref/moonlight-common-c/src/` (the client side of the wire: what we must send and parse) |
| **SUN** | `ref/sunshine/src/` (host, reference for what the host accepts) |
| **APO** | `ref/apollo/src/` (host fork with extensions) |
| **QT** | `ref/moonlight-qt/app/` (desktop client behaviour) |
| **ART** | `ref/artemis/app/src/main/java/com/limelight/` (Apollo-aware client) |

Words follow `GLOSSARY.md`: **Host**, **Client**, **Pairing**, **Stream**. Wire names (`Session` header, RTSP,
"session" in the protocol) are kept as the protocol spells them.

All multi-byte numbers are **little-endian unless marked BE**. The protocol mixes both, often inside one packet;
each table below marks the exceptions.

## 0. Overview and ports

A Stream is six connections (two HTTP ports, RTSP, and three UDP flows), all to one Host address. Ports are offsets from a base port (default **47989**,
`SUN config.cpp` `port`, range checked in `config.cpp` near `int_between_f(vars, "port"...)`; mapping in
`SUN network.cpp map_port`). The Host reports the real HTTPS port in `/serverinfo` (`HttpsPort`), so the Client
must not hard-code offsets, only use the defaults when the field is missing (`QT backend/nvhttp.cpp` `getServerInfo`,
`DEFAULT_HTTPS_PORT`).

| Purpose | Transport | Default port | Offset | Source |
|---|---|---|---|---|
| HTTP (serverinfo, pairing) | TCP | 47989 | 0 | `SUN nvhttp.h PORT_HTTP` |
| HTTPS (everything after pairing) | TCP, TLS + client certificate | 47984 | -5 | `SUN nvhttp.h PORT_HTTPS` |
| Video RTP | UDP | 47998 | +9 | `SUN stream.h VIDEO_STREAM_PORT` |
| Control (ENet) | UDP | 47999 | +10 | `SUN stream.h CONTROL_PORT` |
| Audio RTP | UDP | 48000 | +11 | `SUN stream.h AUDIO_STREAM_PORT` |
| RTSP | TCP | 48010 | +21 | `SUN rtsp.h RTSP_SETUP_PORT` |
| Web UI (PIN entry, not wire protocol) | TCP | 47990 | +1 | `SUN confighttp.cpp` |

The Host tells the Client the real RTSP URL in `/launch` (`sessionUrl0`) and the real video/audio/control ports in
RTSP `SETUP` replies (`Transport: server_port=`), so the table is only the fallback (`MCC RtspConnection.c`
`performRtspHandshake`, `parseServerPortFromTransport`: falls back to 47998/48000/47999).

Order of a Stream:

1. `GET /serverinfo` (HTTP or HTTPS), learn version, codecs, state.
2. Pairing (once): HTTP `/pair` ×5, then one HTTPS `/pair` check.
3. `GET /applist` (HTTPS).
4. `GET /launch` or `/resume` (HTTPS): sends the AES key, receives the RTSP URL.
5. RTSP OPTIONS, DESCRIBE, SETUP×3, ANNOUNCE, PLAY (TCP 48010).
6. UDP pings to the video and audio ports; ENet connect to the control port; START A / START B.
7. Video, audio and input flow. `GET /cancel` (HTTPS) or a control-stream termination ends it.

## 1. HTTP layer common to every request

* Every request is `GET` with a query string, except Apollo's `POST /actions/clipboard` (section 9).
  Responses are XML, root element `<root status_code="200" [status_message="..."]>`; the HTTP status is 200
  even when `status_code` is an error. (`SUN nvhttp.cpp serverinfo`, `launch`, etc. build a `pt::ptree` and
  `write_xml`.) Parse `status_code` from the XML; treat 401/other HTTP statuses as transport errors.
* Every request carries `uniqueid=<16 hex chars>` and `uuid=<32 hex chars, random v4 UUID without dashes>`
  (`MCC Pairing.c buildRequestData`, `generateUuidHex`). The `uuid` is a per-request nonce; the Host ignores it.
  `uniqueid` is a client-chosen id. Moonlight-common-c and Moonlight use the fixed `0123456789ABCDEF` for
  Sunshine-compatible hosts and for GFE ("MJOLNIR" state falls back to it, `MCC Pairing.c handleGetServerCertStage`);
  `QT` uses a true per-client id on non-Nvidia hosts (`QT backend/nvhttp.cpp` `m_UseTrueUid`). lumen should use its
  own random 16-hex-char id, stored with the identity (see section 2.4 about multi-client hosts).
* **HTTP port (47989)**: no TLS. Allowed: `/serverinfo`, `/pair`. (`SUN nvhttp.cpp start`, `http_server.resource`.)
* **HTTPS port (47984)**: TLS with **mutual authentication**. The Host requires a client certificate
  (`verify_fail_if_no_peer_cert`, `SUN nvhttp.cpp` line ~98) and accepts only certificates added at pairing.
  The Client must (a) present its own pairing certificate and (b) pin the Host certificate it received as
  `plaincert` during pairing; the Host cert is self-signed (RSA 2048, CN "Sunshine Gamestream Host",
  `SUN httpcommon.cpp` `gen_creds(..., 2048)`), so hostname/CA validation does not apply. Allowed:
  `/serverinfo`, `/applist`, `/appasset`, `/launch`, `/resume`, `/cancel`, `/pair` (only the final
  `phrase=pairchallenge`), plus Apollo's `/actions/clipboard`. Sunshine (2026.1210, tested) fails a resumed TLS session with an InternalError alert, so the Client must not resume TLS sessions (lumen turns resumption off).
* Timeouts: 5 s for ordinary requests; **no timeout** for the first pairing request (the Host holds the reply
  until a person types the PIN) (`MCC Pairing.c emitGetServerCertRequest`, `PAIRING_REQUEST_TIMEOUT_MS = 5000`).
  `/launch` gets a longer timeout (QT: `LAUNCH_TIMEOUT_MS`).
* A query value is hex (lowercase) for every binary field. Case does not matter to the Host
  (`SUN util::from_hex_vec`), but Apollo's OTP hash is compared as text (section 9).

## 2. Pairing

One-time, 4 digit PIN. After it, the Host has the Client's certificate in its list and the Client has pinned
the Host's. Sources: client `MCC Pairing.c` (`LiNextPairingStep` and `handle*Stage` functions), Host
`SUN nvhttp.cpp` (`pair`, `start_pairing_session`, `getservercert`, `clientchallenge`, `serverchallengeresp`,
`clientpairingsecret`), `SUN crypto.cpp` (`gen_aes_key`, `hash`, `sign256`, `verify256`), and `QT backend/nvpairingmanager.cpp`.

### 2.1 Client material

* An RSA key pair and a self-signed X.509 certificate, generated once and stored. Sunshine does not check key
  size or subject; Moonlight uses RSA 2048, SHA-256, 20-year validity, CN "NVIDIA GameStream Client"
  (`QT backend/identitymanager.cpp`). The Client sends its PEM text (hex-encoded) during pairing.
* A 4 digit PIN shown to the person (`MCC Pairing.c LiGeneratePairingPin`; Apollo/Sunshine Web UI accepts any digits).
* `devicename=<name>` shown in the Host's list of clients (`MCC` validates with `isValidDeviceName`; QT sends the
  machine name). Apollo rewrites the legacy default name `roth` to "Legacy Moonlight Client"
  (`APO nvhttp.cpp pair`).

### 2.2 Steps

Hash H is **SHA-256 for Host app version major >= 7** (Sunshine and Apollo always report 7.x), SHA-1 for older
GFE (`MCC Pairing.c configureHashAlgorithmForAppVersion`; Sunshine always uses SHA-256, `SUN crypto.cpp hash`).
lumen can support SHA-256 only (Gen 7+), see section 12.

All requests are `GET`, HTTP port unless noted, with the common `uniqueid` and `uuid`. Pairing requests also carry
`devicename=<name>&updateState=1` (`MCC Pairing.c emitPairRequest`). Steps 2-5 must follow in order or the Host
fails the pairing ("Out of order call", `SUN nvhttp.cpp` `PAIR_PHASE`).

| # | Request (query after the common fields) | Reply fields | Client action |
|---|---|---|---|
| 0 | `GET /serverinfo` | `appversion`, `state` | Pick hash by `appversion` major. |
| 1 | `GET /pair?phrase=getservercert&salt=<32 hex>&clientcert=<hex of PEM>` **(blocks until the PIN is entered; no timeout)** | `paired=1`, `plaincert=<hex of server PEM>` | Decode and keep `plaincert` (this is the cert to pin). Empty `plaincert` means another pairing is already running. |
| 2 | `GET /pair?clientchallenge=<32 hex>` | `paired=1`, `challengeresponse=<hex>` | see below |
| 3 | `GET /pair?serverchallengeresp=<64 hex>` | `paired=1`, `pairingsecret=<hex>` | see below |
| 4 | `GET /pair?clientpairingsecret=<hex>` | `paired=1` (or `0` on failure) | Done on the Host side; the Client is now in its list. |
| 5 | `GET https://host:47984/pair?phrase=pairchallenge` (TLS, using the pinned cert and the client cert) | `paired=1` | Proves the HTTPS side accepts the Client. Host replies 1 unconditionally (`SUN nvhttp.cpp pair`). |

Crypto for steps 1-4 (`MCC Pairing.c`; Host mirror in `SUN nvhttp.cpp`):

1. **Step 1.** `salt` = 16 random bytes. `aesKey` = first 16 bytes of `H(salt || pin_ascii)`
   (`emitGetServerCertRequest`; Host `crypto::gen_aes_key`). The Host derives the same key from the PIN a person typed
   into its Web UI, so a wrong PIN produces a different key and step 3 fails.
2. **Step 2.** `challenge` = 16 random bytes; send `AES-128-ECB(aesKey, challenge)` (no padding, 16 bytes = 1 block)
   (`handleGetServerCertStage`/`handleClientChallengeStage`).
   Host reply `challengeresponse` = `AES-128-ECB(aesKey, H(challenge || serverCertSignature || serverSecret) || serverChallenge)`
   with 16-byte `serverSecret` and 16-byte `serverChallenge`; `serverCertSignature` is the **signature bytes of the
   Host's X.509 certificate** (`X509_get0_signature`, `SUN crypto::signature`; `MCC PltGetCertSignature`).
   Decrypted length is `len(H) + 16` (48 for SHA-256, padded to a multiple of 16).
3. **Step 3.** Decrypt `challengeresponse`; first `len(H)` bytes are `serverResponse`, next 16 are `serverChallenge`.
   `clientSecret` = 16 random bytes. Send
   `AES-128-ECB(aesKey, H(serverChallenge || clientCertSignature || clientSecret))` padded with zeros to 32 bytes
   (`handleServerChallengeRespStage`, `computeChallengeHash`; the Host decrypts to `clienthash`).
   Host reply `pairingsecret` = `serverSecret(16) || signature`, where signature = RSA PKCS#1 v1.5 SHA-256
   signature of `serverSecret` by the Host's private key (`SUN serverchallengeresp`, `crypto::sign256`).
4. **Verify (client side, before step 4).** Verify that signature with the public key of `plaincert`
   (failure = "MITM detected"). Then check `H(challenge || serverCertSignature || serverSecret) == serverResponse`
   (failure = wrong PIN) (`handleClientPairingSecretStage`).
5. **Step 4.** Send `clientpairingsecret` = `clientSecret(16) || RSA-SHA256-signature(clientKey, clientSecret)`.
   Host checks `H(serverChallenge || clientCertSignature || clientSecret) == clienthash` and the signature with the
   client's certificate; on success it stores the certificate (`SUN clientpairingsecret`, `add_authorized_client`).

Notes for lumen:

* `signature` in both certificates means the certificate's own outer signature value (BIT STRING contents), not
  a hash of the certificate. A Rust X.509 crate that exposes `signature_value` gives exactly this.
* Moonlight signs with the default digest of the key (SHA-256 for RSA) (`MCC PlatformCrypto.c getDigestForKey`).
* If any step fails, a Client that got past step 1 sends `GET /unpair` (HTTP) so the Host drops its half-finished state
  (`MCC Pairing.c failWithUnpair`). Sunshine registers **no** `/unpair` route (it replies 404 via `not_found`; its
  half-finished state expires by itself, see 2.3), so the call is best-effort. lumen instead sends the Pairing cancel request, a `/pair` step that always fails (`clientpairingsecret=00`), because both Sunshine and Apollo drop the pending pairing when a step fails, whatever phase it is in, while neither has an `/unpair` route and Apollo ignores an unknown `phrase` (404, session kept) (`SUN`/`APO nvhttp.cpp fail_pair`).
* Never log the PIN, `aesKey`, certificates or keys.

### 2.3 Host-side pairing rules that change what lumen sees

* **Sunshine (current `ref/`)** keeps one pending pairing per `uniqueid`, with an id and an expiry. A second
  `getservercert` with the same `uniqueid` gets `status_code=409` ("A pairing session with this uniqueid already
  exists") unless the old one is abandoned; too many pending pairings get 503; an expired one 408
  (`SUN nvhttp.cpp start_pairing_session`). The PIN is entered in the Web UI as
  `POST /api/pin {pairing_id, pin, name}`, where `pairing_id` comes from `GET /api/pin` (list of pending pairings)
  (`SUN confighttp.cpp` ~1898-1979). Older Sunshine used `POST /api/pin {pin, name}` with no `pairing_id`.
* **Apollo** (`APO nvhttp.cpp pair`): the same five steps, plus (a) `403 "Pairing is disabled for this instance"`
  when pairing is switched off, (b) the optional `otpauth` parameter on step 1 (section 9.1), (c) the device name
  becomes the Host's client entry, whose permissions (section 9.2) apply afterwards, (d) a later pairing with the same
  `uniqueid` replaces the previous pending state.
* The PIN is a string of digits; the Host's `pin` check "must be numeric" (`APO nvhttp.cpp pin`).

### 2.4 Unique id warning

Sunshine and Apollo identify a Client by certificate, not by `uniqueid` (uniqueid is only the key for the pending
pairing). Two Clients sharing `0123456789ABCDEF` cannot pair at the same time (409 above). Use a random id.

## 3. `serverinfo`, `applist`, `launch`, `resume`, `cancel`

### 3.1 `GET /serverinfo` (HTTP or HTTPS)

Over HTTPS (client cert presented) the reply contains the Client's pair status and the real MAC; over plain HTTP
`PairStatus` is 0 and `mac` is `00:00:00:00:00:00` (`SUN nvhttp.cpp serverinfo`). Always try HTTPS first once paired
(QT does, `QT backend/nvhttp.cpp getServerInfo`), fall back to HTTP for an unpaired Host.

Fields lumen needs:

| Element | Meaning |
|---|---|
| `hostname` | Display name. |
| `appversion` | `7.1.431.-1` on Sunshine (`SUN nvhttp.h VERSION`); Apollo the same. Parse as 4 dotted integers (last may be negative). Drives every Gen check in section 12. |
| `GfeVersion` | `3.23.0.74` (fake). Ignore except for display. |
| `uniqueid` | The Host's id. |
| `HttpsPort`, `ExternalPort` | HTTPS and HTTP ports, so a non-default base port works. |
| `mac` | For Wake-on-LAN (HTTPS only; `00:00:00:00:00:00` = not available). |
| `LocalIP`, `ExternalIP` | Addresses; for IPv6 requests Sunshine returns `127.0.0.1` as `LocalIP` and clients must ignore it. |
| `ServerCodecModeSupport` | Bitmask `SCM_*` (table in 5.2). |
| `MaxLumaPixelsHEVC` | `1869449984` when HEVC is available, else `0`. |
| `PairStatus` | 1 when the HTTPS client is accepted. |
| `currentgame` | Id of the running app, `0` if none. Combine with `state`: the Host keeps stale values, so trust it only when `state` ends with `_SERVER_BUSY` (`QT nvhttp.cpp getCurrentGame`). |
| `state` | `SUNSHINE_SERVER_FREE` or `SUNSHINE_SERVER_BUSY` |
| **Apollo only** | `Permission` (u32 bitmask, section 9.2), `VirtualDisplayCapable`, `VirtualDisplayDriverReady`, one `ServerCommand` element per configured command (section 9.4), `currentgameuuid` (`APO nvhttp.cpp serverinfo`, ~lines 900-1005). |

### 3.2 `GET /applist` (HTTPS)

Reply: `<root status_code="200"><App><IsHdrSupported>0|1</IsHdrSupported><AppTitle>..</AppTitle><ID>n</ID></App>...`.
Apollo adds `<UUID>` and `<IDX>` per app and returns one fake app "Permission Denied" (`ID` 114514) when the Client
lacks list permission (`APO nvhttp.cpp applist`). Sunshine `app.id` is an integer string; Apollo may also address apps by
UUID (9.1). `GET /appasset?appid=<id>&AssetType=2&AssetIdx=0` returns the PNG box art (`SUN nvhttp.cpp appasset`); desktop
use does not need it.

### 3.3 `GET /launch` (HTTPS), start an app and a Stream

Required: `rikey`, `rikeyid`, `localAudioPlayMode`, `appid` (Sunshine returns 400 "Missing a required launch
parameter" otherwise, `SUN nvhttp.cpp launch`). Fields the Host reads (`SUN nvhttp.cpp make_launch_session`,
`APO nvhttp.cpp make_launch_session`; the Client side is `QT backend/nvhttp.cpp startApp`):

| Parameter | Value |
|---|---|
| `appid` | App id from `/applist` (0 or the desktop app). |
| `mode` | `<width>x<height>x<fps>`. Sunshine parses ints; Apollo parses fps as a float and multiplies by 1000 if < 1000 (so `60` and `59.94` both work), and caps resolution (`config::cap_stream_resolution`). Falls back to 1920x1080x60 if malformed. |
| `rikey` | 32 hex chars = 16 random bytes: **the AES-128 key for the whole Stream** (RTSP, control, video, audio and input are all keyed from it). Treat as a secret. |
| `rikeyid` | Decimal i32: the first 4 bytes of the 16-byte IV, **big-endian** (`QT startApp: qFromBigEndian`). It is the base of the audio IV (section 7) and the first 4 bytes of the RTSP/control IV when `corever < 1`. |
| `localAudioPlayMode` | `1` plays audio on the Host too; `0` mutes the Host. |
| `sops` | `1` lets the Host change its own resolution to match. |
| `additionalStates` | `1` (GFE legacy, harmless). |
| `surroundAudioInfo` | `(channelMask << 16) | channelCount`; stereo = `0x30002` = `196610` (the Host default) (`MCC Limelight.h SURROUNDAUDIOINFO_FROM_AUDIO_CONFIGURATION`). |
| `surroundParams` | Optional custom Opus surround layout string. |
| `gcmap`, `remoteControllersBitmap`, `gcpersist` | Gamepad masks. lumen sends `0`, `0`, `0` (no gamepads). |
| `hdrMode` | `0` (lumen has no HDR modes in v1). |
| `corever` | `1` = "RTSP encryption + video encryption + control stream v2 supported". **Send `corever=1`** (`MCC Connection.c LiGetLaunchUrlQueryParameters`). Without it the Host uses plain RTSP (`rtsp://`) and, on Sunshine, cannot enforce encryption. |
| `continuousAudio` | `0` (Sunshine extension). |
| **Apollo** `virtualDisplay`, `scaleFactor`, `appuuid` | See section 9. |

Reply on success: `<root status_code="200"><sessionUrl0>rtspenc://<host>:48010</sessionUrl0><gamesession>1</gamesession></root>`.
The scheme is `rtspenc://` when `corever >= 1`, `rtsp://` otherwise (`SUN nvhttp.cpp make_launch_session`: `rtsp_url_scheme`).
Failures: 400 an app already running (use `/resume`) or missing parameter; 403 encryption is mandatory on the Host and the
Client sent no `corever`; 503 encoder/display initialisation failed (`SUN nvhttp.cpp launch`).

### 3.4 `GET /resume` (HTTPS)

Same fields as `/launch` minus `appid` and `localAudioPlayMode` (newer Moonlight sends it and Sunshine honours it when no
Stream is active). Required: `rikey`, `rikeyid`. 503 if nothing is running (`SUN nvhttp.cpp resume`). A new `rikey` is
generated per `/resume`, so a reconnect always re-keys. Reply is the same `sessionUrl0` plus `<resume>1</resume>`.
Apollo also accepts `/launch` for the running app and treats it as a resume (`APO nvhttp.cpp launch`:
"Resuming app from launch app path").

### 3.5 `GET /cancel` (HTTPS)

Reply `<cancel>1</cancel>`. Terminates every Stream on the Host and quits the running app (`SUN nvhttp.cpp cancel`).
Apollo requires the `launch` permission (403 otherwise). To leave the app running, do not call `/cancel`: just close the Stream
(termination message, section 6.5).

## 4. RTSP setup (TCP, port 48010)

Sources: Client `MCC RtspConnection.c performRtspHandshake`, `initializeRtspRequest`, `sealRtspMessage`, `SdpGenerator.c`;
Host `SUN rtsp.cpp cmd_option/cmd_describe/cmd_setup/cmd_announce/cmd_play`, `respond`.

### 4.1 Framing

* RTSP/1.0 text, but each **request uses its own TCP connection** on current Hosts (Sunshine closes after the reply). The
  ENet-carried variant (`rtspru://`) exists only for Gen 5-7 GFE below 7.1.404 (`MCC RtspConnection.c:951 useEnet`); lumen
  does not need it.
* Every request has `CSeq: <n>` (increment per request), `X-GS-ClientVersion: <v>` and `Host: <ip>` where
  `X-GS-ClientVersion` is `14` for Gen 7 (`MCC performRtspHandshake`: 10 for Gen 3, 11, 12, 13, 14).
* **Encrypted RTSP** (`rtspenc://` in the launch reply). Each message is:

  | Offset | Size | Field |
  |---|---|---|
  | 0 | 4 | BE: `0x80000000 | plaintext_length` |
  | 4 | 4 | BE: sequence number (client: 1, 2, 3... across the whole handshake, `encryptionSequenceNumber++` before use) |
  | 8 | 16 | AES-GCM tag |
  | 24 | n | AES-128-GCM ciphertext of the full RTSP text (headers + body) |

  Key is `rikey`. IV is 12 bytes: bytes 0-3 sequence number **little-endian**, bytes 4-9 zero, byte 10 `'C'` (client) or
  `'H'` (host), byte 11 `'R'` (`MCC sealRtspMessage`; `SUN rtsp.cpp respond`). No additional authenticated data. The client
  counter runs across the whole handshake (not reset per TCP connection); the Host keeps its own counter per launch
  (`session.rtsp_iv_counter`), so decrypt each reply with the sequence number in its header.

### 4.2 Message sequence

The target URL is the `sessionUrl0` string from `/launch`. Sunshine only looks at the `streamid=` part of the target.

| Step | Request | Headers/body | Reply |
|---|---|---|---|
| 1 | `OPTIONS <url> RTSP/1.0` | none | 200 |
| 2 | `DESCRIBE <url>` | `Accept: application/sdp`, `If-Modified-Since: Thu, 01 Jan 1970 00:00:00 GMT` | 200 + SDP (4.3) |
| 3 | `SETUP streamid=audio/0/0` | `Transport: unicast;X-GS-ClientPort=50000-50001`, `If-Modified-Since: ...` | 200, `Session: DEADBEEFCAFE;timeout = 90`, `Transport: server_port=<audio port>`, `X-SS-Ping-Payload: <16 chars>` |
| 4 | `SETUP streamid=video/0/0` | as above plus `Session: <id from step 3>` | 200, `server_port=<video port>`, `X-SS-Ping-Payload` |
| 5 | `SETUP streamid=control/13/0` | as above | 200, `server_port=<control port>`, `X-SS-Connect-Data: <u32>` |
| 6 | `ANNOUNCE streamid=control/13/0` | `Session`, `Content-type: application/sdp`, `Content-length`, SDP body (4.4) | 200 |
| 7 | `PLAY /` (>= 7.1.431: single PLAY) | `Session` | 200 |

(`MCC performRtspHandshake`: audio SETUP, video SETUP, control SETUP, ANNOUNCE with
`controlStreamId = APP_VERSION_AT_LEAST(7,1,431) ? "streamid=control/13/0" : "streamid=control/1/0"`; before 7.1.431 the
ANNOUNCE target is `streamid=video` and PLAY is sent twice, for `streamid=video` and `streamid=audio`.)

The `Session` value is the part of the `Session` reply header before `;` (`MCC` splits with `strtok_r ";"`).
`X-SS-Ping-Payload` (16 ASCII chars, hex of 8 random bytes, `SUN make_launch_session av_ping_payload`) identifies this Stream in the UDP
pings (6.1, 5.1, 7.1). `X-SS-Connect-Data` is a random u32 sent as the ENet connect `data` (6.1). Both are only sent
when the Client announced `x-ml-general.featureFlags` bit 0x02 (`ML_FF_SESSION_ID_V1`) in step 6 (`MCC SdpGenerator.c
getAttributesList`); the Host sends them regardless.

### 4.3 DESCRIBE reply, what the Host advertises (`SUN rtsp.cpp cmd_describe`)

SDP lines (`a=name:value`):

* `x-ss-general.featureFlags:<u32>` platform capabilities (e.g. pen/touch, `LI_FF_PEN_TOUCH_EVENTS = 0x01`,
  `LI_FF_CONTROLLER_TOUCH_EVENTS = 0x02`; `MCC Limelight.h`). Pen/touch events must only be sent when bit 0x01 is set
  (`MCC InputStream.c LiSendTouchEvent` returns `LI_ERR_UNSUPPORTED` otherwise).
* `x-ss-general.encryptionSupported:<u32>` and `x-ss-general.encryptionRequested:<u32>`, bits `SS_ENC_CONTROL_V2=0x01`,
  `SS_ENC_VIDEO=0x02`, `SS_ENC_AUDIO=0x04` (`MCC Limelight-internal.h`). Sunshine always supports control v2 and audio; video
  appears unless the Host's encryption mode is `never`; `mandatory` also requests video and audio.
* `x-nv-video[0].refPicInvalidation:1` if the encoder can invalidate reference frames.
* Codec lines: `sprop-parameter-sets=AAAAAU` (HEVC), `a=rtpmap:98 AV1/90000`, `a=rtpmap:98 MPV/90000` (MPEG-2),
  `a=rtpmap:98 H263-1998/90000`. The Client picks its video format from these together with `ServerCodecModeSupport`
  (`MCC VideoFormats.c chooseVideoFormat`).
* Opus surround layouts: `a=fmtp:97 surround-params=<channels><streams><coupled><mapping digits...>` repeated (stereo, 5.1,
  7.1, and high-quality variants). Format: one digit each for channel count, stream count and coupled stream count, then
  one digit per channel giving the mapping (`SUN rtsp.cpp` the `audio::stream_configs` loop; parse `MCC RtspConnection.c
  parseOpusConfigFromParamString`). Order matters: standard 2.0, 5.1, 7.1, then high-quality 5.1, 7.1; a custom
  `surroundParams` from `/launch` is emitted first, twice.

### 4.4 ANNOUNCE body, what the Host reads (`SUN rtsp.cpp cmd_announce`, `MCC SdpGenerator.c`)

SDP header from the Client: `v=0`, `o=android 0 14 IN IPv4 <host ip>`, `s=NVIDIA Streaming Client`, then one `a=name:value`
line per attribute (CRLF), then `t=0 0` and `m=video <video port>  ` (`MCC fillSdpHeader/fillSdpTail`). The Host parses `a=`
lines into a map by `name` (line split at the first `:`; trailing space trimmed) and **requires** (throws -> 400) the ones
without defaults. The values lumen must send, with where the Host reads them:

| Attribute | Value from lumen | Host field |
|---|---|---|
| `x-nv-video[0].clientViewportWd` / `Ht` | stream width / height | `monitor.width/height` |
| `x-nv-video[0].maxFPS` | fps (integer) | `monitor.framerate` |
| `x-nv-video[0].clientRefreshRateX100` | fps*100 (>= 7.1.x only) | `monitor.framerateX100` |
| `x-nv-video[0].packetSize` | UDP payload bytes per video packet; keep a multiple of 16; minus 32 (`sizeof(ENC_VIDEO_HEADER)`: 12-byte IV + u32 frame number + 16-byte tag) when video is encrypted. Typical 1392 (local) / 1024 (remote). | `packetsize` |
| `x-nv-video[0].rateControlMode` `4`, `timeoutLengthMs` `7000`, `framesWithInvalidRefThreshold` `0` | constants | ignored/legacy |
| `x-nv-video[0].initialBitrateKbps`, `initialPeakBitrateKbps`, `x-nv-vqos[0].bw.minimumBitrateKbps`, `bw.maximumBitrateKbps` | bitrate*0.80, capped 100000 (minus 500 when remote) | `monitor.bitrate` (reads `bw.maximumBitrateKbps`) |
| `x-ml-video.configuredBitrateKbps` | the user's bitrate | host FEC budget |
| `x-nv-video[0].videoEncoderSlicesPerFrame` | `1` | `slicesPerFrame` |
| `x-nv-video[0].maxNumReferenceFrames` | `0` (decoder can handle many) or `1` | `numRefFrames` |
| `x-nv-vqos[0].bitStreamFormat` | `0` H.264, `1` HEVC, plus AV1/MPEG-2/H.263+ codes (`MCC VideoFormats.c getVideoBitStreamFormat`) | `videoFormat` |
| `x-nv-clientSupportHevc` | `0` or `1` | legacy |
| `x-nv-video[0].dynamicRangeMode` | `0` SDR, `1` HDR | `dynamicRange` |
| `x-nv-video[0].encoderCscMode` | `(colorSpace << 1) | colorRange`; use Rec.709 limited `2`, or Rec.709 full `3` for desktop text clarity (colorSpace `COLORSPACE_REC_709=1`, `COLOR_RANGE_FULL=1`, `MCC Limelight.h`) | `encoderCscMode` |
| `x-ss-video[0].chromaSamplingType` | `0` = YUV 4:2:0, `1` = YUV 4:4:4 (needs a 4:4:4 format in `NegotiatedVideoFormat`) | `chromaSamplingType` |
| `x-ss-video[0].intraRefresh` | `0` or `1` | `enableIntraRefresh` |
| `x-nv-vqos[0].fec.enable` `1`, `fec.minRequiredFecPackets` `2`, `fec.repairPercent` `20` (Gen 7: only the first two sent for Sunshine), `videoQualityScoreUpdateTime` `5000`, `qosTrafficType` `5` (video) / `x-nv-aqos.qosTrafficType` `4` (lumen sends `0` for both: the mark makes a Wi-Fi roam hold packets longer, R74), `drc.enable` `0` | constants | `minRequiredFecPackets`, qos types (DSCP) |
| `x-nv-aqos.packetDuration` | `5` or `10` ms audio packet length | `audio.packetDuration` |
| `x-nv-audio.surround.numChannels`, `channelMask`, `enable`, `AudioQuality` | from the chosen layout; `AudioQuality` `1` = high-quality surround | `audio.channels/mask/enable` |
| `x-nv-general.useReliableUdp` | `13` (only Gen >= 7.1.431; selects encrypted control v2) or `1` | `controlProtocolType` |
| `x-nv-general.featureFlags` | `135`, or `167` (bit 0x20 `NVFF_AUDIO_ENCRYPTION` added) when audio is encrypted (`MCC SdpGenerator.c addGen5Options`) | `nvFeatureFlags` |
| `x-ml-general.featureFlags` | `3` = `ML_FF_FEC_STATUS (1) | ML_FF_SESSION_ID_V1 (2)` | `mlFeatureFlags` |
| `x-ss-general.encryptionEnabled` | the subset of `SS_ENC_*` the Client turns on (always `0x01` if offered; `0x02` video and `0x04` audio if wanted/requested) | `encryptionFlagsEnabled` |

Defaults the Host fills when an attribute is missing are listed at `SUN rtsp.cpp` lines ~1089-1103 (`args.try_emplace(...)`).
The Host rejects the ANNOUNCE (400) when `encryption mode` is `mandatory` and the Client did not enable both video and audio
encryption (`SUN rtsp.cpp` ~1279).

Desktop choices for lumen: no gamepad, 1 slice, `x-nv-video[0].maxFPS` from the user's setting, 4:2:0 or 4:4:4 as
negotiated, `encoderCscMode` full range Rec.709, encryption: always `0x01`, plus `0x02 | 0x04` whenever the Host supports them
(CPU cost is small with AES-NI/ARMv8 crypto).

## 5. Video

### 5.1 UDP start-up

Open a UDP socket (any local port), and from it send a **ping to the Host's video port every 500 ms** until frames
arrive, so the Host learns the Client's address and NAT mapping (`MCC VideoStream.c VideoPingThreadProc`):

* With `X-SS-Ping-Payload`: 20 bytes = the 16 ASCII payload chars + 4-byte **BE** counter (1, 2, 3...) (`MCC Video.h SS_PING`).
* Without it: the 4 ASCII bytes `PING` (legacy, address-based; `SUN stream.cpp` `bytes == 4`).

The Host maps `ping->payload` to the Stream (`SUN stream.cpp` ~1525). The same applies to the audio port on its own
socket (`MCC AudioStream.c AudioPingThreadProc`). Start the audio pinger **before** RTSP PLAY (GFE 3.22 waits for it,
`MCC AudioStream.c` comment).

### 5.2 Codecs

`ServerCodecModeSupport` (from `/serverinfo`) and the Client's wanted format (`MCC Limelight.h`):

| Codec | `SCM_*` (host support) | `VIDEO_FORMAT_*` (stream) |
|---|---|---|
| H.264 8-bit 4:2:0 | `0x00000001` | `0x0001` |
| H.264 High 4:4:4 8-bit (Sunshine ext.) | `0x00040000` | `0x0004` |
| HEVC Main | `0x00000100` | `0x0100` |
| HEVC Main10 | `0x00000200` | `0x0200` |
| HEVC RExt 4:4:4 8 / 10-bit (ext.) | `0x00080000` / `0x00100000` | `0x0400` / `0x0800` |
| AV1 Main8 / Main10 (ext.) | `0x00010000` / `0x00020000` | `0x1000` / `0x2000` |
| AV1 High 4:4:4 8 / 10-bit (ext.) | `0x00200000` / `0x00400000` | `0x4000` / `0x8000` |
| MPEG-2, H.263+ (ext.) | `0x00800000`, `0x02000000` | `0x10000`, `0x40000` |

`SUN nvhttp.cpp get_codec_mode_flags` builds the host mask. The frame content is an **Annex B** byte stream for H.264/HEVC
(start code `00 00 01` or `00 00 00 01`; `MCC VideoDepacketizer.c getAnnexBStartSequence`); AV1, MPEG-2 and H.263+ are
forwarded without NAL parsing and need `lastPayloadLen` (5.4). An IDR frame carries the parameter sets (SPS/PPS, plus VPS for
HEVC) in front. YUV 4:4:4 uses the 4:4:4 profiles above.

### 5.3 Packet layout (`SUN stream.cpp video_packet_raw_t`, `MCC Video.h`)

Every UDP datagram is one **shard** of a Reed-Solomon block (5.5):

```
(only if video encryption is on) ENC_VIDEO_HEADER, 32 bytes:
    iv[12]            AES-GCM IV (host-chosen, see below)
    frameNumber u32   LE   frame index in clear, for early drop
    tag[16]           GCM tag
then the (decrypted) shard, blocksize = packetSize + 16 bytes:
    RTP header (12 bytes)
        header      u8   0x90 = 0x80 (RTP v2) | 0x10 (extension flag; always set)
        packetType  u8   0 (unused)
        sequence    u16  BE   increments for every shard, including parity
        timestamp   u32  BE   90 kHz clock
        ssrc        u32  BE   0
    reserved        4 bytes   (the RTP extension; skipped)
    NV_VIDEO_PACKET (16 bytes)
        streamPacketIndex  u32 LE   (24-bit running packet index << 8)
        frameIndex         u32 LE
        flags              u8   0x01 contains-pic-data, 0x02 end-of-frame, 0x04 start-of-frame
        extraFlags         u8   0x01 = long-term-reference frame
        multiFecFlags      u8   always 0x10
        multiFecBlocks     u8   bits 4-5 = current FEC block number; bits 6-7 = last block number
        fecInfo            u32 LE  see below
    payload  (packetSize - 16 bytes)
```

`MCC RtpVideoQueue.c RtpvAddPacket` reads these (`dataOffset = 12 + 4`), `SUN stream.cpp` ~1763-1825 builds them. Fields in
`fecInfo`: bits 22-31 = **data shards in the block**, bits 12-21 = **this shard's index** inside the block (0-based, data then
parity), bits 4-11 = **FEC percentage**. The sequence number of the first shard of a block equals
`seq_of_any_shard - index`.

Encrypted video: IV is 12 bytes, bytes 0-7 a 64-bit little-endian counter, byte 11 `'V'`, others zero
(`SUN stream.cpp` ~1839; the Client does not construct IVs, it reads `iv[12]` from the header). AES-128-GCM, key `rikey`,
no AAD, plaintext = the whole `blocksize` shard starting at the RTP header. The Client discards a packet whose
`frameNumber` is older than the current frame before decrypting (`MCC VideoStream.c`).

Cost of opening on the Client: on the AMD Ryzen 7 9800X3D desktop (AES-NI, 2026-12-24), decrypting adds about 0.7 µs per
packet (0.67-0.70 µs over three runs; 0.82-0.89 µs encrypted vs 0.15-0.19 µs plain, 1360-byte packets). At a 100 Mbps
Stream (about 9,200 packets/s) that is about 6.5 ms of CPU per second, well under 1% of one core.

On the ThinkPad T490 (Intel Core i7-8565U, AES-NI, 2026-12-28, mains power, `performance` governor, idle), three runs:

| Run | Plain (µs/packet) | Encrypted (µs/packet) | Opening adds (µs/packet) |
|---|---|---|---|
| 1 | 0.26 | 1.06 | 0.80 |
| 2 | 0.26 | 1.05 | 0.79 |
| 3 | 0.27 | 1.05 | 0.79 |

At a 100 Mbps Stream that is about 7.4 ms of CPU per second, under 1% of one core (0.74%), about 13-19% more than the
desktop. Measured by the ignored test `opening_cost` in `crates/lumen-proto/tests/video_encryption.rs`; see
`journal/2026-12-14-T48-t490-opening-cost/README.md` (desktop) and `journal/2026-12-28-T127-t490-opening-cost/README.md`
(T490). Not measured under sustained load, on battery, or with the laptop hot.

### 5.4 Frame assembly

1. After FEC recovery (5.5), the data shards of a block, in index order, are concatenated (payload only, header skipped).
   A frame can span up to **4 FEC blocks** (`multiFecBlocks`), blocks are consecutive, and shards of a later block never
   arrive before the earlier one completes in the Host's send order (`SUN stream.cpp` `MAX_FEC_BLOCKS = 4`).
2. The very first bytes of the frame are the **short frame header** (`SUN stream.cpp video_short_frame_header_t`,
   `MCC VideoDepacketizer.c` ~990-1050):

   | Offset | Size | Field |
   |---|---|---|
   | 0 | 1 | `headerType`: `0x01` = 8-byte header (what Sunshine sends). `0x81` = long GFE header, 44 bytes in app version >= 7.1.450 (41 in [7.1.446, 7.1.450), 24 in [7.1.415, 7.1.446)). |
   | 1 | 2 | `frame_processing_latency` (Sunshine ext., 1/10 ms; 0 = unknown) |
   | 3 | 1 | frame type: `1` P-frame, `2` IDR, `4` P with intra-refresh, `5` P after reference-frame invalidation |
   | 4 | 2 | `lastPayloadLen` (LE): length of the last packet's payload including this header, because AV1/MPEG-2/H.263+ cannot tolerate trailing zero padding. H.264/HEVC ignore trailing zeros. |
   | 6 | 2 | reserved |

   The video elementary stream starts at offset 8.
3. A frame is complete when the shard with `flags & EOF` of the last block has been received and every data shard of every
   block is present or reconstructed. Sequence numbers (u16) and frame indexes (u32) wrap; compare with serial-number
   arithmetic (`MCC isBefore16/isBefore32`).
4. Loss handling: a frame that cannot be completed is dropped and reported (control messages 6.3). The Client must then wait
   for an IDR frame (or a frame after a successful reference invalidation) before decoding again.

### 5.5 Reed-Solomon FEC (video)

Systematic erasure code over GF(2^8) with the polynomial `0x11d` (`MCC nanors/deps/obl/gf2_8_tables.h`: `GF2_8_EXP[8]=29`,
`nanors/t/00util/test.c` states "polynomial 0x11d"). `data = ds` shards, `parity = ps` shards, `ds + ps <= 255`
(`MCC nanors/rs.c reed_solomon_new_static`). The parity matrix is Cauchy:

```
parity_row[j][i] = INV[ (ps + i) XOR j ]          for j in 0..ps-1, i in 0..ds-1
parity_shard[j]  = XOR over i of  GF_mul(parity_row[j][i], data_shard[i])
```

with `INV[x]` the multiplicative inverse in GF(2^8)/0x11d (this is the `RS8_USE_GAMESTREAM = 1` variant, `nanors/rs.h`;
the other branch in `rs.c` is not used). Recovery solves for the missing data shards from any `ds` of the `ds + ps` shards.
Shard size is the full `packetSize + 16` bytes, **including the RTP header and the NV packet header** (`MCC RtpVideoQueue.c`:
`receiveSize = packetSize + MAX_RTP_HEADER_SIZE`; `SUN stream.cpp` `blocksize`; short shards are zero-padded). That means
after recovery the header of a rebuilt data shard is valid (the Client re-fills `sequence`/`frameIndex` anyway,
`RtpVideoQueue.c` ~360-372).

Block geometry (`SUN stream.cpp fec::encode`, `max_data_shards`): `parity = ceil(data * percent / 100)`; if that falls below
`minRequiredFecPackets` the Host raises the percentage. Max data shards per block = `255*100 / (100 + percent)`; a frame
needing more shards is split into up to 4 blocks. The default FEC percentage is **20** (`config::stream.fec_percentage`).
Frames needing >= 1024 packets are not sent.

### 5.6 Version differences (video)

`multiFecBlocks`/`multiFecFlags` exist only when `APP_VERSION_AT_LEAST(7,1,431)` (`MCC RtpVideoQueue.c`: otherwise treated as a
single block). Frame header sizes above. FEC recovery requires Gen >= 5. Gen 3/4 use different RTP ports (47996) and TCP
control: lumen does not support them.

## 6. Control stream (ENet, UDP 47999)

Sources: `MCC ControlStream.c` (`startControlStream`, `sendMessageEnet`, `controlReceiveThreadFunc`, `lossStatsThreadFunc`),
`SUN stream.cpp` (`control_server_t`, `packetTypes`).

### 6.1 Transport

* **ENet** (reliable-UDP library; wire protocol is public ENet 1.3 with Moonlight's patches in `ref/moonlight-common-c/enet/`).
  Client creates one host with **48 channels** (`CTRL_CHANNEL_COUNT = 0x30`), 1 peer, and connects to the control port with the
  `connectData` = `X-SS-Connect-Data` value (`MCC startControlStream`). Peer timeout: 10 s (`enet_peer_timeout(peer, 2, 10000, 10000)`).
  Rust options: a maintained ENet port, or implement the subset needed (connect, reliable, unreliable, unsequenced, ack, ping,
  fragments, disconnect). Lumen's choice is outside this document.
* Channels (`MCC Limelight-internal.h`): `0x00` generic, `0x01` urgent (IDR/RFI requests), `0x02` keyboard, `0x03` mouse, `0x04` pen,
  `0x05` touch, `0x10-0x1F` gamepads, `0x20-0x2F` sensors. The Host accepts anything on any channel; GFE requires channel 0.
  Packets are sent **reliable** except high-rate mouse/pen/touch moves (sent unsequenced) and the per-frame FEC status
  (unsequenced). After a gap in the link, lumen moves its frame requests to the next of the channels `0x06` to `0x0C`
  (back to `0x01` after the last). ENet's ordered delivery would hold them behind a lost packet on `0x01`
  (`crates/lumen-proto/src/link_gap.rs`).
* ENet's resend wait doubles each time, so lumen also sends lost reliable packets again itself. When the Host acknowledges
  a packet, every reliable command sent 50 ms or more before that one and still unacknowledged goes out again at once, with
  the same ENet sequence numbers and a new sent time in the header. The Host still delivers each channel in order and ignores
  doubles (`crates/lumen-proto/src/resend.rs`).
* The Client sends a `0x0200` periodic ping every 100 ms (reliable) so ENet RTT stays fresh; the Host times out a Stream that
  stops sending (`SUN stream.cpp pingTimeout`, `config::stream.ping_timeout`).

### 6.2 Message framing and encryption

Plain (control v1; only when `encryption` is not agreed, below 7.1.431): `type u16 LE` followed by the payload; no length.

Encrypted (control v2, **required for Sunshine/Apollo >= 7.1.431**, `encryptedControlStream = APP_VERSION_AT_LEAST(7,1,431)`):

```
u16 LE  0x0001                       encrypted-message marker
u16 LE  length                       = 4 (seq) + 16 (tag) + ciphertext_len
u32 LE  seq                          per-direction counter, increments per message
u8[16]  tag                          AES-128-GCM tag
u8[..]  ciphertext                   of:  u16 LE type, u16 LE payloadLength, payload
```

(`MCC ControlStream.c NVCTL_ENCRYPTED_PACKET_HEADER`, `encryptControlMessage`; `SUN stream.cpp control_encrypted_p`.)
Key `rikey`. IV (12 bytes with `SS_ENC_CONTROL_V2`, which `x-ss-general.encryptionEnabled` bit 0x01 turns on): bytes 0-3 `seq`
little-endian, bytes 4-9 zero, byte 10 `'C'` for Client-to-Host or `'H'` for Host-to-Client, byte 11 `'C'`
(`MCC populateOutgoingIv`/`populateIncomingIv`). With control v2 not enabled, the old 16-byte IV (`iv[0] = (u8)seq`) applies (Nvidia
quirk); lumen should refuse to stream if the Host does not offer v2.
**Jumbo form**: when `4 + 16 + 4 + payload > 0xFFFF` use marker `0x0002`, `u32 length`, and an inner header of only `type u16`
(`MCC encryptJumboControlMessage`; Sunshine only). Needed for large clipboard payloads, never for desktop input.
A decrypted message of type `0x0001` is invalid, the Host stops the Stream if one appears (`SUN stream.cpp` ~1317).
Messages the Host sends unencrypted on an encrypted stream are dropped (`SUN stream.cpp` ~743).

### 6.3 Message types (control v2 Gen 7 table; `SUN stream.cpp packetTypes`, `MCC packetTypesGen7Enc`)

| Type | Name | Dir | Payload |
|---|---|---|---|
| `0x0305` | Start A | C->H | 2 bytes `00 00` (first message after connect, reliable, wait for the ENet ack; `MCC startAGen5`) |
| `0x0307` | Start B | C->H | 1 byte `00` |
| `0x0200` | Periodic ping | C->H | 8 bytes: `u32 LE 4`, `u32 LE 0` |
| `0x0201` | Loss stats | C->H | 32 bytes (**unused on Sunshine; moonlight-common-c sends it only before 7.1.415**, from then on just the periodic ping `0x0200`, `usePeriodicPing`; legacy body: `u32 0, u32 50 (interval ms), u32 1000, u64 lastGoodFrame, u32 0, u32 0, u32 0x14`) (`MCC lossStatsThreadFunc`) |
| `0x0204` | Frame stats | C->H | unused; Sunshine ignores |
| `0x5502` | Frame FEC status | C->H | `SS_FRAME_FEC_STATUS` (`MCC Video.h`): BE fields: `u32 frameIndex, u16 highestReceivedSeq, u16 nextContiguousSeq, u16 missingBeforeHighest, u16 totalData, u16 totalParity, u16 receivedData, u16 receivedParity, u8 fecPercent, u8 multiFecBlockIndex, u8 multiFecBlockCount`. Sent unsequenced when `x-ml-general.featureFlags` has `ML_FF_FEC_STATUS`; lets the Host pick FEC percentage. (note: the same numeric value `0x5502` is used on the Host-to-Client side for "Set RGB LED", a gamepad message lumen ignores; direction disambiguates.) |
| `0x0302` | Request IDR frame | C->H | 2 bytes `00 00` (urgent channel `0x01`) |
| `0x0301` | Invalidate reference frames (RFI) | C->H | `SS_RFI_REQUEST`, LE: `u32 firstFrame, u32 0, u32 lastFrame, u32 0, u32 0, u32 0` (24 bytes) (`MCC Video.h`); only if DESCRIBE had `refPicInvalidation` |
| `0x0350` | LTR frame ack | C->H | `u32 frameIndex, u32 0` (`SS_LTR_FRAME_ACK`) for long-term-reference frames (`extraFlags & 1`) |
| `0x0206` | Input data | C->H | Input packet (section 8): inner `u32 BE size, u32 LE magic, ...` |
| `0x0109` | Termination | H->C | `u32 BE errorCode` (extended form, >= 6 bytes). Special codes: `0x80030023` = graceful end (error 0 if any frame was seen), `0x800e9403` frame conversion failed, `0x800e9302` protected content (`MCC controlReceiveThreadFunc`) |
| `0x010e` | HDR mode | H->C | HDR enable + metadata (ignore for lumen) |
| `0x010b`, `0x5500`, `0x5501`, `0x5503`, `0x5504` | Rumble, triggers, motion, adaptive triggers, player LEDs | H->C | gamepad only: ignore |

Table differences between hosts (**lumen must handle**):

* The type numbers are the same in Sunshine and Apollo for 0x0200-0x0350 and 0x5500-0x5504 (Sunshine adds `0x5504` player LEDs; Apollo's table has
  was not confirmed to list `0x5503`/`0x5504`, but has `0x3000-0x3002`, section 9). `SUN stream.cpp` lists 17 types; `APO stream.cpp` lists 19.
* Moonlight (GFE) table for Gen 7 **without** control encryption (7.1.3xx - 7.1.430): input `0x0206`, termination `0x0100` (u16 reason),
  IDR via `0x0302` is not available (`supportsIdrFrameRequest = false`) (`MCC packetTypesGen7`).
* Gen 3/4/5 tables differ again (`MCC packetTypesGen3/4/5`); out of scope.

### 6.4 Start sequence

1. `enet_host_connect`, wait for CONNECT (10 s). 2. Send START A (reliable, `CTRL_CHANNEL_GENERIC`), wait for ack. 3. Send
START B. 4. Start the loss/ping thread (ping every 100 ms) and the input sender. 5. Request an IDR (`0x0302`) if no frame
arrives within a short time (Moonlight does this when the first frames are lost). (`MCC startControlStream`.)
The Host starts sending video after START A/B and the RTSP PLAY.

### 6.5 Ending

* Client ends: `enet_peer_disconnect` and optionally `GET /cancel` (only if the app should quit).
* Host ends: sends Termination `0x0109`; the Client must treat the peer disconnect (ENet `DISCONNECT` event) the same way.

## 7. Audio (UDP 48000)

Sources: `MCC AudioStream.c`, `RtpAudioQueue.c/h`; Host `SUN stream.cpp audioBroadcastThread` (~1935-2030), `encode_audio`, `audio.cpp`.

* Ping the audio port every 500 ms from the audio socket (5.1).
* Datagram: **RTP header** (12 bytes: `0x80`, `packetType`, `u16 BE sequence`, `u32 BE timestamp`, `u32 BE ssrc = 0`), then payload.
  * `packetType 97` = Opus data; timestamp advances by the packet duration in ms (5 or 10, `x-nv-aqos.packetDuration`).
  * `packetType 127` = FEC parity packet (below).
* Opus: 48 kHz, **raw Opus packets** (no Ogg), stereo or multistream with the layout from the DESCRIBE `surround-params`
  (stereo = 2 channels, 1 stream, 1 coupled, mapping `01`). Decode with libopus multistream; for a lost packet call the decoder
  with no data (PLC) (`MCC AudioStream.c decodeInputData`).
* **Encryption** (when `encryptionEnabled & 0x04`): payload is **AES-128-CBC with PKCS#7 padding**; key `rikey`; IV 16 bytes
  = `u32 BE (rikeyid + sequence)` followed by 12 zero bytes (`MCC AudioStream.c`: `ivSeq = BE32(avRiKeyId + rtp->sequenceNumber)`;
  Host: `SUN stream.cpp` `util::endian::big<uint32_t>(avRiKeyId + sequenceNumber)`). `avRiKeyId` is the `rikeyid` from `/launch`.
  Note: CBC here, GCM on the other streams.
* **FEC**: blocks of **4 data packets + 2 parity packets**, GF(2^8) Reed-Solomon (`RTPA_DATA_SHARDS 4`, `RTPA_FEC_SHARDS 2`).
  The block starts at a sequence number divisible by 4. The shard is the **payload after the RTP header** (the encrypted bytes
  when encryption is on, all four of the same length; shorter ones zero-padded). Parity packet = RTP header with `packetType 127`,
  `sequence = block_base_seq + 4 + shardIndex`, followed by `AUDIO_FEC_HEADER` (12 bytes: `u8 fecShardIndex`, `u8 payloadType = 97`,
  `u16 BE baseSequenceNumber`, `u32 BE baseTimestamp`, `u32 BE ssrc = 0`), then the parity bytes
  (`MCC RtpAudioQueue.h AUDIO_FEC_HEADER`, `SUN stream.cpp audio_fec_packet_t`). Rebuilt data packets get
  `packetType = payloadType`, `sequence = baseSeq + i`, `timestamp = baseTs + i * packetDuration` (`MCC RtpAudioQueue.c` ~459).
  **The parity matrix is not the video formula**: Moonlight and Sunshine overwrite the 2x4 matrix with the constant
  `{0x77,0x40,0x38,0x0e, 0xc7,0xa7,0x0d,0x6c}` (row-major, row = parity shard) (`MCC RtpAudioQueue.c:59`, `SUN stream.cpp` ~1941). Use it verbatim.
* Version differences: audio FEC is used from `7.1.415` (`MCC RtpAudioQueue.c:42`); before that audio is a plain RTP stream
  (and GFE audio encryption was negotiated with `x-nv-general.featureFlags & 0x20`).

## 8. Input packets

Sources: `MCC Input.h` (struct layouts), `MCC InputStream.c` (encoding: `LiSend*`), Host `SUN input.cpp` (`passthrough` overloads,
`PACKET_TYPE` dispatch, ~1453-1630), Apollo permission gates `APO input.cpp passthrough`.

### 8.1 Envelope

Every input event is a packet `size u32 BE | magic u32 LE | fields...`, where `size` = byte count after the `size` field itself
(`NV_INPUT_HEADER`). It is sent as control message type `0x0206` (section 6.3) on the channel by device (keyboard `0x02`,
mouse `0x03`, pen `0x04`, touch `0x05`). On an encrypted control stream the control layer does the encryption; input has no
second encryption layer (`MCC InputStream.c sendInputPacket`, branch `encryptedControlStream`).
Reliable by default; relative-mouse, touch-move and pen-move packets may be unsequenced. Mouse motion is batched at ~1 ms
(`MOUSE_BATCHING_INTERVAL_MS`); deltas wider than i16 are split into several packets.
Each message is one input packet; the Host's `passthrough_next_message` parses by `magic`.

### 8.2 Packets lumen uses

Field byte order is marked; everything else is LE. `size` does not include itself.

| Event | magic (LE u32) | Fields after the header | `size` |
|---|---|---|---|
| Key down | `0x00000003` | `u8 flags` (Sunshine ext.; 0, or `SS_KBE_FLAG_NON_NORMALIZED = 0x01`), `i16 keyCode`, `u8 modifiers`, `i16 zero` | 10 |
| Key up | `0x00000004` | same as key down | 10 |
| Text (UTF-8) | `0x00000017` | up to 32 bytes of UTF-8 (`size = 4 + length`; send whole code points only, <= 32 bytes per packet) | 4+n |
| Mouse relative | `0x00000007` (Gen >= 5; `0x06` older) | `i16 BE deltaX`, `i16 BE deltaY` | 8 |
| Mouse absolute | `0x00000005` | `i16 BE x`, `i16 BE y`, `i16 0`, `i16 BE width-1`, `i16 BE height-1` (x,y are in `0..width-1` of the reference size; the Host scales to its capture) | 14 |
| Mouse button press | `0x00000008` (Gen >= 5) | `u8 button`: `1` left, `2` middle, `3` right, `4` X1, `5` X2 | 5 |
| Mouse button release | `0x00000009` | same | 5 |
| Vertical scroll | `0x0000000A` (Gen >= 5; `0x09` older) | `i16 BE amount`, `i16 BE amount` (same value twice), `i16 0`; **120 units = one wheel notch** (`SUN input.cpp WHEEL_DELTA`) | 10 |
| Horizontal scroll | `0x55000001` (Sunshine ext.) | `i16 BE amount` | 6 |
| Touch | `0x55000002` (Sunshine ext.; needs host feature bit `LI_FF_PEN_TOUCH_EVENTS`) | `u8 eventType`, `u8 0`, `u16 rotation` (`0xFFFF` unknown), `u32 pointerId`, then five `float32` LE: `x`, `y`, `pressureOrDistance`, `contactAreaMajor`, `contactAreaMinor`. x,y are **normalised 0..1** of the stream. | 32 |
| Pen | `0x55000003` (Sunshine ext.; same feature bit) | `u8 eventType`, `u8 toolType`, `u8 penButtons`, `u8 0`, `f32 x`, `f32 y`, `f32 pressureOrDistance`, `u16 rotation`, `u8 tilt` (`0xFF` unknown), `u8 0`, `f32 contactAreaMajor`, `f32 contactAreaMinor` | 32 |

Keyboard modifiers byte: `SHIFT 0x01`, `CTRL 0x02`, `ALT 0x04`, `META 0x08` (`MCC Limelight.h`; `0x10` = "extended" is
stripped before sending on GFE but allowed for Sunshine). `keyCode` is a **Windows virtual-key code**; Moonlight sends it as
`0x8000 | VK` ("normalized"), and the Host masks `& 0xFF` when `0x8000` is set (`SUN input.cpp` ~1244-1250). lumen maps its own
key identifiers to VK. A key-down for a modifier should not carry its own modifier bit (`MCC InputStream.c LiSendKeyboardEvent2`
comment about right-side modifiers).

Event types (`MCC Limelight.h`): touch/pen `HOVER 0x00`, `DOWN 0x01`, `UP 0x02`, `MOVE 0x03`, `CANCEL 0x04`, `BUTTON_ONLY 0x05`,
`HOVER_LEAVE 0x06`, `CANCEL_ALL 0x07`; tool `UNKNOWN 0`, `PEN 1`, `ERASER 2`; pen buttons `PRIMARY 1`, `SECONDARY 2`,
`TERTIARY 4`. Touch and pen coordinates are floats: encode with `f32::to_le_bytes`, nothing exotic (`netfloat` = LE bytes).

### 8.3 Packets lumen does not send (gaming)

Controller (`0x0000000C` multi-controller, `0x55000004-7` arrival/touch/motion/battery), haptics enable (`0x0000000D`).
lumen sends none of them. Per the project rules the neutral defaults are `gcmap=0`, `remoteControllersBitmap=0`. Apollo gates
input by device class with `PERM::input_*` (section 9.2): keyboard needs `input_kbd`, mouse/scroll `input_mouse`,
touch `input_touch`, pen `input_pen` (`APO input.cpp passthrough` ~1579-1630); denied packets are silently dropped.

### 8.4 Behaviour notes (desktop)

* Absolute vs relative: absolute mouse (`0x05`) is what a desktop client normally sends (cursor position in stream coordinates);
  relative (`0x07`) is for captured-pointer apps. Touch-as-trackpad (`lumen-input`) builds either from touches.
* Pen and touch events are **not** delivered unless the Host's DESCRIBE `x-ss-general.featureFlags` has bit `0x01`. Fall back to
  mouse packets otherwise.
* On Windows hosts input typed while the secure desktop is up (UAC, lock screen) may be ignored: host-side, outside the protocol.

## 9. Apollo extensions

Apollo (`ref/apollo`) is a Sunshine fork that stays wire-compatible: an unmodified Sunshine client works. Everything below is
additive; detect with `serverinfo` fields (`Permission`, `VirtualDisplayCapable`) and the control types (`0x3000-0x3002`).
Reference for the client side: `ART nvstream/http/NvHTTP.java`, `PairingManager.java`, `nvstream/NvConnection.java`,
`nvstream/jni/MoonBridge.java`, `Game.java`, `GameMenu.java`, and the artemis fork of moonlight-common-c
(`ref/artemis/app/src/main/jni/moonlight-core/moonlight-common-c/src/ControlStream.c`, `Limelight.h`).

### 9.1 Pairing and apps

* **OTP pairing**: instead of a PIN a person types into the Host UI, a one-time code is created on the Host (`POST /api/otp` with
  `{passphrase, deviceName}` -> `{otp}`, valid 3 minutes, `APO confighttp.cpp getOTP`, `nvhttp::request_otp`). The Client adds
  `otpauth=<HEX>` to step 1 of pairing where `HEX = uppercase-hex( SHA-256( pin || salt_hex || passphrase ) )`, `pin` being the OTP
  digits (`ART PairingManager.java` ~205-225; `APO nvhttp.cpp pair`: compares against
  `hash(one_time_pin + salt + otp_passphrase)`). A mismatch still answers `paired=1` so a guesser learns nothing; pairing fails at step 3.
  Expired/absent OTP -> `503 "OTP auth not available."`.
* **App UUIDs**: `/applist` returns `<UUID>` and `<IDX>`. `/launch` accepts `appuuid=<uuid>` instead of (or with) `appid`
  (`APO nvhttp.cpp launch`). Special UUIDs exist for "input only" (`REMOTE_INPUT_UUID`) and "terminate app" (`TERMINATE_APP_UUID`), defined in
  `APO process.h`.
* **Join a running Stream**: `/launch` for the app that is already running behaves like `/resume` and may be done with `view` permission
  (`APO nvhttp.cpp launch`: `perm = PERM::_allow_view`).

### 9.2 Per-client permissions

Each paired Client has a `PERM` bitmask the Host sets (`APO crypto.h enum class PERM`), returned as `<Permission>` in `/serverinfo` (HTTPS):

| Group | Bit values (u32) |
|---|---|
| Inputs | `input_controller 0x100`, `input_touch 0x200`, `input_pen 0x400`, `input_mouse 0x800`, `input_kbd 0x1000` |
| Operations | `clipboard_set 0x10000`, `clipboard_read 0x20000`, `file_upload 0x40000`, `file_dwnload 0x80000`, `server_cmd 0x100000` |
| Actions | `list 0x1000000`, `view 0x2000000`, `launch 0x4000000` |
| Default for new clients | `view | list` |

Enforcement: `list` for `/applist` (otherwise the fake "Permission Denied" entry), `launch` for `/launch` and `/cancel` (403), `view` to join,
input bits per packet class in `input::passthrough`, `server_cmd` / `clipboard_*` per feature. If `view` is revoked, the Host disconnects the
device. lumen reads `Permission` once, when the Client connects (`crates/lumen-app/src/permissions.rs`), and says what is denied rather than hiding it: a notice as the Stream starts, a line in the Edge menu and the Key combo cheat sheet, and Paste as typing and Send Ctrl+Alt+Del greyed when the keyboard is refused (a Touch gesture bound to either says why in a notice). Clipboard sync does not ask for a refused direction. Over plain Sunshine the field is absent, which means all allowed.

### 9.3 Virtual display

`/serverinfo` has `VirtualDisplayCapable=true` and `VirtualDisplayDriverReady` (Windows, SudoVDA driver). `/launch` and `/resume`
accept `virtualDisplay=1` (create a headless display for this Stream, deleted afterwards) and `scaleFactor=<percent>` (100 = 1.0, e.g. 150 for HiDPI)
(`APO nvhttp.cpp make_launch_session` ~462-463). The display mode comes from `mode=WxHxFPS`, so a **portrait** or custom-resolution desktop is requested simply by
sending the rotated size (the Host may also override the mode per client: `named_cert_p->display_mode`). The Host may force it on
(`always_use_virtual_display`). Without the flag Apollo behaves like Sunshine on the physical display.

### 9.4 Server commands

Hosts configure named commands (`config::sunshine.server_cmds`). `/serverinfo` lists them as `<ServerCommand>` elements, each with the command's name; the
index in that list is the id (`APO nvhttp.cpp` ~919-924, parse `ART NvHTTP.java` ~569). To run one, the Client sends control message
**`0x3000`** with payload `u8 index` (`APO stream.cpp` `IDX_EXEC_SERVER_CMD`); requires `PERM::server_cmd`. No reply.

### 9.5 Clipboard

* HTTPS `GET /actions/clipboard?type=text` returns the Host clipboard text as the body; `POST /actions/clipboard?type=text` with the text as body
  sets it (`APO nvhttp.cpp getClipboard/setClipboard`). Needs `view` plus `clipboard_read` / `clipboard_set` (else **401**, empty body); the
  caller's certificate must belong to a connected Stream (else **403**, empty body). Other `type` gives 400, a failed set 500. The GET reply is the
  raw text (no XML, no Content-Type). lumen-proto maps 401/403 to `HostError::ClipboardRefused(ClipboardRefusal::NoPermission / NoStream)` via
  `HostClient::clipboard_text` / `set_clipboard_text`.
* Control message **`0x3001`** (Set Clipboard) exists in the Host table but the Host handler only logs it (`APO stream.cpp` ~1037); the
  usable path is HTTP. Control message **`0x3002`** is a file-transfer nonce request (`file_upload`), also a stub in `ref/`.
  lumen v1: implement the HTTP clipboard pair only, and keep `0x3000-0x3002` out of the base client.

### 9.6 Other Apollo differences to expect

`/serverinfo` adds `currentgameuuid`; `/applist` adds `UUID`/`IDX`, with optional "legacy ordering" name padding for old clients
(`APO nvhttp.cpp applist`, `zwpad.h`); per-client `display_mode`, `do_cmds`/`undo_cmds` (client commands run on the Host around the Stream) and
`always_use_virtual_display` set in the Apollo UI, not on the wire; pairing can be disabled (`403`).

### 9.7 Foundation-Sunshine display list

* Only Foundation-Sunshine lets the Client pick the Host display per Stream. HTTPS `GET /displays` (paired) returns JSON `{status_code, status_message, displays:[{display_name, friendly_name, device_id, is_primary, is_virtual}]}`. Foundation-Sunshine v2026.1202 sends no `is_virtual`; its `vdd.state` says whether its virtual display driver is there (`driver_missing` when not, T79).
* `/launch` and `/resume` take `useVdd=0&display_name=<id>` to choose one; the id is `device_id`, or `display_name` when `device_id` is empty (`ref/voidlink` `FoundationSunUtils.swift`, `HostSettingsSwiftUI.swift` `fetchDisplays`). Checked on 2026-12-28 (T79): Foundation-Sunshine honours `display_name` on `/resume`, so a Stream moves to another display without a `/cancel` first (its log: "Launch session will use specified display").
* A display that is being streamed can be left out of `/displays`: Foundation-Sunshine tries to duplicate each display, and the streamed one fails. During a Stream the list can then hold only the other display (T79, bug B132).
* Foundation-Sunshine on Windows repeats its `/displays` answer for 3 s (src/nvhttp/display_control.cpp), so an answer
  soon after a switch can still be the one from before it. lumen asks once as the Stream's setup begins and merges that list into what it
  remembers (B132a).
* Apollo and Sunshine answer `/displays` with an HTTP error, and Apollo's `/launch` has no display field. Not checked against Foundation-Sunshine's own source.

## 10. Host differences summary

| Area | Sunshine (`ref/sunshine`) | Apollo (`ref/apollo`) |
|---|---|---|
| `appversion` | `7.1.431.-1` | same |
| `/pair` | session store with ids, 409/503/408 errors, `/api/pin` with `pairing_id` | simple per-uniqueid session, `otpauth`, `enable_pairing` gate |
| `/serverinfo` | base fields | + `Permission`, `VirtualDisplayCapable`, `VirtualDisplayDriverReady`, `ServerCommand*`, `currentgameuuid` |
| `/applist` | `AppTitle`, `ID`, `IsHdrSupported` | + `UUID`, `IDX`, permission-denied placeholder |
| `/launch` | `appid` | + `appuuid`, `virtualDisplay`, `scaleFactor`, permission checks |
| Control types | `0x5500-0x5504` | `0x5500-0x5502`, `0x3000-0x3002` (`0x5503`/`0x5504` not confirmed) |
| Clipboard | none | HTTPS `/actions/clipboard` |

## 11. Things lumen does not implement

Anything gamepad (`gcmap`, `0x0C`, rumble, motion, triggers, LEDs), HDR modes and metadata (`hdrMode=1`, `0x010e`), Gen 3-6 transports (TCP
control, `rtspru://`, 47995), the old 16-byte-IV control cipher, GFE-only 41/44 byte `0x81` frame headers (only needed if a real GFE host is
supported, which lumen does not target), file transfer, LTR (long-term reference) frames if the decoder cannot use them.

## 12. Version gates lumen must handle (app version from `/serverinfo`)

`APP_VERSION_AT_LEAST(a, b, c)` in `MCC`; Sunshine and Apollo report `7.1.431`, so for them every row below with `<= 431` is the "new" behaviour.
lumen's minimum: **7.1.431**. For anything older, show "Host too old" instead of attempting a Stream.

| Version | Behaviour | Citation |
|---|---|---|
| major >= 7 | SHA-256 for pairing (SHA-1 before) | `MCC Pairing.c configureHashAlgorithmForAppVersion` |
| >= 7.1.0 | haptics-enable input packet; Gen-7 SDP attributes (`dynamicRangeMode`, `clientRefreshRateX100`, `encoderCscMode`) | `MCC InputStream.c:664`, `SdpGenerator.c` |
| >= 7.1.350 / 320 | frame-header rules start here; sizes per 5.4 | `MCC VideoDepacketizer.c:1042,1046` |
| >= 7.1.404 | RTSP over TCP instead of ENet (`useEnet` false) | `MCC RtspConnection.c:951` |
| >= 7.1.408 | HEVC split-encode quirk removed | `MCC SdpGenerator.c:454` |
| >= 7.1.409 | input: keyboard packet changes | `MCC InputStream.c:110` |
| >= 7.1.415 | periodic ping `0x0200`, audio FEC | `MCC ControlStream.c:377`, `RtpAudioQueue.c:42` |
| >= 7.1.431 | encrypted control stream (`0x0001` envelope), multi-FEC-block video, `streamid=control/13/0`, single `PLAY /`, input via control stream, `x-nv-general.useReliableUdp=13` | `MCC ControlStream.c:329`, `RtpVideoQueue.c:25`, `RtspConnection.c:954,1321`, `SdpGenerator.c:189`, `InputStream.c:102` |
| >= 7.1.446 / 450 | frame header sizes 41 / 44 (GFE only) | `MCC VideoDepacketizer.c:1006-1030` |
| `corever=1` at `/launch` | `rtspenc://`, video/audio encryption available | `MCC Connection.c:553` |
| host reports `x-ss-general.featureFlags` | pen/touch events | `MCC InputStream.c` |

Identify the host family from the response: Apollo adds `Permission` / `VirtualDisplayCapable` to `/serverinfo`. Sunshine builds before the
pairing-session rework do not return 409/408/503 and take `/api/pin` without `pairing_id` (affects only the PIN-entry instructions shown to the
person, not the wire).

## 13. Not covered / follow-ups

* Exact ENet wire format (checksum, command headers, MTU, fragment rules): see `ref/moonlight-common-c/enet`. A task should decide between a crate
  and an own implementation, and capture a pcap against the virtual host (`docs/test-host.md`) as a fixture.
* Packet captures for fixtures do not exist yet; sections 4-8 are from source only.
* Bitrate, FEC and packet-size defaults on the Client side (`MCC Connection.c LiStartConnection`) are tuning, not protocol.
