//! A private log file with a bounded size. It keeps two older generations and
//! can be shared by several processes.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub(crate) struct RotatingLog {
    path: PathBuf,
    lock: File,
    max_bytes: u64,
}

impl RotatingLog {
    pub(crate) fn new(path: &Path, max_bytes: u64) -> io::Result<Self> {
        let lock = private_file(&path.with_extension("lock"))?;
        private_file(path)?;
        Ok(Self {
            path: path.to_path_buf(),
            lock,
            max_bytes,
        })
    }

    pub(crate) fn append(&mut self, mut bytes: &[u8]) -> io::Result<()> {
        // Several processes may write to one log. Serialize each append and
        // rotation between them, rather than rename an open log
        // out from under another writer and leave it growing without a bound.
        if unsafe { libc::flock(self.lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let result = (|| {
            while !bytes.is_empty() {
                let mut file = private_file(&self.path)?;
                let length = file.metadata()?.len();
                if length >= self.max_bytes {
                    drop(file);
                    let previous = self.path.with_extension("log.1");
                    let oldest = self.path.with_extension("log.2");
                    if previous.exists() {
                        fs::rename(&previous, &oldest)?;
                    }
                    fs::rename(&self.path, &previous)?;
                    continue;
                }
                let count = bytes.len().min((self.max_bytes - length) as usize);
                file.write_all(&bytes[..count])?;
                bytes = &bytes[count..];
            }
            Ok(())
        })();
        unsafe { libc::flock(self.lock.as_raw_fd(), libc::LOCK_UN) };
        result
    }
}

fn private_file(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)?;
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    Ok(file)
}
