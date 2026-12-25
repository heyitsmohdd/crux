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
      { slug: 'options',   label: 'Option, Result & ?' },
      { slug: 'modules',   label: 'Modules & Imports' },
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
        text: 'This is an early 0.1 vertical slice: core types, structs, enums, Option/Result with ?, match, lists, loops, functions, inline tests, multi-file imports/modules, and a check/run/build/test CLI. Maps, closures, a formatter, an LSP, and standard libraries for HTTP/JSON/SQLite are planned. See the Status & Roadmap page for the honest current boundary.',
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
    anchors: ['Primitive types', 'Lists', 'Option and Result', 'Structs and enums', 'No implicit conversion'],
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
      { type: 'h2', text: 'Option and Result', anchor: 'Option and Result' },
      {
        type: 'code',
        lang: 'crux',
        text: `let maybe: Option<Int> = Some(42);
let missing: Option<Int> = None;
let ok: Result<Int, String> = Ok(7);
let err: Result<Int, String> = Err("boom");`,
      },
      {
        type: 'p',
        text: 'Option<T> is Some(value) or None. Result<T, E> is Ok(value) or Err(error). Some infers its type from the value; None needs an expected Option<T>, and Ok/Err need an expected Result<T, E> when the other type argument is not known. Option and Result support == and != with deep payload comparison. See Option, Result & ? for matching and propagation.',
      },
      { type: 'h2', text: 'Structs and enums', anchor: 'Structs and enums' },
      {
        type: 'p',
        text: 'Structs group named fields; fields are read-only in 0.1. Enums are tagged unions with unit or payload variants and are compared structurally with ==/!=.',
      },
      { type: 'h2', text: 'No implicit conversion', anchor: 'No implicit conversion' },
      {
        type: 'p',
        text: 'Int and Float do not mix. Write 1.0 for a Float. Arithmetic requires matching types, and % requires Int. Ordering works on Int, Float, and String. Equality works on Int, Float, Bool, String, enums, Option, and Result.',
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
        text: 'Patterns support wildcard _, a binding name (catch-all), integer/string/bool literals, Enum.Variant / Enum.Variant(p1, p2, ...), and Option/Result patterns Some(p), None, Ok(p), and Err(p). Payload patterns may only be _ or a binding name. The scrutinee is evaluated once. A catch-all must be the last arm, and duplicate arms or bindings are rejected.',
      },
      { type: 'h2', text: 'Exhaustiveness', anchor: 'Exhaustiveness' },
      {
        type: 'p',
        text: 'Enum matches must cover every variant (or end with a catch-all). Option matches must cover Some and None; Result matches must cover Ok and Err. Bool matches must cover true and false (or a catch-all). Int and String matches require a catch-all. Missing cases report E_MATCH_NOT_EXHAUSTIVE; an early catch-all reports E_MATCH_ORDER.',
      },
    ],
  },

  options: {
    title: 'Option, Result & ?',
    subtitle: 'Null-safe optionals, typed errors, and early propagation.',
    anchors: ['Option', 'Result', 'Propagation with ?', 'Matching', 'Rules'],
    body: [
      { type: 'h2', text: 'Option', anchor: 'Option' },
      {
        type: 'code',
        lang: 'crux',
        text: `fn find(xs: List<Int>, target: Int) -> Option<Int> {
    for i, x in xs {
        if x == target {
            return Some(i);
        }
    }
    None
}`,
      },
      {
        type: 'p',
        text: 'Option<T> is either Some(value) or None. Some infers Option<T> from its argument. None needs an expected Option<T> from a let annotation, parameter, return type, or match arm; otherwise the checker reports E_INFER.',
      },
      { type: 'h2', text: 'Result', anchor: 'Result' },
      {
        type: 'code',
        lang: 'crux',
        text: `fn checked_div(a: Int, b: Int) -> Result<Int, String> {
    if b == 0 {
        Err("division by zero")
    } else {
        Ok(a / b)
    }
}`,
      },
      {
        type: 'p',
        text: 'Result<T, E> is either Ok(value) or Err(error). Ok and Err need an expected Result<T, E> so the other type argument is known; otherwise they report E_INFER. Some, None, Ok, and Err are reserved constructor names.',
      },
      { type: 'h2', text: 'Propagation with ?', anchor: 'Propagation with ?' },
      {
        type: 'code',
        lang: 'crux',
        text: `fn first_plus_one(xs: List<Int>) -> Option<Int> {
    let index = find(xs, 20)?;
    Some(index + 1)
}

fn div_chain(a: Int, b: Int) -> Result<Int, String> {
    let quotient = checked_div(a, b)?;
    let halved = checked_div(quotient, 2)?;
    Ok(halved + 100)
}`,
      },
      {
        type: 'p',
        text: 'On Option<T>, ? evaluates to T for Some and early-returns None for None; the enclosing function must return Option<...>. On Result<T, E>, ? evaluates to T for Ok and early-returns Err(e) for Err(e); the enclosing function must return Result<..., E> with the same error type E. Using ? on another type or in a function with an incompatible return type is E_TYPE. main and tests return Unit, so ? cannot be used there directly.',
      },
      { type: 'h2', text: 'Matching', anchor: 'Matching' },
      {
        type: 'code',
        lang: 'crux',
        text: `match find(xs, 20) {
    Some(i) => println("found at", i),
    None => println("not found"),
}

match checked_div(9, 3) {
    Ok(v) => println("ok", v),
    Err(e) => println("err", e),
}`,
      },
      {
        type: 'p',
        text: 'Option matches must cover Some and None; Result matches must cover Ok and Err (or end with a catch-all). Payload patterns may only be _ or a binding name. Duplicate arms are E_MATCH and missing cases are E_MATCH_NOT_EXHAUSTIVE.',
      },
      { type: 'h2', text: 'Rules', anchor: 'Rules' },
      {
        type: 'p',
        text: 'Option and Result support == and != when both sides have the same type, comparing payloads deeply. Ordering and arithmetic are not supported. println, print, eprintln, and str render them as Some(x), None, Ok(x), and Err(e). Recursive value types through Option or Result are rejected like other by-value recursion; use List<...> to break a cycle.',
      },
    ],
  },

  modules: {
    title: 'Modules & Imports',
    subtitle: 'Split programs across files with file-relative imports.',
    anchors: ['Importing files', 'Using imported declarations', 'Rules and errors', 'Tests in modules'],
    body: [
      { type: 'h2', text: 'Importing files', anchor: 'Importing files' },
      {
        type: 'p',
        text: 'An entry file can import sibling or nested .cx files with import "path" or import alias "path". Paths resolve relative to the directory of the importing file, and the .cx extension is optional. The default alias is the target file stem, sanitized to an identifier (math.cx becomes math).',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `// math.cx
struct Point {
    x: Int,
    y: Int,
}

fn add(a: Int, b: Int) -> Int {
    a + b
}`,
      },
      {
        type: 'code',
        lang: 'crux',
        text: `// main.cx
import "math"
import m "util/math.cx"   // explicit alias, subdirectory path

fn main() {
    let p = math.Point { x: 2, y: 3 };
    println(m.add(p.x, p.y));
}`,
      },
      { type: 'h2', text: 'Using imported declarations', anchor: 'Using imported declarations' },
      {
        type: 'p',
        text: 'Every top-level fn, struct, and enum in an imported module is exported. Access declarations through the alias: math.add(2, 3), math.Point { x: 1, y: 2 }, math.Shape.Circle(2). Types and patterns can be qualified too: fn area(s: math.Shape) -> Int, and math.Shape.Circle(r) => ... inside match. There is no pub syntax yet.',
      },
      { type: 'h2', text: 'Rules and errors', anchor: 'Rules and errors' },
      {
        type: 'p',
        text: 'Imports are private to the file that declares them: an imported file can load its own imports, but the importer cannot reach them through the imported alias. An imported module also cannot see declarations from the importer; every name it uses must be its own, a direct import, or a local. Missing or unreadable files, import cycles, invalid or duplicate aliases, and alias collisions with top-level declarations report E_IMPORT with the importing file location. Unknown modules, members, and names report E_NAME; using a function as a type reports E_TYPE. Locals may not shadow import aliases. Loading is deduplicated by canonical path, and modules with the same file stem in different directories get distinct internal prefixes.',
      },
      { type: 'h2', text: 'Tests in modules', anchor: 'Tests in modules' },
      {
        type: 'p',
        text: 'crux test loads the full import graph and runs tests from imported modules as well as the entry file; imported test names are prefixed with their module name. Diagnostics, JSON output, and assert failures report the correct file and line for imported files.',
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
        text: 'Most errors render as error[CODE]: message with file:line:col, the source line, a caret span, and an optional help line. Diagnostic codes include E_LEX, E_RESERVED_IDENT, E_SYNTAX, E_IMPORT, E_NAME, E_TYPE, E_MUT, E_CALL, E_MATCH, E_MATCH_NOT_EXHAUSTIVE, E_MATCH_ORDER, and E_INFER. Multi-file diagnostics point at the correct file and line. check --json prints a JSON array on stdout; pretty diagnostics go to stderr.',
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
    anchors: ['Enums and match', 'Structs', 'Lists', 'Option, Result, and ?', 'Modules', 'Tests'],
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
      { type: 'h2', text: 'Option, Result, and ?', anchor: 'Option, Result, and ?' },
      {
        type: 'code',
        lang: 'crux',
        text: `fn checked_div(a: Int, b: Int) -> Result<Int, String> {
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
}`,
      },
      { type: 'h2', text: 'Modules', anchor: 'Modules' },
      {
        type: 'p',
        text: 'A module file, math.cx:',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `struct Point {
    x: Int,
    y: Int,
}

enum Shape {
    Circle(Int),
    Rect(Int, Int),
    Empty,
}

fn add(a: Int, b: Int) -> Int {
    a + b
}`,
      },
      {
        type: 'p',
        text: 'main.cx imports it relative to its own directory:',
      },
      {
        type: 'code',
        lang: 'crux',
        text: `import "math"

fn main() {
    let p = math.Point { x: 2, y: 3 };
    let shape = math.Shape.Rect(4, 5);
    println("point", math.add(p.x, p.y));
    match shape {
        math.Shape.Circle(r) => println("circle", r),
        math.Shape.Rect(w, h) => println("rect", w, h),
        math.Shape.Empty => println("empty"),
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
        text: 'Crux programs with functions, structs, enums, Option<T>, Result<T, E>, ? propagation, exhaustive match, lists, let/let mut, assignment to mutable locals, if/else, while, for loops, return, blocks, and expression-oriented control flow. Multi-file projects with file-relative imports, optional aliases, qualified access, cycle detection, and per-file diagnostics. Builtins: println, print, eprintln, len, str, assert, now_ms, sleep. Inline tests, coded diagnostics, JSON diagnostics, and check/run/build/test.',
      },
      { type: 'h2', text: 'Planned next', anchor: 'Planned next' },
      {
        type: 'p',
        text: 'Maps, string interpolation, methods and closures, user-defined generics, a formatter, linting, crux new, watch mode, HTTP/JSON/SQLite batteries, Go package imports, an LSP, a package registry, concurrency primitives, and a browser playground.',
      },
      { type: 'h2', text: 'Not in 0.1', anchor: 'Not in 0.1' },
      {
        type: 'p',
        text: 'No agent-specific features (Belief<T>, budgets, journaled replay, eval harnesses, authority keywords). No borrow checker or manual memory management. No native machine-code backend yet; the compiler currently lowers to Go. No published packages, installers, or package registry yet.',
      },
    ],
  },
}
