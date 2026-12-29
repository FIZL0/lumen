//! Whether a Stream starts with `/launch` or `/resume`. A Host refuses `/launch` while an app runs, and
//! `/resume` while none does, so lumen asks for a fresh serverinfo first. The answer from connect time does not
//! do: a Stream set up again after a drop finds the app it started itself still running.

use std::net::SocketAddr;
use std::time::Duration;

use lumen_proto::http::{App, HostClient, HostError, LaunchReply, LaunchRequest, ServerInfo};
use tokio::time::{Instant, sleep};

use crate::frozen_host;
use crate::host_stop::BACK_WITHIN;

/// Time between a failed serverinfo request and the next one.
const ASK_AGAIN_AFTER: Duration = Duration::from_millis(250);

/// The app that runs on a Host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostApp {
    pub id: u32,
    /// Apollo's UUID for it; `None` on Sunshine.
    pub uuid: Option<String>,
}

impl HostApp {
    /// The one that runs by this serverinfo, if any.
    pub fn running(info: &ServerInfo) -> Option<HostApp> {
        let id = info.running_app()?;
        Some(HostApp { id, uuid: info.current_game_uuid.clone() })
    }
}

/// `app`, once the Host launched it.
impl From<&App> for HostApp {
    fn from(app: &App) -> HostApp {
        HostApp { id: app.id, uuid: app.uuid.clone() }
    }
}

/// Asks the Host which app runs, if any. A Host that does not answer (frozen, or its network is away) is asked
/// again for [`BACK_WITHIN`]; one that refuses the question is not.
pub async fn running_app(client: &HostClient) -> Result<Option<HostApp>, String> {
    ask_running_app(client, None).await.map(|(app, _)| app)
}

/// [`running_app`], for a Stream started again after the Host at `addr` (its HTTPS port) stopped answering. Also says
/// whether the Host was frozen while it was asked ([`frozen_host`]).
pub async fn running_app_after_silence(
    client: &HostClient,
    addr: SocketAddr,
) -> Result<(Option<HostApp>, bool), String> {
    ask_running_app(client, Some(addr)).await
}

/// `watched`: where to look whether the Host is frozen.
async fn ask_running_app(
    client: &HostClient,
    watched: Option<SocketAddr>,
) -> Result<(Option<HostApp>, bool), String> {
    let since = Instant::now();
    let mut was_frozen = false;
    loop {
        let answer = match watched {
            Some(addr) => {
                let (answer, frozen) = frozen_host::watch(addr, client.server_info()).await;
                was_frozen |= frozen;
                answer
            }
            None => client.server_info().await,
        };
        let error = match answer {
            Ok(info) => return Ok((HostApp::running(&info), was_frozen)),
            Err(e) => e,
        };
        let refused = matches!(
            error,
            HostError::Status { .. } | HostError::NotPinned | HostError::Tls(_)
        );
        if refused || since.elapsed() >= BACK_WITHIN {
            return Err(format!("serverinfo: {error}"));
        }
        tracing::info!("could not read the Host's serverinfo ({error}); asking again");
        sleep(ASK_AGAIN_AFTER).await;
    }
}

/// `/resume` when an app runs on the Host (`running`, its id), else `/launch`; and `/resume` after all when the
/// Host refuses the `/launch` because an app runs. Also gives the id of the app that runs now, `None` after such
/// a refusal: it is not known which one it is.
pub async fn launch_or_resume(
    client: &HostClient,
    request: &LaunchRequest,
    running: Option<u32>,
) -> Result<(LaunchReply, Option<u32>), String> {
    if running.is_none() {
        match client.launch(request).await {
            Err(e) if refused_for_running_app(&e) => {
                tracing::info!("an app runs on the Host after all; resuming it");
            }
            reply => {
                return reply
                    .map(|r| (r, Some(request.app_id)))
                    .map_err(|e| format!("launch: {e}"));
            }
        }
    }
    client
        .resume(request)
        .await
        .map(|r| (r, running))
        .map_err(|e| format!("resume: {e}"))
}

/// Sunshine's and Apollo's refusal of a `/launch` while an app runs. Its code, 400, also stands for other
/// refusals, so the message decides.
fn refused_for_running_app(error: &HostError) -> bool {
    matches!(error, HostError::Status { code: 400, message } if message.contains("already running"))
}
