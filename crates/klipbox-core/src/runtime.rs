use directories::{BaseDirs, UserDirs};
use std::path::PathBuf;
use std::sync::OnceLock;
use tokio::runtime::Runtime;

static TOKIO_RT: OnceLock<Runtime> = OnceLock::new();

/// Shared multi-threaded Tokio runtime for async subprocesses and HTTP downloads.
pub fn rt() -> &'static Runtime {
    TOKIO_RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(4)
            .thread_name("klipbox-worker")
            .build()
            .expect("failed to build Klipbox tokio runtime")
    })
}

/// Root AppData directory for Klipbox (`%APPDATA%\klipbox` on Windows).
pub fn app_data_dir() -> PathBuf {
    let dir = BaseDirs::new()
        .map(|b| b.data_dir().join("klipbox"))
        .unwrap_or_else(|| PathBuf::from(".klipbox"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Managed binaries directory (`%APPDATA%\klipbox\bin`).
pub fn bin_dir() -> PathBuf {
    let dir = app_data_dir().join("bin");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Local thumbnail cache directory.
pub fn thumbs_dir() -> PathBuf {
    let dir = app_data_dir().join("cache").join("thumbs");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Writable temporary working directory for `yt-dlp` / `ffmpeg` subprocesses
/// (prevents `Permission denied` when Klipbox is launched with CWD = `C:\Windows\system32`).
pub fn temp_dir() -> PathBuf {
    let dir = app_data_dir().join("cache").join("tmp");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Isolated per-download staging directory under `%APPDATA%\klipbox\cache\tmp\<32-char-id>`.
pub fn job_temp_dir(job_id_32: &str) -> PathBuf {
    let dir = temp_dir().join(job_id_32);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Cache directory for downloaded Klipbox update installers.
pub fn updates_dir() -> PathBuf {
    let dir = app_data_dir().join("cache").join("updates");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Default user downloads directory (`~/Downloads/Klipbox`).
pub fn default_download_dir() -> PathBuf {
    let base = UserDirs::new()
        .and_then(|u| u.download_dir().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| app_data_dir().join("downloads"));
    let dir = base.join("Klipbox");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Dedicated logs directory (`%APPDATA%\klipbox\logs`).
pub fn logs_dir() -> PathBuf {
    let dir = app_data_dir().join("logs");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Dedicated crash dumps directory (`%APPDATA%\klipbox\crashes`).
pub fn crashes_dir() -> PathBuf {
    let dir = app_data_dir().join("crashes");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn settings_path() -> PathBuf {
    app_data_dir().join("settings.json")
}

pub fn history_path() -> PathBuf {
    app_data_dir().join("history.json")
}

pub fn queue_path() -> PathBuf {
    app_data_dir().join("queue.json")
}
