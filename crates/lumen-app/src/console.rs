//! The terminal lumen was started from, on Windows.
//!
//! A release `lumen.exe` is a windowed program (`windows_subsystem` in `main.rs`), so Windows opens no console window
//! beside the app. Such a program is also not connected to the terminal it is started from, so `lumen --help` and
//! `lumen live-check` would print nothing there. [`attach_parent`] connects it. Everywhere else it does nothing.

/// Connect stdout and stderr to the terminal lumen was started from, if there is one. Output already sent to a file
/// or a pipe stays there. Call it first in `main`, before anything prints.
pub fn attach_parent() {
    #[cfg(windows)]
    platform::attach_parent();
}

#[cfg(windows)]
mod platform {
    use std::os::windows::io::IntoRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{FILE_TYPE_UNKNOWN, GetFileType};
    use windows_sys::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE,
        SetStdHandle,
    };

    pub fn attach_parent() {
        // Read before attaching, which may replace them.
        let before = [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE].map(|which| {
            // SAFETY: both calls take any value; an absent or stale handle reads as FILE_TYPE_UNKNOWN.
            let handle = unsafe { GetStdHandle(which) };
            let open = unsafe { GetFileType(handle) } != FILE_TYPE_UNKNOWN;
            (which, open.then_some(handle))
        });
        // SAFETY: no pointers. It fails when lumen was not started from a terminal, or already has its console (a
        // debug build): nothing to do then.
        if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } == 0 {
            return;
        }
        for (which, handle) in before {
            let handle = handle.or_else(|| {
                let console = std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open("CONOUT$");
                // Kept open for as long as lumen runs.
                console.ok().map(|c| c.into_raw_handle() as _)
            });
            if let Some(handle) = handle {
                // SAFETY: an open handle that nothing closes. std looks the handle up at each write.
                unsafe { SetStdHandle(which, handle) };
            }
        }
    }
}
