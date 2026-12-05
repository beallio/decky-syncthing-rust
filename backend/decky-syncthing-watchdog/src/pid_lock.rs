use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::path::Path;
use std::process;

const WATCHDOG_BIN_MARKER: &str = "decky-syncthing-watchdog";

/// Holds an exclusive advisory file lock (`flock`) on the PID file for the
/// lifetime of the watchdog process, preventing duplicate instances atomically
/// without startup sleeps.
pub struct PidLock {
    _file: File,
}

impl PidLock {
    pub fn acquire(pid_file_path: &Path) -> io::Result<Option<Self>> {
        Self::acquire_with_legacy_check(pid_file_path, is_legacy_watchdog_running)
    }

    pub fn acquire_with_legacy_check<F>(
        pid_file_path: &Path,
        legacy_running: F,
    ) -> io::Result<Option<Self>>
    where
        F: FnOnce(u32) -> bool,
    {
        if let Some(parent) = pid_file_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }

        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(pid_file_path)?;

        // SAFETY: `file` owns a valid open file descriptor for the duration of this call.
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc != 0 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::WouldBlock {
                return Ok(None);
            }
            return Err(err);
        }

        // Backward-compatibility guard for hot upgrades from pre-flock watchdog
        // versions: if an older detached watchdog is still running and does not
        // hold flock, defer without modifying watchdog.pid.
        let mut existing = String::new();
        file.seek(SeekFrom::Start(0))?;
        file.read_to_string(&mut existing)?;
        if let Ok(old_pid) = existing.trim().parse::<u32>()
            && old_pid != 0
            && old_pid != process::id()
            && legacy_running(old_pid)
        {
            return Ok(None);
        }

        file.set_len(0)?;
        file.seek(SeekFrom::Start(0))?;
        write!(file, "{}", process::id())?;
        file.flush()?;

        Ok(Some(Self { _file: file }))
    }
}

fn is_legacy_watchdog_running(pid: u32) -> bool {
    fs::read_link(format!("/proc/{pid}/exe"))
        .map(|target| target.to_string_lossy().contains(WATCHDOG_BIN_MARKER))
        .unwrap_or(false)
}
