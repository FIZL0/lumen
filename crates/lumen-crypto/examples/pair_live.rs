//! Live check, run by hand or by a script, never by the test gate: pair lumen's client identity with a real
//! Sunshine or Apollo Host using lumen-crypto's pairing steps 1-4 over plain HTTP.
//!
//! Usage: `cargo run -p lumen-crypto --example pair_live -- <host:http-port> <pin> <devicename> <identity-dir>`
//!
//! Step 1 blocks until the PIN is entered on the Host (its Web UI, or `scripts/test-host/pin.sh` for the
//! virtual test host). The identity is saved in `<identity-dir>` so a later HTTPS request can present it.
//! Step 5 (the HTTPS `pairchallenge`) needs a TLS client and is lumen-proto's job; check the result instead
//! with an HTTPS `/serverinfo` request using the saved certificate (`PairStatus` 1).
//!
//! Prints only step names and the outcome: never the PIN, keys or certificates.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::ExitCode;

use lumen_crypto::identity::ClientIdentity;
use lumen_crypto::pairing::ClientPairing;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Result<Vec<u8>, String> {
    if s.len() % 2 != 0 {
        return Err("odd-length hex".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn random_hex(n: usize) -> String {
    let mut buf = vec![0u8; n];
    rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut buf);
    hex(&buf)
}

/// Percent-encode everything but unreserved URL characters.
fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// One plain-HTTP GET; returns the body.
fn get(addr: &str, path_and_query: &str) -> Result<String, String> {
    let mut stream = TcpStream::connect(addr).map_err(|e| format!("connect {addr}: {e}"))?;
    let req = format!("GET {path_and_query} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut resp = Vec::new();
    stream.read_to_end(&mut resp).map_err(|e| e.to_string())?;
    let resp = String::from_utf8_lossy(&resp).into_owned();
    let (head, body) = resp.split_once("\r\n\r\n").ok_or("no HTTP header end")?;
    let status = head.lines().next().unwrap_or_default();
    if !status.contains(" 200") {
        return Err(format!("HTTP status: {status}"));
    }
    // Sunshine answers with Content-Length; a chunked body would need decoding, which it does not use here.
    Ok(body.to_string())
}

/// The text of `<tag>...</tag>` in the reply, if present.
fn xml_field<'a>(body: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let start = body.find(&open)? + open.len();
    let end = body[start..].find(&format!("</{tag}>"))? + start;
    Some(&body[start..end])
}

fn check_paired(step: &str, body: &str) -> Result<(), String> {
    match xml_field(body, "paired") {
        Some("1") => Ok(()),
        other => {
            let status = body.split("status_code=\"").nth(1).and_then(|s| s.split('"').next());
            Err(format!("{step}: paired={other:?}, status_code={status:?}"))
        }
    }
}

fn run(addr: &str, pin: &str, devicename: &str, dir: &Path) -> Result<(), String> {
    let identity = ClientIdentity::load_or_generate(dir).map_err(|e| e.to_string())?;
    let mut pairing = ClientPairing::new(&identity, pin).map_err(|e| e.to_string())?;
    let uniqueid = &random_hex(8);
    let devicename = &url_encode(devicename);
    let common = |rest: &str| {
        format!(
            "/pair?uniqueid={uniqueid}&uuid={}&devicename={devicename}&updateState=1&{rest}",
            random_hex(16)
        )
    };

    println!("step 1: getservercert (waits for the PIN on the Host)");
    let body = get(
        addr,
        &common(&format!(
            "phrase=getservercert&salt={}&clientcert={}",
            hex(&pairing.salt()),
            hex(identity.cert_pem().as_bytes())
        )),
    )?;
    check_paired("step 1", &body)?;
    // An empty plaincert means another pairing is already running; set_host_cert reports that.
    let plaincert = unhex(xml_field(&body, "plaincert").ok_or("step 1: no plaincert in the reply")?)?;
    pairing.set_host_cert(&plaincert).map_err(|e| format!("step 1: {e}"))?;

    println!("step 2: clientchallenge");
    let body = get(addr, &common(&format!("clientchallenge={}", hex(&pairing.client_challenge()))))?;
    check_paired("step 2", &body)?;
    let response = unhex(xml_field(&body, "challengeresponse").ok_or("step 2: no challengeresponse")?)?;
    let server_challenge_resp = pairing.answer_challenge_response(&response).map_err(|e| format!("step 2: {e}"))?;

    println!("step 3: serverchallengeresp");
    let body = get(addr, &common(&format!("serverchallengeresp={}", hex(&server_challenge_resp))))?;
    check_paired("step 3", &body)?;
    let secret = unhex(xml_field(&body, "pairingsecret").ok_or("step 3: no pairingsecret")?)?;
    let client_secret = pairing
        .client_pairing_secret(&secret)
        .map_err(|e| format!("step 3 (Host signature and PIN check): {e}"))?;

    println!("step 4: clientpairingsecret");
    let body = get(addr, &common(&format!("clientpairingsecret={}", hex(&client_secret))))?;
    check_paired("step 4", &body)?;

    println!("paired: the Host accepted lumen's pairing (steps 1-4)");
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [addr, pin, devicename, dir] = args.as_slice() else {
        eprintln!("usage: pair_live <host:http-port> <pin> <devicename> <identity-dir>");
        return ExitCode::from(2);
    };
    match run(addr, pin, devicename, Path::new(dir)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("pairing failed: {e}");
            ExitCode::FAILURE
        }
    }
}
