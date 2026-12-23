<div align="center">

<img src="assets/icon.png" alt="Klipbox Logo" width="108" height="108" />

# Klipbox

**A native, GPU-accelerated YouTube Video/Audio, Twitch VOD, and Kick VOD downloader & clipper built with Rust and GPUI.**

[![Website](https://img.shields.io/badge/Website-0zul.github.io%2Fklipbox-FF6B35?style=for-the-badge)](https://0zul.github.io/klipbox/)
[![Version](https://img.shields.io/badge/version-1.1.0-FF6B35?style=for-the-badge)](Cargo.toml)
[![License](https://img.shields.io/badge/License-MIT-22C55E?style=for-the-badge)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2024-DEA584?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![GPUI](https://img.shields.io/badge/UI-GPUI%20%2B%20gpui--kit-1A1E28?style=for-the-badge&labelColor=0E1015)](https://github.com/longbridge/gpui-kit)
[![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux-0078D6?style=for-the-badge)](#installation)

[![YouTube](https://img.shields.io/badge/YouTube-Video%20%26%20Audio-FF2E4C?style=flat-square&logo=youtube&logoColor=white)](#features)
[![Twitch](https://img.shields.io/badge/Twitch-VODs%20%26%20Clips-9146FF?style=flat-square&logo=twitch&logoColor=white)](#features)
[![Kick](https://img.shields.io/badge/Kick-VODs%20%26%20Clips-53FC18?style=flat-square&logo=kick&logoColor=black)](#features)
[![yt-dlp](https://img.shields.io/badge/Engine-yt--dlp%20%2B%20ffmpeg%20%2B%20aria2c-F59E0B?style=flat-square)](#engine--performance)

</div>

---

## Overview

**Klipbox** is a fast, native desktop media studio designed for creators, editors, and archivists. Built directly on **Rust** and Zed's GPU-accelerated **GPUI** framework with **GPUI-Kit**, it delivers an **Obsidian Dark Studio** interface with zero Electron or WebView bloat.

Paste any **YouTube**, **Twitch VOD**, or **Kick VOD** link to inspect quality tiers, preview thumbnails and estimated file sizes, trim exact VOD segments without downloading multi-hour streams, and manage downloads in a live queue.

---

## Features

- **Smart Media Studio**
  - Instant platform auto-detection for **YouTube**, **Twitch VODs**, and **Kick VODs** with 1-click **Paste & Analyze**.
  - 16:9 thumbnail preview, duration, view count, creator metadata, and available quality tiers.
  - **Video Mode**: Up to 4K 60fps in **MP4**, **MKV**, or **WebM**.
  - **Audio Mode**: Studio-grade extraction in **MP3**, **FLAC**, **OPUS**, or **M4A**.
  - **Live Estimated File Size**: Calculates stream size from metadata or bitrate × duration and dynamically scales in real time as you adjust the VOD trimmer.

- **VOD Clip / Time-Range Trimmer**
  - Download just a specific segment (`HH:MM:SS`) of long Twitch/Kick VODs or YouTube videos with a visual timeline bar and `-30s` / `+30s` nudges.
  - **Fast Lossless Stream Copy** by default (20×–50× faster, zero re-encoding), with an optional **Frame-Accurate Cut (Re-encode)** toggle when exact frame precision is required.

- **Download Queue & History**
  - **Pause & Resume** from the exact same spot (`--continue`), preserving partial files on pause.
  - Real-time progress bar, human-readable downloaded size (`KB`/`MB`/`GB`), smoothed download speed (`MB/s`), and human-readable ETA.
  - Automatic **process-tree termination** (`yt-dlp`, `ffmpeg`, `aria2c`) on Pause, Cancel, and App Quit — zero orphaned background processes.
  - Automatic **residual file cleanup** (`.part`, `.ytdl`, `.aria2`, `.temp.*`) when cancelling or deleting incomplete downloads.
  - Persisted **Download History** with one-click **Reveal in Explorer** and **Load in Studio**.

- **Engine & Performance**
  - **Auto-Managed Binaries**: Automatically detects `yt-dlp`, `ffmpeg`, and optional `aria2c` in `%APPDATA%\klipbox\bin` (falling back to System PATH), with one-click in-app installation.
  - **Kick & Twitch VOD Speed Boost**: Configurable **Concurrent HLS Fragments** (`4x` / `8x` / `12x` / `16x`) using `yt-dlp`'s multi-threaded native HLS downloader.
  - **YouTube Turbo Mode**: Optional 16-connection **`aria2c`** accelerator for full YouTube videos, plus `ratebypass` HLS + persistent HTTP connections for trimmed clips.
  - **Browser Cookies (Auth)**: Select **Chrome**, **Edge**, **Firefox**, or **Brave** in Settings to bypass YouTube bot checks and unlock subscriber-only Twitch VODs.

- **Responsive Obsidian Dark Studio UI**
  - Adaptive layout across **Compact** (`680×520`), **Standard**, and **Wide / Fullscreen / 4K** (`≥ 1360px`) resolutions with collapsible icon-rail sidebar and 2-column fullscreen studio layouts.
  - Bundled **Plus Jakarta Sans** typography and **Cascadia Mono** for clean readability.
  - **Diagnostics**: Per-session timestamped log files under `%APPDATA%\klipbox\logs\` (25 MB automatic retention cap) and Windows `.dmp` minidump + backtrace crash reports under `%APPDATA%\klipbox\crashes\`.

---

## Installation

Download the latest release for your OS from the **GitHub Releases** page:

### Windows (x64)
- **Installer (Recommended)**: `Klipbox-Setup-v<version>-x64.exe` — per-user install (no admin/UAC required) with Start Menu & optional Desktop shortcuts and clean uninstaller.
- **Portable**: `Klipbox-Portable-v<version>-win-x64.zip` — extract and run `klipbox.exe` directly.
- *First launch*: If Windows SmartScreen appears on an unsigned build, click **More info → Run anyway**.

### macOS (Apple Silicon & Intel)
- Download `Klipbox-v<version>-macos-arm64.dmg` (Apple Silicon) or `Klipbox-v<version>-macos-x64.dmg` (Intel) and drag **Klipbox.app** into **Applications**.
- *First launch (unsigned build)*: macOS Gatekeeper blocks unsigned web downloads by default. Clear the quarantine flag once in Terminal:
  ```bash
  xattr -cr /Applications/Klipbox.app
  ```
  Or attempt to open Klipbox, then go to **System Settings → Privacy & Security → Open Anyway**.
- *(Optional turbo mode)*: `brew install aria2` for 16-connection full YouTube video downloads.

### Linux (x64 — Wayland / X11)
- Download `Klipbox-v<version>-linux-x64.tar.gz`, extract it, and run `./klipbox`.
- Optionally copy `klipbox.desktop` to `~/.local/share/applications/` and `klipbox.png` to `~/.local/share/icons/hicolor/256x256/apps/klipbox.png`.

> [!TIP]
> **Engine Setup**
> On first launch, Klipbox automatically detects `yt-dlp`, `ffmpeg`, and `aria2c` on your system (including Homebrew paths on macOS). If `yt-dlp` or `ffmpeg` are missing, open **Settings → Auto-Managed Engine Binaries** and click **Install Managed** to download them automatically into Klipbox's data directory.

---

## Building from Source

### Prerequisites
- **Rust** stable toolchain (`1.95+` / tested on `1.100.1`, MSVC target on Windows)
- **Visual Studio Build Tools** (Desktop development with C++)
- *(Optional, for building the Windows Setup `.exe`)* **Inno Setup 6**:
  ```powershell
  winget install JRSoftware.InnoSetup
  ```

### Development Run & Tests
```powershell
git clone <your-repo-url> klipbox
cd klipbox
git checkout dev

# Run unit tests
cargo test

# Run in development mode
cargo run
```

### Build Release Packages (Portable ZIP + Windows Installer)
```powershell
.\scripts\build-release.ps1
```
This builds the optimized release binary (`target\release\klipbox.exe`) with the embedded Klipbox icon and Windows version metadata, and outputs:
- `dist\Klipbox-Portable-v<version>-x64.zip`
- `dist\Klipbox-Setup-v<version>-x64.exe` *(when Inno Setup 6 is installed)*

---

## Project Structure

```text
klipbox/
├── assets/
│   ├── fonts/               # Embedded Plus Jakarta Sans font family
│   ├── icon.ico             # Multi-resolution Windows app & installer icon
│   └── icon.png             # 256×256 transparent app icon
├── packaging/
│   ├── windows/klipbox.iss          # Inno Setup 6 per-user Windows installer
│   ├── macos/Info.plist.template    # macOS Klipbox.app bundle metadata
│   └── linux/klipbox.desktop        # Linux XDG desktop launcher entry
├── scripts/
│   └── build-release.ps1    # Automated release packager (Portable + Setup)
├── src/
│   ├── main.rs              # GPUI app entry point, tracing filter, quit hooks
│   ├── theme.rs             # Obsidian Dark Studio theme & font registration
│   ├── model.rs             # Platform detection, formats, trim, size & settings
│   ├── runtime.rs           # Global Tokio runtime & %APPDATA%\klipbox paths
│   ├── binaries.rs          # Auto-managed yt-dlp / ffmpeg / aria2c installer
│   ├── engine.rs            # Async yt-dlp / ffmpeg / aria2c runner & cleanup
│   ├── logger.rs            # Per-session timestamped .log writer (25 MB cap)
│   ├── crash.rs             # Windows minidump (.dmp) & panic report generator
│   └── ui/
│       ├── mod.rs           # App shell, TitleBar, adaptive sidebar & job control
│       ├── studio.rs        # Smart URL bar, preview, format picker & VOD trimmer
│       ├── queue.rs         # Live download queue with Pause/Resume & progress
│       ├── history.rs       # Persisted completed downloads history
│       └── settings.rs      # Output folder picker, concurrency, cookies & binaries
├── build.rs                 # Embeds icon, Windows version info & Git commit ID
└── Cargo.toml
```

---

## App Data Locations

All Klipbox data lives cleanly under a single folder on Windows:

| Path | Contents |
| :--- | :--- |
| `%APPDATA%\klipbox\bin\` | Auto-managed `yt-dlp.exe`, `ffmpeg.exe`, `ffprobe.exe`, `aria2c.exe` |
| `%APPDATA%\klipbox\logs\` | Per-session timestamped `.log` files (25 MB max auto-pruned) |
| `%APPDATA%\klipbox\crashes\` | Windows `.dmp` minidumps & `.crash.txt` panic backtraces |
| `%APPDATA%\klipbox\cache\` | Cached media thumbnails & temporary subprocess working directory |
| `%APPDATA%\klipbox\settings.json` | Saved output folder, concurrency, metadata & cookie preferences |
| `%APPDATA%\klipbox\history.json` | Completed download history |
| `%APPDATA%\klipbox\queue.json` | Persisted download queue across restarts |

---

## License

Klipbox is licensed under the **[MIT License](LICENSE)** — Copyright © 2026 **0zul**.

Third-party CLI engines (`yt-dlp`, `ffmpeg`, `aria2c`) are downloaded separately at runtime and remain subject to their respective licenses.
