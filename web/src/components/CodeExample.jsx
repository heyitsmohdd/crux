import styles from './CodeExample.module.css'

const CODE = `enum Shape {
    Circle(Int),
    Rect(Int, Int),
    Empty,
}

fn area(shape: Shape) -> Int {
    match shape {
        Shape.Circle(r) => 3 * r * r,
        Shape.Rect(w, h) => w * h,
        Shape.Empty => 0,
    }
}

fn main() {
    let shapes = [Shape.Circle(2), Shape.Rect(4, 5)];
    for s in shapes {
        println(area(s));
    }
}`

const TOKEN_RULES = [
  { regex: /\b(import|fn|struct|enum|let|mut|if|else|while|for|in|return|match|test|true|false)\b/g, cls: 'kw' },
  { regex: /\b(Int|Float|Bool|String|List|Option|Result)\b/g, cls: 'type' },
  { regex: /\b(Some|None|Ok|Err|println|print|eprintln|len|str|assert|now_ms|sleep)\b/g, cls: 'fn' },
  { regex: /"[^"]*"/g, cls: 'str' },
  { regex: /\/\/.*/g, cls: 'comment' },
  { regex: /\b\d+(\.\d+)?\b/g, cls: 'num' },
]

function tokenize(line) {
  const segments = [{ text: line, cls: null }]

  for (const rule of TOKEN_RULES) {
    const next = []
    for (const seg of segments) {
      if (seg.cls !== null) { next.push(seg); continue }
      let last = 0
      for (const match of seg.text.matchAll(new RegExp(rule.regex.source, 'g'))) {
        if (match.index > last) next.push({ text: seg.text.slice(last, match.index), cls: null })
        next.push({ text: match[0], cls: rule.cls })
        last = match.index + match[0].length
      }
      if (last < seg.text.length) next.push({ text: seg.text.slice(last), cls: null })
    }
    segments.length = 0
    segments.push(...next)
  }
  return segments
}

const COLOR = {
  kw: '#c084fc',
  type: '#60a5fa',
  fn: '#4ade80',
  str: '#fbbf24',
  comment: '#555',
  num: '#fb923c',
}

export default function CodeExample() {
  const lines = CODE.split('\n')

  return (
    <section className={styles.section} id="examples">
      <div className={styles.inner}>
        <div className={styles.sectionLabel}>// example</div>
        <div className={styles.split}>
          <div className={styles.left}>
            <h2 className={styles.heading}>Go-simple,<br />with sum types.</h2>
            <p className={styles.desc}>
              Crux keeps the language small and readable while adding the
              features Go developers ask for: enums with payloads, exhaustive
              matching, Option/Result with ?, and expression-oriented control
              flow.
            </p>
            <div className={styles.bullets}>
              <div className={styles.bullet}>
                <span className={styles.bulletDot} style={{ color: '#c084fc' }}>▸</span>
                <span>Enums and exhaustive match checked at compile time</span>
              </div>
              <div className={styles.bullet}>
                <span className={styles.bulletDot} style={{ color: '#60a5fa' }}>▸</span>
                <span>Option, Result, and ? for null-safe errors without ceremony</span>
              </div>
              <div className={styles.bullet}>
                <span className={styles.bulletDot} style={{ color: '#4ade80' }}>▸</span>
                <span>Compiles to Go for GC, cross-compilation, and a standard library</span>
              </div>
              <div className={styles.bullet}>
                <span className={styles.bulletDot} style={{ color: '#fbbf24' }}>▸</span>
                <span>Immutable by default: let vs let mut</span>
              </div>
              <div className={styles.bullet}>
                <span className={styles.bulletDot} style={{ color: '#fbbf24' }}>▸</span>
                <span>Clear coded diagnostics with file:line:col spans and --json</span>
              </div>
            </div>
          </div>

          <div className={styles.codeBlock}>
            <div className={styles.codeHeader}>
              <span className={styles.fileName}>shapes.cx</span>
            </div>
            <pre className={styles.pre}>
              {lines.map((line, i) => (
                <div key={i} className={styles.line}>
                  <span className={styles.lineNum}>{String(i + 1).padStart(2, ' ')}</span>
                  <span>
                    {tokenize(line).map((seg, j) => (
                      <span key={j} style={seg.cls ? { color: COLOR[seg.cls] } : undefined}>
                        {seg.text}
                      </span>
                    ))}
                  </span>
                </div>
              ))}
            </pre>
          </div>
        </div>
      </div>
    </section>
  )
}
