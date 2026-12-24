import styles from './CodeExample.module.css'

const CODE = `agent Researcher capabilities[search, read_url, summarize] {

  memory working currentQuery: str
  memory longterm learnedFacts: str[]

  intent "research {topic}" {
    using search, read_url, summarize
    budget tokens = 10000
    terminate when confidence(summary) > 0.8 or attempts > 3

    results: Uncertain<Result[]> = search(topic)

    parallel {
      page1: Uncertain<Page> = read_url(results[0].url)
      page2: Uncertain<Page> = read_url(results[1].url)
    }

    summary: Uncertain<Summary> = summarize(page1, topic)

    return summary
  }
}

run Researcher."research {topic}"("quantum computing")`

const TOKEN_RULES = [
  { regex: /\b(agent|capabilities|intent|using|budget|terminate|when|or|parallel|transaction|memory|working|longterm|episodic|run|return)\b/g, cls: 'kw' },
  { regex: /\bUncertain<[^>]+>/g, cls: 'type' },
  { regex: /\b(search|read_url|summarize|write_file|deploy|confidence|attempts)\b/g, cls: 'fn' },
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
            <h2 className={styles.heading}>Write agents,<br />not boilerplate.</h2>
            <p className={styles.desc}>
              Crux separates what an agent <em>is</em> (capabilities, memory)
              from what it <em>does</em> (intents). The checker validates both
              before a single token gets sent to an LLM.
            </p>
            <div className={styles.bullets}>
              <div className={styles.bullet}>
                <span className={styles.bulletDot} style={{ color: '#c084fc' }}>▸</span>
                <span>Capability declarations are enforced at compile time</span>
              </div>
              <div className={styles.bullet}>
                <span className={styles.bulletDot} style={{ color: '#60a5fa' }}>▸</span>
                <span>Uncertain&lt;T&gt; tracks confidence through every step</span>
              </div>
              <div className={styles.bullet}>
                <span className={styles.bulletDot} style={{ color: '#4ade80' }}>▸</span>
                <span>parallel and transaction are syntax, not imports</span>
              </div>
              <div className={styles.bullet}>
                <span className={styles.bulletDot} style={{ color: '#fbbf24' }}>▸</span>
                <span>v1 adds needs effects, Belief&lt;T&gt;, and provider-substituted tests</span>
              </div>
            </div>
          </div>

          <div className={styles.codeBlock}>
            <div className={styles.codeHeader}>
              <span className={styles.fileName}>research.cx</span>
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
