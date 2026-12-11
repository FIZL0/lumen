//! Live check: pair with a real Host through lumen-proto, then call it over pinned HTTPS.
//!
//! Not a test: run it against lumen's virtual test host only (docs/test-host.md), never a person's own Host.
//!
//! ```text
//! scripts/test-host/up.sh
//! cargo run -p lumen-proto --example pair_live -- 127.0.0.1 57989 <identity-dir> <PIN> [<wrong-PIN>] &
//! scripts/test-host/pin.sh <PIN> lumen-live-check   # only when a wrong PIN is given: answers the wrong-PIN try
//! scripts/test-host/pin.sh <PIN> lumen-live-check
//! ```
//!
//! The Host always gets the right `<PIN>`, never `<wrong-PIN>`: the example sends `<wrong-PIN>` on its first
//! try, and the try only fails when the Host's PIN differs from it. Entering `<wrong-PIN>` on the Host makes
//! the two match, the wrong-PIN pairing succeeds and the example exits 1. The first `pin.sh` then prints
//! `{"status":false}` and exits 1: that is the expected rejection.
//!
//! With a wrong PIN, the first pairing must fail with a wrong-PIN error and send the pairing cancel request;
//! the second, with the same `uniqueid`, must then succeed (no 409 from a stale session). The identity is kept
//! in `<identity-dir>`, outside the repo. No PIN, key or certificate is printed.

use std::path::Path;
use std::process::ExitCode;

use lumen_crypto::ClientIdentity;
use lumen_proto::{HostClient, UniqueId, pair};

const DEVICE: &str = "lumen-live-check";

async fn run(args: &[String]) -> Result<(), String> {
    let [host, port, dir, pin, rest @ ..] = args else {
        return Err("usage: pair_live <host> <http-port> <identity-dir> <PIN> [<wrong-PIN>]".into());
    };
    let port: u16 = port.parse().map_err(|_| "bad port")?;
    let identity = ClientIdentity::load_or_generate(Path::new(dir)).map_err(|e| e.to_string())?;
    let client = HostClient::new(host, port, UniqueId::random()).map_err(|e| e.to_string())?;

    let info = client.server_info_http().await.map_err(|e| e.to_string())?;
    println!("serverinfo (HTTP): {} {:?} {:?} https_port={:?}", info.hostname, info.kind(), info.app_version, info.https_port);

    if let Some(wrong) = rest.first() {
        println!("pairing with the wrong PIN ...");
        match pair(&client, &identity, wrong, DEVICE).await {
            Err(e) if e.is_wrong_pin() => println!("wrong PIN detected, pairing cancel request sent"),
            Err(e) => return Err(format!("expected a wrong-PIN error, got: {e}")),
            Ok(_) => return Err("pairing with the wrong PIN succeeded".into()),
        }
    }

    println!("pairing ...");
    let paired = pair(&client, &identity, pin, DEVICE).await.map_err(|e| e.to_string())?;
    println!("paired; Host certificate pinned ({} bytes)", paired.host_cert_der.len());

    let info = paired.client.server_info().await.map_err(|e| e.to_string())?;
    println!("serverinfo (HTTPS): paired={} state={} codecs={:#x}", info.paired, info.state, info.codec_mode_support);
    let apps = paired.client.app_list().await.map_err(|e| e.to_string())?;
    println!("applist: {:?}", apps.iter().map(|a| (a.id, a.title.as_str())).collect::<Vec<_>>());
    if !info.paired {
        return Err("HTTPS serverinfo does not show PairStatus 1".into());
    }
    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    #[allow(deprecated)] // ring lacks post-quantum key exchange; the pinned Host TLS does not need it
    let _ = rustls::crypto::ring::default_provider().install_default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
