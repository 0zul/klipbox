use crate::runtime;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Platform {
    YouTube,
    Twitch,
    Kick,
    Other,
}

impl Platform {
    pub fn detect(raw_url: &str) -> Self {
        let lower = raw_url.trim().to_lowercase();
        if lower.contains("youtube.com") || lower.contains("youtu.be") {
            Platform::YouTube
        } else if lower.contains("twitch.tv") {
            Platform::Twitch
        } else if lower.contains("kick.com") {
            Platform::Kick
        } else {
            Platform::Other
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Platform::YouTube => "YouTube",
            Platform::Twitch => "Twitch VOD",
            Platform::Kick => "Kick VOD",
            Platform::Other => "Web Media",
        }
    }

    pub fn short_tag(&self) -> &'static str {
        match self {
            Platform::YouTube => "YT",
            Platform::Twitch => "TWITCH",
            Platform::Kick => "KICK",
            Platform::Other => "MEDIA",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BrowserCookies {
    #[default]
    None,
    Chrome,
    Edge,
    Firefox,
    Brave,
}

impl BrowserCookies {
    pub const ALL: [BrowserCookies; 5] = [
        BrowserCookies::None,
        BrowserCookies::Chrome,
        BrowserCookies::Edge,
        BrowserCookies::Firefox,
        BrowserCookies::Brave,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            BrowserCookies::None => "Off",
            BrowserCookies::Chrome => "Chrome",
            BrowserCookies::Edge => "Edge",
            BrowserCookies::Firefox => "Firefox",
            BrowserCookies::Brave => "Brave",
        }
    }

    pub fn yt_dlp_arg(&self) -> Option<&'static str> {
        match self {
            BrowserCookies::None => None,
            BrowserCookies::Chrome => Some("chrome"),
            BrowserCookies::Edge => Some("edge"),
            BrowserCookies::Firefox => Some("firefox"),
            BrowserCookies::Brave => Some("brave"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaMode {
    Video,
    Audio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoContainer {
    Mp4,
    Mkv,
    Webm,
}

impl VideoContainer {
    pub const ALL: [VideoContainer; 3] = [
        VideoContainer::Mp4,
        VideoContainer::Mkv,
        VideoContainer::Webm,
    ];

    pub fn ext(&self) -> &'static str {
        match self {
            VideoContainer::Mp4 => "mp4",
            VideoContainer::Mkv => "mkv",
            VideoContainer::Webm => "webm",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            VideoContainer::Mp4 => "MP4",
            VideoContainer::Mkv => "MKV",
            VideoContainer::Webm => "WebM",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioFormat {
    Mp3,
    Flac,
    Opus,
    M4a,
}

impl AudioFormat {
    pub const ALL: [AudioFormat; 4] = [
        AudioFormat::Mp3,
        AudioFormat::Flac,
        AudioFormat::Opus,
        AudioFormat::M4a,
    ];

    pub fn ext(&self) -> &'static str {
        match self {
            AudioFormat::Mp3 => "mp3",
            AudioFormat::Flac => "flac",
            AudioFormat::Opus => "opus",
            AudioFormat::M4a => "m4a",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            AudioFormat::Mp3 => "MP3",
            AudioFormat::Flac => "FLAC",
            AudioFormat::Opus => "OPUS",
            AudioFormat::M4a => "M4A",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            AudioFormat::Mp3 => "320k universal",
            AudioFormat::Flac => "Lossless",
            AudioFormat::Opus => "High efficiency",
            AudioFormat::M4a => "AAC studio",
        }
    }

    pub fn estimated_kbps(&self) -> f64 {
        match self {
            AudioFormat::Mp3 => 320.0,
            AudioFormat::Flac => 900.0,
            AudioFormat::Opus => 160.0,
            AudioFormat::M4a => 256.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormatOption {
    pub label: String,
    pub sublabel: String,
    pub height: u32,
    pub fps: Option<u32>,
    pub selector: String,
    pub estimated_bytes: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LiveStatus {
    #[default]
    NotLive,
    IsLive,
    IsUpcoming,
    PostLive,
    WasLive,
}

impl LiveStatus {
    pub fn from_yt_dlp(raw: Option<&str>, is_live: bool, was_live: bool) -> Self {
        match raw.map(|s| s.trim().to_lowercase()).as_deref() {
            Some("is_live") => LiveStatus::IsLive,
            Some("is_upcoming") => LiveStatus::IsUpcoming,
            Some("post_live") => LiveStatus::PostLive,
            Some("was_live") => LiveStatus::WasLive,
            Some("not_live") => LiveStatus::NotLive,
            _ => {
                if is_live {
                    LiveStatus::IsLive
                } else if was_live {
                    LiveStatus::WasLive
                } else {
                    LiveStatus::NotLive
                }
            }
        }
    }

    pub fn badge_label(self) -> Option<&'static str> {
        match self {
            LiveStatus::NotLive => None,
            LiveStatus::IsLive => Some("LIVE STREAM"),
            LiveStatus::IsUpcoming => Some("UPCOMING"),
            LiveStatus::PostLive => Some("POST-LIVE · PROCESSING"),
            LiveStatus::WasLive => Some("WAS LIVE · VOD"),
        }
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct MediaInfo {
    pub id: String,
    pub url: String,
    pub platform: Platform,
    pub title: String,
    pub uploader: String,
    pub duration_secs: Option<u64>,
    pub view_count: Option<u64>,
    pub upload_date: Option<String>,
    pub thumbnail_url: Option<String>,
    pub thumbnail_path: Option<PathBuf>,
    pub is_live: bool,
    pub live_status: LiveStatus,
    pub best_audio_bytes: Option<u64>,
    pub video_formats: Vec<VideoFormatOption>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrimRange {
    pub enabled: bool,
    pub start_secs: u64,
    pub end_secs: u64,
    #[serde(default)]
    pub exact_cut: bool,
}

impl TrimRange {
    pub fn clip_duration(&self) -> u64 {
        self.end_secs.saturating_sub(self.start_secs)
    }

    pub fn yt_dlp_section(&self) -> Option<String> {
        if !self.enabled || self.end_secs <= self.start_secs {
            return None;
        }
        Some(format!(
            "*{}-{}",
            format_hms(self.start_secs),
            format_hms(self.end_secs)
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum VerticalExport {
    #[default]
    Off,
    CenterCrop,
    BlurFit,
}

impl VerticalExport {
    pub const ALL: [VerticalExport; 3] = [
        VerticalExport::Off,
        VerticalExport::CenterCrop,
        VerticalExport::BlurFit,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            VerticalExport::Off => "Original",
            VerticalExport::CenterCrop => "9:16 Crop",
            VerticalExport::BlurFit => "9:16 Blur Fit",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            VerticalExport::Off => "Keep source aspect ratio",
            VerticalExport::CenterCrop => "Center-cropped 1080×1920",
            VerticalExport::BlurFit => "Full frame + blurred backdrop",
        }
    }

    pub fn is_enabled(&self) -> bool {
        *self != VerticalExport::Off
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadStatus {
    Queued,
    Downloading,
    Paused,
    PostProcessing,
    Completed,
    Failed(String),
    Cancelled,
}

impl DownloadStatus {
    pub fn is_active(&self) -> bool {
        matches!(
            self,
            DownloadStatus::Queued
                | DownloadStatus::Downloading
                | DownloadStatus::Paused
                | DownloadStatus::PostProcessing
        )
    }

    pub fn is_running(&self) -> bool {
        matches!(
            self,
            DownloadStatus::Queued | DownloadStatus::Downloading | DownloadStatus::PostProcessing
        )
    }

    pub fn label(&self) -> &'static str {
        match self {
            DownloadStatus::Queued => "Queued",
            DownloadStatus::Downloading => "Downloading",
            DownloadStatus::Paused => "Paused",
            DownloadStatus::PostProcessing => "Muxing / Converting",
            DownloadStatus::Completed => "Completed",
            DownloadStatus::Failed(_) => "Failed",
            DownloadStatus::Cancelled => "Cancelled",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FilenameTemplate {
    #[default]
    TitleOnly,
    CreatorTitle,
    DateTitle,
    DateCreatorTitleQuality,
    Custom,
}

impl FilenameTemplate {
    pub const ALL: [FilenameTemplate; 5] = [
        FilenameTemplate::TitleOnly,
        FilenameTemplate::CreatorTitle,
        FilenameTemplate::DateTitle,
        FilenameTemplate::DateCreatorTitleQuality,
        FilenameTemplate::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FilenameTemplate::TitleOnly => "Title Only",
            FilenameTemplate::CreatorTitle => "Creator - Title",
            FilenameTemplate::DateTitle => "Date - Title",
            FilenameTemplate::DateCreatorTitleQuality => "Date - Creator - Title [Quality]",
            FilenameTemplate::Custom => "Custom Template",
        }
    }

    pub fn yt_dlp_stem(self, custom: &str) -> String {
        match self {
            FilenameTemplate::TitleOnly => "%(title)s".to_string(),
            FilenameTemplate::CreatorTitle => "%(uploader)s - %(title)s".to_string(),
            FilenameTemplate::DateTitle => "%(upload_date)s - %(title)s".to_string(),
            FilenameTemplate::DateCreatorTitleQuality => {
                "%(upload_date)s - %(uploader)s - %(title)s [%(height)sp]".to_string()
            }
            FilenameTemplate::Custom => {
                let trimmed = custom.trim();
                if trimmed.is_empty() {
                    "%(title)s".to_string()
                } else {
                    trimmed
                        .strip_suffix(".%(ext)s")
                        .unwrap_or(trimmed)
                        .to_string()
                }
            }
        }
    }

    pub fn preview(self, custom: &str) -> String {
        let stem = self.yt_dlp_stem(custom);
        let rendered = stem
            .replace("%(title)s", "Stream Highlights")
            .replace("%(uploader)s", "Creator")
            .replace("%(upload_date)s", "20261223")
            .replace("%(height)sp", "1080p")
            .replace("%(height)s", "1080")
            .replace("%(id)s", "dQw4w9WgXcQ");
        format!("{rendered}.mp4")
    }
}

pub fn resolve_filename_template(
    template: FilenameTemplate,
    custom: &str,
    trimmed: bool,
) -> String {
    let stem = template.yt_dlp_stem(custom);
    if trimmed {
        format!("{stem} [%(section_start)s-%(section_end)s].%(ext)s")
    } else {
        format!("{stem}.%(ext)s")
    }
}

fn default_custom_filename_template() -> String {
    "%(uploader)s - %(title)s [%(height)sp]".to_string()
}

fn default_job_filename_template() -> String {
    "%(title)s.%(ext)s".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct DownloadJob {
    pub id: Uuid,
    pub url: String,
    pub platform: Platform,
    pub title: String,
    pub uploader: String,
    pub thumbnail_path: Option<PathBuf>,
    pub mode: MediaMode,
    pub video_container: VideoContainer,
    pub audio_format: AudioFormat,
    pub quality_label: String,
    pub format_selector: String,
    pub trim: Option<TrimRange>,
    pub duration_secs: Option<u64>,
    pub output_dir: PathBuf,
    pub staging_dir: PathBuf,
    pub output_path: Option<PathBuf>,
    #[serde(default)]
    pub tracked_files: Vec<PathBuf>,
    pub embed_thumbnail: bool,
    pub embed_metadata: bool,
    #[serde(default = "default_concurrent_fragments")]
    pub concurrent_fragments: u32,
    #[serde(default)]
    pub cookies_browser: BrowserCookies,
    #[serde(default)]
    pub vertical_export: VerticalExport,
    #[serde(default)]
    pub is_live: bool,
    #[serde(default)]
    pub live_status: LiveStatus,
    #[serde(default = "default_job_filename_template")]
    pub filename_template: String,
    pub progress: f32,
    pub speed: String,
    pub eta: String,
    pub total_size: String,
    pub status: DownloadStatus,
    pub created_at: DateTime<Utc>,
}

impl DownloadJob {
    /// Returns the 32-character unique hex ID for this download job.
    pub fn staging_id(id: Uuid) -> String {
        id.simple().to_string()
    }

    pub fn format_badge(&self) -> String {
        match self.mode {
            MediaMode::Video => {
                if self.vertical_export.is_enabled() {
                    format!(
                        "{} · {} · {}",
                        self.quality_label,
                        self.video_container.label(),
                        self.vertical_export.label()
                    )
                } else {
                    format!("{} · {}", self.quality_label, self.video_container.label())
                }
            }
            MediaMode::Audio => format!("Audio · {}", self.audio_format.label()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: Uuid,
    pub url: String,
    pub platform: Platform,
    pub title: String,
    pub uploader: String,
    pub format_badge: String,
    pub trim_label: Option<String>,
    pub output_path: Option<PathBuf>,
    pub output_dir: PathBuf,
    pub completed_at: DateTime<Utc>,
}

impl HistoryEntry {
    pub fn from_job(job: &DownloadJob) -> Self {
        let trim_label = job.trim.and_then(|t| {
            if t.enabled && t.end_secs > t.start_secs {
                Some(format!(
                    "{} - {}",
                    format_hms(t.start_secs),
                    format_hms(t.end_secs)
                ))
            } else {
                None
            }
        });
        Self {
            id: job.id,
            url: job.url.clone(),
            platform: job.platform,
            title: job.title.clone(),
            uploader: job.uploader.clone(),
            format_badge: job.format_badge(),
            trim_label,
            output_path: job.output_path.clone(),
            output_dir: job.output_dir.clone(),
            completed_at: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StudioTheme {
    #[default]
    Obsidian,
    MidnightIndigo,
    EmeraldNoir,
    CrimsonBroadcast,
}

impl StudioTheme {
    pub const ALL: [StudioTheme; 4] = [
        StudioTheme::Obsidian,
        StudioTheme::MidnightIndigo,
        StudioTheme::EmeraldNoir,
        StudioTheme::CrimsonBroadcast,
    ];

    pub fn label(self) -> &'static str {
        match self {
            StudioTheme::Obsidian => "Obsidian Studio",
            StudioTheme::MidnightIndigo => "Midnight Indigo",
            StudioTheme::EmeraldNoir => "Emerald Noir",
            StudioTheme::CrimsonBroadcast => "Crimson Broadcast",
        }
    }

    pub fn tagline(self) -> &'static str {
        match self {
            StudioTheme::Obsidian => "Matte charcoal & electric coral",
            StudioTheme::MidnightIndigo => "Deep slate navy & vibrant indigo",
            StudioTheme::EmeraldNoir => "Carbon noir & studio emerald",
            StudioTheme::CrimsonBroadcast => "Dark studio plum & broadcast crimson",
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            StudioTheme::Obsidian => 0,
            StudioTheme::MidnightIndigo => 1,
            StudioTheme::EmeraldNoir => 2,
            StudioTheme::CrimsonBroadcast => 3,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => StudioTheme::MidnightIndigo,
            2 => StudioTheme::EmeraldNoir,
            3 => StudioTheme::CrimsonBroadcast,
            _ => StudioTheme::Obsidian,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadPreset {
    pub name: String,
    pub mode: MediaMode,
    pub video_container: VideoContainer,
    pub audio_format: AudioFormat,
    #[serde(default)]
    pub vertical_export: VerticalExport,
    #[serde(default = "default_concurrent_fragments")]
    pub concurrent_fragments: u32,
    #[serde(default = "default_true")]
    pub embed_thumbnail: bool,
    #[serde(default = "default_true")]
    pub embed_metadata: bool,
}

pub fn default_presets() -> Vec<DownloadPreset> {
    vec![
        DownloadPreset {
            name: "1080p Fast (MP4)".into(),
            mode: MediaMode::Video,
            video_container: VideoContainer::Mp4,
            audio_format: AudioFormat::Mp3,
            vertical_export: VerticalExport::Off,
            concurrent_fragments: 8,
            embed_thumbnail: true,
            embed_metadata: true,
        },
        DownloadPreset {
            name: "4K Archive (MKV)".into(),
            mode: MediaMode::Video,
            video_container: VideoContainer::Mkv,
            audio_format: AudioFormat::Flac,
            vertical_export: VerticalExport::Off,
            concurrent_fragments: 12,
            embed_thumbnail: true,
            embed_metadata: true,
        },
        DownloadPreset {
            name: "Shorts / Reels (9:16)".into(),
            mode: MediaMode::Video,
            video_container: VideoContainer::Mp4,
            audio_format: AudioFormat::Mp3,
            vertical_export: VerticalExport::CenterCrop,
            concurrent_fragments: 8,
            embed_thumbnail: false,
            embed_metadata: true,
        },
        DownloadPreset {
            name: "Lossless Audio (FLAC)".into(),
            mode: MediaMode::Audio,
            video_container: VideoContainer::Mp4,
            audio_format: AudioFormat::Flac,
            vertical_export: VerticalExport::Off,
            concurrent_fragments: 8,
            embed_thumbnail: true,
            embed_metadata: true,
        },
    ]
}

fn default_concurrent_fragments() -> u32 {
    8
}

fn default_true() -> bool {
    true
}

fn default_disk_reserve_gb() -> u64 {
    2
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub download_dir: PathBuf,
    pub default_mode: MediaMode,
    pub default_video_container: VideoContainer,
    pub default_audio_format: AudioFormat,
    pub embed_thumbnail: bool,
    pub embed_metadata: bool,
    #[serde(default = "default_concurrent_fragments")]
    pub concurrent_fragments: u32,
    #[serde(default)]
    pub cookies_browser: BrowserCookies,
    #[serde(default = "default_true")]
    pub auto_update_engine: bool,
    #[serde(default = "default_true")]
    pub auto_check_app_updates: bool,
    #[serde(default)]
    pub theme: StudioTheme,
    #[serde(default = "default_true")]
    pub disk_space_guard: bool,
    #[serde(default = "default_disk_reserve_gb")]
    pub min_free_space_gb: u64,
    #[serde(default = "default_true")]
    pub desktop_notifications: bool,
    #[serde(default = "default_true")]
    pub taskbar_progress: bool,
    #[serde(default = "default_true")]
    pub system_tray: bool,
    #[serde(default)]
    pub filename_template: FilenameTemplate,
    #[serde(default = "default_custom_filename_template")]
    pub custom_filename_template: String,
    #[serde(default = "default_presets")]
    pub presets: Vec<DownloadPreset>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            download_dir: runtime::default_download_dir(),
            default_mode: MediaMode::Video,
            default_video_container: VideoContainer::Mp4,
            default_audio_format: AudioFormat::Mp3,
            embed_thumbnail: true,
            embed_metadata: true,
            concurrent_fragments: default_concurrent_fragments(),
            cookies_browser: BrowserCookies::None,
            auto_update_engine: true,
            auto_check_app_updates: true,
            theme: StudioTheme::Obsidian,
            disk_space_guard: true,
            min_free_space_gb: default_disk_reserve_gb(),
            desktop_notifications: true,
            taskbar_progress: true,
            system_tray: true,
            filename_template: FilenameTemplate::TitleOnly,
            custom_filename_template: default_custom_filename_template(),
            presets: default_presets(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KlipboxBackup {
    pub schema_version: u32,
    pub app_version: String,
    pub exported_at: DateTime<Utc>,
    pub settings: AppSettings,
}

impl KlipboxBackup {
    pub const CURRENT_SCHEMA: u32 = 1;

    pub fn from_settings(settings: &AppSettings) -> Self {
        Self {
            schema_version: Self::CURRENT_SCHEMA,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            exported_at: Utc::now(),
            settings: settings.clone(),
        }
    }

    pub fn export_to_file(settings: &AppSettings, path: &std::path::Path) -> anyhow::Result<()> {
        let backup = Self::from_settings(settings);
        let json = serde_json::to_string_pretty(&backup)?;
        std::fs::write(path, json)?;
        Ok(())
    }

    pub fn import_from_file(path: &std::path::Path) -> anyhow::Result<AppSettings> {
        let raw = std::fs::read_to_string(path)?;
        if let Ok(backup) = serde_json::from_str::<KlipboxBackup>(&raw) {
            if backup.schema_version == 0 || backup.schema_version > Self::CURRENT_SCHEMA {
                anyhow::bail!(
                    "Unsupported backup schema version {}",
                    backup.schema_version
                );
            }
            return Ok(backup.settings);
        }
        // Fallback: allow importing a raw settings.json file directly
        let settings = serde_json::from_str::<AppSettings>(&raw)
            .map_err(|e| anyhow::anyhow!("Invalid Klipbox backup file: {e}"))?;
        Ok(settings)
    }
}

impl AppSettings {
    pub fn load() -> Self {
        let path = runtime::settings_path();
        if let Ok(raw) = std::fs::read_to_string(&path)
            && let Ok(settings) = serde_json::from_str::<AppSettings>(&raw)
        {
            return settings;
        }
        Self::default()
    }

    pub fn save(&self) {
        let path = runtime::settings_path();
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}

pub fn load_history() -> Vec<HistoryEntry> {
    let path = runtime::history_path();
    if let Ok(raw) = std::fs::read_to_string(&path)
        && let Ok(list) = serde_json::from_str::<Vec<HistoryEntry>>(&raw)
    {
        return list;
    }
    Vec::new()
}

pub fn save_history(entries: &[HistoryEntry]) {
    let path = runtime::history_path();
    if let Ok(json) = serde_json::to_string_pretty(entries) {
        let _ = std::fs::write(path, json);
    }
}

/// Loads persisted download queue jobs from `%APPDATA%\klipbox\queue.json`.
/// Any jobs that were actively running when the app closed are normalized to
/// `Paused` so the user can resume them cleanly from their staging folders.
pub fn load_queue() -> Vec<DownloadJob> {
    let path = runtime::queue_path();
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let Ok(mut jobs) = serde_json::from_str::<Vec<DownloadJob>>(&raw) else {
        return Vec::new();
    };
    for job in &mut jobs {
        if job.status.is_running() {
            job.status = DownloadStatus::Paused;
            job.speed = "Paused".into();
            job.eta = "—".into();
        }
    }
    jobs
}

pub fn save_queue(jobs: &[DownloadJob]) {
    let path = runtime::queue_path();
    let Ok(json) = serde_json::to_string_pretty(jobs) else {
        return;
    };
    let tmp_path = path.with_extension("json.tmp");
    if std::fs::write(&tmp_path, &json).is_ok() {
        if std::fs::rename(&tmp_path, &path).is_ok() {
            return;
        }
        let _ = std::fs::remove_file(&tmp_path);
    }
    let _ = std::fs::write(path, json);
}

/// Format seconds as `HH:MM:SS` (always 3 segments for clean timestamp inputs).
pub fn format_hms(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

/// Format seconds compactly (`MM:SS` under 1h, `H:MM:SS` over 1h).
pub fn format_duration_compact(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Parse `SS`, `MM:SS`, or `HH:MM:SS` into total seconds.
pub fn parse_timestamp(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    match parts.len() {
        1 => parts[0].parse::<u64>().ok(),
        2 => {
            let m = parts[0].parse::<u64>().ok()?;
            let s = parts[1].parse::<u64>().ok()?;
            Some(m * 60 + s)
        }
        3 => {
            let h = parts[0].parse::<u64>().ok()?;
            let m = parts[1].parse::<u64>().ok()?;
            let s = parts[2].parse::<u64>().ok()?;
            Some(h * 3600 + m * 60 + s)
        }
        _ => None,
    }
}

pub fn format_bytes(bytes: u64) -> String {
    format!("~{}", format_bytes_exact(bytes))
}

pub fn format_bytes_exact(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn format_speed(bytes_per_sec: f64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    if bytes_per_sec <= 0.0 || !bytes_per_sec.is_finite() {
        return "—".into();
    }
    if bytes_per_sec >= GB {
        format!("{:.2} GB/s", bytes_per_sec / GB)
    } else if bytes_per_sec >= MB {
        format!("{:.2} MB/s", bytes_per_sec / MB)
    } else if bytes_per_sec >= KB {
        format!("{:.0} KB/s", bytes_per_sec / KB)
    } else {
        format!("{:.0} B/s", bytes_per_sec)
    }
}

/// Formats remaining seconds into human-readable form (e.g. `1h 12m`, `5m 30s`, `42s`).
pub fn format_eta_human(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        if m > 0 {
            format!("{h}h {m}m")
        } else {
            format!("{h}h")
        }
    } else if m > 0 {
        if s > 0 {
            format!("{m}m {s}s")
        } else {
            format!("{m}m")
        }
    } else {
        format!("{s}s")
    }
}

/// Parses size strings like `51712KiB`, `12.5MiB`, `1.2GB`, `400KB` into bytes.
pub fn parse_size_to_bytes(raw: &str) -> Option<u64> {
    let s = raw.trim().trim_start_matches('~');
    if s.is_empty() {
        return None;
    }
    let split_idx = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());
    let num: f64 = s[..split_idx].parse().ok()?;
    let unit = s[split_idx..].trim().to_lowercase();
    let mult = match unit.as_str() {
        "" | "b" => 1.0,
        "kb" | "kib" | "k" => 1024.0,
        "mb" | "mib" | "m" => 1024.0 * 1024.0,
        "gb" | "gib" | "g" => 1024.0 * 1024.0 * 1024.0,
        "tb" | "tib" | "t" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((num * mult).round() as u64)
}

/// Proportionally scales a full-duration byte estimate when VOD trimming is active.
pub fn scale_bytes_for_trim(
    full_bytes: u64,
    total_dur: Option<u64>,
    trim: Option<TrimRange>,
) -> u64 {
    if let (Some(total), Some(range)) = (total_dur, trim)
        && total > 0
        && range.enabled
        && range.end_secs > range.start_secs
    {
        let ratio = (range.clip_duration() as f64 / total as f64).clamp(0.0, 1.0);
        return (full_bytes as f64 * ratio).round() as u64;
    }
    full_bytes
}

pub fn format_views(views: u64) -> String {
    if views >= 1_000_000_000 {
        format!("{:.1}B views", views as f64 / 1_000_000_000.0)
    } else if views >= 1_000_000 {
        format!("{:.1}M views", views as f64 / 1_000_000.0)
    } else if views >= 1_000 {
        format!("{:.1}K views", views as f64 / 1_000.0)
    } else {
        format!("{views} views")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_supported_platforms() {
        assert_eq!(
            Platform::detect("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            Platform::YouTube
        );
        assert_eq!(Platform::detect("https://youtu.be/abc123"), Platform::YouTube);
        assert_eq!(
            Platform::detect("https://www.twitch.tv/videos/123456789"),
            Platform::Twitch
        );
        assert_eq!(
            Platform::detect("https://kick.com/video/abcdef-1234"),
            Platform::Kick
        );
        assert_eq!(Platform::detect("https://example.com/v"), Platform::Other);
    }

    #[test]
    fn parses_and_formats_timestamps() {
        assert_eq!(parse_timestamp("45"), Some(45));
        assert_eq!(parse_timestamp("02:30"), Some(150));
        assert_eq!(parse_timestamp("01:02:03"), Some(3723));
        assert_eq!(format_hms(3723), "01:02:03");
        assert_eq!(format_duration_compact(150), "02:30");
        assert_eq!(format_duration_compact(3723), "1:02:03");
    }

    #[test]
    fn builds_yt_dlp_trim_section() {
        let r = TrimRange {
            enabled: true,
            start_secs: 90,
            end_secs: 300,
            exact_cut: false,
        };
        assert_eq!(r.yt_dlp_section().as_deref(), Some("*00:01:30-00:05:00"));
        assert_eq!(r.clip_duration(), 210);
    }

    #[test]
    fn formats_and_scales_estimated_size() {
        assert_eq!(format_bytes(512 * 1024), "~512 KB");
        assert_eq!(format_bytes(150 * 1024 * 1024), "~150.0 MB");
        assert_eq!(format_bytes(2_684_354_560), "~2.50 GB");

        let trim = TrimRange {
            enabled: true,
            start_secs: 0,
            end_secs: 600,
            exact_cut: false,
        };
        assert_eq!(
            scale_bytes_for_trim(1_000_000_000, Some(3600), Some(trim)),
            166_666_667
        );
    }

    #[test]
    fn parses_kib_and_formats_speed_and_eta() {
        assert_eq!(parse_size_to_bytes("51712KiB"), Some(51712 * 1024));
        assert_eq!(format_bytes_exact(51712 * 1024), "50.5 MB");
        assert_eq!(format_speed(6.5 * 1024.0 * 1024.0), "6.50 MB/s");
        assert_eq!(format_eta_human(45), "45s");
        assert_eq!(format_eta_human(98), "1m 38s");
        assert_eq!(format_eta_human(4380), "1h 13m");
    }

    #[test]
    fn parses_yt_dlp_live_status() {
        assert_eq!(
            LiveStatus::from_yt_dlp(Some("post_live"), false, true),
            LiveStatus::PostLive
        );
        assert_eq!(
            LiveStatus::from_yt_dlp(Some("was_live"), false, true),
            LiveStatus::WasLive
        );
        assert_eq!(
            LiveStatus::from_yt_dlp(Some("is_live"), true, false),
            LiveStatus::IsLive
        );
        assert_eq!(
            LiveStatus::from_yt_dlp(Some("is_upcoming"), false, false),
            LiveStatus::IsUpcoming
        );
        assert_eq!(
            LiveStatus::from_yt_dlp(None, false, true),
            LiveStatus::WasLive
        );
        assert_eq!(
            LiveStatus::from_yt_dlp(Some("not_live"), false, false),
            LiveStatus::NotLive
        );
    }

    #[test]
    fn studio_theme_round_trips_and_backup_exports_imports() {
        for theme in StudioTheme::ALL {
            assert_eq!(StudioTheme::from_u8(theme.to_u8()), theme);
        }

        let mut settings = AppSettings::default();
        settings.theme = StudioTheme::MidnightIndigo;
        settings.min_free_space_gb = 5;
        settings.concurrent_fragments = 12;

        let tmp = std::env::temp_dir().join(format!("klipbox_backup_test_{}.json", Uuid::new_v4()));
        KlipboxBackup::export_to_file(&settings, &tmp).expect("export backup");
        let restored = KlipboxBackup::import_from_file(&tmp).expect("import backup");
        let _ = std::fs::remove_file(&tmp);

        assert_eq!(restored.theme, StudioTheme::MidnightIndigo);
        assert_eq!(restored.min_free_space_gb, 5);
        assert_eq!(restored.concurrent_fragments, 12);
        assert_eq!(restored.presets.len(), settings.presets.len());
    }

    #[test]
    fn resolves_filename_templates_with_and_without_trim() {
        assert_eq!(
            resolve_filename_template(FilenameTemplate::TitleOnly, "", false),
            "%(title)s.%(ext)s"
        );
        assert_eq!(
            resolve_filename_template(FilenameTemplate::CreatorTitle, "", true),
            "%(uploader)s - %(title)s [%(section_start)s-%(section_end)s].%(ext)s"
        );
        assert_eq!(
            resolve_filename_template(FilenameTemplate::Custom, "%(id)s-%(title)s.%(ext)s", false),
            "%(id)s-%(title)s.%(ext)s"
        );
        assert_eq!(
            resolve_filename_template(FilenameTemplate::Custom, "   ", false),
            "%(title)s.%(ext)s"
        );
    }
}
