# Crux

A programming language for AI agents. File extension: `.cx`.

> **Status: early development.** The Rust compiler in `compiler/` implements the
> v0.3 surface and an initial v1 checker/runtime slice. Crux is
> not published on crates.io and no release is guaranteed yet.

---

## Problem

Agent programs are usually ad-hoc scripts: model outputs are untyped strings,
tool calls can escape their declared authority, parallel and retry logic is
hand-rolled, and budgets fail after the bill arrives.

Crux makes those boundaries explicit and checks them before execution.

---

## v0.3 (legacy surface)

The original Rust compiler checks agents with flat capabilities, typed
`Uncertain<T>` values, delegated authority, budgets, `parallel`, `transaction`,
and `terminate`/retry clauses. It can run against a mock backend or a real
Anthropic-backed backend (set `ANTHROPIC_API_KEY`; set `BRAVE_SEARCH_API_KEY`
for Brave web search and optionally `DEPLOY_WEBHOOK_URL` for deploy calls).

```crux
agent Researcher capabilities[search, read_url, summarize] {
  intent "research {topic}" {
    using search, read_url, summarize
    budget tokens = 10000
    terminate when confidence(summary) > 0.8 or attempts > 3

    results: Uncertain<Result[]> = search(topic)
    summary: Uncertain<Summary> = summarize(results[0].snippet, topic)
    return summary
  }
}

run Researcher."research {topic}"("quantum computing")
```

Files without a version pragma continue to use the v0.3 path.

---

## v1 (rewrite in progress)

v1 files opt in with a `crux 1;` pragma. The design target is
[`docs/spec/v1.md`](docs/spec/v1.md).

Implemented in the current slice:

- `needs { ... }` effect declarations and coverage checks
  (`E_EFFECT_UNCOVERED`, `E_DELEGATION`, `E_EFFECT_OUTSIDE_AGENT`).
- Records, enums, type aliases, refinements, functions, tools, agents and intents.
- P0 bounds proofs with `ensure confident(len(xs) > 0, p)` facts
  (`E_BOUNDS_UNPROVEN`).
- `Belief<T>` typing, `confidence`, `confident`, `checked`, `.value` warnings,
  and `Belief<Bool>` control-flow rejection (`E_CONDITION_BELIEF`).
- Compile-time test provider coverage (`E_TEST_EFFECT_UNPROVIDED`,
  `E_PROVIDER_KIND`).
- Budget validation (`E_BUDGET_INVALID`) and mock runtime budget enforcement
  before tool dispatch.
- Coded diagnostics with source spans.
- `crux check`, `crux test` and `crux run --mock` for the v1 subset.

Not implemented yet: incremental `--watch` rechecks, the WASM checker, system
providers, MCP tooling, journal replay, calibration/eval, migration, longterm
and episodic memory, and compensation execution. The v1 mock runtime covers the
acceptance examples, not the full runtime semantics in the spec.

```crux
crux 1;

agent Researcher {
  needs { llm, net.get("*.example.com") }

  intent research(topic: Str) -> Belief<Summary>
    needs { llm, net.get("*.example.com") }
    budget { tokens: 10000, calls: 20, wall: 60s }
  {
    let results = search(topic)?;

    ensure confident(len(results) > 0, 0.80)
      else error("empty", "search returned no results", true);

    let page = read_url(results[0].url)?;
    let summary = summarize(page.content, topic)?;

    ensure confidence(summary) >= 0.80
      else error("low_confidence", "summary below 0.80", true);

    return summary;
  }
}
```

See [`examples/v1/research.cx`](examples/v1/research.cx) for the full example
including a provider-substituted test and a `run` statement.

---

## Build and test

Requires Rust (edition 2021).

```bash
cd compiler
cargo build --release
./target/release/crux --version

# v0.3 examples
./target/release/crux check ../examples/research.cx
./target/release/crux --mock ../examples/research.cx

# v1 examples
./target/release/crux check ../examples/v1/research.cx
./target/release/crux test ../examples/v1/research.cx
./target/release/crux run --mock ../examples/v1/research.cx

# tests
cargo test --release
```

The v1 bad examples fail with their intended diagnostic codes:

```bash
./target/release/crux check ../examples/v1/bad_effect.cx       # E_EFFECT_UNCOVERED
./target/release/crux check ../examples/v1/bad_delegation.cx   # E_DELEGATION
./target/release/crux check ../examples/v1/bad_bounds.cx       # E_BOUNDS_UNPROVEN
./target/release/crux check ../examples/v1/bad_provider.cx     # E_TEST_EFFECT_UNPROVIDED
./target/release/crux check ../examples/v1/bad_type.cx         # E_TYPE_MISMATCH
./target/release/crux run --mock ../examples/v1/bad_budget.cx  # budget_exceeded
```

---

## Website

The landing page and docs live in `web/` (React + Vite) and use a black,
monospace design.

```bash
cd web
npm install
npm run dev
```

---

## Layout

```
compiler/           Rust compiler and CLI
  src/              v0.3 lexer/parser/checker/runtime/backends
  src/v1/           v1 AST, lexer, parser, checker, mock runtime
examples/           v0.3 examples
examples/real/      larger v0.3 example flows
examples/v1/        v1 acceptance and bad examples
docs/spec/v1.md     canonical v1 implementation target
editors/vscode/     v0.3 syntax highlighting
web/                website and docs site
```

---

## License

MIT. See [`LICENSE`](LICENSE).

---

*Early development. Semantics are subject to change.*
