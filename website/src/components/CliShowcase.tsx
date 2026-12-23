import { useState } from 'react'
import { Check, Copy, Terminal } from 'lucide-react'
import { CLI_EXAMPLES } from '../data/klipbox'

export function CliShowcase() {
  const [activeId, setActiveId] = useState(CLI_EXAMPLES[0].id)
  const [copied, setCopied] = useState(false)

  const current = CLI_EXAMPLES.find((c) => c.id === activeId) ?? CLI_EXAMPLES[0]

  const copyCommand = () => {
    navigator.clipboard?.writeText(current.command).then(() => {
      setCopied(true)
      window.setTimeout(() => setCopied(false), 1600)
    })
  }

  return (
    <section id="cli" className="section">
      <div className="container">
        <div className="section-header">
          <span className="section-kicker">GUI + Full CLI</span>
          <h2>Scriptable power with klipbox-cli</h2>
          <p>
            Every Klipbox release bundles <code>klipbox-cli</code> (aliased as{' '}
            <code>klipbox</code>) sharing the exact same Rust core, presets, history, and managed
            binaries as the desktop app.
          </p>
        </div>

        <div className="cli-layout">
          <div className="cli-tabs" role="tablist" aria-label="CLI examples">
            {CLI_EXAMPLES.map((item) => (
              <button
                key={item.id}
                type="button"
                role="tab"
                aria-selected={item.id === current.id}
                className={`cli-tab ${item.id === current.id ? 'active' : ''}`}
                onClick={() => {
                  setActiveId(item.id)
                  setCopied(false)
                }}
              >
                <div className="cli-tab-title">
                  <Terminal size={15} color="var(--accent)" />
                  {item.title}
                </div>
                <div className="cli-tab-desc">{item.subtitle}</div>
              </button>
            ))}
          </div>

          <div className="terminal-card">
            <div className="terminal-top">
              <span>klipbox-cli — {current.id}</span>
              <button type="button" className="btn btn-ghost btn-sm" onClick={copyCommand}>
                {copied ? <Check size={14} color="var(--success)" /> : <Copy size={14} />}
                {copied ? 'Copied' : 'Copy'}
              </button>
            </div>
            <div className="terminal-body">
              <div className="term-cmd">
                <span className="term-prompt">$</span>
                {current.command}
              </div>
              <div className="term-output">
                {current.output.split('\n').map((line, i) => (
                  <div key={i} className={line.trim().startsWith('✓') ? 'term-success' : undefined}>
                    {line}
                  </div>
                ))}
              </div>
            </div>
          </div>
        </div>
      </div>
    </section>
  )
}
