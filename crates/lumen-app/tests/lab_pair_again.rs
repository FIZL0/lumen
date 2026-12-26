//! B105: a pairing given up and started again at once. The Fake Host's first request, still asleep between two looks
//! for the PIN, must not take the second pairing's wait for its own, and with it the PIN typed for the second.
#![cfg(not(any(target_os = "ios", target_os = "android")))]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

use lumen_app::lab::HostKind;
use lumen_app::lab::host::{FakeHost, FakeHostSpec};
use lumen_crypto::ClientIdentity;

/// Waits (at most 10 s) until `f` holds, looking all the time: the second request has to start before the first one's
/// next look, at most 20 ms away.
fn wait_until(what: &str, f: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !f() {
        assert!(Instant::now() < deadline, "timed out waiting until {what}");
        std::thread::yield_now();
    }
}

fn send(connection: &mut TcpStream, step: &str) {
    let request = format!("GET /pair?uniqueid=0123456789ABCDEF&{step} HTTP/1.1\r\nHost: lab\r\n\r\n");
    connection.write_all(request.as_bytes()).unwrap();
}

fn reply(mut connection: TcpStream) -> String {
    let mut text = String::new();
    connection.read_to_string(&mut text).unwrap();
    text
}

#[test]
fn a_pairing_started_right_after_one_given_up_gets_its_pin() {
    let spec = FakeHostSpec {
        name: "studio-pc".into(),
        unique_id: "B105".into(),
        kind: HostKind::Sunshine,
        slow: false,
    };
    let fake = FakeHost::start(spec, Arc::new(ClientIdentity::generate().unwrap()), 0, Vec::new()).unwrap();
    // Connected before the first request, so that the Fake Host's wait for new connections is not in between.
    let connect = || {
        let connection = TcpStream::connect(fake.address()).unwrap();
        connection.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        connection
    };
    let first_step = format!("phrase=getservercert&salt={}&clientcert=00", "00".repeat(16));
    // Whether the second starts in time, and which of the two looks first, is chance, so several rounds.
    for round in 0..10 {
        let [mut given_up, mut cancel, mut again] = [connect(), connect(), connect()];
        // Past the Fake Host's 20 ms between looks for new connections.
        std::thread::sleep(Duration::from_millis(60));
        send(&mut given_up, &first_step);
        wait_until("the Host waits for the PIN", || fake.waiting_for_pin());
        send(&mut cancel, "clientpairingsecret=00");
        wait_until("the cancelled pairing stops waiting", || !fake.waiting_for_pin());
        send(&mut again, &first_step);
        wait_until("the Host waits for the PIN again", || fake.waiting_for_pin());
        fake.type_pin("1234");

        let again = reply(again);
        assert!(again.contains("<paired>1</paired>"), "round {round}, the second pairing: {again}");
        let given_up = reply(given_up);
        assert!(given_up.contains("Pairing cancelled"), "round {round}, the one given up: {given_up}");
    }
}
