import InstallTabs from './InstallTabs'
import styles from './Hero.module.css'

export default function Hero() {
  return (
    <section className={styles.hero}>
      <div className={styles.inner}>
        <div className={styles.badge}>
          <span className={styles.badgeLabel}>v0.3</span>
          Rust compiler shipped. Python interpreter stable.
        </div>

        <h1 className={styles.headline}>
          A language<br />for AI agents.
        </h1>

        <p className={styles.sub}>
          Compile-time capability checking. Probabilistic types.<br />
          Bad agents never start — the checker catches them first.
        </p>

        <InstallTabs />
      </div>
    </section>
  )
}
