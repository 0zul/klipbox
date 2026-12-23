export type StudioThemeId = 'obsidian' | 'midnight' | 'emerald' | 'crimson'
export type OsId = 'windows' | 'macos' | 'linux'

export interface StudioThemeMeta {
  id: StudioThemeId
  name: string
  accent: string
  surface: string
}

export const STUDIO_THEMES: StudioThemeMeta[] = [
  { id: 'obsidian', name: 'Obsidian Studio', accent: '#FF6B35', surface: '#13161D' },
  { id: 'midnight', name: 'Midnight Indigo', accent: '#6366F1', surface: '#111728' },
  { id: 'emerald', name: 'Emerald Noir', accent: '#10B981', surface: '#101B17' },
  { id: 'crimson', name: 'Crimson Broadcast', accent: '#F43F5E', surface: '#1B1317' },
]

export const REPO_SLUG = '0zul/klipbox'
export const REPO_URL = `https://github.com/${REPO_SLUG}`
export const RELEASES_URL = `${REPO_URL}/releases`
export const FALLBACK_VERSION = '1.1.0'

export interface ReleaseAsset {
  name: string
  browser_download_url: string
  size: number
}

export interface ReleaseInfo {
  version: string
  tag: string
  htmlUrl: string
  publishedAt: string | null
  assets: ReleaseAsset[]
  isLive: boolean
}

export function detectUserOs(): OsId {
  if (typeof navigator === 'undefined') return 'windows'
  const ua = `${navigator.userAgent} ${navigator.platform}`.toLowerCase()
  if (ua.includes('mac') || ua.includes('darwin')) return 'macos'
  if (ua.includes('linux') && !ua.includes('android')) return 'linux'
  return 'windows'
}

export function formatBytes(bytes: number): string {
  if (bytes <= 0) return '—'
  const mb = bytes / (1024 * 1024)
  if (mb >= 1024) return `${(mb / 1024).toFixed(2)} GB`
  return `${mb.toFixed(1)} MB`
}

export function findAssetUrl(
  release: ReleaseInfo,
  matcher: (name: string) => boolean,
): { url: string; sizeLabel: string | null; fileName: string | null } {
  const found = release.assets.find((a) => matcher(a.name.toLowerCase()))
  if (found) {
    return {
      url: found.browser_download_url,
      sizeLabel: formatBytes(found.size),
      fileName: found.name,
    }
  }
  return {
    url: `${RELEASES_URL}/latest`,
    sizeLabel: null,
    fileName: null,
  }
}

export interface CliExample {
  id: string
  title: string
  subtitle: string
  command: string
  output: string
}

export const CLI_EXAMPLES: CliExample[] = [
  {
    id: 'trim',
    title: 'Trim a Twitch or Kick VOD',
    subtitle: 'Cut a 7-minute highlight from a 5-hour VOD with lossless stream copy.',
    command:
      'klipbox dl "https://www.twitch.tv/videos/2348910421" --trim 02:14:10-02:21:40 --quality 1080p60',
    output: `● Detected platform: Twitch VOD (16x concurrent HLS fragments)
● Mode: Fast Lossless Stream Copy (zero re-encoding)
● Estimated clip size: 461.2 MB (00:07:30 segment)
✓ Saved → ~/Downloads/Grand_Finals_Watchparty_021410-022140.mp4 (4.8s)`,
  },
  {
    id: 'vertical',
    title: 'Export 9:16 Vertical Short',
    subtitle: 'Auto-crop or blur-fit landscape clips for Shorts, Reels, and TikTok.',
    command:
      'klipbox dl "https://youtu.be/dQw4w9WgXcQ" --trim 00:08:30-00:09:15 --aspect 9:16-crop',
    output: `● Detected platform: YouTube (4K60 source)
● Post-process: 9:16 Center Crop (1080×1920)
● Disk Space Guard: 184.2 GB free (reserve 5.0 GB) ✓
✓ Saved → ~/Downloads/Native_GPU_Desktop_App_9x16.mp4`,
  },
  {
    id: 'batch',
    title: 'Batch Queue from File or Stdin',
    subtitle: 'Feed dozens of URLs from a .txt file with your saved Studio preset.',
    command: 'klipbox batch urls.txt --preset archival-flac',
    output: `● Loaded 14 URLs from urls.txt (preset: archival-flac)
● Engine check: yt-dlp 2026.12.11 ✓  ffmpeg 7.1 ✓  aria2c 1.37 ✓
✓ Queued 14 jobs — resumable across restarts`,
  },
  {
    id: 'engine',
    title: 'Auto-Managed Binaries',
    subtitle: 'Install or update yt-dlp, ffmpeg, and aria2c in one command.',
    command: 'klipbox engine install --all',
    output: `● Installing managed binaries to %APPDATA%\\klipbox\\bin
  ✓ yt-dlp   ready
  ✓ ffmpeg   ready
  ✓ aria2c   ready (16-connection YouTube turbo enabled)`,
  },
]
