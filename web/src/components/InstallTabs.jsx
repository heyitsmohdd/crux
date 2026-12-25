import { useState, useRef, useEffect } from 'react'
import styles from './InstallTabs.module.css'

const INSTALL_OPTIONS = [
  { label: 'source', command: 'git clone https://github.com/heyitsmohdd/crux && cd crux/compiler && cargo build --release' },
  { label: 'cargo', comingSoon: true },
  { label: 'brew', comingSoon: true },
]

export default function InstallTabs() {
  const [activeIndex, setActiveIndex] = useState(0)
  const [copied, setCopied] = useState(false)
  const [popoverIndex, setPopoverIndex] = useState(null)
  const timerRef = useRef(null)

  function handleTabClick(i) {
    if (INSTALL_OPTIONS[i].comingSoon) {
      setPopoverIndex(i)
      clearTimeout(timerRef.current)
      timerRef.current = setTimeout(() => setPopoverIndex(null), 1000)
    } else {
      setActiveIndex(i)
    }
  }

  function handleCopy() {
    navigator.clipboard.writeText(INSTALL_OPTIONS[activeIndex].command)
    setCopied(true)
    setTimeout(() => setCopied(false), 1800)
  }

  useEffect(() => () => clearTimeout(timerRef.current), [])

  const active = INSTALL_OPTIONS[activeIndex]

  return (
    <div className={styles.wrapper} id="install">
      <div className={styles.tabs}>
        {INSTALL_OPTIONS.map((opt, i) => (
          <div key={opt.label} className={styles.tabWrap}>
            <button
              className={`${styles.tab} ${i === activeIndex ? styles.activeTab : ''}`}
              onClick={() => handleTabClick(i)}
            >
              {opt.label}
            </button>
            {popoverIndex === i && (
              <div className={styles.popover}>adding soon</div>
            )}
          </div>
        ))}
      </div>
      <div className={styles.commandRow}>
        <span className={styles.command}>{active.command}</span>
        <button className={styles.copyBtn} onClick={handleCopy}>
          {copied ? '✓' : '⎘'}
        </button>
      </div>
      <p style={{ marginTop: '0.75rem', fontSize: '0.85rem', opacity: 0.7 }}>
        Requires Rust to build the compiler and Go 1.22+ on PATH to run programs.
      </p>
    </div>
  )
}
