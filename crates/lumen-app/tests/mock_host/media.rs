//! The mock Host's video and audio ports: they take the Client's pings and send nothing.

use std::net::{SocketAddr, UdpSocket};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// One media port, which a test can close and open again.
pub struct MediaPort {
    addr: SocketAddr,
    socket: Mutex<Option<UdpSocket>>,
}

// Not every test that starts a mock Host closes its ports.
#[allow(dead_code)]
impl MediaPort {
    pub fn open() -> MediaPort {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        MediaPort {
            addr: socket.local_addr().unwrap(),
            socket: Mutex::new(Some(socket)),
        }
    }

    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    pub fn close(&self) {
        *self.socket.lock().unwrap() = None;
    }

    /// Opens the same port again. Another test may have taken it meanwhile, and lets it go soon.
    pub async fn open_again(&self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        let socket = loop {
            match UdpSocket::bind(self.addr) {
                Ok(socket) => break socket,
                Err(e) if Instant::now() > deadline => {
                    panic!("could not open {} again: {e}", self.addr)
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
            }
        };
        socket.set_nonblocking(true).unwrap();
        *self.socket.lock().unwrap() = Some(socket);
    }

    /// Whether a ping arrives (or waits unread) on the open port within `wait`.
    pub async fn pinged_within(&self, wait: Duration) -> bool {
        let deadline = Instant::now() + wait;
        while Instant::now() < deadline {
            let got = self.socket.lock().unwrap().as_ref().map(|s| s.recv(&mut [0; 64]));
            if matches!(got, Some(Ok(_))) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        false
    }
}
