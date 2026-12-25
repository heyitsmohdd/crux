import styles from './Features.module.css'

const FEATURES = [
  {
    tag: 'types',
    title: 'Enums, Option, Result, and match.',
    body: 'Sum types with payloads, Option/Result with ?, and match arms that the checker proves exhaustive. Forget a variant and the compiler stops you before the program runs.',
    example: 'E_MATCH_NOT_EXHAUSTIVE: missing variant `Shape.Empty`',
    exampleColor: 'red',
  },
  {
    tag: 'syntax',
    title: 'Immutable by default.',
    body: 'Bindings use let and only become assignable with let mut. Expressions like if, match, and blocks produce values, so code stays compact without hiding control flow.',
    example: 'let mut count = 0; count = count + 1;',
    exampleColor: 'amber',
  },
  {
    tag: 'backend',
    title: 'Compiled through Go.',
    body: 'Crux lowers to Go and uses the Go toolchain for native binaries, cross-compilation, garbage collection, and the standard library. No Clang or LLVM required on the default path.',
    example: 'crux build app.cx -o ./app',
    exampleColor: 'blue',
  },
  {
    tag: 'tooling',
    title: 'Fast checks and honest diagnostics.',
    body: 'crux check parses and typechecks quickly. Errors include coded names, file:line:col spans, a source caret, and a JSON mode for editors and scripts.',
    example: 'crux check app.cx --json',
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
