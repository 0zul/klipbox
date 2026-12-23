import { useEffect, useState } from 'react'
import {
  FALLBACK_VERSION,
  RELEASES_URL,
  REPO_SLUG,
  type ReleaseAsset,
  type ReleaseInfo,
} from '../data/klipbox'

const FALLBACK_RELEASE: ReleaseInfo = {
  version: FALLBACK_VERSION,
  tag: `v${FALLBACK_VERSION}`,
  htmlUrl: `${RELEASES_URL}/latest`,
  publishedAt: null,
  assets: [],
  isLive: false,
}

export function useLatestRelease(): ReleaseInfo {
  const [release, setRelease] = useState<ReleaseInfo>(FALLBACK_RELEASE)

  useEffect(() => {
    const controller = new AbortController()

    fetch(`https://api.github.com/repos/${REPO_SLUG}/releases/latest`, {
      signal: controller.signal,
      headers: { Accept: 'application/vnd.github+json' },
    })
      .then((res) => {
        if (!res.ok) throw new Error(`HTTP ${res.status}`)
        return res.json()
      })
      .then((data) => {
        if (!data?.tag_name) return
        const tag = String(data.tag_name)
        const version = tag.replace(/^v/i, '')
        const assets: ReleaseAsset[] = Array.isArray(data.assets)
          ? data.assets.map((a: Record<string, unknown>) => ({
              name: String(a.name ?? ''),
              browser_download_url: String(a.browser_download_url ?? ''),
              size: Number(a.size ?? 0),
            }))
          : []

        setRelease({
          version,
          tag,
          htmlUrl: String(data.html_url ?? `${RELEASES_URL}/latest`),
          publishedAt: data.published_at ? String(data.published_at) : null,
          assets,
          isLive: true,
        })
      })
      .catch(() => {
        // Keep clean fallback when offline or rate-limited
      })

    return () => controller.abort()
  }, [])

  return release
}
