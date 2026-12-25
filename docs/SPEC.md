# Crux 0.1 Language Specification

Status: **draft, implemented subset** (see `docs/PLAN.md`). The compiler lives in
`compiler/` and compiles Crux to Go source.

Legend: ✅ implemented in the current vertical slice. 🚧 planned next.

## 1. Source files

- Extension: `.cx`
- Encoding: UTF-8.
- Multi-file projects ✅: an entry file may `import` sibling or nested `.cx`
  files (see §4). All commands (`check`, `run`, `build`, `test`) load the entry
  file's full import graph.
- Comments:
  - Line comments start with `//` (including `///`) ✅.
  - Block comments `/* ... */` are non-nesting ✅.

## 2. Lexical structure

### Identifiers ✅

`[A-Za-z_][A-Za-z0-9_]*`

Identifiers starting with `__` are reserved for generated code and are rejected
with `E_RESERVED_IDENT`.

### Keywords ✅

`import fn struct enum let mut if else while for in return match test true false`

### Literals ✅

- Integer: decimal digits with optional `_` separators (`1_000`), type `Int`.
- Float: digits `.` digits (`3.14`), type `Float`.
- String: double-quoted with escapes `\n \t \r \\ \" \0`.
- Bool: `true`, `false`.

### Operators and punctuation ✅

```
+  -  *  /  %  ==  !=  <  <=  >  >=  &&  ||  !  =  ?
(  )  {  }  [  ]  ,  :  ;  .  =>  ->
```

## 3. Types

Implemented ✅:

- `Int` — 64-bit signed integer (`int64` in Go)
- `Float` — 64-bit float (`float64` in Go)
- `Bool` — boolean
- `String` — UTF-8 text
- `List<T>` — growable list (`[]T` in Go)
- `Option<T>` — optional value: `Some(T)` or `None`
- `Result<T, E>` — success `Ok(T)` or failure `Err(E)`
- `Unit` — internal type of functions with no return arrow and of
  statements/builtins that produce no useful value; it cannot be written in type
  positions
- Named `struct` and `enum` types

Planned 🚧: `Map<K, V>`.

There is no implicit numeric conversion. Write `1.0` for a `Float`.

## 4. Declarations ✅

All top-level declarations are exported from their module; there is no `pub`
in 0.1.

- Top-level names (functions, structs, enums) must be unique within a module
  (`E_NAME`), and may not use `_`, a builtin name, or a constructor name
  (`Some`, `None`, `Ok`, `Err`).
- Import aliases must be unique within a module and may not collide with a
  top-level declaration or another alias (`E_IMPORT`).
- Test names must be unique (`E_NAME`); duplicate enum variant names are
  `E_NAME`; duplicate struct field declarations are `E_TYPE`.
- `_` cannot be used as a declaration, parameter, local, or pattern payload
  binding name (`E_NAME`).
- **No shadowing:** within one function, a local name may not reuse the name of
  a parameter or any other local in an enclosing or sibling block, loop
  variable, or pattern binding (`E_NAME`). Locals also may not collide with
  top-level declarations, builtins, constructors, or import aliases.
- Value types with direct recursion (for example `struct A { b: B }` with
  `struct B { a: A }`) are rejected with `E_TYPE`. Recursion through
  `List<...>` is allowed; recursion through `Option<...>` or `Result<...>` is
  rejected because those are stored by value.

### Imports and modules ✅

```crux
import "math"         // default alias: math
import m "util/math.cx"  // explicit alias

fn main() {
    let p = math.Point { x: 2, y: 3 };
    println(m.add(p.x, p.y));
}
```

- Syntax: `import "path"` or `import alias "path"`, with an optional trailing
  `;`. Paths are resolved relative to the directory of the importing file.
  The `.cx` extension is optional (`import "math"` loads `math.cx`; both
  `"math.cx"` and subdirectory paths like `"util/math"` work).
- The default alias is derived from the target file's stem, sanitized to a
  valid identifier (`-` and other non-identifier characters become `_`;
  reserved words, builtins, and constructors get an `m_` prefix).
- Every top-level `fn`, `struct`, and `enum` in an imported file is exported
  and accessed with the alias: `math.add(...)`, `math.Point { ... }`,
  `math.Shape.Circle(...)`, qualified types (`fn f(p: math.Point)`), and
  qualified patterns (`math.Shape.Circle(r)`).
- Imports are private to the file that declares them: an imported file loads
  its own imports, but the importer cannot access them through the imported
  alias. An imported module also cannot see declarations from the importer:
  every name it uses must be its own declaration, a direct import, or a local.
  Modules may import each other in a DAG; cycles report `E_IMPORT`.
- Modules are deduplicated by canonical path, so importing the same file via
  different relative paths loads it once. Duplicate stems in different
  directories receive distinct internal prefixes.
- Missing or unreadable imports, import cycles, duplicate aliases, and
  alias/top-level collisions report `E_IMPORT` with the importing file's
  location. Unknown modules (`m.nope`) and unknown members report `E_NAME`;
  using a module as a value is `E_NAME`; using a function as a type is
  `E_TYPE`.
- Local bindings may not shadow import aliases (`E_NAME`).
- `crux test` runs tests from all loaded modules; tests from imported modules
  are prefixed with the module name in the test runner.
- Diagnostics and `assert` failure locations carry the correct file path for
  imported files, including `--json` output.

### Functions

```crux
fn add(a: Int, b: Int) -> Int {
    return a + b;
}

fn greet(name: String) {
    println("hello", name);
}
```

- Parameters are immutable.
- Omitted return type means Unit.
- A function body is a block. Its **tail expression** (if present, without a
  trailing `;`) is the implicit return value.
- `main` must take no parameters and return Unit (or omit the arrow), and
  cannot be called from Crux code (`E_CALL`).
- `run` and `build` require a `main` function (`E_NAME`); `test` requires at
  least one `test` block.
- A non-Unit function whose body ends without a tail expression must diverge on
  every path (for example via `return` or a diverging `if`/`match`), otherwise
  it reports `E_TYPE`.
- `return;` is valid in Unit functions; `return expr;` is valid in non-Unit
  functions. Returning a value from a Unit function or omitting the value in a
  non-Unit function is `E_TYPE`.

### Structs

```crux
struct Point {
    x: Int,
    y: Int,
}
```

- Construction requires every field exactly once:
  `Point { x: 1, y: 2 }`.
- Fields are accessed with `.`: `p.x`.
- Duplicate field names, duplicate fields in a literal, unknown fields, and
  missing fields are `E_TYPE`.
- Struct fields are immutable: there is no field assignment in 0.1
  (`p.x = 1` is rejected with `E_MUT`).

### Enums

```crux
enum Shape {
    Circle(Int),
    Rect(Int, Int),
    Empty,
}
```

- Variants are either unit (`Empty`) or tuple (`Circle(Int)`).
- Construction: `Shape.Circle(2)`, `Shape.Rect(3, 4)`, `Shape.Empty`.
- Enums are nominal and support `==`/`!=` (including payloads, compared deeply;
  generated Go uses `reflect.DeepEqual`). Struct and list equality is not
  supported. Generic enums are planned 🚧.

### Option and Result

```crux
fn find(xs: List<Int>, target: Int) -> Option<Int> {
    for i, x in xs {
        if x == target {
            return Some(i);
        }
    }
    None
}

fn checked_div(a: Int, b: Int) -> Result<Int, String> {
    if b == 0 {
        Err("division by zero")
    } else {
        Ok(a / b)
    }
}
```

- `Option<T>` is constructed with `Some(value)` or `None`.
- `Result<T, E>` is constructed with `Ok(value)` or `Err(error)`.
- Constructors are global names and are reserved; they cannot be declared or
  rebound. `Some`, `Ok`, and `Err` must be called with exactly one argument
  (`E_CALL` otherwise); `None` is a value and is not callable.
- `Some(x)` infers `Option<T>` from `x`. `None` needs an expected
  `Option<T>` (for example from a `let` annotation, parameter, return type, or
  match arm); otherwise it reports `E_INFER`.
- `Ok(x)` and `Err(e)` need an expected `Result<T, E>` so the other type
  argument is known; otherwise they report `E_INFER`.
- `Option` and `Result` support `==`/`!=` when both operands have the same type,
  comparing payloads deeply (generated Go uses `reflect.DeepEqual`). Ordering
  and arithmetic are not supported.
- `println`, `print`, `eprintln`, and `str` render them as `Some(x)`, `None`,
  `Ok(x)`, and `Err(e)`.

### `?` propagation

`?` is a postfix operator on an `Option<T>` or `Result<T, E>` expression:

```crux
fn first_plus_one(xs: List<Int>) -> Option<Int> {
    let index = find(xs, 20)?;
    Some(index + 1)
}

fn div_chain(a: Int, b: Int) -> Result<Int, String> {
    let quotient = checked_div(a, b)?;
    let halved = checked_div(quotient, 2)?;
    Ok(halved + 100)
}
```

- On `Option<T>`, `?` evaluates to `T` for `Some(v)` and early-returns `None`
  for `None`. The enclosing function must return `Option<...>` (`E_TYPE`
  otherwise).
- On `Result<T, E>`, `?` evaluates to `T` for `Ok(v)` and early-returns
  `Err(e)` for `Err(e)`. The enclosing function must return `Result<..., E>`
  with the same error type `E` (`E_TYPE` otherwise).
- `?` on any other type is `E_TYPE`. Because `main` and tests return Unit, `?`
  cannot be used there directly.

### Tests ✅

```crux
test "addition works" {
    assert(1 + 1 == 2);
}
```

`crux test file.cx` compiles tests to Go tests and runs `go test -v`, including
tests from imported modules. Test bodies have type Unit (they are checked like
Unit-returning functions). A file with tests does not need a `main` function for
`crux test`.

## 5. Statements ✅

- `let name = expr;` — immutable binding, type inferred.
- `let mut name = expr;` — mutable binding; assignment `name = expr;` allowed
  only to mutable locals.
- `let name: Type = expr;` — annotated binding.
- `return;` / `return expr;`
- `if cond { ... } [else if ... | else { ... }]` — statement or expression.
- `while cond { ... }`
- `for x in list { ... }` and `for i, x in list { ... }`
  - `i` is `Int`.
- Expression statement: `expr;` (the `;` may be omitted after a block-like
  `if`/`match`/`{ ... }` expression).
- A trailing expression at the end of a block is the block's value.

## 6. Expressions ✅

Precedence, lowest to highest:

1. Assignment `target = value` (right-associative; target must be a mutable
   local variable; expression type Unit)
2. `||`
3. `&&`
4. `== !=`
5. `< <= > >=`
6. `+ -`
7. `* / %`
8. Unary `! -`
9. Postfix: call `f(args)`, field `e.name`, index `e[i]`, try `e?`
10. Primary: literals, identifiers, `(expr)`, list literal `[a, b]`,
    struct literal, `if` expression, `match` expression, block expression

Rules:

- `&&`/`||` require `Bool` and short-circuit.
- Arithmetic `+ - * / %` require both operands the same numeric type; `%` is
  `Int` only; `+` also concatenates `String`.
- Ordering comparisons work on `Int`, `Float`, `String` (same type).
- `==`/`!=` work on matching `Int`, `Float`, `Bool`, `String`, enum, `Option`,
  or `Result` values.
- Unary `!` requires `Bool`; unary `-` requires numeric.
- `if` used as an expression requires `else`; both branches must have a
  compatible type. `if` without `else` is Unit.
- `match` requires exhaustive patterns (see §7).
- List literal `[e1, e2]` infers `List<T>` from the elements; an empty list
  `[]` needs an expected type (`let xs: List<Int> = [];`).
- Indexing `list[i]` requires `i: Int` and returns the element type.
- Blocks `{ stmt* tail_expr }` evaluate to their tail expression (or Unit if
  absent).

### Match

```crux
match shape {
    Shape.Circle(r) => r * r * 3,
    Shape.Rect(w, h) => w * h,
    Shape.Empty => 0,
}
```

- Scrutinee is evaluated once.
- Duplicate literal/variant arms are `E_MATCH`; duplicate bindings in one
  pattern are `E_MATCH`.
- Patterns:
  - `_` — wildcard
  - `name` — binds the whole scrutinee (catch-all)
  - integer, string, or boolean literal
  - `Enum.Variant` / `Enum.Variant(p1, p2, ...)` — variant pattern; payload
    subpatterns in 0.1 may only be `_` or a binding name
  - `Some(p)` / `None` — `Option` patterns
  - `Ok(p)` / `Err(p)` — `Result` patterns
  - Payload subpatterns for `Some`, `Ok`, and `Err` may only be `_` or a
    binding name
- A catch-all (`_` or binding) must be the last arm (`E_MATCH_ORDER`).
- Exhaustiveness:
  - Enums require every variant covered or a catch-all.
  - `Option` requires both `Some` and `None`, or a catch-all.
  - `Result` requires both `Ok` and `Err`, or a catch-all.
  - `Bool` requires both `true` and `false` or a catch-all.
  - `Int`/`String` matches require a catch-all.
- Missing cases report `E_MATCH_NOT_EXHAUSTIVE`.

## 7. Builtins ✅

| Call | Types | Result | Notes |
|---|---|---|---|
| `println(args...)` | any printable values | Unit | Go `fmt.Println` spacing, trailing newline |
| `print(args...)` | any printable values | Unit | no trailing newline |
| `eprintln(args...)` | any printable values | Unit | stderr, trailing newline |
| `len(x)` | `List<T>` or `String` | `Int` | byte length for `String` |
| `str(x)` | any printable value | `String` | conversion via Go `fmt.Sprint` |
| `assert(cond)` | `Bool` | Unit | panics with `file:line` on failure |
| `now_ms()` | none | `Int` | Unix milliseconds |
| `sleep(ms)` | `Int` | Unit | blocks for `ms` milliseconds |

`println`, `print`, and `eprintln` accept zero or more arguments; the other
builtins require exactly the arity shown. Builtins must be called and cannot be
used as values. Builtins are reserved names; user declarations and locals may
not reuse them. `Option`/`Result` constructors (`Some`, `None`, `Ok`, `Err`) are
also reserved names.

## 8. Diagnostic codes (current) ✅

| Code | Meaning |
|---|---|
| `E_LEX` | invalid character, malformed number/string, unterminated string/comment |
| `E_RESERVED_IDENT` | identifier starts with `__` |
| `E_SYNTAX` | parse error |
| `E_IMPORT` | missing/unreadable import, import cycle, bad/duplicate alias, alias collision, unresolved import |
| `E_NAME` | unknown name, duplicate declaration, duplicate local, unknown module/member |
| `E_TYPE` | type mismatch, bad operator/field/index/argument, bad return |
| `E_MUT` | assignment to immutable or non-local target |
| `E_CALL` | call target is not callable / wrong arity |
| `E_MATCH` | bad pattern, duplicate binding, invalid pattern shape |
| `E_MATCH_NOT_EXHAUSTIVE` | match does not cover all cases |
| `E_MATCH_ORDER` | catch-all arm is not last |
| `E_INFER` | type cannot be inferred (e.g. unannotated `[]`, `None`, or `Ok`/`Err` without an expected `Result`) |
| `E_UNSUPPORTED` | reserved for valid-looking syntax not implemented in 0.1 (not emitted yet) |

Checking fails fast: the compiler reports the first diagnostic it encounters.
`crux check --json` prints a JSON array of diagnostic objects (`code`,
`severity`, `message`, `file`, `line`, `column`, `start`, `end`, `help`) on
stdout (`[]` when clean); pretty diagnostics go to stderr.

## 9. Go lowering (implementation reference)

| Crux | Go |
|---|---|
| `Int` | `int64` |
| `Float` | `float64` |
| `Bool` | `bool` |
| `String` | `string` |
| `List<T>` | `[]T` |
| Unit-returning `fn` | `func(...) struct{}`; `main` is `func main()` |
| `struct` | Go struct with same (escaped) field names |
| `enum` | tagged Go struct (`__cx_tag` + `__cx_v{variant}_{payload}` fields); constructors are composite literals |
| `enum == enum` | `__cx_reflect.DeepEqual(a, b)` (payloads may contain lists) |
| `match` | Go `switch` on tag/value, lowering to statements + temp variable |
| `if`/`match`/block as value | statements + temp variable (preserves `return` semantics) |
| `for x in xs` | `for _, x := range xs` |
| `for i, x in xs` | `for __cx_i, x := range xs { i := int64(__cx_i); ... }` |
| `assert(cond)` | `__cx_assert(cond, "file:line")`, which panics as `file:line: assertion failed` |
| `crux test` | Go `testing` functions named `TestT<idx><sanitized name>` |
| short-circuit with complex operands | lowered to a temp: `t := left; if t { t = right }` (or `if !t`) |

Identifiers colliding with Go keywords/predeclared names are escaped with a
reserved prefix (`__cx_id_...`). User identifiers may not start with `__`, so
generated helpers/imports/temps (`__cx_...`) cannot collide.

Multi-file projects are flattened into one checked `Program` after module
loading: entry-file declarations keep their unqualified names, while
declarations from imported modules are canonicalized as `module.Name` and
lowered to Go identifiers like `__cx_mod_<module>__<Name>`. Assert locations
(`file:line`) are recorded per source file.

## 10. CLI surface ✅

```
crux check <file.cx> [--json]
crux run <file.cx> [-- args...]
crux build <file.cx> [-o <path>]
crux test <file.cx>
crux version
crux help
```

- `check` parses and typechecks; prints `ok: <file>` on success (`[]` with
  `--json`).
- `run` lowers to Go, builds a temp binary, runs it, and propagates its exit
  code. Program arguments after `--` are passed to the program.
- `build` lowers to Go and writes a native binary (default `./<stem>`); it is
  silent on success.
- `test` lowers tests to Go and runs `go test -v`.
- Diagnostics render with file:line:col and a caret snippet; `--json` prints a
  JSON array on stdout.
- Usage errors exit with status 2; compile/run/test failures exit nonzero.

Planned CLI: `new`, `fmt`, `lint`, `dev` (watch), `map`, `show`, `guide`, `pkg`,
`lsp`, `eval`, `bench`.
