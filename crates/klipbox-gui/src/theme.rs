use crate::model::{Platform, StudioTheme};
use gpui_kit::component::{Theme, ThemeColor, ThemeMode};
use gpui_kit::{App, Hsla, px, rgb};
use std::borrow::Cow;
use std::sync::Once;
use std::sync::atomic::{AtomicU8, Ordering};

pub const STUDIO_FONT: &str = "Plus Jakarta Sans";

static ACTIVE_THEME: AtomicU8 = AtomicU8::new(0);
static FONTS_REGISTERED: Once = Once::new();

/// Embeds and registers the Plus Jakarta Sans studio font family into GPUI (once).
pub fn register_fonts(cx: &mut App) {
    FONTS_REGISTERED.call_once(|| {
        let fonts: Vec<Cow<'static, [u8]>> = vec![
            Cow::Borrowed(include_bytes!("../../../assets/fonts/PlusJakartaSans-Regular.ttf")),
            Cow::Borrowed(include_bytes!("../../../assets/fonts/PlusJakartaSans-Medium.ttf")),
            Cow::Borrowed(include_bytes!("../../../assets/fonts/PlusJakartaSans-SemiBold.ttf")),
            Cow::Borrowed(include_bytes!("../../../assets/fonts/PlusJakartaSans-Bold.ttf")),
        ];
        let _ = cx.text_system().add_fonts(fonts);
    });
}

#[derive(Clone, Copy)]
pub struct ThemeTokens {
    pub bg_base: u32,
    pub bg_sidebar: u32,
    pub bg_surface: u32,
    pub bg_elevated: u32,
    pub bg_hover: u32,
    pub bg_active: u32,
    pub border: u32,
    pub border_subtle: u32,
    pub border_strong: u32,
    pub fg_primary: u32,
    pub fg_secondary: u32,
    pub fg_muted: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub accent_active: u32,
    pub accent_amber: u32,
    pub accent_fg: u32,
}

pub const fn tokens_for(theme: StudioTheme) -> ThemeTokens {
    match theme {
        StudioTheme::Obsidian => ThemeTokens {
            bg_base: 0x0B0C0F,
            bg_sidebar: 0x0E1015,
            bg_surface: 0x13161D,
            bg_elevated: 0x1A1E28,
            bg_hover: 0x212634,
            bg_active: 0x282E3F,
            border: 0x242936,
            border_subtle: 0x1C202B,
            border_strong: 0x343B4E,
            fg_primary: 0xF3F5F9,
            fg_secondary: 0xA6AEBF,
            fg_muted: 0x6E768A,
            accent: 0xFF6B35,
            accent_hover: 0xFF7F50,
            accent_active: 0xE85925,
            accent_amber: 0xF59E0B,
            accent_fg: 0x0B0C0F,
        },
        StudioTheme::MidnightIndigo => ThemeTokens {
            bg_base: 0x090C15,
            bg_sidebar: 0x0C101C,
            bg_surface: 0x111728,
            bg_elevated: 0x182036,
            bg_hover: 0x202A45,
            bg_active: 0x283456,
            border: 0x24304E,
            border_subtle: 0x1A233A,
            border_strong: 0x35456B,
            fg_primary: 0xF1F5FF,
            fg_secondary: 0xA3B1D1,
            fg_muted: 0x6B7A9E,
            accent: 0x6366F1,
            accent_hover: 0x818CF8,
            accent_active: 0x4F46E5,
            accent_amber: 0x38BDF8,
            accent_fg: 0xF8FAFC,
        },
        StudioTheme::EmeraldNoir => ThemeTokens {
            bg_base: 0x080E0C,
            bg_sidebar: 0x0B1310,
            bg_surface: 0x101B17,
            bg_elevated: 0x162520,
            bg_hover: 0x1D3029,
            bg_active: 0x243B33,
            border: 0x21362E,
            border_subtle: 0x182923,
            border_strong: 0x2F4C41,
            fg_primary: 0xF0F9F5,
            fg_secondary: 0xA1BEB3,
            fg_muted: 0x69877C,
            accent: 0x10B981,
            accent_hover: 0x34D399,
            accent_active: 0x059669,
            accent_amber: 0x2DD4BF,
            accent_fg: 0x06130E,
        },
        StudioTheme::CrimsonBroadcast => ThemeTokens {
            bg_base: 0x0F0B0D,
            bg_sidebar: 0x140E11,
            bg_surface: 0x1B1317,
            bg_elevated: 0x251A20,
            bg_hover: 0x30222A,
            bg_active: 0x3B2A34,
            border: 0x36242E,
            border_subtle: 0x281B22,
            border_strong: 0x4D3442,
            fg_primary: 0xFAF3F6,
            fg_secondary: 0xC2ABB5,
            fg_muted: 0x8A717D,
            accent: 0xF43F5E,
            accent_hover: 0xFB7185,
            accent_active: 0xE11D48,
            accent_amber: 0xFB923C,
            accent_fg: 0xFFF1F2,
        },
    }
}

pub fn active_theme() -> StudioTheme {
    StudioTheme::from_u8(ACTIVE_THEME.load(Ordering::Relaxed))
}

#[inline]
fn current_tokens() -> ThemeTokens {
    tokens_for(active_theme())
}

/// Preview swatch colors `(surface, elevated, accent)` for Settings theme cards.
pub fn preview_swatches(theme: StudioTheme) -> (Hsla, Hsla, Hsla) {
    let t = tokens_for(theme);
    (
        rgb(t.bg_surface).into(),
        rgb(t.bg_elevated).into(),
        rgb(t.accent).into(),
    )
}

/// Klipbox — Dynamic Dark Studio palette constants.
///
/// Reads from the active [`StudioTheme`] so switching themes in Settings
/// re-skins the entire app immediately.
pub struct Palette;

impl Palette {
    // Core surfaces
    pub fn bg_base() -> Hsla {
        rgb(current_tokens().bg_base).into()
    }
    pub fn bg_sidebar() -> Hsla {
        rgb(current_tokens().bg_sidebar).into()
    }
    pub fn bg_surface() -> Hsla {
        rgb(current_tokens().bg_surface).into()
    }
    pub fn bg_elevated() -> Hsla {
        rgb(current_tokens().bg_elevated).into()
    }
    pub fn bg_hover() -> Hsla {
        rgb(current_tokens().bg_hover).into()
    }
    pub fn bg_active() -> Hsla {
        rgb(current_tokens().bg_active).into()
    }

    // Borders
    pub fn border() -> Hsla {
        rgb(current_tokens().border).into()
    }
    pub fn border_subtle() -> Hsla {
        rgb(current_tokens().border_subtle).into()
    }
    pub fn border_strong() -> Hsla {
        rgb(current_tokens().border_strong).into()
    }

    // Typography
    pub fn fg_primary() -> Hsla {
        rgb(current_tokens().fg_primary).into()
    }
    pub fn fg_secondary() -> Hsla {
        rgb(current_tokens().fg_secondary).into()
    }
    pub fn fg_muted() -> Hsla {
        rgb(current_tokens().fg_muted).into()
    }

    // Signature accent
    pub fn accent() -> Hsla {
        rgb(current_tokens().accent).into()
    }
    pub fn accent_hover() -> Hsla {
        rgb(current_tokens().accent_hover).into()
    }
    pub fn accent_active() -> Hsla {
        rgb(current_tokens().accent_active).into()
    }
    pub fn accent_amber() -> Hsla {
        rgb(current_tokens().accent_amber).into()
    }
    pub fn accent_fg() -> Hsla {
        rgb(current_tokens().accent_fg).into()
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

/// Applies the chosen [`StudioTheme`] to both [`Palette`] and `gpui-kit` so all
/// built-in components (`Button`, `Input`, `Progress`, `Switch`, `TitleBar`,
/// scrollbars, popovers, tooltips) immediately match the selected theme.
pub fn apply_studio_theme(studio_theme: StudioTheme, cx: &mut App) {
    ACTIVE_THEME.store(studio_theme.to_u8(), Ordering::Relaxed);
    register_fonts(cx);

    // Switch to dark mode first so dark defaults initialize cleanly.
    Theme::change(ThemeMode::Dark, None, cx);

    // Override theme tokens with the selected Studio palette.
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

/// Returns the signature accent color for a given media platform.
pub fn platform_color(platform: Platform) -> Hsla {
    match platform {
        Platform::YouTube => Palette::youtube(),
        Platform::Twitch => Palette::twitch(),
        Platform::Kick => Palette::kick(),
        Platform::Other => Palette::accent(),
    }
}

/// Helper to format a human-readable platform badge label.
pub fn platform_tint(color: Hsla) -> Hsla {
    color.alpha(0.14)
}

pub fn platform_border(color: Hsla) -> Hsla {
    color.alpha(0.38)
}
