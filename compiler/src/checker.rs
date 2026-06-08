use std::collections::HashMap;
use colored::Colorize;
use thiserror::Error;
use crate::nodes::*;

#[derive(Error, Debug)]
#[error("{0}")]
pub struct CheckError(pub String);

#[derive(Debug, Clone)]
pub struct InferredType {
    pub name: String,
    pub confidence: f64,
}

impl InferredType {
    fn new(name: &str, confidence: f64) -> Self {
        Self { name: name.into(), confidence }
    }
}

impl std::fmt::Display for InferredType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.confidence < 1.0 {
            write!(f, "Uncertain<{}, p={:.2}>", self.name, self.confidence)
        } else {
            write!(f, "{}", self.name)
        }
    }
}

fn tool_signature(name: &str) -> Option<(&'static str, f64)> {
    match name {
        "search"     => Some(("Result[]", 0.92)),
        "read_url"   => Some(("Page",     0.88)),
        "summarize"  => Some(("Summary",  0.85)),
        "write_file" => Some(("bool",     0.99)),
        "http_get"   => Some(("Response", 0.90)),
        "http_post"  => Some(("Response", 0.90)),
        "deploy"     => Some(("bool",     0.95)),
        "classify"   => Some(("Label",    0.78)),
        "extract"    => Some(("str[]",    0.82)),
        _            => None,
    }
}

struct CheckDiag {
    line: usize,
    message: String,
}

pub struct Checker {
    errors: Vec<CheckDiag>,
    warnings: Vec<String>,
    type_env: HashMap<String, InferredType>,
    current_caps: Vec<String>,
    source_lines: Vec<String>,
    source_file: String,
}

impl Checker {
    pub fn new() -> Self {
        Self {
            errors: Vec::new(),
            warnings: Vec::new(),
            type_env: HashMap::new(),
            current_caps: Vec::new(),
            source_lines: Vec::new(),
            source_file: String::new(),
        }
    }

    pub fn check(&mut self, program: &Program, source: &str, file: &str) -> Result<(), CheckError> {
        self.source_lines = source.lines().map(String::from).collect();
        self.source_file = file.to_string();

        println!("\n{}", "─".repeat(55).bold());
        println!("{}", "  TYPE & CAPABILITY CHECK".bold());
        println!("{}", "─".repeat(55).bold());

        for agent in &program.agents {
            self.check_agent(agent);
        }

        if !self.errors.is_empty() {
            println!("\n{}", format!("  ERRORS ({})", self.errors.len()).red().bold());
            for diag in &self.errors {
                println!("  {}", format!("✗ {}", diag.message).red());
                self.print_snippet(diag.line);
            }
            return Err(CheckError(format!("{} type error(s) found", self.errors.len())));
        }

        if !self.warnings.is_empty() {
            println!("\n{}", "  WARNINGS".yellow());
            for w in &self.warnings {
                println!("  {}", format!("⚠ {w}").yellow());
            }
        }

        println!("\n  {}", "✓ Check passed".green());
        Ok(())
    }

    fn print_snippet(&self, line: usize) {
        if line == 0 { return; }
        if let Some(src) = self.source_lines.get(line - 1) {
            println!("    {} {}:{}",
                "──▶".dimmed(),
                self.source_file.dimmed(),
                line.to_string().dimmed()
            );
            println!("    {} {} {}",
                format!("{:>4}", line).dimmed(),
                "│".dimmed(),
                src.trim()
            );
            println!();
        }
    }

    fn check_agent(&mut self, agent: &AgentDecl) {
        println!("\n  {} {}", "agent".cyan(), agent.name.bold().cyan());
        println!("  {}", format!("capabilities: [{}]", agent.capabilities.join(", ")).dimmed());
        self.current_caps = agent.capabilities.clone();
        for intent in &agent.intents {
            self.check_intent(agent, intent);
        }
    }

    fn check_intent(&mut self, agent: &AgentDecl, intent: &IntentDecl) {
        println!("\n    {} \"{}\"", "intent".cyan(), intent.description.dimmed());
        for tool in &intent.using {
            if !self.current_caps.contains(tool) {
                self.errors.push(CheckDiag {
                    line: 0,
                    message: format!(
                        "agent '{}' uses tool '{}' in intent \"{}\" but '{}' not declared in capabilities",
                        agent.name, tool, intent.description, tool
                    ),
                });
            } else {
                println!("    {} {}", "✓ cap:".green(), tool);
            }
        }
        if let Some(term) = &intent.terminate {
            if term.max_attempts.is_none() {
                self.warnings.push(format!(
                    "intent \"{}\" has no max_attempts — termination not guaranteed",
                    intent.description
                ));
            }
        }
        self.type_env.clear();
        self.infer_steps(&intent.steps);
    }

    fn infer_steps(&mut self, steps: &[Step]) {
        for step in steps {
            match step {
                Step::Assign { name, type_ann, expr, line } => {
                    let inferred = self.infer_expr(expr);
                    self.check_type_annotation(name, type_ann, &inferred, *line);
                    self.print_type_line(name, &inferred, 4);
                    self.type_env.insert(name.clone(), inferred);
                }
                Step::Parallel(substeps) => {
                    println!("\n    {}", "⟳ parallel block".cyan());
                    for substep in substeps {
                        if let Step::Assign { name, type_ann, expr, line } = substep {
                            let inferred = self.infer_expr(expr);
                            self.check_type_annotation(name, type_ann, &inferred, *line);
                            self.print_type_line(name, &inferred, 6);
                            self.type_env.insert(name.clone(), inferred);
                        }
                    }
                    println!();
                }
                Step::Transaction(substeps) => {
                    println!("\n    {}", "⟲ transaction block".cyan());
                    for substep in substeps {
                        if let Step::Assign { name, type_ann, expr, line } = substep {
                            let inferred = self.infer_expr(expr);
                            self.check_type_annotation(name, type_ann, &inferred, *line);
                            self.print_type_line(name, &inferred, 6);
                            self.type_env.insert(name.clone(), inferred);
                        }
                    }
                    println!();
                }
                Step::Return(expr) => {
                    let inferred = self.infer_expr(expr);
                    self.print_type_line("return", &inferred, 4);
                }
            }
        }
    }

    fn check_type_annotation(&mut self, name: &str, type_ann: &Option<String>, inferred: &InferredType, line: usize) {
        let Some(declared) = type_ann else { return };

        let declared_inner = declared
            .trim_start_matches("Uncertain<")
            .trim_end_matches('>');
        let inferred_inner = inferred.name.trim_end_matches("[]");
        let declared_base = declared_inner.trim_end_matches("[]");

        if declared_base.eq_ignore_ascii_case(inferred_inner)
            || declared_inner == inferred.name
            || declared_base == inferred_inner
        {
            return;
        }

        if inferred.name == "unknown" { return; }

        self.errors.push(CheckDiag {
            line,
            message: format!(
                "'{}' declared as {} but inferred as {}",
                name, declared, inferred
            ),
        });
    }

    fn infer_expr(&mut self, expr: &Expr) -> InferredType {
        match expr {
            Expr::Str(_) => InferredType::new("str", 1.0),
            Expr::Num(n) => {
                if n.fract() == 0.0 { InferredType::new("int", 1.0) } else { InferredType::new("float", 1.0) }
            }
            Expr::Ident(name) => {
                self.type_env.get(name).cloned().unwrap_or(InferredType::new("unknown", 1.0))
            }
            Expr::Call { func, args } => self.infer_call(func, args),
            Expr::Index { target, .. } => {
                let t = self.infer_expr(target);
                InferredType::new(&t.name.replace("[]", ""), t.confidence)
            }
            Expr::Attr { target, .. } => {
                let t = self.infer_expr(target);
                InferredType::new("str", t.confidence)
            }
            Expr::Binary { left, right, .. } => {
                let l = self.infer_expr(left);
                let r = self.infer_expr(right);
                InferredType::new("bool", l.confidence.min(r.confidence))
            }
            Expr::Confidence(_) => InferredType::new("float", 1.0),
        }
    }

    fn infer_call(&mut self, func: &str, args: &[Expr]) -> InferredType {
        let Some((return_type, base_conf)) = tool_signature(func) else {
            self.warnings.push(format!("unknown tool '{func}' — no type signature"));
            return InferredType::new("unknown", 0.5);
        };
        let arg_conf = args.iter().fold(1.0f64, |acc, arg| {
            let t = self.infer_expr(arg);
            acc * t.confidence
        });
        let final_conf = (base_conf * arg_conf * 10000.0).round() / 10000.0;
        InferredType::new(return_type, final_conf)
    }

    fn print_type_line(&self, name: &str, typ: &InferredType, indent: usize) {
        let pad = " ".repeat(indent);
        let type_str = typ.to_string();
        let colored_type = if typ.confidence >= 0.85 {
            type_str.green().to_string()
        } else if typ.confidence >= 0.70 {
            type_str.yellow().to_string()
        } else {
            type_str.red().to_string()
        };
        println!("{}{} : {}", pad, format!("{name:<15}").dimmed(), colored_type);
    }
}
