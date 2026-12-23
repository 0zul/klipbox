use crate::binaries::BinaryToolchain;
use crate::logger;
use crate::model::{
    self, BrowserCookies, DownloadJob, LiveStatus, MediaInfo, MediaMode, Platform, VerticalExport,
    VideoFormatOption,
};
use crate::runtime;
use anyhow::{Context, Result, anyhow};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::sync::watch;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static ACTIVE_PIDS: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();

fn active_pids() -> &'static Mutex<HashSet<u32>> {
    ACTIVE_PIDS.get_or_init(|| Mutex::new(HashSet::new()))
}

fn register_pid(pid: u32) {
    if let Ok(mut set) = active_pids().lock() {
        set.insert(pid);
    }
}

fn unregister_pid(pid: u32) {
    if let Ok(mut set) = active_pids().lock() {
        set.remove(&pid);
    }
}

/// Terminates a process AND all of its child processes (e.g. `yt-dlp` -> `ffmpeg`).
pub fn kill_process_tree(pid: u32) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(unix)]
    {
        let _ = std::process::Command::new("pkill")
            .args(["-KILL", "-P", &pid.to_string()])
            .status();
        let _ = std::process::Command::new("kill")
            .args(["-9", &pid.to_string()])
            .status();
    }
}

/// Kills every active `yt-dlp` / `ffmpeg` process tree. Called on app exit so
/// no background processes are ever left orphaned.
pub fn kill_all_active_processes() {
    let pids: Vec<u32> = active_pids()
        .lock()
        .map(|mut set| set.drain().collect())
        .unwrap_or_default();
    if !pids.is_empty() {
        logger::info(
            "App",
            format!("Cleaning up {} active download process tree(s) on exit", pids.len()),
        );
        for pid in pids {
            kill_process_tree(pid);
        }
    }
}

/// Sweeps abandoned staging folders and stray temp files inside `%APPDATA%\klipbox\cache\tmp`
/// on startup, preserving any folder belonging to a persisted Paused/Active queue job.
pub fn sweep_orphan_staging_dirs(protected_names: &HashSet<OsString>) -> usize {
    sweep_orphan_staging_dirs_in(&runtime::temp_dir(), protected_names)
}

fn sweep_orphan_staging_dirs_in(tmp_root: &Path, protected_names: &HashSet<OsString>) -> usize {
    let Ok(entries) = std::fs::read_dir(tmp_root) else {
        return 0;
    };
    let mut removed = 0usize;
    for entry in entries.flatten() {
        let name = entry.file_name();
        if protected_names.contains(&name) {
            continue;
        }
        let path = entry.path();
        let ok = if path.is_dir() {
            std::fs::remove_dir_all(&path).is_ok()
        } else {
            std::fs::remove_file(&path).is_ok()
        };
        if ok {
            removed += 1;
        }
    }
    if removed > 0 {
        logger::info(
            "Startup",
            format!(
                "Swept {removed} orphan temp item(s) from {}",
                tmp_root.display()
            ),
        );
    }
    removed
}

/// Removes a job's isolated 32-char staging directory (`%APPDATA%\klipbox\cache\tmp\<id>`)
/// with brief retries so Windows releases file handles after process termination.
pub fn cleanup_staging_dir(staging_dir: &Path, log_src: &str) {
    if !staging_dir.exists() {
        return;
    }
    for _ in 0..6 {
        match std::fs::remove_dir_all(staging_dir) {
            Ok(()) => {
                logger::info(
                    log_src,
                    format!("Removed staging directory {}", staging_dir.display()),
                );
                return;
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    logger::warn(
        log_src,
        format!(
            "Some files in staging directory could not be removed immediately: {}",
            staging_dir.display()
        ),
    );
}

/// Deletes tracked destination files and any matching residual `.part`, `.ytdl`,
/// `.temp.*`, or fragment files left behind after cancelling/deleting a job.
pub fn cleanup_residual_files(
    output_dir: &Path,
    tracked_files: &[PathBuf],
    pre_existing: Option<&HashSet<OsString>>,
    log_src: &str,
) {
    let mut removed = 0usize;

    // 1. Collect normalized stem prefixes from tracked destination paths
    let mut stems: Vec<String> = Vec::new();
    for path in tracked_files {
        if path.is_file() {
            if try_remove_file(path) {
                removed += 1;
            }
        }
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            let base = strip_media_suffixes(name);
            if !base.is_empty() && !stems.iter().any(|s| s == &base) {
                stems.push(base);
            }
        }
    }

    // 2. Scan output_dir for residual `.part`, `.ytdl`, `.temp`, fragment, or matching stem files
    if let Ok(entries) = std::fs::read_dir(output_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let file_name_os = entry.file_name();
            if let Some(pre) = pre_existing
                && pre.contains(&file_name_os)
            {
                continue;
            }
            let Some(name) = file_name_os.to_str() else {
                continue;
            };
            let lower = name.to_lowercase();
            let is_temp_ext = lower.ends_with(".part")
                || lower.ends_with(".ytdl")
                || lower.ends_with(".aria2")
                || lower.contains(".part-frag")
                || lower.contains(".temp.")
                || lower.ends_with(".tmp");

            let matches_stem = stems.iter().any(|stem| name.starts_with(stem.as_str()));

            if matches_stem || (pre_existing.is_some() && is_temp_ext) {
                if try_remove_file(&path) {
                    removed += 1;
                }
            }
        }
    }

    if removed > 0 {
        logger::info(
            log_src,
            format!("Cleaned up {removed} residual file(s) in {}", output_dir.display()),
        );
    }
}

fn try_remove_file(path: &Path) -> bool {
    for _ in 0..4 {
        match std::fs::remove_file(path) {
            Ok(()) => return true,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return false,
            Err(_) => std::thread::sleep(Duration::from_millis(80)),
        }
    }
    false
}

fn strip_media_suffixes(filename: &str) -> String {
    let mut s = filename.to_string();
    for suffix in [".part", ".ytdl", ".tmp"] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            s = stripped.to_string();
        }
    }
    // Strip final extension (e.g. .mp4, .mkv, .webm, .ts, .m4a, .mp3)
    if let Some(dot) = s.rfind('.') {
        s.truncate(dot);
    }
    // Strip yt-dlp format-id suffix like `.f137` or `.f251`
    if let Some(dot) = s.rfind(".f") {
        let after = &s[dot + 2..];
        if !after.is_empty() && after.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            s.truncate(dot);
        }
    }
    s
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlSignal {
    Running,
    Pause,
    Cancel,
}

#[derive(Debug, Clone)]
pub enum DownloadEvent {
    TrackedFile(PathBuf),
    Progress {
        percent: f32,
        speed: String,
        eta: String,
        total_size: String,
    },
    PostProcessing,
    Paused,
    Completed {
        output_path: Option<PathBuf>,
    },
    Failed(String),
    Cancelled,
}

fn build_cmd_in_dir(program: &Path, work_dir: &Path) -> tokio::process::Command {
    let _ = std::fs::create_dir_all(work_dir);
    let mut cmd = tokio::process::Command::new(program);
    cmd.current_dir(work_dir)
        .env("PYTHONUNBUFFERED", "1")
        .env("TMP", work_dir)
        .env("TEMP", work_dir);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

fn build_cmd(program: &Path) -> tokio::process::Command {
    build_cmd_in_dir(program, &runtime::temp_dir())
}

/// Fetch full media metadata for YouTube, Twitch VODs, Kick VODs, or other supported URLs.
pub async fn fetch_media_info(
    url: String,
    toolchain: BinaryToolchain,
    cookies_browser: BrowserCookies,
) -> Result<MediaInfo> {
    let yt_dlp = toolchain
        .yt_dlp
        .path()
        .cloned()
        .ok_or_else(|| anyhow!("yt-dlp is not installed. Install it in Settings."))?;

    logger::info("Studio", format!("Analyzing URL: {url}"));

    let mut cmd = build_cmd(&yt_dlp);
    cmd.args([
        "--dump-single-json",
        "--no-playlist",
        "--no-warnings",
        "--skip-download",
    ]);
    if let Some(browser) = cookies_browser.yt_dlp_arg() {
        cmd.args(["--cookies-from-browser", browser]);
    }
    cmd.arg(&url);

    if let Some(ffmpeg_path) = toolchain.ffmpeg.path()
        && let Some(parent) = ffmpeg_path.parent()
    {
        cmd.arg("--ffmpeg-location").arg(parent);
    }

    #[cfg(debug_assertions)]
    logger::info(
        "Engine",
        format!("Running metadata probe via {}", yt_dlp.display()),
    );
    #[cfg(not(debug_assertions))]
    logger::info("Engine", "Fetching media metadata...");

    let output = cmd
        .output()
        .await
        .context("Failed to execute yt-dlp for metadata lookup")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let msg = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("yt-dlp failed to analyze this URL")
            .trim()
            .to_string();
        logger::error("Studio", format!("Metadata analysis failed: {msg}"));
        if msg.contains("Sign in to confirm") || msg.contains("not a bot") {
            return Err(anyhow!(
                "YouTube bot check triggered. Select your browser in Settings → Browser Cookies (Chrome/Edge/Firefox/Brave) and try again."
            ));
        }
        return Err(anyhow!(msg));
    }

    let json: Value =
        serde_json::from_slice(&output.stdout).context("Failed to parse yt-dlp JSON metadata")?;

    let id = json["id"]
        .as_str()
        .unwrap_or("media")
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
        .collect::<String>();
    let id = if id.is_empty() {
        "media".to_string()
    } else {
        id
    };

    let title = json["title"]
        .as_str()
        .unwrap_or("Untitled Media")
        .to_string();
    let uploader = json["uploader"]
        .as_str()
        .or_else(|| json["channel"].as_str())
        .or_else(|| json["creator"].as_str())
        .unwrap_or("Unknown Creator")
        .to_string();
    let duration_secs = json["duration"].as_f64().map(|d| d.max(0.0).round() as u64);
    let view_count = json["view_count"].as_u64();
    let upload_date = json["upload_date"].as_str().map(format_upload_date);
    let is_live = json["is_live"].as_bool().unwrap_or(false);
    let was_live = json["was_live"].as_bool().unwrap_or(false);
    let live_status = LiveStatus::from_yt_dlp(json["live_status"].as_str(), is_live, was_live);
    let thumbnail_url = json["thumbnail"].as_str().map(|s| s.to_string());

    let platform = {
        let detected = Platform::detect(&url);
        if detected != Platform::Other {
            detected
        } else {
            let extractor = json["extractor_key"]
                .as_str()
                .unwrap_or_default()
                .to_lowercase();
            if extractor.contains("youtube") {
                Platform::YouTube
            } else if extractor.contains("twitch") {
                Platform::Twitch
            } else if extractor.contains("kick") {
                Platform::Kick
            } else {
                Platform::Other
            }
        }
    };

    let (video_formats, best_audio_bytes) = extract_video_formats(&json, duration_secs);

    logger::info(
        "Studio",
        format!(
            "Resolved [{}] \"{}\" by {} ({} tiers, duration: {:?}s, status: {:?})",
            platform.label(),
            title,
            uploader,
            video_formats.len(),
            duration_secs,
            live_status
        ),
    );

    // Download & cache thumbnail locally so GPUI can render it cleanly via `img(path)`
    let thumbnail_path = if let Some(ref thumb_url) = thumbnail_url {
        match download_thumbnail(&id, thumb_url).await {
            Ok(p) => {
                logger::info("Studio", format!("Cached thumbnail at {}", p.display()));
                Some(p)
            }
            Err(err) => {
                logger::warn("Studio", format!("Thumbnail download skipped: {err}"));
                None
            }
        }
    } else {
        None
    };

    Ok(MediaInfo {
        id,
        url,
        platform,
        title,
        uploader,
        duration_secs,
        view_count,
        upload_date,
        thumbnail_url,
        thumbnail_path,
        is_live,
        live_status,
        best_audio_bytes,
        video_formats,
    })
}

fn format_upload_date(raw: &str) -> String {
    if raw.len() == 8 {
        format!("{}-{}-{}", &raw[0..4], &raw[4..6], &raw[6..8])
    } else {
        raw.to_string()
    }
}

fn estimate_stream_bytes(fmt: &Value, duration_secs: Option<u64>) -> Option<u64> {
    if let Some(exact) = fmt["filesize"].as_u64()
        && exact > 0
    {
        return Some(exact);
    }
    if let Some(approx) = fmt["filesize_approx"].as_u64()
        && approx > 0
    {
        return Some(approx);
    }
    let dur = duration_secs? as f64;
    if dur <= 0.0 {
        return None;
    }
    let kbps = fmt["tbr"]
        .as_f64()
        .or_else(|| fmt["vbr"].as_f64())
        .or_else(|| fmt["abr"].as_f64())?;
    if kbps <= 0.0 {
        return None;
    }
    Some(((kbps * 1000.0 / 8.0) * dur).round() as u64)
}

fn extract_video_formats(
    json: &Value,
    duration_secs: Option<u64>,
) -> (Vec<VideoFormatOption>, Option<u64>) {
    let mut best_audio_bytes: Option<u64> = None;
    if let Some(formats) = json["formats"].as_array() {
        for fmt in formats {
            let vcodec = fmt["vcodec"].as_str().unwrap_or("none");
            let acodec = fmt["acodec"].as_str().unwrap_or("none");
            if vcodec == "none" && acodec != "none" {
                if let Some(bytes) = estimate_stream_bytes(fmt, duration_secs) {
                    best_audio_bytes = Some(best_audio_bytes.map_or(bytes, |b| b.max(bytes)));
                }
            }
        }
    }

    let mut by_height: BTreeMap<u32, (Option<u32>, Option<u64>)> = BTreeMap::new();

    if let Some(formats) = json["formats"].as_array() {
        for fmt in formats {
            let vcodec = fmt["vcodec"].as_str().unwrap_or("none");
            if vcodec == "none" {
                continue;
            }
            let Some(height) = fmt["height"].as_u64().map(|h| h as u32) else {
                continue;
            };
            if height < 144 {
                continue;
            }
            let fps = fmt["fps"].as_f64().map(|f| f.round() as u32);
            let acodec = fmt["acodec"].as_str().unwrap_or("none");
            let stream_bytes = estimate_stream_bytes(fmt, duration_secs).map(|vb| {
                if acodec == "none" {
                    vb.saturating_add(best_audio_bytes.unwrap_or(0))
                } else {
                    vb
                }
            });

            let entry = by_height.entry(height).or_insert((fps, stream_bytes));
            if let (Some(existing_fps), Some(new_fps)) = (entry.0, fps) {
                if new_fps > existing_fps {
                    entry.0 = Some(new_fps);
                }
            } else if entry.0.is_none() {
                entry.0 = fps;
            }
            if let Some(bytes) = stream_bytes {
                entry.1 = Some(entry.1.map_or(bytes, |b| b.max(bytes)));
            }
        }
    }

    let best_tier_bytes = by_height
        .values()
        .rev()
        .find_map(|(_, b)| *b)
        .or_else(|| estimate_stream_bytes(json, duration_secs));

    let mut options = vec![VideoFormatOption {
        label: "Best".to_string(),
        sublabel: "Source max".to_string(),
        height: 9999,
        fps: None,
        selector: "bestvideo+bestaudio/best".to_string(),
        estimated_bytes: best_tier_bytes,
    }];

    for (height, (fps, estimated_bytes)) in by_height.into_iter().rev() {
        let label = match height {
            2160.. => "4K 2160p".to_string(),
            1440..=2159 => "1440p".to_string(),
            1080..=1439 => "1080p".to_string(),
            720..=1079 => "720p".to_string(),
            480..=719 => "480p".to_string(),
            _ => format!("{height}p"),
        };
        let sublabel = match fps {
            Some(f) if f > 0 => format!("{f}fps"),
            _ => "Standard".to_string(),
        };
        let selector = format!(
            "bestvideo[height<={height}]+bestaudio/best[height<={height}]/best"
        );
        if !options.iter().any(|o| o.label == label) {
            options.push(VideoFormatOption {
                label,
                sublabel,
                height,
                fps,
                selector,
                estimated_bytes,
            });
        }
    }

    if options.len() == 1 {
        for (h, kbps) in [(1080u32, 6000.0), (720, 3000.0), (480, 1500.0)] {
            let est = duration_secs.map(|d| ((kbps * 1000.0 / 8.0) * d as f64).round() as u64);
            options.push(VideoFormatOption {
                label: format!("{h}p"),
                sublabel: "Auto".to_string(),
                height: h,
                fps: None,
                selector: format!("bestvideo[height<={h}]+bestaudio/best[height<={h}]/best"),
                estimated_bytes: est,
            });
        }
    }

    (options, best_audio_bytes)
}

async fn download_thumbnail(id: &str, url: &str) -> Result<PathBuf> {
    let ext = if url.contains(".png") {
        "png"
    } else if url.contains(".webp") {
        "webp"
    } else {
        "jpg"
    };
    let path = runtime::thumbs_dir().join(format!("{id}.{ext}"));
    if path.is_file() {
        return Ok(path);
    }

    let client = reqwest::Client::builder()
        .user_agent("Klipbox/0.1")
        .build()?;
    let bytes = client.get(url).send().await?.error_for_status()?.bytes().await?;
    tokio::fs::write(&path, &bytes).await?;
    Ok(path)
}

/// Execute a download job with real-time dual-stream (stdout + stderr) logging
/// to `.log`, progress parsing (yt-dlp + HLS fragments + ffmpeg), pause/resume
/// (`--continue`), and cancellation.
pub async fn run_download<F>(
    job: DownloadJob,
    toolchain: BinaryToolchain,
    mut control_rx: watch::Receiver<ControlSignal>,
    mut on_event: F,
) where
    F: FnMut(DownloadEvent),
{
    let short_id = &job.id.to_string()[..8];
    let log_src = format!("Job:{short_id}");

    let Some(yt_dlp) = toolchain.yt_dlp.path().cloned() else {
        let msg = "yt-dlp is not installed. Install it from Settings.".to_string();
        logger::error(&log_src, &msg);
        on_event(DownloadEvent::Failed(msg));
        return;
    };

    if let Err(err) = std::fs::create_dir_all(&job.output_dir) {
        let msg = format!("Failed to create output directory: {err}");
        logger::error(&log_src, &msg);
        on_event(DownloadEvent::Failed(msg));
        return;
    }

    if let Err(err) = std::fs::create_dir_all(&job.staging_dir) {
        let msg = format!("Failed to create staging directory: {err}");
        logger::error(&log_src, &msg);
        on_event(DownloadEvent::Failed(msg));
        return;
    }

    let is_post_live = job.live_status == LiveStatus::PostLive;
    let is_youtube_post_live = job.platform == Platform::YouTube && is_post_live;
    let requested_concurrency = job.concurrent_fragments.clamp(1, 32);
    // YouTube post_live manifestless DASH streams reject aggressive 16-way fragment bursts
    // with HTTP 401 Unauthorized and race on .part-Frag* files. Cap to 4x for stability.
    let concurrency = if is_youtube_post_live {
        requested_concurrency.min(4)
    } else {
        requested_concurrency
    };
    let is_trimmed = job
        .trim
        .is_some_and(|t| t.enabled && t.end_secs > t.start_secs);

    let mut args: Vec<String> = vec![
        "--continue".into(),
        "--no-simulate".into(),
        "--no-quiet".into(),
        "--progress".into(),
        "--newline".into(),
        "--progress-delta".into(),
        "0.25".into(),
        "--no-playlist".into(),
        "--concurrent-fragments".into(),
        concurrency.to_string(),
        "--retries".into(),
        "10".into(),
        "--fragment-retries".into(),
        "10".into(),
        "--retry-sleep".into(),
        "fragment:exp=1:10".into(),
        "--progress-template".into(),
        "download:KLIPBOX|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s|%(progress._total_bytes_estimate_str)s|%(progress._downloaded_bytes_str)s|%(progress.fragment_index)s|%(progress.fragment_count)s".into(),
        "--print".into(),
        "after_move:KLIPBOX_FILE:%(filepath)s".into(),
    ];

    // Force yt-dlp's multi-threaded native HLS downloader for Kick/Twitch VODs
    // (ffmpeg's HLS demuxer is single-threaded and ignores --concurrent-fragments).
    // Keep ffmpeg for live streams and --download-sections clips.
    if !is_trimmed && !job.is_live {
        args.push("--downloader".into());
        args.push("m3u8:native".into());
    }

    // For untrimmed, fully-processed YouTube VODs (not live and not post_live manifestless):
    // use aria2c (16 parallel range connections) when installed, otherwise fall back to 10M HTTP
    // chunks to avoid single-stream throttling.
    let use_aria2c = job.platform == Platform::YouTube
        && !job.is_live
        && !is_post_live
        && !is_trimmed
        && toolchain.aria2c.is_ready();
    if use_aria2c {
        args.push("--downloader".into());
        args.push("http,https:aria2c".into());
        args.push("--downloader-args".into());
        args.push(
            "aria2c:-x 16 -s 16 -k 1M --file-allocation=none --summary-interval=1 --console-log-level=warn"
                .into(),
        );
    } else if job.platform == Platform::YouTube && !job.is_live && !is_post_live && !is_trimmed {
        args.push("--http-chunk-size".into());
        args.push("10M".into());
    }

    if is_youtube_post_live {
        logger::info(
            &log_src,
            format!(
                "YouTube Post-Live stream detected; using safe {concurrency}x fragment concurrency (aria2c disabled) with exponential retry backoff"
            ),
        );
    }

    // Reuse persistent HTTP/TLS connections in ffmpeg for trimmed/live HLS clips
    if is_trimmed || job.is_live {
        args.push("--downloader-args".into());
        args.push("ffmpeg_i:-http_persistent 1 -multiple_requests 1".into());
    }

    if let Some(browser) = job.cookies_browser.yt_dlp_arg() {
        args.push("--cookies-from-browser".into());
        args.push(browser.into());
    }

    if let Some(ffmpeg_path) = toolchain.ffmpeg.path()
        && let Some(parent) = ffmpeg_path.parent()
    {
        args.push("--ffmpeg-location".into());
        args.push(parent.to_string_lossy().to_string());
    }

    let filename_tmpl = if !job.filename_template.trim().is_empty() {
        job.filename_template.as_str()
    } else if let Some(trim) = job.trim
        && trim.enabled
        && trim.end_secs > trim.start_secs
    {
        "%(title)s [%(section_start)s-%(section_end)s].%(ext)s"
    } else {
        "%(title)s.%(ext)s"
    };
    // Stage all .part / .ytdl / .aria2 / thumbnail / muxing files inside the job's
    // isolated 32-char cache/tmp directory, and only move the final file to output_dir.
    args.push("-P".into());
    args.push(format!("temp:{}", job.staging_dir.to_string_lossy()));
    args.push("-P".into());
    args.push(format!("home:{}", job.output_dir.to_string_lossy()));
    args.push("-o".into());
    args.push(filename_tmpl.into());

    match job.mode {
        MediaMode::Video => {
            // For trimmed YouTube clips, prefer YouTube's segmented HLS (m3u8) formats first:
            // they include `ratebypass/yes` and avoid googlevideo's single-stream DASH throttle
            // when ffmpeg seeks into monolithic MP4s. Falls back cleanly to the standard selector.
            let selector = if job.platform == Platform::YouTube && is_trimmed {
                prefer_youtube_hls_selector(&job.format_selector)
            } else {
                job.format_selector.clone()
            };
            args.push("-f".into());
            args.push(selector);
            args.push("--merge-output-format".into());
            args.push(job.video_container.ext().into());
        }
        MediaMode::Audio => {
            args.push("-x".into());
            args.push("--audio-format".into());
            args.push(job.audio_format.ext().into());
            args.push("--audio-quality".into());
            args.push("0".into());
        }
    }

    if let Some(trim) = job.trim
        && let Some(section) = trim.yt_dlp_section()
    {
        args.push("--download-sections".into());
        args.push(section);
        // Only force keyframe re-encoding if the user explicitly enabled frame-exact cuts.
        // Default stream-copy is lossless and 20x-50x faster (no AV1/H.264 CPU re-encoding).
        if trim.exact_cut {
            args.push("--force-keyframes-at-cuts".into());
        }
    }

    if job.embed_metadata {
        args.push("--embed-metadata".into());
    }
    if job.embed_thumbnail {
        args.push("--embed-thumbnail".into());
    }

    args.push(job.url.clone());

    let trim_summary = job
        .trim
        .filter(|t| t.enabled && t.end_secs > t.start_secs)
        .map(|t| {
            format!(
                " · Clip {}–{}",
                model::format_hms(t.start_secs),
                model::format_hms(t.end_secs)
            )
        })
        .unwrap_or_default();

    let start_msg = format!(
        "Starting {} ({}{} · {}x parallel · Metadata: {} · Thumbnail: {}) -> {}",
        job.platform.label(),
        job.format_badge(),
        trim_summary,
        concurrency,
        if job.embed_metadata { "on" } else { "off" },
        if job.embed_thumbnail { "on" } else { "off" },
        job.output_dir.display()
    );
    logger::info(&log_src, &start_msg);

    #[cfg(debug_assertions)]
    {
        let cmd_preview = format!("{} {}", yt_dlp.display(), args.join(" "));
        logger::info(&log_src, format!("CMD: {cmd_preview}"));
    }

    // Snapshot existing files in output_dir before starting so Cancel only ever
    // removes residual files created by this download.
    let pre_existing: HashSet<OsString> = std::fs::read_dir(&job.output_dir)
        .ok()
        .map(|entries| entries.flatten().map(|e| e.file_name()).collect())
        .unwrap_or_default();

    let mut tracked_files: Vec<PathBuf> = job.tracked_files.clone();

    let mut cmd = build_cmd_in_dir(&yt_dlp, &job.staging_dir);
    // Prepend Klipbox managed bin dir to PATH so yt-dlp finds managed aria2c.exe seamlessly
    if let Some(aria_dir) = toolchain.aria2c.path().and_then(|p| p.parent()) {
        let mut paths = vec![aria_dir.to_path_buf()];
        if let Some(existing) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&existing));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            cmd.env("PATH", joined);
        }
    }
    cmd.args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => {
            if let Some(pid) = c.id() {
                register_pid(pid);
            }
            logger::info(
                &log_src,
                format!("Spawned yt-dlp process (pid: {:?})", c.id()),
            );
            c
        }
        Err(err) => {
            let msg = format!("Could not launch yt-dlp: {err}");
            logger::error(&log_src, &msg);
            on_event(DownloadEvent::Failed(msg));
            return;
        }
    };
    let child_pid = child.id();

    let target_duration = job
        .trim
        .filter(|t| t.enabled && t.end_secs > t.start_secs)
        .map(|t| t.clip_duration())
        .or(job.duration_secs);

    let mut out_reader = child.stdout.take().map(BufReader::new);
    let mut err_reader = child.stderr.take().map(BufReader::new);

    let mut final_output_path: Option<PathBuf> = None;
    let mut recent_errors: Vec<String> = Vec::new();
    let mut tracker = ProgressTracker::new();
    let mut stop_signal = ControlSignal::Running;

    loop {
        if out_reader.is_none() && err_reader.is_none() {
            break;
        }

        tokio::select! {
            _ = control_rx.changed() => {
                let sig = *control_rx.borrow();
                if sig != ControlSignal::Running {
                    stop_signal = sig;
                    match sig {
                        ControlSignal::Pause => {
                            logger::info(&log_src, "Pause requested; stopping process tree and preserving partial file for resume");
                        }
                        ControlSignal::Cancel => {
                            logger::warn(&log_src, "Cancellation requested; terminating process tree and cleaning up residual files");
                        }
                        ControlSignal::Running => {}
                    }
                    if let Some(pid) = child_pid {
                        kill_process_tree(pid);
                    }
                    let _ = child.kill().await;
                    break;
                }
            }
            res = async {
                match out_reader.as_mut() {
                    Some(reader) => read_line_cr_or_lf(reader).await,
                    None => std::future::pending().await,
                }
            } => {
                match res {
                    Ok(Some(line)) => {
                        handle_stream_line(
                            &line,
                            false,
                            target_duration,
                            &log_src,
                            &mut tracker,
                            &mut tracked_files,
                            &mut final_output_path,
                            &mut recent_errors,
                            &mut on_event,
                        );
                    }
                    Ok(None) | Err(_) => {
                        out_reader = None;
                    }
                }
            }
            res = async {
                match err_reader.as_mut() {
                    Some(reader) => read_line_cr_or_lf(reader).await,
                    None => std::future::pending().await,
                }
            } => {
                match res {
                    Ok(Some(line)) => {
                        handle_stream_line(
                            &line,
                            true,
                            target_duration,
                            &log_src,
                            &mut tracker,
                            &mut tracked_files,
                            &mut final_output_path,
                            &mut recent_errors,
                            &mut on_event,
                        );
                    }
                    Ok(None) | Err(_) => {
                        err_reader = None;
                    }
                }
            }
        }
    }

    let status = child.wait().await;
    if let Some(pid) = child_pid {
        unregister_pid(pid);
    }

    match stop_signal {
        ControlSignal::Pause => {
            logger::info(&log_src, "Download paused cleanly.");
            on_event(DownloadEvent::Paused);
            return;
        }
        ControlSignal::Cancel => {
            // Brief settle so Windows releases file handles from terminated ffmpeg/yt-dlp children
            tokio::time::sleep(Duration::from_millis(150)).await;
            cleanup_staging_dir(&job.staging_dir, &log_src);
            cleanup_residual_files(&job.output_dir, &tracked_files, Some(&pre_existing), &log_src);
            logger::warn(&log_src, "Download cancelled and staging files removed.");
            on_event(DownloadEvent::Cancelled);
            return;
        }
        ControlSignal::Running => {}
    }

    match status {
        Ok(s) if s.success() => {
            // Optional 9:16 vertical export for Shorts / Reels / TikTok
            if job.mode == MediaMode::Video
                && job.vertical_export.is_enabled()
                && let Some(ref src_file) = final_output_path
                && src_file.is_file()
            {
                on_event(DownloadEvent::PostProcessing);
                match convert_to_vertical_9x16(
                    src_file,
                    &job.output_dir,
                    &job.staging_dir,
                    job.vertical_export,
                    &toolchain,
                    &mut control_rx,
                    &log_src,
                )
                .await
                {
                    Ok(Some(vertical_path)) => {
                        // Remove intermediate horizontal download so only the 9:16 export remains
                        let _ = try_remove_file(src_file);
                        final_output_path = Some(vertical_path);
                    }
                    Ok(None) => {
                        cleanup_staging_dir(&job.staging_dir, &log_src);
                        on_event(DownloadEvent::Cancelled);
                        return;
                    }
                    Err(err) => {
                        cleanup_staging_dir(&job.staging_dir, &log_src);
                        let msg = format!("9:16 vertical export failed: {err}");
                        logger::error(&log_src, &msg);
                        on_event(DownloadEvent::Failed(msg));
                        return;
                    }
                }
            }

            // Clean up the job's temporary staging folder now that the final file is in output_dir
            cleanup_staging_dir(&job.staging_dir, &log_src);
            logger::info(
                &log_src,
                format!("Completed successfully -> {:?}", final_output_path),
            );
            on_event(DownloadEvent::Completed {
                output_path: final_output_path,
            });
        }
        Ok(s) => {
            let saw_http_401 = recent_errors
                .iter()
                .any(|l| l.contains("HTTP Error 401") || l.contains("401: Unauthorized"));
            let raw_msg = recent_errors
                .into_iter()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or_else(|| format!("yt-dlp exited with code {:?}", s.code()));
            logger::error(&log_src, format!("Download failed: {raw_msg}"));
            let display_msg = if raw_msg.contains("Sign in to confirm")
                || raw_msg.contains("not a bot")
            {
                "YouTube requires sign-in cookies — select your browser in Settings → Browser Cookies."
                    .to_string()
            } else if saw_http_401 && is_youtube_post_live {
                "YouTube rejected Post-Live stream fragments (HTTP 401). Click Retry to resume from saved fragments, enable Browser Cookies in Settings, or wait until YouTube finishes processing."
                    .to_string()
            } else if saw_http_401 {
                "Server rejected a fragment request (HTTP 401 Unauthorized). Click Retry to resume, or enable Browser Cookies in Settings."
                    .to_string()
            } else {
                raw_msg
            };
            on_event(DownloadEvent::Failed(display_msg));
        }
        Err(err) => {
            let msg = format!("Process wait error: {err}");
            logger::error(&log_src, &msg);
            on_event(DownloadEvent::Failed(msg));
        }
    }
}

struct ProgressTracker {
    started_at: Instant,
    last_bytes: u64,
    last_sample: Instant,
    smoothed_bps: f64,
}

impl ProgressTracker {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            started_at: now,
            last_bytes: 0,
            last_sample: now,
            smoothed_bps: 0.0,
        }
    }

    fn update_bytes(&mut self, current_bytes: u64) -> f64 {
        let now = Instant::now();
        let dt = now.duration_since(self.last_sample).as_secs_f64();
        if current_bytes > self.last_bytes && dt >= 0.2 {
            let instant_bps = (current_bytes - self.last_bytes) as f64 / dt;
            if self.smoothed_bps <= 0.0 {
                self.smoothed_bps = instant_bps;
            } else {
                // Exponential moving average for smooth, readable MB/s display
                self.smoothed_bps = self.smoothed_bps * 0.65 + instant_bps * 0.35;
            }
            self.last_bytes = current_bytes;
            self.last_sample = now;
        } else if self.smoothed_bps <= 0.0 && current_bytes > 0 {
            let total_dt = now.duration_since(self.started_at).as_secs_f64().max(0.25);
            self.smoothed_bps = current_bytes as f64 / total_dt;
        }
        self.smoothed_bps
    }
}

fn handle_stream_line<F>(
    raw: &str,
    is_stderr: bool,
    target_duration: Option<u64>,
    log_src: &str,
    tracker: &mut ProgressTracker,
    tracked_files: &mut Vec<PathBuf>,
    final_output_path: &mut Option<PathBuf>,
    recent_errors: &mut Vec<String>,
    on_event: &mut F,
) where
    F: FnMut(DownloadEvent),
{
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }

    // 1. Structured Klipbox progress template
    if let Some(rest) = trimmed.strip_prefix("KLIPBOX|") {
        let parts: Vec<&str> = rest.split('|').collect();
        if parts.len() >= 4 {
            let pct_raw = parts[0].trim().trim_end_matches('%');
            let mut percent = pct_raw.parse::<f32>().ok();
            let speed = format_yt_dlp_speed(parts[1]);
            let eta = format_yt_dlp_eta(parts[2]);
            let total_est = format_yt_dlp_size(parts[3]);
            let downloaded = parts
                .get(4)
                .map(|s| format_yt_dlp_size(s))
                .unwrap_or_else(|| "—".into());
            let frag_idx = parts.get(5).and_then(|s| s.trim().parse::<f32>().ok());
            let frag_cnt = parts.get(6).and_then(|s| s.trim().parse::<f32>().ok());

            if percent.is_none()
                && let (Some(i), Some(n)) = (frag_idx, frag_cnt)
                && n > 0.0
            {
                percent = Some((i / n) * 100.0);
            }

            let size_display = if downloaded != "—" && total_est != "—" {
                format!("{downloaded} / {total_est}")
            } else if total_est != "—" {
                total_est
            } else if downloaded != "—" {
                downloaded
            } else if let (Some(i), Some(n)) = (frag_idx, frag_cnt) {
                format!("Segment {}/{}", i as u64, n as u64)
            } else {
                "—".into()
            };

            on_event(DownloadEvent::Progress {
                percent: percent.unwrap_or(0.0).clamp(0.0, 100.0),
                speed,
                eta,
                total_size: size_display,
            });
        }
        return;
    }

    // 2. Final output file path marker
    if let Some(path_str) = trimmed.strip_prefix("KLIPBOX_FILE:") {
        let p = PathBuf::from(path_str.trim());
        if !p.as_os_str().is_empty() {
            logger::info(log_src, format!("Output file: {}", p.display()));
            if !tracked_files.contains(&p) {
                tracked_files.push(p.clone());
                on_event(DownloadEvent::TrackedFile(p.clone()));
            }
            *final_output_path = Some(p);
        }
        return;
    }

    // Track destination paths reported by yt-dlp / Merger so Cancel/Delete can wipe residuals
    if let Some(dest) = extract_destination_path(trimmed) {
        if !tracked_files.contains(&dest) {
            tracked_files.push(dest.clone());
            on_event(DownloadEvent::TrackedFile(dest));
        }
    }

    // 3a. aria2c live progress lines (e.g. `[#abc123 12MiB/150MiB(8%) CN:16 DL:14.2MiB ETA:9s]`)
    if let Some((pct, speed, eta, size_str)) = parse_aria2c_progress(trimmed) {
        on_event(DownloadEvent::Progress {
            percent: pct,
            speed,
            eta,
            total_size: size_str,
        });
        return;
    }

    // 3b. FFmpeg live progress lines (used on HLS / Twitch / Kick / --download-sections)
    if let Some((pct, speed, eta, size_str)) =
        parse_ffmpeg_progress(trimmed, target_duration, tracker)
    {
        on_event(DownloadEvent::Progress {
            percent: pct,
            speed,
            eta,
            total_size: size_str,
        });
        return;
    }

    // 4. Post-processing stages
    if trimmed.starts_with("[Merger]")
        || trimmed.starts_with("[ExtractAudio]")
        || trimmed.starts_with("[Fixup")
        || trimmed.starts_with("[Metadata]")
        || trimmed.starts_with("[EmbedThumbnail]")
    {
        logger::info(log_src, trimmed);
        on_event(DownloadEvent::PostProcessing);
        return;
    }

    // 5. Log all other yt-dlp / ffmpeg step messages strictly to klipbox.log
    if is_stderr {
        if trimmed.contains("ERROR:") || trimmed.contains("error") {
            logger::error(log_src, trimmed);
            recent_errors.push(trimmed.to_string());
        } else if trimmed.contains("WARNING:") {
            logger::warn(log_src, trimmed);
        } else {
            logger::info(log_src, trimmed);
            recent_errors.push(trimmed.to_string());
        }
    } else {
        logger::info(log_src, trimmed);
    }
}

fn parse_ffmpeg_progress(
    line: &str,
    target_duration: Option<u64>,
    tracker: &mut ProgressTracker,
) -> Option<(f32, String, String, String)> {
    let time_pos = line.find("time=")?;
    let after_time = &line[time_pos + 5..];
    let time_token = after_time.split_whitespace().next()?;
    let hms_part = time_token.split('.').next()?;
    let elapsed_secs = model::parse_timestamp(hms_part)?;

    let pct = match target_duration {
        Some(dur) if dur > 0 => ((elapsed_secs as f32 / dur as f32) * 100.0).clamp(0.0, 99.5),
        _ => 0.0,
    };

    // Parse downloaded size (e.g. "51712KiB" -> "50.5 MB")
    let raw_size = line
        .find("size=")
        .and_then(|i| line[i + 5..].split_whitespace().next());
    let current_bytes = raw_size.and_then(model::parse_size_to_bytes);
    let size_display = match current_bytes {
        Some(b) => model::format_bytes_exact(b),
        None => "—".into(),
    };

    // Parse ffmpeg playback speed multiplier (e.g. "1.36x" -> 1.36) for ETA & fallback speed
    let speed_mult = line
        .find("speed=")
        .and_then(|i| line[i + 6..].split_whitespace().next())
        .and_then(|s| s.trim_end_matches('x').parse::<f64>().ok())
        .filter(|v| *v > 0.01);

    // Compute real download speed in MB/s or KB/s
    let mut bps = current_bytes.map(|b| tracker.update_bytes(b)).unwrap_or(0.0);
    if bps <= 0.0 {
        // Fallback: bitrate (kbits/s) * speed_multiplier / 8
        let bitrate_kbps = line
            .find("bitrate=")
            .and_then(|i| line[i + 8..].split_whitespace().next())
            .and_then(|s| s.trim_end_matches("kbits/s").parse::<f64>().ok());
        if let (Some(kbps), Some(mult)) = (bitrate_kbps, speed_mult) {
            bps = (kbps * 1000.0 / 8.0) * mult;
        }
    }
    let speed_display = model::format_speed(bps);

    // Compute human-readable ETA (e.g. "56m 42s" or "1h 12m")
    let eta_display = match (target_duration, speed_mult) {
        (Some(dur), Some(mult)) if dur > elapsed_secs => {
            let remaining = ((dur - elapsed_secs) as f64 / mult).round() as u64;
            model::format_eta_human(remaining)
        }
        (Some(dur), None) if dur > elapsed_secs => {
            model::format_eta_human(dur - elapsed_secs)
        }
        _ => model::format_eta_human(elapsed_secs),
    };

    Some((pct, speed_display, eta_display, size_display))
}

fn format_yt_dlp_size(raw: &str) -> String {
    let cleaned = clean_metric(raw);
    if cleaned == "—" {
        return cleaned;
    }
    if let Some(bytes) = model::parse_size_to_bytes(&cleaned) {
        model::format_bytes_exact(bytes)
    } else {
        cleaned
    }
}

fn format_yt_dlp_speed(raw: &str) -> String {
    let cleaned = clean_metric(raw);
    if cleaned == "—" {
        return cleaned;
    }
    if let Some(base) = cleaned.strip_suffix("/s")
        && let Some(bytes) = model::parse_size_to_bytes(base)
    {
        return model::format_speed(bytes as f64);
    }
    cleaned
}

fn format_yt_dlp_eta(raw: &str) -> String {
    let cleaned = clean_metric(raw);
    if cleaned == "—" {
        return cleaned;
    }
    if let Some(secs) = model::parse_timestamp(&cleaned) {
        model::format_eta_human(secs)
    } else {
        cleaned
    }
}

fn clean_metric(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("na") || s.eq_ignore_ascii_case("n/a") {
        "—".to_string()
    } else {
        s.to_string()
    }
}

fn prefer_youtube_hls_selector(base: &str) -> String {
    if let Some(rest) = base.strip_prefix("bestvideo[height<=")
        && let Some(end) = rest.find(']')
    {
        let h = &rest[..end];
        return format!(
            "bestvideo[height<={h}][protocol^=m3u8]+bestaudio[protocol^=m3u8]/{base}"
        );
    }
    format!("bestvideo[protocol^=m3u8]+bestaudio[protocol^=m3u8]/{base}")
}

/// Parses aria2c progress lines such as:
/// `[#1a2b3c 12.5MiB/150MiB(8%) CN:16 DL:14.2MiB ETA:9s]`
fn parse_aria2c_progress(line: &str) -> Option<(f32, String, String, String)> {
    if !line.starts_with("[#") || !line.contains("DL:") {
        return None;
    }
    let inner = line.trim_start_matches('[').trim_end_matches(']');
    let mut percent: f32 = 0.0;
    let mut size_display = "—".to_string();
    let mut speed_display = "—".to_string();
    let mut eta_display = "—".to_string();

    for token in inner.split_whitespace() {
        if token.contains('/') && token.contains('%') {
            if let Some(paren_start) = token.find('(')
                && let Some(pct_end) = token.find('%')
                && pct_end > paren_start
            {
                if let Ok(p) = token[paren_start + 1..pct_end].parse::<f32>() {
                    percent = p.clamp(0.0, 100.0);
                }
                let size_part = &token[..paren_start];
                let mut split = size_part.split('/');
                if let (Some(dl), Some(tot)) = (split.next(), split.next()) {
                    let dl_fmt = format_yt_dlp_size(dl);
                    let tot_fmt = format_yt_dlp_size(tot);
                    size_display = format!("{dl_fmt} / {tot_fmt}");
                }
            }
        } else if let Some(dl_speed) = token.strip_prefix("DL:") {
            if let Some(bytes) = model::parse_size_to_bytes(dl_speed) {
                speed_display = model::format_speed(bytes as f64);
            }
        } else if let Some(eta) = token.strip_prefix("ETA:") {
            eta_display = eta.to_string();
        }
    }

    Some((percent, speed_display, eta_display, size_display))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_aria2c_progress_line() {
        let line = "[#1a2b3c 12MiB/150MiB(8%) CN:16 DL:14.5MiB ETA:9s]";
        let parsed = parse_aria2c_progress(line).expect("should parse aria2c line");
        assert!((parsed.0 - 8.0).abs() < 0.01);
        assert_eq!(parsed.1, "14.50 MB/s");
        assert_eq!(parsed.2, "9s");
        assert_eq!(parsed.3, "12.0 MB / 150.0 MB");
    }

    #[test]
    fn staging_id_is_32_chars_and_cleans_up_dir() {
        let id = uuid::Uuid::new_v4();
        let staging_id = DownloadJob::staging_id(id);
        assert_eq!(staging_id.len(), 32);
        assert!(staging_id.chars().all(|c| c.is_ascii_hexdigit()));

        let tmp = std::env::temp_dir().join(format!("klipbox_stage_test_{staging_id}"));
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("video.mp4.part"), b"partial").unwrap();
        cleanup_staging_dir(&tmp, "Test");
        assert!(!tmp.exists());
    }

    #[test]
    fn orphan_sweeper_keeps_protected_paused_jobs() {
        let root = std::env::temp_dir().join(format!(
            "klipbox_orphan_sweep_test_{}",
            uuid::Uuid::new_v4().simple()
        ));
        let keep = root.join("11111111111111111111111111111111");
        let orphan = root.join("22222222222222222222222222222222");
        let stray_file = root.join("tmp12345.tmp");
        std::fs::create_dir_all(&keep).unwrap();
        std::fs::create_dir_all(&orphan).unwrap();
        std::fs::write(&stray_file, b"stray").unwrap();

        let mut protected = HashSet::new();
        protected.insert(OsString::from("11111111111111111111111111111111"));

        let removed = sweep_orphan_staging_dirs_in(&root, &protected);
        assert_eq!(removed, 2);
        assert!(keep.exists(), "protected paused job staging dir must remain");
        assert!(!orphan.exists(), "orphan staging dir must be swept");
        assert!(!stray_file.exists(), "stray temp file must be swept");

        let _ = std::fs::remove_dir_all(&root);
    }
}

fn extract_destination_path(line: &str) -> Option<PathBuf> {
    if let Some(rest) = line.strip_prefix("[download] Destination:") {
        let p = PathBuf::from(rest.trim());
        if !p.as_os_str().is_empty() {
            return Some(p);
        }
    }
    if let Some(rest) = line.strip_prefix("[Merger] Merging formats into \"")
        && let Some(end) = rest.strip_suffix('"')
    {
        let p = PathBuf::from(end.trim());
        if !p.as_os_str().is_empty() {
            return Some(p);
        }
    }
    if let Some(rest) = line.strip_prefix("[ExtractAudio] Destination:") {
        let p = PathBuf::from(rest.trim());
        if !p.as_os_str().is_empty() {
            return Some(p);
        }
    }
    None
}

/// Converts a downloaded horizontal video into a 1080×1920 `9:16` vertical MP4
/// (for YouTube Shorts, Instagram Reels, and TikTok) inside `staging_dir`, then
/// moves the finished `[9x16].mp4` into `output_dir`.
/// Returns `Ok(None)` if cancelled mid-conversion.
async fn convert_to_vertical_9x16(
    input_path: &Path,
    output_dir: &Path,
    staging_dir: &Path,
    mode: VerticalExport,
    toolchain: &BinaryToolchain,
    control_rx: &mut watch::Receiver<ControlSignal>,
    log_src: &str,
) -> Result<Option<PathBuf>> {
    let ffmpeg = toolchain
        .ffmpeg
        .path()
        .cloned()
        .ok_or_else(|| anyhow!("ffmpeg is required for 9:16 vertical export"))?;

    let stem = input_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("clip");
    let out_filename = format!("{stem} [9x16].mp4");
    let staged_out = staging_dir.join(&out_filename);
    let final_out = output_dir.join(&out_filename);

    logger::info(
        log_src,
        format!(
            "Exporting 9:16 vertical video ({}) -> {}",
            mode.label(),
            final_out.display()
        ),
    );

    let mut cmd = build_cmd_in_dir(&ffmpeg, staging_dir);
    cmd.arg("-y").arg("-i").arg(input_path);

    match mode {
        VerticalExport::CenterCrop => {
            cmd.args([
                "-vf",
                "crop=min(iw\\,ih*9/16):ih,scale=1080:1920:flags=lanczos",
            ]);
        }
        VerticalExport::BlurFit => {
            cmd.args([
                "-filter_complex",
                "split[bg][fg];[bg]scale=1080:1920:force_original_aspect_ratio=increase,crop=1080:1920,boxblur=24:6[bg];[fg]scale=1080:-2[fg];[bg][fg]overlay=(W-w)/2:(H-h)/2",
            ]);
        }
        VerticalExport::Off => return Ok(Some(input_path.to_path_buf())),
    }

    cmd.args([
        "-c:v",
        "libx264",
        "-preset",
        "fast",
        "-crf",
        "20",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        "-movflags",
        "+faststart",
    ])
    .arg(&staged_out)
    .stdout(Stdio::null())
    .stderr(Stdio::piped());

    let mut child = cmd.spawn().context("launch ffmpeg for 9:16 export")?;
    let child_pid = child.id();
    if let Some(pid) = child_pid {
        register_pid(pid);
    }

    let mut cancelled = false;
    let status = tokio::select! {
        _ = control_rx.changed() => {
            let sig = *control_rx.borrow();
            if sig != ControlSignal::Running {
                cancelled = true;
                if let Some(pid) = child_pid {
                    kill_process_tree(pid);
                }
                let _ = child.kill().await;
            }
            child.wait().await
        }
        res = child.wait() => res
    };

    if let Some(pid) = child_pid {
        unregister_pid(pid);
    }

    if cancelled {
        return Ok(None);
    }

    let exit = status.context("wait for ffmpeg 9:16 export")?;
    if !exit.success() {
        return Err(anyhow!("ffmpeg exited with status {exit}"));
    }

    // Move finished vertical MP4 from staging_dir into output_dir (copy+remove fallback across drives)
    if std::fs::rename(&staged_out, &final_out).is_err() {
        std::fs::copy(&staged_out, &final_out)
            .context("move 9:16 vertical clip into output directory")?;
        let _ = std::fs::remove_file(&staged_out);
    }

    Ok(Some(final_out))
}

/// Reads a single line terminated by either `\n` OR `\r`.
/// Essential for `ffmpeg` (used by `yt-dlp` for live/HLS Twitch & Kick VODs),
/// which emits live progress frames terminated with `\r` rather than `\n`.
async fn read_line_cr_or_lf<R: AsyncRead + Unpin>(
    reader: &mut BufReader<R>,
) -> std::io::Result<Option<String>> {
    let mut buf = Vec::with_capacity(256);
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            if buf.is_empty() {
                return Ok(None);
            }
            return Ok(Some(String::from_utf8_lossy(&buf).into_owned()));
        }
        if let Some(pos) = available.iter().position(|&b| b == b'\n' || b == b'\r') {
            buf.extend_from_slice(&available[..pos]);
            let delim = available[pos];
            reader.consume(pos + 1);
            // Swallow `\n` immediately following `\r` (CRLF)
            if delim == b'\r' {
                if let Ok(next) = reader.fill_buf().await
                    && next.first() == Some(&b'\n')
                {
                    reader.consume(1);
                }
            }
            return Ok(Some(String::from_utf8_lossy(&buf).into_owned()));
        } else {
            let len = available.len();
            buf.extend_from_slice(available);
            reader.consume(len);
        }
    }
}
