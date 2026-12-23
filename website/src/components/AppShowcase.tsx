import { useEffect, useState } from 'react'
import { Expand, ListVideo, Sparkles, X } from 'lucide-react'

interface ScreenshotTab {
  id: 'studio' | 'queue'
  label: string
  caption: string
  src: string
  alt: string
}

const SCREENSHOTS: ScreenshotTab[] = [
  {
    id: 'studio',
    label: 'Media Studio',
    caption:
      'Inspect YouTube, Twitch VOD, and Kick VOD links with live file-size estimates, 9:16 vertical export, and lossless VOD trimming.',
    src: './screenshots/studio.jpg',
    alt: 'Klipbox Media Studio showing a loaded YouTube video, resolution tiers, vertical export options, and the VOD Clip Trimmer',
  },
  {
    id: 'queue',
    label: 'Download Queue',
    caption:
      'Resumable downloads with real-time throughput, ETA, Pause/Resume controls, and clean process-tree management.',
    src: './screenshots/queue.png',
    alt: 'Klipbox Download Queue actively downloading a Twitch VOD with live progress bar, speed, and ETA',
  },
]

export function AppShowcase() {
  const [activeId, setActiveId] = useState<ScreenshotTab['id']>('studio')
  const [lightboxOpen, setLightboxOpen] = useState(false)

  const current = SCREENSHOTS.find((s) => s.id === activeId) ?? SCREENSHOTS[0]

  useEffect(() => {
    if (!lightboxOpen) return
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setLightboxOpen(false)
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [lightboxOpen])

  return (
    <div className="showcase-shell">
      <div className="showcase-toolbar">
        <div className="showcase-tabs" role="tablist" aria-label="Klipbox app screenshots">
          {SCREENSHOTS.map((tab) => (
            <button
              key={tab.id}
              type="button"
              role="tab"
              aria-selected={tab.id === current.id}
              className={`showcase-tab ${tab.id === current.id ? 'active' : ''}`}
              onClick={() => setActiveId(tab.id)}
            >
              {tab.id === 'studio' ? <Sparkles size={15} /> : <ListVideo size={15} />}
              {tab.label}
            </button>
          ))}
        </div>

        <button
          type="button"
          className="btn btn-ghost btn-sm showcase-zoom-btn"
          onClick={() => setLightboxOpen(true)}
          aria-label={`View ${current.label} screenshot full screen`}
        >
          <Expand size={14} /> Full view
        </button>
      </div>

      <div className="showcase-frame" onClick={() => setLightboxOpen(true)} role="button" tabIndex={0} onKeyDown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault()
          setLightboxOpen(true)
        }
      }}>
        <img
          key={current.id}
          src={current.src}
          alt={current.alt}
          className="showcase-img"
          loading="eager"
          decoding="async"
        />
      </div>

      <p className="showcase-caption">{current.caption}</p>

      {lightboxOpen && (
        <div
          className="lightbox-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label={`${current.label} full-size screenshot`}
          onClick={() => setLightboxOpen(false)}
        >
          <div className="lightbox-content" onClick={(e) => e.stopPropagation()}>
            <button
              type="button"
              className="lightbox-close"
              onClick={() => setLightboxOpen(false)}
              aria-label="Close full-size preview"
            >
              <X size={20} />
            </button>
            <img src={current.src} alt={current.alt} className="lightbox-img" />
          </div>
        </div>
      )}
    </div>
  )
}
