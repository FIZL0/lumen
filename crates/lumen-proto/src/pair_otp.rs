//! Pairing with Apollo's one-time PIN, for when nobody sits at the Host (docs/ux.md, "Pairing").
//!
//! On Apollo's web page (PIN, then One-Time PIN) a person sets a passphrase and Apollo shows a 4-digit PIN
//! that lasts 3 minutes (`APO nvhttp.cpp request_otp`, `OTP_EXPIRE_DURATION`). The Client then pairs as
//! usual ([`crate::pair`]) with that PIN, and its first request also carries
//! `otpauth = HEX(SHA-256(pin || salt || passphrase))`, `salt` being the hex text sent in the same request.
//! When it matches, Apollo answers at once instead of waiting for a PIN typed on the Host; when it does not,
//! Apollo answers with a random PIN, so the pairing fails later as a wrong PIN. So does a one-time PIN that
//! expired or was never made: Apollo first sets status 503 "OTP auth not available.", then falls through to
//! the same random-PIN answer, which overwrites it with 200 (`APO nvhttp.cpp pair`). The Client cannot tell
//! the cases apart. Sunshine has no one-time PIN: it ignores `otpauth` and waits for a PIN typed on the Host.
//!
//! The PIN and passphrase are never logged.

use lumen_crypto::ClientIdentity;
use lumen_crypto::pairing::hash;

use crate::http::HostClient;
use crate::pair::{PairError, Paired, pair_with};

/// The fewest characters Apollo takes for a passphrase (`APO nvhttp.cpp request_otp`).
pub const MIN_PASSPHRASE_LEN: usize = 4;

/// The `otpauth` field: SHA-256 of `pin`, `salt_hex` (as sent) and `passphrase`, in upper-case hex, as
/// Apollo compares it.
pub fn otp_auth(pin: &str, salt_hex: &str, passphrase: &str) -> String {
    let digest = hash(&[pin.as_bytes(), salt_hex.as_bytes(), passphrase.as_bytes()]);
    digest.iter().map(|b| format!("{b:02X}")).collect()
}

/// Pair `identity` with the Apollo Host behind `client` (unpinned, plain HTTP) using a one-time `pin` and the
/// `passphrase` set with it on the Host. Otherwise as [`crate::pair`]: a failure, or dropping the future,
/// sends the pairing cancel request.
///
/// A wrong PIN or passphrase, or a one-time PIN that expired, ends in [`PairError::is_wrong_pin`].
pub async fn pair_otp(
    client: &HostClient,
    identity: &ClientIdentity,
    pin: &str,
    passphrase: &str,
    device_name: &str,
) -> Result<Paired, PairError> {
    pair_with(client, identity, pin, device_name, Some(passphrase)).await
}
