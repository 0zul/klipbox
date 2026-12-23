use crate::binaries::BinaryState;
use crate::crash;
use crate::disk;
use crate::logger;
use crate::model::{self, BrowserCookies, FilenameTemplate, StudioTheme};
use crate::os_integration;
use crate::runtime;
use crate::theme::{self, Palette};
use crate::ui::{KlipboxApp, LayoutTier};
use crate::updater::{self, AppUpdateState};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render_settings(
    app: &KlipboxApp,
    tier: LayoutTier,
    _window: &mut Window,
    cx: &mut Context<KlipboxApp>,
) -> impl IntoElement {
    let free_space_label = disk::available_bytes(&app.settings.download_dir)
        .map(|b| format!("Available on target drive: {}", model::format_bytes_exact(b)));

    let output_card = v_flex()
        .gap_4()
        .p_4()
        .rounded(px(12.))
        .bg(Palette::bg_surface())
        .border_1()
        .border_color(Palette::border())
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Palette::fg_primary())
                .child("Output & Metadata"),
        )
        .child(
            v_flex()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Palette::fg_muted())
                        .child("DOWNLOAD DIRECTORY"),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(Input::new(&app.download_dir_input)),
                        )
                        .child(
                            Button::new("settings-browse-dir")
                                .small()
                                .icon(IconName::FolderOpen)
                                .label("Browse")
                                .tooltip("Select download folder")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.pick_download_dir(window, cx);
                                })),
                        )
                        .child(
                            Button::new("settings-save-dir")
                                .primary()
                                .small()
                                .icon(IconName::Check)
                                .label("Apply")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.apply_download_dir(cx);
                                })),
                        )
                        .child(
                            Button::new("settings-open-dir")
                                .ghost()
                                .small()
                                .icon(IconName::ExternalLink)
                                .tooltip("Open folder in Explorer")
                                .on_click(cx.listener(|this, _, _, _| {
                                    KlipboxApp::open_in_explorer(&this.settings.download_dir);
                                })),
                        ),
                ),
        )
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .pt_2()
                .border_t_1()
                .border_color(Palette::border_subtle())
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(Palette::fg_primary())
                                .child("Embed Thumbnail Artwork"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child("Attach video/VOD cover art to exported MP4/MP3/M4A files"),
                        ),
                )
                .child(
                    Switch::new("switch-embed-thumb")
                        .checked(app.settings.embed_thumbnail)
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.settings.embed_thumbnail = *checked;
                            this.settings.save();
                            cx.notify();
                        })),
                ),
        )
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .pt_2()
                .border_t_1()
                .border_color(Palette::border_subtle())
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(Palette::fg_primary())
                                .child("Embed Metadata & Chapters"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child("Write creator, title, and upload date tags into downloaded media"),
                        ),
                )
                .child(
                    Switch::new("switch-embed-meta")
                        .checked(app.settings.embed_metadata)
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.settings.embed_metadata = *checked;
                            this.settings.save();
                            cx.notify();
                        })),
                ),
        )
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .pt_2()
                .border_t_1()
                .border_color(Palette::border_subtle())
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(Palette::fg_primary())
                                .child("Concurrent HLS Fragments"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child("Parallel connections for faster Kick & Twitch VOD downloads"),
                        ),
                )
                .child(h_flex().gap_1p5().children([4u32, 8, 12, 16].into_iter().map(|n| {
                    let selected = app.settings.concurrent_fragments == n;
                    div()
                        .id(SharedString::from(format!("conc-{n}")))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.settings.concurrent_fragments = n;
                            this.settings.save();
                            cx.notify();
                        }))
                        .px_2p5()
                        .py_1()
                        .rounded(px(6.))
                        .border_1()
                        .bg(if selected {
                            Palette::accent().alpha(0.16)
                        } else {
                            Palette::bg_elevated()
                        })
                        .border_color(if selected {
                            Palette::accent()
                        } else {
                            Palette::border()
                        })
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if selected {
                            Palette::accent()
                        } else {
                            Palette::fg_secondary()
                        })
                        .child(format!("{n}x"))
                }))),
        )
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .pt_2()
                .border_t_1()
                .border_color(Palette::border_subtle())
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(Palette::fg_primary())
                                .child("Browser Cookies (Auth)"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child("Bypass YouTube bot checks & unlock subscriber-only Twitch VODs"),
                        ),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_1p5()
                        .children(BrowserCookies::ALL.into_iter().map(|browser| {
                            let selected = app.settings.cookies_browser == browser;
                            div()
                                .id(SharedString::from(format!("cookie-{}", browser.label())))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.settings.cookies_browser = browser;
                                    this.settings.save();
                                    cx.notify();
                                }))
                                .px_2p5()
                                .py_1()
                                .rounded(px(6.))
                                .border_1()
                                .bg(if selected {
                                    Palette::accent().alpha(0.16)
                                } else {
                                    Palette::bg_elevated()
                                })
                                .border_color(if selected {
                                    Palette::accent()
                                } else {
                                    Palette::border()
                                })
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if selected {
                                    Palette::accent()
                                } else {
                                    Palette::fg_secondary()
                                })
                                .child(browser.label())
                        })),
                ),
        )
        .child(
            v_flex()
                .gap_2()
                .pt_2()
                .border_t_1()
                .border_color(Palette::border_subtle())
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(Palette::fg_primary())
                                        .child("Disk Space Guard"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(Palette::fg_muted())
                                        .child(
                                            free_space_label.unwrap_or_else(|| {
                                                "Prevent downloads when free disk space is below the safety reserve"
                                                    .to_string()
                                            }),
                                        ),
                                ),
                        )
                        .child(
                            Switch::new("switch-disk-guard")
                                .checked(app.settings.disk_space_guard)
                                .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                    this.settings.disk_space_guard = *checked;
                                    this.settings.save();
                                    cx.notify();
                                })),
                        ),
                )
                .when(app.settings.disk_space_guard, |el| {
                    el.child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(Palette::fg_secondary())
                                    .child("Minimum Free Reserve"),
                            )
                            .child(h_flex().gap_1p5().children([1u64, 2, 5, 10].into_iter().map(
                                |gb| {
                                    let selected = app.settings.min_free_space_gb == gb;
                                    div()
                                        .id(SharedString::from(format!("disk-reserve-{gb}")))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.settings.min_free_space_gb = gb;
                                            this.settings.save();
                                            cx.notify();
                                        }))
                                        .px_2p5()
                                        .py_1()
                                        .rounded(px(6.))
                                        .border_1()
                                        .bg(if selected {
                                            Palette::accent().alpha(0.16)
                                        } else {
                                            Palette::bg_elevated()
                                        })
                                        .border_color(if selected {
                                            Palette::accent()
                                        } else {
                                            Palette::border()
                                        })
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if selected {
                                            Palette::accent()
                                        } else {
                                            Palette::fg_secondary()
                                        })
                                        .child(format!("{gb} GB"))
                                },
                            ))),
                    )
                }),
        )
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .pt_2()
                .border_t_1()
                .border_color(Palette::border_subtle())
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(Palette::fg_primary())
                                .child("Native Desktop Notifications"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child("Show OS toast alerts when downloads complete or fail"),
                        ),
                )
                .child(
                    Switch::new("switch-desktop-notifications")
                        .checked(app.settings.desktop_notifications)
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.settings.desktop_notifications = *checked;
                            this.settings.save();
                            cx.notify();
                        })),
                ),
        )
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .pt_2()
                .border_t_1()
                .border_color(Palette::border_subtle())
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(Palette::fg_primary())
                                .child("Taskbar / Dock Progress"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child("Display live download progress on the Windows Taskbar or macOS Dock icon"),
                        ),
                )
                .child(
                    Switch::new("switch-taskbar-progress")
                        .checked(app.settings.taskbar_progress)
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.settings.taskbar_progress = *checked;
                            this.settings.save();
                            this.sync_taskbar_progress();
                            cx.notify();
                        })),
                ),
        )
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .pt_2()
                .border_t_1()
                .border_color(Palette::border_subtle())
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(Palette::fg_primary())
                                .child("System Tray Integration"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child("Keep Klipbox accessible in the system tray with live progress & Pause/Resume menu"),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .when(cfg!(target_os = "windows") && app.settings.system_tray, |el| {
                            el.child(
                                Button::new("settings-hide-to-tray")
                                    .ghost()
                                    .xsmall()
                                    .label("Hide to Tray")
                                    .on_click(cx.listener(|_, _, _, _| {
                                        os_integration::hide_main_window_to_tray();
                                    })),
                            )
                        })
                        .child(
                            Switch::new("switch-system-tray")
                                .checked(app.settings.system_tray)
                                .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                    this.settings.system_tray = *checked;
                                    this.settings.save();
                                    os_integration::set_system_tray_enabled(*checked);
                                    this.sync_taskbar_progress();
                                    cx.notify();
                                })),
                        ),
                ),
        )
        .child(
            v_flex()
                .gap_2()
                .pt_2()
                .border_t_1()
                .border_color(Palette::border_subtle())
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(Palette::fg_primary())
                                .child("Filename Template"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child(format!(
                                    "Preview: {}",
                                    app.settings
                                        .filename_template
                                        .preview(&app.settings.custom_filename_template)
                                )),
                        ),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_1p5()
                        .children(FilenameTemplate::ALL.into_iter().map(|tmpl| {
                            let selected = app.settings.filename_template == tmpl;
                            div()
                                .id(SharedString::from(format!("fn-tmpl-{}", tmpl.label())))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.settings.filename_template = tmpl;
                                    this.settings.save();
                                    cx.notify();
                                }))
                                .px_2p5()
                                .py_1()
                                .rounded(px(6.))
                                .border_1()
                                .bg(if selected {
                                    Palette::accent().alpha(0.16)
                                } else {
                                    Palette::bg_elevated()
                                })
                                .border_color(if selected {
                                    Palette::accent()
                                } else {
                                    Palette::border()
                                })
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if selected {
                                    Palette::accent()
                                } else {
                                    Palette::fg_secondary()
                                })
                                .child(tmpl.label())
                        })),
                )
                .when(app.settings.filename_template == FilenameTemplate::Custom, |el| {
                    el.child(
                        h_flex()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&app.custom_filename_input)),
                            )
                            .child(
                                Button::new("settings-save-fn-tmpl")
                                    .primary()
                                    .small()
                                    .icon(IconName::Check)
                                    .label("Save")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.apply_custom_filename_template(cx);
                                    })),
                            ),
                    )
                }),
        );

    let theme_card = render_theme_card(app, cx);
    let backup_card = render_backup_card(app, cx);
    let updates_card = render_updates_card(app, cx);

    let logs_card = v_flex()
        .gap_3()
        .p_4()
        .rounded(px(12.))
        .bg(Palette::bg_surface())
        .border_1()
        .border_color(Palette::border())
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(Palette::fg_primary())
                                        .child("Diagnostics & Log Files"),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(1.))
                                        .rounded(px(5.))
                                        .bg(Palette::bg_elevated())
                                        .border_1()
                                        .border_color(Palette::border_subtle())
                                        .text_xs()
                                        .text_color(Palette::fg_secondary())
                                        .child(format!(
                                            "v{} ({})",
                                            env!("CARGO_PKG_VERSION"),
                                            env!("KLIPBOX_GIT_HASH")
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .truncate()
                                .child(format!(
                                    "Per-session logs (25 MB max) in {}",
                                    logger::logs_dir().to_string_lossy()
                                )),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("settings-open-logs-folder")
                                .small()
                                .icon(IconName::FolderOpen)
                                .label("Open Logs Folder")
                                .on_click(|_, _, _| {
                                    KlipboxApp::open_in_explorer(&logger::logs_dir());
                                }),
                        )
                        .child(
                            Button::new("settings-open-crashes-folder")
                                .small()
                                .icon(IconName::FolderOpen)
                                .label("Crash Dumps")
                                .on_click(|_, _, _| {
                                    KlipboxApp::open_in_explorer(&crash::crashes_dir());
                                }),
                        ),
                ),
        );

    let binaries_card = v_flex()
        .gap_4()
        .p_4()
        .rounded(px(12.))
        .bg(Palette::bg_surface())
        .border_1()
        .border_color(Palette::border())
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Palette::fg_primary())
                                .child("Auto-Managed Engine Binaries"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .truncate()
                                .child(format!(
                                    "Managed directory: {} (falls back to System PATH)",
                                    runtime::bin_dir().to_string_lossy()
                                )),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .child(
                            Button::new("settings-update-engine")
                                .small()
                                .loading(app.engine_update_checking)
                                .icon(IconName::Download)
                                .label("Check Updates")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.check_and_update_engine(false, cx);
                                })),
                        )
                        .child(
                            Button::new("settings-rescan-bins")
                                .small()
                                .icon(IconName::RefreshCw)
                                .label("Re-scan")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.rescan_toolchain(cx);
                                })),
                        ),
                ),
        )
        .child(render_binary_row(
            "yt-dlp",
            "YouTube, Twitch VOD & Kick VOD extractor engine",
            &app.toolchain.yt_dlp,
            "install-yt-dlp",
            cx.listener(|this, _, _, cx| {
                this.install_yt_dlp(cx);
            }),
        ))
        .child(render_binary_row(
            "ffmpeg",
            "High-speed muxing, audio conversion, and VOD keyframe clipping",
            &app.toolchain.ffmpeg,
            "install-ffmpeg",
            cx.listener(|this, _, _, cx| {
                this.install_ffmpeg(cx);
            }),
        ))
        .child(render_binary_row(
            "aria2c (Optional)",
            "16-connection turbo accelerator for full, untrimmed YouTube videos",
            &app.toolchain.aria2c,
            "install-aria2c",
            cx.listener(|this, _, _, cx| {
                this.install_aria2c(cx);
            }),
        ));

    let mut root = v_flex()
        .w_full()
        .max_w(px(1600.))
        .mx_auto()
        .gap_5()
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(Palette::fg_primary())
                        .child("Settings & Engine"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(Palette::fg_muted())
                        .child("Configure output preferences and auto-managed yt-dlp / ffmpeg binaries."),
                ),
        )
        .when_some(app.status_banner.clone(), |el, (msg, is_err)| {
            let color = if is_err {
                Palette::danger()
            } else {
                Palette::success()
            };
            el.child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .p_3()
                    .rounded(px(10.))
                    .bg(color.alpha(0.12))
                    .border_1()
                    .border_color(color.alpha(0.35))
                    .child(
                        div()
                            .text_sm()
                            .text_color(Palette::fg_primary())
                            .child(msg),
                    )
                    .child(
                        Button::new("dismiss-status-banner")
                            .ghost()
                            .xsmall()
                            .icon(IconName::X)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.status_banner = None;
                                cx.notify();
                            })),
                    ),
            )
        });

    if tier.is_wide() {
        root = root.child(
            h_flex()
                .w_full()
                .items_start()
                .gap_5()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_5()
                        .child(output_card)
                        .child(theme_card)
                        .child(logs_card),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_5()
                        .child(binaries_card)
                        .child(updates_card)
                        .child(backup_card),
                ),
        );
    } else {
        root = root
            .child(output_card)
            .child(theme_card)
            .child(binaries_card)
            .child(updates_card)
            .child(backup_card)
            .child(logs_card);
    }

    root
}

fn render_updates_card(
    app: &KlipboxApp,
    cx: &mut Context<KlipboxApp>,
) -> impl IntoElement + use<> {
    let is_checking = matches!(app.app_update, AppUpdateState::Checking);
    let is_downloading = matches!(app.app_update, AppUpdateState::Downloading { .. });

    v_flex()
        .gap_3()
        .p_4()
        .rounded(px(12.))
        .bg(Palette::bg_surface())
        .border_1()
        .border_color(Palette::border())
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Palette::fg_primary())
                                .child("App & Engine Updates"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child(format!(
                                    "Current build: v{} ({}) · GitHub Releases ({})",
                                    env!("CARGO_PKG_VERSION"),
                                    env!("KLIPBOX_GIT_HASH"),
                                    updater::DEFAULT_GITHUB_REPO
                                )),
                        ),
                )
                .child(
                    Button::new("settings-check-app-update")
                        .small()
                        .loading(is_checking)
                        .disabled(is_downloading)
                        .icon(IconName::RefreshCw)
                        .label("Check for Updates")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.check_for_app_update(false, cx);
                        })),
                ),
        )
        .child(match &app.app_update {
            AppUpdateState::UpToDate => div()
                .px_3()
                .py_2()
                .rounded(px(8.))
                .bg(Palette::success().alpha(0.12))
                .border_1()
                .border_color(Palette::success().alpha(0.32))
                .text_xs()
                .text_color(Palette::success())
                .child("Klipbox is up to date.")
                .into_any_element(),
            AppUpdateState::Available(info) => {
                let release_url = info.html_url.clone();
                let has_asset = info.asset_url.is_some();
                v_flex()
                    .gap_2()
                    .p_3()
                    .rounded(px(9.))
                    .bg(Palette::accent().alpha(0.10))
                    .border_1()
                    .border_color(Palette::accent().alpha(0.35))
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(Palette::accent())
                                    .child(format!("Klipbox v{} is available!", info.version)),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .child(
                                        Button::new("settings-open-release-url")
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::ExternalLink)
                                            .label("Release Page")
                                            .on_click(move |_, _, _| {
                                                updater::open_url(&release_url);
                                            }),
                                    )
                                    .child(
                                        Button::new("settings-install-app-update")
                                            .primary()
                                            .xsmall()
                                            .icon(IconName::Download)
                                            .label(if has_asset {
                                                "Download & Install"
                                            } else {
                                                "Open Release"
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.download_and_install_app_update(cx);
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(Palette::fg_secondary())
                            .child(info.notes.clone()),
                    )
                    .into_any_element()
            }
            AppUpdateState::Downloading {
                version,
                stage,
                progress,
            } => v_flex()
                .gap_1p5()
                .p_3()
                .rounded(px(9.))
                .bg(Palette::bg_elevated())
                .border_1()
                .border_color(Palette::border_subtle())
                .child(
                    h_flex()
                        .justify_between()
                        .text_xs()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Palette::fg_primary())
                                .child(format!("Updating to v{version} — {stage}")),
                        )
                        .child(
                            div()
                                .text_color(Palette::accent())
                                .child(format!("{progress:.0}%")),
                        ),
                )
                .child(
                    Progress::new("app-update-progress")
                        .small()
                        .value(*progress)
                        .color(Palette::accent()),
                )
                .into_any_element(),
            AppUpdateState::Error(err) => div()
                .px_3()
                .py_2()
                .rounded(px(8.))
                .bg(Palette::danger().alpha(0.12))
                .border_1()
                .border_color(Palette::danger().alpha(0.32))
                .text_xs()
                .text_color(Palette::danger())
                .child(format!("Update check error: {err}"))
                .into_any_element(),
            AppUpdateState::Idle | AppUpdateState::Checking => div().into_any_element(),
        })
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .pt_2()
                .border_t_1()
                .border_color(Palette::border_subtle())
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(Palette::fg_primary())
                                .child("Auto-Check App Updates on Startup"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child("Check GitHub Releases automatically when Klipbox opens"),
                        ),
                )
                .child(
                    Switch::new("switch-auto-app-update")
                        .checked(app.settings.auto_check_app_updates)
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.settings.auto_check_app_updates = *checked;
                            this.settings.save();
                            cx.notify();
                        })),
                ),
        )
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .pt_2()
                .border_t_1()
                .border_color(Palette::border_subtle())
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(Palette::fg_primary())
                                .child("Auto-Update Engine Binaries on Startup"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child("Keep Klipbox-managed yt-dlp, ffmpeg & aria2c current automatically"),
                        ),
                )
                .child(
                    Switch::new("switch-auto-engine-update")
                        .checked(app.settings.auto_update_engine)
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.settings.auto_update_engine = *checked;
                            this.settings.save();
                            cx.notify();
                        })),
                ),
        )
}

fn render_binary_row(
    name: &'static str,
    description: &'static str,
    state: &BinaryState,
    btn_id: &'static str,
    on_install: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let (badge_text, badge_color, detail_text, progress_val, is_installing) = match state {
        BinaryState::Checking => (
            "Checking".to_string(),
            Palette::fg_muted(),
            "Scanning AppData and System PATH...".to_string(),
            None,
            false,
        ),
        BinaryState::Ready {
            path,
            version,
            source,
        } => (
            format!("Ready · {}", source.label()),
            Palette::success(),
            format!("v{} — {}", version, path.to_string_lossy()),
            None,
            false,
        ),
        BinaryState::Missing => (
            "Not Installed".to_string(),
            Palette::warning(),
            "Click Install Managed to download automatically into Klipbox AppData.".to_string(),
            None,
            false,
        ),
        BinaryState::Installing { stage, progress } => (
            "Installing".to_string(),
            Palette::accent(),
            stage.clone(),
            Some(*progress),
            true,
        ),
        BinaryState::Error(err) => (
            "Error".to_string(),
            Palette::danger(),
            err.clone(),
            None,
            false,
        ),
    };

    let btn_label = match state {
        BinaryState::Ready { .. } => "Download Managed Copy",
        BinaryState::Installing { .. } => "Installing...",
        _ => "Install Managed",
    };

    v_flex()
        .gap_2()
        .p_3p5()
        .rounded(px(10.))
        .bg(Palette::bg_elevated())
        .border_1()
        .border_color(Palette::border_subtle())
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(Palette::fg_primary())
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(1.))
                                        .rounded(px(999.))
                                        .bg(badge_color.alpha(0.16))
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(badge_color)
                                        .child(badge_text),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_secondary())
                                .child(description),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .truncate()
                                .child(detail_text),
                        ),
                )
                .child(
                    Button::new(btn_id)
                        .small()
                        .loading(is_installing)
                        .icon(IconName::Download)
                        .label(btn_label)
                        .on_click(on_install),
                ),
        )
        .when_some(progress_val, |el, pct| {
            el.child(
                Progress::new(SharedString::from(format!("bin-prog-{name}")))
                    .small()
                    .value(pct)
                    .color(Palette::accent()),
            )
        })
}

fn render_theme_card(
    app: &KlipboxApp,
    cx: &mut Context<KlipboxApp>,
) -> impl IntoElement + use<> {
    v_flex()
        .gap_3()
        .p_4()
        .rounded(px(12.))
        .bg(Palette::bg_surface())
        .border_1()
        .border_color(Palette::border())
        .child(
            v_flex()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Palette::fg_primary())
                        .child("Studio Theme"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(Palette::fg_muted())
                        .child("Switch color palettes instantaneously across the entire studio"),
                ),
        )
        .child(
            h_flex()
                .flex_wrap()
                .gap_2p5()
                .children(StudioTheme::ALL.into_iter().map(|studio_theme| {
                    let selected = app.settings.theme == studio_theme;
                    let (swatch_surface, swatch_elevated, swatch_accent) =
                        theme::preview_swatches(studio_theme);
                    div()
                        .id(SharedString::from(format!(
                            "studio-theme-{}",
                            studio_theme.to_u8()
                        )))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_studio_theme(studio_theme, cx);
                        }))
                        .w(px(210.))
                        .p_3()
                        .rounded(px(10.))
                        .border_1()
                        .bg(if selected {
                            Palette::accent().alpha(0.12)
                        } else {
                            Palette::bg_elevated()
                        })
                        .border_color(if selected {
                            Palette::accent()
                        } else {
                            Palette::border()
                        })
                        .child(
                            h_flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .mb_1p5()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            div()
                                                .size(px(14.))
                                                .rounded(px(4.))
                                                .bg(swatch_surface)
                                                .border_1()
                                                .border_color(Palette::border_strong()),
                                        )
                                        .child(
                                            div()
                                                .size(px(14.))
                                                .rounded(px(4.))
                                                .bg(swatch_elevated)
                                                .border_1()
                                                .border_color(Palette::border_strong()),
                                        )
                                        .child(
                                            div()
                                                .size(px(14.))
                                                .rounded(px(999.))
                                                .bg(swatch_accent),
                                        ),
                                )
                                .when(selected, |el| {
                                    el.child(
                                        div()
                                            .px_1p5()
                                            .py(px(1.))
                                            .rounded(px(999.))
                                            .bg(Palette::accent().alpha(0.20))
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(Palette::accent())
                                            .child("Active"),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Palette::fg_primary())
                                .child(studio_theme.label()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child(studio_theme.tagline()),
                        )
                })),
        )
}

fn render_backup_card(
    app: &KlipboxApp,
    cx: &mut Context<KlipboxApp>,
) -> impl IntoElement + use<> {
    v_flex()
        .gap_3()
        .p_4()
        .rounded(px(12.))
        .bg(Palette::bg_surface())
        .border_1()
        .border_color(Palette::border())
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Palette::fg_primary())
                                .child("Settings & Presets Backup"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child("Export or restore your Klipbox preferences, theme, and presets as JSON"),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("settings-export-backup")
                                .small()
                                .icon(IconName::Download)
                                .label("Export")
                                .tooltip("Export settings & presets to a JSON backup file")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.export_settings_backup(cx);
                                })),
                        )
                        .child(
                            Button::new("settings-import-backup")
                                .small()
                                .icon(IconName::FolderOpen)
                                .label("Import")
                                .tooltip("Import settings & presets from a JSON backup file")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.import_settings_backup(window, cx);
                                })),
                        ),
                ),
        )
        .child(
            v_flex()
                .gap_2()
                .pt_2()
                .border_t_1()
                .border_color(Palette::border_subtle())
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Palette::fg_muted())
                                .child(format!("SAVED PRESETS ({})", app.settings.presets.len())),
                        )
                        .child(
                            Button::new("settings-save-preset")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Plus)
                                .label("Save Current")
                                .tooltip("Save current Studio format, vertical mode & concurrency as a preset")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.save_current_as_preset(cx);
                                })),
                        ),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_1p5()
                        .children(app.settings.presets.iter().enumerate().map(|(idx, preset)| {
                            let label = preset.name.clone();
                            div()
                                .id(SharedString::from(format!("preset-chip-{idx}")))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.apply_preset(idx, cx);
                                }))
                                .px_2p5()
                                .py_1()
                                .rounded(px(6.))
                                .border_1()
                                .bg(Palette::bg_elevated())
                                .border_color(Palette::border())
                                .hover(|s| {
                                    s.bg(Palette::bg_hover())
                                        .border_color(Palette::accent())
                                })
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(Palette::fg_primary())
                                .child(label)
                        })),
                ),
        )
}
