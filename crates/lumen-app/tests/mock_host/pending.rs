//! Encrypted RTSP as Sunshine's rtsp.cpp does it: one pending session at a time, with the key of the `/launch` or
//! `/resume` that made it. While it is pending a later one is ignored, and messages sealed with another key are
//! refused.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use lumen_crypto::AesKey;
use lumen_proto::rtsp::{Origin, open_rtsp, seal_rtsp};

/// The length and sequence number (8 bytes) and the tag (16) before a sealed message.
const SEALED_HEADER_LEN: usize = 24;

struct Session {
    key: AesKey,
    until: Instant,
    replies: u32,
}

/// The pending session of a Host that keeps one for `hold`, as Sunshine does for its ping timeout.
pub struct PendingSession {
    hold: Duration,
    session: Option<Session>,
    /// The Host lets go of its session right after it ignored the next request.
    pub lets_go_at_next: bool,
}

impl PendingSession {
    pub fn new(hold: Duration) -> Self {
        PendingSession { hold, session: None, lets_go_at_next: false }
    }

    /// The Host took a `/launch` or `/resume` with this query.
    pub fn raise(&mut self, target: &str) {
        if self.current().is_some() {
            if std::mem::take(&mut self.lets_go_at_next) {
                self.session = None;
            }
            return;
        }
        let hex = target.split(['?', '&']).find_map(|p| p.strip_prefix("rikey=")).unwrap();
        let key = u128::from_str_radix(hex, 16).unwrap().to_be_bytes();
        let until = Instant::now() + self.hold;
        self.session = Some(Session { key: AesKey::from_bytes(key), until, replies: 0 });
    }

    /// The Stream runs: its session is not pending any more.
    pub fn clear(&mut self) {
        self.session = None;
    }

    /// The key of the pending session, if there is one.
    pub fn key(&mut self) -> Option<AesKey> {
        self.current().map(|s| s.key.clone())
    }

    /// Sends `reply`, sealed with the pending session's key.
    pub fn send(&mut self, stream: &mut TcpStream, reply: &[u8]) {
        if let Some(session) = &mut self.session {
            session.replies += 1;
            let sealed = seal_rtsp(&session.key, session.replies, Origin::Host, reply);
            let _ = stream.write_all(&sealed);
        }
    }

    fn current(&mut self) -> Option<&mut Session> {
        self.session.take_if(|s| Instant::now() >= s.until);
        self.session.as_mut()
    }
}

/// Reads one sealed message and its sequence number; `None` when it was sealed with another key.
pub fn read_sealed(stream: &mut TcpStream, key: &AesKey) -> Option<(u32, Vec<u8>)> {
    let mut frame = vec![0; SEALED_HEADER_LEN];
    stream.read_exact(&mut frame).ok()?;
    let length = u32::from_be_bytes(frame[..4].try_into().unwrap()) & 0x7fff_ffff;
    frame.resize(SEALED_HEADER_LEN + length as usize, 0);
    stream.read_exact(&mut frame[SEALED_HEADER_LEN..]).ok()?;
    open_rtsp(key, Origin::Client, &frame).ok()
}
