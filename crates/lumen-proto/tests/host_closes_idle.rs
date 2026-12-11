//! A Host that closes each HTTP connection after its answer, without saying `Connection: close`.
//!
//! Apollo 0.4.6 does this. A client that keeps the connection in its idle pool sends the next request (the
//! first pairing step) down a socket the Host has already closed, and that request fails at once with
//! "connection closed before message completed". The Client must open a fresh connection for each request.
//!
//! The mock Host here is a bare TCP server. So that the test does not depend on how fast the Client notices
//! the close, the mock closes a connection only once the Client has sent another request on it: the worst
//! timing, the one Apollo's close runs into.

use std::sync::{Arc, Mutex};

use lumen_crypto::ClientIdentity;
use lumen_proto::{HostClient, PairError, UniqueId, pair};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const SERVERINFO: &str = r#"<?xml version="1.0" encoding="utf-8"?><root status_code="200"><hostname>mock</hostname><appversion>7.1.431.-1</appversion><GfeVersion>3.23.0.74</GfeVersion><uniqueid>0123456789ABCDEF</uniqueid><PairStatus>0</PairStatus><state>SUNSHINE_SERVER_FREE</state></root>"#;

/// The answer to every `/pair` request: a valid reply that turns the pairing down.
const PAIR_REFUSED: &str = r#"<?xml version="1.0" encoding="utf-8"?><root status_code="200"><paired>0</paired></root>"#;

/// Read one request head; `None` when the Client closed the connection first.
async fn read_head(sock: &mut TcpStream) -> Option<String> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 1024];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = sock.read(&mut chunk).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// Answer one request per connection, with no `Connection: close` header, then close the connection.
async fn serve(listener: TcpListener, log: Arc<Mutex<Vec<String>>>) {
    loop {
        let Ok((mut sock, _)) = listener.accept().await else { return };
        let log = log.clone();
        tokio::spawn(async move {
            let Some(head) = read_head(&mut sock).await else { return };
            let path = head.split_whitespace().nth(1).unwrap_or_default().to_string();
            let body = if path.starts_with("/serverinfo") { SERVERINFO } else { PAIR_REFUSED };
            log.lock().unwrap().push(path.split('?').next().unwrap_or_default().to_string());
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            if sock.write_all(reply.as_bytes()).await.is_err() {
                return;
            }
            // A Client that reuses this connection sends its next request here; it gets no answer.
            if read_head(&mut sock).await.is_some() {
                log.lock().unwrap().push("reused".to_string());
            }
            // Dropping the socket closes it.
        });
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pairing_step_after_serverinfo_gets_a_fresh_connection() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let log = Arc::new(Mutex::new(Vec::new()));
    tokio::spawn(serve(listener, log.clone()));

    let client = HostClient::new("127.0.0.1", port, UniqueId::random()).unwrap();
    let identity = ClientIdentity::generate().unwrap();

    // serverinfo, then the first pairing step on the same HostClient: the mock answers it, turning the
    // pairing down, so pairing must end with the Host's answer and not with a broken connection.
    let result = pair(&client, &identity, "1234", "lumen test").await;
    let log = log.lock().unwrap().clone();
    assert!(matches!(result, Err(PairError::Rejected(_))), "pairing ended with {result:?}; mock saw {log:?}");
    assert_eq!(log.first().map(String::as_str), Some("/serverinfo"), "mock saw {log:?}");
    assert!(log.iter().any(|p| p == "/pair"), "mock saw {log:?}");
    assert!(!log.iter().any(|p| p == "reused"), "a closed connection was reused: {log:?}");
}
