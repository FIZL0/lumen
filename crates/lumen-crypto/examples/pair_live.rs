//! Live check: pair lumen-crypto's `ClientPairing` with a real Host over plain HTTP (steps 1-4).
//!
//! Not a test: a person (or an agent) runs it against lumen's virtual test host only (docs/test-host.md),
//! never a person's own Host.
//!
//! ```text
//! scripts/test-host/up.sh
//! cargo run -p lumen-crypto --example pair_live -- 127.0.0.1:57989 <identity-dir> <PIN> &
//! scripts/test-host/pin.sh <PIN> lumen-live-check
//! ```
//!
//! The identity (client certificate and key) is created in `<identity-dir>` if missing: keep it out of
//! the repo. Step 5 (the HTTPS `pairchallenge`) is left to lumen-proto; check the result with an HTTPS
//! `serverinfo` call that presents the stored certificate (`PairStatus` 1).
//!
//! The PIN, keys and certificates are never printed.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::ExitCode;

use lumen_crypto::{ClientIdentity, ClientPairing};

const DEVICE: &str = "lumen-live-check";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Result<Vec<u8>, String> {
    if !s.len().is_multiple_of(2) {
        return Err("odd hex length".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

/// The text of `<tag>...</tag>` in the reply, if any.
fn field<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&format!("</{tag}>"))? + start;
    Some(&xml[start..end])
}

/// One plain-HTTP GET; returns the body. No timeout on purpose: step 1 waits for the PIN.
fn get(addr: &str, path_and_query: &str) -> Result<String, String> {
    let mut s = TcpStream::connect(addr).map_err(|e| format!("connect {addr}: {e}"))?;
    write!(s, "GET {path_and_query} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n").map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&raw).into_owned();
    let body = text.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
    Ok(body.to_string())
}

fn run(addr: &str, dir: &Path, pin: &str) -> Result<(), String> {
    let identity = ClientIdentity::load_or_generate(dir).map_err(|e| e.to_string())?;
    let mut pairing = ClientPairing::new(&identity, pin).map_err(|e| e.to_string())?;
    let mut rnd = [0u8; 8];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut rnd)).map_err(|e| e.to_string())?;
    let common = format!("uniqueid={}&uuid={}{}&devicename={DEVICE}&updateState=1", hex(&rnd), hex(&rnd), hex(&rnd));

    let step = |name: &str, query: String| -> Result<String, String> {
        let body = get(addr, &format!("/pair?{common}&{query}"))?;
        let paired = field(&body, "paired").unwrap_or("?");
        let status = body.split("status_code=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("?");
        println!("{name}: status_code={status} paired={paired}");
        if paired != "1" {
            return Err(format!("{name} failed: {}", body.trim()));
        }
        Ok(body)
    };

    println!("step 1: waiting for the PIN on the Host ...");
    let body = step(
        "step 1 getservercert",
        format!("phrase=getservercert&salt={}&clientcert={}", hex(&pairing.salt()), hex(identity.cert_pem().as_bytes())),
    )?;
    let cert = unhex(field(&body, "plaincert").unwrap_or(""))?;
    pairing.set_host_cert(&cert).map_err(|e| e.to_string())?;

    let body = step("step 2 clientchallenge", format!("clientchallenge={}", hex(&pairing.client_challenge())))?;
    let resp = unhex(field(&body, "challengeresponse").ok_or("no challengeresponse")?)?;
    let server_resp = pairing.answer_challenge_response(&resp).map_err(|e| e.to_string())?;

    let body = step("step 3 serverchallengeresp", format!("serverchallengeresp={}", hex(&server_resp)))?;
    let secret = unhex(field(&body, "pairingsecret").ok_or("no pairingsecret")?)?;
    let client_secret = pairing.client_pairing_secret(&secret).map_err(|e| e.to_string())?;
    println!("client side: Host signature and hash verified");

    step("step 4 clientpairingsecret", format!("clientpairingsecret={}", hex(&client_secret)))?;
    println!("paired: the Host accepted the client's secret and signature");
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let [_, addr, dir, pin] = args.as_slice() else {
        eprintln!("usage: pair_live <host:http-port> <identity-dir> <PIN>");
        return ExitCode::from(2);
    };
    match run(addr, Path::new(dir), pin) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
