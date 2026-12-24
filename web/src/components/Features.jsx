import styles from './Features.module.css'

const FEATURES = [
  {
    tag: 'safety',
    title: 'Catch bad agents before they run.',
    body: 'v0.3 agents declare capabilities; v1 agents declare typed needs effects. Either way, a call outside the declaration is a compiler error, not a runtime warning.',
    example: '✗ tool needs net.get(...) — caller holds llm only',
    exampleColor: 'red',
  },
  {
    tag: 'types',
    title: 'Uncertain<T> and Belief<T>.',
    body: 'v0.3 model calls return Uncertain<T>. v1 returns Belief<T>, with confidence and refinement checks visible in the type.',
    example: 'summary : Belief<Summary, p=0.69>',
    exampleColor: 'amber',
  },
  {
    tag: 'concurrency',
    title: 'parallel {} and transaction {} built in.',
    body: 'Parallel blocks run on real threads. Transaction blocks snapshot the environment and restore variable bindings if a step returns null or exceeds the budget. Both are language primitives, not library calls.',
    example: '⟲ transaction rolled back — budget exceeded',
    exampleColor: 'blue',
  },
  {
    tag: 'backend',
    title: 'Mock or real — same .cx file.',
    body: 'v0.3 runs with a mock backend or Claude. v1 currently has a mock runtime for acceptance examples; system providers are still planned.',
    example: 'backend: mock  (or anthropic with a key)',
    exampleColor: 'green',
  },
]

const COLOR_MAP = {
  red: '#f87171',
  amber: '#fbbf24',
  blue: '#60a5fa',
  green: '#4ade80',
}

export default function Features() {
  return (
    <section className={styles.section} id="docs">
      <div className={styles.inner}>
        <div className={styles.sectionLabel}>// what it does</div>
        <div className={styles.grid}>
          {FEATURES.map((feat) => (
            <div key={feat.tag} className={styles.card}>
              <span className={styles.tag}>{feat.tag}</span>
              <h3 className={styles.title}>{feat.title}</h3>
              <p className={styles.body}>{feat.body}</p>
              <div className={styles.example} style={{ color: COLOR_MAP[feat.exampleColor] }}>
                {feat.example}
              </div>
            </div>
          ))}
        </div>
      </div>
    </section>
  )
}
