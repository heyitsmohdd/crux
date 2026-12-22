import { Link } from 'react-router-dom'
import styles from './Nav.module.css'

export default function Nav() {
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
          <Link to="/docs/install" className={styles.cta}>
            ↓ Install
          </Link>
        </div>
      </div>
    </nav>
  )
}
