//! Writing a file only its owner can read, for the Client's private key.
//!
//! Platform code, kept in this one module: on Unix (Linux, macOS, iOS, Android) the file is created with
//! mode 0600. Windows has no mode bits; files in the user's profile folder are already private to that user.

use std::io::Write;
use std::path::Path;

/// Create or replace `path` with `data`, readable and writable by the owner only where the platform allows.
pub fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    // An existing file keeps its old mode with `open`, so set it again.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(data)?;
    file.sync_all()
}
