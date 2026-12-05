use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use log::{LevelFilter, Log, Metadata, Record};

const LOGFILE_WATCHDOG: &str = "watchdog.log";
const LOGFILE_PREFIX: &str = "watchdog";
const SIZE_LIMIT_BYTES: u64 = 512 * 1024;
const WINDOW_SIZE: usize = 3;

pub struct RollingFileWriter {
    dir: PathBuf,
    active_name: String,
    roll_prefix: String,
    size_limit: u64,
    window_size: usize,
    file: File,
    current_size: u64,
}

impl RollingFileWriter {
    pub fn new(
        dir: &Path,
        active_name: &str,
        roll_prefix: &str,
        size_limit: u64,
        window_size: usize,
    ) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let active_path = dir.join(active_name);
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&active_path)?;
        let current_size = file.metadata().map(|m| m.len()).unwrap_or(0);
        Ok(Self {
            dir: dir.to_path_buf(),
            active_name: active_name.to_owned(),
            roll_prefix: roll_prefix.to_owned(),
            size_limit,
            window_size,
            file,
            current_size,
        })
    }

    pub fn write_line(&mut self, line: &str) -> io::Result<()> {
        let bytes = line.as_bytes();
        if self.current_size > 0 && self.current_size + bytes.len() as u64 > self.size_limit {
            self.rotate()?;
        }
        self.file.write_all(bytes)?;
        self.file.flush()?;
        self.current_size += bytes.len() as u64;
        Ok(())
    }

    fn rotate(&mut self) -> io::Result<()> {
        self.file.flush()?;
        let active_path = self.dir.join(&self.active_name);

        if self.window_size > 0 {
            let oldest =
                self.dir
                    .join(format!("{}.{}.log", self.roll_prefix, self.window_size - 1));
            if oldest.exists() {
                fs::remove_file(&oldest)?;
            }
            for idx in (1..self.window_size).rev() {
                let src = self
                    .dir
                    .join(format!("{}.{}.log", self.roll_prefix, idx - 1));
                let dst = self.dir.join(format!("{}.{}.log", self.roll_prefix, idx));
                if src.exists() {
                    fs::rename(&src, &dst)?;
                }
            }
            let first_archive = self.dir.join(format!("{}.0.log", self.roll_prefix));
            // Only open a new active file once the active log has actually been moved;
            // if rename fails, preserve the existing open file without truncating it.
            fs::rename(&active_path, &first_archive)?;
        } else {
            fs::remove_file(&active_path)?;
        }

        self.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&active_path)?;
        self.current_size = 0;
        Ok(())
    }
}

struct RollingFileLogger {
    writer: Mutex<RollingFileWriter>,
    level: LevelFilter,
}

impl Log for RollingFileLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= self.level
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "{} {}::{}\n",
            local_timestamp(),
            record.level(),
            record.args()
        );
        match self.writer.lock() {
            Ok(mut guard) => {
                if let Err(err) = guard.write_line(&line) {
                    eprintln!("watchdog log write failed: {err}");
                }
            }
            Err(_) => {
                eprintln!("watchdog log mutex poisoned");
            }
        }
    }

    fn flush(&self) {
        if let Ok(mut guard) = self.writer.lock()
            && let Err(err) = guard.file.flush()
        {
            eprintln!("watchdog log flush failed: {err}");
        }
    }
}

pub fn init_logging(dir: &Path) {
    let level = if cfg!(debug_assertions) {
        LevelFilter::Debug
    } else {
        LevelFilter::Info
    };
    let writer = RollingFileWriter::new(
        dir,
        LOGFILE_WATCHDOG,
        LOGFILE_PREFIX,
        SIZE_LIMIT_BYTES,
        WINDOW_SIZE,
    )
    .expect("failed to initialize watchdog log file");

    let logger = RollingFileLogger {
        writer: Mutex::new(writer),
        level,
    };
    log::set_boxed_logger(Box::new(logger)).expect("failed to install watchdog logger");
    log::set_max_level(level);
}

#[allow(deprecated)]
fn local_timestamp() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs() as libc::time_t;
    let millis = now.subsec_millis();
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: `secs` and `tm` are valid stack pointers for `localtime_r`.
    let res = unsafe { libc::localtime_r(&secs, &mut tm) };
    if res.is_null() {
        return format!("{secs}.{millis:03}");
    }
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec,
        millis
    )
}
