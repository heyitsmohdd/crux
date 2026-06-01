# Crux

A programming language for AI agents. File extension: `.cx`

---

## Problem

Writing agent programs today is ad-hoc Python — LLM outputs are untyped strings, wrong tool use crashes at runtime, parallel calls require async boilerplate, and there's no built-in retry or rollback.

---

## What works now

**Capability checking** — agent declares which tools it can use. Checker verifies every call before execution starts. Bad programs never run.

```
agent BrokenAgent capabilities[search, summarize] {
  intent "deploy without permission" {
    using search, deploy   // 'deploy' not in capabilities
  }
}
// ✗ error before runtime
```

**Probabilistic types** — every LLM call returns `Uncertain<T>` with a confidence score. Confidence propagates through assignments automatically.

```
results : Uncertain<Result[], p=0.92>
summary : Uncertain<Summary, p=0.69>   // low → triggers retry
```

**`parallel {}`** — steps inside run on real threads. Next line waits for all.

**`transaction {}`** — steps succeed or fail together. On failure, env rolls back to pre-transaction state.

**Auto-retry + human escalation** — `terminate when confidence(x) > 0.80 or attempts > 3`. If threshold never met, flags result for human review.

---

## Running it

Requires: Rust (for the binary) or Python 3.

```bash
# Rust binary (recommended)
cd compiler && cargo build --release
./target/release/crux --mock examples/research.cx    # mock LLM
ANTHROPIC_API_KEY=sk-... ./target/release/crux examples/research.cx  # live

# Python interpreter
python3 main.py examples/research.cx
python3 main.py examples/bad_agent.cx   # capability violation
```

---

## Example

```crux
agent Researcher capabilities[search, read_url, summarize] {
  intent "research {topic}" {
    using search, read_url, summarize
    budget tokens = 3000
    terminate when confidence(summary) > 0.8 or attempts > 3

    results: Uncertain<Result[]> = search(topic)

    parallel {
      page1 = read_url(results[0].url)
      page2 = read_url(results[1].url)
    }

    summary: Uncertain<Summary> = summarize(page1, topic)
    return summary
  }
}

run Researcher."research {topic}"("quantum computing")
```

---

## Project structure

```
src/              Python interpreter (Stage 1)
  lexer.py        tokenizer
  parser.py       recursive descent parser
  nodes.py        AST node definitions
  checker.py      capability checking + type inference
  runtime.py      interpreter, parallel, transactions
compiler/         Rust implementation (Stage 2+)
  src/
    lexer.rs
    parser.rs
    checker.rs
    runtime.rs
    anthropic.rs  Anthropic API client
    nodes.rs
    main.rs
examples/
  research.cx     two-agent demo
  bad_agent.cx    capability violation
  type_check.cx   type annotation mismatch
  bad_types.cx    pre-execution type error
main.py           Python CLI entry
```

---

*Early development. Semantics subject to change.*
