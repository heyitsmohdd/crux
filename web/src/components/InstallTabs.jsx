import { useState } from 'react'
import styles from './InstallTabs.module.css'

const INSTALL_OPTIONS = [
  { label: 'cargo', command: 'cargo install crux-lang' },
  { label: 'git', command: 'git clone https://github.com/shariqattar/crux && cd crux/compiler && cargo build --release' },
  { label: 'brew', command: 'brew install crux-lang  # coming soon' },
]

export default function InstallTabs() {
  const [activeIndex, setActiveIndex] = useState(0)
  const [copied, setCopied] = useState(false)

  function handleCopy() {
    navigator.clipboard.writeText(INSTALL_OPTIONS[activeIndex].command)
    setCopied(true)
    setTimeout(() => setCopied(false), 1800)
  }

  return (
    <div className={styles.wrapper} id="install">
      <div className={styles.tabs}>
        {INSTALL_OPTIONS.map((opt, i) => (
          <button
            key={opt.label}
            className={`${styles.tab} ${i === activeIndex ? styles.activeTab : ''}`}
            onClick={() => setActiveIndex(i)}
          >
            {opt.label}
          </button>
        ))}
      </div>
      <div className={styles.commandRow}>
        <span className={styles.command}>{INSTALL_OPTIONS[activeIndex].command}</span>
        <button className={styles.copyBtn} onClick={handleCopy}>
          {copied ? '✓' : '⎘'}
        </button>
      </div>
    </div>
  )
}
