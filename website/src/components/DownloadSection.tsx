import { useState } from 'react'
import {
  Apple,
  Check,
  Copy,
  Download,
  ExternalLink,
  Info,
  Monitor,
  Terminal,
} from 'lucide-react'
import {
  RELEASES_URL,
  findAssetUrl,
  type OsId,
  type ReleaseInfo,
} from '../data/klipbox'

interface DownloadSectionProps {
  release: ReleaseInfo
  selectedOs: OsId
  onSelectOs: (os: OsId) => void
}

export function DownloadSection({
  release,
  selectedOs,
  onSelectOs,
}: DownloadSectionProps) {
  const [copiedCmd, setCopiedCmd] = useState(false)

  const winSetup = findAssetUrl(
    release,
    (n) => n.includes('setup') && n.endsWith('.exe'),
  )
  const winPortable = findAssetUrl(
    release,
    (n) => n.includes('portable') && n.endsWith('.zip'),
  )
  const macArm = findAssetUrl(
    release,
    (n) => n.includes('macos') && n.includes('arm64') && n.endsWith('.dmg'),
  )
  const macIntel = findAssetUrl(
    release,
    (n) => n.includes('macos') && n.includes('x64') && n.endsWith('.dmg'),
  )
  const linuxTar = findAssetUrl(
    release,
    (n) => n.includes('linux') && n.endsWith('.tar.gz'),
  )

  const macFixCmd = 'xattr -cr /Applications/Klipbox.app'

  const copyMacCmd = () => {
    navigator.clipboard?.writeText(macFixCmd).then(() => {
      setCopiedCmd(true)
      window.setTimeout(() => setCopiedCmd(false), 1600)
    })
  }

  return (
    <section id="download" className="section">
      <div className="container">
        <div className="section-header">
          <span className="section-kicker">Free &amp; Open Source (MIT)</span>
          <h2>Download Klipbox {release.tag}</h2>
          <p>
            Native builds for Windows, macOS, and Linux — no Electron runtime, no accounts, no
            telemetry. Includes both the Desktop Studio and <code>klipbox-cli</code>.
          </p>
        </div>

        <div className="download-panel">
          <div className="os-tabs" role="tablist" aria-label="Operating system downloads">
            <button
              type="button"
              role="tab"
              aria-selected={selectedOs === 'windows'}
              className={`os-tab ${selectedOs === 'windows' ? 'active' : ''}`}
              onClick={() => onSelectOs('windows')}
            >
              <Monitor size={17} /> Windows (x64)
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={selectedOs === 'macos'}
              className={`os-tab ${selectedOs === 'macos' ? 'active' : ''}`}
              onClick={() => onSelectOs('macos')}
            >
              <Apple size={17} /> macOS (Apple Silicon &amp; Intel)
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={selectedOs === 'linux'}
              className={`os-tab ${selectedOs === 'linux' ? 'active' : ''}`}
              onClick={() => onSelectOs('linux')}
            >
              <Terminal size={17} /> Linux (x64)
            </button>
          </div>

          {selectedOs === 'windows' && (
            <>
              <div className="download-grid">
                <div className="download-card recommended">
                  <div className="download-card-head">
                    <h3>Windows Installer (.exe)</h3>
                    <span className="rec-badge">Recommended</span>
                  </div>
                  <p>
                    Per-user Inno Setup installer (no admin/UAC prompt) with Start Menu shortcuts,
                    PATH CLI setup, and clean uninstaller.
                  </p>
                  <a
                    href={winSetup.url}
                    className="btn btn-primary btn-sm"
                    target="_blank"
                    rel="noreferrer"
                  >
                    <Download size={15} />
                    Download Setup {winSetup.sizeLabel ? `(${winSetup.sizeLabel})` : ''}
                  </a>
                </div>

                <div className="download-card">
                  <div className="download-card-head">
                    <h3>Portable Archive (.zip)</h3>
                  </div>
                  <p>
                    Extract anywhere and launch <code>klipbox.exe</code> directly — zero
                    installation required. Includes <code>bin/klipbox-cli.exe</code>.
                  </p>
                  <a
                    href={winPortable.url}
                    className="btn btn-secondary btn-sm"
                    target="_blank"
                    rel="noreferrer"
                  >
                    <Download size={15} />
                    Download Portable {winPortable.sizeLabel ? `(${winPortable.sizeLabel})` : ''}
                  </a>
                </div>
              </div>

              <div className="first-launch-note">
                <h4>
                  <Info size={16} color="var(--accent)" /> First-launch note (Windows SmartScreen)
                </h4>
                <p>
                  Because community builds are currently unsigned, Windows SmartScreen may show a
                  warning on first run. Click <strong>More info → Run anyway</strong>. On first
                  launch, open <strong>Settings → Auto-Managed Engine Binaries</strong> to install{' '}
                  <code>yt-dlp</code>, <code>ffmpeg</code>, and <code>aria2c</code> in one click.
                </p>
              </div>
            </>
          )}

          {selectedOs === 'macos' && (
            <>
              <div className="download-grid">
                <div className="download-card recommended">
                  <div className="download-card-head">
                    <h3>Apple Silicon (M1–M4)</h3>
                    <span className="rec-badge">arm64 .dmg</span>
                  </div>
                  <p>
                    Native Metal GPU build for Apple Silicon Macs. Drag <strong>Klipbox.app</strong>{' '}
                    into your Applications folder.
                  </p>
                  <a
                    href={macArm.url}
                    className="btn btn-primary btn-sm"
                    target="_blank"
                    rel="noreferrer"
                  >
                    <Download size={15} />
                    Download Apple Silicon {macArm.sizeLabel ? `(${macArm.sizeLabel})` : ''}
                  </a>
                </div>

                <div className="download-card">
                  <div className="download-card-head">
                    <h3>Intel Mac</h3>
                    <span className="tag">x64 .dmg</span>
                  </div>
                  <p>
                    Native x86_64 build for Intel-based Macs. Includes bundled{' '}
                    <code>klipbox-cli</code> inside the app bundle.
                  </p>
                  <a
                    href={macIntel.url}
                    className="btn btn-secondary btn-sm"
                    target="_blank"
                    rel="noreferrer"
                  >
                    <Download size={15} />
                    Download Intel Mac {macIntel.sizeLabel ? `(${macIntel.sizeLabel})` : ''}
                  </a>
                </div>
              </div>

              <div className="first-launch-note">
                <h4>
                  <Info size={16} color="var(--accent)" /> First-launch note (macOS Gatekeeper)
                </h4>
                <p>
                  Unsigned macOS downloads are quarantined by Gatekeeper. Clear the quarantine flag
                  once in Terminal after dragging Klipbox into Applications:
                </p>
                <div className="code-inline-box">
                  <code>{macFixCmd}</code>
                  <button type="button" className="btn btn-ghost btn-sm" onClick={copyMacCmd}>
                    {copiedCmd ? <Check size={14} color="var(--success)" /> : <Copy size={14} />}
                    {copiedCmd ? 'Copied' : 'Copy'}
                  </button>
                </div>
              </div>
            </>
          )}

          {selectedOs === 'linux' && (
            <>
              <div className="download-grid">
                <div className="download-card recommended">
                  <div className="download-card-head">
                    <h3>Linux x64 Archive (.tar.gz)</h3>
                    <span className="rec-badge">Wayland &amp; X11</span>
                  </div>
                  <p>
                    Extract and run <code>./klipbox</code>. Includes <code>klipbox.desktop</code>,
                    app icon, and <code>bin/klipbox-cli</code>.
                  </p>
                  <a
                    href={linuxTar.url}
                    className="btn btn-primary btn-sm"
                    target="_blank"
                    rel="noreferrer"
                  >
                    <Download size={15} />
                    Download Linux x64 {linuxTar.sizeLabel ? `(${linuxTar.sizeLabel})` : ''}
                  </a>
                </div>
              </div>

              <div className="first-launch-note">
                <h4>
                  <Info size={16} color="var(--accent)" /> Desktop integration &amp; engine setup
                </h4>
                <p>
                  Copy <code>klipbox.desktop</code> to{' '}
                  <code>~/.local/share/applications/</code> and <code>klipbox.png</code> to{' '}
                  <code>~/.local/share/icons/hicolor/256x256/apps/klipbox.png</code> for app
                  launcher integration. Klipbox auto-detects system <code>yt-dlp</code> /{' '}
                  <code>ffmpeg</code> or installs managed copies in Settings.
                </p>
              </div>
            </>
          )}

          <div
            style={{
              marginTop: 20,
              display: 'flex',
              justifyContent: 'space-between',
              alignItems: 'center',
              flexWrap: 'wrap',
              gap: 12,
              fontSize: '0.84rem',
              color: 'var(--fg-muted)',
            }}
          >
            <span>
              {release.isLive
                ? `Live release metadata loaded from GitHub (${release.tag})`
                : `Showing release ${release.tag} — view all artifacts on GitHub Releases`}
            </span>
            <a
              href={RELEASES_URL}
              target="_blank"
              rel="noreferrer"
              style={{
                display: 'inline-flex',
                alignItems: 'center',
                gap: 6,
                color: 'var(--fg-secondary)',
                fontWeight: 600,
              }}
            >
              All Releases &amp; Checksums <ExternalLink size={14} />
            </a>
          </div>
        </div>
      </div>
    </section>
  )
}
