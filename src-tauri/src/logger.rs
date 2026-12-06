use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_LOG_BYTES: u64 = 1_048_576; // 1 MiB per log file
const MAX_ROTATED_FILES: usize = 3;
const LOG_FILE_NAME: &str = "stroka.log";

pub struct FileSink {
    dir: PathBuf,
    max_bytes: u64,
    max_backups: usize,
}

#[cfg(test)]
impl FileSink {
    pub fn new(dir: PathBuf, max_bytes: u64, max_backups: usize) -> Self {
        Self {
            dir,
            max_bytes,
            max_backups,
        }
    }

    pub fn append_line(&self, line: &str) -> std::io::Result<()> {
        write_line_to_sink(self, line)
    }
}

#[cfg(test)]
pub fn active_log_path() -> Option<PathBuf> {
    LOGGER
        .get()
        .and_then(|lock| lock.lock().ok().map(|s| s.dir.join(LOG_FILE_NAME)))
}

static LOGGER: OnceLock<Mutex<FileSink>> = OnceLock::new();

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

    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "debug" => Self::Debug,
            "info" => Self::Info,
            "warn" | "warning" => Self::Warn,
            _ => Self::Error,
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

fn rotate_if_needed(dir: &Path, active_path: &Path, max_bytes: u64, max_backups: usize) {
    let meta = match fs::metadata(active_path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
        Err(err) => {
            eprintln!("Failed to stat active log {}: {err}", active_path.display());
            return;
        }
    };
    if meta.len() < max_bytes {
        return;
    }

    if max_backups == 0 {
        if let Err(err) = fs::remove_file(active_path) {
            if err.kind() != std::io::ErrorKind::NotFound {
                eprintln!(
                    "Failed to remove oversized log {}: {err}",
                    active_path.display()
                );
            }
        }
        return;
    }

    let oldest = rotated_path(dir, max_backups);
    if let Err(err) = fs::remove_file(&oldest) {
        if err.kind() != std::io::ErrorKind::NotFound {
            eprintln!("Failed to remove oldest backup {}: {err}", oldest.display());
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
    }
}

fn write_line_to_sink(sink: &FileSink, line: &str) -> std::io::Result<()> {
    fs::create_dir_all(&sink.dir)?;
    let active_path = sink.dir.join(LOG_FILE_NAME);
    rotate_if_needed(&sink.dir, &active_path, sink.max_bytes, sink.max_backups);

    let mut file: File = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&active_path)?;
    file.write_all(line.as_bytes())?;
    file.write_all(b"\n")
}

/// Initialize the rotating log file sink inside `log_dir` and return the active log path.
pub fn init(log_dir: PathBuf) -> Option<PathBuf> {
    if let Err(err) = fs::create_dir_all(&log_dir) {
        eprintln!(
            "Failed to create log directory {}: {err}",
            log_dir.display()
        );
        return None;
    }

    let active_path = log_dir.join(LOG_FILE_NAME);
    let _ = LOGGER.set(Mutex::new(FileSink {
        dir: log_dir,
        max_bytes: MAX_LOG_BYTES,
        max_backups: MAX_ROTATED_FILES,
    }));
    Some(active_path)
}

/// Format and append a log line to stderr (dev / warnings+) and the rotating log file.
pub fn write(level: Level, source: &str, message: &str) {
    let sanitized = message.replace(['\r', '\n'], " ");
    let ts = format_utc_timestamp(SystemTime::now());
    let line = format!("[{ts}] [{}] [{source}] {sanitized}", level.as_str());

    if cfg!(debug_assertions) || matches!(level, Level::Warn | Level::Error) {
        eprintln!("{line}");
    }

    if let Some(lock) = LOGGER.get() {
        match lock.lock() {
            Ok(sink) => {
                if let Err(err) = write_line_to_sink(&sink, &line) {
                    eprintln!("Failed to write Stroka log file: {err}");
                }
            }
            Err(err) => {
                eprintln!("Stroka log mutex poisoned: {err}");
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

        // 2026-12-06T08:30:15.250Z = 20793 days + 30615 seconds
        let secs = 20_793_u64 * 86_400 + 30_615;
        let sample = UNIX_EPOCH + Duration::from_secs(secs) + Duration::from_millis(250);
        assert_eq!(format_utc_timestamp(sample), "2026-12-06T08:30:15.250Z");
    }

    #[test]
    fn rotates_log_files_preserving_bounded_backups() {
        let dir = std::env::temp_dir().join(format!(
            "stroka_log_rot_{}_{:?}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let sink = FileSink {
            dir: dir.clone(),
            max_bytes: 24,
            max_backups: 2,
        };

        for idx in 0..5 {
            assert!(write_line_to_sink(&sink, &format!("line-{idx}-12345678901234567890")).is_ok());
        }

        assert!(dir.join(LOG_FILE_NAME).exists());
        assert!(rotated_path(&dir, 1).exists());
        assert!(rotated_path(&dir, 2).exists());
        assert!(!rotated_path(&dir, 3).exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
