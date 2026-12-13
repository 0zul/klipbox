use crate::runtime;
use chrono::Local;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

/// Maximum aggregate size of all `.log` files in the logs directory (25 MB).
pub const MAX_LOGS_DIR_BYTES: u64 = 25 * 1024 * 1024;
const RETENTION_CHECK_INTERVAL_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn label(&self) -> &'static str {
        match self {
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        }
    }
}

struct SessionLogger {
    logs_dir: PathBuf,
    file_path: PathBuf,
    bytes_since_prune: u64,
}

static SESSION: OnceLock<Mutex<SessionLogger>> = OnceLock::new();

fn session() -> &'static Mutex<SessionLogger> {
    SESSION.get_or_init(|| {
        let dir = runtime::logs_dir();
        let file_path = build_session_log_path(&dir);
        // Touch the new session log file immediately so it exists from startup
        let _ = OpenOptions::new().create(true).append(true).open(&file_path);
        enforce_log_retention(&dir, &file_path, MAX_LOGS_DIR_BYTES);
        Mutex::new(SessionLogger {
            logs_dir: dir,
            file_path,
            bytes_since_prune: 0,
        })
    })
}

fn build_session_log_path(dir: &Path) -> PathBuf {
    let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S");
    let base = dir.join(format!("klipbox_{stamp}.log"));
    if !base.exists() {
        return base;
    }
    // Disambiguate if launched twice within the same second
    for idx in 1..1000 {
        let candidate = dir.join(format!("klipbox_{stamp}_{idx}.log"));
        if !candidate.exists() {
            return candidate;
        }
    }
    base
}

pub fn logs_dir() -> PathBuf {
    runtime::logs_dir()
}

pub fn log_file_path() -> PathBuf {
    session()
        .lock()
        .map(|s| s.file_path.clone())
        .unwrap_or_else(|_| build_session_log_path(&runtime::logs_dir()))
}

pub fn record(level: LogLevel, source: impl AsRef<str>, message: impl AsRef<str>) {
    let source = source.as_ref();
    let message = message.as_ref();
    let now = Local::now();

    match level {
        LogLevel::Info => tracing::info!(target: "klipbox", "[{source}] {message}"),
        LogLevel::Warn => tracing::warn!(target: "klipbox", "[{source}] {message}"),
        LogLevel::Error => tracing::error!(target: "klipbox", "[{source}] {message}"),
    }

    if let Ok(mut guard) = session().lock() {
        let line = format!(
            "[{}] [{}] [{}] {}\n",
            now.format("%Y-%m-%d %H:%M:%S%.3f"),
            level.label(),
            source,
            message
        );
        let bytes = line.as_bytes();
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&guard.file_path)
        {
            let _ = file.write_all(bytes);
        }
        guard.bytes_since_prune = guard.bytes_since_prune.saturating_add(bytes.len() as u64);
        if guard.bytes_since_prune >= RETENTION_CHECK_INTERVAL_BYTES {
            guard.bytes_since_prune = 0;
            enforce_log_retention(&guard.logs_dir, &guard.file_path, MAX_LOGS_DIR_BYTES);
        }
    }
}

pub fn info(source: impl AsRef<str>, message: impl AsRef<str>) {
    record(LogLevel::Info, source, message);
}

pub fn warn(source: impl AsRef<str>, message: impl AsRef<str>) {
    record(LogLevel::Warn, source, message);
}

pub fn error(source: impl AsRef<str>, message: impl AsRef<str>) {
    record(LogLevel::Error, source, message);
}

/// Ensures the total size of `.log` files in `dir` does not exceed `max_bytes`
/// by deleting the oldest log files first (never deleting `active_file`).
pub fn enforce_log_retention(dir: &Path, active_file: &Path, max_bytes: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    let mut total_bytes: u64 = 0;
    let mut old_logs: Vec<(PathBuf, u64, SystemTime, String)> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_log = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("log"));
        if !is_log {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let size = meta.len();
        total_bytes = total_bytes.saturating_add(size);

        if path != active_file {
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            let name = entry.file_name().to_string_lossy().to_string();
            old_logs.push((path, size, modified, name));
        }
    }

    if total_bytes <= max_bytes {
        return;
    }

    // Oldest first (modification time, tie-broken by chronological filename)
    old_logs.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.3.cmp(&b.3)));

    for (path, size, _, _) in old_logs {
        if total_bytes <= max_bytes {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total_bytes = total_bytes.saturating_sub(size);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn prunes_oldest_logs_when_exceeding_cap() {
        let tmp = std::env::temp_dir().join(format!(
            "klipbox_log_retention_test_{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&tmp).unwrap();

        let old1 = tmp.join("klipbox_2026-01-01_00-00-01.log");
        let old2 = tmp.join("klipbox_2026-01-02_00-00-01.log");
        let active = tmp.join("klipbox_2026-01-03_00-00-01.log");

        std::fs::write(&old1, vec![b'a'; 600]).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&old2, vec![b'b'; 600]).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&active, vec![b'c'; 600]).unwrap();

        // Cap at 1300 bytes -> total is 1800 -> should delete old1 only (leaving 1200)
        enforce_log_retention(&tmp, &active, 1300);

        assert!(!old1.exists(), "oldest log should be pruned");
        assert!(old2.exists(), "newer log within budget should remain");
        assert!(active.exists(), "active session log must never be deleted");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
