//! Whether a Stream starts with `/launch` or `/resume`. A Host refuses `/launch` while an app runs, and
//! `/resume` while none does, so lumen asks for a fresh serverinfo first. The answer from connect time does not
//! do: a Stream set up again after a drop finds the app it started itself still running.

use std::time::Duration;

use lumen_proto::http::{HostClient, HostError, LaunchReply, LaunchRequest};
use tokio::time::{Instant, sleep};

use crate::host_stop::BACK_WITHIN;

/// Time between a failed serverinfo request and the next one.
const ASK_AGAIN_AFTER: Duration = Duration::from_millis(250);

/// Asks the Host which app runs (its id), if any. A Host that does not answer (frozen, or its network is away)
/// is asked again for [`BACK_WITHIN`]; one that refuses the question is not.
pub async fn running_app(client: &HostClient) -> Result<Option<u32>, String> {
    let since = Instant::now();
    loop {
        let error = match client.server_info().await {
            Ok(info) => return Ok(info.running_app()),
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
