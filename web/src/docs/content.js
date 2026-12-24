export const DOC_SECTIONS = [
  {
    group: null,
    items: [
      { slug: 'intro',      label: 'Intro' },
      { slug: 'install',    label: 'Install' },
      { slug: 'quickstart', label: 'Quick Start' },
    ],
  },
  {
    group: 'Language',
    items: [
      { slug: 'agents',     label: 'Agents' },
      { slug: 'intents',    label: 'Intents' },
      { slug: 'types',      label: 'Types' },
      { slug: 'memory',     label: 'Memory' },
    ],
  },
  {
    group: 'v1 (in progress)',
    items: [
      { slug: 'v1', label: 'v1 Overview' },
    ],
  },
  {
    group: 'Runtime',
    items: [
      { slug: 'parallel',     label: 'parallel {}' },
      { slug: 'transaction',  label: 'transaction {}' },
      { slug: 'budget',       label: 'Budget' },
      { slug: 'confidence',   label: 'Confidence' },
    ],
  },
  {
    group: 'CLI',
    items: [
      { slug: 'cli',      label: 'Commands' },
      { slug: 'examples', label: 'Examples' },
    ],
  },
]

export const DOC_PAGES = {
  intro: {
    title: 'Intro',
    subtitle: 'What Crux is and why it exists.',
    anchors: ['Overview', 'What it is not', 'Architecture'],
    body: [
      {
        type: 'h2',
        text: 'Overview',
        anchor: 'Overview',
      },
      {
        type: 'p',
        text: 'Crux is a programming language for AI agents. It gives you compile-time capability checking and probabilistic types — so bad agents are caught before they run, not after they fail in production.',
      },
      {
        type: 'p',
        text: 'Every agent declares its capabilities upfront. The checker validates every tool call against those declarations before execution starts. If an agent tries to use a tool it was not declared with, crux refuses to run it.',
      },
      {
        type: 'p',
        text: 'There are two surfaces right now. Files without a pragma use the v0.3 language documented here. Files that start with `crux 1;` opt into the in-progress v1 rewrite, which adds typed `needs` effects, refinements, Belief<T>, and compile-time provider-substituted tests. See the v1 Overview page for the implemented slice and the remaining work.',
      },
      {
        type: 'h2',
        text: 'What it is not',
        anchor: 'What it is not',
      },
      {
        type: 'p',
        text: 'Crux is not a framework, SDK, or library. You do not import it into Python or TypeScript. It is a standalone language with its own syntax, compiler, and runtime. Programs are written in .cx files and run with the crux binary.',
      },
      {
        type: 'h2',
        text: 'Architecture',
        anchor: 'Architecture',
      },
      {
        type: 'p',
        text: 'Pipeline: .cx source → Lexer → tokens → Parser → AST → Checker → Runtime. The checker is a separate pass that runs before the runtime. A program that fails the checker never reaches execution.',
      },
      {
        type: 'code',
        lang: 'text',
        text: `.cx file
   │
   ▼
 Lexer  →  tokens
   │
   ▼
Parser  →  AST
   │
   ▼
Checker →  type + capability/effect errors  (stops here if any)
   │
   ▼
Runtime →  executes`,
      },
    ],
  },

  install: {
    title: 'Install',
    subtitle: 'Build the crux binary from source.',
    anchors: ['Status', 'From source', 'Verify'],
    body: [
      {
        type: 'h2',
        text: 'Status',
        anchor: 'Status',
      },
      {
        type: 'p',
        text: 'Crux is not published on crates.io and has no verified public release yet. Build it from source with Rust.',
      },
      {
        type: 'h2',
        text: 'From source',
        anchor: 'From source',
      },
      {
        type: 'code',
        lang: 'bash',
        text: `git clone https://github.com/heyitsmohdd/crux
cd crux/compiler
cargo build --release
# binary at ./target/release/crux`,
      },
      {
        type: 'p',
        text: 'Add `compiler/target/release` to your `PATH`, or prefix the commands below with `./target/release/` from the `compiler/` directory.',
      },
      {
        type: 'h2',
        text: 'Verify',
        anchor: 'Verify',
      },
      {
        type: 'code',
        lang: 'bash',
        text: './target/release/crux --version\n# crux 0.3.0',
      },
    ],
  },

  quickstart: {
    title: 'Quick Start',
    subtitle: 'Run your first agent in under a minute.',
    anchors: ['Write an agent', 'Run it', 'What you see', 'Try v1'],
    body: [
      {
        type: 'h2',
        text: 'Write an agent',
        anchor: 'Write an agent',
      },
      {
        type: 'p',
        text: 'Create a file called hello.cx:',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `agent Researcher capabilities[search, summarize] {

  intent "research {topic}" {
    using search, summarize
    budget tokens = 2000

    results: Uncertain<Result[]> = search(topic)
    summary: Uncertain<Summary> = summarize(results[0], topic)

    return summary
  }
}

run Researcher."research {topic}"("quantum computing")`,
      },
      {
        type: 'h2',
        text: 'Run it',
        anchor: 'Run it',
      },
      {
        type: 'code',
        lang: 'bash',
        text: `# with mock backend (no API key needed)
crux --mock hello.cx

# with real Claude
ANTHROPIC_API_KEY=sk-... crux hello.cx`,
      },
      {
        type: 'h2',
        text: 'What you see',
        anchor: 'What you see',
      },
      {
        type: 'p',
        text: 'Representative mock output (token counts and confidences vary per run):',
      },
      {
        type: 'code',
        lang: 'text',
        text: `  CRUX v0.3.0  —  hello.cx
  backend: mock

───────────────────────────────────────────────────────
  TYPE & CAPABILITY CHECK
───────────────────────────────────────────────────────

  agent Researcher
  capabilities: [search, summarize]

    intent "research {topic}"
    ✓ cap: search
    ✓ cap: summarize
    results         : Uncertain<Result[], p=0.92>
    summary         : Uncertain<Summary, p=0.78>
    return          : Uncertain<Summary, p=0.78>

  ✓ Check passed

───────────────────────────────────────────────────────
  EXECUTION
───────────────────────────────────────────────────────

  Researcher.research {topic}

  budget: 2000 tokens
  → results      [p=0.90] Result[]
  → summary      [p=0.73] Summary

  RESULT
  type       : Summary
  confidence : 0.73
  summary    : quantum computing is a rapidly evolving field. Key findings indicate promising d...
  topic      : quantum computing
  word_count : 150

  ⚠ HUMAN REVIEW REQUIRED
  Confidence 0.73 < threshold 0.80
  Agent flagged this result for human verification.

  tokens used: ~558
  trace → crux-trace.json`,
      },
      {
        type: 'p',
        text: 'When confidence is at least 0.80 the runtime prints "✓ Confidence threshold met" instead of the human-review warning.',
      },
      {
        type: 'h2',
        text: 'Try v1',
        anchor: 'Try v1',
      },
      {
        type: 'p',
        text: 'The v1 rewrite opts in with a pragma. Create hello_v1.cx:',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `crux 1;

tool echo(message: Str) -> Str
  from host "echo"
  needs { llm }
  quality 0.92
  readonly;

agent Researcher {
  needs { llm }

  intent research(topic: Str) -> Belief<Str>
    needs { llm }
  {
    let result = echo(topic)?;
    return result;
  }
}

run Researcher.research("quantum computing");`,
      },
      {
        type: 'code',
        lang: 'bash',
        text: `crux check hello_v1.cx
crux run --mock hello_v1.cx`,
      },
      {
        type: 'p',
        text: 'v1 is still in progress. The v1 Overview page lists what the current checker and mock runtime support and what is still planned.',
      },
    ],
  },

  v1: {
    title: 'v1 Overview',
    subtitle: 'The v1 rewrite, currently in progress.',
    anchors: ['Status', 'Effects', 'Belief and refinements', 'Provider tests', 'Budgets', 'Diagnostics', 'Not implemented'],
    body: [
      {
        type: 'p',
        text: 'v1 files opt in with a `crux 1;` pragma as the first non-comment line. Files without the pragma keep using the v0.3 checker, so both surfaces can coexist while the rewrite lands.',
      },
      {
        type: 'h2',
        text: 'Status',
        anchor: 'Status',
      },
      {
        type: 'p',
        text: 'The current v1 slice implements typed effects, P0 bounds and refinement checks, Belief<T> typing, compile-time test provider coverage, budget validation, coded diagnostics, and a mock runtime for the acceptance examples. It is not a complete implementation of docs/spec/v1.md yet.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `crux 1;

tool echo(message: Str) -> Str
  from host "echo"
  needs { llm }
  quality 0.92
  readonly;

agent Researcher {
  needs { llm }

  intent research(topic: Str) -> Belief<Str>
    needs { llm }
    budget { tokens: 10000, calls: 20, wall: 60s }
  {
    let result = echo(topic)?;

    ensure confidence(result) >= 0.80
      else error("low_confidence", "below threshold", true);

    return result;
  }
}

run Researcher.research("quantum computing");`,
      },
      {
        type: 'h2',
        text: 'Effects',
        anchor: 'Effects',
      },
      {
        type: 'p',
        text: 'Every callable declares the effects it needs. A caller must hold every effect its callee needs, and an intent cannot require an effect outside its agent declaration.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `crux 1;

record Page { url: Str, content: Str, word_count: Int }
record Summary { text: Str }

tool read_url(url: Str) -> Page
  from host "read_url"
  needs { net.get("*.example.com") }
  quality 0.95
  readonly;

tool summarize(content: Str, topic: Str) -> Summary
  from host "summarize"
  needs { llm }
  quality 0.95
  readonly;

agent Researcher {
  needs { llm, net.get("*.example.com") }

  intent research(topic: Str) -> Belief<Summary>
    needs { llm, net.get("*.example.com") }
  {
    let page = read_url("https://api.example.com/page")?;
    let summary = summarize(page.content, topic)?;
    return summary;
  }
}

run Researcher.research("quantum computing");`,
      },
      {
        type: 'p',
        text: 'Calling an effect that is not declared in needs is E_EFFECT_UNCOVERED. Delegating to a function or intent whose effects the caller does not hold is E_DELEGATION. An intent that needs more than its agent is E_EFFECT_OUTSIDE_AGENT.',
      },
      {
        type: 'h2',
        text: 'Belief and refinements',
        anchor: 'Belief and refinements',
      },
      {
        type: 'p',
        text: 'v1 replaces the v0.3 Uncertain<T> with Belief<T>. Use confidence(x) to read the score, confident(cond, min) to turn a condition into a checked guard, and checked(x, min) to get an Option. Control-flow conditions must be plain Bool; a Belief<Bool> is E_CONDITION_BELIEF.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `crux 1;

record SearchResult { url: Str, title: Str, snippet: Str }
record Summary { text: Str }

tool search(query: Str) -> List<SearchResult>
  from host "search"
  needs { llm }
  quality 0.92
  readonly;

tool summarize(content: Str, topic: Str) -> Summary
  from host "summarize"
  needs { llm }
  quality 0.95
  readonly;

agent Researcher {
  needs { llm }

  intent research(topic: Str) -> Belief<Summary>
    needs { llm }
  {
    let results = search(topic)?;

    ensure confident(len(results) > 0, 0.80)
      else error("empty", "search returned no results", true);

    let first = results[0];
    let summary = summarize(first.snippet, topic)?;

    ensure confidence(summary) >= 0.80
      else error("low_confidence", "summary below 0.80", true);

    return summary;
  }
}

run Researcher.research("quantum computing");`,
      },
      {
        type: 'p',
        text: 'The checker proves P0 bounds facts such as len(xs) > 0 before an index, and rejects unproven indexing with E_BOUNDS_UNPROVEN. Refinement predicates must stay in the P0 linear domain or the checker reports E_REFINE_UNSUPPORTED. Integer refinements such as { n: Int | n > 0 } are checked against integer literals (for example passing 0 to n > 0) and rejected with E_REFINE_UNPROVEN when they fail. String length refinements like { u: Str | len(u) > 0 } parse and pass the domain check, but literal length enforcement is not wired up yet. Reading .value on a Belief<T> warns with W_UNCHECKED_BELIEF, or errors with E_UNCHECKED_BELIEF under --strict.',
      },
      {
        type: 'h2',
        text: 'Provider tests',
        anchor: 'Provider tests',
      },
      {
        type: 'p',
        text: 'A test substitutes the outside world with providers. If the test reaches an effect it did not substitute, the checker rejects it before the test runs.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `crux 1;

record Summary { text: Str }

tool summarize(content: Str, topic: Str) -> Summary
  from host "summarize"
  needs { llm }
  quality 0.95
  readonly;

agent Researcher {
  needs { llm }

  intent research(topic: Str) -> Belief<Summary>
    needs { llm }
  {
    let summary = summarize(topic, topic)?;
    return summary;
  }
}

test "research with fake world" {
  with {
    llm = scripted_llm("[]"),
    net = fixture_net("{}"),
    fs = mem_fs(),
    clock = fixed_clock(1700)
  };

  let summary = Researcher.research("quantum computing")?;

  ensure confidence(summary) >= 0.80
    else fail("confidence below 0.80");
}

run Researcher.research("quantum computing");`,
      },
      {
        type: 'p',
        text: 'A missing provider is E_TEST_EFFECT_UNPROVIDED. Binding the wrong provider kind to a slot is E_PROVIDER_KIND. `crux test <file.cx>` checks coverage and runs the tests against the mock providers.',
      },
      {
        type: 'h2',
        text: 'Budgets',
        anchor: 'Budgets',
      },
      {
        type: 'p',
        text: 'v1 budgets are structured clauses with tokens, calls, wall and usd. The P0 checker requires tokens and calls to be non-negative Int literals, accepts wall as a duration literal, rejects empty budgets, and rejects usd with E_BUDGET_INVALID as a later-phase feature.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `budget { tokens: 10000, calls: 20, wall: 60s }`,
      },
      {
        type: 'p',
        text: 'The mock runtime enforces `tokens` and `calls` before tool dispatch by reserving 100 tokens and one call per tool call. Exceeding a limit stops the run with `budget_exceeded` and writes a trace. `wall` is parsed and syntax-checked but not enforced yet.',
      },
      {
        type: 'h2',
        text: 'Diagnostics',
        anchor: 'Diagnostics',
      },
      {
        type: 'p',
        text: 'Every diagnostic has a stable code, severity, message and source span. The v1 slice currently reports these error and warning codes:',
      },
      {
        type: 'code',
        lang: 'text',
        text: `E_SYNTAX
E_TYPE_MISMATCH
E_UNKNOWN_NAME
E_CONDITION_BELIEF
E_ENSURE_CONTEXT
E_UNCHECKED_BELIEF
E_BOUNDS_UNPROVEN
E_REFINE_UNPROVEN
E_REFINE_UNSUPPORTED
E_EFFECT_UNCOVERED
E_DELEGATION
E_EFFECT_OUTSIDE_AGENT
E_TEST_EFFECT_UNPROVIDED
E_PROVIDER_KIND
E_BUDGET_INVALID
W_UNCHECKED_BELIEF  (warning)`,
      },
      {
        type: 'h2',
        text: 'Not implemented',
        anchor: 'Not implemented',
      },
      {
        type: 'p',
        text: 'Incremental --watch rechecks, the WASM checker, system providers, MCP tooling, journal replay, calibration and eval, migration, longterm and episodic memory, compensation execution, wall-clock budget enforcement, and provenance recording (provenance() returns an empty list in the mock runtime) are not implemented yet. The v1 mock runtime covers the acceptance examples, not the full runtime semantics in the spec.',
      },
    ],
  },

  agents: {
    title: 'Agents',
    subtitle: 'The top-level unit of a Crux program.',
    anchors: ['Declaration', 'Capabilities', 'v1 effects', 'Memory declarations'],
    body: [
      {
        type: 'h2',
        text: 'Declaration',
        anchor: 'Declaration',
      },
      {
        type: 'p',
        text: 'An agent is declared with the agent keyword, a name, and a capabilities list. The body contains memory declarations and intent blocks.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `agent AgentName capabilities[tool1, tool2] {
  // memory declarations
  // intents
}`,
      },
      {
        type: 'h2',
        text: 'Capabilities',
        anchor: 'Capabilities',
      },
      {
        type: 'p',
        text: 'Capabilities are the tools this agent is allowed to call. The checker validates every tool call in every intent against this list. Any tool call not in capabilities is a compile error.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `agent BrokenAgent capabilities[search, summarize] {
  intent "bad" {
    // deploy not in capabilities → compile error
    deployed = deploy("api-service")
  }
}
// ✗ tool 'deploy' called in intent "bad" but not declared in agent's capabilities`,
      },
      {
        type: 'h2',
        text: 'v1 effects',
        anchor: 'v1 effects',
      },
      {
        type: 'p',
        text: 'In v1, flat capabilities become typed needs effects. The agent declares the effects its intents may use, and each intent declares the subset it needs. Calls that reach an unheld effect are rejected with E_EFFECT_UNCOVERED, E_DELEGATION, or E_EFFECT_OUTSIDE_AGENT.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `crux 1;

record Summary { text: Str }

tool summarize(content: Str, topic: Str) -> Summary
  from host "summarize"
  needs { llm }
  quality 0.95
  readonly;

agent Researcher {
  needs { llm }

  intent research(topic: Str) -> Belief<Summary>
    needs { llm }
  {
    let summary = summarize(topic, topic)?;
    return summary;
  }
}

run Researcher.research("quantum computing");`,
      },
      {
        type: 'h2',
        text: 'Memory declarations',
        anchor: 'Memory declarations',
      },
      {
        type: 'p',
        text: 'Agents can declare named memory slots with a scope: working (held in memory per agent for the lifetime of a runtime process and restored across runs and agent calls), longterm (intended to persist across runs), or episodic (intended as a log of past results). longterm and episodic are parsed but not executed yet — see the Memory page.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `agent Researcher capabilities[search] {
  memory working  currentQuery : str
  memory longterm learnedFacts : str[]
  memory episodic pastSearches : str[]
}`,
      },
    ],
  },

  intents: {
    title: 'Intents',
    subtitle: 'Named behaviours inside an agent.',
    anchors: ['Syntax', 'using', 'budget', 'terminate'],
    body: [
      {
        type: 'h2',
        text: 'Syntax',
        anchor: 'Syntax',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `intent "intent name {param}" {
  using tool1, tool2
  budget tokens = 3000
  terminate when <condition> or attempts > N

  // steps
  return <value>
}`,
      },
      {
        type: 'h2',
        text: 'using',
        anchor: 'using',
      },
      {
        type: 'p',
        text: 'Lists the tools this specific intent will call. Must be a subset of the agent\'s capabilities; if omitted, the intent may use all of the agent\'s declared capabilities. The checker validates every call in the body against the allowed list.',
      },
      {
        type: 'h2',
        text: 'budget',
        anchor: 'budget',
      },
      {
        type: 'p',
        text: 'Sets a token budget. The runtime tracks cumulative token usage and stops further tool calls once the budget is exceeded.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: 'budget tokens = 3000',
      },
      {
        type: 'h2',
        text: 'terminate',
        anchor: 'terminate',
      },
      {
        type: 'p',
        text: 'A loop condition. The intent retries until the condition is met or the attempt limit is hit. If the final result is still below 0.80 confidence, the runtime prints a HUMAN REVIEW REQUIRED warning.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: 'terminate when confidence(summary) > 0.8 or attempts > 3',
      },
    ],
  },

  types: {
    title: 'Types',
    subtitle: 'Uncertain<T> and how confidence propagates.',
    anchors: ['Uncertain<T>', 'Confidence propagation', 'Type checking', 'v1 Belief<T>'],
    body: [
      {
        type: 'h2',
        text: 'Uncertain<T>',
        anchor: 'Uncertain<T>',
      },
      {
        type: 'p',
        text: 'Every LLM tool call returns an Uncertain<T>. The T is the expected return type. The confidence score (0.0–1.0) reflects how reliable that result is.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `results: Uncertain<Result[]> = search(topic)
// static checker confidence 0.92 from the tool signature; runtime confidence varies`,
      },
      {
        type: 'h2',
        text: 'Confidence propagation',
        anchor: 'Confidence propagation',
      },
      {
        type: 'p',
        text: 'Confidence propagates multiplicatively through calls. If a tool with base confidence 0.85 receives an input with confidence 0.92, the output has confidence 0.85 × 0.92 = 0.78.',
      },
      {
        type: 'code',
        lang: 'text',
        text: `search(topic)          → Uncertain<Result[], p=0.92>
summarize(results, ..) → Uncertain<Summary,  p=0.92 × 0.85 = 0.78>`,
      },
      {
        type: 'h2',
        text: 'Type checking',
        anchor: 'Type checking',
      },
      {
        type: 'p',
        text: 'If you annotate a variable with a type, the checker validates it matches the inferred type. Mismatch is a compile error. The inferred confidence is the tool base confidence multiplied by the input confidences.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `// ✗ declared Page, inferred Summary
result: Uncertain<Page> = summarize(page, topic)
// error: 'result' declared as Uncertain<Page> but inferred as Uncertain<Summary, p=0.85>
// p=0.85 assumes plain inputs; confidence multiplies through the arguments`,
      },
      {
        type: 'h2',
        text: 'v1 Belief<T>',
        anchor: 'v1 Belief<T>',
      },
      {
        type: 'p',
        text: 'v1 uses Belief<T> instead of Uncertain<T>. Tool calls return Result<Belief<T>, Error>, so `?` unwraps provider errors while keeping the confidence attached to the value.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `let summary = summarize(content, topic)?;   // Belief<Summary>

ensure confidence(summary) >= 0.80
  else error("low_confidence", "below threshold", true);

return summary;`,
      },
      {
        type: 'p',
        text: 'Reading .value discards confidence metadata: the checker warns with W_UNCHECKED_BELIEF, or fails with E_UNCHECKED_BELIEF under --strict. Use confident(cond, min) for control flow, checked(x, min) for an Option, and refinement types such as { n: Int | n > 0 } for static obligations.',
      },
    ],
  },

  parallel: {
    title: 'parallel {}',
    subtitle: 'Run multiple tool calls concurrently.',
    anchors: ['Syntax', 'Semantics', 'Confidence in parallel'],
    body: [
      {
        type: 'h2',
        text: 'Syntax',
        anchor: 'Syntax',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `parallel {
  page1: Uncertain<Page> = read_url(results[0].url)
  page2: Uncertain<Page> = read_url(results[1].url)
}
// page1 and page2 both available after block`,
      },
      {
        type: 'h2',
        text: 'Semantics',
        anchor: 'Semantics',
      },
      {
        type: 'p',
        text: 'All assignments inside parallel {} run concurrently on real OS threads (std::thread in the Rust runtime). The block is blocking — the next line after the block sees all results. There is no cancellation or partial binding: every branch runs to completion, then all results are bound. A tool error in a branch becomes a zero-confidence result rather than skipping the block; exceeding the budget aborts the run after the block.',
      },
      {
        type: 'h2',
        text: 'Confidence in parallel',
        anchor: 'Confidence in parallel',
      },
      {
        type: 'p',
        text: 'Each branch keeps its own independent confidence; branch confidences are not averaged. However, the runtime computes a consistency score from schema completeness across branches. When sources diverge (score below 0.99), every branch confidence is multiplied by that consistency score.',
      },
    ],
  },

  transaction: {
    title: 'transaction {}',
    subtitle: 'Blocks that roll back environment changes on null or budget failure.',
    anchors: ['Syntax', 'Rollback semantics'],
    body: [
      {
        type: 'h2',
        text: 'Syntax',
        anchor: 'Syntax',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `transaction {
  written:  Uncertain<bool> = write_file("config.json", data)
  deployed: Uncertain<bool> = deploy("api-service")
}`,
      },
      {
        type: 'h2',
        text: 'Rollback semantics',
        anchor: 'Rollback semantics',
      },
      {
        type: 'p',
        text: 'Before the block starts, the runtime snapshots the current environment (all variable bindings). If a step evaluates to Null or the token budget is exceeded, remaining steps are skipped and the snapshot is restored — variables revert to their pre-transaction values. Tool backend errors are represented as zero-confidence Uncertain values, not exceptions, so they do not by themselves trigger a rollback. This is env-level rollback, not DB-level; real side-effects (files written, API calls made) are not undone.',
      },
    ],
  },

  cli: {
    title: 'Commands',
    subtitle: 'The crux CLI reference.',
    anchors: ['Run a file', 'Flags', 'Environment'],
    body: [
      {
        type: 'h2',
        text: 'Run a file',
        anchor: 'Run a file',
      },
      {
        type: 'code',
        lang: 'bash',
        text: `crux [--mock] <file.cx>
crux run [--mock] <file.cx>
crux run [--mock] "description"
crux check [--strict] <file.cx>
crux test <file.cx>`,
      },
      {
        type: 'p',
        text: 'Files without a pragma use the v0.3 surface. Files that start with `crux 1;` opt into the in-progress v1 checker. `crux test` currently supports v1 sources only: it checks test provider coverage and runs the tests against substituted mock providers. `crux run` for v1 currently requires `--mock`; `crux run "description"` builds and runs a v0.3 inline agent from a natural-language description.',
      },
      {
        type: 'h2',
        text: 'Flags',
        anchor: 'Flags',
      },
      {
        type: 'code',
        lang: 'text',
        text: `--mock      Force mock backend (no API key needed)
--strict    Treat v1 unchecked-belief warnings as errors
--version   Print compiler version (-V also works)
--help      Print usage (-h also works)`,
      },
      {
        type: 'h2',
        text: 'Environment',
        anchor: 'Environment',
      },
      {
        type: 'code',
        lang: 'bash',
        text: `ANTHROPIC_API_KEY=sk-...  # enables the Anthropic/Claude backend for v0.3 runs; unset falls back to mock. v1 runs currently require --mock.`,
      },
    ],
  },

  examples: {
    title: 'Examples',
    subtitle: 'Real .cx programs to copy from.',
    anchors: ['Research agent', 'Deploy agent', 'Bad agent', 'v1 examples'],
    body: [
      {
        type: 'h2',
        text: 'Research agent',
        anchor: 'Research agent',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `agent Researcher capabilities[search, read_url, summarize] {

  memory working currentQuery: str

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

run Researcher."research {topic}"("quantum computing")`,
      },
      {
        type: 'h2',
        text: 'Deploy agent',
        anchor: 'Deploy agent',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `agent DeployAgent capabilities[write_file, deploy] {

  intent "write and deploy config" {
    using write_file, deploy
    budget tokens = 2000

    transaction {
      written:  Uncertain<bool> = write_file("config.json", "data")
      deployed: Uncertain<bool> = deploy("api-service")
    }

    return deployed
  }
}

run DeployAgent."write and deploy config"()`,
      },
      {
        type: 'h2',
        text: 'Bad agent',
        anchor: 'Bad agent',
      },
      {
        type: 'p',
        text: 'This program fails the checker — deploy is not in capabilities:',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `agent BrokenAgent capabilities[search, summarize] {
  intent "deploy without permission" {
    results  = search("targets")
    deployed = deploy("prod-server")  // ← compile error
    return deployed
  }
}
// ✗ tool 'deploy' called in intent "deploy without permission" but not declared in agent's capabilities`,
      },
      {
        type: 'h2',
        text: 'v1 examples',
        anchor: 'v1 examples',
      },
      {
        type: 'p',
        text: 'The full v1 acceptance example in the repository is examples/v1/research.cx. This compact program shows the same pieces: a tool with needs effects, a refinement type, Belief<Summary>, a provider-substituted test, a mock run, and the bad examples described below.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `crux 1;

record Summary { text: Str }

tool summarize(content: Str, topic: Str) -> Summary
  from host "summarize"
  needs { llm }
  quality 0.95
  readonly;

agent Researcher {
  needs { llm }

  intent research(topic: { t: Str | len(t) > 0 }) -> Belief<Summary>
    needs { llm }
  {
    let summary = summarize(topic, topic)?;

    ensure confidence(summary) >= 0.80
      else error("low_confidence", "summary below 0.80", true);

    return summary;
  }
}

test "research with fake world" {
  with { llm = scripted_llm("[]") };

  let summary = Researcher.research("quantum computing")?;
  ensure confidence(summary) >= 0.80
    else fail("confidence below 0.80");
}

run Researcher.research("quantum computing");`,
      },
      {
        type: 'p',
        text: 'The bad examples each fail with one intended code: bad_effect.cx → E_EFFECT_UNCOVERED, bad_delegation.cx → E_DELEGATION, bad_bounds.cx → E_BOUNDS_UNPROVEN, bad_provider.cx → E_TEST_EFFECT_UNPROVIDED, bad_type.cx → E_TYPE_MISMATCH, and bad_budget_invalid.cx → E_BUDGET_INVALID. bad_budget.cx passes the checker but stops at runtime with budget_exceeded.',
      },
    ],
  },

  memory: {
    title: 'Memory',
    subtitle: 'Memory scopes and what currently persists.',
    anchors: ['working', 'longterm', 'episodic'],
    body: [
      {
        type: 'h2',
        text: 'working',
        anchor: 'working',
      },
      {
        type: 'p',
        text: 'Held in memory per agent for the lifetime of a single runtime process. Values written in a run or agent call are restored into the next run of that agent within the same process; nothing is persisted to disk across separate crux invocations.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: 'memory working currentQuery: str',
      },
      {
        type: 'h2',
        text: 'longterm',
        anchor: 'longterm',
      },
      {
        type: 'p',
        text: 'Syntax is parsed and accepted. Runtime persistence is not implemented yet — the planned v1 memory design is described in docs/spec/v1.md. Goal: file-backed persistence across runs.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: 'memory longterm learnedFacts: str[]  // parsed, not yet executed',
      },
      {
        type: 'h2',
        text: 'episodic',
        anchor: 'episodic',
      },
      {
        type: 'p',
        text: 'Syntax is parsed and accepted. Runtime persistence is not implemented yet — the planned v1 memory design is described in docs/spec/v1.md. Goal: append-only log of past results per agent.',
      },
      {
        type: 'code',
        lang: 'crux',
        text: 'memory episodic pastSearches: str[]  // parsed, not yet executed',
      },
    ],
  },

  budget: {
    title: 'Budget',
    subtitle: 'Token limits per intent.',
    anchors: ['Syntax', 'Enforcement'],
    body: [
      {
        type: 'h2',
        text: 'Syntax',
        anchor: 'Syntax',
      },
      {
        type: 'code',
        lang: 'crux',
        text: 'budget tokens = 3000',
      },
      {
        type: 'h2',
        text: 'Enforcement',
        anchor: 'Enforcement',
      },
      {
        type: 'p',
        text: 'For v0.3, the runtime tracks cumulative token usage and stops further tool calls once the budget is exceeded. When the Anthropic backend is active, token counts come from the API response. With the mock backend, each call adds a random estimate of 150–400 tokens. For v1, intents validate `budget { tokens, calls, wall }` clauses; the mock runtime enforces `tokens` and `calls` before tool dispatch by reserving 100 tokens and one call per tool call, while `wall` is parsed and syntax-checked but not enforced yet.',
      },
    ],
  },

  confidence: {
    title: 'Confidence',
    subtitle: 'How uncertainty flows through a program.',
    anchors: ['Base values', 'Propagation', 'Threshold'],
    body: [
      {
        type: 'h2',
        text: 'Base values',
        anchor: 'Base values',
      },
      {
        type: 'p',
        text: 'The checker assigns each built-in tool a base confidence reflecting typical reliability (the mock backend randomizes around these values and the Anthropic backend returns its own confidence):',
      },
      {
        type: 'code',
        lang: 'text',
        text: `search     → 0.92
read_url   → 0.88
summarize  → 0.85
write_file → 0.99
deploy     → 0.95
http_get   → 0.90
http_post  → 0.90
classify   → 0.78
extract    → 0.82`,
      },
      {
        type: 'h2',
        text: 'Propagation',
        anchor: 'Propagation',
      },
      {
        type: 'p',
        text: 'The checker models propagation multiplicatively: when a tool call receives Uncertain inputs, its static confidence is tool_base × each input confidence (and the runtime similarly multiplies the backend confidence by received input confidences). This models the compounding uncertainty of chained model calls.',
      },
      {
        type: 'h2',
        text: 'Threshold',
        anchor: 'Threshold',
      },
      {
        type: 'p',
        text: 'The runtime display threshold is 0.80. Results below 0.80 are printed with a HUMAN REVIEW REQUIRED warning. Retry/stop behaviour is controlled by terminate when ... or attempts > N.',
      },
    ],
  },
}
