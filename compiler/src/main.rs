mod backend;
mod lexer;
mod nodes;
mod parser;
mod checker;
mod runtime;
mod anthropic;
mod mock;

use std::{env, fs, process, sync::Arc};

enum Input {
    File(String),
    Inline(String),
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let (input, force_mock) = parse_args(&args);

    let backend: Arc<dyn backend::ToolBackend> = if force_mock {
        Arc::new(mock::MockBackend)
    } else if let Some(key) = anthropic::get_api_key() {
        Arc::new(anthropic::AnthropicBackend::new(key))
    } else {
        Arc::new(mock::MockBackend)
    };

    let (source, label) = match &input {
        Input::File(path) => {
            let src = fs::read_to_string(path).unwrap_or_else(|e| {
                eprintln!("Error reading {path}: {e}");
                process::exit(1);
            });
            (src, path.clone())
        }
        Input::Inline(description) => {
            let src = build_inline_source(description);
            (src, "<inline>".to_string())
        }
    };

    println!("\n  CRUX v0.3  —  {label}");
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

fn parse_args(args: &[String]) -> (Input, bool) {
    if args.len() < 2 {
        print_usage();
        process::exit(1);
    }

    let mut mock = false;
    let mut run_inline = false;
    let mut positional: Vec<String> = Vec::new();

    for arg in &args[1..] {
        if arg == "--mock" {
            mock = true;
        } else if arg == "run" {
            run_inline = true;
        } else {
            positional.push(arg.clone());
        }
    }

    let input_str = positional.into_iter().next().unwrap_or_else(|| {
        print_usage();
        process::exit(1);
    });

    let input = if run_inline {
        Input::Inline(input_str)
    } else {
        Input::File(input_str)
    };

    (input, mock)
}

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  crux [--mock] <file.cx>              run a .cx program");
    eprintln!("  crux run [--mock] \"description\"      inline agent from description");
}
