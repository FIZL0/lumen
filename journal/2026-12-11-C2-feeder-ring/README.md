# C2 lumen-audio: decoding off the device callback

Did: new `ring` module: `PcmRing` (lock-free SPSC ring of f32, atomics only, no unsafe) and `Feeder`
(a thread running `AudioStream::fill` in callback-sized chunks, keeping the ring two callbacks full).
`AudioOutput` callback now only calls `Feeder::read` (copy + zero-fill), with scratch buffers
preallocated, so no lock, decode or allocation in the callback.
Tried/failed: first feeder test underran (pusher slower than the drain) and showed concealment gaps; the
test now throttles the drain and uses a deep jitter buffer.
Cost: about one callback of extra latency (the ring holds up to two callbacks).
Callback size is passed to the feeder by an atomic, so the adaptive buffer still sees the device's size.

**Not verified**: playback on a real audio device (no output device in this unattended run); the added
latency and underrun behaviour there.
