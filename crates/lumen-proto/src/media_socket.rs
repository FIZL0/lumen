//! What a socket error means on the video and audio sockets.
//!
//! They are UDP sockets connected to the Host's port, so they report what became of earlier datagrams: a closed port
//! gives `ConnectionRefused` on a later call (`ConnectionReset` on Windows), and a link that is down refuses a send.
//! Either way a datagram is lost and the socket still works, so the Stream goes on: [`crate::link_watch`] says when
//! the Host has been gone too long.

use std::io::{self, ErrorKind};

/// The bytes sent or received, `None` when the network or the Host's port refused the datagram, or the error of a
/// socket that itself failed (as when iOS closed it).
pub fn unless_refused(result: io::Result<usize>) -> io::Result<Option<usize>> {
    match result {
        Ok(n) => Ok(Some(n)),
        Err(e) if is_refusal(&e) => {
            tracing::debug!(error = %e, "the network refused a video or audio datagram");
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

/// "Host is down", which macOS and iOS give for a Host on the local network that no longer answers, and which has no
/// [`ErrorKind`]: its number on macOS and iOS, on Linux and Android, and on Windows. None of the three means a failed
/// socket on another of these systems.
const HOST_DOWN: [i32; 3] = [64, 112, 10064];

fn is_refusal(e: &io::Error) -> bool {
    use ErrorKind::*;
    matches!(
        e.kind(),
        ConnectionRefused | ConnectionReset | NetworkUnreachable | HostUnreachable | NetworkDown | AddrNotAvailable
    ) || e.raw_os_error().is_some_and(|code| HOST_DOWN.contains(&code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_datagram_is_lost_and_the_socket_goes_on() {
        for kind in [
            ErrorKind::ConnectionRefused,
            ErrorKind::ConnectionReset,
            ErrorKind::NetworkUnreachable,
            ErrorKind::HostUnreachable,
            ErrorKind::NetworkDown,
            ErrorKind::AddrNotAvailable,
        ] {
            assert_eq!(unless_refused(Err(kind.into())).unwrap(), None, "{kind:?}");
        }
        for code in HOST_DOWN {
            assert_eq!(unless_refused(Err(io::Error::from_raw_os_error(code))).unwrap(), None, "{code}");
        }
        assert_eq!(unless_refused(Ok(20)).unwrap(), Some(20));
    }

    #[test]
    fn a_failed_socket_is_an_error() {
        assert_eq!(unless_refused(Err(ErrorKind::NotConnected.into())).unwrap_err().kind(), ErrorKind::NotConnected);
    }
}
