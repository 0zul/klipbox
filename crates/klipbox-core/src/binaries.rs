use crate::logger;
use crate::runtime;
use anyhow::{Context, Result, anyhow};
use futures_util::StreamExt;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinarySource {
    Managed,
    SystemPath,
}

impl BinarySource {
    pub fn label(&self) -> &'static str {
        match self {
            BinarySource::Managed => "Klipbox Managed",
            BinarySource::SystemPath => "System PATH",
        }
    }
}

#[derive(Debug, Clone)]
pub enum BinaryState {
    Checking,
    Ready {
        path: PathBuf,
        version: String,
        source: BinarySource,
    },
    Missing,
    Installing {
        stage: String,
        progress: f32,
    },
    Error(String),
}

impl BinaryState {
    pub fn is_ready(&self) -> bool {
        matches!(self, BinaryState::Ready { .. })
    }

    pub fn path(&self) -> Option<&PathBuf> {
        match self {
            BinaryState::Ready { path, .. } => Some(path),
            _ => None,
        }
    }

    pub fn version(&self) -> Option<&str> {
        match self {
            BinaryState::Ready { version, .. } => Some(version.as_str()),
            _ => None,
        }
    }

    pub fn is_managed(&self) -> bool {
        matches!(
            self,
            BinaryState::Ready {
                source: BinarySource::Managed,
                ..
            }
        )
    }
}

#[derive(Debug, Clone)]
pub struct BinaryToolchain {
    pub yt_dlp: BinaryState,
    pub ffmpeg: BinaryState,
    pub aria2c: BinaryState,
}

impl Default for BinaryToolchain {
    fn default() -> Self {
        Self {
            yt_dlp: BinaryState::Checking,
            ffmpeg: BinaryState::Checking,
            aria2c: BinaryState::Checking,
        }
    }
}

impl BinaryToolchain {
    pub fn all_ready(&self) -> bool {
        self.yt_dlp.is_ready() && self.ffmpeg.is_ready()
    }
}

fn yt_dlp_filename() -> &'static str {
    if cfg!(target_os = "windows") {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    }
}

fn ffmpeg_filename() -> &'static str {
    if cfg!(target_os = "windows") {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    }
}

fn aria2c_filename() -> &'static str {
    if cfg!(target_os = "windows") {
        "aria2c.exe"
    } else {
        "aria2c"
    }
}

fn make_command(program: &Path) -> tokio::process::Command {
    #[cfg_attr(not(target_os = "windows"), allow(unused_mut))]
    let mut cmd = tokio::process::Command::new(program);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

async fn probe_version(program: &Path, arg: &str) -> Option<String> {
    let output = make_command(program).arg(arg).output().await.ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let first_line = stdout.lines().next()?.trim();
    if first_line.is_empty() {
        return None;
    }
    // Trim verbose ffmpeg / aria2 banner down to version string
    if let Some(rest) = first_line.strip_prefix("ffmpeg version ") {
        let ver = rest.split_whitespace().next().unwrap_or(rest);
        Some(ver.to_string())
    } else if let Some(rest) = first_line.strip_prefix("aria2 version ") {
        let ver = rest.split_whitespace().next().unwrap_or(rest);
        Some(ver.to_string())
    } else {
        Some(first_line.to_string())
    }
}

fn find_in_path(binary_name: &str) -> Option<PathBuf> {
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(binary_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    // macOS .app bundles launched from Finder do not inherit Homebrew/local bin paths
    #[cfg(target_os = "macos")]
    {
        for dir in ["/opt/homebrew/bin", "/usr/local/bin"] {
            let candidate = Path::new(dir).join(binary_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        for dir in ["/usr/local/bin", "/usr/bin"] {
            let candidate = Path::new(dir).join(binary_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Detect `yt-dlp` and `ffmpeg`, preferring Klipbox-managed binaries in AppData
/// and falling back to the system PATH.
pub async fn detect_toolchain() -> BinaryToolchain {
    let managed_dir = runtime::bin_dir();
    logger::info(
        "Binaries",
        format!(
            "Scanning toolchain (managed dir: {})",
            managed_dir.display()
        ),
    );

    // 1. Detect yt-dlp
    let yt_dlp_managed = managed_dir.join(yt_dlp_filename());
    let yt_dlp = if yt_dlp_managed.is_file() {
        if let Some(version) = probe_version(&yt_dlp_managed, "--version").await {
            BinaryState::Ready {
                path: yt_dlp_managed,
                version,
                source: BinarySource::Managed,
            }
        } else {
            BinaryState::Missing
        }
    } else if let Some(sys_path) = find_in_path(yt_dlp_filename()) {
        if let Some(version) = probe_version(&sys_path, "--version").await {
            BinaryState::Ready {
                path: sys_path,
                version,
                source: BinarySource::SystemPath,
            }
        } else {
            BinaryState::Missing
        }
    } else {
        BinaryState::Missing
    };

    // 2. Detect ffmpeg
    let ffmpeg_managed = managed_dir.join(ffmpeg_filename());
    let ffmpeg = if ffmpeg_managed.is_file() {
        if let Some(version) = probe_version(&ffmpeg_managed, "-version").await {
            BinaryState::Ready {
                path: ffmpeg_managed,
                version,
                source: BinarySource::Managed,
            }
        } else {
            BinaryState::Missing
        }
    } else if let Some(sys_path) = find_in_path(ffmpeg_filename()) {
        if let Some(version) = probe_version(&sys_path, "-version").await {
            BinaryState::Ready {
                path: sys_path,
                version,
                source: BinarySource::SystemPath,
            }
        } else {
            BinaryState::Missing
        }
    } else {
        BinaryState::Missing
    };

    // 3. Detect aria2c (optional turbo downloader for full YouTube videos)
    let aria2c_managed = managed_dir.join(aria2c_filename());
    let aria2c = if aria2c_managed.is_file() {
        if let Some(version) = probe_version(&aria2c_managed, "--version").await {
            BinaryState::Ready {
                path: aria2c_managed,
                version,
                source: BinarySource::Managed,
            }
        } else {
            BinaryState::Missing
        }
    } else if let Some(sys_path) = find_in_path(aria2c_filename()) {
        if let Some(version) = probe_version(&sys_path, "--version").await {
            BinaryState::Ready {
                path: sys_path,
                version,
                source: BinarySource::SystemPath,
            }
        } else {
            BinaryState::Missing
        }
    } else {
        BinaryState::Missing
    };

    match &yt_dlp {
        BinaryState::Ready {
            path,
            version,
            source,
        } => logger::info(
            "Binaries",
            format!(
                "yt-dlp ready: v{version} ({}) at {}",
                source.label(),
                path.display()
            ),
        ),
        _ => logger::warn("Binaries", "yt-dlp not found in AppData or System PATH"),
    }
    match &ffmpeg {
        BinaryState::Ready {
            path,
            version,
            source,
        } => logger::info(
            "Binaries",
            format!(
                "ffmpeg ready: v{version} ({}) at {}",
                source.label(),
                path.display()
            ),
        ),
        _ => logger::warn("Binaries", "ffmpeg not found in AppData or System PATH"),
    }
    match &aria2c {
        BinaryState::Ready {
            path,
            version,
            source,
        } => logger::info(
            "Binaries",
            format!(
                "aria2c ready: v{version} ({}) at {}",
                source.label(),
                path.display()
            ),
        ),
        _ => logger::info("Binaries", "aria2c not installed (optional)"),
    }

    BinaryToolchain {
        yt_dlp,
        ffmpeg,
        aria2c,
    }
}

/// Queries GitHub Releases for the latest official `yt-dlp` tag (e.g. `2026.12.12`).
pub async fn fetch_latest_yt_dlp_version() -> Result<String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("Klipbox/{}", env!("CARGO_PKG_VERSION")))
        .build()?;
    let bytes = client
        .get("https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest")
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let json: serde_json::Value = serde_json::from_slice(&bytes)?;
    let tag = json["tag_name"]
        .as_str()
        .ok_or_else(|| anyhow!("Missing tag_name in yt-dlp release response"))?
        .trim()
        .to_string();
    Ok(tag)
}

/// Queries upstream release version for `ffmpeg` (e.g. `9.1`).
pub async fn fetch_latest_ffmpeg_version() -> Result<String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("Klipbox/{}", env!("CARGO_PKG_VERSION")))
        .build()?;
    let text = client
        .get("https://www.gyan.dev/ffmpeg/builds/release-version")
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let ver = text.trim().to_string();
    if ver.is_empty() {
        return Err(anyhow!("Empty ffmpeg release-version response"));
    }
    Ok(ver)
}

/// Queries GitHub Releases for the latest `aria2` version and Windows x64 zip URL.
pub async fn fetch_latest_aria2_release() -> Result<(String, Option<String>)> {
    let client = reqwest::Client::builder()
        .user_agent(format!("Klipbox/{}", env!("CARGO_PKG_VERSION")))
        .build()?;
    let bytes = client
        .get("https://api.github.com/repos/aria2/aria2/releases/latest")
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let json: serde_json::Value = serde_json::from_slice(&bytes)?;
    let raw_tag = json["tag_name"]
        .as_str()
        .ok_or_else(|| anyhow!("Missing tag_name in aria2 release response"))?
        .trim();
    let ver = raw_tag
        .trim_start_matches("release-")
        .trim_start_matches('v')
        .to_string();

    let win_url = json["assets"].as_array().and_then(|assets| {
        assets.iter().find_map(|a| {
            let name = a["name"].as_str()?.to_lowercase();
            if name.contains("win-64bit") && name.ends_with(".zip") {
                a["browser_download_url"].as_str().map(|s| s.to_string())
            } else {
                None
            }
        })
    });

    Ok((ver, win_url))
}

/// Download the latest official `yt-dlp` release into Klipbox AppData `bin/`.
pub async fn install_yt_dlp<F>(mut on_progress: F) -> Result<BinaryState>
where
    F: FnMut(String, f32),
{
    let url = if cfg!(target_os = "windows") {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
    } else if cfg!(target_os = "macos") {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos"
    } else {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp"
    };

    on_progress("Connecting to GitHub Releases...".into(), 5.0);

    let client = reqwest::Client::builder()
        .user_agent("Klipbox/0.1")
        .build()?;
    let resp = client.get(url).send().await?.error_for_status()?;
    let total = resp.content_length().unwrap_or(0);

    let target = runtime::bin_dir().join(yt_dlp_filename());
    let temp = target.with_extension("download");
    let mut file = tokio::fs::File::create(&temp).await?;

    let mut downloaded: u64 = 0;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        file.write_all(&bytes).await?;
        downloaded += bytes.len() as u64;
        if total > 0 {
            let pct = (downloaded as f32 / total as f32) * 90.0 + 5.0;
            on_progress("Downloading yt-dlp...".into(), pct);
        }
    }
    file.flush().await?;
    drop(file);

    tokio::fs::rename(&temp, &target).await?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o755);
        let _ = std::fs::set_permissions(&target, perms);
    }

    on_progress("Verifying yt-dlp...".into(), 98.0);
    let version = probe_version(&target, "--version")
        .await
        .ok_or_else(|| anyhow!("Downloaded yt-dlp failed version check"))?;

    Ok(BinaryState::Ready {
        path: target,
        version,
        source: BinarySource::Managed,
    })
}

/// Download & extract official `ffmpeg` into Klipbox AppData `bin/` (Windows, macOS, Linux).
pub async fn install_ffmpeg<F>(mut on_progress: F) -> Result<BinaryState>
where
    F: FnMut(String, f32),
{
    let url = if cfg!(target_os = "windows") {
        "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "https://ffmpeg.martin-riedl.de/redirect/latest/macos/arm64/release/ffmpeg.zip"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        "https://ffmpeg.martin-riedl.de/redirect/latest/macos/amd64/release/ffmpeg.zip"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "https://ffmpeg.martin-riedl.de/redirect/latest/linux/arm64/release/ffmpeg.zip"
    } else if cfg!(target_os = "linux") {
        "https://ffmpeg.martin-riedl.de/redirect/latest/linux/amd64/release/ffmpeg.zip"
    } else {
        return Err(anyhow!(
            "Automatic ffmpeg download is not available for this platform. Please install ffmpeg via your package manager."
        ));
    };

    on_progress("Connecting to ffmpeg builds...".into(), 5.0);

    let client = reqwest::Client::builder()
        .user_agent("Klipbox/0.14")
        .build()?;
    let resp = client.get(url).send().await?.error_for_status()?;
    let total = resp.content_length().unwrap_or(0);

    let zip_path = runtime::bin_dir().join("ffmpeg-release.zip");
    let mut file = tokio::fs::File::create(&zip_path).await?;

    let mut downloaded: u64 = 0;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        file.write_all(&bytes).await?;
        downloaded += bytes.len() as u64;
        if total > 0 {
            let pct = (downloaded as f32 / total as f32) * 75.0 + 5.0;
            on_progress("Downloading ffmpeg archive...".into(), pct);
        }
    }
    file.flush().await?;
    drop(file);

    on_progress("Extracting ffmpeg...".into(), 85.0);
    let zip_clone = zip_path.clone();
    let bin_dir = runtime::bin_dir();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let f = std::fs::File::open(&zip_clone).context("open ffmpeg zip")?;
        let mut archive = zip::ZipArchive::new(f).context("read ffmpeg zip")?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let name = entry.name().to_string();
            let is_target = if cfg!(target_os = "windows") {
                name.ends_with("/bin/ffmpeg.exe") || name.ends_with("/bin/ffprobe.exe")
            } else {
                name == "ffmpeg"
                    || name.ends_with("/ffmpeg")
                    || name == "ffprobe"
                    || name.ends_with("/ffprobe")
            };
            if is_target {
                let out_name = Path::new(&name)
                    .file_name()
                    .ok_or_else(|| anyhow!("invalid zip entry"))?;
                let out_path = bin_dir.join(out_name);
                let mut out_file = std::fs::File::create(&out_path)?;
                std::io::copy(&mut entry, &mut out_file)?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&out_path, std::fs::Permissions::from_mode(0o755));
                }
            }
        }
        let _ = std::fs::remove_file(&zip_clone);
        Ok(())
    })
    .await??;

    on_progress("Verifying ffmpeg...".into(), 98.0);
    let target = runtime::bin_dir().join(ffmpeg_filename());
    let version = probe_version(&target, "-version")
        .await
        .ok_or_else(|| anyhow!("Extracted ffmpeg failed version check"))?;

    Ok(BinaryState::Ready {
        path: target,
        version,
        source: BinarySource::Managed,
    })
}

/// Download & extract official `aria2c` into Klipbox AppData `bin/`.
pub async fn install_aria2c<F>(mut on_progress: F) -> Result<BinaryState>
where
    F: FnMut(String, f32),
{
    if !cfg!(target_os = "windows") {
        let hint = if cfg!(target_os = "macos") {
            "On macOS, install aria2 via Homebrew (`brew install aria2`) and click Re-scan."
        } else {
            "On Linux, install aria2 via your package manager (`sudo apt install aria2`) and click Re-scan."
        };
        return Err(anyhow!(hint));
    }

    on_progress("Connecting to aria2 GitHub Releases...".into(), 5.0);
    let url = fetch_latest_aria2_release()
        .await
        .ok()
        .and_then(|(_, u)| u)
        .unwrap_or_else(|| {
            "https://github.com/aria2/aria2/releases/download/release-1.37.0/aria2-1.37.0-win-64bit-build1.zip"
                .to_string()
        });

    let client = reqwest::Client::builder()
        .user_agent("Klipbox/0.18")
        .build()?;
    let resp = client.get(&url).send().await?.error_for_status()?;
    let total = resp.content_length().unwrap_or(0);

    let zip_path = runtime::bin_dir().join("aria2-win64.zip");
    let mut file = tokio::fs::File::create(&zip_path).await?;

    let mut downloaded: u64 = 0;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        file.write_all(&bytes).await?;
        downloaded += bytes.len() as u64;
        if total > 0 {
            let pct = (downloaded as f32 / total as f32) * 75.0 + 5.0;
            on_progress("Downloading aria2c archive...".into(), pct);
        }
    }
    file.flush().await?;
    drop(file);

    on_progress("Extracting aria2c.exe...".into(), 85.0);
    let zip_clone = zip_path.clone();
    let bin_dir = runtime::bin_dir();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let f = std::fs::File::open(&zip_clone).context("open aria2 zip")?;
        let mut archive = zip::ZipArchive::new(f).context("read aria2 zip")?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let name = entry.name().to_string();
            if name.ends_with("/aria2c.exe") || name == "aria2c.exe" {
                let mut out_file = std::fs::File::create(bin_dir.join("aria2c.exe"))?;
                std::io::copy(&mut entry, &mut out_file)?;
                break;
            }
        }
        let _ = std::fs::remove_file(&zip_clone);
        Ok(())
    })
    .await??;

    on_progress("Verifying aria2c...".into(), 98.0);
    let target = runtime::bin_dir().join(aria2c_filename());
    let version = probe_version(&target, "--version")
        .await
        .ok_or_else(|| anyhow!("Extracted aria2c failed version check"))?;

    logger::info(
        "Binaries",
        format!("Installed managed aria2c v{version} at {}", target.display()),
    );

    Ok(BinaryState::Ready {
        path: target,
        version,
        source: BinarySource::Managed,
    })
}
