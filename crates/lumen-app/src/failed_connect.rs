//! A connect that fails after the Host started the app for it: the app is closed again, so the Host is as it was
//! before. An app that ran before the connect stays open.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use lumen_decode::CpuFrame;
use lumen_proto::http::{HostClient, HostError};

use crate::frame_times::FrameTimes;
use crate::session::{SessionEvent, SessionSink};

/// The time closing the app gets. The person reads why the connect failed only after it.
const CLOSE_WITHIN: Duration = Duration::from_secs(5);
/// A Host still taking the Stream down can refuse to close its app: it is asked again after this long.
const ASK_AGAIN_AFTER: Duration = Duration::from_millis(250);

/// The id of the app lumen started on a Host and has shown no picture of yet: until the first one a Stream that
/// fails is a failed connect. Clones share it, so a Stream started again after a drop still knows the app as its own.
#[derive(Clone, Debug, Default)]
pub struct UnseenApp(Arc<Mutex<Option<u32>>>);

impl UnseenApp {
    /// The Host launched this app; `None`: it resumed one that ran after all.
    pub fn launched(&self, app: Option<u32>) {
        *self.0.lock().unwrap() = app;
    }

    /// The Host resumed the app with this id: any other one is not running any more.
    pub fn resumed(&self, id: u32) {
        self.0.lock().unwrap().take_if(|own| *own != id);
    }

    /// The app, which is not remembered after this.
    pub fn take(&self) -> Option<u32> {
        self.0.lock().unwrap().take()
    }
}

/// Passes everything on to the Stream's sink; a picture makes the app a seen one.
pub struct PictureWatch {
    sink: Arc<dyn SessionSink>,
    unseen_app: UnseenApp,
}

impl PictureWatch {
    pub fn new(sink: Arc<dyn SessionSink>, unseen_app: UnseenApp) -> Arc<Self> {
        Arc::new(PictureWatch { sink, unseen_app })
    }
}

impl SessionSink for PictureWatch {
    fn event(&self, event: SessionEvent) {
        self.sink.event(event);
    }

    fn frame(&self, frame: CpuFrame, times: FrameTimes) {
        self.unseen_app.take();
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
        loop {
            if client.server_info().await?.running_app() != Some(id) {
                return Ok::<_, HostError>(false);
            }
            match client.cancel().await {
                Ok(true) => return Ok(true),
                Ok(false) => tracing::debug!("the Host did not close its app; asking again"),
                Err(e) => tracing::debug!("the Host did not close its app ({e}); asking again"),
            }
            tokio::time::sleep(ASK_AGAIN_AFTER).await;
        }
    };
    match tokio::time::timeout(CLOSE_WITHIN, close).await {
        Ok(Ok(true)) => tracing::info!("the connect failed; closed the app it had started on the Host"),
        Ok(Ok(false)) => tracing::info!("the connect failed; the app it had started does not run any more"),
        Ok(Err(e)) => tracing::warn!("could not close the app the failed connect had started: {e}"),
        Err(_) => tracing::warn!("the Host did not say in time that it closed the app the failed connect had started"),
    }
}
