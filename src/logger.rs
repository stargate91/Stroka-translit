use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{mpsc, Mutex, OnceLock},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const MAX_LOG_BYTES: u64 = 1_048_576; // 1 MiB per log file
const MAX_ROTATED_FILES: usize = 3;
const LOG_FILE_NAME: &str = "stroka.log";
const ROTATION_RETRY_COOLDOWN: Duration = Duration::from_secs(30);

pub struct FileSink {
    dir: PathBuf,
    max_bytes: u64,
    max_backups: usize,
    file: Option<File>,
    current_bytes: u64,
    dir_ready: bool,
    next_rotation_retry: Option<Instant>,
}

impl FileSink {
    fn create(dir: PathBuf, max_bytes: u64, max_backups: usize) -> Self {
        Self {
            dir,
            max_bytes,
            max_backups,
            file: None,
            current_bytes: 0,
            dir_ready: false,
            next_rotation_retry: None,
        }
    }

    fn append_line_internal(&mut self, line: &str) -> std::io::Result<()> {
        if !self.dir_ready {
            fs::create_dir_all(&self.dir)?;
            self.dir_ready = true;
        }

        let active_path = self.dir.join(LOG_FILE_NAME);
        if self.file.is_none() {
            let file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&active_path)?;
            self.current_bytes = file.metadata().map_or(0, |meta| meta.len());
            self.file = Some(file);
        }

        let rotation_due = self.current_bytes >= self.max_bytes
            && self
                .next_rotation_retry
                .is_none_or(|retry_at| Instant::now() >= retry_at);

        if rotation_due {
            // Drop the active handle before renaming on Windows.
            self.file = None;
            if rotate_active_log(&self.dir, &active_path, self.max_backups) {
                self.next_rotation_retry = None;
            } else {
                self.next_rotation_retry = Some(Instant::now() + ROTATION_RETRY_COOLDOWN);
            }
            let file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&active_path)?;
            self.current_bytes = file.metadata().map_or(0, |meta| meta.len());
            self.file = Some(file);
        }

        let Some(file) = self.file.as_mut() else {
            return Ok(());
        };
        if let Err(err) = file
            .write_all(line.as_bytes())
            .and_then(|()| file.write_all(b"\n"))
        {
            self.file = None;
            self.dir_ready = false;
            return Err(err);
        }
        self.current_bytes = self
            .current_bytes
            .saturating_add(u64::try_from(line.len()).unwrap_or(u64::MAX))
            .saturating_add(1);
        Ok(())
    }

    pub fn flush_handle(&mut self) {
        if let Some(file) = self.file.as_mut() {
            if let Err(err) = file.flush() {
                eprintln!("Failed to flush Stroka log file: {err}");
            }
        }
    }
}

impl FileSink {
    #[must_use]
    pub fn new(dir: PathBuf, max_bytes: u64, max_backups: usize) -> Self {
        Self::create(dir, max_bytes, max_backups)
    }

    /// Appends a single log line to the active sink, rotating if `max_bytes` is reached.
    ///
    /// # Errors
    ///
    /// Returns an `std::io::Error` if directory creation, file opening, or writing fails.
    pub fn append_line(&mut self, line: &str) -> std::io::Result<()> {
        self.append_line_internal(line)
    }
}

enum LogMsg {
    Line(String),
    Flush(mpsc::SyncSender<()>),
}

static LOG_TX: OnceLock<Mutex<mpsc::Sender<LogMsg>>> = OnceLock::new();

#[derive(Clone, Copy)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    fn as_str(self) -> &'static str {
        match self {
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

/// Convert a UNIX epoch timestamp into an ISO-8601 UTC string (`YYYY-MM-DDTHH:MM:SS.mmmZ`).
fn format_utc_timestamp(now: SystemTime) -> String {
    let elapsed = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let total_secs = elapsed.as_secs();
    let millis = elapsed.subsec_millis();

    let secs_of_day = total_secs % 86_400;
    let days_since_epoch = total_secs / 86_400;

    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    // Howard Hinnant's civil-from-days algorithm in non-negative integer arithmetic.
    let z = days_since_epoch + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

fn rotated_path(dir: &Path, index: usize) -> PathBuf {
    dir.join(format!("stroka.{index}.log"))
}

fn rotate_active_log(dir: &Path, active_path: &Path, max_backups: usize) -> bool {
    if max_backups == 0 {
        if let Err(err) = fs::remove_file(active_path) {
            if err.kind() != std::io::ErrorKind::NotFound {
                eprintln!(
                    "Failed to remove oversized log {}: {err}",
                    active_path.display()
                );
                return false;
            }
        }
        return true;
    }

    let oldest = rotated_path(dir, max_backups);
    if let Err(err) = fs::remove_file(&oldest) {
        if err.kind() != std::io::ErrorKind::NotFound {
            eprintln!("Failed to remove oldest backup {}: {err}", oldest.display());
            return false;
        }
    }

    for idx in (1..max_backups).rev() {
        let src = rotated_path(dir, idx);
        let dst = rotated_path(dir, idx + 1);
        if src.exists() {
            if let Err(err) = fs::rename(&src, &dst) {
                eprintln!(
                    "Failed to shift rotated log {} -> {}: {err}",
                    src.display(),
                    dst.display()
                );
                return false;
            }
        }
    }

    let first_backup = rotated_path(dir, 1);
    if let Err(err) = fs::rename(active_path, &first_backup) {
        eprintln!(
            "Failed to rotate active log {} -> {}: {err}",
            active_path.display(),
            first_backup.display()
        );
        return false;
    }
    true
}

/// Initialize the rotating log file sink on a background writer thread so UI events never block on disk I/O.
pub fn init(log_dir: PathBuf) -> Option<PathBuf> {
    if let Err(err) = fs::create_dir_all(&log_dir) {
        eprintln!(
            "Failed to create log directory {}: {err}",
            log_dir.display()
        );
        return None;
    }

    let active_path = log_dir.join(LOG_FILE_NAME);
    if LOG_TX.get().is_none() {
        let (tx, rx) = mpsc::channel::<LogMsg>();
        let mut sink = FileSink::create(log_dir, MAX_LOG_BYTES, MAX_ROTATED_FILES);
        match thread::Builder::new()
            .name("stroka-log-writer".to_owned())
            .spawn(move || {
                for msg in rx {
                    match msg {
                        LogMsg::Line(line) => {
                            if let Err(err) = sink.append_line_internal(&line) {
                                eprintln!("Failed to write Stroka log file: {err}");
                            }
                        }
                        LogMsg::Flush(ack) => {
                            sink.flush_handle();
                            let _ = ack.send(());
                        }
                    }
                }
            }) {
            Ok(_) => {
                let _ = LOG_TX.set(Mutex::new(tx));
            }
            Err(err) => {
                eprintln!("Failed to spawn Stroka log writer thread: {err}");
                return None;
            }
        }
    }
    Some(active_path)
}

/// Flushes any queued background log lines before process exit.
pub fn flush() {
    if let Some(lock) = LOG_TX.get() {
        match lock.lock() {
            Ok(tx) => {
                let (ack_tx, ack_rx) = mpsc::sync_channel(1);
                if let Err(err) = tx.send(LogMsg::Flush(ack_tx)) {
                    eprintln!("Failed to queue Stroka log flush: {err}");
                } else if ack_rx.recv().is_err() {
                    eprintln!("Stroka log writer exited before flush completed");
                }
            }
            Err(_) => {
                eprintln!("Stroka log channel mutex poisoned during flush");
            }
        }
    }
}

/// Installs a panic hook that writes fatal panic details into `stroka.log` and flushes
/// before delegating to any previously registered hook (critical for `panic = "abort"` GUI builds).
pub fn install_panic_hook() {
    static PANIC_HOOK_ONCE: OnceLock<()> = OnceLock::new();
    PANIC_HOOK_ONCE.get_or_init(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let location = info.location().map_or_else(
                || "unknown location".to_owned(),
                |loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()),
            );
            let payload = info
                .payload()
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
                .unwrap_or("non-string panic payload");
            error(
                "panic",
                &format!("Unhandled panic at {location}: {payload}"),
            );
            flush();
            previous(info);
        }));
    });
}

/// Format and queue a log line to stderr (dev / warnings+) and the background rotating log writer.
pub fn write(level: Level, source: &str, message: &str) {
    let sanitized = message.replace(['\r', '\n'], " ");
    let ts = format_utc_timestamp(SystemTime::now());
    let line = format!("[{ts}] [{}] [{source}] {sanitized}", level.as_str());

    if cfg!(debug_assertions) || matches!(level, Level::Warn | Level::Error) {
        eprintln!("{line}");
    }

    if let Some(lock) = LOG_TX.get() {
        match lock.lock() {
            Ok(tx) => {
                if let Err(err) = tx.send(LogMsg::Line(line)) {
                    eprintln!("Failed to queue Stroka log line: {err}");
                }
            }
            Err(_) => {
                eprintln!("Stroka log channel mutex poisoned");
            }
        }
    }
}

pub fn debug(source: &str, message: &str) {
    write(Level::Debug, source, message);
}

pub fn info(source: &str, message: &str) {
    write(Level::Info, source, message);
}

pub fn warn(source: &str, message: &str) {
    write(Level::Warn, source, message);
}

pub fn error(source: &str, message: &str) {
    write(Level::Error, source, message);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn formats_unix_epoch_and_known_date_in_utc() {
        assert_eq!(format_utc_timestamp(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");

        let secs = 20_793_u64 * 86_400 + 30_615;
        let sample = UNIX_EPOCH + Duration::from_secs(secs) + Duration::from_millis(250);
        assert_eq!(format_utc_timestamp(sample), "2026-12-06T08:30:15.250Z");
    }

    #[test]
    fn rotates_log_files_preserving_bounded_backups() {
        let dir = std::env::temp_dir().join(format!(
            "stroka_native_log_rot_{}_{:?}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let mut sink = FileSink::new(dir.clone(), 24, 2);

        for idx in 0..5 {
            assert!(sink
                .append_line(&format!("line-{idx}-12345678901234567890"))
                .is_ok());
        }
        sink.flush_handle();

        assert!(dir.join(LOG_FILE_NAME).exists());
        assert!(rotated_path(&dir, 1).exists());
        assert!(rotated_path(&dir, 2).exists());
        assert!(!rotated_path(&dir, 3).exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
