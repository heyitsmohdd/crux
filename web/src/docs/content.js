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
      { slug: 'types',     label: 'Types' },
      { slug: 'functions', label: 'Functions & Control Flow' },
      { slug: 'data',      label: 'Structs, Enums & Match' },
      { slug: 'tests',     label: 'Tests' },
    ],
  },
  {
    group: 'Reference',
    items: [
      { slug: 'cli',      label: 'CLI' },
      { slug: 'examples', label: 'Examples' },
      { slug: 'roadmap',  label: 'Status & Roadmap' },
    ],
  },
]

export const DOC_PAGES = {
  intro: {
    title: 'Intro',
    subtitle: 'What Crux is and where it is going.',
    anchors: ['Overview', 'Design', 'Status'],
    body: [
      { type: 'h2', text: 'Overview', anchor: 'Overview' },
      {
        type: 'p',
        text: 'Crux is a fast, batteries-included programming language with a Go-simple feel. Source files use the .cx extension, and the compiler lowers Crux to Go so programs get memory safety, garbage collection, cross-compilation, and native binaries from the Go toolchain.',
      },
      {
        type: 'p',
        text: 'Crux keeps the surface small while adding the features Go developers miss most: enum sum types with payloads, exhaustive match, immutable-by-default locals, and expression-oriented control flow.',
      },
      { type: 'h2', text: 'Design', anchor: 'Design' },
      {
        type: 'p',
        text: 'Crux is not a framework or an agent SDK. Agent-specific features such as Belief<T>, budgets, replay, and authority keywords are deliberately not part of the language. The goal is a general-purpose language for CLIs, services, and tools that is easy to learn and quick to ship.',
      },
      { type: 'h2', text: 'Status', anchor: 'Status' },
      {
        type: 'p',
        text: 'This is an early 0.1 vertical slice: single-file programs, core types, structs, enums, match, lists, loops, functions, inline tests, and a check/run/build/test CLI. Imports, Option/Result, maps, closures, a formatter, an LSP, and standard libraries for HTTP/JSON/SQLite are planned. See the Status & Roadmap page for the honest current boundary.',
      },
    ],
  },

  install: {
    title: 'Install',
    subtitle: 'Build the compiler from source.',
    anchors: ['Requirements', 'From source', 'Verify'],
    body: [
      { type: 'h2', text: 'Requirements', anchor: 'Requirements' },
      {
        type: 'p',
        text: 'You need a Rust toolchain to build the compiler, and Go 1.22 or newer on your PATH to run, build, or test Crux programs. The compiler crate has no external Rust dependencies.',
      },
      { type: 'h2', text: 'From source', anchor: 'From source' },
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
        text: 'Add compiler/target/release to your PATH, or prefix commands below with ./target/release/ from the compiler/ directory. Crux is not yet published on crates.io and has no prebuilt installers.',
      },
      { type: 'h2', text: 'Verify', anchor: 'Verify' },
      {
        type: 'code',
        lang: 'bash',
        text: './target/release/crux version\n# crux 0.1.0',
      },
    ],
  },

  quickstart: {
    title: 'Quick Start',
    subtitle: 'Write, check, and run a Crux program.',
    anchors: ['Write a program', 'Run it', 'Run tests'],
    body: [
      { type: 'h2', text: 'Write a program', anchor: 'Write a program' },
      { type: 'p', text: 'Create a file called hello.cx:' },
      {
        type: 'code',
        lang: 'crux',
        text: `fn add(a: Int, b: Int) -> Int {
    a + b
}

fn main() {
    let name = "crux";
    println("hello,", name + "!");
    println("2 + 3 =", add(2, 3));
}`,
      },
      { type: 'h2', text: 'Run it', anchor: 'Run it' },
      {
        type: 'code',
        lang: 'bash',
        text: `crux check hello.cx
# ok: hello.cx

crux run hello.cx
# hello, crux!
# 2 + 3 = 5

crux build hello.cx -o ./hello
./hello`,
      },
      { type: 'p', text: 'check only parses and typechecks. run compiles to a temporary Go binary and executes it. build writes a native binary (default ./<stem>).' },
      { type: 'h2', text: 'Run tests', anchor: 'Run tests' },
      {
        type: 'code',
        lang: 'crux',
        text: `test "addition" {
    assert(1 + 1 == 2);
}`,
      },
      {
        type: 'code',
        lang: 'bash',
        text: 'crux test hello.cx',
      },
    ],
  },

  types: {
    title: 'Types',
    subtitle: 'The current 0.1 type surface.',
    anchors: ['Primitive types', 'Lists', 'Structs and enums', 'No implicit conversion'],
    body: [
      { type: 'h2', text: 'Primitive types', anchor: 'Primitive types' },
      {
        type: 'code',
        lang: 'text',
        text: `Int     signed 64-bit integer (int64 in Go)
Float   64-bit float (float64 in Go)
Bool    true / false
String  UTF-8 text
Unit    result of statements and functions with no return type (not writable)`,
      },
      { type: 'p', text: 'Functions with no return arrow return Unit. Unit is internal and cannot be written in type positions.' },
      { type: 'h2', text: 'Lists', anchor: 'Lists' },
      {
        type: 'code',
        lang: 'crux',
        text: `let nums = [1, 2, 3];
let empty: List<Int> = [];
println(len(nums), nums[0]);`,
      },
      {
        type: 'p',
        text: 'List literals infer List<T> from their elements. An empty list needs an expected type, for example from a let annotation, branch, argument, or return type. Indexing requires an Int index. Lists have a fixed set of operations in 0.1: literals, indexing, len, and for loops.',
      },
      { type: 'h2', text: 'Structs and enums', anchor: 'Structs and enums' },
      {
        type: 'p',
        text: 'Structs group named fields; fields are read-only in 0.1. Enums are tagged unions with unit or payload variants and are compared structurally with ==/!=.',
      },
      { type: 'h2', text: 'No implicit conversion', anchor: 'No implicit conversion' },
      {
        type: 'p',
        text: 'Int and Float do not mix. Write 1.0 for a Float. Arithmetic requires matching types, and % requires Int. Ordering works on Int, Float, and String. Equality works on Int, Float, Bool, String, and enums.',
      },
    ],
  },

  functions: {
    title: 'Functions & Control Flow',
    subtitle: 'Bindings, loops, expressions, and returns.',
    anchors: ['Functions', 'Bindings', 'Control flow', 'Expressions', 'Rules'],
    body: [
      { type: 'h2', text: 'Functions', anchor: 'Functions' },
      {
        type: 'code',
        lang: 'crux',
        text: `fn add(a: Int, b: Int) -> Int {
    return a + b;
}

fn double(n: Int) -> Int {
    n * 2   // tail expression
}

fn greet(name: String) {
    println("hello", name);
}`,
      },
      {
        type: 'p',
        text: 'Parameters are immutable and must be annotated. Omit the return arrow for a Unit function. A function body is a block; its trailing expression (without a semicolon) is the returned value. A non-Unit function must either have a tail expression or diverge on every path. main takes no parameters and returns Unit.',
      },
      { type: 'h2', text: 'Bindings', anchor: 'Bindings' },
      {
        type: 'code',
        lang: 'crux',
        text: `let x = 10;          // immutable
let mut count = 0;   // mutable
count = count + 1;`,
      },
      {
        type: 'p',
        text: 'Only locals declared with let mut can be assigned. Local names may not shadow parameters, other locals, loop variables, pattern bindings, builtins, or top-level declarations. Identifiers starting with __ are reserved.',
      },
      { type: 'h2', text: 'Control flow', anchor: 'Control flow' },
      {
        type: 'code',
        lang: 'crux',
        text: `if x > 0 {
    println("positive");
} else if x == 0 {
    println("zero");
} else {
    println("negative");
}

while x > 0 {
    x = x - 1;
}

for item in items {
    println(item);
}

for i, item in items {
    println(i, item);   // i is Int
}`,
      },
      { type: 'h2', text: 'Expressions', anchor: 'Expressions' },
      {
        type: 'code',
        lang: 'crux',
        text: `let label = if n == 0 { "zero" } else { "other" };
let size = match n {
    0 => 10,
    1 => 20,
    other => other * 10,
};
let block_value = {
    let base = 4;
    base * 3
};`,
      },
      { type: 'h2', text: 'Rules', anchor: 'Rules' },
      {
        type: 'p',
        text: '&& and || require Bool and short-circuit. + concatenates String as well as adding numbers. if used as an expression needs an else branch. Blocks evaluate to their tail expression or Unit when absent. Assignment is an expression of type Unit. Struct fields cannot be assigned.',
      },
    ],
  },

  data: {
    title: 'Structs, Enums & Match',
    subtitle: 'Product types, sum types, and exhaustive matching.',
    anchors: ['Structs', 'Enums', 'Match', 'Exhaustiveness'],
    body: [
      { type: 'h2', text: 'Structs', anchor: 'Structs' },
      {
        type: 'code',
        lang: 'crux',
        text: `struct Point {
    x: Int,
    y: Int,
}

fn main() {
    let p = Point { x: 2, y: 3 };
    println(p.x + p.y);
}`,
      },
      {
        type: 'p',
        text: 'Struct construction requires every field exactly once; unknown, missing, or duplicate fields are type errors. Fields are accessed with a dot and are immutable in 0.1. By-value recursive types are rejected; recursion through List<T> is allowed.',
      },
      { type: 'h2', text: 'Enums', anchor: 'Enums' },
      {
        type: 'code',
        lang: 'crux',
        text: `enum Shape {
    Circle(Int),
    Rect(Int, Int),
    Empty,
}

let a = Shape.Circle(2);
let b = Shape.Rect(4, 5);
let c = Shape.Empty;`,
      },
      {
        type: 'p',
        text: 'Variants are unit (no payload) or tuple variants with typed payloads. enum values support == and !=, comparing variant tags and payloads deeply (including List payloads). Struct and list equality are not supported.',
      },
      { type: 'h2', text: 'Match', anchor: 'Match' },
      {
        type: 'code',
        lang: 'crux',
        text: `fn area(shape: Shape) -> Int {
    match shape {
        Shape.Circle(r) => 3 * r * r,
        Shape.Rect(w, h) => w * h,
        Shape.Empty => 0,
    }
}`,
      },
      {
        type: 'p',
        text: 'Patterns support wildcard _, a binding name (catch-all), integer/string/bool literals, and Enum.Variant / Enum.Variant(p1, p2, ...). Variant payload patterns may only be _ or a binding name. The scrutinee is evaluated once. A catch-all must be the last arm, and duplicate arms or bindings are rejected.',
      },
      { type: 'h2', text: 'Exhaustiveness', anchor: 'Exhaustiveness' },
      {
        type: 'p',
        text: 'Enum matches must cover every variant (or end with a catch-all). Bool matches must cover true and false (or a catch-all). Int and String matches require a catch-all. Missing cases report E_MATCH_NOT_EXHAUSTIVE; an early catch-all reports E_MATCH_ORDER.',
      },
    ],
  },

  tests: {
    title: 'Tests',
    subtitle: 'Inline test blocks compiled to Go tests.',
    anchors: ['Syntax', 'Running tests', 'Assertions'],
    body: [
      { type: 'h2', text: 'Syntax', anchor: 'Syntax' },
      {
        type: 'code',
        lang: 'crux',
        text: `fn double(n: Int) -> Int {
    n * 2
}

test "double works" {
    assert(double(2) == 4);
    assert(double(-3) == -6);
}`,
      },
      {
        type: 'p',
        text: 'Test bodies have type Unit and can call any top-level function. Test names must be unique. A file with tests does not need a main function for crux test; run and build still require main.',
      },
      { type: 'h2', text: 'Running tests', anchor: 'Running tests' },
      {
        type: 'code',
        lang: 'bash',
        text: `crux test file.cx
# go test -v runs generated TestT* functions`,
      },
      { type: 'h2', text: 'Assertions', anchor: 'Assertions' },
      {
        type: 'p',
        text: 'assert(cond) panics with file:line coordinates when cond is false, so a failed test points at the failing source line. assert requires a Bool and is also usable in normal programs.',
      },
    ],
  },

  cli: {
    title: 'Commands',
    subtitle: 'The crux CLI reference.',
    anchors: ['Commands', 'Diagnostics', 'Program arguments'],
    body: [
      { type: 'h2', text: 'Commands', anchor: 'Commands' },
      {
        type: 'code',
        lang: 'text',
        text: `crux check <file.cx> [--json]     Parse and typecheck
crux run <file.cx> [-- args...]   Compile and run a program
crux build <file.cx> [-o <path>]  Build a native binary (default ./<stem>)
crux test <file.cx>               Run inline test blocks
crux version                      Print version
crux help                         Show help`,
      },
      { type: 'p', text: 'check prints ok: <file> or [] with --json on success. build is silent on success and writes ./<stem> unless -o is given. Usage errors exit with status 2; compile, run, and test failures exit nonzero.' },
      { type: 'h2', text: 'Diagnostics', anchor: 'Diagnostics' },
      {
        type: 'p',
        text: 'Most errors render as error[CODE]: message with file:line:col, the source line, a caret span, and an optional help line. Diagnostic codes include E_LEX, E_RESERVED_IDENT, E_SYNTAX, E_NAME, E_TYPE, E_MUT, E_CALL, E_MATCH, E_MATCH_NOT_EXHAUSTIVE, E_MATCH_ORDER, and E_INFER. check --json prints a JSON array on stdout; pretty diagnostics go to stderr.',
      },
      { type: 'h2', text: 'Program arguments', anchor: 'Program arguments' },
      {
        type: 'code',
        lang: 'bash',
        text: 'crux run app.cx -- one two',
      },
      {
        type: 'p',
        text: 'Arguments after -- are passed to the built program. Crux 0.1 has no builtin for reading process arguments yet.',
      },
    ],
  },

  examples: {
    title: 'Examples',
    subtitle: 'Small .cx programs to copy from.',
    anchors: ['Enums and match', 'Structs', 'Lists', 'Tests'],
    body: [
      { type: 'h2', text: 'Enums and match', anchor: 'Enums and match' },
      {
        type: 'code',
        lang: 'crux',
        text: `enum Shape {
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
}`,
      },
      { type: 'h2', text: 'Structs', anchor: 'Structs' },
      {
        type: 'code',
        lang: 'crux',
        text: `struct Point {
    x: Int,
    y: Int,
}

fn manhattan(a: Point, b: Point) -> Int {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let ax = if dx < 0 { -dx } else { dx };
    let ay = if dy < 0 { -dy } else { dy };
    ax + ay
}

fn main() {
    let a = Point { x: 1, y: 4 };
    let b = Point { x: 5, y: 1 };
    println(manhattan(a, b));
}`,
      },
      { type: 'h2', text: 'Lists', anchor: 'Lists' },
      {
        type: 'code',
        lang: 'crux',
        text: `fn sum(xs: List<Int>) -> Int {
    let mut total = 0;
    for x in xs {
        total = total + x;
    }
    total
}

fn main() {
    let nums = [10, 20, 30, 40];
    println("sum", sum(nums), "len", len(nums));
    for i, x in nums {
        println(i, x);
    }
}`,
      },
      { type: 'h2', text: 'Tests', anchor: 'Tests' },
      {
        type: 'code',
        lang: 'crux',
        text: `fn is_even(n: Int) -> Bool {
    n % 2 == 0
}

test "parity" {
    assert(is_even(4));
    assert(!is_even(5));
}`,
      },
    ],
  },

  roadmap: {
    title: 'Status & Roadmap',
    subtitle: 'What works today and what is planned next.',
    anchors: ['Implemented', 'Planned next', 'Not in 0.1'],
    body: [
      { type: 'h2', text: 'Implemented', anchor: 'Implemented' },
      {
        type: 'p',
        text: 'Single-file Crux programs with functions, structs, enums, exhaustive match, lists, let/let mut, assignment to mutable locals, if/else, while, for loops, return, blocks, and expression-oriented control flow. Builtins: println, print, eprintln, len, str, assert, now_ms, sleep. Inline tests, coded diagnostics, JSON diagnostics, and check/run/build/test.',
      },
      { type: 'h2', text: 'Planned next', anchor: 'Planned next' },
      {
        type: 'p',
        text: 'Option<T> and Result<T, E> with ?, imports and multi-file projects, maps, string interpolation, methods and closures, a formatter, linting, crux new, watch mode, HTTP/JSON/SQLite batteries, Go package imports, an LSP, a package registry, concurrency primitives, and a browser playground.',
      },
      { type: 'h2', text: 'Not in 0.1', anchor: 'Not in 0.1' },
      {
        type: 'p',
        text: 'No agent-specific features (Belief<T>, budgets, journaled replay, eval harnesses, authority keywords). No borrow checker or manual memory management. No native machine-code backend yet; the compiler currently lowers to Go. No published packages, installers, or package registry yet.',
      },
    ],
  },
}
