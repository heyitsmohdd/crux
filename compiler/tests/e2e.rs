use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

const CRUX: &str = env!("CARGO_BIN_EXE_crux");

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(tag: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "crux-e2e-{}-{}-{}-{}",
            tag,
            std::process::id(),
            nanos,
            n
        ));
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }

    fn file(&self, name: &str, content: &str) -> PathBuf {
        let p = self.path.join(name);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&p, content).unwrap();
        p
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn crux(args: &[&str]) -> Output {
    Command::new(CRUX)
        .args(args)
        .output()
        .expect("failed to run crux binary")
}

fn crux_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(CRUX)
        .args(args)
        .current_dir(dir)
        .output()
        .expect("failed to run crux binary")
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn assert_ok(o: &Output, what: &str) {
    assert!(
        o.status.success(),
        "{} failed (status {:?})\nstdout:\n{}\nstderr:\n{}",
        what,
        o.status.code(),
        stdout(o),
        stderr(o)
    );
}

#[test]
fn check_ok_and_json_empty_array() {
    let dir = TempDir::new("check-ok");
    let file = dir.file(
        "ok.cx",
        "fn add(a: Int, b: Int) -> Int { a + b }\nfn main() { println(add(1, 2)); }\n",
    );
    let f = file.to_str().unwrap();

    let o = crux(&["check", f]);
    assert_ok(&o, "check ok");
    assert!(stdout(&o).starts_with("ok: "), "stdout: {}", stdout(&o));
    assert!(stderr(&o).is_empty());

    let o = crux(&["check", f, "--json"]);
    assert_ok(&o, "check --json ok");
    assert_eq!(stdout(&o).trim(), "[]");
    assert!(stderr(&o).is_empty());
}

#[test]
fn check_error_pretty_and_json() {
    let dir = TempDir::new("check-err");
    let file = dir.file("bad.cx", "fn main() {\n    let x: Int = \"hi\";\n}\n");
    let f = file.to_str().unwrap();

    let o = crux(&["check", f]);
    assert_eq!(o.status.code(), Some(1));
    let err = stderr(&o);
    assert!(err.contains("error[E_TYPE]"), "stderr: {}", err);
    assert!(err.contains("--> "), "stderr: {}", err);
    assert!(err.contains("bad.cx:3:1") || err.contains("bad.cx:2:18"), "stderr: {}", err);
    assert!(err.contains("let x: Int = \"hi\";"), "stderr: {}", err);
    assert!(stdout(&o).is_empty());

    let o = crux(&["check", f, "--json"]);
    assert_eq!(o.status.code(), Some(1));
    let out = stdout(&o);
    assert!(out.trim_start().starts_with('['), "stdout: {}", out);
    assert!(out.contains("\"code\":\"E_TYPE\""), "stdout: {}", out);
    assert!(out.contains("\"line\":2"), "stdout: {}", out);
    assert!(out.contains("\"column\":18"), "stdout: {}", out);
    assert!(out.contains("bad.cx"), "stdout: {}", out);
    assert!(stderr(&o).is_empty());
}

#[test]
fn run_program_covers_core_language() {
    let dir = TempDir::new("run");
    let src = r#"
struct Point { x: Int, y: Int }

enum Shape {
    Circle(Int),
    Rect(Int, Int),
    Empty,
}

fn area(s: Shape) -> Int {
    match s {
        Shape.Circle(r) => 3 * r * r,
        Shape.Rect(w, h) => w * h,
        Shape.Empty => 0,
    }
}

fn checkout(flag: Bool) -> Int {
    if flag { return 10; } else { 20 }
}

fn label(n: Int) -> String {
    match n {
        0 => "zero",
        1 => "one",
        other => "many:" + str(other),
    }
}

fn main() {
    let p = Point { x: 2, y: 3 };
    println("point", p.x + p.y);

    let nums = [1, 2, 3, 4];
    let mut total = 0;
    for i, n in nums {
        total = total + i + n;
    }
    println("total", total);

    let mut i = 0;
    let mut seen = "";
    while i < 3 {
        seen = seen + str(i);
        i = i + 1;
    }
    println("seen", seen);

    println("areas", area(Shape.Circle(2)), area(Shape.Rect(4, 5)), area(Shape.Empty));
    println("labels", label(0), label(1), label(7));
    println("checkout", checkout(true), checkout(false));

    let empty: List<Int> = [];
    println("empty", len(empty));

    let flag = false;
    let short = flag && ({ println("BAD-AND"); true });
    let or_short = true || ({ println("BAD-OR"); false });
    println("short", short, or_short);

    let mut s = "";
    match Shape.Rect(2, 3) {
        Shape.Circle(r) => s = "circle",
        Shape.Rect(w, h) => s = if w * h == 6 { "six" } else { "rect" },
        Shape.Empty => s = "empty",
    }
    println("rect", s);
}
"#;
    let file = dir.file("prog.cx", src);
    let o = crux(&["run", file.to_str().unwrap()]);
    assert_ok(&o, "crux run");
    let out = stdout(&o);
    let expected = "\
point 5
total 16
seen 012
areas 12 20 0
labels zero one many:7
checkout 10 20
empty 0
short false true
rect six
";
    assert_eq!(out, expected, "stderr: {}", stderr(&o));
    assert!(stderr(&o).is_empty(), "stderr: {}", stderr(&o));
}

#[test]
fn run_failed_assert_reports_location_and_nonzero() {
    let dir = TempDir::new("assert");
    let file = dir.file(
        "fail.cx",
        "fn main() {\n    println(\"before\");\n    assert(1 == 2);\n}\n",
    );
    let o = crux(&["run", file.to_str().unwrap()]);
    assert!(!o.status.success());
    assert_eq!(stdout(&o), "before\n");
    let err = stderr(&o);
    assert!(err.contains("fail.cx:3"), "stderr: {}", err);
    assert!(err.contains("assertion failed"), "stderr: {}", err);
}

#[test]
fn build_default_path_and_custom_output() {
    let dir = TempDir::new("build");
    let file = dir.file(
        "hello.cx",
        "fn main() { println(\"built\", 1 + 2); }\n",
    );
    let f = file.to_str().unwrap();

    let o = crux_in(&dir.path, &["build", f]);
    assert_ok(&o, "build default");
    assert!(stdout(&o).is_empty(), "build should be quiet: {}", stdout(&o));
    let default_bin = dir.path.join("hello");
    assert!(default_bin.exists(), "default binary not created");

    let out = Command::new(&default_bin).output().unwrap();
    assert_ok(&out, "default binary run");
    assert_eq!(stdout(&out), "built 3\n");

    let custom = dir.path.join("app-custom");
    let o = crux_in(&dir.path, &["build", f, "-o", custom.to_str().unwrap()]);
    assert_ok(&o, "build -o");
    let out = Command::new(&custom).output().unwrap();
    assert_ok(&out, "custom binary run");
    assert_eq!(stdout(&out), "built 3\n");
}

#[test]
fn test_command_pass_fail_and_missing() {
    let dir = TempDir::new("tests");
    let passing = dir.file(
        "passing.cx",
        "fn double(n: Int) -> Int { n * 2 }\n\
         test \"double works\" { assert(double(4) == 8); }\n\
         test \"double zero\" { assert(double(0) == 0); }\n",
    );
    let o = crux(&["test", passing.to_str().unwrap()]);
    assert_ok(&o, "crux test passing");
    let out = stdout(&o);
    assert!(out.contains("TestT0doubleworks"), "stdout: {}", out);
    assert!(out.contains("TestT1doublezero"), "stdout: {}", out);
    assert!(out.contains("PASS"), "stdout: {}", out);

    let failing = dir.file(
        "failing.cx",
        "test \"bad math\" { assert(1 == 2); }\n",
    );
    let o = crux(&["test", failing.to_str().unwrap()]);
    assert!(!o.status.success());
    let combined = format!("{}{}", stdout(&o), stderr(&o));
    assert!(combined.contains("FAIL"), "output: {}", combined);
    assert!(
        combined.contains("failing.cx:1"),
        "output: {}",
        combined
    );

    let no_tests = dir.file("none.cx", "fn main() {}\n");
    let o = crux(&["test", no_tests.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("E_NAME"), "stderr: {}", stderr(&o));
    assert!(stderr(&o).contains("no tests"), "stderr: {}", stderr(&o));
}

#[test]
fn run_without_main_is_rejected() {
    let dir = TempDir::new("nomain");
    let file = dir.file("lib.cx", "fn helper() -> Int { 1 }\n");
    let o = crux(&["run", file.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    let err = stderr(&o);
    assert!(err.contains("E_NAME"), "stderr: {}", err);
    assert!(err.contains("main"), "stderr: {}", err);
}

#[test]
fn multi_file_imports_run_build_and_test() {
    let dir = TempDir::new("modules");
    dir.file(
        "util/math.cx",
        r#"
struct Point { x: Int, y: Int }
enum Shape { Circle(Int), Rect(Int, Int), Empty }
fn add(a: Int, b: Int) -> Int { a + b }
fn area(shape: Shape) -> Int {
    match shape {
        Shape.Circle(r) => 3 * r * r,
        Shape.Rect(w, h) => w * h,
        Shape.Empty => 0,
    }
}
fn checked_div(a: Int, b: Int) -> Result<Int, String> {
    if b == 0 { Err("zero") } else { Ok(a / b) }
}
test "module add" { assert(add(2, 3) == 5); }
"#,
    );
    dir.file(
        "util/extra.cx",
        r#"
import m "../util/math"
fn sum_point(p: m.Point) -> Int { m.add(p.x, p.y) }
fn describe(shape: m.Shape) -> String {
    match shape {
        m.Shape.Circle(r) => "circle:" + str(r),
        m.Shape.Rect(w, h) => "rect:" + str(w) + "x" + str(h),
        m.Shape.Empty => "empty",
    }
}
"#,
    );
    let main = dir.file(
        "main.cx",
        r#"
import "util/math"
import extra "util/extra"

fn main() {
    let p = math.Point { x: 2, y: 3 };
    let shape = math.Shape.Rect(4, 5);
    println("point", extra.sum_point(p), math.add(10, 1));
    println("shape", math.area(shape), extra.describe(shape), extra.describe(math.Shape.Circle(2)));
    let ok: Result<Int, String> = math.checked_div(10, 2);
    let err: Result<Int, String> = math.checked_div(10, 0);
    println("result", ok, err);
}
"#,
    );
    let f = main.to_str().unwrap();

    let o = crux(&["check", f]);
    assert_ok(&o, "check modules");
    assert!(stdout(&o).starts_with("ok: "), "stdout: {}", stdout(&o));

    let o = crux(&["run", f]);
    assert_ok(&o, "run modules");
    let out = stdout(&o);
    assert!(out.contains("point 5 11"), "stdout: {}", out);
    assert!(out.contains("shape 20 rect:4x5 circle:2"), "stdout: {}", out);
    assert!(out.contains("result Ok(5) Err(zero)"), "stdout: {}", out);

    let o = crux(&["test", f]);
    assert_ok(&o, "test modules");
    assert!(stdout(&o).contains("PASS"), "stdout: {}", stdout(&o));

    let bin = dir.path.join("app");
    let o = crux(&["build", f, "-o", bin.to_str().unwrap()]);
    assert_ok(&o, "build modules");
    let out = Command::new(&bin).output().unwrap();
    assert_ok(&out, "run built module binary");
    assert!(stdout(&out).contains("point 5 11"), "stdout: {}", stdout(&out));
}

#[test]
fn import_errors_have_codes_and_locations() {
    let dir = TempDir::new("import-errors");
    dir.file("a.cx", "fn a() -> Int { 1 }\n");
    dir.file("b.cx", "import \"a\"\nfn b() -> Int { 2 }\n");
    let c = dir.file("c.cx", "import \"d\"\nfn c() -> Int { 1 }\n");
    dir.file("d.cx", "import \"c\"\nfn d() -> Int { 2 }\n");
    let o = crux(&["check", c.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    let err = stderr(&o);
    assert!(err.contains("E_IMPORT"), "stderr: {}", err);
    assert!(err.contains("cycle"), "stderr: {}", err);
    // The offending import is the one in d.cx that points back to c.cx.
    assert!(err.contains("d.cx:1"), "stderr: {}", err);

    let missing = dir.file("missing.cx", "import \"nope\"\nfn main() {}\n");
    let o = crux(&["check", missing.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    let err = stderr(&o);
    assert!(err.contains("E_IMPORT"), "stderr: {}", err);
    assert!(err.contains("nope"), "stderr: {}", err);

    let dup = dir.file(
        "dup.cx",
        "import x \"a\"\nimport x \"b\"\nfn main() {}\n",
    );
    let o = crux(&["check", dup.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("duplicate import alias"), "stderr: {}", stderr(&o));

    let bad_member = dir.file(
        "bad_member.cx",
        "import \"a\"\nfn main() { println(a.nope()); }\n",
    );
    let o = crux(&["check", bad_member.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    let err = stderr(&o);
    assert!(err.contains("E_NAME"), "stderr: {}", err);
    assert!(err.contains("no declaration `nope`"), "stderr: {}", err);

    let shadow = dir.file(
        "shadow.cx",
        "import \"a\"\nfn main() { let a = 1; println(a); }\n",
    );
    let o = crux(&["check", shadow.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("E_NAME"), "stderr: {}", stderr(&o));

    let json = dir.file(
        "json.cx",
        "import \"a\"\nfn main() { println(a.missing); }\n",
    );
    let o = crux(&["check", json.to_str().unwrap(), "--json"]);
    assert_eq!(o.status.code(), Some(1));
    let out = stdout(&o);
    assert!(out.contains("\"code\":\"E_NAME\""), "stdout: {}", out);
    assert!(out.contains("json.cx"), "stdout: {}", out);
    assert!(out.contains("\"line\":2"), "stdout: {}", out);

    // Imported modules cannot see declarations from the importer.
    dir.file("leak.cx", "fn leak() -> Int { entry_helper() }\n");
    let leak_main = dir.file(
        "leak_main.cx",
        "import \"leak\"\nfn entry_helper() -> Int { 1 }\nfn main() { println(leak.leak()); }\n",
    );
    let o = crux(&["check", leak_main.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    let err = stderr(&o);
    assert!(err.contains("E_NAME"), "stderr: {}", err);
    assert!(err.contains("leak.cx:1"), "stderr: {}", err);

    dir.file("type_leak.cx", "fn use_it(p: EntryType) -> Int { p.x }\n");
    let type_leak_main = dir.file(
        "type_leak_main.cx",
        "import \"type_leak\"\nstruct EntryType { x: Int }\nfn main() { println(type_leak.use_it(EntryType { x: 1 })); }\n",
    );
    let o = crux(&["check", type_leak_main.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    let err = stderr(&o);
    assert!(err.contains("E_NAME"), "stderr: {}", err);
    assert!(err.contains("type_leak.cx:1"), "stderr: {}", err);
}

#[test]
fn assert_failure_reports_imported_file_location() {
    let dir = TempDir::new("module-assert");
    dir.file("lib.cx", "fn boom() {\n    assert(1 == 2);\n}\n");
    let main = dir.file("main.cx", "import \"lib\"\nfn main() { lib.boom(); }\n");
    let o = crux(&["run", main.to_str().unwrap()]);
    assert!(!o.status.success());
    let err = stderr(&o);
    assert!(err.contains("lib.cx:2"), "stderr: {}", err);
    assert!(err.contains("assertion failed"), "stderr: {}", err);
}

#[test]
fn examples_check_and_run() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("examples");
    for name in ["hello.cx", "enums.cx", "structs.cx", "lists.cx", "tests.cx", "results.cx"] {
        let path = examples.join(name);
        let o = crux(&["check", path.to_str().unwrap()]);
        assert_ok(&o, &format!("check example {}", name));
    }
    let hello = examples.join("hello.cx");
    let o = crux(&["run", hello.to_str().unwrap()]);
    assert_ok(&o, "run hello example");
    assert!(stdout(&o).contains("hello, crux!"), "stdout: {}", stdout(&o));

    let tests = examples.join("tests.cx");
    let o = crux(&["test", tests.to_str().unwrap()]);
    assert_ok(&o, "test examples/tests.cx");

    let results = examples.join("results.cx");
    let o = crux(&["run", results.to_str().unwrap()]);
    assert_ok(&o, "run examples/results.cx");
    let out = stdout(&o);
    assert!(out.contains("find some:1 none"), "stdout: {}", out);
    assert!(out.contains("propagate Some(2) None"), "stdout: {}", out);
    assert!(out.contains("div ok:110 err:division by zero ok:125"), "stdout: {}", out);
    assert!(out.contains("equality true true"), "stdout: {}", out);

    let modules_main = examples.join("modules").join("main.cx");
    let o = crux(&["check", modules_main.to_str().unwrap()]);
    assert_ok(&o, "check examples/modules/main.cx");
    let o = crux(&["run", modules_main.to_str().unwrap()]);
    assert_ok(&o, "run examples/modules/main.cx");
    let out = stdout(&o);
    assert!(out.contains("point 5"), "stdout: {}", out);
    assert!(out.contains("area 20 rect:4x5 circle:2"), "stdout: {}", out);
    let o = crux(&["test", modules_main.to_str().unwrap()]);
    assert_ok(&o, "test examples/modules/main.cx");
    assert!(stdout(&o).contains("PASS"), "stdout: {}", stdout(&o));
}

#[test]
fn cli_version_help_and_usage_errors() {
    let o = crux(&["version"]);
    assert_ok(&o, "version");
    assert_eq!(stdout(&o).trim(), "crux 0.1.0");

    let o = crux(&["help"]);
    assert_ok(&o, "help");
    let out = stdout(&o);
    assert!(out.contains("crux check"), "stdout: {}", out);
    assert!(out.contains("crux test"), "stdout: {}", out);

    let o = crux(&[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).is_empty());
    assert!(stdout(&o).contains("Usage:"));

    let o = crux(&["nonsense"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("unknown command"));

    let o = crux(&["check"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("requires a source file"));
}
