//! A device whose decoder refuses 4:4:4 (B120): the Stream is set up again at 4:2:0, against the UI lab's fake Host
//! and with a fake decoder.
// The shared session code is the same everywhere; VideoToolbox and MediaCodec are not asked for the lab's H.264 in 4:4:4.
#![cfg(not(any(target_os = "macos", target_os = "ios", target_os = "android")))]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lumen_app::config::{AppConfig, ChromaChoice, CodecChoice, ConfigStore};
use lumen_app::frame_times::FrameTimes;
use lumen_app::hosts::{self, Connected};
use lumen_app::lab::{Lab, LabStore, NewHost};
use lumen_app::session::{
    OpenDecoder, SCM_H264_HIGH8_444, Session, SessionEvent, SessionSink, StreamRequest,
};
use lumen_decode::{
    ChromaFormat, ColorSpace, CpuFrame, CpuLayout, DecodeError, DecodedFrame, EncodedFrame,
    FrameFormat, VideoDecoder,
};

const DESKTOP: u32 = 1;
const WAIT: Duration = Duration::from_secs(10);

/// How a [`FakeDecoder`] answers the frames of a Stream.
#[derive(Clone, Copy)]
enum Refuses {
    /// `send` fails, as VideoToolbox does when it makes no session for the stream.
    AtSend,
    /// `send` fails with `Unsupported`.
    AtSendUnsupported,
    /// `send` takes the frame and an error comes out in place of the picture.
    AtReceive,
}

/// Gives a picture for each frame while `works`, else refuses it.
struct FakeDecoder {
    works: Arc<dyn Fn() -> bool + Send + Sync>,
    refuses: Refuses,
    output: Option<Result<DecodedFrame, DecodeError>>,
}

fn refusal() -> DecodeError {
    DecodeError::Backend("VTDecompressionSessionCreate failed: OSStatus -8969".into())
}

fn picture(pts: i64) -> DecodedFrame {
    DecodedFrame::Cpu(CpuFrame {
        format: FrameFormat {
            width: 0,
            height: 0,
            chroma: ChromaFormat::Yuv420,
            bit_depth: 8,
            color_space: ColorSpace::Bt709,
            full_range: false,
        },
        layout: CpuLayout::I420,
        planes: Vec::new(),
        pts: Some(pts),
    })
}

impl VideoDecoder for FakeDecoder {
    fn backend(&self) -> &'static str {
        "fake"
    }
    fn is_hardware(&self) -> bool {
        true
    }
    fn send(&mut self, frame: &EncodedFrame<'_>) -> Result<(), DecodeError> {
        if (self.works)() {
            self.output = Some(Ok(picture(frame.pts)));
            return Ok(());
        }
        match self.refuses {
            Refuses::AtSend => Err(refusal()),
            Refuses::AtSendUnsupported => Err(DecodeError::Unsupported("4:4:4".into())),
            Refuses::AtReceive => {
                self.output = Some(Err(refusal()));
                Ok(())
            }
        }
    }
    fn receive(&mut self) -> Result<Option<DecodedFrame>, DecodeError> {
        self.output.take().transpose()
    }
    fn flush(&mut self) -> Result<(), DecodeError> {
        Ok(())
    }
    fn reset(&mut self) {
        self.output = None;
    }
}

#[derive(Default)]
struct Events {
    events: Mutex<Vec<SessionEvent>>,
    frames: AtomicUsize,
}

impl SessionSink for Events {
    fn event(&self, event: SessionEvent) {
        self.events.lock().unwrap().push(event);
    }
    fn frame(&self, _frame: CpuFrame, _times: FrameTimes) {
        self.frames.fetch_add(1, Ordering::Relaxed);
    }
}

impl Events {
    fn frames(&self) -> usize {
        self.frames.load(Ordering::Relaxed)
    }

    fn end(&self) -> Option<SessionEvent> {
        let events = self.events.lock().unwrap();
        let ended = |e: &&SessionEvent| matches!(e, SessionEvent::Ended(_) | SessionEvent::Dropped { .. });
        events.iter().find(ended).cloned()
    }
}

async fn wait_until(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

struct Bench {
    _dir: tempfile::TempDir,
    lab: Lab,
    store: ConfigStore,
    app: AppConfig,
    host: String,
}

impl Bench {
    fn new() -> Bench {
        assert!(lumen_app::install_tls_provider());
        let dir = tempfile::tempdir().unwrap();
        let lab_store = LabStore::at(dir.path().join("lab"));
        let store = lab_store.app_store();
        let mut app = store.load().unwrap();
        store.save(&app).unwrap();
        let mut lab = Lab::open(lab_store, Arc::new(|| {})).unwrap();
        let new = NewHost { name: "sharp-box".into(), paired: true, ..NewHost::default() };
        let host = lab.add(&new, &store, &mut app).unwrap();
        assert!(lab.fake(&host).is_some(), "the Host did not start: {:?}", lab.errors);
        Bench { _dir: dir, lab, store, app, host }
    }

    /// The chroma of each Stream the Host was asked for: `true` is 4:4:4.
    fn asked_444(&self) -> Vec<bool> {
        self.lab.fake(&self.host).unwrap().asked_444()
    }

    /// Connects to the Host, which lists H.264 4:4:4.
    async fn connect(&self) -> Connected {
        let saved = self.app.host(&self.host).unwrap().clone();
        let mut connected = hosts::connect(&self.store, &self.app, &saved).await.expect("connects");
        connected.info.codec_mode_support |= SCM_H264_HIGH8_444;
        connected
    }

    async fn stream(&self, chroma: ChromaChoice, open: OpenDecoder) -> (Session, Arc<Events>) {
        self.stream_on(self.connect().await, chroma, open).await
    }

    async fn stream_on(
        &self,
        connected: Connected,
        chroma: ChromaChoice,
        open: OpenDecoder,
    ) -> (Session, Arc<Events>) {
        let apps = connected.client.app_list().await.expect("lists its apps");
        let request = StreamRequest {
            connected,
            app: apps.into_iter().find(|a| a.id == DESKTOP).unwrap(),
            width: 640,
            height: 480,
            fps: 30,
            bitrate_kbps: 5_000,
            codec: CodecChoice::H264,
            chroma,
            virtual_display: false,
            audio: false,
            display: None,
        };
        let events = Arc::new(Events::default());
        let runtime = tokio::runtime::Handle::current();
        let session = Session::start_with_decoder(&runtime, request, events.clone(), open);
        (session, events)
    }
}

fn opens(works: impl Fn() -> bool + Send + Sync + 'static, refuses: Refuses) -> OpenDecoder {
    let works: Arc<dyn Fn() -> bool + Send + Sync> = Arc::new(works);
    Arc::new(move |_| Ok(Box::new(FakeDecoder { works: works.clone(), refuses, output: None })))
}

/// A decoder that refuses every frame of a 4:4:4 Stream, and decodes a 4:2:0 one.
async fn assert_falls_back(refuses: Refuses) {
    let b = Arc::new(Bench::new());
    let host = b.clone();
    let open = opens(move || host.asked_444().last() == Some(&false), refuses);
    let (session, events) = b.stream(ChromaChoice::Auto, open).await;
    wait_until("a picture", || events.frames() > 0 || events.end().is_some()).await;
    assert_eq!(events.end(), None, "the Stream goes on");
    assert_eq!(b.asked_444(), [true, false], "4:4:4 first, then 4:2:0");
    assert_eq!(b.lab.fake(&b.host).unwrap().running_app(), Some(DESKTOP), "the app stays open");

    session.stop(false);
    wait_until("the Stream to end", || events.end().is_some()).await;
    assert_eq!(events.end(), Some(SessionEvent::Ended(Ok(()))));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_decoder_that_fails_on_444_gets_420() {
    assert_falls_back(Refuses::AtSend).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_decoder_that_does_not_support_444_gets_420() {
    assert_falls_back(Refuses::AtSendUnsupported).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_decoder_whose_444_pictures_come_out_as_errors_gets_420() {
    assert_falls_back(Refuses::AtReceive).await;
}

/// A resize or a dropped network starts the Stream again on the same connection: 4:2:0 at once, not 4:4:4 first.
#[tokio::test(flavor = "multi_thread")]
async fn a_stream_started_again_after_the_fallback_asks_for_420_at_once() {
    let b = Arc::new(Bench::new());
    let host = b.clone();
    let open = opens(move || host.asked_444().last() == Some(&false), Refuses::AtSend);
    let connected = b.connect().await;
    for asked in [&[true, false][..], &[true, false, false]] {
        let (session, events) = b.stream_on(connected.clone(), ChromaChoice::Auto, open.clone()).await;
        wait_until("a picture", || events.frames() > 0).await;
        assert_eq!(b.asked_444(), asked);
        session.stop(false);
        wait_until("the Stream to end", || events.end().is_some()).await;
    }
}

/// Ending the Stream and its app while it falls back closes the app, whichever step the Stream is at.
#[tokio::test(flavor = "multi_thread")]
async fn the_app_closes_when_asked_during_the_fallback() {
    let b = Bench::new();
    let tried = Arc::new(AtomicUsize::new(0));
    let count = tried.clone();
    let open = opens(
        move || {
            count.fetch_add(1, Ordering::Relaxed);
            false
        },
        Refuses::AtSend,
    );
    let (session, events) = b.stream(ChromaChoice::Auto, open).await;
    wait_until("the second refusal", || tried.load(Ordering::Relaxed) >= 2).await;
    session.stop_app(DESKTOP);
    wait_until("the Stream to end", || events.end().is_some()).await;
    assert_eq!(b.lab.fake(&b.host).unwrap().running_app(), None);
}

/// A decoder that dies after it showed a 4:4:4 picture can decode 4:4:4: a new decoder does, not 4:2:0.
#[tokio::test(flavor = "multi_thread")]
async fn a_decoder_that_showed_a_444_picture_keeps_444() {
    let b = Bench::new();
    let sent = Arc::new(AtomicUsize::new(0));
    // Decodes frames 0 to 2, fails on the next three, then works again.
    let open = opens(move || !(3..6).contains(&sent.fetch_add(1, Ordering::Relaxed)), Refuses::AtSend);
    let (_session, events) = b.stream(ChromaChoice::Auto, open).await;
    wait_until("pictures after the failures", || events.frames() > 5).await;
    assert_eq!(b.asked_444(), [true]);
}

/// Nothing is left to fall back to at 4:2:0: the Stream is not set up again and again.
#[tokio::test(flavor = "multi_thread")]
async fn a_decoder_that_fails_on_420_too_starts_no_loop() {
    let b = Bench::new();
    let tried = Arc::new(AtomicUsize::new(0));
    let count = tried.clone();
    let open = opens(
        move || {
            count.fetch_add(1, Ordering::Relaxed);
            false
        },
        Refuses::AtSend,
    );
    let (_session, events) = b.stream(ChromaChoice::Yuv420, open).await;
    wait_until("ten refused frames", || tried.load(Ordering::Relaxed) >= 10).await;
    assert_eq!(b.asked_444(), [false]);
    assert_eq!(events.end(), None);
}
