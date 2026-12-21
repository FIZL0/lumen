//! Whether a Stream starts with `/launch` or `/resume`. A Host refuses `/launch` while an app runs, and
//! `/resume` while none does, so lumen asks for a fresh serverinfo first. The answer from connect time does not
//! do: a Stream set up again after a drop finds the app it started itself still running.

use std::time::Duration;

use lumen_proto::http::{HostClient, HostError, LaunchReply, LaunchRequest};
use tokio::time::{Instant, sleep};

use crate::host_stop::BACK_WITHIN;

/// Time between a failed serverinfo request and the next one.
const ASK_AGAIN_AFTER: Duration = Duration::from_millis(250);

/// Asks the Host whether an app runs. A Host that does not answer (frozen, or its network is away) is asked
/// again for [`BACK_WITHIN`]; one that refuses the question is not.
pub async fn app_runs(client: &HostClient) -> Result<bool, String> {
    let since = Instant::now();
    loop {
        let error = match client.server_info().await {
            Ok(info) => return Ok(info.running_app().is_some()),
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

/// `/resume` when an app runs on the Host (`app_runs`), else `/launch`; and `/resume` after all when the Host
/// refuses the `/launch` because an app runs.
pub async fn launch_or_resume(
    client: &HostClient,
    request: &LaunchRequest,
    app_runs: bool,
) -> Result<LaunchReply, String> {
    if !app_runs {
        match client.launch(request).await {
            Err(e) if refused_for_running_app(&e) => {
                tracing::info!("an app runs on the Host after all; resuming it");
            }
            reply => return reply.map_err(|e| format!("launch: {e}")),
        }
    }
    client
        .resume(request)
        .await
        .map_err(|e| format!("resume: {e}"))
}

/// Sunshine's and Apollo's refusal of a `/launch` while an app runs. Its code, 400, also stands for other
/// refusals, so the message decides.
fn refused_for_running_app(error: &HostError) -> bool {
    matches!(error, HostError::Status { code: 400, message } if message.contains("already running"))
}
