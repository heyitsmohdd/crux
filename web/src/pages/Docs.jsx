import { useState, useEffect } from 'react'
import { useParams, useNavigate, Link } from 'react-router-dom'
import { DOC_SECTIONS, DOC_PAGES } from '../docs/content'
import styles from './Docs.module.css'

const KW_COLOR = '#c084fc'
const TYPE_COLOR = '#60a5fa'
const FN_COLOR = '#4ade80'
const STR_COLOR = '#fbbf24'
const COMMENT_COLOR = '#555'
const NUM_COLOR = '#fb923c'

const TOKEN_RULES = [
  { regex: /\/\/.*/g, cls: 'comment' },
  { regex: /"[^"]*"/g, cls: 'str' },
  { regex: /\b(Uncertain|Belief)<[^>]+>/g, cls: 'type' },
  { regex: /\b(agent|intent|using|budget|terminate|when|or|parallel|transaction|memory|working|longterm|episodic|run|return|tokens|needs|tool|record|enum|type|fn|from|host|mcp|server|test|with|ensure|else|error|fail|confidence|confident|checked|let|mut|if|match|for|in|while|retry|until|import|as|readonly|idempotent|quality|compensate|crux)\b/g, cls: 'kw' },
  { regex: /\b(search|read_url|summarize|write_file|deploy|confidence|classify|extract|http_get|http_post|scripted_llm|fixture_net|mem_fs|fixed_clock|fixture_mcp)\b/g, cls: 'fn' },
  { regex: /\b\d+(\.\d+)?\b/g, cls: 'num' },
]

const COLOR_MAP = { kw: KW_COLOR, type: TYPE_COLOR, fn: FN_COLOR, str: STR_COLOR, comment: COMMENT_COLOR, num: NUM_COLOR }

function slugifyAnchor(anchor) {
  return anchor.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '')
}

function tokenizeLine(line) {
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

function CodeBlock({ text, lang }) {
  const [copied, setCopied] = useState(false)
  const isCrux = lang === 'crux'

  function handleCopy() {
    navigator.clipboard.writeText(text)
    setCopied(true)
    setTimeout(() => setCopied(false), 1800)
  }

  return (
    <div className={styles.codeBlock}>
      <div className={styles.codeHeader}>
        <span className={styles.codeLang}>{lang}</span>
        <button className={styles.codeCopy} onClick={handleCopy}>{copied ? '✓' : '⎘'}</button>
      </div>
      <pre className={styles.pre}>
        {text.split('\n').map((line, i) => (
          <div key={i} className={styles.codeLine}>
            {isCrux
              ? tokenizeLine(line).map((seg, j) => (
                  <span key={j} style={seg.cls ? { color: COLOR_MAP[seg.cls] } : undefined}>{seg.text}</span>
                ))
              : <span>{line}</span>
            }
          </div>
        ))}
      </pre>
    </div>
  )
}

function DocBody({ blocks }) {
  return (
    <div className={styles.body}>
      {blocks.map((block, i) => {
        if (block.type === 'p') return <p key={i} className={styles.para}>{block.text}</p>
        if (block.type === 'h2') return <h2 key={i} id={slugifyAnchor(block.anchor)} data-anchor={block.anchor} className={styles.h2}>{block.text}</h2>
        if (block.type === 'code') return <CodeBlock key={i} text={block.text} lang={block.lang} />
        return null
      })}
    </div>
  )
}

export default function Docs() {
  const { slug = 'intro' } = useParams()
  const navigate = useNavigate()
  const page = DOC_PAGES[slug]
  const [active, setActive] = useState({ slug: null, anchor: null })
  const [menu, setMenu] = useState({ slug, open: false })
  const activeAnchor = active.slug === slug ? active.anchor : (page?.anchors[0] ?? null)
  const menuOpen = menu.slug === slug && menu.open

  useEffect(() => {
    if (!page) navigate('/docs/intro', { replace: true })
  }, [slug, page, navigate])

  useEffect(() => {
    window.scrollTo(0, 0)
  }, [slug])

  useEffect(() => {
    if (!page) return

    const headings = page.anchors
      .map((anchor) => document.getElementById(slugifyAnchor(anchor)))
      .filter(Boolean)

    const observer = new IntersectionObserver(
      (entries) => {
        const visible = entries
          .filter((e) => e.isIntersecting)
          .sort((a, b) => a.boundingClientRect.top - b.boundingClientRect.top)
        if (visible.length > 0) {
          setActive({ slug, anchor: visible[0].target.dataset.anchor ?? visible[0].target.id })
        }
      },
      { rootMargin: '0px 0px -60% 0px', threshold: 0 }
    )

    headings.forEach((el) => observer.observe(el))
    return () => observer.disconnect()
  }, [slug, page])

  if (!page) return null

  return (
    <div className={styles.layout}>
      <header className={styles.mobileHeader}>
        <div className={styles.mobileBar}>
          <Link to="/" className={styles.mobileLogo}>[crux]</Link>
          <button
            type="button"
            className={styles.mobileMenuBtn}
            onClick={() => setMenu({ slug, open: !menuOpen })}
            aria-expanded={menuOpen}
            aria-controls="docs-mobile-nav"
          >
            {menuOpen ? 'close' : 'menu'} <span aria-hidden="true">{menuOpen ? '×' : '▾'}</span>
          </button>
        </div>
        {menuOpen && (
          <nav id="docs-mobile-nav" className={styles.mobileNav} aria-label="Documentation">
            {DOC_SECTIONS.map((section, si) => (
              <div key={si} className={styles.mobileGroup}>
                {section.group && <span className={styles.mobileGroupLabel}>{section.group}</span>}
                {section.items.map((item) => (
                  <Link
                    key={item.slug}
                    to={`/docs/${item.slug}`}
                    className={`${styles.mobileLink} ${item.slug === slug ? styles.activeMobileLink : ''}`}
                    aria-current={item.slug === slug ? 'page' : undefined}
                    onClick={() => setMenu({ slug: item.slug, open: false })}
                  >
                    {item.label}
                  </Link>
                ))}
              </div>
            ))}
          </nav>
        )}
      </header>

      <aside className={styles.sidebar}>
        <Link to="/" className={styles.sidebarLogo}>[crux]</Link>
        <nav className={styles.sidebarNav}>
          {DOC_SECTIONS.map((section, si) => (
            <div key={si} className={styles.sidebarGroup}>
              {section.group && <span className={styles.groupLabel}>{section.group}</span>}
              {section.items.map((item) => (
                <Link
                  key={item.slug}
                  to={`/docs/${item.slug}`}
                  className={`${styles.sidebarLink} ${item.slug === slug ? styles.activeLink : ''}`}
                  aria-current={item.slug === slug ? 'page' : undefined}
                >
                  {item.label}
                </Link>
              ))}
            </div>
          ))}
        </nav>
      </aside>

      <main className={styles.main}>
        <h1 className={styles.title}>{page.title}</h1>
        <p className={styles.subtitle}>{page.subtitle}</p>
        <DocBody blocks={page.body} />
      </main>

      <aside className={styles.toc}>
        <span className={styles.tocLabel}>On this page</span>
        <nav className={styles.tocNav}>
          {page.anchors.map((anchor) => (
            <a
              key={anchor}
              href={`#${slugifyAnchor(anchor)}`}
              className={`${styles.tocLink} ${anchor === activeAnchor ? styles.activeTocLink : ''}`}
            >
              {anchor}
            </a>
          ))}
        </nav>
      </aside>
    </div>
  )
}
