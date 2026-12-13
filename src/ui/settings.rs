use crate::binaries::BinaryState;
use crate::crash;
use crate::logger;
use crate::model::BrowserCookies;
use crate::runtime;
use crate::theme::Palette;
use crate::ui::{KlipboxApp, LayoutTier};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render_settings(
    app: &KlipboxApp,
    tier: LayoutTier,
    _window: &mut Window,
    cx: &mut Context<KlipboxApp>,
) -> impl IntoElement {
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
        );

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
                    Button::new("settings-rescan-bins")
                        .small()
                        .icon(IconName::RefreshCw)
                        .label("Re-scan")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.rescan_toolchain(cx);
                        })),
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
                        .child(logs_card),
                )
                .child(v_flex().flex_1().min_w_0().child(binaries_card)),
        );
    } else {
        root = root
            .child(output_card)
            .child(binaries_card)
            .child(logs_card);
    }

    root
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
