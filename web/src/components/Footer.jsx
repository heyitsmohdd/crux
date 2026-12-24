import { useState, useRef, useEffect } from 'react'
import { Link } from 'react-router-dom'
import styles from './Footer.module.css'

const FOOTER_LINKS = [
  { label: 'GitHub', href: 'https://github.com/heyitsmohdd/crux', external: true },
  { label: 'Docs', href: '/docs/intro', external: false },
  { label: 'Discord', comingSoon: true },
  { label: 'X', comingSoon: true },
]

function ComingSoonLink({ label }) {
  const [isVisible, setIsVisible] = useState(false)
  const timerRef = useRef(null)

  function handleClick(e) {
    e.preventDefault()
    setIsVisible(true)
    clearTimeout(timerRef.current)
    timerRef.current = setTimeout(() => setIsVisible(false), 1000)
  }

  useEffect(() => () => clearTimeout(timerRef.current), [])

  return (
    <div className={styles.gridLinkWrap}>
      <button className={styles.gridLink} onClick={handleClick}>
        <span>{label}</span>
      </button>
      {isVisible && <div className={styles.popover}>adding soon</div>}
    </div>
  )
}

export default function Footer() {
  return (
    <footer className={styles.footer}>
      <div className={styles.waitlist}>
        <div className={styles.waitlistInner}>
          <p className={styles.waitlistHeading}>Crux is in early development.</p>
          <p className={styles.waitlistSub}>Follow progress and source on GitHub.</p>
          <a
            className={styles.subscribeBtn}
            href="https://github.com/heyitsmohdd/crux"
            target="_blank"
            rel="noreferrer"
          >
            View on GitHub
          </a>
        </div>
      </div>

      <div className={styles.linkGrid}>
        {FOOTER_LINKS.map((link) => {
          if (link.comingSoon) return <ComingSoonLink key={link.label} label={link.label} />
          if (link.external) return (
            <a key={link.label} href={link.href} className={styles.gridLink} target="_blank" rel="noreferrer">
              <span>{link.label}</span>
            </a>
          )
          return (
            <Link key={link.label} to={link.href} className={styles.gridLink}>
              <span>{link.label}</span>
            </Link>
          )
        })}
      </div>

      <div className={styles.bottom}>
        <span>©2026 Crux</span>
        <a
          className={styles.licenseLink}
          href="https://github.com/heyitsmohdd/crux/blob/main/LICENSE"
          target="_blank"
          rel="noreferrer"
        >
          MIT License
        </a>
      </div>
    </footer>
  )
}
