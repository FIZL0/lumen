//! Pairing with a Host (docs/protocol.md section 2): the five `/pair` requests, with the crypto from
//! [`lumen_crypto::ClientPairing`], then a client pinned to the Host's certificate for every later call.
//!
//! A pairing that fails or is given up after its first request sends the **pairing cancel request**, so the
//! Host does not keep a half-finished session for this Client's `uniqueid` (Sunshine would refuse the next
//! try with 409 "A pairing session with this uniqueid already exists"). Neither Sunshine nor Apollo has an
//! `/unpair` route; both drop the pending session when a pairing step fails, so the cancel request is a
//! `/pair` step that always fails: a `clientpairingsecret` too short to be valid (`SUN`/`APO nvhttp.cpp`
//! `clientpairingsecret` and `fail_pair`). It never pairs anything.
//!
//! The PIN, keys and certificates are never logged.

use std::time::Duration;

use lumen_crypto::{ClientIdentity, ClientPairing, PairingError};

use crate::http::{AppVersion, HostClient, HostError, REQUEST_TIMEOUT, Reply, ServerInfo, hex, unhex};

/// The Host's status code when a pairing session for this `uniqueid` is still pending.
pub const STATUS_SESSION_EXISTS: u32 = 409;

/// Why pairing failed.
#[derive(Debug, thiserror::Error)]
pub enum PairError {
    #[error(transparent)]
    Host(#[from] HostError),
    #[error(transparent)]
    Crypto(#[from] PairingError),
    #[error("the Host's app version {0:?} is older than 7; only Sunshine and Apollo (7.x) are supported")]
    UnsupportedHost(AppVersion),
    #[error("the Host turned the pairing down at {0}")]
    Rejected(&'static str),
    /// Pairing with a one-time PIN ([`crate::pair_otp`]): the Host has no one-time PIN, or it expired.
    #[error("the Host has no one-time PIN, or it expired (it lasts 3 minutes); make a new one on the Host")]
    OtpNotAvailable,
}

impl PairError {
    /// True when the PIN did not match the one typed on the Host.
    pub fn is_wrong_pin(&self) -> bool {
        matches!(self, PairError::Crypto(PairingError::WrongPin))
    }
}

/// A finished pairing.
#[derive(Debug)]
pub struct Paired {
    /// The Host's certificate (DER): store it and pin it for every later HTTPS call.
    pub host_cert_der: Vec<u8>,
    /// The Host's `serverinfo` from before pairing (over HTTP).
    pub server_info: ServerInfo,
    /// A client for this Host over HTTPS, pinned to [`Paired::host_cert_der`].
    pub client: HostClient,
}

/// Pair `identity` with the Host behind `client` (unpinned, plain HTTP), using the `pin` a person types on the
/// Host. `device_name` is the name the Host lists for this Client.
///
/// The first `/pair` request has no timeout: the Host answers it once a person types the PIN. Dropping the
/// returned future (the person gave up) sends the pairing cancel request from a background task.
pub async fn pair(
    client: &HostClient,
    identity: &ClientIdentity,
    pin: &str,
    device_name: &str,
) -> Result<Paired, PairError> {
    pair_with(client, identity, pin, device_name, None).await
}

/// [`pair`], with Apollo's `otpauth` field on the first request when `otp_passphrase` is set
/// ([`crate::pair_otp`]).
pub(crate) async fn pair_with(
    client: &HostClient,
    identity: &ClientIdentity,
    pin: &str,
    device_name: &str,
    otp_passphrase: Option<&str>,
) -> Result<Paired, PairError> {
    let mut crypto = ClientPairing::new(identity, pin)?;
    let server_info = client.server_info_http().await?;
    if server_info.app_version.major() < 7 {
        return Err(PairError::UnsupportedHost(server_info.app_version));
    }

    await_pending_cancels().await;
    let mut guard = CancelOnDrop { client: Some(client.clone()), device_name: device_name.to_string() };
    let otp = otp_passphrase.map(|p| (pin, p));
    let result = steps(client, identity, &mut crypto, device_name, server_info.https_port, otp).await;
    guard.client = None;
    match result {
        Ok((host_cert_der, pinned)) => Ok(Paired { host_cert_der, server_info, client: pinned }),
        Err(e) => {
            tracing::debug!(error = %e, "pairing failed; sending the pairing cancel request");
            cancel_pairing(client, device_name).await;
            Err(e)
        }
    }
}

/// The pairing cancel request: make the Host drop a pending pairing session for this Client's `uniqueid`.
/// Best effort: errors are ignored (the Host may have dropped the session already).
pub async fn cancel_pairing(client: &HostClient, device_name: &str) {
    let query = pair_query(device_name, vec![("clientpairingsecret", "00".into())]);
    if let Err(e) = client.get(false, "/pair", &query, Some(REQUEST_TIMEOUT)).await {
        tracing::debug!(error = %e, "pairing cancel request failed");
    }
}

/// Sends the pairing cancel request if a pairing future is dropped half way.
struct CancelOnDrop {
    client: Option<HostClient>,
    device_name: String,
}

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        let Some(client) = self.client.take() else { return };
        if let Ok(rt) = tokio::runtime::Handle::try_current() {
            let name = std::mem::take(&mut self.device_name);
            let sent = rt.spawn(async move { cancel_pairing(&client, &name).await });
            pending_cancels().push(sent);
        }
    }
}

/// The pairing cancel requests [`CancelOnDrop`] sent in the background. The next pairing waits for them, so a
/// late one cannot end its session on the Host (Apollo keeps one session per `uniqueid` and reuses it).
static PENDING_CANCELS: std::sync::Mutex<Vec<tokio::task::JoinHandle<()>>> = std::sync::Mutex::new(Vec::new());

fn pending_cancels() -> std::sync::MutexGuard<'static, Vec<tokio::task::JoinHandle<()>>> {
    PENDING_CANCELS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Waits for the pairing cancel requests of pairings given up before this one.
async fn await_pending_cancels() {
    let sent = std::mem::take(&mut *pending_cancels());
    for request in sent {
        let _ = request.await;
    }
}

fn pair_query(device_name: &str, step: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
    let mut q = vec![("devicename", device_name.to_string()), ("updateState", "1".into())];
    q.extend(step);
    q
}

/// One `/pair` request; the reply must say `paired=1`. Returns the body.
async fn step(
    client: &HostClient,
    https: bool,
    device_name: &str,
    what: Vec<(&'static str, String)>,
    timeout: Option<Duration>,
    name: &'static str,
) -> Result<String, PairError> {
    let body = client.get(https, "/pair", &pair_query(device_name, what), timeout).await?;
    if Reply::parse(&body)?.text("paired").map(str::trim) != Some("1") {
        return Err(PairError::Rejected(name));
    }
    Ok(body)
}

fn hex_field(body: &str, tag: &'static str) -> Result<Vec<u8>, PairError> {
    let reply = Reply::parse(body)?;
    Ok(reply.text(tag).and_then(unhex).ok_or(HostError::Field(tag))?)
}

async fn steps(
    client: &HostClient,
    identity: &ClientIdentity,
    crypto: &mut ClientPairing<'_>,
    device_name: &str,
    https_port: Option<u16>,
    otp: Option<(&str, &str)>,
) -> Result<(Vec<u8>, HostClient), PairError> {
    // 1: send the salt and our certificate; waits for the PIN. A stale session of ours (409) is cancelled
    // and the request tried once more. With a one-time PIN, `otpauth` proves it and the Host answers at once.
    let getservercert = || {
        let salt = hex(&crypto.salt());
        let otpauth = otp.map(|(pin, passphrase)| crate::pair_otp::otp_auth(pin, &salt, passphrase));
        let mut q = vec![
            ("phrase", "getservercert".to_string()),
            ("salt", salt),
            ("clientcert", hex(identity.cert_pem().as_bytes())),
        ];
        q.extend(otpauth.map(|a| ("otpauth", a)));
        step(client, false, device_name, q, None, "getservercert")
    };
    let body = match getservercert().await {
        Err(PairError::Host(HostError::Status { code: STATUS_SESSION_EXISTS, .. })) => {
            tracing::debug!("a pairing session of this Client is still pending on the Host; cancelling it");
            cancel_pairing(client, device_name).await;
            getservercert().await?
        }
        other => other?,
    };
    crypto.set_host_cert(&hex_field(&body, "plaincert")?)?;

    // 2 and 3: the challenges.
    let what = vec![("clientchallenge", hex(&crypto.client_challenge()))];
    let body = step(client, false, device_name, what, Some(REQUEST_TIMEOUT), "clientchallenge").await?;
    let answer = crypto.answer_challenge_response(&hex_field(&body, "challengeresponse")?)?;
    let what = vec![("serverchallengeresp", hex(&answer))];
    let body = step(client, false, device_name, what, Some(REQUEST_TIMEOUT), "serverchallengeresp").await?;

    // Checks the Host's signature and the PIN before revealing our secret.
    let secret = crypto.client_pairing_secret(&hex_field(&body, "pairingsecret")?)?;

    // 4: our secret; the Host stores our certificate.
    let what = vec![("clientpairingsecret", hex(&secret))];
    step(client, false, device_name, what, Some(REQUEST_TIMEOUT), "clientpairingsecret").await?;

    // 5: the HTTPS side must accept us with the pinned certificate.
    let host_cert = crypto.host_cert_der().ok_or(PairingError::OutOfOrder("no Host certificate"))?.to_vec();
    let pinned = client.pinned(identity, &host_cert, https_port)?;
    step(&pinned, true, device_name, vec![("phrase", "pairchallenge".into())], Some(REQUEST_TIMEOUT), "pairchallenge").await?;
    Ok((host_cert, pinned))
}
