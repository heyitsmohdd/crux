import InstallTabs from './InstallTabs'
import styles from './Hero.module.css'

export default function Hero() {
  return (
    <section className={styles.hero}>
      <div className={styles.inner}>
        <div className={styles.badge}>
          <span className={styles.badgeLabel}>v0.1</span>
          Early vertical slice.
        </div>

        <h1 className={styles.headline}>
          Go-simple.<br />With sum types.
        </h1>

        <p className={styles.sub}>
          A fast, batteries-included language compiled to Go.<br />
          Enums, exhaustive match, Option/Result, modules, and clear diagnostics out of the box.
        </p>

        <InstallTabs />
      </div>
    </section>
  )
}
