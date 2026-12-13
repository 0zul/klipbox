---
description: Core UI, theming, logging, engine, and process-hygiene guardrails for Klipbox.
---

# Klipbox Architecture & Guardrails

## UI, Theme & Typography
- **Stack**: Rust + GPUI + `gpui-kit` (v0.13+).
- **Theme**: Maintain the **Obsidian Dark Studio** palette (`src/theme.rs`) and ensure all `gpui-kit` components inherit theme tokens via `Theme::update`.
- **Typography**: Use the embedded **Plus Jakarta Sans** (`assets/fonts/`) for UI text and **Cascadia Mono** for monospace. Do not fall back to Segoe UI.
- **Responsive Layout**:
  - Use `LayoutTier::from_window(window)` (`Compact` / `Standard` / `Wide`) so every view adapts cleanly from compact windows (`680×520`) to Full HD / 1440p / 4K fullscreen.
  - Always set `.min_w_0()` on `flex_1()` children and `.overflow_x_hidden()` on vertical scroll containers so text wraps cleanly and never pushes cards off-screen.

## Logging & Release Hygiene
- **File-Only Logging**: Write per-session timestamped logs strictly to `%APPDATA%\klipbox\logs\klipbox_YYYY-MM-DD_HH-MM-SS.log` (`src/logger.rs`, 25 MB folder cap). **Never** display raw logs in the app UI.
- **Settings Access**: Keep the **Open Logs Folder** button in Settings for diagnostics.
- **Release Privacy**: Keep raw `yt-dlp` command lines (`CMD: ...`) strictly behind `#[cfg(debug_assertions)]`. Release builds (`#[cfg(not(debug_assertions))]`) must only log human-readable summaries.

## Download Engine, Concurrency & Cleanup
- **HLS / VOD Throughput**: Use `--concurrent-fragments <N>` (configurable in Settings, default `8`) and `--downloader m3u8:native` for non-live, non-trimmed VODs so Kick & Twitch VODs download at full speed.
- **Live & FFmpeg Progress**: Always pass `--continue --no-simulate --no-quiet --progress --newline` with `PYTHONUNBUFFERED=1`, stream both `stdout` and `stderr` concurrently, and split lines on **both `\r` and `\n`** so `ffmpeg` live HLS progress updates in real time. Display human-readable sizes (`KB`/`MB`/`GB`), real download speed (`MB/s` / `KB/s`), and human-readable ETAs (`1h 12m`, `4m 30s`).
- **Process Tree & Residual Cleanup**:
  - Always terminate the **entire process tree** (`taskkill /PID <pid> /T /F` on Windows) on Pause, Cancel, and App Quit (`cx.on_app_quit` + shutdown hook) so `yt-dlp` and `ffmpeg` never remain orphaned.
  - **Pause** preserves `.part` files so **Resume** continues from the same spot.
  - **Cancel** and **Delete** (on incomplete/paused jobs) must remove all residual `.part`, `.ytdl`, `.temp.*`, and partial stream files created by that job.
