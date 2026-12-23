import { useState } from 'react'
import { ChevronDown } from 'lucide-react'

interface FaqItem {
  question: string
  answer: string
}

const FAQ_ITEMS: FaqItem[] = [
  {
    question: 'Why did Windows SmartScreen or macOS Gatekeeper show a warning?',
    answer:
      'Klipbox is a free, MIT open-source project and is not yet signed with a paid code-signing certificate. Paid code-signing certificates are expensive and not viable for a free open-source project. On Windows, click "More info → Run anyway". On macOS, run `xattr -cr /Applications/Klipbox.app` once in Terminal (or allow it in System Settings → Privacy & Security). You can inspect every line of source code or build from source on GitHub.',
  },
  {
    question: 'Do I need to install yt-dlp, ffmpeg, or aria2c manually?',
    answer:
      'No. On first launch Klipbox automatically detects existing binaries on your system PATH (including Homebrew on macOS). If anything is missing, open Settings → Auto-Managed Engine Binaries and click "Install Managed" — or run `klipbox engine install --all` in the CLI.',
  },
  {
    question: 'How do subscriber-only Twitch VODs and YouTube bot checks work?',
    answer:
      'Open Settings → Browser Cookies and select Chrome, Edge, Firefox, or Brave. Klipbox passes your local browser session directly to yt-dlp locally on your machine — your credentials never leave your computer.',
  },
  {
    question: 'Does Klipbox collect telemetry, show ads, or require an account?',
    answer:
      'Never. Klipbox is 100% local-first with zero telemetry, zero ads, and no accounts. The only outbound requests it makes are fetching media streams you paste and optionally checking GitHub Releases for app or engine updates.',
  },
]

export function FaqSection() {
  const [openIndex, setOpenIndex] = useState<number | null>(0)

  return (
    <section id="faq" className="section">
      <div className="container">
        <div className="section-header">
          <span className="section-kicker">Common Questions</span>
          <h2>Frequently Asked Questions</h2>
        </div>

        <div className="faq-list">
          {FAQ_ITEMS.map((item, idx) => {
            const isOpen = openIndex === idx
            return (
              <div key={item.question} className={`faq-item ${isOpen ? 'open' : ''}`}>
                <button
                  type="button"
                  className="faq-trigger"
                  aria-expanded={isOpen}
                  onClick={() => setOpenIndex(isOpen ? null : idx)}
                >
                  <span>{item.question}</span>
                  <ChevronDown size={18} className="faq-chevron" />
                </button>
                {isOpen && <div className="faq-answer">{item.answer}</div>}
              </div>
            )
          })}
        </div>
      </div>
    </section>
  )
}
