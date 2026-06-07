import styles from './Footer.module.css'

export default function Footer() {
  return (
    <footer className={styles.footer}>
      <div className={styles.inner}>
        <span className={styles.logo}>[crux] v0.3</span>
        <span className={styles.right}>
          MIT license ·{' '}
          <a href="https://github.com/shariqattar/crux" className={styles.link} target="_blank" rel="noreferrer">
            GitHub
          </a>
        </span>
      </div>
    </footer>
  )
}
