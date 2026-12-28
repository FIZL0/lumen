//! A connect that fails after the Host started the app for it: the app is closed again, so the Host is as it was
//! before. An app that ran before the connect stays open.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use lumen_decode::CpuFrame;
use lumen_proto::http::HostClient;

use crate::frame_times::FrameTimes;
use crate::session::{SessionEvent, SessionSink};

/// The time closing the app gets. The person reads why the connect failed only after it.
const CLOSE_WITHIN: Duration = Duration::from_secs(5);

/// Passes everything on to the Stream's sink, and remembers whether a picture was among it: until the first one a
/// Stream that ends is a failed connect.
pub struct PictureWatch {
    sink: Arc<dyn SessionSink>,
    seen: AtomicBool,
}

impl PictureWatch {
    pub fn new(sink: Arc<dyn SessionSink>) -> Arc<Self> {
        Arc::new(PictureWatch { sink, seen: AtomicBool::new(false) })
    }

    pub fn seen(&self) -> bool {
        self.seen.load(Ordering::Relaxed)
    }
}

impl SessionSink for PictureWatch {
    fn event(&self, event: SessionEvent) {
        self.sink.event(event);
    }

    fn frame(&self, frame: CpuFrame, times: FrameTimes) {
        self.seen.store(true, Ordering::Relaxed);
        self.sink.frame(frame, times);
    }

    fn decoded_by(&self, decoder: &'static str) {
        self.sink.decoded_by(decoder);
    }
}

/// Closes the app with this id, which the failed connect started. `/cancel` closes whatever runs, so the Host is
/// asked first whether it is still that one.
pub async fn close_app(client: &HostClient, id: u32) {
    let close = async {
        if client.server_info().await?.running_app() != Some(id) {
            return Ok(false);
        }
        client.cancel().await
    };
    match tokio::time::timeout(CLOSE_WITHIN, close).await {
        Ok(Ok(true)) => tracing::info!("the connect failed; closed the app it had started on the Host"),
        Ok(Ok(false)) => tracing::info!("the connect failed; the app it had started does not run any more"),
        Ok(Err(e)) => tracing::warn!("could not close the app the failed connect had started: {e}"),
        Err(_) => tracing::warn!("the Host did not say in time that it closed the app the failed connect had started"),
    }
}
