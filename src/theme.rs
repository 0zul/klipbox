use gpui_kit::component::{Theme, ThemeColor, ThemeMode};
use gpui_kit::{App, Hsla, px, rgb};
use std::borrow::Cow;

pub const STUDIO_FONT: &str = "Plus Jakarta Sans";

/// Embeds and registers the Plus Jakarta Sans studio font family into GPUI.
pub fn register_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/PlusJakartaSans-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/PlusJakartaSans-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/PlusJakartaSans-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/PlusJakartaSans-Bold.ttf")),
    ];
    let _ = cx.text_system().add_fonts(fonts);
}

/// Klipbox — Obsidian Dark Studio palette constants.
///
/// Deep matte charcoal surfaces, crisp 1px hairline borders, high-contrast
/// typography, an electric coral/amber signature accent, and vibrant platform
/// accents for YouTube, Twitch, and Kick.
pub struct Palette;

impl Palette {
    // Core Obsidian surfaces
    pub fn bg_base() -> Hsla {
        rgb(0x0B0C0F).into()
    }
    pub fn bg_sidebar() -> Hsla {
        rgb(0x0E1015).into()
    }
    pub fn bg_surface() -> Hsla {
        rgb(0x13161D).into()
    }
    pub fn bg_elevated() -> Hsla {
        rgb(0x1A1E28).into()
    }
    pub fn bg_hover() -> Hsla {
        rgb(0x212634).into()
    }
    pub fn bg_active() -> Hsla {
        rgb(0x282E3F).into()
    }

    // Borders
    pub fn border() -> Hsla {
        rgb(0x242936).into()
    }
    pub fn border_subtle() -> Hsla {
        rgb(0x1C202B).into()
    }
    pub fn border_strong() -> Hsla {
        rgb(0x343B4E).into()
    }

    // Typography
    pub fn fg_primary() -> Hsla {
        rgb(0xF3F5F9).into()
    }
    pub fn fg_secondary() -> Hsla {
        rgb(0xA6AEBF).into()
    }
    pub fn fg_muted() -> Hsla {
        rgb(0x6E768A).into()
    }

    // Klipbox signature accent (Electric Coral -> Warm Amber)
    pub fn accent() -> Hsla {
        rgb(0xFF6B35).into()
    }
    pub fn accent_hover() -> Hsla {
        rgb(0xFF7F50).into()
    }
    pub fn accent_active() -> Hsla {
        rgb(0xE85925).into()
    }
    pub fn accent_amber() -> Hsla {
        rgb(0xF59E0B).into()
    }
    pub fn accent_fg() -> Hsla {
        rgb(0x0B0C0F).into()
    }

    // Platform signature accents
    pub fn youtube() -> Hsla {
        rgb(0xFF2E4C).into()
    }
    pub fn twitch() -> Hsla {
        rgb(0x9146FF).into()
    }
    pub fn kick() -> Hsla {
        rgb(0x53FC18).into()
    }

    // Semantic statuses
    pub fn success() -> Hsla {
        rgb(0x22C55E).into()
    }
    pub fn warning() -> Hsla {
        rgb(0xF59E0B).into()
    }
    pub fn danger() -> Hsla {
        rgb(0xEF4444).into()
    }
    pub fn info() -> Hsla {
        rgb(0x38BDF8).into()
    }
}

/// Applies the Obsidian Dark Studio theme to `gpui-kit` so all built-in
/// components (`Button`, `Input`, `Progress`, `Switch`, `TitleBar`, scrollbars,
/// popovers, tooltips) seamlessly match Klipbox's aesthetic.
pub fn apply_obsidian_theme(cx: &mut App) {
    register_fonts(cx);

    // Switch to dark mode first so dark defaults initialize cleanly.
    Theme::change(ThemeMode::Dark, None, cx);

    // Override theme tokens with our Obsidian Dark Studio palette.
    Theme::update(cx, |theme| {
        theme.font_family = STUDIO_FONT.into();
        theme.mono_font_family = "Cascadia Mono".into();
        theme.font_size = px(14.);
        theme.mono_font_size = px(12.5);
        theme.radius = px(8.);
        theme.radius_lg = px(12.);
        theme.shadow = false;
        theme.focus_ring = true;

        let c: &mut ThemeColor = &mut theme.colors;

        // Core backgrounds & text
        c.background = Palette::bg_base();
        c.foreground = Palette::fg_primary();
        c.muted = Palette::bg_surface();
        c.muted_foreground = Palette::fg_muted();
        c.border = Palette::border();
        c.input = Palette::border_strong();
        c.ring = Palette::accent();
        c.caret = Palette::accent();
        c.selection = Palette::accent().alpha(0.28);

        // Title bar & status bar
        c.title_bar = Palette::bg_sidebar();
        c.title_bar_border = Palette::border_subtle();
        c.status_bar = Palette::bg_sidebar();
        c.status_bar_border = Palette::border_subtle();

        // Sidebar
        c.sidebar = Palette::bg_sidebar();
        c.sidebar_foreground = Palette::fg_secondary();
        c.sidebar_border = Palette::border_subtle();
        c.sidebar_accent = Palette::bg_elevated();
        c.sidebar_accent_foreground = Palette::fg_primary();
        c.sidebar_primary = Palette::accent();
        c.sidebar_primary_foreground = Palette::accent_fg();

        // Surfaces & popovers
        c.popover = Palette::bg_elevated();
        c.popover_foreground = Palette::fg_primary();
        c.group_box = Palette::bg_surface();
        c.group_box_foreground = Palette::fg_primary();
        c.accordion = Palette::bg_surface();
        c.overlay = rgb(0x000000).into();
        c.overlay = c.overlay.alpha(0.65);

        // Primary accent (Electric Coral)
        c.primary = Palette::accent();
        c.primary_hover = Palette::accent_hover();
        c.primary_active = Palette::accent_active();
        c.primary_foreground = Palette::accent_fg();

        c.button_primary = Palette::accent();
        c.button_primary_hover = Palette::accent_hover();
        c.button_primary_active = Palette::accent_active();
        c.button_primary_foreground = Palette::accent_fg();

        // Secondary & default buttons
        c.secondary = Palette::bg_elevated();
        c.secondary_hover = Palette::bg_hover();
        c.secondary_active = Palette::bg_active();
        c.secondary_foreground = Palette::fg_primary();

        c.button = Palette::bg_elevated();
        c.button_hover = Palette::bg_hover();
        c.button_active = Palette::bg_active();
        c.button_foreground = Palette::fg_primary();

        c.button_secondary = Palette::bg_surface();
        c.button_secondary_hover = Palette::bg_elevated();
        c.button_secondary_active = Palette::bg_hover();
        c.button_secondary_foreground = Palette::fg_secondary();

        // Accent hover surfaces
        c.accent = Palette::bg_hover();
        c.accent_foreground = Palette::fg_primary();

        // Lists & tables
        c.list = Palette::bg_surface();
        c.list_even = Palette::bg_base();
        c.list_head = Palette::bg_sidebar();
        c.list_hover = Palette::bg_elevated();
        c.list_active = Palette::bg_hover();
        c.list_active_border = Palette::accent();
        c.list_highlight_foreground = Palette::accent();

        // Tabs
        c.tab_bar = Palette::bg_surface();
        c.tab_bar_segmented = Palette::bg_base();
        c.tab = Palette::bg_surface();
        c.tab_foreground = Palette::fg_muted();
        c.tab_active = Palette::bg_elevated();
        c.tab_active_foreground = Palette::fg_primary();

        // Controls
        c.progress_bar = Palette::accent();
        c.switch = Palette::bg_active();
        c.switch_thumb = Palette::fg_primary();
        c.slider_bar = Palette::accent();
        c.slider_thumb = Palette::fg_primary();

        // Scrollbars
        c.scrollbar = Palette::bg_base().alpha(0.0);
        c.scrollbar_thumb = Palette::border_strong().alpha(0.75);
        c.scrollbar_thumb_hover = Palette::fg_muted();

        // Semantic statuses
        c.success = Palette::success();
        c.success_hover = rgb(0x16A34A).into();
        c.success_active = rgb(0x15803D).into();
        c.success_foreground = Palette::bg_base();

        c.warning = Palette::warning();
        c.warning_hover = rgb(0xD97706).into();
        c.warning_active = rgb(0xB45309).into();
        c.warning_foreground = Palette::bg_base();

        c.danger = Palette::danger();
        c.danger_hover = rgb(0xDC2626).into();
        c.danger_active = rgb(0xB91C1C).into();
        c.danger_foreground = Palette::fg_primary();

        c.button_danger = Palette::danger();
        c.button_danger_hover = rgb(0xDC2626).into();
        c.button_danger_active = rgb(0xB91C1C).into();
        c.button_danger_foreground = Palette::fg_primary();

        c.info = Palette::info();
        c.info_hover = rgb(0x0EA5E9).into();
        c.info_active = rgb(0x0284C7).into();
        c.info_foreground = Palette::bg_base();

        c.link = Palette::accent();
        c.link_hover = Palette::accent_hover();
        c.link_active = Palette::accent_active();
    });
}

/// Helper to format a human-readable platform badge label.
pub fn platform_tint(color: Hsla) -> Hsla {
    color.alpha(0.14)
}

pub fn platform_border(color: Hsla) -> Hsla {
    color.alpha(0.38)
}
