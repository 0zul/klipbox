mod ui;

use anyhow::{Context, Result, anyhow};
use chrono::Utc;
use clap::{Args, Parser, Subcommand, ValueEnum};
use console::style;
use indicatif::MultiProgress;
use klipbox_core::binaries::{self, BinaryState, BinaryToolchain};
use klipbox_core::disk;
use klipbox_core::engine::{self, ControlSignal, DownloadEvent};
use klipbox_core::logger;
use klipbox_core::model::{
    self, AppSettings, AudioFormat, BrowserCookies, DownloadJob, DownloadStatus, HistoryEntry,
    KlipboxBackup, MediaInfo, MediaMode, StudioTheme, TrimRange, VerticalExport,
    VideoContainer,
};
use klipbox_core::runtime;
use klipbox_core::updater;
use serde_json::json;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use tokio::sync::{Semaphore, watch};
use uuid::Uuid;

// Deterministic exit codes
const EXIT_OK: u8 = 0;
const EXIT_FAILURE: u8 = 1;
const EXIT_INVALID_ARGS: u8 = 2;
const EXIT_MISSING_ENGINE: u8 = 3;
const EXIT_DISK_GUARD: u8 = 4;
const EXIT_AUTH_REQUIRED: u8 = 5;
const EXIT_INTERRUPTED: u8 = 130;

#[derive(Parser, Debug)]
#[command(
    name = "klipbox-cli",
    version,
    styles = ui::clap_styles(),
    before_help = ui::help_banner(),
    after_help = ui::quick_start_footer(),
    about = "Fast YouTube, Twitch VOD & Kick VOD downloader and clipper",
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Inspect media metadata, live status, quality tiers, and estimated file sizes
    Analyze {
        /// YouTube, Twitch VOD, or Kick VOD URL
        url: String,
        /// Browser profile to pull cookies from
        #[arg(long, value_enum)]
        cookies: Option<CliBrowser>,
        /// Output structured JSON
        #[arg(long)]
        json: bool,
    },

    /// Download or clip a YouTube video/audio, Twitch VOD, or Kick VOD
    #[command(visible_alias = "dl")]
    Download(DownloadArgs),

    /// Download multiple URLs from a text file (or '-' for stdin)
    Batch {
        /// Path to a file with one URL per line, or '-' to read from stdin
        source: String,
        /// Apply a saved Studio preset by name (case-insensitive)
        #[arg(long)]
        preset: Option<String>,
        /// Maximum concurrent downloads
        #[arg(long, default_value_t = 2)]
        parallel: usize,
        /// Override output directory
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Browser cookies profile
        #[arg(long, value_enum)]
        cookies: Option<CliBrowser>,
        /// Bypass Disk Space Guard
        #[arg(long)]
        no_disk_guard: bool,
        /// Emit NDJSON progress events
        #[arg(long)]
        json: bool,
    },

    /// Inspect or resume jobs from the shared Klipbox download queue
    Queue {
        #[command(subcommand)]
        action: QueueAction,
    },

    /// Check, install, or update managed yt-dlp, ffmpeg, and aria2c binaries
    Engine {
        #[command(subcommand)]
        action: EngineAction,
    },

    /// View or modify saved Klipbox settings
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },

    /// Export or import Klipbox settings & presets JSON backups
    Backup {
        #[command(subcommand)]
        action: BackupAction,
    },
}

#[derive(Args, Debug, Clone)]
struct DownloadArgs {
    /// YouTube, Twitch VOD, or Kick VOD URL
    url: String,
    /// Video quality tier (best, 2160p, 1440p, 1080p, 720p, 480p)
    #[arg(short, long, default_value = "best")]
    quality: String,
    /// Output format (mp4, mkv, webm, mp3, m4a, flac, opus)
    #[arg(short, long)]
    format: Option<String>,
    /// Extract audio only
    #[arg(short, long)]
    audio_only: bool,
    /// Apply a saved Studio preset by name (case-insensitive)
    #[arg(long)]
    preset: Option<String>,
    /// VOD trim start timestamp (SS, MM:SS, or HH:MM:SS)
    #[arg(long)]
    start: Option<String>,
    /// VOD trim end timestamp (SS, MM:SS, or HH:MM:SS)
    #[arg(long)]
    end: Option<String>,
    /// Frame-accurate keyframe re-encoding when trimming
    #[arg(long)]
    exact_cut: bool,
    /// 9:16 vertical export mode (off, crop, blur)
    #[arg(long, value_enum)]
    vertical: Option<CliVertical>,
    /// Override output directory
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Parallel HLS fragments (1..=32)
    #[arg(short, long)]
    concurrency: Option<u32>,
    /// Browser cookies profile
    #[arg(long, value_enum)]
    cookies: Option<CliBrowser>,
    /// Bypass Disk Space Guard for this download
    #[arg(long)]
    no_disk_guard: bool,
    /// Stream NDJSON progress events to stdout
    #[arg(long)]
    json: bool,
    /// Print only the final downloaded file path on stdout
    #[arg(long)]
    quiet: bool,
    /// Cancel and delete staging files immediately on Ctrl+C instead of pausing
    #[arg(long)]
    cancel_on_interrupt: bool,
}

#[derive(Subcommand, Debug)]
enum QueueAction {
    /// List jobs currently saved in queue.json
    List {
        #[arg(long)]
        json: bool,
    },
    /// Resume paused/queued jobs from queue.json
    Resume {
        /// Resume all paused/queued jobs
        #[arg(long)]
        all: bool,
        /// Specific job UUID (or 8-char prefix) to resume
        job_id: Option<String>,
        /// Stream NDJSON progress events
        #[arg(long)]
        json: bool,
    },
    /// Remove completed/cancelled/failed jobs from queue.json and sweep orphan temp folders
    Clean,
}

#[derive(Subcommand, Debug)]
enum EngineAction {
    /// Show detected yt-dlp, ffmpeg, and aria2c versions & paths
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Install managed copies of engine binaries into AppData
    Install {
        /// Target binary: yt-dlp, ffmpeg, aria2c, or all
        #[arg(default_value = "all")]
        target: String,
    },
    /// Check GitHub releases and update managed engine binaries
    Update,
}

#[derive(Subcommand, Debug)]
enum ConfigAction {
    /// Show current Klipbox settings
    Show {
        #[arg(long)]
        json: bool,
    },
    /// Set a configuration key (download_dir, concurrent_fragments, cookies, theme, disk_space_guard, min_free_space_gb)
    Set { key: String, value: String },
}

#[derive(Subcommand, Debug)]
enum BackupAction {
    /// Export settings and presets to a JSON backup file
    Export { path: PathBuf },
    /// Import settings and presets from a JSON backup file
    Import { path: PathBuf },
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
enum CliBrowser {
    None,
    Chrome,
    Edge,
    Firefox,
    Brave,
}

impl From<CliBrowser> for BrowserCookies {
    fn from(b: CliBrowser) -> Self {
        match b {
            CliBrowser::None => BrowserCookies::None,
            CliBrowser::Chrome => BrowserCookies::Chrome,
            CliBrowser::Edge => BrowserCookies::Edge,
            CliBrowser::Firefox => BrowserCookies::Firefox,
            CliBrowser::Brave => BrowserCookies::Brave,
        }
    }
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
enum CliVertical {
    Off,
    Crop,
    Blur,
}

impl From<CliVertical> for VerticalExport {
    fn from(v: CliVertical) -> Self {
        match v {
            CliVertical::Off => VerticalExport::Off,
            CliVertical::Crop => VerticalExport::CenterCrop,
            CliVertical::Blur => VerticalExport::BlurFit,
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let code = run(cli).await;
    ExitCode::from(code)
}

async fn run(cli: Cli) -> u8 {
    match cli.command {
        Commands::Analyze { url, cookies, json } => cmd_analyze(url, cookies, json).await,
        Commands::Download(args) => cmd_download(args, None).await,
        Commands::Batch {
            source,
            preset,
            parallel,
            output,
            cookies,
            no_disk_guard,
            json,
        } => cmd_batch(source, preset, parallel, output, cookies, no_disk_guard, json).await,
        Commands::Queue { action } => cmd_queue(action).await,
        Commands::Engine { action } => cmd_engine(action).await,
        Commands::Config { action } => cmd_config(action),
        Commands::Backup { action } => cmd_backup(action),
    }
}

async fn cmd_analyze(url: String, cookies: Option<CliBrowser>, as_json: bool) -> u8 {
    let settings = AppSettings::load();
    let tc = binaries::detect_toolchain().await;
    if !tc.yt_dlp.is_ready() {
        ui::print_error("yt-dlp is not installed.");
        ui::print_hint("Run `klipbox engine install` to set up yt-dlp, ffmpeg & aria2c automatically.");
        return EXIT_MISSING_ENGINE;
    }

    let browser = cookies.map(BrowserCookies::from).unwrap_or(settings.cookies_browser);
    let spinner = if !as_json {
        Some(ui::make_spinner(&format!(
            "Analyzing {} link…",
            klipbox_core::model::Platform::detect(&url).label()
        )))
    } else {
        None
    };

    match engine::fetch_media_info(url, tc, browser).await {
        Ok(info) => {
            if let Some(sp) = spinner {
                sp.finish_and_clear();
            }
            if as_json {
                let tiers: Vec<_> = info
                    .video_formats
                    .iter()
                    .map(|f| {
                        json!({
                            "label": f.label,
                            "sublabel": f.sublabel,
                            "height": f.height,
                            "fps": f.fps,
                            "selector": f.selector,
                            "estimated_bytes": f.estimated_bytes,
                        })
                    })
                    .collect();
                let payload = json!({
                    "id": info.id,
                    "url": info.url,
                    "platform": info.platform.label(),
                    "title": info.title,
                    "uploader": info.uploader,
                    "duration_secs": info.duration_secs,
                    "view_count": info.view_count,
                    "upload_date": info.upload_date,
                    "is_live": info.is_live,
                    "live_status": format!("{:?}", info.live_status),
                    "best_audio_bytes": info.best_audio_bytes,
                    "video_formats": tiers,
                });
                println!("{}", serde_json::to_string_pretty(&payload).unwrap_or_default());
            } else {
                ui::print_section_header(&info.title, Some(&info.uploader));
                let mut badges = ui::platform_badge(info.platform);
                if let Some(live_b) = ui::live_status_badge(info.live_status) {
                    badges.push(' ');
                    badges.push_str(&live_b);
                }
                ui::print_kv("Source", &badges);
                if let Some(dur) = info.duration_secs {
                    ui::print_kv("Duration", &style(model::format_hms(dur)).cyan().to_string());
                }
                if let Some(date) = &info.upload_date {
                    ui::print_kv("Published", date);
                }
                println!("{} {}", style("│").dim(), style("Quality Tiers:").bold().yellow());
                for fmt in &info.video_formats {
                    let size = fmt
                        .estimated_bytes
                        .map(model::format_bytes)
                        .unwrap_or_else(|| "Unknown size".into());
                    println!(
                        "{}   {} {:<8} {}  {}",
                        style("│").dim(),
                        style("•").yellow(),
                        style(&fmt.label).bold().white(),
                        style(format!("({:<9})", fmt.sublabel)).dim(),
                        style(size).cyan()
                    );
                }
                ui::print_section_footer(Some(&format!(
                    "Download: klipbox dl \"{}\" -q 1080p",
                    info.url
                )));
            }
            EXIT_OK
        }
        Err(err) => {
            if let Some(sp) = spinner {
                sp.finish_and_clear();
            }
            let msg = err.to_string();
            ui::print_error(&msg);
            ui::print_error_hint(&msg);
            classify_error_exit_code(&msg)
        }
    }
}

async fn cmd_download(args: DownloadArgs, multi: Option<Arc<MultiProgress>>) -> u8 {
    let settings = AppSettings::load();
    let tc = binaries::detect_toolchain().await;
    if !tc.yt_dlp.is_ready() {
        eprintln!("Error: yt-dlp is not installed. Run `klipbox-cli engine install` first.");
        return EXIT_MISSING_ENGINE;
    }

    // Resolve preset if requested
    let preset = match &args.preset {
        Some(name) => match find_preset(&settings, name) {
            Some(p) => Some(p.clone()),
            None => {
                eprintln!("Error: Preset \"{name}\" not found in settings.json.");
                return EXIT_INVALID_ARGS;
            }
        },
        None => None,
    };

    let mut mode = preset
        .as_ref()
        .map(|p| p.mode)
        .unwrap_or(settings.default_mode);
    let mut video_container = preset
        .as_ref()
        .map(|p| p.video_container)
        .unwrap_or(settings.default_video_container);
    let mut audio_format = preset
        .as_ref()
        .map(|p| p.audio_format)
        .unwrap_or(settings.default_audio_format);
    let mut vertical_export = preset
        .as_ref()
        .map(|p| p.vertical_export)
        .unwrap_or(VerticalExport::Off);
    let embed_thumbnail = preset
        .as_ref()
        .map(|p| p.embed_thumbnail)
        .unwrap_or(settings.embed_thumbnail);
    let embed_metadata = preset
        .as_ref()
        .map(|p| p.embed_metadata)
        .unwrap_or(settings.embed_metadata);
    let concurrency = args
        .concurrency
        .or_else(|| preset.as_ref().map(|p| p.concurrent_fragments))
        .unwrap_or(settings.concurrent_fragments);

    if args.audio_only {
        mode = MediaMode::Audio;
    }
    if let Some(ref fmt) = args.format {
        match parse_format(fmt) {
            Some(ParsedFormat::Video(vc)) => {
                mode = MediaMode::Video;
                video_container = vc;
            }
            Some(ParsedFormat::Audio(af)) => {
                mode = MediaMode::Audio;
                audio_format = af;
            }
            None => {
                eprintln!(
                    "Error: Unsupported format \"{fmt}\". Use mp4, mkv, webm, mp3, m4a, flac, or opus."
                );
                return EXIT_INVALID_ARGS;
            }
        }
    }
    if let Some(v) = args.vertical {
        vertical_export = v.into();
    }

    let output_dir = args.output.unwrap_or(settings.download_dir.clone());
    let cookies = args
        .cookies
        .map(BrowserCookies::from)
        .unwrap_or(settings.cookies_browser);

    // Fetch metadata so we have title, quality selector, live_status, and size estimate
    let spinner = if !args.json && !args.quiet && multi.is_none() {
        Some(ui::make_spinner(&format!(
            "Inspecting {}…",
            klipbox_core::model::Platform::detect(&args.url).label()
        )))
    } else {
        None
    };
    let info = match engine::fetch_media_info(args.url.clone(), tc.clone(), cookies).await {
        Ok(i) => {
            if let Some(sp) = spinner {
                sp.finish_and_clear();
            }
            i
        }
        Err(err) => {
            if let Some(sp) = spinner {
                sp.finish_and_clear();
            }
            let msg = err.to_string();
            ui::print_error(&msg);
            ui::print_error_hint(&msg);
            return classify_error_exit_code(&msg);
        }
    };

    // Parse optional trim range
    let trim = match (&args.start, &args.end) {
        (None, None) => None,
        (start_s, end_s) => {
            let start = match start_s {
                Some(s) => match model::parse_timestamp(s) {
                    Some(v) => v,
                    None => {
                        eprintln!("Error: Invalid --start timestamp \"{s}\".");
                        return EXIT_INVALID_ARGS;
                    }
                },
                None => 0,
            };
            let end = match end_s {
                Some(s) => match model::parse_timestamp(s) {
                    Some(v) => v,
                    None => {
                        eprintln!("Error: Invalid --end timestamp \"{s}\".");
                        return EXIT_INVALID_ARGS;
                    }
                },
                None => info.duration_secs.unwrap_or(0),
            };
            if end <= start {
                eprintln!("Error: --end ({end}s) must be greater than --start ({start}s).");
                return EXIT_INVALID_ARGS;
            }
            Some(TrimRange {
                enabled: true,
                start_secs: start,
                end_secs: end,
                exact_cut: args.exact_cut,
            })
        }
    };

    let selected_fmt = select_quality_tier(&info, &args.quality);

    // Disk Space Guard check
    if settings.disk_space_guard && !args.no_disk_guard {
        let base_bytes = match mode {
            MediaMode::Video => selected_fmt.estimated_bytes,
            MediaMode::Audio => info.best_audio_bytes,
        };
        let est = base_bytes.map(|b| model::scale_bytes_for_trim(b, info.duration_secs, trim));
        if let Some(check) =
            disk::check_download_space(&output_dir, est, settings.min_free_space_gb)
            && !check.allowed
        {
            let msg = format!(
                "Disk Space Guard: only {} free in {}, need at least {}. Pass --no-disk-guard to override.",
                model::format_bytes_exact(check.available_bytes),
                output_dir.display(),
                model::format_bytes_exact(check.required_bytes),
            );
            if args.json {
                println!("{}", json!({"event": "error", "code": EXIT_DISK_GUARD, "message": msg}));
            } else {
                eprintln!("Error: {msg}");
            }
            return EXIT_DISK_GUARD;
        }
    }

    let job_id = Uuid::new_v4();
    let staging_dir = runtime::job_temp_dir(&DownloadJob::staging_id(job_id));
    let job = DownloadJob {
        id: job_id,
        url: info.url,
        platform: info.platform,
        title: info.title,
        uploader: info.uploader,
        thumbnail_path: info.thumbnail_path,
        mode,
        video_container,
        audio_format,
        quality_label: selected_fmt.label,
        format_selector: selected_fmt.selector,
        trim,
        duration_secs: info.duration_secs,
        output_dir,
        staging_dir,
        output_path: None,
        tracked_files: Vec::new(),
        embed_thumbnail,
        embed_metadata,
        concurrent_fragments: concurrency,
        cookies_browser: cookies,
        vertical_export: if mode == MediaMode::Video {
            vertical_export
        } else {
            VerticalExport::Off
        },
        is_live: info.is_live,
        live_status: info.live_status,
        filename_template: model::resolve_filename_template(
            settings.filename_template,
            &settings.custom_filename_template,
            trim.is_some(),
        ),
        progress: 0.0,
        speed: "—".into(),
        eta: "—".into(),
        total_size: "—".into(),
        status: DownloadStatus::Downloading,
        created_at: Utc::now(),
    };

    execute_job(
        job,
        tc,
        args.json,
        args.quiet,
        args.cancel_on_interrupt,
        multi,
    )
    .await
}

async fn execute_job(
    mut job: DownloadJob,
    tc: BinaryToolchain,
    as_json: bool,
    quiet: bool,
    cancel_on_interrupt: bool,
    multi: Option<Arc<MultiProgress>>,
) -> u8 {
    let (control_tx, control_rx) = watch::channel(ControlSignal::Running);

    // Graceful Ctrl+C handler: 1st Ctrl+C pauses (or cancels if --cancel-on-interrupt), 2nd cancels
    let sig_tx = control_tx.clone();
    let sig_task = tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            let first = if cancel_on_interrupt {
                ControlSignal::Cancel
            } else {
                ControlSignal::Pause
            };
            let _ = sig_tx.send(first);
            if first == ControlSignal::Pause && tokio::signal::ctrl_c().await.is_ok() {
                let _ = sig_tx.send(ControlSignal::Cancel);
            }
        }
    });

    let pb = if !as_json && !quiet {
        if multi.is_none() {
            println!(
                "{} {} {}",
                ui::platform_badge(job.platform),
                style(&job.title).bold().white(),
                style(format!("({})", job.format_badge())).dim()
            );
        }
        let bar = ui::make_download_bar(&job.title);
        let bar = match &multi {
            Some(m) => m.add(bar),
            None => bar,
        };
        Some(bar)
    } else {
        None
    };

    let mut exit_code = EXIT_OK;
    let mut final_path: Option<PathBuf> = None;

    engine::run_download(job.clone(), tc, control_rx, |evt| match evt {
        DownloadEvent::TrackedFile(p) => {
            if !job.tracked_files.contains(&p) {
                job.tracked_files.push(p);
            }
        }
        DownloadEvent::Progress {
            percent,
            speed,
            eta,
            total_size,
        } => {
            job.progress = percent;
            job.speed = speed.clone();
            job.eta = eta.clone();
            job.total_size = total_size.clone();
            if as_json {
                println!(
                    "{}",
                    json!({
                        "event": "progress",
                        "job_id": job.id.to_string(),
                        "percent": percent,
                        "speed": speed,
                        "eta": eta,
                        "total_size": total_size,
                    })
                );
            } else if let Some(ref bar) = pb {
                bar.set_position((percent.clamp(0.0, 100.0) * 10.0) as u64);
                bar.set_message(format!("{total_size} · {speed} · ETA {eta}"));
            }
        }
        DownloadEvent::PostProcessing => {
            if as_json {
                println!(
                    "{}",
                    json!({"event": "post_processing", "job_id": job.id.to_string()})
                );
            } else if let Some(ref bar) = pb {
                bar.set_position(990);
                bar.set_message("Muxing / Converting...");
            }
        }
        DownloadEvent::Paused => {
            exit_code = EXIT_INTERRUPTED;
            job.status = DownloadStatus::Paused;
            job.speed = "Paused".into();
            job.eta = "—".into();
            // Save into shared queue.json so GUI or `klipbox-cli queue resume` can finish it
            let mut queue = model::load_queue();
            if let Some(existing) = queue.iter_mut().find(|j| j.id == job.id) {
                *existing = job.clone();
            } else {
                queue.insert(0, job.clone());
            }
            model::save_queue(&queue);
            if as_json {
                println!(
                    "{}",
                    json!({"event": "paused", "job_id": job.id.to_string(), "progress": job.progress})
                );
            } else if let Some(ref bar) = pb {
                bar.abandon_with_message(format!(
                    "Paused at {:.1}% (resume with `klipbox queue resume`)",
                    job.progress
                ));
            }
        }
        DownloadEvent::Cancelled => {
            exit_code = EXIT_INTERRUPTED;
            if as_json {
                println!(
                    "{}",
                    json!({"event": "cancelled", "job_id": job.id.to_string()})
                );
            } else if let Some(ref bar) = pb {
                bar.abandon_with_message("Cancelled & cleaned up");
            }
        }
        DownloadEvent::Completed { output_path } => {
            exit_code = EXIT_OK;
            final_path = output_path.clone();
            job.status = DownloadStatus::Completed;
            job.progress = 100.0;
            job.output_path = output_path.clone();
            let mut history = model::load_history();
            history.insert(0, HistoryEntry::from_job(&job));
            model::save_history(&history);

            if as_json {
                println!(
                    "{}",
                    json!({
                        "event": "completed",
                        "job_id": job.id.to_string(),
                        "output_path": output_path.as_ref().map(|p| p.to_string_lossy().to_string()),
                    })
                );
            } else if let Some(ref bar) = pb {
                bar.finish_with_message(format!(
                    "Done -> {}",
                    output_path
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| job.output_dir.display().to_string())
                ));
            }
        }
        DownloadEvent::Failed(msg) => {
            exit_code = classify_error_exit_code(&msg);
            if as_json {
                println!(
                    "{}",
                    json!({"event": "failed", "job_id": job.id.to_string(), "code": exit_code, "error": msg})
                );
            } else if let Some(ref bar) = pb {
                bar.abandon_with_message(format!("Failed: {msg}"));
            } else {
                eprintln!("Error: {msg}");
            }
        }
    })
    .await;

    sig_task.abort();

    if quiet && exit_code == EXIT_OK {
        if let Some(p) = final_path {
            println!("{}", p.display());
        }
    }

    exit_code
}

async fn cmd_batch(
    source: String,
    preset: Option<String>,
    parallel: usize,
    output: Option<PathBuf>,
    cookies: Option<CliBrowser>,
    no_disk_guard: bool,
    as_json: bool,
) -> u8 {
    let raw = if source == "-" {
        let mut buf = String::new();
        if let Err(err) = io::stdin().read_to_string(&mut buf) {
            eprintln!("Error reading stdin: {err}");
            return EXIT_INVALID_ARGS;
        }
        buf
    } else {
        match std::fs::read_to_string(&source) {
            Ok(s) => s,
            Err(err) => {
                eprintln!("Error reading batch file {source}: {err}");
                return EXIT_INVALID_ARGS;
            }
        }
    };

    let urls: Vec<String> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.to_string())
        .collect();

    if urls.is_empty() {
        eprintln!("No URLs found in {source}.");
        return EXIT_INVALID_ARGS;
    }

    let sem = Arc::new(Semaphore::new(parallel.clamp(1, 8)));
    let multi = if as_json {
        None
    } else {
        Some(Arc::new(MultiProgress::new()))
    };

    let mut handles = Vec::with_capacity(urls.len());
    for url in urls {
        let permit = sem.clone().acquire_owned().await.unwrap();
        let args = DownloadArgs {
            url,
            quality: "best".into(),
            format: None,
            audio_only: false,
            preset: preset.clone(),
            start: None,
            end: None,
            exact_cut: false,
            vertical: None,
            output: output.clone(),
            concurrency: None,
            cookies,
            no_disk_guard,
            json: as_json,
            quiet: false,
            cancel_on_interrupt: false,
        };
        let m = multi.clone();
        handles.push(tokio::spawn(async move {
            let code = cmd_download(args, m).await;
            drop(permit);
            code
        }));
    }

    let mut worst = EXIT_OK;
    for h in handles {
        if let Ok(code) = h.await
            && code != EXIT_OK
            && worst == EXIT_OK
        {
            worst = code;
        }
    }
    worst
}

async fn cmd_queue(action: QueueAction) -> u8 {
    match action {
        QueueAction::List { json: as_json } => {
            let jobs = model::load_queue();
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&jobs).unwrap_or_else(|_| "[]".into())
                );
            } else if jobs.is_empty() {
                ui::print_section_header("Download Queue", Some("0 jobs"));
                println!("{} {}", style("│").dim(), style("Queue is empty.").dim());
                ui::print_section_footer(Some("Start a download: klipbox dl <URL>"));
            } else {
                ui::print_section_header(
                    "Download Queue",
                    Some(&format!("{} job(s)", jobs.len())),
                );
                for j in &jobs {
                    let short = &j.id.to_string()[..8];
                    println!(
                        "{} {}  {}  {:>5.1}%  {}  {} {}",
                        style("│").dim(),
                        style(short).dim(),
                        ui::status_badge(&j.status),
                        j.progress,
                        ui::platform_badge(j.platform),
                        style(&j.title).white(),
                        style(format!("({})", j.format_badge())).dim(),
                    );
                }
                ui::print_section_footer(Some(
                    "Resume paused jobs: klipbox queue resume --all",
                ));
            }
            EXIT_OK
        }
        QueueAction::Resume {
            all,
            job_id,
            json: as_json,
        } => {
            let jobs = model::load_queue();
            let targets: Vec<DownloadJob> = if all {
                jobs.into_iter().filter(|j| j.status.is_active()).collect()
            } else if let Some(ref needle) = job_id {
                jobs.into_iter()
                    .filter(|j| j.id.to_string().starts_with(needle))
                    .collect()
            } else {
                jobs.into_iter()
                    .filter(|j| j.status.is_active())
                    .take(1)
                    .collect()
            };

            if targets.is_empty() {
                eprintln!("No matching paused/queued jobs found in queue.json.");
                return EXIT_OK;
            }

            let tc = binaries::detect_toolchain().await;
            if !tc.yt_dlp.is_ready() {
                eprintln!("Error: yt-dlp is not installed.");
                return EXIT_MISSING_ENGINE;
            }

            let mut worst = EXIT_OK;
            for job in targets {
                let id = job.id;
                let code = execute_job(job, tc.clone(), as_json, false, false, None).await;
                if code == EXIT_OK {
                    let mut q = model::load_queue();
                    if let Some(j) = q.iter_mut().find(|x| x.id == id) {
                        j.status = DownloadStatus::Completed;
                        j.progress = 100.0;
                    }
                    model::save_queue(&q);
                } else if worst == EXIT_OK {
                    worst = code;
                }
            }
            worst
        }
        QueueAction::Clean => {
            let mut jobs = model::load_queue();
            let before = jobs.len();
            jobs.retain(|j| j.status.is_active());
            let removed = before - jobs.len();
            model::save_queue(&jobs);

            let protected: std::collections::HashSet<std::ffi::OsString> = jobs
                .iter()
                .filter_map(|j| j.staging_dir.file_name().map(|n| n.to_os_string()))
                .collect();
            let swept = engine::sweep_orphan_staging_dirs(&protected);
            ui::print_success(&format!(
                "Cleaned {removed} finished queue entry(ies) and {swept} orphan temp folder(s)."
            ));
            EXIT_OK
        }
    }
}

async fn cmd_engine(action: EngineAction) -> u8 {
    match action {
        EngineAction::Status { json: as_json } => {
            let tc = binaries::detect_toolchain().await;
            if as_json {
                let payload = json!({
                    "yt_dlp": binary_state_json(&tc.yt_dlp),
                    "ffmpeg": binary_state_json(&tc.ffmpeg),
                    "aria2c": binary_state_json(&tc.aria2c),
                });
                println!("{}", serde_json::to_string_pretty(&payload).unwrap_or_default());
            } else {
                ui::print_section_header("Engine Binaries", Some("AppData & System PATH"));
                print_binary_state("yt-dlp", &tc.yt_dlp);
                print_binary_state("ffmpeg", &tc.ffmpeg);
                print_binary_state("aria2c", &tc.aria2c);
                let any_missing = !tc.yt_dlp.is_ready() || !tc.ffmpeg.is_ready();
                let hint = if any_missing {
                    "Install missing binaries: klipbox engine install"
                } else {
                    "Check for updates anytime: klipbox engine update"
                };
                ui::print_section_footer(Some(hint));
            }
            EXIT_OK
        }
        EngineAction::Install { target } => {
            let t = target.to_lowercase();
            let mut ok = true;
            if t == "all" || t == "yt-dlp" {
                println!("Installing managed yt-dlp...");
                if let Err(err) = binaries::install_yt_dlp(|stage, pct| {
                    eprint!("\r  {stage} ({pct:.0}%)   ");
                })
                .await
                {
                    eprintln!("\nFailed to install yt-dlp: {err}");
                    ok = false;
                } else {
                    eprintln!("\r  yt-dlp installed cleanly.          ");
                }
            }
            if t == "all" || t == "ffmpeg" {
                println!("Installing managed ffmpeg...");
                if let Err(err) = binaries::install_ffmpeg(|stage, pct| {
                    eprint!("\r  {stage} ({pct:.0}%)   ");
                })
                .await
                {
                    eprintln!("\nFailed to install ffmpeg: {err}");
                    ok = false;
                } else {
                    eprintln!("\r  ffmpeg installed cleanly.          ");
                }
            }
            if t == "all" || t == "aria2c" {
                println!("Installing managed aria2c...");
                if let Err(err) = binaries::install_aria2c(|stage, pct| {
                    eprint!("\r  {stage} ({pct:.0}%)   ");
                })
                .await
                {
                    eprintln!("\nSkipped/failed aria2c: {err}");
                } else {
                    eprintln!("\r  aria2c installed cleanly.          ");
                }
            }
            if ok { EXIT_OK } else { EXIT_FAILURE }
        }
        EngineAction::Update => {
            let tc = binaries::detect_toolchain().await;
            let (yt_res, ff_res, aria_res) = tokio::join!(
                binaries::fetch_latest_yt_dlp_version(),
                binaries::fetch_latest_ffmpeg_version(),
                binaries::fetch_latest_aria2_release(),
            );

            if let Ok(latest) = yt_res {
                let newer = tc
                    .yt_dlp
                    .version()
                    .map(|cur| updater::is_semver_newer(&latest, cur))
                    .unwrap_or(true);
                if newer {
                    println!("Updating yt-dlp -> v{latest}...");
                    let _ = binaries::install_yt_dlp(|_, _| {}).await;
                } else {
                    println!("yt-dlp is up to date (v{latest}).");
                }
            }
            if let Ok(latest) = ff_res {
                let newer = tc
                    .ffmpeg
                    .version()
                    .map(|cur| updater::is_semver_newer(&latest, cur))
                    .unwrap_or(true);
                if newer {
                    println!("Updating ffmpeg -> v{latest}...");
                    let _ = binaries::install_ffmpeg(|_, _| {}).await;
                } else {
                    println!("ffmpeg is up to date (v{latest}).");
                }
            }
            if let Ok((latest, _)) = aria_res {
                let newer = tc
                    .aria2c
                    .version()
                    .map(|cur| updater::is_semver_newer(&latest, cur))
                    .unwrap_or(false);
                if newer {
                    println!("Updating aria2c -> v{latest}...");
                    let _ = binaries::install_aria2c(|_, _| {}).await;
                } else {
                    println!("aria2c is up to date (v{latest}).");
                }
            }
            EXIT_OK
        }
    }
}

fn cmd_config(action: ConfigAction) -> u8 {
    match action {
        ConfigAction::Show { json: as_json } => {
            let settings = AppSettings::load();
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&settings).unwrap_or_default()
                );
            } else {
                ui::print_section_header("Klipbox Settings", Some(&runtime::settings_path().display().to_string()));
                ui::print_kv("Output Folder", &style(settings.download_dir.display()).cyan().to_string());
                ui::print_kv("Studio Theme", &style(settings.theme.label()).yellow().to_string());
                ui::print_kv("Concurrency", &format!("{}x parallel fragments", settings.concurrent_fragments));
                ui::print_kv("Cookies", settings.cookies_browser.label());
                let disk_guard_text = if settings.disk_space_guard {
                    format!("Enabled (min {} GB free)", settings.min_free_space_gb)
                } else {
                    "Disabled".to_string()
                };
                ui::print_kv("Disk Guard", &disk_guard_text);
                ui::print_kv("Saved Presets", &format!("{} preset(s)", settings.presets.len()));
                ui::print_section_footer(Some(
                    "Modify: klipbox config set <key> <value>  ·  Backup: klipbox backup export backup.json",
                ));
            }
            EXIT_OK
        }
        ConfigAction::Set { key, value } => {
            let mut settings = AppSettings::load();
            match apply_config_key(&mut settings, &key, &value) {
                Ok(()) => {
                    settings.save();
                    ui::print_success(&format!("Updated {key} = {value}"));
                    EXIT_OK
                }
                Err(err) => {
                    eprintln!("Error: {err}");
                    EXIT_INVALID_ARGS
                }
            }
        }
    }
}

fn cmd_backup(action: BackupAction) -> u8 {
    match action {
        BackupAction::Export { path } => {
            let settings = AppSettings::load();
            match KlipboxBackup::export_to_file(&settings, &path) {
                Ok(()) => {
                    logger::info("CLI", format!("Exported backup to {}", path.display()));
                    ui::print_success(&format!("Exported settings & presets to {}", path.display()));
                    EXIT_OK
                }
                Err(err) => {
                    eprintln!("Error exporting backup: {err}");
                    EXIT_FAILURE
                }
            }
        }
        BackupAction::Import { path } => match KlipboxBackup::import_from_file(&path) {
            Ok(imported) => {
                let count = imported.presets.len();
                imported.save();
                logger::info("CLI", format!("Imported backup from {}", path.display()));
                ui::print_success(&format!(
                    "Imported settings & {count} preset(s) from {}",
                    path.display()
                ));
                EXIT_OK
            }
            Err(err) => {
                eprintln!("Error importing backup: {err}");
                EXIT_FAILURE
            }
        },
    }
}

enum ParsedFormat {
    Video(VideoContainer),
    Audio(AudioFormat),
}

fn parse_format(raw: &str) -> Option<ParsedFormat> {
    match raw.trim().to_lowercase().as_str() {
        "mp4" => Some(ParsedFormat::Video(VideoContainer::Mp4)),
        "mkv" => Some(ParsedFormat::Video(VideoContainer::Mkv)),
        "webm" => Some(ParsedFormat::Video(VideoContainer::Webm)),
        "mp3" => Some(ParsedFormat::Audio(AudioFormat::Mp3)),
        "m4a" => Some(ParsedFormat::Audio(AudioFormat::M4a)),
        "flac" => Some(ParsedFormat::Audio(AudioFormat::Flac)),
        "opus" => Some(ParsedFormat::Audio(AudioFormat::Opus)),
        _ => None,
    }
}

fn find_preset<'a>(settings: &'a AppSettings, name: &str) -> Option<&'a model::DownloadPreset> {
    let needle = name.trim().to_lowercase();
    settings
        .presets
        .iter()
        .find(|p| p.name.to_lowercase() == needle || p.name.to_lowercase().contains(&needle))
}

fn select_quality_tier(info: &MediaInfo, requested: &str) -> model::VideoFormatOption {
    let needle = requested.trim().to_lowercase();
    if needle == "best" || needle.is_empty() {
        if let Some(first) = info.video_formats.first() {
            return first.clone();
        }
    } else if let Some(found) = info
        .video_formats
        .iter()
        .find(|f| f.label.to_lowercase() == needle || f.label.to_lowercase().starts_with(&needle))
    {
        return found.clone();
    }

    info.video_formats
        .first()
        .cloned()
        .unwrap_or_else(|| model::VideoFormatOption {
            label: "Best".into(),
            sublabel: "Auto".into(),
            height: 9999,
            fps: None,
            selector: "bestvideo+bestaudio/best".into(),
            estimated_bytes: None,
        })
}

fn apply_config_key(settings: &mut AppSettings, key: &str, value: &str) -> Result<()> {
    match key.trim().to_lowercase().as_str() {
        "download_dir" => {
            let p = PathBuf::from(value);
            std::fs::create_dir_all(&p).context("Failed to create download_dir")?;
            settings.download_dir = p;
        }
        "concurrent_fragments" => {
            let n: u32 = value.parse().context("Expected integer 1..=32")?;
            settings.concurrent_fragments = n.clamp(1, 32);
        }
        "cookies" | "cookies_browser" => {
            settings.cookies_browser = match value.trim().to_lowercase().as_str() {
                "none" => BrowserCookies::None,
                "chrome" => BrowserCookies::Chrome,
                "edge" => BrowserCookies::Edge,
                "firefox" => BrowserCookies::Firefox,
                "brave" => BrowserCookies::Brave,
                _ => return Err(anyhow!("Use none, chrome, edge, firefox, or brave")),
            };
        }
        "theme" => {
            settings.theme = match value.trim().to_lowercase().as_str() {
                "obsidian" => StudioTheme::Obsidian,
                "indigo" | "midnight" | "midnightindigo" => StudioTheme::MidnightIndigo,
                "emerald" | "emeraldnoir" => StudioTheme::EmeraldNoir,
                "crimson" | "crimsonbroadcast" => StudioTheme::CrimsonBroadcast,
                _ => return Err(anyhow!("Use obsidian, indigo, emerald, or crimson")),
            };
        }
        "disk_space_guard" => {
            settings.disk_space_guard = value.parse().context("Expected true or false")?;
        }
        "min_free_space_gb" => {
            settings.min_free_space_gb = value.parse().context("Expected integer GB")?;
        }
        other => {
            return Err(anyhow!("Unknown config key \"{other}\""));
        }
    }
    Ok(())
}

fn classify_error_exit_code(msg: &str) -> u8 {
    let lower = msg.to_lowercase();
    if lower.contains("sign-in cookies")
        || lower.contains("bot check")
        || lower.contains("http 401")
    {
        EXIT_AUTH_REQUIRED
    } else if lower.contains("not installed") {
        EXIT_MISSING_ENGINE
    } else if lower.contains("disk space guard") {
        EXIT_DISK_GUARD
    } else {
        EXIT_FAILURE
    }
}

fn binary_state_json(state: &BinaryState) -> serde_json::Value {
    match state {
        BinaryState::Ready {
            path,
            version,
            source,
        } => json!({
            "status": "ready",
            "version": version,
            "source": source.label(),
            "path": path.to_string_lossy(),
        }),
        BinaryState::Missing => json!({"status": "missing"}),
        BinaryState::Checking => json!({"status": "checking"}),
        BinaryState::Installing { stage, progress } => {
            json!({"status": "installing", "stage": stage, "progress": progress})
        }
        BinaryState::Error(e) => json!({"status": "error", "error": e}),
    }
}

fn print_binary_state(name: &str, state: &BinaryState) {
    match state {
        BinaryState::Ready {
            path,
            version,
            source,
        } => println!(
            "{} {:<8} {}  {:<18}  {}  {}",
            style("│").dim(),
            style(name).bold().white(),
            style("● Ready").green().bold(),
            style(format!("v{version}")).cyan(),
            style(format!("[{}]", source.label())).dim(),
            style(path.display()).dim()
        ),
        BinaryState::Missing => println!(
            "{} {:<8} {}",
            style("│").dim(),
            style(name).bold().white(),
            style("○ Missing").red().bold()
        ),
        BinaryState::Checking => println!(
            "{} {:<8} {}",
            style("│").dim(),
            style(name).bold().white(),
            style("… Checking").dim()
        ),
        BinaryState::Installing { stage, progress } => println!(
            "{} {:<8} {}",
            style("│").dim(),
            style(name).bold().white(),
            style(format!("↓ Installing ({stage} {progress:.0}%)")).yellow()
        ),
        BinaryState::Error(e) => println!(
            "{} {:<8} {}",
            style("│").dim(),
            style(name).bold().white(),
            style(format!("✖ Error: {e}")).red()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dl_alias_and_trim_flags() {
        let cli = Cli::try_parse_from([
            "klipbox-cli",
            "dl",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "-q",
            "1080p",
            "-f",
            "mkv",
            "--start",
            "00:00:10",
            "--end",
            "00:00:30",
            "--vertical",
            "crop",
            "--json",
        ])
        .expect("parse dl command");

        match cli.command {
            Commands::Download(args) => {
                assert_eq!(args.quality, "1080p");
                assert_eq!(args.format.as_deref(), Some("mkv"));
                assert_eq!(args.start.as_deref(), Some("00:00:10"));
                assert_eq!(args.end.as_deref(), Some("00:00:30"));
                assert_eq!(args.vertical, Some(CliVertical::Crop));
                assert!(args.json);
            }
            _ => panic!("expected Download command"),
        }
    }

    #[test]
    fn classifies_exit_codes_accurately() {
        assert_eq!(
            classify_error_exit_code("YouTube bot check triggered."),
            EXIT_AUTH_REQUIRED
        );
        assert_eq!(
            classify_error_exit_code("yt-dlp is not installed."),
            EXIT_MISSING_ENGINE
        );
        assert_eq!(
            classify_error_exit_code("Disk Space Guard: only 1 GB free"),
            EXIT_DISK_GUARD
        );
        assert_eq!(classify_error_exit_code("Network timeout"), EXIT_FAILURE);
    }

    #[test]
    fn finds_builtin_presets_case_insensitively() {
        let settings = AppSettings::default();
        let p = find_preset(&settings, "shorts").expect("find shorts preset");
        assert_eq!(p.vertical_export, VerticalExport::CenterCrop);
    }

    #[test]
    fn config_set_updates_theme_and_concurrency() {
        let mut settings = AppSettings::default();
        apply_config_key(&mut settings, "theme", "emerald").expect("set theme");
        apply_config_key(&mut settings, "concurrent_fragments", "12").expect("set conc");
        assert_eq!(settings.theme, StudioTheme::EmeraldNoir);
        assert_eq!(settings.concurrent_fragments, 12);
    }
}
