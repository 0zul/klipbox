use clap::builder::styling::{AnsiColor, Effects, Styles};
use console::style;
use indicatif::{ProgressBar, ProgressStyle};
use klipbox_core::model::{DownloadStatus, LiveStatus, Platform};
use std::time::Duration;

/// Styled clap help palette matching Klipbox's Obsidian Dark Studio theme.
pub fn clap_styles() -> Styles {
    Styles::styled()
        .header(AnsiColor::Yellow.on_default() | Effects::BOLD)
        .usage(AnsiColor::Yellow.on_default() | Effects::BOLD)
        .literal(AnsiColor::Cyan.on_default() | Effects::BOLD)
        .placeholder(AnsiColor::BrightBlack.on_default())
        .valid(AnsiColor::Green.on_default() | Effects::BOLD)
        .invalid(AnsiColor::Red.on_default() | Effects::BOLD)
        .error(AnsiColor::Red.on_default() | Effects::BOLD)
}

pub fn help_banner() -> String {
    format!(
        "{}  {} {}",
        style(" KLIPBOX ").bold().black().on_yellow(),
        style(format!("v{}", env!("CARGO_PKG_VERSION"))).bold().white(),
        style("· Media Studio CLI").dim(),
    )
}

pub fn quick_start_footer() -> String {
    format!(
        "{}\n  {}  {}\n  {}  {}\n  {}  {}\n  {}  {}\n  {}  {}\n  {}  {}",
        style("Quick Start Examples:").bold().yellow(),
        style("klipbox dl <URL>").cyan(),
        style("# Download best quality video").dim(),
        style("klipbox dl <URL> -a -f mp3").cyan(),
        style("# Extract MP3 audio").dim(),
        style("klipbox dl <URL> --start 01:00 --end 02:30 --vertical crop").cyan(),
        style("# Clip & export 9:16 Short").dim(),
        style("klipbox analyze <URL>").cyan(),
        style("# Inspect formats & sizes").dim(),
        style("klipbox engine status").cyan(),
        style("# Check yt-dlp, ffmpeg & aria2c").dim(),
        style("klipbox").cyan(),
        style("# Launch the Desktop Studio GUI").dim(),
    )
}

pub fn print_section_header(title: &str, subtitle: Option<&str>) {
    println!();
    match subtitle {
        Some(sub) => println!(
            "{} {} {}",
            style("╭─").dim(),
            style(title).bold().white(),
            style(format!("· {sub}")).dim()
        ),
        None => println!("{} {}", style("╭─").dim(), style(title).bold().white()),
    }
}

pub fn print_kv(label: &str, value: &str) {
    println!(
        "{} {:<14} {}",
        style("│").dim(),
        style(label).dim(),
        value
    );
}

pub fn print_section_footer(hint: Option<&str>) {
    match hint {
        Some(h) => println!("{} {}", style("╰─").dim(), style(h).dim()),
        None => println!("{}", style("╰──────────────────────────────").dim()),
    }
}

pub fn print_success(msg: &str) {
    println!("{} {}", style("✔").green().bold(), style(msg).white());
}

pub fn print_error(msg: &str) {
    eprintln!("{} {}", style("✖").red().bold(), style(msg).red());
}

pub fn print_hint(msg: &str) {
    eprintln!("{} {}", style("💡 Hint:").yellow().bold(), style(msg).dim());
}

pub fn platform_badge(platform: Platform) -> String {
    match platform {
        Platform::YouTube => format!("{}", style(" YouTube ").bold().white().on_red()),
        Platform::Twitch => format!("{}", style(" Twitch VOD ").bold().white().on_magenta()),
        Platform::Kick => format!("{}", style(" Kick VOD ").bold().black().on_green()),
        Platform::Other => format!("{}", style(" Web Media ").bold().black().on_yellow()),
    }
}

pub fn live_status_badge(status: LiveStatus) -> Option<String> {
    let label = status.badge_label()?;
    let styled = match status {
        LiveStatus::IsLive => style(format!(" ● {label} ")).bold().white().on_red(),
        LiveStatus::PostLive => style(format!(" ⏳ {label} ")).bold().black().on_yellow(),
        LiveStatus::WasLive => style(format!(" 📼 {label} ")).bold().white().on_blue(),
        LiveStatus::IsUpcoming => style(format!(" 🕒 {label} ")).bold().white().on_cyan(),
        LiveStatus::NotLive => return None,
    };
    Some(format!("{styled}"))
}

pub fn status_badge(status: &DownloadStatus) -> String {
    match status {
        DownloadStatus::Queued => format!("{}", style("○ Queued").dim()),
        DownloadStatus::Downloading => format!("{}", style("● Downloading").cyan().bold()),
        DownloadStatus::Paused => format!("{}", style("⏸ Paused").yellow().bold()),
        DownloadStatus::PostProcessing => format!("{}", style("⚙ Muxing").magenta().bold()),
        DownloadStatus::Completed => format!("{}", style("✔ Done").green().bold()),
        DownloadStatus::Failed(_) => format!("{}", style("✖ Failed").red().bold()),
        DownloadStatus::Cancelled => format!("{}", style("⊘ Cancelled").dim()),
    }
}

pub fn make_spinner(msg: &str) -> ProgressBar {
    let sp = ProgressBar::new_spinner();
    sp.set_style(
        ProgressStyle::with_template("{spinner:.yellow.bold} {msg}")
            .unwrap_or_else(|_| ProgressStyle::default_spinner())
            .tick_strings(&["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏", "✔"]),
    );
    sp.set_message(msg.to_string());
    sp.enable_steady_tick(Duration::from_millis(80));
    sp
}

pub fn make_download_bar(title: &str) -> ProgressBar {
    let bar = ProgressBar::new(1000);
    bar.set_style(
        ProgressStyle::with_template(
            "  {prefix:.bold.white} {bar:28.yellow/238} {percent:>3.bold.cyan}%  {msg}",
        )
        .unwrap_or_else(|_| ProgressStyle::default_bar())
        .progress_chars("━━╸"),
    );
    let short_title: String = if title.chars().count() > 26 {
        format!("{}…", title.chars().take(25).collect::<String>())
    } else {
        format!("{title:<26}")
    };
    bar.set_prefix(short_title);
    bar.set_message(format!("{}", style("Connecting…").dim()));
    bar
}

/// Prints a friendly recovery hint tailored to common download errors.
pub fn print_error_hint(msg: &str) {
    let lower = msg.to_lowercase();
    if lower.contains("not installed") {
        print_hint("Run `klipbox engine install` to download yt-dlp, ffmpeg & aria2c automatically.");
    } else if lower.contains("sign-in cookies") || lower.contains("bot check") {
        print_hint("Run `klipbox config set cookies chrome` (or edge/firefox/brave), or pass `--cookies chrome`.");
    } else if lower.contains("http 401") {
        print_hint("Run `klipbox queue resume` to continue from saved fragments, or pass `--cookies chrome`.");
    } else if lower.contains("disk space guard") {
        print_hint("Free up space on your drive, change reserve via `klipbox config set min_free_space_gb 1`, or pass `--no-disk-guard`.");
    }
}
