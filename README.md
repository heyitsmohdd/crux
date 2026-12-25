# Crux

[![CI](https://github.com/heyitsmohdd/crux/actions/workflows/ci.yml/badge.svg)](https://github.com/heyitsmohdd/crux/actions/workflows/ci.yml)

Crux is a fast, batteries-included programming language with a Go-simple feel.
Source files use the `.cx` extension, and the compiler lowers Crux to Go so
programs inherit Go's garbage collector, cross-compilation, standard library,
and native binaries.

> **Status: early development (0.1 vertical slice).** The Rust compiler in
> `compiler/` implements the core language described in [`docs/SPEC.md`](docs/SPEC.md)
> and runs through the Go 1.22+ toolchain. Crux is not published on crates.io,
> has no package registry yet, and is not production-ready.

## Why Crux

Go is simple and ships a great runtime, but it lacks sum types, exhaustive
matching, and concise error handling, and its tooling has sharp edges. Crux
keeps Go's operational simplicity while adding:

- `enum` types with payloads and exhaustive `match`
- `Option<T>` and `Result<T, E>` with `Some`/`None`, `Ok`/`Err`, exhaustive
  matching, and `?` error propagation
- `struct` values, `List<T>`, and immutable-by-default locals (`let` / `let mut`)
- Expressions as values (`if`, `match`, blocks) with clean, readable syntax
- A small batteries-included standard surface, starting with printing, lists,
  assertions, and time (more planned)
- Fast compilation and compact coded diagnostics (`E_TYPE`, `E_MATCH`, ...)

Agent-specific features (`Belief<T>`, budgets, replay, eval harnesses, authority
keywords) are deliberately **not** part of the language.

## Example

```crux
enum Shape {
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
    println(area(Shape.Circle(2)));
    println(area(Shape.Rect(4, 5)));
    println(area(Shape.Empty));
}
```

More runnable programs live in [`examples/`](examples).

### Option, Result, and `?`

```crux
fn checked_div(a: Int, b: Int) -> Result<Int, String> {
    if b == 0 {
        Err("division by zero")
    } else {
        Ok(a / b)
    }
}

fn halve_then_add(a: Int) -> Result<Int, String> {
    let half = checked_div(a, 2)?;
    Ok(half + 1)
}

fn main() {
    match halve_then_add(10) {
        Ok(v) => println("ok", v),
        Err(e) => println("error", e),
    }
    let missing: Option<Int> = None;
    println(missing, Some(42));
}
```

`?` early-returns `None` from an `Option`-returning function or `Err(e)` from a
`Result`-returning function when the error type matches. `None` and `Ok`/`Err`
need an expected type when their type arguments cannot be inferred from context
(`E_INFER`).

### Modules and imports

Projects can be split across multiple `.cx` files. Imports resolve relative to
the importing file, and every top-level declaration in a module is exported.

```crux
// math.cx
fn add(a: Int, b: Int) -> Int {
    a + b
}

struct Point {
    x: Int,
    y: Int,
}
```

```crux
// main.cx
import "math"
import m "math.cx"   // optional alias

fn main() {
    let p = math.Point { x: 2, y: 3 };
    println(m.add(p.x, p.y));
}
```

Imported declarations are accessed through the module alias (`math.Point`,
`math.add`), with `.cx` optional in the import path. Import cycles, missing
files, duplicate aliases, and alias/top-level collisions report `E_IMPORT`.
`crux test` also runs tests from imported modules. See
[`examples/modules/`](examples/modules) for a runnable example.

## Build and run

The compiler is a zero-dependency Rust crate. Running, building, and testing
Crux programs also requires Go 1.22+ on `PATH`.

```bash
# Build the compiler
cd compiler
cargo build --release
./target/release/crux version

# Check, run, build, and test
./target/release/crux check ../examples/hello.cx
./target/release/crux run ../examples/enums.cx
./target/release/crux run ../examples/results.cx
./target/release/crux run ../examples/modules/main.cx
./target/release/crux build ../examples/hello.cx -o ./hello
./target/release/crux test ../examples/tests.cx
./target/release/crux test ../examples/modules/main.cx

# Compiler tests (unit + end-to-end)
cargo test --release
```

### CLI

```
crux check <file.cx> [--json]     Parse and typecheck
crux run <file.cx> [-- args...]   Compile and run a program
crux build <file.cx> [-o <path>]  Build a native binary (default ./<stem>)
crux test <file.cx>               Run inline test blocks
crux version                      Print version
crux help                         Show this help
```

`--json` prints a JSON array of diagnostics on stdout; pretty diagnostics go to
stderr and use `file:line:col` with a caret snippet.

## What is implemented in 0.1

- `fn` declarations with typed parameters and optional return types
- `struct` declarations, struct literals, and field access
- `enum` declarations (unit and payload variants), constructors, and `match`
- `Option<T>` (`Some(x)` / `None`) and `Result<T, E>` (`Ok(x)` / `Err(e)`)
  with exhaustive `match` and `?` propagation
- Exhaustive matching for enums, `Option`, `Result`, and booleans
- `let`, `let mut`, assignment to mutable locals, `if`/`else`, `while`, `for`
  (`for x in xs`, `for i, x in xs`), `return`
- Expressions: literals, variables, unary/binary operators, calls, field access,
  list literals/indexing, blocks, `if`, `match`, postfix `?`
- Types: `Int`, `Float`, `Bool`, `String`, `List<T>`, `Option<T>`,
  `Result<T, E>`, structs, enums
- Builtins: `println`, `print`, `eprintln`, `len`, `str`, `assert`, `now_ms`,
  `sleep`
- Inline `test "name" { ... }` blocks run with `crux test`
- Multi-file projects with file-relative `import` declarations, optional
  aliases, recursive loading, cycle detection, and per-file diagnostics
- Coded diagnostics with JSON output

### Known limitations

- No maps, string interpolation, methods, closures, or user-defined generics yet
- `Some`, `None`, `Ok`, and `Err` are reserved constructor names; `None` needs
  an expected `Option<T>`, and `Ok`/`Err` need an expected `Result<T, E>` when
  the other type argument cannot be inferred
- No formatter (`crux fmt`), `new`, linting, LSP, package manager, or docs
  generator yet
- No built-in HTTP, JSON, or SQLite libraries yet
- Local variables cannot shadow other locals, parameters, builtins, constructors,
  top-level declarations, or import aliases
- Every top-level declaration in an imported module is exported; there is no
  `pub` or private declaration syntax yet, and imported imports are not
  re-exported
- Struct fields are immutable (assignment is only allowed to `let mut` locals)
- `enum`, `Option`, and `Result` equality uses deep structural comparison;
  struct/list equality is not supported

See [`docs/SPEC.md`](docs/SPEC.md) for the complete syntax and semantics, and
[`docs/PLAN.md`](docs/PLAN.md) for the roadmap.

## Layout

```
compiler/           Rust compiler and CLI (zero external dependencies)
  src/              lexer, parser, module loader, checker, Go codegen, diagnostics, CLI
  tests/            end-to-end CLI tests
examples/           sample .cx programs
docs/SPEC.md        language specification for the implemented 0.1 subset
docs/PLAN.md        product direction and roadmap
editors/vscode/     basic VS Code syntax highlighting
web/                landing page and docs site (React + Vite)
.github/workflows/  CI: compiler tests + website build
```

## Website

```bash
cd web
npm install
npm run dev
```

## License

MIT. See [`LICENSE`](LICENSE).

---

*Early development. Syntax and semantics may change before 1.0.*
