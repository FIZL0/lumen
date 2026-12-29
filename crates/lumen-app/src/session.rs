//! One Stream: `/launch` (or `/resume`), the RTSP handshake, the control stream, video into the decoder, audio
//! into the speakers and input out to the Host. Runs on a tokio runtime; decoding has a thread of its own and
//! the audio device another.
//!
//! The window (or the live check) gives a [`SessionSink`] that gets decoded frames and [`SessionEvent`]s, and
//! talks to the running Stream through the [`Session`] handle.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc as std_mpsc};
use std::time::{Duration, Instant};

use lumen_crypto::AesKey;
use lumen_decode::{Acceleration, Codec, CpuFrame, DecodeError, DecoderConfig, VideoDecoder};
use lumen_proto::audio::{AudioDepacketizer, AudioEvent, AudioKey};
use lumen_proto::control::{ControlConfig, ControlEvent, ControlStream, TerminationReason};
use lumen_proto::http::{App, HostClient, HostError, HostKind, LaunchRequest};
use lumen_proto::input::InputPacket;
use lumen_proto::media_socket::unless_refused;
use lumen_proto::rtsp::{
    EncryptionFlags, RtspError, RtspSealer, StreamConfig, StreamSetup, VideoCodec,
    setup_stream_with,
};
use lumen_proto::video::{FrameKind, VideoConfig, VideoEvent, receive_video_with_key};
use rand_core::{OsRng, RngCore};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;

use crate::catch_up::{FrameReceiver, frame_queue};
use crate::clipboard::TypingPace;
use crate::config::{ChromaChoice, CodecChoice};
use crate::decode_feed::DecodeFeed;
use crate::failed_connect::{self, PictureWatch};
use crate::frame_times::{FrameTimes, InDecoder};
use crate::held_session::{self, Again, HeldSession};
use crate::host_stop;
use crate::hosts::Connected;
use crate::frozen_host::{self, FreezeWatch};
use crate::launch_or_resume::{self, HostApp};
use crate::remote::is_remote;
use crate::stats::{StatsCounter, StreamStats};

/// `ServerCodecModeSupport` bit for HEVC Main.
pub const SCM_HEVC: u32 = 0x100;
/// `ServerCodecModeSupport` bit for AV1 Main 8-bit.
pub const SCM_AV1_MAIN8: u32 = 0x1_0000;
/// `ServerCodecModeSupport` bit for H.264 High 4:4:4 8-bit (a Sunshine extension, Apollo too).
pub const SCM_H264_HIGH8_444: u32 = 0x4_0000;
/// `ServerCodecModeSupport` bit for HEVC RExt 4:4:4 8-bit.
pub const SCM_HEVC_REXT8_444: u32 = 0x8_0000;
/// `ServerCodecModeSupport` bit for AV1 High 4:4:4 8-bit.
pub const SCM_AV1_HIGH8_444: u32 = 0x20_0000;

/// The codecs FFmpeg (Linux, Windows) decodes in 4:4:4: in hardware where the device can, in software otherwise
/// (see [`decoder_acceleration`]).
pub const FFMPEG_TAKES_444: &[VideoCodec] = &[VideoCodec::H264, VideoCodec::Hevc, VideoCodec::Av1];
/// The codecs VideoToolbox (macOS, iOS) decodes in 4:4:4. It refuses H.264 4:4:4 (OSStatus -8969), and
/// lumen-decode's AV1 path for it takes 4:2:0 only.
pub const VIDEOTOOLBOX_TAKES_444: &[VideoCodec] = &[VideoCodec::Hevc];
/// The codecs MediaCodec (Android) decodes in 4:4:4: it is set up for 4:2:0 only.
pub const MEDIACODEC_TAKES_444: &[VideoCodec] = &[];

/// The codecs this platform's decoder takes 4:4:4 pictures in.
pub const DECODER_TAKES_444: &[VideoCodec] = if cfg!(any(target_os = "macos", target_os = "ios")) {
    VIDEOTOOLBOX_TAKES_444
} else if cfg!(target_os = "android") {
    MEDIACODEC_TAKES_444
} else {
    FFMPEG_TAKES_444
};

/// Encoded frames waiting for the decoder; more than this and the decoder is behind.
const DECODE_QUEUE: usize = 4;

/// The codecs whose 4:4:4 this device's decoder refused. Clones share it, so a Stream started again (a new window
/// size, a dropped network) asks for 4:2:0 at once.
#[derive(Clone, Debug, Default)]
pub struct Refused444(Arc<Mutex<Vec<VideoCodec>>>);

impl Refused444 {
    fn remember(&self, codec: VideoCodec) {
        self.0.lock().unwrap().push(codec);
    }

    fn has(&self, codec: VideoCodec) -> bool {
        self.0.lock().unwrap().contains(&codec)
    }
}

/// What to stream and how.
#[derive(Clone)]
pub struct StreamRequest {
    pub connected: Connected,
    pub app: App,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub codec: CodecChoice,
    /// 4:4:4 when the Host can (Auto), or 4:2:0 only.
    pub chroma: ChromaChoice,
    /// Ask Apollo for a virtual display of the Stream's size.
    pub virtual_display: bool,
    pub audio: bool,
    /// Stream this Host display (an id from the Host's display list); `None` leaves it to the Host.
    pub display: Option<String>,
}

/// What a running Stream tells its window.
#[derive(Clone, Debug, PartialEq)]
pub enum SessionEvent {
    /// The Stream is set up and video is coming at this size.
    Started {
        width: u32,
        height: u32,
        codec: VideoCodec,
        decoder: String,
        /// The Host takes pen and touch packets (its RTSP caps; older Sunshine does not).
        pen_touch: bool,
    },
    /// Statistics for the last second.
    Stats(StreamStats),
    /// The Host stopped the ordinary way, as a service restart does: the picture stands still while lumen waits for
    /// it to come back. An end follows: [`SessionEvent::Dropped`] once the Host is back.
    HostStopped,
    /// The Stream ended: `Ok` when asked to stop, `Err` with why otherwise.
    Ended(Result<(), String>),
    /// The Stream ended because the Host stopped answering: this computer was too busy to answer it for
    /// `stalled`, or (a shorter `stalled`, see [`dropped_while_busy`]) the Host restarted or the network changed
    /// or broke, as when a phone moves between Wi-Fi and mobile data. Neither should end the person's work, so the window starts the
    /// Stream again (see [`StreamRestarts`]); [`lost_stream_message`] says why when it does not.
    Dropped { stalled: Duration },
}

/// How many times lumen starts a Stream again by itself after the Host dropped it for a busy computer, within
/// [`RESTART_WINDOW`]. A computer that stays too busy gets the Hosts screen and the reason instead.
pub const MAX_RESTARTS: usize = 3;
/// See [`MAX_RESTARTS`].
pub const RESTART_WINDOW: Duration = Duration::from_secs(120);

/// The busy-drop restarts of one Stream: whether to start it again after the Host dropped it.
#[derive(Clone, Debug, Default)]
pub struct StreamRestarts {
    /// When the Stream was started again, the last [`RESTART_WINDOW`] only.
    recent: Vec<Instant>,
}

impl StreamRestarts {
    pub fn new() -> Self {
        Self::default()
    }

    /// The Host dropped the Stream at `now` because this computer was too busy: `true` to start it again (and
    /// that restart is counted), `false` after [`MAX_RESTARTS`] restarts in the last [`RESTART_WINDOW`].
    pub fn after_busy_drop(&mut self, now: Instant) -> bool {
        self.recent
            .retain(|&at| now.saturating_duration_since(at) < RESTART_WINDOW);
        if self.recent.len() >= MAX_RESTARTS {
            return false;
        }
        self.recent.push(now);
        true
    }

    /// What to do once the Stream sent `event`, at `now`: [`AfterStream::Restart`] for a busy drop with
    /// restarts left, [`AfterStream::End`] with the reason to show (`None` when asked to stop) for any other
    /// end, and `None` for events that do not end the Stream.
    pub fn after(&mut self, event: &SessionEvent, now: Instant) -> Option<AfterStream> {
        match event {
            SessionEvent::Started { .. } | SessionEvent::Stats(_) | SessionEvent::HostStopped => None,
            SessionEvent::Ended(Ok(())) => Some(AfterStream::End(None)),
            SessionEvent::Ended(Err(why)) => Some(AfterStream::End(Some(why.clone()))),
            SessionEvent::Dropped { stalled } => Some(if self.after_busy_drop(now) {
                AfterStream::Restart
            } else {
                AfterStream::End(Some(lost_stream_message(*stalled)))
            }),
        }
    }
}

/// What follows the end of a Stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AfterStream {
    /// Start the same Stream again (`/resume` of the app still running on the Host).
    Restart,
    /// Back to the Hosts screen, with why the Stream ended (`None`: the person ended it).
    End(Option<String>),
}

/// Where a Stream's output goes. Called from the session's threads.
pub trait SessionSink: Send + Sync + 'static {
    fn event(&self, event: SessionEvent);
    /// A decoded frame, in CPU memory, and its times so far.
    fn frame(&self, frame: CpuFrame, times: FrameTimes);
    /// The decoder that decoded frames: sent after the first decoded frame and again whenever it changes. It
    /// can differ from [`SessionEvent::Started`]'s, which names the decoder before any frame (a hardware
    /// decoder falls back to software on a stream the device cannot decode, such as 4:4:4).
    fn decoded_by(&self, _decoder: &'static str) {}
}

enum Command {
    Input(InputPacket),
    /// Paste as typing's packets, sent paced ([`TypingPace`]).
    Type(Vec<InputPacket>),
    /// Run Apollo's Host command with this index (`lumen_proto::server_commands`).
    RunOnHost(u8),
    Stop { quit_app: bool },
    /// Stop, and end the app only when the one with this id is known to run.
    StopApp(u32),
}

/// The handle to a running Stream. Dropping it stops the Stream (leaving the app running on the Host).
pub struct Session {
    commands: mpsc::UnboundedSender<Command>,
    running: RunningApp,
}

/// The app that runs on the Host, set once the Host took the `/launch` or `/resume`; `None` in it when it is not
/// known which one runs.
type RunningApp = Arc<OnceLock<Option<HostApp>>>;

/// Makes the decoder of a Stream: [`lumen_decode::open`], or a fake one in tests.
pub type OpenDecoder =
    Arc<dyn Fn(DecoderConfig) -> Result<Box<dyn VideoDecoder>, DecodeError> + Send + Sync>;

impl Session {
    /// Starts a Stream on `runtime`.
    pub fn start(
        runtime: &tokio::runtime::Handle,
        request: StreamRequest,
        sink: Arc<dyn SessionSink>,
    ) -> Session {
        Self::start_with_decoder(runtime, request, sink, Arc::new(lumen_decode::open))
    }

    /// [`Session::start`], for a Stream that ended because the Host stopped answering: when the Host was frozen and
    /// so lost its Virtual display, the app is launched again for a new one ([`frozen_host`]).
    pub fn start_after_silence(
        runtime: &tokio::runtime::Handle,
        request: StreamRequest,
        sink: Arc<dyn SessionSink>,
    ) -> Session {
        Self::spawn(runtime, request, sink, Arc::new(lumen_decode::open), true)
    }

    /// [`Session::start`], with the decoders `open_decoder` makes.
    pub fn start_with_decoder(
        runtime: &tokio::runtime::Handle,
        request: StreamRequest,
        sink: Arc<dyn SessionSink>,
        open_decoder: OpenDecoder,
    ) -> Session {
        Self::spawn(runtime, request, sink, open_decoder, false)
    }

    fn spawn(
        runtime: &tokio::runtime::Handle,
        request: StreamRequest,
        sink: Arc<dyn SessionSink>,
        open_decoder: OpenDecoder,
        after_silence: bool,
    ) -> Session {
        let (commands, rx) = mpsc::unbounded_channel();
        let running = RunningApp::default();
        let started = running.clone();
        runtime.spawn(async move {
            let end = run_with_fallback(request, sink.clone(), rx, started, open_decoder, after_silence).await;
            sink.event(end.unwrap_or_else(|why| SessionEvent::Ended(Err(why))));
        });
        Session { commands, running }
    }

    /// The app that runs on the Host for this Stream (`None` in it when that is not known); `None` until the Host
    /// started or resumed it.
    pub fn running_app(&self) -> Option<Option<HostApp>> {
        self.running.get().cloned()
    }

    /// Sends one input packet to the Host (dropped when the Stream is not up yet or has ended).
    pub fn send_input(&self, packet: InputPacket) {
        let _ = self.commands.send(Command::Input(packet));
    }

    /// Sends Paste as typing's packets a few at a time ([`TypingPace`]), so the Host's keyboard keeps up; input
    /// sent meanwhile goes after them.
    pub fn type_packets(&self, packets: Vec<InputPacket>) {
        let _ = self.commands.send(Command::Type(packets));
    }

    /// Asks the Host to run its command `index` (Apollo's Host commands; dropped when the Stream is not up).
    pub fn run_host_command(&self, index: u8) {
        let _ = self.commands.send(Command::RunOnHost(index));
    }

    /// Ends the Stream; `quit_app` also asks the Host to close the app (`/cancel`), which ends Apollo's virtual
    /// display.
    pub fn stop(&self, quit_app: bool) {
        let _ = self.commands.send(Command::Stop { quit_app });
    }

    /// Ends the Stream, and closes the app on the Host only when the session knows that the one with this id runs.
    /// Before the Host started or resumed an app nothing is closed: another one may run by now.
    pub fn stop_app(&self, id: u32) {
        let _ = self.commands.send(Command::StopApp(id));
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop { quit_app: false });
    }
}

/// The codec to ask for: `choice`, or for Auto HEVC when the Host's `ServerCodecModeSupport` lists it, else
/// H.264.
pub fn choose_codec(choice: CodecChoice, codec_mode_support: u32) -> VideoCodec {
    match choice {
        CodecChoice::H264 => VideoCodec::H264,
        CodecChoice::Hevc => VideoCodec::Hevc,
        CodecChoice::Av1 => VideoCodec::Av1,
        CodecChoice::Auto if codec_mode_support & SCM_HEVC != 0 => VideoCodec::Hevc,
        CodecChoice::Auto => VideoCodec::H264,
    }
}

/// Whether to ask for 4:4:4 (`StreamConfig::yuv444`): for Auto, when the Host's `ServerCodecModeSupport` lists
/// 4:4:4 for `codec` and `decoder_takes_444` has it; 4:2:0 otherwise, and always for the 4:2:0 choice.
pub fn choose_yuv444(
    chroma: ChromaChoice,
    codec: VideoCodec,
    codec_mode_support: u32,
    decoder_takes_444: &[VideoCodec],
) -> bool {
    let bit = match codec {
        VideoCodec::H264 => SCM_H264_HIGH8_444,
        VideoCodec::Hevc => SCM_HEVC_REXT8_444,
        VideoCodec::Av1 => SCM_AV1_HIGH8_444,
    };
    chroma == ChromaChoice::Auto
        && decoder_takes_444.contains(&codec)
        && codec_mode_support & bit != 0
}

/// The decoder for a Stream: the best there is, 4:4:4 or not. FFmpeg's hardware decoders (VA-API, D3D11) hand
/// 4:4:4 back in packed layouts that lumen-decode unpacks into planar 4:4:4 (`lumen_decode::packed`), and a
/// device that cannot decode 4:4:4 falls back to software by itself.
pub fn decoder_acceleration(_yuv444: bool) -> Acceleration {
    Acceleration::Auto
}

/// Whether a Stream the Host stopped answering was dropped because this computer was too busy (lumen got no CPU
/// time for `stalled`), rather than lost to a network change or outage.
pub fn dropped_while_busy(stalled: Duration) -> bool {
    stalled >= lumen_proto::link_watch::HOST_MAY_DROP
}

/// Why the Stream ended when the Host stopped answering: after lumen got no CPU time for `stalled`, or (a
/// shorter `stalled`) because the Host restarted or the network changed or broke.
pub fn lost_stream_message(stalled: Duration) -> String {
    if !dropped_while_busy(stalled) {
        return "the Host stopped answering: it restarted, or the network changed or broke".into();
    }
    format!(
        "the Host dropped the Stream: this computer was too busy to answer it for {:.1} s",
        stalled.as_secs_f32()
    )
}

fn decoder_codec(codec: VideoCodec) -> Codec {
    match codec {
        VideoCodec::H264 => Codec::H264,
        VideoCodec::Hevc => Codec::Hevc,
        VideoCodec::Av1 => Codec::Av1,
    }
}

fn random_key() -> (AesKey, i32) {
    let mut key = [0u8; 16];
    OsRng.fill_bytes(&mut key);
    (AesKey::from_bytes(key), OsRng.next_u32() as i32)
}

async fn udp_to(addr: SocketAddr) -> std::io::Result<UdpSocket> {
    let bind: SocketAddr = if addr.is_ipv4() {
        ([0, 0, 0, 0], 0).into()
    } else {
        (std::net::Ipv6Addr::UNSPECIFIED, 0).into()
    };
    let socket = UdpSocket::bind(bind).await?;
    socket.connect(addr).await?;
    Ok(socket)
}

/// The Host answered `/displays` but with no display list (Apollo and Sunshine answer an error status or a
/// reply that is not one), as opposed to not answering at all.
pub fn no_display_list(error: &HostError) -> bool {
    matches!(
        error,
        HostError::Http(_) | HostError::Status { .. } | HostError::Field(_) | HostError::Xml(_)
    )
}

/// The `/launch` (or `/resume`) request for `request`, with the Stream key `key` and its id.
pub fn launch_request(request: &StreamRequest, key: AesKey, key_id: i32) -> LaunchRequest {
    let info = &request.connected.info;
    let mut launch = LaunchRequest::new(
        request.app.id,
        request.width,
        request.height,
        request.fps,
        key,
        key_id,
    );
    launch.app_uuid = request.app.uuid.clone();
    if info.kind() == HostKind::Apollo && request.virtual_display {
        launch.virtual_display = Some(true);
    }
    launch.display_name = request.display.clone();
    // Let the Host set its display to the Stream's mode (Sunshine), so a resize asks for a matching desktop.
    launch.sops = true;
    launch
}

/// The Stream settings asked of the Host over RTSP for `request`, with this codec and chroma choice.
pub fn stream_config(
    request: &StreamRequest,
    codec: VideoCodec,
    chroma: ChromaChoice,
) -> StreamConfig {
    let mut config = StreamConfig::new(
        request.width,
        request.height,
        request.fps,
        request.bitrate_kbps,
        codec,
    );
    // Ask for video and audio encryption whenever the Host offers it.
    config.encrypt_media = true;
    config.remote = is_remote(request.connected.ip);
    let support = request.connected.info.codec_mode_support;
    config.yuv444 = choose_yuv444(chroma, codec, support, DECODER_TAKES_444)
        && !request.connected.refused_444.has(codec);
    config
}

/// The Stream set up: the RTSP result, the media key and its id, the codec and whether it is 4:4:4.
type Launched = (StreamSetup, AesKey, i32, VideoCodec, bool);

/// `/launch` (or `/resume` when the Host runs an app already) and the RTSP handshake. While the Host still holds the
/// session of an earlier connect, it waits; `None`: the person ended the Stream meanwhile.
async fn launch(
    request: &StreamRequest,
    app_runs: Option<HostApp>,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    started: &RunningApp,
) -> Result<Option<Launched>, String> {
    let Connected { client, info, ip, .. } = &request.connected;
    let (key, key_id) = random_key();
    let launch = launch_request(request, key.clone(), key_id);
    let running_id = app_runs.as_ref().map(|a| a.id);
    let (mut reply, running) = launch_or_resume::launch_or_resume(client, &launch, running_id).await?;
    match running_id {
        None => request.connected.unseen_app.launched(running),
        Some(id) => request.connected.unseen_app.resumed(id),
    }
    // The app that ran already, else the one just launched.
    let _ = started.set(running.map(|_| app_runs.unwrap_or_else(|| HostApp::from(&request.app))));

    let mut codec = choose_codec(request.codec, info.codec_mode_support);
    // Cleared when the Host listed 4:4:4 but refused to set it up: the next try asks for 4:2:0.
    let mut chroma = request.chroma;
    let mut held = HeldSession::default();
    // One for all tries: they share the key.
    let mut sealer = RtspSealer::new(key.clone());
    loop {
        let config = stream_config(request, codec, chroma);
        if !held.waiting() {
            tracing::info!(
                %codec,
                chroma = if config.yuv444 { "4:4:4" } else { "4:2:0" },
                "asking the Host for the video"
            );
        }
        let error = match setup_stream_with(*ip, &reply.session_url, &mut sealer, &config).await {
            Ok(setup) => {
                tracing::info!(
                    remote = config.remote,
                    packet_size = setup.packet_size,
                    "video packets"
                );
                return Ok(Some((setup, key, key_id, codec, config.yuv444)));
            }
            Err(e) => e,
        };
        if let Some(again) = held.after(&error, Instant::now()) {
            tokio::select! {
                biased;
                quit_app = asked_to_stop(commands, started) => {
                    if quit_app {
                        cancel_once(client).await;
                    }
                    return Ok(None);
                }
                () = tokio::time::sleep(held_session::LOOK_AGAIN_AFTER) => {}
            }
            if again == Again::Resume {
                reply = client.resume(&launch).await.map_err(|e| format!("resume: {e}"))?;
            }
            continue;
        }
        match error {
            RtspError::CodecUnsupported(c)
                if c != VideoCodec::H264 && request.codec == CodecChoice::Auto =>
            {
                tracing::info!("the Host does not offer {c}; asking for H.264");
                codec = VideoCodec::H264;
            }
            e if config.yuv444 => {
                tracing::info!("the Host refused a 4:4:4 Stream ({e}); asking for 4:2:0");
                chroma = ChromaChoice::Yuv420;
            }
            e => return Err(format!("RTSP: {e}")),
        }
    }
}

/// Whether the app with this id is known to run on the Host.
fn is_running(started: &RunningApp, id: u32) -> bool {
    matches!(started.get(), Some(Some(app)) if app.id == id)
}

/// Waits until the person ends the Stream; other commands have no Stream to go to. `true` to end the app too.
async fn asked_to_stop(
    commands: &mut mpsc::UnboundedReceiver<Command>,
    started: &RunningApp,
) -> bool {
    while let Some(command) = commands.recv().await {
        match command {
            Command::Stop { quit_app } => return quit_app,
            // Before the first Stream it is not known which app runs.
            Command::StopApp(id) => return is_running(started, id),
            _ => {}
        }
    }
    false
}

/// Asks the Host to end its app, with one short try: the Host may be away, and its app with it.
async fn cancel_once(client: &HostClient) {
    let _ = tokio::time::timeout(Duration::from_secs(1), client.cancel()).await;
}

/// Time for the first audio ping to leave and reach the Host, before a Stream the decoder refused is taken down.
const PING_ARRIVES: Duration = Duration::from_millis(150);

/// What the decode thread asks of the session.
enum DecoderAsk {
    /// The decoder lost its reference frames: an IDR frame.
    Idr,
    /// The decoder cannot decode this 4:4:4 Stream: the same one at 4:2:0.
    Yuv420,
}

/// How one run of a Stream ended.
enum RunEnd {
    /// The Stream is over, as this event says.
    Over(SessionEvent),
    /// This device's decoder refused the 4:4:4 Stream, and it was taken down.
    Refused444(VideoCodec),
    /// The Host was frozen, so it lost its Virtual display; the Stream was taken down and its app ended.
    Frozen,
}

/// Runs the Stream to its end, and gives the event that says how it ended (`Err`: it never got going). When this
/// device's decoder refuses 4:4:4, the Stream is set up again at 4:2:0 (a `/resume`: the app stays open). After a
/// freeze of the Host too short to lose the Stream, it is set up again for a new Virtual display. When it
/// fails before its first picture, the app it started on the Host is closed.
async fn run_with_fallback(
    request: StreamRequest,
    sink: Arc<dyn SessionSink>,
    mut commands: mpsc::UnboundedReceiver<Command>,
    started: RunningApp,
    open_decoder: OpenDecoder,
    mut after_silence: bool,
) -> Result<SessionEvent, String> {
    let unseen_app = &request.connected.unseen_app;
    let sink = PictureWatch::new(sink, unseen_app.clone());
    loop {
        let end = run(&request, sink.clone(), &mut commands, &started, &open_decoder, after_silence).await;
        after_silence = false;
        // A dropped Stream (`Dropped`) is started again, and needs its app.
        if matches!(end, Err(_) | Ok(RunEnd::Over(SessionEvent::Ended(Err(_)))))
            && let Some(id) = unseen_app.take()
        {
            failed_connect::close_app(&request.connected.client, id).await;
        }
        match end? {
            RunEnd::Over(event) => return Ok(event),
            RunEnd::Refused444(codec) => {
                tracing::warn!(%codec, "this device's decoder cannot decode the 4:4:4 Stream; starting it again at 4:2:0");
                request.connected.refused_444.remember(codec);
            }
            RunEnd::Frozen => {}
        }
    }
}

/// The app that runs on the Host. After a silence of the Host ([`Session::start_after_silence`]) that turns out to be a
/// freeze, or was known as one when the Stream was lost, the app is ended where that closes nothing, so that none runs and the `/launch` makes a new Virtual display.
async fn app_to_resume(request: &StreamRequest, after_silence: bool) -> Result<Option<HostApp>, String> {
    let Connected { client, ip, .. } = &request.connected;
    let froze_before = request.connected.froze_before.take();
    let (running, was_frozen) = if after_silence && !froze_before {
        let addr = (*ip, client.https_port()).into();
        launch_or_resume::running_app_after_silence(client, addr).await?
    } else {
        (launch_or_resume::running_app(client).await?, froze_before)
    };
    if !was_frozen || !frozen_host::needs_relaunch(request, running.as_ref()) {
        return Ok(running);
    }
    tracing::info!("the Host was frozen, which costs it its Virtual display; launching the app again for a new one");
    match client.cancel().await {
        Ok(true) => Ok(None),
        refused => {
            tracing::warn!("the Host did not end the app ({refused:?}); resuming it");
            Ok(running)
        }
    }
}

/// One run of the Stream, from asking the Host for it until it is taken down.
async fn run(
    request: &StreamRequest,
    sink: Arc<dyn SessionSink>,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    started: &RunningApp,
    open_decoder: &OpenDecoder,
    after_silence: bool,
) -> Result<RunEnd, String> {
    // The Host may take a while to answer: the person can end the Stream meanwhile, and then nothing starts.
    let client = &request.connected.client;
    let app_runs = tokio::select! {
        biased;
        quit_app = asked_to_stop(commands, started) => {
            if quit_app {
                cancel_once(client).await;
            }
            return Ok(RunEnd::Over(SessionEvent::Ended(Ok(()))));
        }
        app_runs = app_to_resume(request, after_silence) => app_runs?,
    };
    let Some((setup, key, key_id, codec, yuv444)) =
        launch(request, app_runs, commands, started).await?
    else {
        return Ok(RunEnd::Over(SessionEvent::Ended(Ok(()))));
    };
    let ip = request.connected.ip;
    let control_config = ControlConfig {
        addr: (ip, setup.control_port).into(),
        connect_data: setup.control_connect_data.unwrap_or(0),
        key: key.clone(),
    };
    let mut control = ControlStream::connect(control_config)
        .await
        .map_err(|e| format!("control stream: {e}"))?;

    let stats = Arc::new(Mutex::new(StatsCounter::default()));
    let stop = Arc::new(AtomicBool::new(false));

    // Video: packets -> depacketizer (lumen-proto) -> this task -> decode thread -> sink.
    let video_socket = udp_to((ip, setup.video_port).into())
        .await
        .map_err(|e| format!("video socket: {e}"))?;
    let (video_tx, mut video_rx) = mpsc::channel(64);
    let video_key = setup
        .encryption
        .contains(EncryptionFlags::VIDEO)
        .then(|| key.clone());
    let video_task = tokio::spawn(receive_video_with_key(
        video_socket,
        VideoConfig {
            packet_size: setup.packet_size as usize,
        },
        video_key,
        setup.video_ping_payload,
        video_tx,
    ));
    let (decode_tx, decode_rx) = frame_queue(DECODE_QUEUE);
    let (decoder_name_tx, decoder_name_rx) = tokio::sync::oneshot::channel();
    let (decoder_ask_tx, mut decoder_ask_rx) = mpsc::unbounded_channel::<DecoderAsk>();
    let decode_thread = {
        let sink = sink.clone();
        let stats = stats.clone();
        let open_decoder = open_decoder.clone();
        std::thread::Builder::new()
            .name("lumen-decode".into())
            .spawn(move || {
                decode_loop(
                    open_decoder,
                    codec,
                    yuv444,
                    decode_rx,
                    sink,
                    stats,
                    decoder_name_tx,
                    decoder_ask_tx,
                )
            })
            .map_err(|e| format!("decode thread: {e}"))?
    };

    // Audio: its own socket task and the device on a thread of its own. The socket runs even with audio off:
    // the Host ends a Stream whose audio port is never pinged.
    let audio_key = setup
        .encryption
        .contains(EncryptionFlags::AUDIO)
        .then(|| AudioKey {
            key: key.clone(),
            key_id,
        });
    let audio = udp_to((ip, setup.audio_port).into())
        .await
        .map_err(|e| format!("audio socket: {e}"))?;
    let audio_started = tokio::time::Instant::now();
    let audio = start_audio(
        audio,
        audio_key,
        setup.audio_ping_payload,
        request.audio,
        stop.clone(),
        stats.clone(),
    );

    let decoder_name = match decoder_name_rx.await {
        Ok(Ok(name)) => name,
        failed => {
            stop.store(true, Ordering::Relaxed);
            control.disconnect();
            video_task.abort();
            audio.task.abort();
            let _ = audio.thread.join();
            return Err(match failed {
                Ok(Err(why)) => why,
                _ => "the decoder thread ended".into(),
            });
        }
    };
    sink.event(SessionEvent::Started {
        width: request.width,
        height: request.height,
        codec,
        decoder: decoder_name,
        pen_touch: setup.host.pen_touch(),
    });

    let mut windows = StatsWindows::new();
    // Frames decoded over the Stream's whole one-second windows, for the end-of-Stream log line.
    let mut frames_decoded: u64 = 0;
    let mut video_seen = false;
    // After a lost or dropped frame, later frames refer to it: skip them until an IDR frame comes.
    let mut waiting_for_idr = false;
    let mut quit_app = false;
    let mut starved = None;
    let mut refused_444 = false;
    let mut freeze_watch = FreezeWatch::new(request, started.get().and_then(Option::as_ref));
    let mut freeze_look = tokio::time::interval(frozen_host::LOOK_EVERY);
    freeze_look.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut froze = false;
    // The Host closed the Stream: it is stopping, or its app was ended.
    let mut ended_by_host = false;
    let mut typing = TypingPace::new();
    let send_input = |control: &ControlStream, packets: Vec<InputPacket>| {
        for packet in packets {
            if let Err(e) = control.send_input(packet.channel, packet.bytes, packet.reliable) {
                // The control stream is gone: its last event, read next, says why.
                tracing::debug!("control stream: {e}");
            }
        }
    };
    let result = loop {
        let typing_at = typing.next_at();
        tokio::select! {
            command = commands.recv() => match command {
                Some(Command::Input(packet)) => {
                    send_input(&control, typing.input(packet).into_iter().collect());
                }
                Some(Command::Type(packets)) => {
                    tracing::debug!(packets = packets.len(), "Paste as typing: typing, paced");
                    send_input(&control, typing.typed(packets, Instant::now()));
                }
                Some(Command::RunOnHost(index)) => {
                    tracing::info!(index, "asking the Host to run its command");
                    if let Err(e) = lumen_proto::server_commands::run(&control, index) {
                        // The control stream is gone: its last event, read next, says why.
                        tracing::debug!("control stream: {e}");
                    }
                }
                Some(Command::Stop { quit_app: q }) => { quit_app = q; break Ok(()); }
                Some(Command::StopApp(id)) => {
                    quit_app = is_running(started, id);
                    break Ok(());
                }
                None => break Ok(()),
            },
            event = control.next_event() => match event {
                Some(ControlEvent::Terminated(reason)) => {
                    ended_by_host = reason == TerminationReason::Graceful;
                    break Err(format!("the Host ended the Stream: {reason:?}"));
                }
                Some(ControlEvent::Lost { stalled }) => {
                    starved = Some(stalled);
                    break Err(lost_stream_message(stalled));
                }
                Some(ControlEvent::Disconnected) | None => {
                    ended_by_host = true;
                    break Err("the control stream disconnected".into());
                }
                Some(ControlEvent::Message { .. }) => {}
            },
            event = video_rx.recv() => match event {
                Some(VideoEvent::Frame(frame)) => {
                    if !video_seen {
                        control.video_seen();
                        video_seen = true;
                    }
                    stats.lock().unwrap().frame_received(frame.host_latency);
                    if waiting_for_idr && frame.kind != FrameKind::Idr {
                        stats.lock().unwrap().frame_dropped();
                        continue;
                    }
                    waiting_for_idr = false;
                    match decode_tx.try_send(frame) {
                        Ok(()) => {}
                        Err(std_mpsc::TrySendError::Full(_)) => {
                            stats.lock().unwrap().frame_dropped();
                            waiting_for_idr = true;
                            stats.lock().unwrap().idr_requested();
                            let _ = control.request_idr();
                        }
                        Err(std_mpsc::TrySendError::Disconnected(_)) => break Err("the decoder stopped".into()),
                    }
                }
                Some(VideoEvent::RequestIdr { .. }) => {
                    waiting_for_idr = true;
                    stats.lock().unwrap().idr_requested_for_loss();
                    let _ = control.request_idr();
                }
                None => break Err("the video stream stopped".into()),
            },
            Some(ask) = decoder_ask_rx.recv() => match ask {
                // The decode thread drops predicted frames itself until the IDR frame comes.
                DecoderAsk::Idr => {
                    stats.lock().unwrap().idr_requested();
                    let _ = control.request_idr();
                }
                DecoderAsk::Yuv420 => {
                    refused_444 = true;
                    // Sunshine waits 10 s for a session's first audio ping even when the Client has left, and
                    // answers no `/resume` until then: leave only after that ping.
                    let pinged = lumen_proto::audio::AUDIO_PING_DELAY + PING_ARRIVES;
                    tokio::time::sleep_until(audio_started + pinged).await;
                    break Ok(());
                }
            },
            () = tokio::time::sleep_until(typing_at.unwrap_or_else(Instant::now).into()), if typing_at.is_some() => {
                send_input(&control, typing.due(Instant::now()));
            }
            _ = freeze_look.tick() => {
                if freeze_watch.as_mut().is_some_and(|w| w.look(&control.stats())) {
                    tracing::info!("the Host was frozen, which costs it its Virtual display; launching the app again for a new one");
                    froze = true;
                    quit_app = true;
                    break Ok(());
                }
            }
            window = windows.next() => {
                let link = control.stats();
                let mut snapshot = stats.lock().unwrap().take(window, link.round_trip_time);
                snapshot.link_gap = link.last_gap.is_some_and(|at| at.elapsed() <= window);
                frames_decoded += u64::from(snapshot.frames_decoded);
                sink.event(SessionEvent::Stats(snapshot));
            }
        }
    };

    if result.is_err() && freeze_watch.is_some_and(|w| w.is_frozen()) {
        request.connected.froze_before.remember();
    }
    stop.store(true, Ordering::Relaxed);
    control.disconnect();
    video_task.abort();
    audio.task.abort();
    let _ = audio.thread.join();
    tracing::info!(
        frames_decoded,
        audio_packets = audio.packets.load(Ordering::Relaxed),
        "Stream ended"
    );
    drop(decode_tx);
    let _ = decode_thread.join();
    if refused_444 {
        return Ok(RunEnd::Refused444(codec));
    }
    if quit_app {
        // Sunshine answers /cancel once the session is gone; a few tries cover its shutdown.
        for _ in 0..3 {
            if request.connected.client.cancel().await.is_ok() {
                break;
            }
        }
    }
    if froze {
        // The Host may have refused to end the app while the Stream was still ending: the next run asks once more.
        request.connected.froze_before.remember();
        return Ok(RunEnd::Frozen);
    }
    if let (Err(why), true) = (&result, ended_by_host) {
        let client = &request.connected.client;
        let watch = host_stop::watch(
            || host_stop::host_answers(client),
            || {
                tracing::info!("the Host stopped; waiting for it to come back");
                sink.event(SessionEvent::HostStopped);
            },
        );
        let quit = async {
            // Another app may run by the time the Host is back, so none counts as known here.
            if asked_to_stop(commands, &RunningApp::default()).await {
                cancel_once(client).await;
            }
        };
        return Ok(RunEnd::Over(host_stop::end(watch, quit, why.clone()).await));
    }
    Ok(RunEnd::Over(match (result, starved) {
        (Err(_), Some(stalled)) => SessionEvent::Dropped { stalled },
        (result, _) => SessionEvent::Ended(result),
    }))
}

fn decode_loop(
    open_decoder: OpenDecoder,
    codec: VideoCodec,
    yuv444: bool,
    mut frames: FrameReceiver,
    sink: Arc<dyn SessionSink>,
    stats: Arc<Mutex<StatsCounter>>,
    ready: tokio::sync::oneshot::Sender<Result<String, String>>,
    asks: mpsc::UnboundedSender<DecoderAsk>,
) {
    let config = DecoderConfig {
        codec: decoder_codec(codec),
        acceleration: decoder_acceleration(yuv444),
    };
    let mut open = || open_decoder(config);
    let mut decoder = match open() {
        Ok(d) => {
            let _ = ready.send(Ok(d.backend().to_string()));
            d
        }
        Err(e) => {
            let _ = ready.send(Err(format!("no {codec} decoder: {e}")));
            return;
        }
    };
    let mut feeder = DecodeFeed::new();
    let mut inside = InDecoder::default();
    let mut decoded_by = None;
    while let Some((frame, show)) = frames.next_frame() {
        let started = Instant::now();
        inside.enter(
            feeder.next_pts(),
            FrameTimes::decoding(stats.clone(), frame.received, started),
        );
        // A decoder that fails again after its reset (its codec service died) is replaced by a new one.
        let fed = feeder.feed_reopening(&mut decoder, &mut open, &frame, &mut |f| {
            deliver(f, show, &sink, &mut inside, &stats)
        });
        if fed.decoded {
            stats.lock().unwrap().frame_decoded(started.elapsed());
            let backend = decoder.backend();
            if decoded_by != Some(backend) {
                decoded_by = Some(backend);
                sink.decoded_by(backend);
            }
        }
        if fed.dropped {
            stats.lock().unwrap().frame_dropped();
        }
        // The session asks the Host; it is gone when the Stream is ending.
        if fed.refused && yuv444 {
            let _ = asks.send(DecoderAsk::Yuv420);
        } else if fed.request_idr {
            let _ = asks.send(DecoderAsk::Idr);
        }
    }
}

/// Hands a decoded picture to the window. With `show` false a newer frame waits already: the picture is left out
/// before its copy, so the decoder catches up. A picture already in CPU memory has no copy to save, and goes on.
fn deliver(
    frame: lumen_decode::DecodedFrame,
    show: bool,
    sink: &Arc<dyn SessionSink>,
    inside: &mut InDecoder,
    stats: &Arc<Mutex<StatsCounter>>,
) {
    if !show && let lumen_decode::DecodedFrame::Gpu(gpu) = &frame {
        if let Some(times) = inside.leave(gpu.pts) {
            times.replaced();
        }
        return;
    }
    let decoded = Instant::now();
    match frame.into_cpu() {
        Ok(cpu) => {
            let copied = Instant::now();
            // A picture whose timestamp matches no frame is still shown; its times start at the decoder's output.
            let times = match inside.leave(cpu.pts) {
                Some(mut times) => {
                    times.decoded(decoded, copied);
                    times
                }
                None => FrameTimes::decoding(stats.clone(), None, copied),
            };
            sink.frame(cpu, times);
        }
        Err(e) => tracing::debug!("download decoded frame: {e}"),
    }
}

struct Audio {
    task: tokio::task::JoinHandle<()>,
    thread: std::thread::JoinHandle<()>,
    /// Audio packets received from the Host in this Stream, for the end-of-Stream log line.
    packets: Arc<AtomicU64>,
}

/// Receives audio packets (stamping each with its arrival time for the adaptive jitter buffer) and, when `play_audio`
/// is set and an output device opens, plays them.
fn start_audio(
    socket: UdpSocket,
    key: Option<AudioKey>,
    ping_payload: Option<[u8; 16]>,
    play_audio: bool,
    stop: Arc<AtomicBool>,
    stats: Arc<Mutex<StatsCounter>>,
) -> Audio {
    let (stream_tx, mut stream_rx) =
        tokio::sync::oneshot::channel::<Option<Arc<lumen_audio::AudioStream>>>();
    // The device: cpal's stream may not leave the thread that made it, so it lives on one of its own.
    let thread = std::thread::Builder::new()
        .name("lumen-audio".into())
        .spawn(move || {
            if !play_audio {
                let _ = stream_tx.send(None);
                return;
            }
            // 5 ms packets (StreamConfig's audio_packet_ms): 240 samples at 48 kHz.
            let stream = lumen_audio::OpusConfig::stereo(240)
                .and_then(|config| {
                    lumen_audio::AudioStream::adaptive(
                        config,
                        lumen_audio::AdaptiveConfig::default(),
                    )
                })
                .map(Arc::new);
            let stream = match stream {
                Ok(s) => s,
                Err(e) => {
                    tracing::warn!("audio: {e}; no audio");
                    let _ = stream_tx.send(None);
                    return;
                }
            };
            let output = play(stream.clone());
            let _ = stream_tx.send(output.is_some().then_some(stream));
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(100));
            }
            drop(output);
        })
        .expect("spawn the audio thread");

    let packets = Arc::new(AtomicU64::new(0));
    let received = packets.clone();
    let task = tokio::spawn(async move {
        // With no output device the packets are dropped, but the socket still pings the Host: Sunshine ends a
        // Stream whose audio port never hears from the Client within 10 s ("Initial Ping Timeout"). So the
        // pings start at once, before the output device has opened, which can take longer than that (B12: on iOS
        // a system whose audio output does not run takes about 30 s to say so). Packets that arrive before then
        // are dropped.
        let mut stream: Option<Arc<lumen_audio::AudioStream>> = None;
        let mut opening = true;
        let mut depacketizer = AudioDepacketizer::new(key);
        let mut buf = vec![0u8; 2048];
        let mut out = Vec::new();
        // The first audio ping waits AUDIO_PING_DELAY so it never reaches the Host with the first video ping
        // (Apollo 0.4.6 would then give both streams one port, B80).
        let mut ping = tokio::time::interval_at(
            tokio::time::Instant::now() + lumen_proto::audio::AUDIO_PING_DELAY,
            lumen_proto::video::PING_INTERVAL,
        );
        let mut count = 0u32;
        loop {
            tokio::select! {
                opened = &mut stream_rx, if opening => {
                    opening = false;
                    stream = opened.ok().flatten();
                }
                _ = ping.tick() => {
                    count = count.wrapping_add(1);
                    let sent = socket.send(&lumen_proto::video::ping_packet(ping_payload.as_ref(), count)).await;
                    if let Err(e) = unless_refused(sent) {
                        tracing::warn!("audio socket: {e}; no audio");
                        return;
                    }
                }
                n = socket.recv(&mut buf) => {
                    let n = match unless_refused(n) {
                        Ok(Some(n)) => n,
                        Ok(None) => continue,
                        Err(e) => {
                            tracing::warn!("audio socket: {e}; no audio");
                            return;
                        }
                    };
                    let arrived = Instant::now();
                    if received.fetch_add(1, Ordering::Relaxed) == 0 {
                        tracing::info!("first audio packet from the Host");
                    }
                    depacketizer.push(&buf[..n], &mut out);
                    for event in out.drain(..) {
                        match event {
                            AudioEvent::Frame(f) => {
                                if let Some(stream) = &stream {
                                    stream.push_at(f.sequence, &f.data, arrived);
                                }
                            }
                            AudioEvent::Lost { .. } => stats.lock().unwrap().audio_lost(),
                        }
                    }
                }
            }
        }
    });
    Audio {
        task,
        thread,
        packets,
    }
}

/// Opens the default output device for `stream`.
fn play(stream: Arc<lumen_audio::AudioStream>) -> Option<lumen_audio::AudioOutput> {
    match lumen_audio::AudioOutput::open(stream) {
        Ok(output) => Some(output),
        Err(e) => {
            tracing::warn!("audio output: {e}; no audio");
            None
        }
    }
}

/// The one-second windows the Stream stats are counted over.
struct StatsWindows {
    ticker: tokio::time::Interval,
    start: tokio::time::Instant,
}

impl StatsWindows {
    fn new() -> Self {
        let start = tokio::time::Instant::now();
        // The first window closes a second from now (a bare `interval` ticks at once, an empty window).
        let mut ticker = tokio::time::interval_at(start + Duration::from_secs(1), Duration::from_secs(1));
        // After lumen was starved of CPU, the missed ticks would all fire at once (the default `Burst`), each
        // closing a window a few microseconds long with an absurd rate. `Delay` fires one tick, closing the window
        // that spans the stall, and the next a full second after it.
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        StatsWindows { ticker, start }
    }

    /// Waits for the current window to close and gives its length.
    async fn next(&mut self) -> Duration {
        self.ticker.tick().await;
        let now = tokio::time::Instant::now();
        let window = now - self.start;
        self.start = now;
        window
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::StatsCounter;

    /// After lumen was starved of CPU, no window is a few microseconds long with an absurd frame rate (B19).
    #[tokio::test(start_paused = true)]
    async fn window_after_a_stall_reports_a_sane_rate() {
        let mut windows = StatsWindows::new();
        assert_eq!(windows.next().await, Duration::from_secs(1));
        // Starved of CPU for 5.5 s: the task does not run, the ticks are missed.
        tokio::time::advance(Duration::from_millis(5500)).await;
        // The window that spans the stall is long; every window after it is about a second again.
        let stalled = windows.next().await;
        assert!(stalled >= Duration::from_millis(5500), "stalled window {stalled:?}");
        for _ in 0..5 {
            let mut counter = StatsCounter::default();
            // 30 fps of frames arrive within each window.
            for _ in 0..30 {
                counter.frame_received(0);
            }
            let window = windows.next().await;
            let stats = counter.take(window, Duration::ZERO);
            assert!(
                window >= Duration::from_millis(500),
                "a window of {window:?} gives {:.1} fps received",
                stats.received_fps()
            );
            assert!(stats.received_fps() <= 60.0, "{:.1} fps received", stats.received_fps());
        }
    }
}
