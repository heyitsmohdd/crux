# Crux

**A programming language built for AI agents.**

Not a framework. Not a library. A language — like Python or JavaScript, but designed from scratch for one purpose: writing agent programs that are safe, typed, and predictable.

File extension: `.cx`

---

## The Problem

Building agents today looks like this:

```python
# what developers write today (Python)
result = claude.call("summarize these pages")
# result is just a string
# is it correct? nobody knows
# did it hallucinate? nobody knows
# what if it fails halfway? crash
# need 2 tools in parallel? write async spaghetti
# agent uses wrong tool? finds out at runtime, in production
```

Zero guarantees. Zero safety. Ship and pray.

---

## What Crux Does

The same program in Crux:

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

What Crux gives you automatically:

- **`Uncertain<Summary, p=0.79>`** — you know exactly how confident the output is, at every step
- **Capability checking** — agent tries `deploy` without declaring it → error before it runs, not in production
- **`parallel {}`** — compiler runs independent steps concurrently, you write nothing async
- **Auto-retry** — confidence too low → retries automatically, then flags a human
- **`transaction {}`** — write + deploy fail together or succeed together, auto-rollback built in

---

## Core Innovations

### 1. Probabilistic Type System

Every value from an LLM call carries a confidence score. That confidence propagates through your entire program automatically.

```crux
results: Uncertain<Result[], p=0.92>   // high confidence — green
page:    Uncertain<Page, p=0.81>       // medium — yellow
summary: Uncertain<Summary, p=0.69>    // low — red, triggers retry
```

No other language models uncertainty as a first-class type. TypeScript has `string | undefined` (present or absent) — that is not the same as `Uncertain<string, p=0.82>` (probably correct, with a known probability).

### 2. Capability-Typed Agents

Agents declare what tools they can use. The compiler verifies every tool call against the declared capability set — before the program ever runs.

```crux
agent BrokenAgent capabilities[search, summarize] {
  intent "deploy without permission" {
    using search, deploy   // ERROR: 'deploy' not in capabilities
    ...
  }
}
// Compiler catches this. Runtime never starts.
```

### 3. Intent / Instruction Separation

You declare WHAT the agent should do (intent) separately from HOW it does it (steps). This lets the compiler optimize the HOW while preserving the WHAT — including swapping models or parallelizing steps without touching your logic.

```crux
intent "research {topic}" {        // WHAT
  using search, summarize          // WHICH tools
  budget tokens = 3000             // CONSTRAINTS

  // HOW — compiler can optimize this
  results = search(topic)
  summary = summarize(results, topic)
  return summary
}
```

### 4. Typed Memory

Memory is not a flat key-value store. Crux has three memory scopes with different lifetimes:

```crux
memory working  currentQuery: str        // lives for 1 turn
memory longterm learnedFacts: str[]      // persists across sessions
memory episodic pastActions: Action[]    // recall by similarity
```

### 5. Native Parallelism

Independent steps inside a `parallel {}` block run on real threads. The compiler detects which steps are independent and schedules them concurrently — no async/await, no callbacks, no thread management.

```crux
parallel {
  page1 = read_url(results[0].url)   // runs concurrently
  page2 = read_url(results[1].url)   // runs concurrently
}
// both done before next line
```

### 6. Transactions with Auto-Rollback

Multi-step operations that must succeed or fail together:

```crux
transaction {
  written  = write_file("config.json", newConfig)
  deployed = deploy("api-service")
  // if deploy fails → write_file rolls back automatically
}
```

### 7. Human Escalation

When confidence drops below threshold after max retries, Crux automatically flags the result for human review. You don't write this logic — it's in the language.

```
⚠ HUMAN REVIEW REQUIRED
  Confidence 0.70 < threshold 0.80
  Agent flagged this result for human verification.
```

---

## How It Compares

| Tool | What it is | What it can't do |
|---|---|---|
| LangChain | Python library | No compile-time safety |
| CrewAI | Agent framework | No probabilistic types |
| Vercel Zero | Systems lang for agents | No orchestration semantics |
| Claude Code | Agent harness | Solves runtime, not language level |
| **Crux** | **Language** | **Catches errors before runtime. Types carry confidence.** |

Frameworks bolt safety on after the fact. Crux bakes it into the language itself.

---

## Who Uses Crux

**Agent developers** — building autonomous agents, coding assistants, research bots, data pipelines, deploy automation. Write `.cx` files instead of Python. Get type safety and confidence tracking for free.

**Agent orchestrators** — teams running multi-agent systems where one agent calls another. Crux gives typed contracts between agents — the compiler verifies Agent A can send what Agent B expects.

**AI infrastructure companies** — teams building frameworks that agents run on. Crux operates at the language level, not the library level, so guarantees are compile-time not runtime.

---

## Running the MVP

The current MVP is a Python-based interpreter (Stage 1). This is standard for new language development — Python is the implementation tool, not the language itself.

```bash
# run a crux program
python3 main.py examples/research.cx

# catch a capability violation before runtime
python3 main.py examples/bad_agent.cx
```

### Example output

```
FLUX LANGUAGE v0.1

TYPE & CAPABILITY CHECK
  agent Researcher
  capabilities: [search, read_url, summarize]

    intent "research {topic}"
    ✓ cap: search
    ✓ cap: read_url
    ✓ cap: summarize
    results          : Uncertain<Result[], p=0.92>
    ⟳ parallel block
      page1          : Uncertain<Page, p=0.81>
      page2          : Uncertain<Page, p=0.81>
    summary          : Uncertain<Summary, p=0.69>   ← low, will retry

✓ Check passed

EXECUTION
  → results      [p=0.93]  Result[]
  ⟳ parallel[page1, page2]
    → page1      [p=0.84]  Page
    → page2      [p=0.80]  Page
  → summary      [p=0.64]  Summary
  ↺ confidence 0.64 < 0.80, retrying...
  ...

⚠ HUMAN REVIEW REQUIRED
  Confidence 0.70 < threshold 0.80
```

---

## Roadmap

### Stage 1 — Python interpreter (done)
- Lexer, parser, AST
- Probabilistic type inference
- Capability checking
- Parallel execution (real threads)
- Transactions with rollback
- Auto-retry + human escalation
- Mock LLM backend

### Stage 2 — Rust compiler (next)
- Rewrite compiler in Rust
- Ship as single `crux` binary
- No Python dependency
- 100x faster parsing and type checking
- Foundation for LLVM codegen

### Stage 3 — Real LLM backend
- Wire Anthropic / OpenAI API
- Confidence scores reflect actual model uncertainty, not mocks
- Structured output validation against declared types

### Stage 4 — Multi-agent messaging
- `send` / `receive` primitives
- Typed contracts between agents
- Compiler verifies cross-agent type compatibility

### Stage 5 — Bootstrap
- Write the Crux compiler in Crux itself
- Language becomes self-hosting

---

## Project Structure

```
newlang/
  src/
    lexer.py      — tokenizer, handles Uncertain<T> syntax
    parser.py     — recursive descent parser, full AST
    nodes.py      — AST node definitions
    checker.py    — probabilistic type inference + capability checking
    runtime.py    — interpreter, parallel execution, transactions
  examples/
    research.cx   — two-agent demo (Researcher + DeployAgent)
    bad_agent.cx  — capability violation caught at compile time
  main.py         — CLI entry point
```

---

*Crux is in early development. The language semantics are being designed and the compiler is being built.*
