# Crux Rebuild Plan (v0.1)

Status: **active development** (0.1 vertical slice: compiler, CLI, examples,
unit + end-to-end tests, `Option`/`Result`/`?`, imports/modules, docs and site).

This document supersedes the previous "agent language" direction. The old v0.3/v1
compiler is preserved in git history only; it is not the product we are building.

## 1. Why we reset

The previous plan tried to sell a language on `Belief<T>`, compile-time budget
ledgers, journaled replay, eval harnesses, and agent-specific authority syntax.
Nobody asked for those features. They are interesting engineering, not reasons a
developer adopts a language.

What actually makes developers adopt a language:

- It is **easy to learn and write**.
- It is **fast and memory-safe**.
- It **ships batteries** so a real program works without hunting for libraries.
- It **runs everywhere** (macOS, Linux, Windows, WASM) with no toolchain pain.
- It has **great tooling**: fast checks, clear diagnostics, formatter, LSP,
  package manager, playground.
- It has a **real ecosystem** and open contribution path.
- It has **killer demos** that show real programs being built quickly.

## 2. The product

**Crux is the fast, batteries-included language for building real software:
Go-simple, more expressive than Go, zero-pain cross-platform, with the Go
ecosystem behind it.**

Target users:

- Developers who want Go's simplicity and tooling but miss sum types, exhaustive
  matching, null safety, and cleaner error handling.
- Developers building CLIs, web services, SQLite-backed apps, and tools who want
  one static binary without Python/Node runtimes or Rust's learning curve.
- Teams turned off by Blood's ownership/linear/layers complexity and heavy
  toolchain requirements.

What we explicitly do **not** sell as core language features:

- `Belief<T>` and confidence types
- Compile-time economic budget ledgers
- Journaled deterministic replay runtime
- Built-in eval/calibration harnesses
- Agent/intent/authority keywords

Those ideas may exist later as ordinary libraries if users ask for them. They
are not compiler features.

## 3. How we beat Blood

Blood's real strengths: fast native/WASM compiler, batteries (UI, SQL, HTTP,
SQLite, compression, etc.), ownership safety, self-hosting, verification
packages, agent skill.

Blood's real weaknesses (our attack surface):

| Blood weakness | Crux response |
|---|---|
| Ownership, linear types, layers, services, borrow rules, 100+ traps | Go-simple managed language; no borrow checker; memory-safe by default |
| Clang/Xcode/LLVM build requirements; macOS 15+; x86-64-v3 AVX2; Windows experimental | Single `crux` binary; Go cross-compilation; Windows first-class; no Clang for default path |
| Huge docs and steep ramp | Small spec, fast docs, playground, examples |
| Pre-alpha home-grown crypto/TLS (unaudited) | Use Go standard library crypto/TLS and pure-Go SQLite |
| No central registry; git-tag dependencies; manual grant editing; rejects outside PRs | Package manager + registry; one-command add; open contributions |
| Reimplements the world in Blood | Lean on the Go ecosystem and thin batteries |
| Huge compiler | Rust-hosted compiler emitting Go; fast iteration, easy contribution |

We also beat Go on the things Go developers actually complain about:

- Sum types / enums + exhaustive `match`
- `Option<T>` / `Result<T, E>` instead of nil and repeated `if err != nil`
- Concise error propagation
- Batteries preconfigured (`http`, `sqlite`, `json`, `cli`, `log`, `time`)
- Clean, modern syntax while staying readable

## 4. The high-leverage backend bet: compile Crux to Go

The Crux compiler is written in Rust. It lowers Crux to Go source and invokes
the Go toolchain.

This is an implementation strategy, not a compromise:

- **Memory safety + GC for free** — no borrow checker, no GC to write.
- **Concurrency for free** — goroutines/channels map cleanly to Crux tasks.
- **Cross-compilation for free** — macOS, Linux, Windows, ARM/x64, WASM.
- **Audited crypto/TLS for free** — Go standard library.
- **HTTP/2, SSE, JSON, files, networking for free** — Go standard library.
- **SQLite for free** — pure-Go SQLite (`modernc.org/sqlite`).
- **Ecosystem for free** — Crux can bind Go packages directly (planned).
- **Fast builds** — Go compiles in seconds; our incremental checker keeps
  `crux check` instant.

We own the language design and semantics. If benchmarks later demand it, a
native backend can be added for hot code. The Go backend gets us a working,
fast, shippable compiler now.

## 5. Compiler architecture

Rust crate in `compiler/`:

```
src/
  main.rs        CLI: check, run, build, test, version, help
  diag.rs        spans, diagnostics, pretty + JSON rendering
  lexer.rs       tokens
  ast.rs         AST with spans and expression IDs
  parser.rs      recursive descent + precedence-climbing expressions
  modules.rs     file-relative import loader, cycle checks, AST flattening
  types.rs       type model + builtin signatures
  checker.rs     name/type/control-flow/pattern checking
  codegen_go.rs  Go source emission
```

Pipeline:

```
.cx entry source
  -> Lexer -> tokens (per file)
  -> Parser -> AST (per file)
  -> Module loader + rewriter -> canonical single Program
       (recursively follows imports; module-qualified names, fresh expr IDs)
  -> Checker -> typed AST map (expr ids -> types) + symbol tables
  -> Go codegen -> main.go (+ crux_test.go for `crux test`)
  -> `go build` / `go test`
```

Diagnostics are coded (`E_SYNTAX`, `E_TYPE`, `E_NAME`, ...), carry `file:line:col`
spans, and support `--json`.

### Go codegen conventions

- User identifiers that collide with Go keywords/predeclared names are escaped
  with a reserved prefix.
- Generated helpers, imports, and temporaries use a `__cx_` prefix; user
  identifiers starting with `__` are rejected so collisions are impossible.
- Imported module declarations are canonicalized as `module.Name` and lowered
  to `__cx_mod_<module>__<Name>`, with unique prefixes per canonical file path.
- `enum` values are tagged structs with generated constructor helpers.
- `Option<T>` and `Result<T, E>` lower to generic tagged structs in a small
  generated prelude (`__cx_Option[T]`, `__cx_Result[T, E]`) with `String()`
  methods for readable printing.
- `match` compiles to a Go `switch` on the tag (or value for primitive matches),
  lowered into statements plus a temporary variable when used as an expression.
- `?` lowers to an early `return` of `None`/`Err` on the failure tag, then
  extracts the success payload.
- `List<T>` maps to `[]T` (with `Int` -> `int64`).
- `struct` maps to a Go struct.

### Memory and concurrency model (language semantics)

- Managed memory. No manual memory management in user code.
- Structured tasks planned: `parallel`/`task`/channels map to Go goroutines and
  channels with cancellation.
- No undefined behavior from user code; generated Go is memory-safe.

## 6. Language 0.1 surface (current target)

Implemented in the current 0.1 slice:

- `fn` declarations with typed parameters and optional return type
- `struct` declarations, field access, struct literals
- `enum` declarations (unit and tuple variants), constructors, `match`
- `Option<T>` / `Result<T, E>` with `Some`/`None`, `Ok`/`Err`, exhaustive
  matching, and `?` propagation
- Exhaustive matching checks for enums, `Option`, `Result`, and bools (wildcard
  accepted)
- `let` / `let mut`, assignment to mutable locals
- `if` / `else` (statement and expression), `while`, `for x in xs`,
  `for i, x in xs`
- `return`
- Expressions: literals, variables, unary/binary ops, calls, field access,
  list literals and indexing, blocks, `match`, `if`, postfix `?`
- Types: `Int`, `Float`, `Bool`, `String`, `List<T>`, `Option<T>`,
  `Result<T, E>`, structs, enums
- Builtins: `println`, `print`, `eprintln`, `len`, `str`, `assert`, `now_ms`,
  `sleep`
- Inline `test "name" { ... }` blocks, run with `crux test`
- Multi-file projects with file-relative `import`, optional aliases, cycle
  detection, and per-file diagnostics

Planned next (in order):

1. maps, string interpolation, methods, closures, user-defined generics
2. `crux fmt`, `crux lint`, `crux new`, `crux dev`
3. HTTP server/client, JSON derive, SQLite batteries
4. Go package import
5. incremental check store, LSP, playground, package registry
6. concurrency primitives (`task`, channels, cancellation)
7. WASM target, prebuilt release binaries, installer

See `docs/SPEC.md` for the concrete syntax and semantics.

## 7. 30-day roadmap

### Week 1 — language + compiler end-to-end
- Spec freeze, Rust compiler, Go codegen.
- CLI `check`, `run`, `build`, `test`.
- Examples: hello, CLI tool, enums/pattern matching, list processing.
- Acceptance: all examples compile and run via Go on the local machine;
  benchmarks vs Blood/Go build time recorded.

### Week 2 — batteries + Go interop
- JSON derive, HTTP client/server, SSE, SQLite, CLI args, config/env, logging,
  regex, crypto/TLS wrappers.
- Import Go packages through generated bindings.
- Formatter, `crux dev` watch mode, incremental content-addressed check store.
- Acceptance: SQLite-backed JSON API and CLI search tool in Crux; import a real
  Go library; warm `crux check` under 100 ms.

### Week 3 — ecosystem + tooling
- `crux new`, package manager + registry MVP, lockfile hashes, templates.
- Prebuilt release binaries for macOS/Linux/Windows; one-line installer.
- WASM target basics + browser playground; `crux fmt`; LSP basics; `--json`
  diagnostics.
- Acceptance: clean machine -> install -> `crux new app` -> run in under 2
  minutes on macOS/Linux/Windows.

### Week 4 — demos, benchmarks, launch
- LLM gateway demo (streaming proxy, 1,024 streams, no Xcode/Clang).
- SQLite todo web app demo.
- CLI tools demo (grep/jq-style).
- Benchmarks vs Blood and Go: build time, runtime, binary size, LOC.
- Docs, skill, site rewrite; release v0.1.0; launch.

## 8. Success metrics

- Install to running app: < 2 minutes
- Platforms working out of the box: macOS, Linux, Windows, WASM
- Same app LOC vs Blood: 50–70% less
- Warm `crux check`: < 100 ms
- Real Go library import: works
- Package install: one command
- Benchmarks vs Blood and Go: published, cold and warm
- Demos: LLM gateway, SQLite web app, CLI tools

## 9. Deliberate non-goals for v0.1

- Native machine-code backend (Go backend first)
- Borrow checker / ownership semantics / manual memory management
- Own TLS/crypto implementation (use Go stdlib / audited crates)
- Own UI toolkit (desktop UI via webview later if needed)
- Own SQL engine (use pure-Go SQLite)
- Own compression/codec suite (Go stdlib / crates)
- Self-hosting compiler
- Agent-specific language features

## 10. Working agreements

- Keep docs and implementation in sync; `docs/SPEC.md` is the syntax source of
  truth for v0.1.
- Every feature ships with tests and at least one runnable example.
- Diagnostics are coded, spanned, and (soon) JSON-capable.
- No feature is claimed in README/site before it runs.
- Public docs remain honest about status and limitations.
