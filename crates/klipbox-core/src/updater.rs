use crate::{logger, runtime};
use anyhow::{Result, anyhow};
use futures_util::StreamExt;
use serde_json::Value;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

pub const DEFAULT_GITHUB_REPO: &str = "0zul/klipbox";

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub version: String,
    pub notes: String,
    pub html_url: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub enum AppUpdateState {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Downloading {
        version: String,
        stage: String,
        progress: f32,
    },
    Error(String),
}

/// Checks GitHub Releases for a newer Klipbox version than `CARGO_PKG_VERSION`.
/// Returns `Ok(None)` if already up-to-date or if no releases exist yet (HTTP 404).
pub async fn check_app_update(repo: &str) -> Result<Option<ReleaseInfo>> {
    let repo = repo.trim().trim_matches('/');
    if repo.is_empty() {
        return Ok(None);
    }

    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    logger::info("Updater", format!("Checking for Klipbox updates at {repo}"));

    let client = reqwest::Client::builder()
        .user_agent(format!("Klipbox/{}", env!("CARGO_PKG_VERSION")))
        .build()?;

    let resp = client.get(&url).send().await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        logger::info("Updater", "No published GitHub releases found yet.");
        return Ok(None);
    }
    let resp = resp.error_for_status()?;
    let bytes = resp.bytes().await?;
    let json: Value = serde_json::from_slice(&bytes)?;

    let tag = json["tag_name"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_string();
    let latest_ver = tag.trim_start_matches('v').to_string();
    let current_ver = env!("CARGO_PKG_VERSION");

    if !is_semver_newer(&latest_ver, current_ver) {
        logger::info(
            "Updater",
            format!("Klipbox v{current_ver} is up to date (latest: v{latest_ver})."),
        );
        return Ok(None);
    }

    let html_url = json["html_url"]
        .as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("https://github.com/{repo}/releases/latest"));
    let notes = json["body"]
        .as_str()
        .unwrap_or("A new version of Klipbox is available.")
        .lines()
        .take(6)
        .collect::<Vec<_>>()
        .join("\n");

    let (asset_name, asset_url) = pick_platform_asset(&json);

    logger::info(
        "Updater",
        format!(
            "Update available: v{latest_ver} (current: v{current_ver}, asset: {:?})",
            asset_name
        ),
    );

    Ok(Some(ReleaseInfo {
        version: latest_ver,
        notes,
        html_url,
        asset_name,
        asset_url,
    }))
}

fn pick_platform_asset(json: &Value) -> (Option<String>, Option<String>) {
    let Some(assets) = json["assets"].as_array() else {
        return (None, None);
    };

    let preferred_patterns: &[&str] = if cfg!(target_os = "windows") {
        &["setup", ".exe", "portable", ".zip"]
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        &["macos-arm64.dmg", ".dmg"]
    } else if cfg!(target_os = "macos") {
        &["macos-x64.dmg", ".dmg"]
    } else {
        &["linux-x64.tar.gz", ".tar.gz"]
    };

    for pat in preferred_patterns {
        for asset in assets {
            let name = asset["name"].as_str().unwrap_or_default();
            let lower = name.to_lowercase();
            if lower.contains(pat) {
                let dl = asset["browser_download_url"]
                    .as_str()
                    .map(|s| s.to_string());
                if dl.is_some() {
                    return (Some(name.to_string()), dl);
                }
            }
        }
    }

    (None, None)
}

/// Downloads the selected release asset into `%APPDATA%\klipbox\cache\updates\`.
pub async fn download_app_update<F>(info: &ReleaseInfo, mut on_progress: F) -> Result<PathBuf>
where
    F: FnMut(String, f32),
{
    let asset_url = info
        .asset_url
        .as_deref()
        .ok_or_else(|| anyhow!("No downloadable installer asset found for this platform."))?;
    let asset_name = info
        .asset_name
        .as_deref()
        .unwrap_or("Klipbox-Update.bin");

    on_progress(format!("Connecting to download {asset_name}..."), 5.0);

    let client = reqwest::Client::builder()
        .user_agent(format!("Klipbox/{}", env!("CARGO_PKG_VERSION")))
        .build()?;
    let resp = client.get(asset_url).send().await?.error_for_status()?;
    let total = resp.content_length().unwrap_or(0);

    let target = runtime::updates_dir().join(asset_name);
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
            on_progress(format!("Downloading v{}...", info.version), pct);
        }
    }
    file.flush().await?;
    drop(file);

    tokio::fs::rename(&temp, &target).await?;
    on_progress("Launching installer...".into(), 100.0);
    logger::info(
        "Updater",
        format!("Downloaded update v{} to {}", info.version, target.display()),
    );
    Ok(target)
}

/// Launches the downloaded installer (on Windows `.exe`) or reveals the package in the OS file manager.
pub fn launch_downloaded_update(path: &Path) -> bool {
    #[cfg(target_os = "windows")]
    {
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
        {
            return std::process::Command::new(path).spawn().is_ok();
        }
        let _ = std::process::Command::new("explorer")
            .arg("/select,")
            .arg(path)
            .spawn();
        false
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
        false
    }
    #[cfg(target_os = "linux")]
    {
        let target = path.parent().unwrap_or(path);
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
        false
    }
}

/// Opens a URL in the user's default web browser.
pub fn open_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

/// Compares dotted numeric versions (`0.17.0` vs `0.16.0`, or `2026.12.15` vs `2026.12.12`).
pub fn is_semver_newer(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.trim()
            .trim_start_matches('v')
            .split(|c: char| c == '.' || c == '-')
            .take(3)
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect()
    };
    let a = parse(latest);
    let b = parse(current);
    let len = a.len().max(b.len());
    for i in 0..len {
        let av = *a.get(i).unwrap_or(&0);
        let bv = *b.get(i).unwrap_or(&0);
        if av != bv {
            return av > bv;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_and_calver_correctly() {
        assert!(is_semver_newer("0.17.0", "0.16.0"));
        assert!(is_semver_newer("v1.0.0", "0.16.9"));
        assert!(is_semver_newer("2026.12.15", "2026.12.12"));
        assert!(!is_semver_newer("0.16.0", "0.16.0"));
        assert!(!is_semver_newer("0.15.9", "0.16.0"));
    }
}
