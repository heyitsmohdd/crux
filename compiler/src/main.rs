mod backend;
mod lexer;
mod nodes;
mod parser;
mod checker;
mod runtime;
mod anthropic;
mod mock;

use std::{env, fs, process, sync::Arc};

fn main() {
    let args: Vec<String> = env::args().collect();
    let (path, force_mock) = parse_args(&args);

    let source = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("Error reading {path}: {e}");
        process::exit(1);
    });

    let backend: Arc<dyn backend::ToolBackend> = if force_mock {
        Arc::new(mock::MockBackend)
    } else if let Some(key) = anthropic::get_api_key() {
        Arc::new(anthropic::AnthropicBackend::new(key))
    } else {
        Arc::new(mock::MockBackend)
    };

    println!("\n  CRUX v0.3  —  {path}");
    println!("  backend: {}", backend.name());

    let tokens = lexer::Lexer::new(&source).tokenize().unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    let program = parser::Parser::new(tokens).parse().unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    checker::Checker::new().check(&program, &source, path).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    runtime::Runtime::new(&program, backend).run(&program).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });
}

fn parse_args(args: &[String]) -> (&str, bool) {
    if args.len() < 2 {
        eprintln!("Usage: crux [--mock] <file.cx>");
        process::exit(1);
    }
    let mut mock = false;
    let mut file = None;
    for arg in &args[1..] {
        if arg == "--mock" {
            mock = true;
        } else {
            file = Some(arg.as_str());
        }
    }
    let path = file.unwrap_or_else(|| {
        eprintln!("Usage: crux [--mock] <file.cx>");
        process::exit(1);
    });
    (path, mock)
}
