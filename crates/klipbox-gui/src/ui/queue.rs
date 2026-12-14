use crate::model::{self, DownloadJob, DownloadStatus};
use crate::theme::{Palette, platform_border, platform_tint};
use crate::ui::{KlipboxApp, LayoutTier, NavTab};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render_queue(
    app: &KlipboxApp,
    tier: LayoutTier,
    _window: &mut Window,
    cx: &mut Context<KlipboxApp>,
) -> impl IntoElement {
    let active_count = app.jobs.iter().filter(|j| j.status.is_active()).count();
    let has_finished = app.jobs.iter().any(|j| !j.status.is_active());
    let job_cards: Vec<AnyElement> = app
        .jobs
        .iter()
        .map(|job| render_job_card(job, tier, cx).into_any_element())
        .collect();

    v_flex()
        .w_full()
        .max_w(px(1600.))
        .mx_auto()
        .gap_5()
        .child(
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
                                .child("Download Queue"),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(Palette::fg_muted())
                                .child(format!(
                                    "{active_count} active · {} total in session",
                                    app.jobs.len()
                                )),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .when(has_finished, |el| {
                            el.child(
                                Button::new("queue-clear-finished")
                                    .ghost()
                                    .small()
                                    .icon(IconName::Trash)
                                    .label("Clear Finished")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.clear_finished_jobs(cx);
                                    })),
                            )
                        })
                        .child(
                            Button::new("queue-open-folder")
                                .small()
                                .icon(IconName::FolderOpen)
                                .label("Open Folder")
                                .on_click(cx.listener(|this, _, _, _| {
                                    KlipboxApp::open_in_explorer(&this.settings.download_dir);
                                })),
                        ),
                ),
        )
        .when(app.jobs.is_empty(), |el| {
            el.child(
                v_flex()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .py_12()
                    .rounded(px(12.))
                    .bg(Palette::bg_surface())
                    .border_1()
                    .border_color(Palette::border_subtle())
                    .child(
                        Icon::new(IconName::Download)
                            .large()
                            .text_color(Palette::fg_muted()),
                    )
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Palette::fg_primary())
                            .child("Queue is empty"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(Palette::fg_muted())
                            .child("Analyze a YouTube video, Twitch VOD, or Kick VOD in Studio to start downloading."),
                    )
                    .child(
                        Button::new("queue-goto-studio")
                            .primary()
                            .small()
                            .icon(IconName::Sparkles)
                            .label("Go to Studio")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_tab = NavTab::Studio;
                                cx.notify();
                            })),
                    ),
            )
        })
        .when(!job_cards.is_empty(), |el| {
            el.child(v_flex().gap_3().children(job_cards))
        })
}

fn render_job_card(
    job: &DownloadJob,
    tier: LayoutTier,
    cx: &mut Context<KlipboxApp>,
) -> impl IntoElement {
    let job_id = job.id;
    let accent = crate::theme::platform_color(job.platform);
    let status_color = match &job.status {
        DownloadStatus::Queued => Palette::fg_muted(),
        DownloadStatus::Downloading => Palette::accent(),
        DownloadStatus::Paused => Palette::warning(),
        DownloadStatus::PostProcessing => Palette::accent_amber(),
        DownloadStatus::Completed => Palette::success(),
        DownloadStatus::Failed(_) => Palette::danger(),
        DownloadStatus::Cancelled => Palette::fg_muted(),
    };

    let progress_color = match &job.status {
        DownloadStatus::Completed => Palette::success(),
        DownloadStatus::Paused => Palette::warning(),
        DownloadStatus::PostProcessing => Palette::accent_amber(),
        DownloadStatus::Failed(_) => Palette::danger(),
        _ => accent,
    };

    let output_target = job
        .output_path
        .clone()
        .unwrap_or_else(|| job.output_dir.clone());

    h_flex()
        .gap_3p5()
        .p_3p5()
        .rounded(px(12.))
        .bg(Palette::bg_surface())
        .border_1()
        .border_color(Palette::border())
        .child(
            // Platform accent vertical bar
            div()
                .w(px(3.))
                .self_stretch()
                .rounded_full()
                .bg(accent),
        )
        .when(!tier.is_compact(), |el| {
            el.child(
                // Compact Thumbnail
                div()
                    .w(if tier.is_wide() { px(148.) } else { px(128.) })
                    .h(if tier.is_wide() { px(84.) } else { px(72.) })
                    .flex_shrink_0()
                    .rounded(px(7.))
                    .overflow_hidden()
                    .bg(Palette::bg_elevated())
                    .border_1()
                    .border_color(Palette::border_subtle())
                    .when_some(job.thumbnail_path.clone(), |el, path| {
                        el.child(img(path).size_full().object_fit(ObjectFit::Cover))
                    })
                    .when(job.thumbnail_path.is_none(), |el| {
                        el.flex().items_center().justify_center().child(
                            Icon::new(IconName::Film)
                                .small()
                                .text_color(Palette::fg_muted()),
                        )
                    }),
            )
        })
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_2()
                .child(
                    h_flex()
                        .items_start()
                        .justify_between()
                        .gap_2()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(Palette::fg_primary())
                                        .truncate()
                                        .child(job.title.clone()),
                                )
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .px_1p5()
                                                .py(px(1.))
                                                .rounded(px(4.))
                                                .bg(platform_tint(accent))
                                                .border_1()
                                                .border_color(platform_border(accent))
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(Palette::fg_primary())
                                                .child(job.platform.short_tag()),
                                        )
                                        .child(
                                            div()
                                                .px_1p5()
                                                .py(px(1.))
                                                .rounded(px(4.))
                                                .bg(Palette::bg_elevated())
                                                .text_xs()
                                                .text_color(Palette::fg_secondary())
                                                .child(job.format_badge()),
                                        )
                                        .when_some(job.trim, |el, trim| {
                                            el.child(
                                                h_flex()
                                                    .items_center()
                                                    .gap_1()
                                                    .px_1p5()
                                                    .py(px(1.))
                                                    .rounded(px(4.))
                                                    .bg(Palette::accent().alpha(0.15))
                                                    .text_xs()
                                                    .text_color(Palette::accent())
                                                    .child(format!(
                                                        "{} – {}",
                                                        model::format_hms(trim.start_secs),
                                                        model::format_hms(trim.end_secs)
                                                    )),
                                            )
                                        }),
                                ),
                        )
                        .child(
                            // Status + Action Buttons
                            h_flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(2.))
                                        .rounded(px(999.))
                                        .bg(status_color.alpha(0.16))
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(status_color)
                                        .child(job.status.label()),
                                )
                                .when(job.status.is_running(), |el| {
                                    el.child(
                                        Button::new(SharedString::from(format!("pause-{job_id}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::Pause)
                                            .tooltip("Pause download")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.pause_job(job_id, cx);
                                            })),
                                    )
                                })
                                .when(matches!(job.status, DownloadStatus::Paused), |el| {
                                    el.child(
                                        Button::new(SharedString::from(format!("resume-{job_id}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::Play)
                                            .tooltip("Resume download")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.resume_job(job_id, cx);
                                            })),
                                    )
                                })
                                .when(job.status.is_active(), |el| {
                                    el.child(
                                        Button::new(SharedString::from(format!("cancel-{job_id}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::X)
                                            .tooltip("Cancel download")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.cancel_job(job_id, cx);
                                            })),
                                    )
                                })
                                .when(
                                    matches!(
                                        job.status,
                                        DownloadStatus::Failed(_) | DownloadStatus::Cancelled
                                    ),
                                    |el| {
                                        el.child(
                                            Button::new(SharedString::from(format!(
                                                "retry-{job_id}"
                                            )))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::RotateCcw)
                                            .tooltip("Retry download")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.start_job(job_id, cx);
                                            })),
                                        )
                                    },
                                )
                                .when(matches!(job.status, DownloadStatus::Completed), |el| {
                                    let target = output_target.clone();
                                    el.child(
                                        Button::new(SharedString::from(format!("reveal-{job_id}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::FolderOpen)
                                            .tooltip("Reveal in Explorer")
                                            .on_click(move |_, _, _| {
                                                KlipboxApp::open_in_explorer(&target);
                                            }),
                                    )
                                })
                                .when(!job.status.is_active(), |el| {
                                    el.child(
                                        Button::new(SharedString::from(format!("remove-{job_id}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::Trash)
                                            .tooltip("Remove from queue")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.remove_job(job_id, cx);
                                            })),
                                    )
                                }),
                        ),
                )
                // Progress Bar & Telemetry
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            Progress::new(SharedString::from(format!("prog-{job_id}")))
                                .small()
                                .value(job.progress)
                                .color(progress_color),
                        )
                        .child(
                            h_flex()
                                .justify_between()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child(format!("{:.1}% · {}", job.progress, job.total_size))
                                .child(match &job.status {
                                    DownloadStatus::Failed(err) => err.clone(),
                                    DownloadStatus::Paused => "Paused — click Resume to continue".into(),
                                    _ => format!("Speed: {} · ETA: {}", job.speed, job.eta),
                                }),
                        ),
                ),
        )
}
