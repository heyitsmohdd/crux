mod backend;
mod lexer;
mod nodes;
mod parser;
mod checker;
mod runtime;
mod anthropic;
mod mock;
mod v1;

use std::{env, fs, process, sync::Arc, time::Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");

enum Input {
    File(String),
    Inline(String),
}

enum Cli {
    Run(Input, bool),
    Check(String, bool),
    Test(String),
    Version,
    Help,
}

fn main() {
    match parse_args(&env::args().collect::<Vec<_>>()) {
        Cli::Version => println!("crux {VERSION}"),
        Cli::Help => print_usage(),
        Cli::Check(path, strict) => run_check(&path, strict),
        Cli::Test(path) => run_test(&path),
        Cli::Run(input, force_mock) => run_program(input, force_mock),
    }
}

fn run_check(path: &str, strict: bool) {
    let source = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("Error reading {path}: {e}");
        process::exit(1);
    });

    if v1::is_v1_source(&source) {
        run_v1_check(path, &source, strict);
        return;
    }

    println!("\n  CRUX v{VERSION}  —  check  —  {path}");
    let started = Instant::now();

    let tokens = lexer::Lexer::new(&source).tokenize().unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    let program = parser::Parser::new(tokens).parse().unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    let result = checker::Checker::new().check(&program, &source, path);
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;

    match result {
        Ok(()) => println!("  checked in {elapsed_ms:.2} ms"),
        Err(e) => {
            eprintln!("{e}");
            process::exit(1);
        }
    }
}

fn run_v1_check(path: &str, source: &str, strict: bool) {
    let started = Instant::now();
    let result = v1::check_source(source, strict);
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;

    println!("\n  CRUX v{VERSION} (v1)  —  check  —  {path}");
    match result {
        Ok(result) => {
            for diagnostic in &result.diagnostics {
                if diagnostic.severity == v1::Severity::Error {
                    eprintln!("{}", diagnostic.render(path));
                } else {
                    println!("{}", diagnostic.render(path));
                }
            }
            if result.has_errors() {
                process::exit(1);
            }
            println!(
                "  checked {} declaration(s) in {elapsed_ms:.2} ms (cold)",
                result.checked_declarations
            );
        }
        Err(diagnostic) => {
            eprintln!("{}", diagnostic.render(path));
            process::exit(1);
        }
    }
}

fn run_test(path: &str) {
    let source = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("Error reading {path}: {e}");
        process::exit(1);
    });

    if !v1::is_v1_source(&source) {
        eprintln!("crux test currently supports v1 sources (`crux 1;`)");
        process::exit(1);
    }

    let started = Instant::now();
    let result = v1::check_source(&source, false);
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    println!("\n  CRUX v{VERSION} (v1)  —  test  —  {path}");
    match result {
        Ok(result) => {
            for diagnostic in &result.diagnostics {
                if diagnostic.severity == v1::Severity::Error {
                    eprintln!("{}", diagnostic.render(path));
                } else {
                    println!("{}", diagnostic.render(path));
                }
            }
            if result.has_errors() {
                process::exit(1);
            }
            println!("  test provider coverage checked in {elapsed_ms:.2} ms");
            match v1::runtime::run_tests(&source) {
                Ok(summary) => println!("  {summary}"),
                Err(err) => {
                    eprintln!("  test failure: {err}");
                    process::exit(1);
                }
            }
        }
        Err(diagnostic) => {
            eprintln!("{}", diagnostic.render(path));
            process::exit(1);
        }
    }
}

fn run_program(input: Input, force_mock: bool) {
    let backend: Arc<dyn backend::ToolBackend> = if force_mock {
        Arc::new(mock::MockBackend)
    } else if let Some(key) = anthropic::get_api_key() {
        Arc::new(anthropic::AnthropicBackend::new(key))
    } else {
        Arc::new(mock::MockBackend)
    };

    let (source, label) = match input {
        Input::File(path) => {
            let src = fs::read_to_string(&path).unwrap_or_else(|e| {
                eprintln!("Error reading {path}: {e}");
                process::exit(1);
            });
            (src, path)
        }
        Input::Inline(description) => {
            let src = build_inline_source(&description);
            (src, "<inline>".to_string())
        }
    };

    if v1::is_v1_source(&source) {
        run_v1_program(&source, &label, force_mock);
        return;
    }

    println!("\n  CRUX v{VERSION}  —  {label}");
    println!("  backend: {}", backend.name());

    let tokens = lexer::Lexer::new(&source).tokenize().unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    let program = parser::Parser::new(tokens).parse().unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    checker::Checker::new().check(&program, &source, &label).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    runtime::Runtime::new(&program, backend).run(&program).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });
}

fn run_v1_program(source: &str, label: &str, force_mock: bool) {
    println!("\n  CRUX v{VERSION} (v1)  —  {label}");
    let result = v1::check_source(source, false);
    match result {
        Ok(result) => {
            for diagnostic in &result.diagnostics {
                if diagnostic.severity == v1::Severity::Error {
                    eprintln!("{}", diagnostic.render(label));
                } else {
                    println!("{}", diagnostic.render(label));
                }
            }
            if result.has_errors() {
                process::exit(1);
            }
        }
        Err(diagnostic) => {
            eprintln!("{}", diagnostic.render(label));
            process::exit(1);
        }
    }
    if !force_mock {
        eprintln!("  v1 runtime currently runs with --mock only");
        process::exit(1);
    }
    match v1::runtime::run_mock(source) {
        Ok(summary) => println!("  {summary}"),
        Err(err) => {
            eprintln!("  runtime error: {err}");
            process::exit(1);
        }
    }
}

fn build_inline_source(description: &str) -> String {
    let safe = description.replace('"', "'");

    if description.starts_with("http://") || description.starts_with("https://") {
        return format!(r#"agent Inline capabilities[read_url, summarize] {{
  intent "{safe}" {{
    using read_url, summarize
    budget tokens = 6000

    page = read_url("{safe}")
    summary = summarize(page.content, "summary")
    return summary
  }}
}}
run Inline."{safe}"()
"#);
    }

    format!(r#"agent Inline capabilities[search, read_url, summarize] {{
  intent "{safe}" {{
    using search, read_url, summarize
    budget tokens = 8000
    terminate when confidence(summary) > 0.8 or attempts > 3

    results = search("{safe}")
    parallel {{
      page1 = read_url(results[0].url)
      page2 = read_url(results[1].url)
    }}
    summary = summarize(page1.content, "{safe}")
    return summary
  }}
}}
run Inline."{safe}"()
"#)
}

fn parse_args(args: &[String]) -> Cli {
    if args.len() < 2 {
        print_usage();
        process::exit(1);
    }

    let mut mock = false;
    let mut strict = false;
    let mut mode = "file";
    let mut positional: Vec<String> = Vec::new();

    for arg in &args[1..] {
        match arg.as_str() {
            "--mock" => mock = true,
            "--strict" => strict = true,
            "--version" | "-V" => return Cli::Version,
            "--help" | "-h" => return Cli::Help,
            "run" if mode == "file" && positional.is_empty() => mode = "run",
            "check" if mode == "file" && positional.is_empty() => mode = "check",
            "test" if mode == "file" && positional.is_empty() => mode = "test",
            other => positional.push(other.to_string()),
        }
    }

    let target = positional.into_iter().next().unwrap_or_else(|| {
        print_usage();
        process::exit(1);
    });

    match mode {
        "check" => Cli::Check(target, strict),
        "test" => Cli::Test(target),
        "run" => {
            if target.ends_with(".cx") || std::path::Path::new(&target).exists() {
                Cli::Run(Input::File(target), mock)
            } else {
                Cli::Run(Input::Inline(target), mock)
            }
        }
        _ => Cli::Run(Input::File(target), mock),
    }
}

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  crux [--mock] <file.cx>              run a .cx program");
    eprintln!("  crux run [--mock] <file.cx>          run a v0.3/v1 program");
    eprintln!("  crux check [--strict] <file.cx>      type + effect check only");
    eprintln!("  crux test <file.cx>                  check v1 test provider coverage");
    eprintln!("  crux run [--mock] \"description\"      inline agent from description");
    eprintln!("  crux --version                       print version");
}
