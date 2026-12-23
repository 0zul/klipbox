pub mod history;
pub mod queue;
pub mod settings;
pub mod studio;

use crate::binaries::{self, BinaryState, BinaryToolchain};
use crate::disk;
use crate::engine::{self, ControlSignal, DownloadEvent};
use crate::logger;
use crate::model::{
    self, AppSettings, AudioFormat, DownloadJob, DownloadPreset, DownloadStatus, HistoryEntry,
    KlipboxBackup, MediaInfo, MediaMode, Platform, StudioTheme, TrimRange, VerticalExport,
    VideoContainer,
};
use crate::os_integration::{self, TaskbarState, TrayAction};
use crate::runtime;
use crate::theme::{self, Palette, STUDIO_FONT, platform_border, platform_tint};
use crate::updater::{self, AppUpdateState};
use chrono::Utc;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{Icon, Sizable as _, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::PathBuf;
use tokio::sync::watch;
use uuid::Uuid;

const KLIPBOX_LOGO_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M8 7H6a3 3 0 0 0-3 3v8a3 3 0 0 0 3 3h12a3 3 0 0 0 3-3v-8a3 3 0 0 0-3-3h-2"/><polygon points="10,4 16,8 10,12" fill="currentColor" stroke="none"/><path d="M9 14.5l3 3 3-3"/></svg>"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Studio,
    Queue,
    History,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutTier {
    Compact,
    Standard,
    Wide,
}

impl LayoutTier {
    pub fn from_window(window: &Window) -> Self {
        let width = window.viewport_size().width;
        if width < px(900.) {
            LayoutTier::Compact
        } else if width < px(1360.) {
            LayoutTier::Standard
        } else {
            LayoutTier::Wide
        }
    }

    pub fn is_compact(self) -> bool {
        self == LayoutTier::Compact
    }

    pub fn is_wide(self) -> bool {
        self == LayoutTier::Wide
    }
}

pub struct KlipboxApp {
    pub active_tab: NavTab,
    pub settings: AppSettings,
    pub toolchain: BinaryToolchain,

    // Studio state
    pub url_input: Entity<InputState>,
    pub detected_platform: Platform,
    pub is_analyzing: bool,
    pub analyze_error: Option<String>,
    pub media_info: Option<MediaInfo>,

    pub media_mode: MediaMode,
    pub video_container: VideoContainer,
    pub audio_format: AudioFormat,
    pub vertical_export: VerticalExport,
    pub selected_format_idx: usize,

    // VOD Trimmer state
    pub trim_enabled: bool,
    pub trim_exact_cut: bool,
    pub trim_start_input: Entity<InputState>,
    pub trim_end_input: Entity<InputState>,

    // Settings state
    pub download_dir_input: Entity<InputState>,
    pub custom_filename_input: Entity<InputState>,

    // Queue & History
    pub jobs: Vec<DownloadJob>,
    pub control_senders: HashMap<Uuid, watch::Sender<ControlSignal>>,
    pub history: Vec<HistoryEntry>,
    last_queue_save: std::time::Instant,

    // Updates & transient status banner
    pub app_update: AppUpdateState,
    pub engine_update_checking: bool,
    pub status_banner: Option<(String, bool)>,

    _subscriptions: Vec<Subscription>,
}

impl KlipboxApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = AppSettings::load();
        let history = model::load_history();
        let jobs = model::load_queue();

        // Protect staging folders of any persisted paused/active jobs, then sweep orphan temp dirs
        let protected_staging: HashSet<OsString> = jobs
            .iter()
            .filter(|j| j.status.is_active())
            .filter_map(|j| j.staging_dir.file_name().map(|n| n.to_os_string()))
            .collect();
        if !jobs.is_empty() {
            logger::info(
                "Queue",
                format!("Restored {} persisted job(s) from queue.json", jobs.len()),
            );
        }
        runtime::rt().spawn_blocking(move || {
            engine::sweep_orphan_staging_dirs(&protected_staging);
        });

        let url_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Paste a YouTube video, Twitch VOD, or Kick VOD URL...")
        });
        let trim_start_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("00:00:00");
            s.set_value("00:00:00", window, cx);
            s
        });
        let trim_end_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("00:05:00");
            s.set_value("00:00:00", window, cx);
            s
        });
        let download_dir_str = settings.download_dir.to_string_lossy().to_string();
        let download_dir_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("Download folder path...");
            s.set_value(download_dir_str, window, cx);
            s
        });
        let custom_tmpl_str = settings.custom_filename_template.clone();
        let custom_filename_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx)
                .placeholder("%(uploader)s - %(title)s [%(height)sp]");
            s.set_value(custom_tmpl_str, window, cx);
            s
        });

        let mut subscriptions = Vec::new();
        subscriptions.push(cx.subscribe_in(
            &url_input,
            window,
            |this, state, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let val = state.read(cx).value().to_string();
                    this.detected_platform = Platform::detect(&val);
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.analyze_current_url(window, cx);
                }
                _ => {}
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &trim_start_input,
            window,
            |_this, _state, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &trim_end_input,
            window,
            |_this, _state, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            },
        ));

        subscriptions.push(cx.on_app_quit(|this, _cx| {
            let mut snapshot = this.jobs.clone();
            for job in &mut snapshot {
                if job.status.is_running() {
                    job.status = DownloadStatus::Paused;
                    job.speed = "Paused".into();
                    job.eta = "—".into();
                }
            }
            model::save_queue(&snapshot);
            os_integration::set_taskbar_progress(TaskbarState::None);
            os_integration::shutdown_system_tray();
            async {}
        }));

        let mut tray_rx = os_integration::init_system_tray(settings.system_tray);
        cx.spawn(async move |this, cx| {
            while let Some(action) = tray_rx.recv().await {
                let _ = this.update(cx, |this, cx| match action {
                    TrayAction::ShowWindow => {
                        os_integration::show_main_window_from_tray();
                        cx.notify();
                    }
                    TrayAction::HideWindow => {
                        os_integration::hide_main_window_to_tray();
                    }
                    TrayAction::PauseAll => {
                        this.pause_all_jobs(cx);
                    }
                    TrayAction::ResumeAll => {
                        this.resume_all_jobs(cx);
                    }
                    TrayAction::Quit => {
                        cx.quit();
                    }
                });
            }
        })
        .detach();

        let app = Self {
            active_tab: NavTab::Studio,
            media_mode: settings.default_mode,
            video_container: settings.default_video_container,
            audio_format: settings.default_audio_format,
            vertical_export: VerticalExport::Off,
            settings,
            toolchain: BinaryToolchain::default(),
            url_input,
            detected_platform: Platform::Other,
            is_analyzing: false,
            analyze_error: None,
            media_info: None,
            selected_format_idx: 0,
            trim_enabled: false,
            trim_exact_cut: false,
            trim_start_input,
            trim_end_input,
            download_dir_input,
            custom_filename_input,
            jobs,
            control_senders: HashMap::new(),
            history,
            last_queue_save: std::time::Instant::now(),
            app_update: AppUpdateState::Idle,
            engine_update_checking: false,
            status_banner: None,
            _subscriptions: subscriptions,
        };

        // Kick off toolchain detection at startup, followed by optional auto-updates
        let auto_engine = app.settings.auto_update_engine;
        let auto_app = app.settings.auto_check_app_updates;
        cx.spawn(async move |this, cx| {
            let tc = runtime::rt()
                .spawn(binaries::detect_toolchain())
                .await
                .unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.toolchain = tc;
                cx.notify();
                if auto_engine {
                    this.check_and_update_engine(true, cx);
                }
                if auto_app {
                    this.check_for_app_update(true, cx);
                }
            });
        })
        .detach();

        app
    }

    pub fn rescan_toolchain(&mut self, cx: &mut Context<Self>) {
        self.toolchain = BinaryToolchain::default();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let tc = runtime::rt()
                .spawn(binaries::detect_toolchain())
                .await
                .unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.toolchain = tc;
                this.status_banner = Some(("Engine scan complete.".into(), false));
                cx.notify();
            });
        })
        .detach();
    }

    /// Checks latest `yt-dlp`, `ffmpeg`, and `aria2c` releases concurrently and
    /// auto-updates Klipbox-managed binaries when newer versions are available.
    pub fn check_and_update_engine(&mut self, silent: bool, cx: &mut Context<Self>) {
        if self.engine_update_checking {
            return;
        }
        self.engine_update_checking = true;

        let yt_ver = self.toolchain.yt_dlp.version().map(|s| s.to_string());
        let yt_managed = self.toolchain.yt_dlp.is_managed();
        let yt_missing = matches!(self.toolchain.yt_dlp, BinaryState::Missing);

        let ff_ver = self.toolchain.ffmpeg.version().map(|s| s.to_string());
        let ff_managed = self.toolchain.ffmpeg.is_managed();

        let aria_ver = self.toolchain.aria2c.version().map(|s| s.to_string());
        let aria_managed = self.toolchain.aria2c.is_managed();

        cx.notify();

        cx.spawn(async move |this, cx| {
            let (yt_res, ff_res, aria_res) = runtime::rt()
                .spawn(async {
                    tokio::join!(
                        binaries::fetch_latest_yt_dlp_version(),
                        binaries::fetch_latest_ffmpeg_version(),
                        binaries::fetch_latest_aria2_release(),
                    )
                })
                .await
                .unwrap_or_else(|e| {
                    (
                        Err(anyhow::anyhow!(e.to_string())),
                        Err(anyhow::anyhow!(e.to_string())),
                        Err(anyhow::anyhow!(e.to_string())),
                    )
                });

            let _ = this.update(cx, |this, cx| {
                this.engine_update_checking = false;
                let mut updating: Vec<&'static str> = Vec::new();
                let mut status_parts: Vec<String> = Vec::new();

                // 1. yt-dlp
                match yt_res {
                    Ok(latest) => {
                        let newer = match &yt_ver {
                            Some(cur) => updater::is_semver_newer(&latest, cur),
                            None => yt_missing,
                        };
                        if newer && (yt_managed || yt_missing || !silent) {
                            logger::info(
                                "Binaries",
                                format!("Updating yt-dlp ({:?} -> v{latest})", yt_ver),
                            );
                            this.install_yt_dlp(cx);
                            updating.push("yt-dlp");
                        } else {
                            status_parts.push(format!("yt-dlp v{latest}"));
                        }
                    }
                    Err(err) => logger::warn("Binaries", format!("yt-dlp update check failed: {err}")),
                }

                // 2. ffmpeg
                match ff_res {
                    Ok(latest) => {
                        let newer = ff_ver
                            .as_deref()
                            .is_some_and(|cur| updater::is_semver_newer(&latest, cur));
                        if newer && (ff_managed || !silent) {
                            logger::info(
                                "Binaries",
                                format!("Updating ffmpeg ({:?} -> v{latest})", ff_ver),
                            );
                            this.install_ffmpeg(cx);
                            updating.push("ffmpeg");
                        } else {
                            status_parts.push(format!("ffmpeg v{latest}"));
                        }
                    }
                    Err(err) => logger::warn("Binaries", format!("ffmpeg update check failed: {err}")),
                }

                // 3. aria2c (only auto-update if already installed)
                match aria_res {
                    Ok((latest, _)) => {
                        let newer = aria_ver
                            .as_deref()
                            .is_some_and(|cur| updater::is_semver_newer(&latest, cur));
                        if newer && (aria_managed || (!silent && aria_ver.is_some())) {
                            logger::info(
                                "Binaries",
                                format!("Updating aria2c ({:?} -> v{latest})", aria_ver),
                            );
                            this.install_aria2c(cx);
                            updating.push("aria2c");
                        } else if aria_ver.is_some() {
                            status_parts.push(format!("aria2c v{latest}"));
                        }
                    }
                    Err(err) => logger::warn("Binaries", format!("aria2c update check failed: {err}")),
                }

                if !silent {
                    if !updating.is_empty() {
                        this.status_banner = Some((
                            format!("Updating engine binaries: {}...", updating.join(", ")),
                            false,
                        ));
                    } else if !status_parts.is_empty() {
                        this.status_banner = Some((
                            format!("Engine binaries are up to date ({}).", status_parts.join(" · ")),
                            false,
                        ));
                    } else {
                        this.status_banner = Some((
                            "Could not reach update servers. Check your internet connection.".into(),
                            true,
                        ));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn check_for_app_update(&mut self, silent: bool, cx: &mut Context<Self>) {
        if matches!(
            self.app_update,
            AppUpdateState::Checking | AppUpdateState::Downloading { .. }
        ) {
            return;
        }
        if !silent {
            self.app_update = AppUpdateState::Checking;
            cx.notify();
        }

        cx.spawn(async move |this, cx| {
            let res = runtime::rt()
                .spawn(updater::check_app_update(updater::DEFAULT_GITHUB_REPO))
                .await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(Ok(Some(info))) => {
                        this.app_update = AppUpdateState::Available(info);
                    }
                    Ok(Ok(None)) => {
                        this.app_update = if silent {
                            AppUpdateState::Idle
                        } else {
                            AppUpdateState::UpToDate
                        };
                    }
                    Ok(Err(err)) => {
                        logger::warn("Updater", format!("App update check failed: {err}"));
                        if !silent {
                            this.app_update = AppUpdateState::Error(err.to_string());
                        }
                    }
                    Err(err) => {
                        if !silent {
                            this.app_update = AppUpdateState::Error(err.to_string());
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn download_and_install_app_update(&mut self, cx: &mut Context<Self>) {
        let info = match &self.app_update {
            AppUpdateState::Available(info) => info.clone(),
            _ => return,
        };
        if info.asset_url.is_none() {
            updater::open_url(&info.html_url);
            return;
        }

        let version = info.version.clone();
        self.app_update = AppUpdateState::Downloading {
            version: version.clone(),
            stage: "Starting update download...".into(),
            progress: 2.0,
        };
        cx.notify();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(String, f32)>();
        let info_clone = info.clone();
        let handle = runtime::rt().spawn(async move {
            updater::download_app_update(&info_clone, move |stage, progress| {
                let _ = tx.send((stage, progress));
            })
            .await
        });

        cx.spawn(async move |this, cx| {
            while let Some((stage, progress)) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    this.app_update = AppUpdateState::Downloading {
                        version: version.clone(),
                        stage,
                        progress,
                    };
                    cx.notify();
                });
            }
            match handle.await {
                Ok(Ok(path)) => {
                    let launched_installer = updater::launch_downloaded_update(&path);
                    let _ = this.update(cx, |this, cx| {
                        if launched_installer {
                            engine::kill_all_active_processes();
                            cx.quit();
                        } else {
                            this.app_update = AppUpdateState::Available(info);
                            this.status_banner = Some((
                                format!("Update downloaded to {}", path.display()),
                                false,
                            ));
                            cx.notify();
                        }
                    });
                }
                Ok(Err(err)) => {
                    let _ = this.update(cx, |this, cx| {
                        this.app_update = AppUpdateState::Error(err.to_string());
                        cx.notify();
                    });
                }
                Err(err) => {
                    let _ = this.update(cx, |this, cx| {
                        this.app_update = AppUpdateState::Error(err.to_string());
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub fn install_yt_dlp(&mut self, cx: &mut Context<Self>) {
        self.toolchain.yt_dlp = BinaryState::Installing {
            stage: "Starting download...".into(),
            progress: 2.0,
        };
        cx.notify();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(String, f32)>();
        let handle = runtime::rt().spawn(async move {
            binaries::install_yt_dlp(move |stage, progress| {
                let _ = tx.send((stage, progress));
            })
            .await
        });

        cx.spawn(async move |this, cx| {
            while let Some((stage, progress)) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    this.toolchain.yt_dlp = BinaryState::Installing { stage, progress };
                    cx.notify();
                });
            }
            match handle.await {
                Ok(Ok(ready)) => {
                    let _ = this.update(cx, |this, cx| {
                        this.toolchain.yt_dlp = ready;
                        this.status_banner =
                            Some(("yt-dlp installed into Klipbox AppData.".into(), false));
                        cx.notify();
                    });
                }
                Ok(Err(err)) => {
                    let _ = this.update(cx, |this, cx| {
                        this.toolchain.yt_dlp = BinaryState::Error(err.to_string());
                        cx.notify();
                    });
                }
                Err(err) => {
                    let _ = this.update(cx, |this, cx| {
                        this.toolchain.yt_dlp = BinaryState::Error(err.to_string());
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub fn install_ffmpeg(&mut self, cx: &mut Context<Self>) {
        self.toolchain.ffmpeg = BinaryState::Installing {
            stage: "Starting download...".into(),
            progress: 2.0,
        };
        cx.notify();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(String, f32)>();
        let handle = runtime::rt().spawn(async move {
            binaries::install_ffmpeg(move |stage, progress| {
                let _ = tx.send((stage, progress));
            })
            .await
        });

        cx.spawn(async move |this, cx| {
            while let Some((stage, progress)) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    this.toolchain.ffmpeg = BinaryState::Installing { stage, progress };
                    cx.notify();
                });
            }
            match handle.await {
                Ok(Ok(ready)) => {
                    let _ = this.update(cx, |this, cx| {
                        this.toolchain.ffmpeg = ready;
                        this.status_banner =
                            Some(("ffmpeg installed into Klipbox AppData.".into(), false));
                        cx.notify();
                    });
                }
                Ok(Err(err)) => {
                    let _ = this.update(cx, |this, cx| {
                        this.toolchain.ffmpeg = BinaryState::Error(err.to_string());
                        cx.notify();
                    });
                }
                Err(err) => {
                    let _ = this.update(cx, |this, cx| {
                        this.toolchain.ffmpeg = BinaryState::Error(err.to_string());
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub fn install_aria2c(&mut self, cx: &mut Context<Self>) {
        self.toolchain.aria2c = BinaryState::Installing {
            stage: "Starting download...".into(),
            progress: 2.0,
        };
        cx.notify();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(String, f32)>();
        let handle = runtime::rt().spawn(async move {
            binaries::install_aria2c(move |stage, progress| {
                let _ = tx.send((stage, progress));
            })
            .await
        });

        cx.spawn(async move |this, cx| {
            while let Some((stage, progress)) = rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    this.toolchain.aria2c = BinaryState::Installing { stage, progress };
                    cx.notify();
                });
            }
            match handle.await {
                Ok(Ok(ready)) => {
                    let _ = this.update(cx, |this, cx| {
                        this.toolchain.aria2c = ready;
                        this.status_banner =
                            Some(("aria2c installed into Klipbox AppData.".into(), false));
                        cx.notify();
                    });
                }
                Ok(Err(err)) => {
                    let _ = this.update(cx, |this, cx| {
                        this.toolchain.aria2c = BinaryState::Error(err.to_string());
                        cx.notify();
                    });
                }
                Err(err) => {
                    let _ = this.update(cx, |this, cx| {
                        this.toolchain.aria2c = BinaryState::Error(err.to_string());
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub fn paste_and_analyze(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = cx.read_from_clipboard()
            && let Some(text) = item.text()
        {
            let trimmed = text.trim().to_string();
            if !trimmed.is_empty() {
                self.url_input.update(cx, |state, cx| {
                    state.set_value(trimmed.clone(), window, cx);
                });
                self.detected_platform = Platform::detect(&trimmed);
                self.analyze_current_url(window, cx);
            }
        }
    }

    pub fn analyze_current_url(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let url = self.url_input.read(cx).value().trim().to_string();
        if url.is_empty() {
            self.analyze_error = Some("Paste a YouTube, Twitch VOD, or Kick VOD link first.".into());
            cx.notify();
            return;
        }
        if !self.toolchain.yt_dlp.is_ready() {
            self.analyze_error = Some(
                "yt-dlp is not ready yet. Open Settings to install managed binaries.".into(),
            );
            cx.notify();
            return;
        }

        self.is_analyzing = true;
        self.analyze_error = None;
        self.detected_platform = Platform::detect(&url);
        cx.notify();

        let toolchain = self.toolchain.clone();
        let cookies_browser = self.settings.cookies_browser;
        let window_handle = window.window_handle();

        cx.spawn(async move |this, cx| {
            let result = runtime::rt()
                .spawn(engine::fetch_media_info(url, toolchain, cookies_browser))
                .await;

            let _ = window_handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.is_analyzing = false;
                    match result {
                        Ok(Ok(info)) => {
                            let dur = info.duration_secs.unwrap_or(0);
                            this.detected_platform = info.platform;
                            this.selected_format_idx = 0;
                            this.trim_enabled = false;
                            this.trim_start_input.update(cx, |s, cx| {
                                s.set_value(model::format_hms(0), window, cx);
                            });
                            this.trim_end_input.update(cx, |s, cx| {
                                s.set_value(model::format_hms(dur), window, cx);
                            });
                            this.media_info = Some(info);
                            this.analyze_error = None;
                        }
                        Ok(Err(err)) => {
                            this.analyze_error = Some(err.to_string());
                        }
                        Err(err) => {
                            this.analyze_error = Some(format!("Analysis task error: {err}"));
                        }
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    pub fn current_trim_range(&self, cx: &App) -> TrimRange {
        let max_dur = self
            .media_info
            .as_ref()
            .and_then(|m| m.duration_secs)
            .unwrap_or(0);
        let start = model::parse_timestamp(self.trim_start_input.read(cx).value().as_str())
            .unwrap_or(0)
            .min(max_dur);
        let end = model::parse_timestamp(self.trim_end_input.read(cx).value().as_str())
            .unwrap_or(max_dur)
            .min(max_dur);
        TrimRange {
            enabled: self.trim_enabled,
            start_secs: start,
            end_secs: end.max(start),
            exact_cut: self.trim_exact_cut,
        }
    }

    pub fn nudge_trim_start(&mut self, delta: i64, window: &mut Window, cx: &mut Context<Self>) {
        let max_dur = self
            .media_info
            .as_ref()
            .and_then(|m| m.duration_secs)
            .unwrap_or(0);
        let current = self.current_trim_range(cx);
        let next = (current.start_secs as i64 + delta)
            .clamp(0, current.end_secs.min(max_dur) as i64) as u64;
        self.trim_start_input.update(cx, |s, cx| {
            s.set_value(model::format_hms(next), window, cx);
        });
        cx.notify();
    }

    pub fn nudge_trim_end(&mut self, delta: i64, window: &mut Window, cx: &mut Context<Self>) {
        let max_dur = self
            .media_info
            .as_ref()
            .and_then(|m| m.duration_secs)
            .unwrap_or(0);
        let current = self.current_trim_range(cx);
        let next = (current.end_secs as i64 + delta)
            .clamp(current.start_secs as i64, max_dur as i64) as u64;
        self.trim_end_input.update(cx, |s, cx| {
            s.set_value(model::format_hms(next), window, cx);
        });
        cx.notify();
    }

    pub fn reset_trim_full(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let max_dur = self
            .media_info
            .as_ref()
            .and_then(|m| m.duration_secs)
            .unwrap_or(0);
        self.trim_start_input.update(cx, |s, cx| {
            s.set_value(model::format_hms(0), window, cx);
        });
        self.trim_end_input.update(cx, |s, cx| {
            s.set_value(model::format_hms(max_dur), window, cx);
        });
        cx.notify();
    }

    pub fn enqueue_current_media(&mut self, cx: &mut Context<Self>) {
        let Some(info) = self.media_info.clone() else {
            return;
        };
        let format_opt = info
            .video_formats
            .get(self.selected_format_idx)
            .cloned()
            .unwrap_or_else(|| model::VideoFormatOption {
                label: "Best".into(),
                sublabel: "Auto".into(),
                height: 9999,
                fps: None,
                selector: "bestvideo+bestaudio/best".into(),
                estimated_bytes: None,
            });

        let trim = if self.trim_enabled {
            let r = self.current_trim_range(cx);
            if r.end_secs > r.start_secs {
                Some(r)
            } else {
                None
            }
        } else {
            None
        };

        // Disk Space Guard: verify target drive has enough headroom before starting
        if self.settings.disk_space_guard {
            let base_bytes = match self.media_mode {
                MediaMode::Video => format_opt.estimated_bytes,
                MediaMode::Audio => info.best_audio_bytes,
            };
            let est_bytes = base_bytes.map(|b| {
                model::scale_bytes_for_trim(b, info.duration_secs, trim)
            });
            if let Some(check) = disk::check_download_space(
                &self.settings.download_dir,
                est_bytes,
                self.settings.min_free_space_gb,
            ) && !check.allowed
            {
                let msg = format!(
                    "Disk Space Guard: only {} free in {}, need at least {}. Free up space or adjust reserve in Settings.",
                    model::format_bytes_exact(check.available_bytes),
                    self.settings.download_dir.display(),
                    model::format_bytes_exact(check.required_bytes),
                );
                logger::warn("DiskGuard", &msg);
                self.analyze_error = Some(msg.clone());
                self.status_banner = Some((msg, true));
                cx.notify();
                return;
            }
        }

        let job_id = Uuid::new_v4();
        let staging_id = DownloadJob::staging_id(job_id);
        let staging_dir = runtime::job_temp_dir(&staging_id);

        let job = DownloadJob {
            id: job_id,
            url: info.url,
            platform: info.platform,
            title: info.title,
            uploader: info.uploader,
            thumbnail_path: info.thumbnail_path,
            mode: self.media_mode,
            video_container: self.video_container,
            audio_format: self.audio_format,
            quality_label: format_opt.label,
            format_selector: format_opt.selector,
            trim,
            duration_secs: info.duration_secs,
            output_dir: self.settings.download_dir.clone(),
            staging_dir,
            output_path: None,
            tracked_files: Vec::new(),
            embed_thumbnail: self.settings.embed_thumbnail,
            embed_metadata: self.settings.embed_metadata,
            concurrent_fragments: self.settings.concurrent_fragments,
            cookies_browser: self.settings.cookies_browser,
            vertical_export: if self.media_mode == MediaMode::Video {
                self.vertical_export
            } else {
                VerticalExport::Off
            },
            is_live: info.is_live,
            live_status: info.live_status,
            filename_template: model::resolve_filename_template(
                self.settings.filename_template,
                &self.settings.custom_filename_template,
                trim.is_some(),
            ),
            progress: 0.0,
            speed: "—".into(),
            eta: "—".into(),
            total_size: "—".into(),
            status: DownloadStatus::Queued,
            created_at: Utc::now(),
        };

        logger::info(
            "Queue",
            format!("Added job {} — {}", &job_id.to_string()[..8], job.title),
        );
        self.jobs.insert(0, job);
        model::save_queue(&self.jobs);
        self.active_tab = NavTab::Queue;
        self.start_job(job_id, cx);
        cx.notify();
    }

    pub fn start_job(&mut self, job_id: Uuid, cx: &mut Context<Self>) {
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) else {
            return;
        };
        let resuming = matches!(job.status, DownloadStatus::Paused);
        job.status = DownloadStatus::Downloading;
        if !resuming {
            job.progress = 0.0;
        }
        job.speed = if resuming {
            "Resuming...".into()
        } else {
            "Connecting...".into()
        };
        job.eta = "—".into();
        let job_clone = job.clone();
        self.persist_queue();
        self.sync_taskbar_progress();

        let (control_tx, control_rx) = watch::channel(ControlSignal::Running);
        self.control_senders.insert(job_id, control_tx);

        let (evt_tx, mut evt_rx) = tokio::sync::mpsc::unbounded_channel::<DownloadEvent>();
        let toolchain = self.toolchain.clone();

        runtime::rt().spawn(async move {
            engine::run_download(job_clone, toolchain, control_rx, move |evt| {
                let _ = evt_tx.send(evt);
            })
            .await;
        });

        cx.spawn(async move |this, cx| {
            while let Some(evt) = evt_rx.recv().await {
                let _ = this.update(cx, |this, cx| {
                    let mut persist_immediate = false;
                    let mut persist_throttled = false;
                    let mut sync_taskbar = false;
                    let mut notify_payload: Option<(String, String)> = None;

                    if let Some(job) = this.jobs.iter_mut().find(|j| j.id == job_id) {
                        match evt {
                            DownloadEvent::TrackedFile(path) => {
                                if !job.tracked_files.contains(&path) {
                                    job.tracked_files.push(path);
                                    persist_immediate = true;
                                }
                            }
                            DownloadEvent::Progress {
                                percent,
                                speed,
                                eta,
                                total_size,
                            } => {
                                job.status = DownloadStatus::Downloading;
                                job.progress = percent;
                                job.speed = speed;
                                job.eta = eta;
                                job.total_size = total_size;
                                persist_throttled = true;
                                sync_taskbar = true;
                            }
                            DownloadEvent::PostProcessing => {
                                job.status = DownloadStatus::PostProcessing;
                                job.progress = 99.0;
                                job.speed = "Processing".into();
                                job.eta = "Almost done".into();
                                persist_immediate = true;
                                sync_taskbar = true;
                            }
                            DownloadEvent::Paused => {
                                job.status = DownloadStatus::Paused;
                                job.speed = "Paused".into();
                                job.eta = "—".into();
                                this.control_senders.remove(&job_id);
                                persist_immediate = true;
                                sync_taskbar = true;
                            }
                            DownloadEvent::Completed { output_path } => {
                                job.status = DownloadStatus::Completed;
                                job.progress = 100.0;
                                job.speed = "Done".into();
                                job.eta = "0s".into();
                                job.output_path = output_path;
                                notify_payload = Some((
                                    "Download Complete".to_string(),
                                    format!("{} ({}) is ready.", job.title, job.format_badge()),
                                ));
                                let entry = HistoryEntry::from_job(job);
                                this.history.insert(0, entry);
                                model::save_history(&this.history);
                                this.control_senders.remove(&job_id);
                                persist_immediate = true;
                                sync_taskbar = true;
                            }
                            DownloadEvent::Failed(msg) => {
                                notify_payload = Some((
                                    "Download Failed".to_string(),
                                    format!("{} — {}", job.title, msg),
                                ));
                                job.status = DownloadStatus::Failed(msg);
                                job.speed = "—".into();
                                job.eta = "—".into();
                                this.control_senders.remove(&job_id);
                                persist_immediate = true;
                                sync_taskbar = true;
                            }
                            DownloadEvent::Cancelled => {
                                job.status = DownloadStatus::Cancelled;
                                job.speed = "—".into();
                                job.eta = "—".into();
                                this.control_senders.remove(&job_id);
                                persist_immediate = true;
                                sync_taskbar = true;
                            }
                        }
                    }

                    if persist_immediate {
                        this.persist_queue();
                    } else if persist_throttled {
                        this.persist_queue_throttled();
                    }
                    if sync_taskbar {
                        this.sync_taskbar_progress();
                    }
                    if let Some((title, body)) = notify_payload
                        && this.settings.desktop_notifications
                    {
                        os_integration::send_desktop_notification(title, body);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn sync_taskbar_progress(&self) {
        if self.settings.system_tray {
            os_integration::update_tray_tooltip(&os_integration::format_tray_tooltip(&self.jobs));
        }
        if !self.settings.taskbar_progress {
            os_integration::set_taskbar_progress(TaskbarState::None);
            return;
        }
        let state = os_integration::compute_aggregate_taskbar_state(&self.jobs);
        os_integration::set_taskbar_progress(state);
    }

    pub fn pause_all_jobs(&mut self, cx: &mut Context<Self>) {
        let running_ids: Vec<Uuid> = self
            .jobs
            .iter()
            .filter(|j| j.status.is_running())
            .map(|j| j.id)
            .collect();
        for id in running_ids {
            self.pause_job(id, cx);
        }
    }

    pub fn resume_all_jobs(&mut self, cx: &mut Context<Self>) {
        let paused_ids: Vec<Uuid> = self
            .jobs
            .iter()
            .filter(|j| matches!(j.status, DownloadStatus::Paused))
            .map(|j| j.id)
            .collect();
        for id in paused_ids {
            self.resume_job(id, cx);
        }
    }

    pub fn apply_custom_filename_template(&mut self, cx: &mut Context<Self>) {
        let raw = self.custom_filename_input.read(cx).value().trim().to_string();
        if !raw.is_empty() {
            self.settings.custom_filename_template = raw;
            self.settings.save();
            self.status_banner = Some(("Custom filename template saved.".into(), false));
            cx.notify();
        }
    }

    fn persist_queue(&mut self) {
        model::save_queue(&self.jobs);
        self.last_queue_save = std::time::Instant::now();
    }

    fn persist_queue_throttled(&mut self) {
        if self.last_queue_save.elapsed() >= std::time::Duration::from_secs(2) {
            self.persist_queue();
        }
    }

    pub fn pause_job(&mut self, job_id: Uuid, cx: &mut Context<Self>) {
        if let Some(tx) = self.control_senders.remove(&job_id) {
            let _ = tx.send(ControlSignal::Pause);
        }
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) {
            job.status = DownloadStatus::Paused;
            job.speed = "Paused".into();
            job.eta = "—".into();
        }
        model::save_queue(&self.jobs);
        self.sync_taskbar_progress();
        cx.notify();
    }

    pub fn resume_job(&mut self, job_id: Uuid, cx: &mut Context<Self>) {
        self.start_job(job_id, cx);
        cx.notify();
    }

    pub fn cancel_job(&mut self, job_id: Uuid, cx: &mut Context<Self>) {
        let had_running_proc = if let Some(tx) = self.control_senders.remove(&job_id) {
            let _ = tx.send(ControlSignal::Cancel);
            true
        } else {
            false
        };

        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) {
            let output_dir = job.output_dir.clone();
            let staging_dir = job.staging_dir.clone();
            let tracked = job.tracked_files.clone();
            job.status = DownloadStatus::Cancelled;
            job.speed = "—".into();
            job.eta = "—".into();

            // If the job was paused (no running process to run cancel cleanup), wipe staging & residuals now
            if !had_running_proc {
                let short_id = format!("Job:{}", &job_id.to_string()[..8]);
                runtime::rt().spawn_blocking(move || {
                    engine::cleanup_staging_dir(&staging_dir, &short_id);
                    if !tracked.is_empty() {
                        engine::cleanup_residual_files(&output_dir, &tracked, None, &short_id);
                    }
                });
            }
        }
        self.sync_taskbar_progress();
        cx.notify();
    }

    pub fn remove_job(&mut self, job_id: Uuid, cx: &mut Context<Self>) {
        let should_cleanup = self
            .jobs
            .iter()
            .find(|j| j.id == job_id)
            .is_some_and(|j| !matches!(j.status, DownloadStatus::Completed));

        if should_cleanup {
            self.cancel_job(job_id, cx);
        }
        self.jobs.retain(|j| j.id != job_id);
        model::save_queue(&self.jobs);
        cx.notify();
    }

    pub fn clear_finished_jobs(&mut self, cx: &mut Context<Self>) {
        self.jobs.retain(|j| j.status.is_active());
        model::save_queue(&self.jobs);
        cx.notify();
    }

    pub fn clear_history(&mut self, cx: &mut Context<Self>) {
        self.history.clear();
        model::save_history(&self.history);
        cx.notify();
    }

    pub fn pick_download_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select Download Folder".into()),
        });
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = std::fs::create_dir_all(&path);
                let path_str = path.to_string_lossy().to_string();
                let _ = window_handle.update(cx, |_, window, cx| {
                    let _ = this.update(cx, |this, cx| {
                        this.download_dir_input.update(cx, |s, cx| {
                            s.set_value(path_str, window, cx);
                        });
                        this.settings.download_dir = path.clone();
                        this.settings.save();
                        logger::info(
                            "Settings",
                            format!("Download directory changed to {}", path.display()),
                        );
                        this.status_banner = Some(("Download folder updated.".into(), false));
                        cx.notify();
                    });
                });
            }
        })
        .detach();
    }

    pub fn apply_download_dir(&mut self, cx: &mut Context<Self>) {
        let raw = self.download_dir_input.read(cx).value().trim().to_string();
        if !raw.is_empty() {
            let path = PathBuf::from(&raw);
            let _ = std::fs::create_dir_all(&path);
            self.settings.download_dir = path;
            self.settings.save();
            self.status_banner = Some(("Download folder updated.".into(), false));
            cx.notify();
        }
    }

    pub fn set_studio_theme(&mut self, studio_theme: StudioTheme, cx: &mut Context<Self>) {
        self.settings.theme = studio_theme;
        self.settings.save();
        theme::apply_studio_theme(studio_theme, cx);
        logger::info(
            "Settings",
            format!("Switched studio theme to {}", studio_theme.label()),
        );
        self.status_banner = Some((format!("Theme set to {}.", studio_theme.label()), false));
        cx.notify();
    }

    pub fn apply_preset(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(preset) = self.settings.presets.get(idx).cloned() else {
            return;
        };
        self.media_mode = preset.mode;
        self.video_container = preset.video_container;
        self.audio_format = preset.audio_format;
        self.vertical_export = preset.vertical_export;
        self.settings.default_mode = preset.mode;
        self.settings.default_video_container = preset.video_container;
        self.settings.default_audio_format = preset.audio_format;
        self.settings.concurrent_fragments = preset.concurrent_fragments;
        self.settings.embed_thumbnail = preset.embed_thumbnail;
        self.settings.embed_metadata = preset.embed_metadata;
        self.settings.save();
        logger::info("Settings", format!("Applied preset \"{}\"", preset.name));
        self.status_banner = Some((format!("Preset \"{}\" applied.", preset.name), false));
        cx.notify();
    }

    pub fn save_current_as_preset(&mut self, cx: &mut Context<Self>) {
        let fmt_label = match self.media_mode {
            MediaMode::Video => {
                if self.vertical_export.is_enabled() {
                    format!(
                        "{} · {}",
                        self.video_container.label(),
                        self.vertical_export.label()
                    )
                } else {
                    self.video_container.label().to_string()
                }
            }
            MediaMode::Audio => format!("Audio {}", self.audio_format.label()),
        };
        let name = format!("Custom #{} ({fmt_label})", self.settings.presets.len() + 1);
        let preset = DownloadPreset {
            name: name.clone(),
            mode: self.media_mode,
            video_container: self.video_container,
            audio_format: self.audio_format,
            vertical_export: self.vertical_export,
            concurrent_fragments: self.settings.concurrent_fragments,
            embed_thumbnail: self.settings.embed_thumbnail,
            embed_metadata: self.settings.embed_metadata,
        };
        self.settings.presets.push(preset);
        self.settings.save();
        logger::info("Settings", format!("Saved studio preset \"{name}\""));
        self.status_banner = Some((format!("Saved preset \"{name}\"."), false));
        cx.notify();
    }

    pub fn export_settings_backup(&mut self, cx: &mut Context<Self>) {
        let settings_snapshot = self.settings.clone();
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select Folder for Klipbox Backup".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(dir) = paths.into_iter().next()
            {
                let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
                let target = dir.join(format!("klipbox-backup-{stamp}.json"));
                let res = KlipboxBackup::export_to_file(&settings_snapshot, &target);
                let _ = this.update(cx, |this, cx| {
                    match res {
                        Ok(()) => {
                            let msg = format!("Exported settings & presets to {}", target.display());
                            logger::info("Backup", &msg);
                            this.status_banner = Some((msg, false));
                        }
                        Err(err) => {
                            let msg = format!("Backup export failed: {err}");
                            logger::error("Backup", &msg);
                            this.status_banner = Some((msg, true));
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn import_settings_backup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select Klipbox Backup (.json)".into()),
        });
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(file_path) = paths.into_iter().next()
            {
                let res = KlipboxBackup::import_from_file(&file_path);
                let _ = window_handle.update(cx, |_, window, cx| {
                    let _ = this.update(cx, |this, cx| {
                        match res {
                            Ok(imported) => {
                                let dir_str =
                                    imported.download_dir.to_string_lossy().to_string();
                                let preset_count = imported.presets.len();
                                let new_theme = imported.theme;
                                this.download_dir_input.update(cx, |s, cx| {
                                    s.set_value(dir_str, window, cx);
                                });
                                this.media_mode = imported.default_mode;
                                this.video_container = imported.default_video_container;
                                this.audio_format = imported.default_audio_format;
                                this.settings = imported;
                                this.settings.save();
                                theme::apply_studio_theme(new_theme, cx);
                                let msg = format!(
                                    "Imported settings & {preset_count} preset(s) from {}.",
                                    file_path
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("backup")
                                );
                                logger::info("Backup", &msg);
                                this.status_banner = Some((msg, false));
                            }
                            Err(err) => {
                                let msg = format!("Backup import failed: {err}");
                                logger::error("Backup", &msg);
                                this.status_banner = Some((msg, true));
                            }
                        }
                        cx.notify();
                    });
                });
            }
        })
        .detach();
    }

    pub fn open_in_explorer(path: &PathBuf) {
        #[cfg(target_os = "windows")]
        {
            if path.is_file() {
                let _ = std::process::Command::new("explorer")
                    .arg("/select,")
                    .arg(path)
                    .spawn();
            } else {
                let _ = std::process::Command::new("explorer").arg(path).spawn();
            }
        }
        #[cfg(target_os = "macos")]
        {
            if path.is_file() {
                let _ = std::process::Command::new("open")
                    .arg("-R")
                    .arg(path)
                    .spawn();
            } else {
                let _ = std::process::Command::new("open").arg(path).spawn();
            }
        }
        #[cfg(target_os = "linux")]
        {
            let target = if path.is_file() {
                path.parent().unwrap_or(path)
            } else {
                path.as_path()
            };
            let _ = std::process::Command::new("xdg-open").arg(target).spawn();
        }
    }

    fn active_job_count(&self) -> usize {
        self.jobs.iter().filter(|j| j.status.is_active()).count()
    }

    fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let yt_ready = self.toolchain.yt_dlp.is_ready();
        let ff_ready = self.toolchain.ffmpeg.is_ready();

        TitleBar::new().child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .pr_4()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .size(px(20.))
                                .rounded(px(5.))
                                .bg(Palette::bg_elevated())
                                .border_1()
                                .border_color(Palette::border_strong())
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    Icon::default()
                                        .data(KLIPBOX_LOGO_SVG)
                                        .size(px(14.))
                                        .text_color(Palette::accent()),
                                ),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(Palette::fg_primary())
                                .child("KLIPBOX"),
                        )
                        .child(
                            div()
                                .px_1p5()
                                .py(px(1.))
                                .rounded(px(4.))
                                .bg(Palette::bg_elevated())
                                .border_1()
                                .border_color(Palette::border())
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child("STUDIO"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child(format!(
                                    "v{} · {}",
                                    env!("CARGO_PKG_VERSION"),
                                    env!("KLIPBOX_GIT_HASH")
                                )),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .when_some(
                            match &self.app_update {
                                AppUpdateState::Available(info) => Some(info.version.clone()),
                                _ => None,
                            },
                            |el, ver| {
                                el.child(
                                    div()
                                        .id("titlebar-update-pill")
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.active_tab = NavTab::Settings;
                                            cx.notify();
                                        }))
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .px_2()
                                        .py(px(2.))
                                        .rounded(px(999.))
                                        .bg(Palette::accent().alpha(0.18))
                                        .border_1()
                                        .border_color(Palette::accent().alpha(0.45))
                                        .child(
                                            div()
                                                .size(px(6.))
                                                .rounded_full()
                                                .bg(Palette::accent()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(Palette::accent())
                                                .child(format!("Update v{ver}")),
                                        ),
                                )
                            },
                        )
                        .child(self.render_engine_pill("yt-dlp", yt_ready, cx))
                        .child(self.render_engine_pill("ffmpeg", ff_ready, cx)),
                ),
        )
    }

    fn render_engine_pill(
        &self,
        name: &'static str,
        ready: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let dot_color = if ready {
            Palette::success()
        } else {
            Palette::warning()
        };
        div()
            .id(SharedString::from(format!("engine-pill-{name}")))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.active_tab = NavTab::Settings;
                cx.notify();
            }))
            .flex()
            .items_center()
            .gap_1p5()
            .px_2()
            .py(px(2.))
            .rounded(px(999.))
            .bg(Palette::bg_surface())
            .border_1()
            .border_color(Palette::border())
            .child(div().size(px(6.)).rounded_full().bg(dot_color))
            .child(
                div()
                    .text_xs()
                    .text_color(Palette::fg_secondary())
                    .child(name),
            )
    }

    fn render_sidebar(&self, tier: LayoutTier, cx: &mut Context<Self>) -> impl IntoElement {
        let active_count = self.active_job_count();
        let history_count = self.history.len();
        let compact = tier.is_compact();
        let sidebar_width = match tier {
            LayoutTier::Compact => px(64.),
            LayoutTier::Standard => px(216.),
            LayoutTier::Wide => px(240.),
        };

        v_flex()
            .w(sidebar_width)
            .h_full()
            .flex_shrink_0()
            .bg(Palette::bg_sidebar())
            .border_r_1()
            .border_color(Palette::border_subtle())
            .justify_between()
            .p(if compact { px(8.) } else { px(12.) })
            .child(
                v_flex()
                    .gap_1()
                    .when(!compact, |el| {
                        el.child(
                            div()
                                .px_2()
                                .pb_2()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Palette::fg_muted())
                                .child("WORKSPACE"),
                        )
                    })
                    .child(self.render_nav_item(
                        NavTab::Studio,
                        "Studio",
                        IconName::Sparkles,
                        None,
                        compact,
                        cx,
                    ))
                    .child(self.render_nav_item(
                        NavTab::Queue,
                        "Downloads",
                        IconName::Download,
                        (active_count > 0).then(|| active_count.to_string()),
                        compact,
                        cx,
                    ))
                    .child(self.render_nav_item(
                        NavTab::History,
                        "History",
                        IconName::Clock,
                        (history_count > 0).then(|| history_count.to_string()),
                        compact,
                        cx,
                    ))
                    .child(self.render_nav_item(
                        NavTab::Settings,
                        "Settings",
                        IconName::Settings,
                        (!self.toolchain.all_ready()).then(|| "!".into()),
                        compact,
                        cx,
                    )),
            )
            .when(!compact, |el| {
                el.child(
                    v_flex()
                        .gap_2p5()
                        .p_3()
                        .rounded(px(10.))
                        .bg(Palette::bg_surface())
                        .border_1()
                        .border_color(Palette::border_subtle())
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Palette::fg_muted())
                                .child("SUPPORTED SOURCES"),
                        )
                        .child(
                            h_flex()
                                .flex_wrap()
                                .gap_1p5()
                                .child(platform_chip("YouTube", Palette::youtube()))
                                .child(platform_chip("Twitch", Palette::twitch()))
                                .child(platform_chip("Kick", Palette::kick())),
                        )
                        .child(
                            Button::new("sidebar-open-folder")
                                .ghost()
                                .xsmall()
                                .icon(IconName::FolderOpen)
                                .label("Open Output Folder")
                                .on_click(cx.listener(|this, _, _, _| {
                                    Self::open_in_explorer(&this.settings.download_dir);
                                })),
                        ),
                )
            })
            .when(compact, |el| {
                el.child(
                    div().flex().justify_center().child(
                        Button::new("sidebar-open-folder-compact")
                            .ghost()
                            .small()
                            .icon(IconName::FolderOpen)
                            .tooltip("Open Output Folder")
                            .on_click(cx.listener(|this, _, _, _| {
                                Self::open_in_explorer(&this.settings.download_dir);
                            })),
                    ),
                )
            })
    }

    fn render_nav_item(
        &self,
        tab: NavTab,
        label: &'static str,
        icon: IconName,
        badge: Option<String>,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_active = self.active_tab == tab;
        div()
            .id(SharedString::from(format!("nav-{label}")))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.active_tab = tab;
                cx.notify();
            }))
            .flex()
            .items_center()
            .when(compact, |el| el.justify_center().px_1().py_2p5())
            .when(!compact, |el| el.justify_between().px_2p5().py_2())
            .rounded(px(8.))
            .when(is_active, |el| {
                el.bg(Palette::bg_elevated())
                    .border_1()
                    .border_color(Palette::border())
            })
            .when(!is_active, |el| {
                el.border_1()
                    .border_color(Palette::bg_sidebar())
                    .hover(|s| s.bg(Palette::bg_surface()))
            })
            .child(
                h_flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        Icon::new(icon)
                            .small()
                            .text_color(if is_active {
                                Palette::accent()
                            } else {
                                Palette::fg_muted()
                            }),
                    )
                    .when(!compact, |el| {
                        el.child(
                            div()
                                .text_sm()
                                .font_weight(if is_active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(if is_active {
                                    Palette::fg_primary()
                                } else {
                                    Palette::fg_secondary()
                                })
                                .child(label),
                        )
                    }),
            )
            .when(!compact, |el| {
                el.when_some(badge, |el, text| {
                    let is_alert = text == "!";
                    el.child(
                        div()
                            .px_1p5()
                            .py(px(1.))
                            .rounded(px(999.))
                            .bg(if is_alert {
                                Palette::warning().alpha(0.2)
                            } else {
                                Palette::accent().alpha(0.2)
                            })
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if is_alert {
                                Palette::warning()
                            } else {
                                Palette::accent()
                            })
                            .child(text),
                    )
                })
            })
    }
}

pub fn platform_chip(label: &'static str, color: Hsla) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap_1()
        .px_2()
        .py(px(2.))
        .rounded(px(6.))
        .bg(platform_tint(color))
        .border_1()
        .border_color(platform_border(color))
        .child(div().size(px(5.)).rounded_full().bg(color))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(Palette::fg_primary())
                .child(label),
        )
}

impl Render for KlipboxApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tier = LayoutTier::from_window(window);
        let (pad_x, pad_y) = match tier {
            LayoutTier::Compact => (px(16.), px(16.)),
            LayoutTier::Standard => (px(24.), px(22.)),
            LayoutTier::Wide => (px(36.), px(28.)),
        };

        v_flex()
            .size_full()
            .font_family(STUDIO_FONT)
            .bg(Palette::bg_base())
            .text_color(Palette::fg_primary())
            .child(self.render_title_bar(cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .child(self.render_sidebar(tier, cx))
                    .child(
                        div()
                            .id("main-content-scroll")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_y_scroll()
                            .overflow_x_hidden()
                            .bg(Palette::bg_base())
                            .px(pad_x)
                            .py(pad_y)
                            .child(
                                div().w_full().min_w_0().child(match self.active_tab {
                                    NavTab::Studio => studio::render_studio(self, tier, window, cx)
                                        .into_any_element(),
                                    NavTab::Queue => queue::render_queue(self, tier, window, cx)
                                        .into_any_element(),
                                    NavTab::History => {
                                        history::render_history(self, tier, window, cx)
                                            .into_any_element()
                                    }
                                    NavTab::Settings => {
                                        settings::render_settings(self, tier, window, cx)
                                            .into_any_element()
                                    }
                                }),
                            ),
                    ),
            )
    }
}
