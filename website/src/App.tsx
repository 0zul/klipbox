import { useEffect, useState } from 'react'
import {
  Cpu,
  Download,
  Github,
  HardDrive,
  Layers,
  Palette,
  Scissors,
  ShieldCheck,
  Smartphone,
  Zap,
} from 'lucide-react'
import {
  REPO_URL,
  STUDIO_THEMES,
  detectUserOs,
  type OsId,
  type StudioThemeId,
} from './data/klipbox'
import { useLatestRelease } from './hooks/useLatestRelease'
import { AppShowcase } from './components/AppShowcase'
import { CliShowcase } from './components/CliShowcase'
import { DownloadSection } from './components/DownloadSection'
import { FaqSection } from './components/FaqSection'

const OS_LABEL: Record<OsId, string> = {
  windows: 'Windows',
  macos: 'macOS',
  linux: 'Linux',
}

export function App() {
  const [theme, setTheme] = useState<StudioThemeId>('obsidian')
  const [selectedOs, setSelectedOs] = useState<OsId>(() => detectUserOs())
  const release = useLatestRelease()

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', theme)
  }, [theme])

  return (
    <>
      <div className="studio-backdrop" aria-hidden="true" />

      <header className="navbar">
        <div className="container navbar-inner">
          <a href="#" className="brand">
            <img src="./icon.png" alt="Klipbox logo" />
            <span>Klipbox</span>
            <span className="brand-version">{release.tag}</span>
          </a>

          <nav className="nav-links" aria-label="Primary">
            <a href="#features">Features</a>
            <a href="#cli">CLI</a>
            <a href="#download">Download</a>
            <a href="#faq">FAQ</a>
            <a href={REPO_URL} target="_blank" rel="noreferrer">
              GitHub
            </a>
          </nav>

          <div className="nav-actions">
            <div className="theme-switcher" role="group" aria-label="Studio theme switcher">
              {STUDIO_THEMES.map((t) => (
                <button
                  key={t.id}
                  type="button"
                  title={`${t.name} theme`}
                  aria-label={`Switch to ${t.name} theme`}
                  aria-pressed={theme === t.id}
                  className={`theme-dot ${theme === t.id ? 'active' : ''}`}
                  style={{ background: t.accent }}
                  onClick={() => setTheme(t.id)}
                />
              ))}
            </div>

            <a href="#download" className="btn btn-primary btn-sm">
              <Download size={15} /> Download
            </a>
          </div>
        </div>
      </header>

      <main>
        {/* Hero */}
        <section className="hero">
          <div className="container">
            <div className="hero-header">
              <div className="hero-eyebrow">
                <span className="hero-eyebrow-dot" />
                Built with Rust + GPUI • Zero Electron Bloat
              </div>

              <h1>
                Download &amp; clip VODs at{' '}
                <span className="gradient-text">native GPU speed.</span>
              </h1>

              <p className="hero-subtitle">
                A fast, native desktop media studio for creators, editors, and archivists. Grab 4K60
                YouTube videos, lossless FLAC audio, and exact trimmed segments from multi-hour
                Twitch &amp; Kick VODs.
              </p>

              <div className="hero-cta-group">
                <a href="#download" className="btn btn-primary btn-lg">
                  <Download size={18} />
                  Download for {OS_LABEL[selectedOs]} ({release.tag})
                </a>
                <a
                  href={REPO_URL}
                  target="_blank"
                  rel="noreferrer"
                  className="btn btn-secondary btn-lg"
                >
                  <Github size={18} />
                  View on GitHub
                </a>
              </div>

              <div className="hero-meta">
                <span>Windows • macOS • Linux</span>
                <span>MIT Open Source</span>
                <span>Auto-managed yt-dlp, ffmpeg &amp; aria2c</span>
              </div>
            </div>

            <AppShowcase />

            <div className="stats-strip">
              <div className="stat-card">
                <div className="stat-value">20×–50× Faster</div>
                <div className="stat-label">
                  Lossless stream-copy VOD trimming with zero re-encoding
                </div>
              </div>
              <div className="stat-card">
                <div className="stat-value">16× Concurrent</div>
                <div className="stat-label">
                  Multi-threaded HLS fragments for Kick &amp; Twitch VODs + aria2c turbo
                </div>
              </div>
              <div className="stat-card">
                <div className="stat-value">0 MB Electron</div>
                <div className="stat-label">
                  Compiled native Rust binary rendered directly on your GPU via GPUI
                </div>
              </div>
              <div className="stat-card">
                <div className="stat-value">4 Studio Themes</div>
                <div className="stat-label">
                  Obsidian, Midnight Indigo, Emerald Noir &amp; Crimson Broadcast
                </div>
              </div>
            </div>
          </div>
        </section>

        {/* Features Bento Grid */}
        <section id="features" className="section">
          <div className="container">
            <div className="section-header">
              <span className="section-kicker">Engineered for Creators &amp; Archivists</span>
              <h2>Everything you need to grab, trim, and organize media</h2>
              <p>
                Designed from the ground up to replace flaky web downloaders and slow wrapper apps
                with a rock-solid studio workflow.
              </p>
            </div>

            <div className="bento-grid">
              <article className="bento-card span-2">
                <div className="bento-icon">
                  <Scissors size={20} />
                </div>
                <h3>VOD Clip &amp; Time-Range Trimmer</h3>
                <p>
                  Never download a 6-hour Twitch or Kick VOD just to grab a 2-minute highlight. Set
                  exact <code>HH:MM:SS</code> start/end timestamps with live estimated file-size
                  scaling, fast lossless stream copy by default, or optional frame-accurate
                  re-encoding.
                </p>
                <div className="tag-list">
                  <span className="tag">Twitch VODs</span>
                  <span className="tag">Kick VODs</span>
                  <span className="tag">YouTube 4K60</span>
                  <span className="tag">Lossless Stream Copy</span>
                  <span className="tag">-30s / +30s Nudges</span>
                </div>
              </article>

              <article className="bento-card">
                <div className="bento-icon">
                  <Smartphone size={20} />
                </div>
                <h3>9:16 Vertical Export</h3>
                <p>
                  Turn landscape VOD highlights straight into Shorts, Reels, and TikToks using{' '}
                  <strong>9:16 Center Crop</strong> or <strong>9:16 Blur Fit</strong> without
                  opening an NLE.
                </p>
                <div className="tag-list">
                  <span className="tag">Center Crop</span>
                  <span className="tag">Blur Fit</span>
                </div>
              </article>

              <article className="bento-card">
                <div className="bento-icon">
                  <Zap size={20} />
                </div>
                <h3>Turbo Download Engine</h3>
                <p>
                  Auto-managed <code>yt-dlp</code>, <code>ffmpeg</code>, and optional 16-connection{' '}
                  <code>aria2c</code> accelerator. Supports Chrome, Edge, Firefox, and Brave browser
                  cookies for subscriber-only VODs.
                </p>
                <div className="tag-list">
                  <span className="tag">1-Click Binaries</span>
                  <span className="tag">Browser Cookies</span>
                </div>
              </article>

              <article className="bento-card">
                <div className="bento-icon">
                  <Layers size={20} />
                </div>
                <h3>Resumable Queue &amp; OS Native</h3>
                <p>
                  Pause and resume from the exact byte across app restarts, with clean process-tree
                  termination, residual temp cleanup, system tray controls, and taskbar/dock
                  progress bars.
                </p>
                <div className="tag-list">
                  <span className="tag">Pause / Resume</span>
                  <span className="tag">System Tray</span>
                  <span className="tag">Taskbar Progress</span>
                </div>
              </article>

              <article className="bento-card">
                <div className="bento-icon">
                  <HardDrive size={20} />
                </div>
                <h3>Disk Space Guard &amp; Presets</h3>
                <p>
                  Protects your drive with configurable free-space reserves (1–10 GB) and muxing
                  headroom, plus custom filename templates, Studio presets, and JSON settings
                  backups.
                </p>
                <div className="tag-list">
                  <span className="tag">Disk Guard</span>
                  <span className="tag">Filename Templates</span>
                  <span className="tag">JSON Backup</span>
                </div>
              </article>

              <article className="bento-card span-2">
                <div className="bento-icon">
                  <Cpu size={20} />
                </div>
                <h3>True Native Performance with Rust &amp; GPUI</h3>
                <p>
                  Powered by Zed&apos;s GPU-accelerated GPUI framework and Tokio async runtime.
                  Klipbox launches instantaneously, stays featherlight in RAM, adapts cleanly from
                  compact windows to 4K monitors, and ships with built-in diagnostics and in-app
                  auto-updates.
                </p>
                <div className="tag-list">
                  <span className="tag">Rust 2024</span>
                  <span className="tag">GPUI + gpui-kit</span>
                  <span className="tag">In-App Auto-Updater</span>
                  <span className="tag">Crash Diagnostics</span>
                </div>
              </article>

              <article className="bento-card">
                <div className="bento-icon">
                  <Palette size={20} />
                </div>
                <h3>4 Dynamic Studio Themes</h3>
                <p>
                  Try the theme dots in the top-right navbar — they use the exact color tokens from
                  Klipbox&apos;s live theme engine.
                </p>
                <div className="tag-list">
                  {STUDIO_THEMES.map((t) => (
                    <button
                      key={t.id}
                      type="button"
                      className={`option-chip ${theme === t.id ? 'active' : ''}`}
                      onClick={() => setTheme(t.id)}
                    >
                      {t.name.split(' ')[0]}
                    </button>
                  ))}
                </div>
              </article>
            </div>
          </div>
        </section>

        <CliShowcase />

        <DownloadSection
          release={release}
          selectedOs={selectedOs}
          onSelectOs={setSelectedOs}
        />

        <FaqSection />
      </main>

      <footer className="footer">
        <div className="container footer-inner">
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <img src="./icon.png" alt="" width={22} height={22} style={{ borderRadius: 6 }} />
            <span>
              <strong>Klipbox</strong> — MIT License © {new Date().getFullYear()} 0zul
            </span>
          </div>

          <div className="footer-links">
            <a href={REPO_URL} target="_blank" rel="noreferrer">
              GitHub Repository
            </a>
            <a href={`${REPO_URL}/releases`} target="_blank" rel="noreferrer">
              Releases
            </a>
            <a href={`${REPO_URL}/issues`} target="_blank" rel="noreferrer">
              Report an Issue
            </a>
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}>
              <ShieldCheck size={14} /> Local-first • Zero telemetry
            </span>
          </div>
        </div>
      </footer>
    </>
  )
}

export default App
