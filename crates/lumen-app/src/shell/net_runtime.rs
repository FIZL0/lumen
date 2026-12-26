//! The tokio runtime behind the window: pairing, looking for Hosts, and the Streams.
//!
//! Dropping a plain [`Runtime`] waits, with no limit, until every running task yields. One that never does (under
//! Wine, a Stream's receive tasks spin once the Host's port is closed) kept lumen running after its window was
//! gone (B89). So this one waits for [`QUIT_LIMIT`] at most.

use std::io;
use std::ops::Deref;
use std::time::Duration;

use tokio::runtime::{Builder, Runtime};

/// How long quitting waits for the network tasks to end. They end within milliseconds unless one is stuck.
pub const QUIT_LIMIT: Duration = Duration::from_secs(2);

/// The shell's tokio runtime. Dropping it (quitting) returns within [`QUIT_LIMIT`]; a task still running then is
/// left to end with the process.
#[derive(Debug)]
pub struct NetRuntime(
    /// `None` only while dropping.
    Option<Runtime>,
);

impl NetRuntime {
    pub fn new() -> io::Result<NetRuntime> {
        let runtime = Builder::new_multi_thread()
            .enable_all()
            .thread_name("lumen-net")
            .build()?;
        Ok(NetRuntime(Some(runtime)))
    }
}

impl Deref for NetRuntime {
    type Target = Runtime;

    fn deref(&self) -> &Runtime {
        self.0.as_ref().expect("the runtime is there until the drop")
    }
}

impl Drop for NetRuntime {
    fn drop(&mut self) {
        if let Some(runtime) = self.0.take() {
            runtime.shutdown_timeout(QUIT_LIMIT);
        }
    }
}
