import styles from './Features.module.css'

const FEATURES = [
  {
    tag: 'safety',
    title: 'Catch bad agents before they run.',
    body: 'Capability checking is pre-execution. If an agent uses a tool it wasn\'t declared with, crux refuses to start it. Not a runtime warning — a compiler error.',
    example: '✗ Agent uses \'deploy\' but \'deploy\' not in capabilities',
    exampleColor: 'red',
  },
  {
    tag: 'types',
    title: 'Uncertain<T> is a first-class type.',
    body: 'Every LLM call returns an Uncertain value with a confidence score. Confidence propagates through your program — multiplicatively across calls, visibly in the type.',
    example: 'summary : Uncertain<Summary, p=0.69>',
    exampleColor: 'amber',
  },
  {
    tag: 'concurrency',
    title: 'parallel {} and transaction {} built in.',
    body: 'Parallel blocks run real threads. Transaction blocks snapshot env before execution and roll back on failure. Both are language primitives, not library calls.',
    example: '⟲ transaction rolled back — deploy failed',
    exampleColor: 'blue',
  },
  {
    tag: 'backend',
    title: 'Mock or real — same .cx file.',
    body: 'No API key? Runs with mock backend. Set ANTHROPIC_API_KEY and the same program routes to Claude. Pluggable ToolBackend trait means any provider.',
    example: 'backend: anthropic (claude-3-5-sonnet)',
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
