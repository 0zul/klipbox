use crate::runtime;
use chrono::Local;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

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

static FILE_LOCK: OnceLock<Mutex<PathBuf>> = OnceLock::new();

fn lock() -> &'static Mutex<PathBuf> {
    FILE_LOCK.get_or_init(|| Mutex::new(log_file_path()))
}

pub fn logs_dir() -> PathBuf {
    runtime::logs_dir()
}

pub fn log_file_path() -> PathBuf {
    runtime::logs_dir().join("klipbox.log")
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

    if let Ok(path) = lock().lock() {
        let line = format!(
            "[{}] [{}] [{}] {}\n",
            now.format("%Y-%m-%d %H:%M:%S%.3f"),
            level.label(),
            source,
            message
        );
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&*path) {
            let _ = file.write_all(line.as_bytes());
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
