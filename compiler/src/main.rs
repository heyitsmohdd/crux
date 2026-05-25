mod lexer;
mod nodes;
mod parser;
mod checker;
mod runtime;
mod anthropic;

use std::{env, fs, process};

fn main() {
    let args: Vec<String> = env::args().collect();

    let (path, mock_mode) = parse_args(&args);

    let source = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("Error reading {path}: {e}");
        process::exit(1);
    });

    let api_key = if mock_mode {
        None
    } else {
        anthropic::get_api_key()
    };

    let mode_label = if api_key.is_some() { "live  ANTHROPIC_API_KEY set" } else { "mock  (set ANTHROPIC_API_KEY for live)" };
    println!("\n  CRUX v0.3  —  {path}");
    println!("  mode: {}", mode_label);

    let tokens = lexer::Lexer::new(&source).tokenize().unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    let program = parser::Parser::new(tokens).parse().unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    checker::Checker::new().check(&program).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    runtime::Runtime::new(&program, api_key).run(&program).unwrap_or_else(|e| {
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
