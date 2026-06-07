import { useState, useRef, useEffect } from 'react'
import { Link } from 'react-router-dom'
import styles from './Nav.module.css'

export default function Nav() {
  const [showPopover, setShowPopover] = useState(false)
  const timerRef = useRef(null)

  function handleInstallClick(e) {
    e.preventDefault()
    setShowPopover(true)
    clearTimeout(timerRef.current)
    timerRef.current = setTimeout(() => setShowPopover(false), 1000)
  }

  useEffect(() => () => clearTimeout(timerRef.current), [])

  return (
    <nav className={styles.nav}>
      <div className={styles.inner}>
        <Link to="/" className={styles.logo}>
          <span className={styles.logoBracket}>[</span>
          crux
          <span className={styles.logoBracket}>]</span>
        </Link>

        <div className={styles.links}>
          <a href="https://github.com/heyitsmohdd/crux" className={styles.link} target="_blank" rel="noreferrer">
            GitHub
          </a>
          <Link to="/docs/intro" className={styles.link}>Docs</Link>
          <Link to="/docs/examples" className={styles.link}>Examples</Link>
        </div>

        <div className={styles.ctaWrap}>
          <button className={styles.cta} onClick={handleInstallClick}>
            ↓ Install
          </button>
          {showPopover && <div className={styles.popover}>adding soon</div>}
        </div>
      </div>
    </nav>
  )
}
