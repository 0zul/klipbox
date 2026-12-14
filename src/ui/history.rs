use crate::model::HistoryEntry;
use crate::theme::{Palette, platform_border, platform_tint};
use crate::ui::{KlipboxApp, LayoutTier, NavTab};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render_history(
    app: &KlipboxApp,
    _tier: LayoutTier,
    _window: &mut Window,
    cx: &mut Context<KlipboxApp>,
) -> impl IntoElement {
    let history_rows: Vec<AnyElement> = app
        .history
        .iter()
        .map(|entry| render_history_row(entry, cx).into_any_element())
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
                                .child("Download History"),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(Palette::fg_muted())
                                .child(format!("{} completed downloads", app.history.len())),
                        ),
                )
                .when(!app.history.is_empty(), |el| {
                    el.child(
                        Button::new("history-clear-all")
                            .ghost()
                            .small()
                            .icon(IconName::Trash)
                            .label("Clear History")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.clear_history(cx);
                            })),
                    )
                }),
        )
        .when(app.history.is_empty(), |el| {
            el.child(
                v_flex()
                    .items_center()
                    .justify_center()
                    .gap_2p5()
                    .py_12()
                    .rounded(px(12.))
                    .bg(Palette::bg_surface())
                    .border_1()
                    .border_color(Palette::border_subtle())
                    .child(
                        Icon::new(IconName::Clock)
                            .large()
                            .text_color(Palette::fg_muted()),
                    )
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Palette::fg_primary())
                            .child("No completed downloads yet"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(Palette::fg_muted())
                            .child("Finished videos, audio tracks, and VOD clips will appear here."),
                    ),
            )
        })
        .when(!history_rows.is_empty(), |el| {
            el.child(v_flex().gap_2p5().children(history_rows))
        })
}

fn render_history_row(entry: &HistoryEntry, cx: &mut Context<KlipboxApp>) -> impl IntoElement {
    let id = entry.id;
    let accent = crate::theme::platform_color(entry.platform);
    let url = entry.url.clone();
    let reveal_path = entry
        .output_path
        .clone()
        .unwrap_or_else(|| entry.output_dir.clone());
    let timestamp = entry.completed_at.format("%Y-%m-%d %H:%M UTC").to_string();

    h_flex()
        .items_center()
        .justify_between()
        .gap_3()
        .p_3p5()
        .rounded(px(10.))
        .bg(Palette::bg_surface())
        .border_1()
        .border_color(Palette::border())
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_3()
                .child(div().size(px(8.)).rounded_full().bg(accent))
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
                                .child(entry.title.clone()),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .text_color(Palette::fg_muted())
                                .child(
                                    div()
                                        .px_1p5()
                                        .py(px(1.))
                                        .rounded(px(4.))
                                        .bg(platform_tint(accent))
                                        .border_1()
                                        .border_color(platform_border(accent))
                                        .text_color(Palette::fg_primary())
                                        .child(entry.platform.short_tag()),
                                )
                                .child(entry.uploader.clone())
                                .child("·")
                                .child(entry.format_badge.clone())
                                .when_some(entry.trim_label.clone(), |el, trim| {
                                    el.child("·")
                                        .child(div().text_color(Palette::accent()).child(trim))
                                })
                                .child("·")
                                .child(timestamp),
                        ),
                ),
        )
        .child(
            h_flex()
                .items_center()
                .gap_1p5()
                .child(
                    Button::new(SharedString::from(format!("hist-studio-{id}")))
                        .ghost()
                        .xsmall()
                        .icon(IconName::RotateCcw)
                        .label("Load in Studio")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.url_input.update(cx, |s, cx| {
                                s.set_value(url.clone(), window, cx);
                            });
                            this.active_tab = NavTab::Studio;
                            this.analyze_current_url(window, cx);
                        })),
                )
                .child(
                    Button::new(SharedString::from(format!("hist-reveal-{id}")))
                        .small()
                        .icon(IconName::FolderOpen)
                        .label("Reveal")
                        .on_click(move |_, _, _| {
                            KlipboxApp::open_in_explorer(&reveal_path);
                        }),
                ),
        )
}
