mod ast;
mod checker;
mod codegen_go;
mod diag;
mod lexer;
mod modules;
mod parser;
mod types;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(test)]
use ast::Program;
use checker::Checked;
use diag::{render_json_diags, render_pretty, Diagnostic, SourceFile};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let code = run_cli(&args);
    process::exit(code);
}

fn run_cli(args: &[String]) -> i32 {
    let Some(cmd) = args.first().map(|s| s.as_str()) else {
        print_usage();
        return 2;
    };
    match cmd {
        "version" | "--version" | "-V" => {
            println!("crux {}", VERSION);
            0
        }
        "help" | "--help" | "-h" => {
            print_usage();
            0
        }
        "check" => cmd_check(&args[1..]),
        "run" => cmd_run(&args[1..]),
        "build" => cmd_build(&args[1..]),
        "test" => cmd_test(&args[1..]),
        other => {
            eprintln!("error: unknown command `{}`", other);
            eprintln!();
            print_usage();
            2
        }
    }
}

fn print_usage() {
    println!(
        "Crux {} — fast, batteries-included language compiled to Go\n\n\
Usage:\n  \
crux check <file.cx> [--json]     Parse and typecheck\n  \
crux run <file.cx> [-- args...]   Compile and run a program\n  \
crux build <file.cx> [-o <path>]  Build a native binary (default ./<stem>)\n  \
crux test <file.cx>               Run inline test blocks\n  \
crux version                      Print version\n  \
crux help                         Show this help",
        VERSION
    );
}

fn cmd_check(args: &[String]) -> i32 {
    let mut json = false;
    let mut file: Option<&str> = None;
    for a in args {
        if a == "--json" {
            json = true;
        } else if a.starts_with('-') {
            eprintln!("error: unknown option `{}`", a);
            return 2;
        } else if file.is_none() {
            file = Some(a.as_str());
        } else {
            eprintln!("error: expected exactly one source file");
            return 2;
        }
    }
    let Some(path) = file else {
        eprintln!("error: `crux check` requires a source file");
        return 2;
    };
    let source = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: cannot read `{}`: {}", path, e);
            return 1;
        }
    };
    match load_and_check(path, &source) {
        Ok(_) => {
            if json {
                println!("[]");
            } else {
                println!("ok: {}", path);
            }
            0
        }
        Err((files, d)) => {
            if json {
                println!("{}", json_diag_for_files(&files, &d));
            } else {
                report_diag_files(&files, &d);
            }
            1
        }
    }
}

#[cfg(test)]
fn check_source(source: &str) -> Result<(Program, Checked), Diagnostic> {
    let tokens = lexer::Lexer::new(source).tokenize()?;
    let program = parser::Parser::new(tokens).parse()?;
    let checked = checker::check(&program)?;
    Ok((program, checked))
}

fn load_and_check(
    path: &str,
    source: &str,
) -> Result<(modules::Project, Checked), (Vec<SourceFile>, Diagnostic)> {
    let project = modules::load_project(path, source).map_err(|e| (e.files, e.diag))?;
    let checked = checker::check(&project.program).map_err(|d| (project.files.clone(), d))?;
    Ok((project, checked))
}

fn source_for_diag<'a>(files: &'a [SourceFile], d: &Diagnostic) -> Option<&'a SourceFile> {
    files
        .get(d.span.file as usize)
        .or_else(|| files.first())
}

fn report_diag_files(files: &[SourceFile], d: &Diagnostic) {
    if let Some(f) = source_for_diag(files, d) {
        eprint!("{}", render_pretty(&f.path, &f.source, d));
    } else {
        eprint!("{}", render_pretty("<input>", "", d));
    }
}

fn json_diag_for_files(files: &[SourceFile], d: &Diagnostic) -> String {
    let diag = d.clone();
    if let Some(f) = source_for_diag(files, d) {
        render_json_diags(&f.path, &f.source, &[diag])
    } else {
        render_json_diags("<input>", "", &[diag])
    }
}

fn cmd_run(args: &[String]) -> i32 {
    let mut file: Option<String> = None;
    let mut prog_args: Vec<String> = Vec::new();
    let mut after_dd = false;
    for a in args {
        if after_dd {
            prog_args.push(a.clone());
        } else if a == "--" {
            after_dd = true;
        } else if a.starts_with('-') {
            eprintln!("error: unknown option `{}`", a);
            return 2;
        } else if file.is_none() {
            file = Some(a.clone());
        } else {
            eprintln!("error: unexpected argument `{}` (pass program arguments after `--`)", a);
            return 2;
        }
    }
    let Some(path) = file else {
        eprintln!("error: `crux run` requires a source file");
        return 2;
    };
    let source = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: cannot read `{}`: {}", path, e);
            return 1;
        }
    };
    let (project, checked) = match load_and_check(&path, &source) {
        Ok(v) => v,
        Err((files, d)) => {
            report_diag_files(&files, &d);
            return 1;
        }
    };
    let go_src = match codegen_go::generate_program_with_files(
        &project.program,
        &checked,
        &project.files,
    ) {
        Ok(s) => s,
        Err(d) => {
            report_diag_files(&project.files, &d);
            return 1;
        }
    };
    let tmp = match TempDir::new("run") {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: {}", e);
            return 1;
        }
    };
    if let Err(e) = write_temp_project(&tmp.path, &[("main.go", &go_src)]) {
        eprintln!("error: {}", e);
        return 1;
    }
    let exe_name = if cfg!(windows) { "cruxapp.exe" } else { "cruxapp" };
    let exe = tmp.path.join(exe_name);
    match run_go(&tmp.path, &["build", "-o", exe.to_str().unwrap_or("cruxapp"), "."]) {
        Ok(status) if status.success() => {}
        Ok(_) => return 1,
        Err(e) => {
            eprintln!("error: {}", e);
            return 1;
        }
    }
    let status = match Command::new(&exe).args(&prog_args).status() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: failed to execute compiled program: {}", e);
            return 1;
        }
    };
    status.code().unwrap_or(1)
}

fn cmd_build(args: &[String]) -> i32 {
    let mut file: Option<String> = None;
    let mut output: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "-o" {
            if i + 1 >= args.len() {
                eprintln!("error: `-o` requires a path");
                return 2;
            }
            if output.is_some() {
                eprintln!("error: duplicate `-o` option");
                return 2;
            }
            output = Some(args[i + 1].clone());
            i += 2;
            continue;
        } else if a.starts_with('-') {
            eprintln!("error: unknown option `{}`", a);
            return 2;
        } else if file.is_none() {
            file = Some(a.clone());
        } else {
            eprintln!("error: unexpected argument `{}`", a);
            return 2;
        }
        i += 1;
    }
    let Some(path) = file else {
        eprintln!("error: `crux build` requires a source file");
        return 2;
    };
    let source = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: cannot read `{}`: {}", path, e);
            return 1;
        }
    };
    let (project, checked) = match load_and_check(&path, &source) {
        Ok(v) => v,
        Err((files, d)) => {
            report_diag_files(&files, &d);
            return 1;
        }
    };
    let go_src = match codegen_go::generate_program_with_files(
        &project.program,
        &checked,
        &project.files,
    ) {
        Ok(s) => s,
        Err(d) => {
            report_diag_files(&project.files, &d);
            return 1;
        }
    };
    let stem = Path::new(&path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("app")
        .to_string();
    let out_display = output.unwrap_or_else(|| format!("./{}", stem));
    let out_path: PathBuf = {
        let p = PathBuf::from(&out_display);
        if p.is_absolute() {
            p
        } else {
            match env::current_dir() {
                Ok(cwd) => cwd.join(p),
                Err(e) => {
                    eprintln!("error: cannot determine current directory: {}", e);
                    return 1;
                }
            }
        }
    };
    let tmp = match TempDir::new("build") {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: {}", e);
            return 1;
        }
    };
    if let Err(e) = write_temp_project(&tmp.path, &[("main.go", &go_src)]) {
        eprintln!("error: {}", e);
        return 1;
    }
    match run_go(
        &tmp.path,
        &["build", "-o", out_path.to_str().unwrap_or("cruxapp"), "."],
    ) {
        Ok(status) if status.success() => 0,
        Ok(_) => 1,
        Err(e) => {
            eprintln!("error: {}", e);
            1
        }
    }
}

fn cmd_test(args: &[String]) -> i32 {
    if args.len() != 1 {
        eprintln!("error: `crux test` expects exactly one source file");
        return 2;
    }
    let path = &args[0];
    let source = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: cannot read `{}`: {}", path, e);
            return 1;
        }
    };
    let (project, checked) = match load_and_check(path, &source) {
        Ok(v) => v,
        Err((files, d)) => {
            report_diag_files(&files, &d);
            return 1;
        }
    };
    let go_src = match codegen_go::generate_tests_with_files(
        &project.program,
        &checked,
        &project.files,
    ) {
        Ok(s) => s,
        Err(d) => {
            report_diag_files(&project.files, &d);
            return 1;
        }
    };
    let tmp = match TempDir::new("test") {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: {}", e);
            return 1;
        }
    };
    if let Err(e) = write_temp_project(&tmp.path, &[("crux_test.go", &go_src)]) {
        eprintln!("error: {}", e);
        return 1;
    }
    match run_go(&tmp.path, &["test", "-v", "."]) {
        Ok(status) => status.code().unwrap_or(1),
        Err(e) => {
            eprintln!("error: {}", e);
            1
        }
    }
}

fn write_temp_project(dir: &Path, files: &[(&str, &str)]) -> Result<(), String> {
    fs::write(dir.join("go.mod"), "module cruxgen\n\ngo 1.22\n")
        .map_err(|e| format!("failed to write temporary go.mod: {}", e))?;
    for (name, content) in files {
        fs::write(dir.join(name), content)
            .map_err(|e| format!("failed to write temporary {}: {}", name, e))?;
    }
    Ok(())
}

fn run_go(dir: &Path, args: &[&str]) -> Result<process::ExitStatus, String> {
    Command::new("go")
        .args(args)
        .current_dir(dir)
        .status()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "failed to run `go`: Go 1.22+ must be installed and on PATH".to_string()
            } else {
                format!("failed to run `go`: {}", e)
            }
        })
}

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(tag: &str) -> Result<Self, String> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = env::temp_dir().join(format!(
            "crux-{}-{}-{}",
            tag,
            process::id(),
            nanos
        ));
        fs::create_dir_all(&dir)
            .map_err(|e| format!("failed to create temp directory: {}", e))?;
        Ok(TempDir { path: dir })
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::{Lexer, TokenKind};

    fn check_src(src: &str) -> Result<(Program, Checked), Diagnostic> {
        check_source(src)
    }

    fn err_code(src: &str) -> &'static str {
        check_src(src).expect_err("expected diagnostic").code
    }

    fn gen_go(src: &str) -> String {
        let (program, checked) = check_src(src).expect("source should check");
        codegen_go::generate_program(&program, &checked, "test.cx", src)
            .expect("program should generate Go")
    }

    #[test]
    fn lexer_basic_tokens() {
        let toks = Lexer::new("fn main() { let x = 1_000 + 2.5; } // hi\n/* block */")
            .tokenize()
            .unwrap();
        assert!(matches!(toks[0].kind, TokenKind::Fn));
        assert!(matches!(&toks[1].kind, TokenKind::Ident(s) if s == "main"));
        assert!(toks.iter().any(|t| t.kind == TokenKind::Int(1000)));
        assert!(toks.iter().any(|t| t.kind == TokenKind::Float(2.5)));
        assert_eq!(toks.last().unwrap().kind, TokenKind::Eof);
    }

    #[test]
    fn lexer_reports_errors() {
        assert_eq!(Lexer::new("\"unterminated").tokenize().unwrap_err().code, "E_LEX");
        assert_eq!(Lexer::new("/* open").tokenize().unwrap_err().code, "E_LEX");
        assert_eq!(Lexer::new("\"bad \\q\"").tokenize().unwrap_err().code, "E_LEX");
        assert_eq!(Lexer::new("__secret").tokenize().unwrap_err().code, "E_RESERVED_IDENT");
        assert_eq!(Lexer::new("\"a\\n\\t\\0\\\"\\\\\"").tokenize().unwrap().len(), 2);
    }

    #[test]
    fn checks_core_program() {
        let src = r#"
            struct Point { x: Int, y: Int }
            enum Shape { Circle(Int), Empty }
            fn area(s: Shape) -> Int {
                match s {
                    Shape.Circle(r) => r * r,
                    Shape.Empty => 0,
                }
            }
            fn main() {
                let p = Point { x: 1, y: 2 };
                let mut total = p.x + p.y;
                total = total + area(Shape.Circle(3));
                println(total);
            }
        "#;
        let (_, checked) = check_src(src).unwrap();
        assert!(checked.has_main);
        assert!(!checked.has_tests);
    }

    #[test]
    fn checks_expected_error_codes() {
        assert_eq!(err_code("fn main() { let x = 1; x = 2; }"), "E_MUT");
        assert_eq!(err_code("fn main() { let x: Int = \"s\"; }"), "E_TYPE");
        assert_eq!(err_code("fn main() { let xs = []; }"), "E_INFER");
        assert_eq!(err_code("fn main() { missing(); }"), "E_NAME");
        assert_eq!(err_code("fn f(a: Int) {}\nfn main() { f(1, 2); }"), "E_CALL");
        assert_eq!(err_code("fn main() { let x = 1 + true; }"), "E_TYPE");
        assert_eq!(err_code("fn main() { let x = [1]; println(x[true]); }"), "E_TYPE");
        assert_eq!(err_code("fn f() -> Int { }\nfn main() { }"), "E_TYPE");
        assert_eq!(err_code("fn main() { return 1; }"), "E_TYPE");
    }

    #[test]
    fn match_errors_and_exhaustiveness() {
        let missing = "enum E { A, B }\nfn main() { let e = E.A; match e { E.A => () } }";
        let _ = missing;
        assert_eq!(
            err_code("enum E { A, B }\nfn main() { let e = E.A; let n = match e { E.A => 1 }; println(n); }"),
            "E_MATCH_NOT_EXHAUSTIVE"
        );
        assert_eq!(
            err_code("fn main() { let n = match 1 { x => 1, 2 => 2 }; println(n); }"),
            "E_MATCH_ORDER"
        );
        assert_eq!(
            err_code("fn main() { let n = match true { true => 1, true => 2 }; println(n); }"),
            "E_MATCH"
        );
        assert_eq!(
            err_code("fn main() { let n = match 1 { 1 => 1, 1 => 2, _ => 3 }; println(n); }"),
            "E_MATCH"
        );
        let (_, checked) =
            check_src("fn main() { let n = match 9 { 1 => \"a\", other => str(other) }; println(n); }")
                .unwrap();
        assert!(checked.has_main);
    }

    #[test]
    fn struct_field_assignment_is_rejected() {
        let src = "struct P { x: Int }\nfn main() { let mut p = P { x: 1 }; p.x = 2; }";
        assert_eq!(err_code(src), "E_MUT");
    }

    #[test]
    fn empty_list_inference_and_propagation() {
        let src = r#"
            fn main() {
                let empty: List<Int> = [];
                let flag = true;
                let xs: List<Int> = if flag { [1, 2] } else { [] };
                println(len(empty), len(xs));
            }
        "#;
        let go = gen_go(src);
        assert!(go.contains("empty := []int64{}"));
        assert!(go.contains("[]int64{}"));
    }

    #[test]
    fn codegen_escapes_go_names_and_includes_imports() {
        let src = r#"
            struct type { map: Int }
            fn type_fn() -> String { str(1) }
            fn main() {
                let p = type { map: 2 };
                println(p.map, type_fn(), now_ms() > 0);
            }
        "#;
        let go = gen_go(src);
        assert!(go.starts_with("package main"));
        assert!(go.contains("type __cx_id_type struct"));
        assert!(go.contains("__cx_id_map"));
        assert!(go.contains("func type_fn() string"));
        assert!(go.contains("__cx_fmt \"fmt\""));
        assert!(go.contains("__cx_time \"time\""));
        assert!(go.contains("func __cx_println"));
    }

    #[test]
    fn codegen_enum_equality_uses_reflect_for_payloads() {
        let src = r#"
            enum E { A(Int), B(List<Int>) }
            fn main() {
                println(E.A(1) == E.A(1), E.B([1]) != E.B([2]));
            }
        "#;
        let go = gen_go(src);
        assert!(go.contains("__cx_reflect.DeepEqual"));
        assert!(go.contains("__cx_reflect \"reflect\""));
    }

    #[test]
    fn generates_tests_and_adds_main_when_missing() {
        let src = "fn double(x: Int) -> Int { x * 2 }\ntest \"works\" { assert(double(2) == 4); }";
        let (program, checked) = check_src(src).unwrap();
        let go = codegen_go::generate_tests(&program, &checked, "t.cx", src).unwrap();
        assert!(go.contains("func main() {}"));
        assert!(go.contains("__cx_testing \"testing\""));
        assert!(go.contains("func TestT0works"));
        assert!(go.contains("__cx_assert"));
    }

    #[test]
    fn requires_main_or_tests_at_generation() {
        let src = "fn f() {}";
        let (program, checked) = check_src(src).unwrap();
        assert_eq!(
            codegen_go::generate_program(&program, &checked, "x.cx", src)
                .unwrap_err()
                .code,
            "E_NAME"
        );
        assert_eq!(
            codegen_go::generate_tests(&program, &checked, "x.cx", src)
                .unwrap_err()
                .code,
            "E_NAME"
        );
    }

    #[test]
    fn diagnostic_rendering_and_json() {
        let src = "fn main() {\n    let x: Int = \"hi\";\n}\n";
        let d = check_src(src).unwrap_err();
        assert_eq!(diag::line_col(src, d.span.start), (2, 18));
        let pretty = render_pretty("a.cx", src, &d);
        assert!(pretty.contains("error[E_TYPE]"));
        assert!(pretty.contains("--> a.cx:2:18"));
        let json = render_json_diags("a\"b.cx", src, &[d]);
        assert!(json.starts_with('[') && json.ends_with(']'));
        assert!(json.contains("\"code\":\"E_TYPE\""));
        assert!(json.contains("a\\\"b.cx"));
    }

    #[test]
    fn duplicate_and_reserved_declarations() {
        assert_eq!(err_code("fn f() {}\nfn f() {}\nfn main() {}"), "E_NAME");
        assert_eq!(err_code("fn println() {}\nfn main() {}"), "E_NAME");
        assert_eq!(err_code("struct A { x: Int, x: Int }\nfn main() {}"), "E_TYPE");
        assert_eq!(err_code("struct A { a: A }\nfn main() {}"), "E_TYPE");
        assert_eq!(err_code("fn main() { let main = 1; }"), "E_NAME");
    }

    #[test]
    fn recursive_list_type_is_allowed_at_check_time() {
        // `struct Node { kids: List<Node> }` is valid and has no main here, so
        // checking succeeds; generation then reports the missing entry point.
        let src = "struct Node { kids: List<Node> }\nfn main() { let n = Node { kids: [] }; println(len(n.kids)); }";
        let (program, checked) = check_src(src).unwrap();
        assert!(codegen_go::generate_program(&program, &checked, "n.cx", src).is_ok());
    }

    #[test]
    fn option_result_and_try_check_and_generate() {
        let src = r#"
            fn get(x: Option<Int>) -> Option<Int> {
                let v = x?;
                Some(v + 1)
            }
            fn div(a: Int, b: Int) -> Result<Int, String> {
                if b == 0 { Err("zero") } else { Ok(a / b) }
            }
            fn chain(a: Int, b: Int) -> Result<Int, String> {
                let q = div(a, b)?;
                Ok(q + 1)
            }
            fn main() {
                let none: Option<Int> = None;
                let bad: Result<Int, String> = Err("bad");
                println(get(Some(1)), get(none), none == None);
                println(chain(8, 2), chain(8, 0), chain(8, 2) == Ok(5), bad);
                match get(Some(3)) {
                    Some(v) => println(v),
                    None => println(0),
                }
                match chain(8, 2) {
                    Ok(v) => println(v),
                    Err(e) => println(e),
                }
            }
        "#;
        let go = gen_go(src);
        assert!(go.contains("type __cx_Option[T any] struct"));
        assert!(go.contains("type __cx_Result[T any, E any] struct"));
        assert!(go.contains("__cx_Option[int64]{__cx_tag: 0"));
        assert!(go.contains("__cx_Result[int64, string]{__cx_tag: 1"));
        assert!(go.contains("__cx_reflect.DeepEqual"));
    }

    #[test]
    fn option_result_errors_are_reported() {
        assert_eq!(err_code("fn main() { let x = None; }"), "E_INFER");
        assert_eq!(err_code("fn main() { let x = Ok(1); }"), "E_INFER");
        assert_eq!(err_code("fn main() { let x = Err(\"e\"); }"), "E_INFER");
        assert_eq!(
            err_code("fn main() { let x: Option<Int> = Some(\"a\"); }"),
            "E_TYPE"
        );
        assert_eq!(
            err_code("fn main() { let x = Some(1, 2); }"),
            "E_CALL"
        );
        assert_eq!(err_code("fn main() { let x = None(); }"), "E_CALL");
        assert_eq!(err_code("fn f(o: Option<Int>) -> Int { o? }"), "E_TYPE");
        assert_eq!(
            err_code("fn f(r: Result<Int, String>) -> Result<Int, Int> { let x = r?; Ok(x) }"),
            "E_TYPE"
        );
        assert_eq!(err_code("fn f(x: Int) -> Int { x? }"), "E_TYPE");
        assert_eq!(
            err_code("fn main() { let o = Some(1); let n = match o { Some(_) => 1 }; println(n); }"),
            "E_MATCH_NOT_EXHAUSTIVE"
        );
        assert_eq!(
            err_code("fn main() { let r: Result<Int, String> = Ok(1); let n = match r { Ok(v) => v }; println(n); }"),
            "E_MATCH_NOT_EXHAUSTIVE"
        );
        assert_eq!(
            err_code("fn main() { let n = match Some(1) { Some(1) => 1, None => 0 }; println(n); }"),
            "E_MATCH"
        );
        assert_eq!(
            err_code("fn main() { let n = match Some(1) { Some(_) => 1, Some(_) => 2, None => 3 }; println(n); }"),
            "E_MATCH"
        );
        assert_eq!(
            err_code("fn main() { let n = match 1 { Some(_) => 1, _ => 0 }; println(n); }"),
            "E_MATCH"
        );
        assert_eq!(err_code("fn Some() {}\nfn main() {}"), "E_NAME");
        assert_eq!(err_code("fn main() { let None = 1; }"), "E_NAME");
        assert_eq!(
            err_code("struct Node { next: Option<Node> }\nfn main() {}"),
            "E_TYPE"
        );
    }
}
