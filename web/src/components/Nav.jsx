import styles from './Nav.module.css'

export default function Nav() {
  return (
    <nav className={styles.nav}>
      <div className={styles.inner}>
        <a href="/" className={styles.logo}>
          <span className={styles.logoBracket}>[</span>
          crux
          <span className={styles.logoBracket}>]</span>
        </a>

        <div className={styles.links}>
          <a href="https://github.com/shariqattar/crux" className={styles.link} target="_blank" rel="noreferrer">
            GitHub
          </a>
          <a href="#docs" className={styles.link}>Docs</a>
          <a href="#examples" className={styles.link}>Examples</a>
        </div>

        <a href="#install" className={styles.cta}>↓ Install</a>
      </div>
    </nav>
  )
}
