use crate::model::{
    self, AudioFormat, LiveStatus, MediaInfo, MediaMode, Platform, VerticalExport, VideoContainer,
};
use crate::theme::{Palette, platform_border, platform_tint};
use crate::ui::{KlipboxApp, LayoutTier, NavTab};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render_studio(
    app: &KlipboxApp,
    tier: LayoutTier,
    _window: &mut Window,
    cx: &mut Context<KlipboxApp>,
) -> impl IntoElement {
    let mut col = v_flex()
        .w_full()
        .max_w(px(1600.))
        .mx_auto()
        .gap_5();

    // Header
    col = col.child(
        h_flex()
            .items_end()
            .justify_between()
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(Palette::fg_primary())
                            .child("Media Studio"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(Palette::fg_muted())
                            .child("Drop any YouTube link, Twitch VOD, or Kick VOD to inspect, trim, and download."),
                    ),
            )
            .when(!app.toolchain.all_ready(), |el| {
                el.child(
                    Button::new("studio-fix-binaries")
                        .warning()
                        .small()
                        .icon(IconName::Download)
                        .label("Setup Engine Binaries")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.active_tab = NavTab::Settings;
                            cx.notify();
                        })),
                )
            }),
    );

    // Smart URL Bar Card
    col = col.child(render_url_bar(app, cx));

    // Error Alert
    if let Some(ref err) = app.analyze_error {
        col = col.child(
            h_flex()
                .items_center()
                .gap_2p5()
                .p_3()
                .rounded(px(10.))
                .bg(Palette::danger().alpha(0.12))
                .border_1()
                .border_color(Palette::danger().alpha(0.35))
                .child(
                    Icon::new(IconName::CircleAlert)
                        .small()
                        .text_color(Palette::danger()),
                )
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .text_color(Palette::fg_primary())
                        .child(err.clone()),
                ),
        );
    }

    // Main Media Studio Workspace or Welcome Showcase
    if let Some(ref info) = app.media_info {
        let trim = app.current_trim_range(cx);
        let selected_est = estimate_selected_bytes(app, info, trim);
        if tier.is_wide() {
            // Fullscreen / Wide 2-column studio layout
            col = col.child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap_5()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_5()
                            .child(render_media_preview_card(info, selected_est, tier))
                            .child(render_format_picker_card(app, info, trim, cx)),
                    )
                    .child(
                        v_flex()
                            .w(px(440.))
                            .flex_shrink_0()
                            .gap_5()
                            .child(render_vod_trimmer_card(app, info, true, cx))
                            .child(render_action_bar(app, info, selected_est, true, cx)),
                    ),
            );
        } else {
            col = col
                .child(render_media_preview_card(info, selected_est, tier))
                .child(render_format_picker_card(app, info, trim, cx))
                .child(render_vod_trimmer_card(app, info, tier.is_compact(), cx))
                .child(render_action_bar(app, info, selected_est, tier.is_compact(), cx));
        }
    } else {
        col = col.child(render_empty_showcase(app, tier, cx));
    }

    col
}

fn estimate_audio_bytes(info: &MediaInfo, fmt: AudioFormat, trim: model::TrimRange) -> Option<u64> {
    let full = if let Some(dur) = info.duration_secs
        && dur > 0
    {
        Some(((fmt.estimated_kbps() * 1000.0 / 8.0) * dur as f64).round() as u64)
    } else {
        info.best_audio_bytes
    };
    full.map(|b| model::scale_bytes_for_trim(b, info.duration_secs, Some(trim)))
}

fn estimate_selected_bytes(
    app: &KlipboxApp,
    info: &MediaInfo,
    trim: model::TrimRange,
) -> Option<u64> {
    match app.media_mode {
        MediaMode::Video => info
            .video_formats
            .get(app.selected_format_idx)
            .and_then(|f| f.estimated_bytes)
            .map(|b| model::scale_bytes_for_trim(b, info.duration_secs, Some(trim))),
        MediaMode::Audio => estimate_audio_bytes(info, app.audio_format, trim),
    }
}

fn render_url_bar(app: &KlipboxApp, cx: &mut Context<KlipboxApp>) -> impl IntoElement {
    let platform = app.detected_platform;
    let accent = crate::theme::platform_color(platform);
    let has_platform = platform != Platform::Other;

    v_flex()
        .gap_2p5()
        .p_4()
        .rounded(px(12.))
        .bg(Palette::bg_surface())
        .border_1()
        .border_color(if has_platform {
            platform_border(accent)
        } else {
            Palette::border()
        })
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Icon::new(IconName::Link)
                                .small()
                                .text_color(if has_platform { accent } else { Palette::fg_muted() }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Palette::fg_secondary())
                                .child("SOURCE URL"),
                        ),
                )
                .when(has_platform, |el| {
                    el.child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
                            .px_2()
                            .py(px(2.))
                            .rounded(px(999.))
                            .bg(platform_tint(accent))
                            .border_1()
                            .border_color(platform_border(accent))
                            .child(div().size(px(6.)).rounded_full().bg(accent))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(Palette::fg_primary())
                                    .child(format!("{} detected", platform.label())),
                            ),
                    )
                }),
        )
        .child(
            h_flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .child(Input::new(&app.url_input).cleanable(true)),
                )
                .child(
                    Button::new("btn-paste-url")
                        .icon(IconName::Clipboard)
                        .label("Paste")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.paste_and_analyze(window, cx);
                        })),
                )
                .child(
                    Button::new("btn-analyze-url")
                        .primary()
                        .loading(app.is_analyzing)
                        .icon(IconName::Search)
                        .label(if app.is_analyzing {
                            "Analyzing..."
                        } else {
                            "Analyze"
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.analyze_current_url(window, cx);
                        })),
                ),
        )
}

fn render_media_preview_card(
    info: &MediaInfo,
    estimated_bytes: Option<u64>,
    tier: LayoutTier,
) -> impl IntoElement {
    let accent = crate::theme::platform_color(info.platform);
    let dur_text = info
        .duration_secs
        .map(model::format_duration_compact)
        .unwrap_or_else(|| if info.is_live { "LIVE".into() } else { "—".into() });
    let compact = tier.is_compact();

    let thumb = div()
        .relative()
        .when(compact, |el| el.w_full().h(px(180.)))
        .when(!compact, |el| el.w(px(264.)).h(px(148.)).flex_shrink_0())
        .rounded(px(9.))
        .overflow_hidden()
        .bg(Palette::bg_elevated())
        .border_1()
        .border_color(Palette::border_subtle())
        .when_some(info.thumbnail_path.clone(), |el, path| {
            el.child(img(path).size_full().object_fit(ObjectFit::Cover))
        })
        .when(info.thumbnail_path.is_none(), |el| {
            el.flex().items_center().justify_center().child(
                Icon::new(IconName::Film)
                    .large()
                    .text_color(Palette::fg_muted()),
            )
        })
        .child(
            div()
                .absolute()
                .bottom_2()
                .right_2()
                .px_2()
                .py(px(2.))
                .rounded(px(5.))
                .bg(rgb(0x0B0C0F).opacity(0.88))
                .border_1()
                .border_color(Palette::border())
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Palette::fg_primary())
                .child(dur_text),
        );

    let details = v_flex()
        .flex_1()
        .min_w_0()
        .justify_between()
        .gap_2()
        .child(
            v_flex()
                .gap_1p5()
                .child(
                    h_flex()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .px_2()
                                .py(px(2.))
                                .rounded(px(5.))
                                .bg(platform_tint(accent))
                                .border_1()
                                .border_color(platform_border(accent))
                                .child(div().size(px(5.)).rounded_full().bg(accent))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(Palette::fg_primary())
                                        .child(info.platform.label()),
                                ),
                        )
                        .when_some(info.live_status.badge_label(), |el, label| {
                            let badge_color = match info.live_status {
                                LiveStatus::IsLive => Palette::danger(),
                                LiveStatus::PostLive => Palette::warning(),
                                LiveStatus::WasLive => Palette::info(),
                                LiveStatus::IsUpcoming => Palette::fg_secondary(),
                                LiveStatus::NotLive => Palette::fg_muted(),
                            };
                            el.child(
                                h_flex()
                                    .items_center()
                                    .gap_1()
                                    .px_2()
                                    .py(px(2.))
                                    .rounded(px(5.))
                                    .bg(badge_color.alpha(0.16))
                                    .border_1()
                                    .border_color(badge_color.alpha(0.38))
                                    .child(div().size(px(5.)).rounded_full().bg(badge_color))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(badge_color)
                                            .child(label),
                                    ),
                            )
                        }),
                )
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::BOLD)
                        .text_color(Palette::fg_primary())
                        .child(info.title.clone()),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(Palette::fg_secondary())
                        .child(info.uploader.clone()),
                )
                .when(info.live_status == LiveStatus::PostLive, |el| {
                    el.child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
                            .px_2p5()
                            .py_1p5()
                            .rounded(px(7.))
                            .bg(Palette::warning().alpha(0.12))
                            .border_1()
                            .border_color(Palette::warning().alpha(0.32))
                            .child(
                                Icon::new(IconName::CircleAlert)
                                    .xsmall()
                                    .text_color(Palette::warning()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(Palette::fg_secondary())
                                    .child("Livestream just ended (post_live) — YouTube is still processing the VOD; higher qualities or faster streams may appear shortly."),
                            ),
                    )
                }),
        )
        .child(
            h_flex()
                .items_center()
                .flex_wrap()
                .gap_3()
                .text_xs()
                .text_color(Palette::fg_muted())
                .when_some(info.view_count, |el, views| {
                    el.child(model::format_views(views))
                })
                .when_some(info.upload_date.clone(), |el, date| {
                    el.child(format!("Published {date}"))
                })
                .child(format!("{} quality tiers", info.video_formats.len()))
                .when_some(estimated_bytes, |el, bytes| {
                    el.child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Palette::fg_secondary())
                            .child(format!("Est. {}", model::format_bytes(bytes))),
                    )
                }),
        );

    div()
        .flex()
        .when(compact, |el| el.flex_col())
        .when(!compact, |el| el.flex_row())
        .gap_4()
        .p_4()
        .rounded(px(12.))
        .bg(Palette::bg_surface())
        .border_1()
        .border_color(Palette::border())
        .child(thumb)
        .child(details)
}

fn render_format_picker_card(
    app: &KlipboxApp,
    info: &MediaInfo,
    trim: model::TrimRange,
    cx: &mut Context<KlipboxApp>,
) -> impl IntoElement {
    let is_video = app.media_mode == MediaMode::Video;

    v_flex()
        .gap_4()
        .p_4()
        .rounded(px(12.))
        .bg(Palette::bg_surface())
        .border_1()
        .border_color(Palette::border())
        .child(
            // Mode Switcher Header
            h_flex()
                .items_center()
                .justify_between()
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Palette::fg_primary())
                                .child("Output Format & Quality"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child("Choose video resolution or extract studio-grade audio"),
                        ),
                )
                .child(
                    // Video / Audio Segmented Switcher
                    h_flex()
                        .p_1()
                        .rounded(px(9.))
                        .bg(Palette::bg_base())
                        .border_1()
                        .border_color(Palette::border())
                        .gap_1()
                        .child(mode_pill(
                            "mode-video",
                            "Video",
                            IconName::Video,
                            is_video,
                            cx.listener(|this, _, _, cx| {
                                this.media_mode = MediaMode::Video;
                                cx.notify();
                            }),
                        ))
                        .child(mode_pill(
                            "mode-audio",
                            "Audio Only",
                            IconName::Headphones,
                            !is_video,
                            cx.listener(|this, _, _, cx| {
                                this.media_mode = MediaMode::Audio;
                                cx.notify();
                            }),
                        )),
                ),
        )
        .when(is_video, |el| {
            el.child(
                v_flex()
                    .gap_3()
                    .child(
                        // Resolution chips
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(Palette::fg_muted())
                                    .child("RESOLUTION & FRAME RATE"),
                            )
                            .child(
                                h_flex().flex_wrap().gap_2().children(
                                    info.video_formats.iter().enumerate().map(|(idx, fmt)| {
                                        let selected = app.selected_format_idx == idx;
                                        let est_label = fmt.estimated_bytes.map(|b| {
                                            model::format_bytes(model::scale_bytes_for_trim(
                                                b,
                                                info.duration_secs,
                                                Some(trim),
                                            ))
                                        });
                                        let meta = match est_label {
                                            Some(size) => format!("{} · {}", fmt.sublabel, size),
                                            None => fmt.sublabel.clone(),
                                        };
                                        div()
                                            .id(SharedString::from(format!("fmt-tier-{idx}")))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.selected_format_idx = idx;
                                                cx.notify();
                                            }))
                                            .px_3()
                                            .py_2()
                                            .rounded(px(8.))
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
                                            .child(
                                                v_flex()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(if selected {
                                                                Palette::accent()
                                                            } else {
                                                                Palette::fg_primary()
                                                            })
                                                            .child(fmt.label.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(Palette::fg_muted())
                                                            .child(meta),
                                                    ),
                                            )
                                    }),
                                ),
                            ),
                    )
                    .child(
                        // Container selector
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(Palette::fg_muted())
                                    .child("CONTAINER"),
                            )
                            .child(h_flex().gap_2().children(VideoContainer::ALL.into_iter().map(
                                |container| {
                                    let selected = app.video_container == container;
                                    div()
                                        .id(SharedString::from(format!("cont-{}", container.ext())))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.video_container = container;
                                            cx.notify();
                                        }))
                                        .px_3()
                                        .py_1p5()
                                        .rounded(px(7.))
                                        .border_1()
                                        .bg(if selected {
                                            Palette::bg_hover()
                                        } else {
                                            Palette::bg_elevated()
                                        })
                                        .border_color(if selected {
                                            Palette::accent()
                                        } else {
                                            Palette::border()
                                        })
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if selected {
                                            Palette::fg_primary()
                                        } else {
                                            Palette::fg_secondary()
                                        })
                                        .child(container.label())
                                },
                            ))),
                    )
                    .child(
                        // 9:16 Vertical Export selector (Shorts / Reels / TikTok)
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(Palette::fg_muted())
                                    .child("VERTICAL EXPORT (SHORTS / REELS / TIKTOK)"),
                            )
                            .child(h_flex().flex_wrap().gap_2().children(
                                VerticalExport::ALL.into_iter().map(|mode| {
                                    let selected = app.vertical_export == mode;
                                    div()
                                        .id(SharedString::from(format!("vert-{}", mode.label())))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.vertical_export = mode;
                                            cx.notify();
                                        }))
                                        .px_3()
                                        .py_1p5()
                                        .rounded(px(8.))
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
                                        .child(
                                            v_flex()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(if selected {
                                                            Palette::accent()
                                                        } else {
                                                            Palette::fg_primary()
                                                        })
                                                        .child(mode.label()),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(Palette::fg_muted())
                                                        .child(mode.description()),
                                                ),
                                        )
                                }),
                            )),
                    ),
            )
        })
        .when(!is_video, |el| {
            el.child(
                v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Palette::fg_muted())
                            .child("AUDIO CODEC"),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_2()
                            .children(AudioFormat::ALL.into_iter().map(|fmt| {
                                let selected = app.audio_format == fmt;
                                let est_meta = match estimate_audio_bytes(info, fmt, trim) {
                                    Some(b) => {
                                        format!("{} · {}", fmt.description(), model::format_bytes(b))
                                    }
                                    None => fmt.description().to_string(),
                                };
                                div()
                                    .id(SharedString::from(format!("audio-{}", fmt.ext())))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.audio_format = fmt;
                                        cx.notify();
                                    }))
                                    .px_3p5()
                                    .py_2()
                                    .rounded(px(8.))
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
                                    .child(
                                        v_flex()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(if selected {
                                                        Palette::accent()
                                                    } else {
                                                        Palette::fg_primary()
                                                    })
                                                    .child(fmt.label()),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(Palette::fg_muted())
                                                    .child(est_meta),
                                            ),
                                    )
                            })),
                    ),
            )
        })
}

fn render_vod_trimmer_card(
    app: &KlipboxApp,
    info: &MediaInfo,
    stacked_inputs: bool,
    cx: &mut Context<KlipboxApp>,
) -> impl IntoElement {
    let total_dur = info.duration_secs.unwrap_or(0);
    let range = app.current_trim_range(cx);
    let clip_dur = range.clip_duration();

    let (start_pct, width_pct) = if total_dur > 0 {
        let s = (range.start_secs as f32 / total_dur as f32).clamp(0.0, 1.0);
        let e = (range.end_secs as f32 / total_dur as f32).clamp(s, 1.0);
        (s, (e - s).max(0.015))
    } else {
        (0.0, 1.0)
    };

    v_flex()
        .gap_3()
        .p_4()
        .rounded(px(12.))
        .bg(Palette::bg_surface())
        .border_1()
        .border_color(if app.trim_enabled {
            Palette::accent().alpha(0.45)
        } else {
            Palette::border()
        })
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .size(px(30.))
                                .rounded(px(8.))
                                .bg(if app.trim_enabled {
                                    Palette::accent().alpha(0.16)
                                } else {
                                    Palette::bg_elevated()
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    Icon::new(IconName::Scissors)
                                        .small()
                                        .text_color(if app.trim_enabled {
                                            Palette::accent()
                                        } else {
                                            Palette::fg_muted()
                                        }),
                                ),
                        )
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(Palette::fg_primary())
                                        .child("VOD Clip / Time-Range Trimmer"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(Palette::fg_muted())
                                        .child("Download just a segment of long Twitch/Kick VODs or YouTube videos"),
                                ),
                        ),
                )
                .child(
                    Switch::new("trim-enable-switch")
                        .checked(app.trim_enabled)
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.trim_enabled = *checked;
                            cx.notify();
                        })),
                ),
        )
        .when(app.trim_enabled, |el| {
            el.child(
                v_flex()
                    .gap_3()
                    .pt_1()
                    // Visual Timeline Bar
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .h(px(12.))
                                    .rounded(px(6.))
                                    .bg(Palette::bg_base())
                                    .border_1()
                                    .border_color(Palette::border())
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .bottom_0()
                                            .left(relative(start_pct))
                                            .w(relative(width_pct))
                                            .rounded(px(5.))
                                            .bg(Palette::accent()),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .justify_between()
                                    .text_xs()
                                    .text_color(Palette::fg_muted())
                                    .child("00:00:00")
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(Palette::accent())
                                            .child(format!(
                                                "Clip length: {}",
                                                model::format_duration_compact(clip_dur)
                                            )),
                                    )
                                    .child(model::format_hms(total_dur)),
                            ),
                    )
                    // Start & End Inputs + Quick Nudges
                    .child(
                        div()
                            .flex()
                            .when(stacked_inputs, |el| el.flex_col().items_stretch())
                            .when(!stacked_inputs, |el| el.flex_row().items_end())
                            .gap_3()
                            .child(
                                v_flex()
                                    .flex_1()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(Palette::fg_muted())
                                            .child("START (HH:MM:SS)"),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .child(Input::new(&app.trim_start_input)),
                                            )
                                            .child(
                                                Button::new("trim-start-minus")
                                                    .small()
                                                    .label("-30s")
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.nudge_trim_start(-30, window, cx);
                                                    })),
                                            )
                                            .child(
                                                Button::new("trim-start-plus")
                                                    .small()
                                                    .label("+30s")
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.nudge_trim_start(30, window, cx);
                                                    })),
                                            ),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(Palette::fg_muted())
                                            .child("END (HH:MM:SS)"),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .child(Input::new(&app.trim_end_input)),
                                            )
                                            .child(
                                                Button::new("trim-end-minus")
                                                    .small()
                                                    .label("-30s")
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.nudge_trim_end(-30, window, cx);
                                                    })),
                                            )
                                            .child(
                                                Button::new("trim-end-plus")
                                                    .small()
                                                    .label("+30s")
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.nudge_trim_end(30, window, cx);
                                                    })),
                                            ),
                                    ),
                            )
                            .child(
                                Button::new("trim-reset-full")
                                    .ghost()
                                    .small()
                                    .icon(IconName::RotateCcw)
                                    .label("Full")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.reset_trim_full(window, cx);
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
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(Palette::fg_primary())
                                            .child("Frame-Accurate Cut (Re-encode)"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(Palette::fg_muted())
                                            .child("Off = instant lossless stream copy · On = exact frame re-encode (slower)"),
                                    ),
                            )
                            .child(
                                Switch::new("trim-exact-cut-switch")
                                    .small()
                                    .checked(app.trim_exact_cut)
                                    .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                        this.trim_exact_cut = *checked;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
        })
}

fn render_action_bar(
    app: &KlipboxApp,
    info: &MediaInfo,
    estimated_bytes: Option<u64>,
    stacked: bool,
    cx: &mut Context<KlipboxApp>,
) -> impl IntoElement {
    let summary = match app.media_mode {
        MediaMode::Video => {
            let tier = info
                .video_formats
                .get(app.selected_format_idx)
                .map(|f| f.label.as_str())
                .unwrap_or("Best");
            if app.vertical_export.is_enabled() {
                format!(
                    "{} · {} · {}",
                    tier,
                    app.video_container.label(),
                    app.vertical_export.label()
                )
            } else {
                format!("{} · {}", tier, app.video_container.label())
            }
        }
        MediaMode::Audio => format!("Audio · {}", app.audio_format.label()),
    };

    let cta_label = if app.trim_enabled {
        "Download Trimmed Clip"
    } else {
        "Add to Queue & Download"
    };

    div()
        .flex()
        .when(stacked, |el| el.flex_col().items_stretch().gap_3())
        .when(!stacked, |el| el.flex_row().items_center().justify_between().gap_4())
        .p_4()
        .rounded(px(12.))
        .bg(Palette::bg_elevated())
        .border_1()
        .border_color(Palette::border_strong())
        .child(
            v_flex()
                .min_w_0()
                .gap_0p5()
                .child(
                    h_flex()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Palette::fg_primary())
                                .child(format!("Ready: {summary}")),
                        )
                        .when_some(estimated_bytes, |el, bytes| {
                            el.child(
                                div()
                                    .px_2()
                                    .py(px(1.))
                                    .rounded(px(6.))
                                    .bg(Palette::accent().alpha(0.16))
                                    .border_1()
                                    .border_color(Palette::accent().alpha(0.35))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(Palette::accent())
                                    .child(format!("Est. {}", model::format_bytes(bytes))),
                            )
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(Palette::fg_muted())
                        .truncate()
                        .child(format!(
                            "Saving to {}",
                            app.settings.download_dir.to_string_lossy()
                        )),
                ),
        )
        .child(
            Button::new("btn-start-download")
                .primary()
                .large()
                .icon(IconName::Download)
                .label(cta_label)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.enqueue_current_media(cx);
                })),
        )
}

fn render_empty_showcase(
    app: &KlipboxApp,
    tier: LayoutTier,
    _cx: &mut Context<KlipboxApp>,
) -> impl IntoElement {
    v_flex()
        .w_full()
        .min_w_0()
        .gap_4()
        .pt_2()
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .when(tier.is_compact(), |el| el.flex_col())
                .when(!tier.is_compact(), |el| el.flex_row().items_stretch())
                .gap_3p5()
                .child(platform_feature_card(
                    "YouTube",
                    "Videos, Shorts & Studio Audio",
                    "Download up to 4K 60fps in MP4/MKV/WebM or extract lossless FLAC, MP3, and OPUS.",
                    Palette::youtube(),
                ))
                .child(platform_feature_card(
                    "Twitch VODs",
                    "Full Broadcasts & Instant Clips",
                    "Grab multi-hour Twitch VODs or trim exact timestamp ranges without downloading the whole stream.",
                    Palette::twitch(),
                ))
                .child(platform_feature_card(
                    "Kick VODs",
                    "High-Bitrate Stream Archives",
                    "Native Kick VOD extraction with keyframe-accurate clipping and automatic ffmpeg muxing.",
                    Palette::kick(),
                )),
        )
        .when(app.is_analyzing, |el| {
            el.child(
                h_flex()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .p_4()
                    .rounded(px(10.))
                    .bg(Palette::bg_surface())
                    .border_1()
                    .border_color(Palette::border())
                    .child(
                        div()
                            .text_sm()
                            .text_color(Palette::fg_secondary())
                            .child("Inspecting stream metadata and available quality tiers..."),
                    ),
            )
        })
}

fn platform_feature_card(
    title: &'static str,
    subtitle: &'static str,
    body: &'static str,
    accent: Hsla,
) -> impl IntoElement {
    v_flex()
        .flex_1()
        .min_w_0()
        .gap_2()
        .p_4()
        .rounded(px(12.))
        .bg(Palette::bg_surface())
        .border_1()
        .border_color(Palette::border_subtle())
        .child(
            h_flex()
                .items_center()
                .gap_2()
                .child(div().size(px(8.)).flex_shrink_0().rounded_full().bg(accent))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(Palette::fg_primary())
                        .child(title),
                ),
        )
        .child(
            div()
                .w_full()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(accent)
                .child(subtitle),
        )
        .child(
            div()
                .w_full()
                .text_xs()
                .text_color(Palette::fg_muted())
                .child(body),
        )
}

fn mode_pill(
    id: &'static str,
    label: &'static str,
    icon: IconName,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .cursor_pointer()
        .on_click(on_click)
        .flex()
        .items_center()
        .gap_1p5()
        .px_3()
        .py_1p5()
        .rounded(px(7.))
        .bg(if active {
            Palette::accent()
        } else {
            Palette::bg_base()
        })
        .child(
            Icon::new(icon)
                .xsmall()
                .text_color(if active {
                    Palette::accent_fg()
                } else {
                    Palette::fg_muted()
                }),
        )
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if active {
                    Palette::accent_fg()
                } else {
                    Palette::fg_secondary()
                })
                .child(label),
        )
}
