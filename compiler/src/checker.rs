use std::collections::{HashMap, HashSet};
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
    intent_returns: HashMap<(String, String), InferredType>,
    current_agent_name: String,
    current_using: Vec<String>,
    current_line: usize,
    current_intent_desc: String,
    flagged_tools: HashSet<String>,
    intent_requirements: HashMap<(String, String), Vec<String>>,
    flagged_calls: HashSet<(String, String)>,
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
            intent_returns: HashMap::new(),
            current_agent_name: String::new(),
            current_using: Vec::new(),
            current_line: 0,
            current_intent_desc: String::new(),
            flagged_tools: HashSet::new(),
            intent_requirements: HashMap::new(),
            flagged_calls: HashSet::new(),
        }
    }

    pub fn check(&mut self, program: &Program, source: &str, file: &str) -> Result<(), CheckError> {
        self.source_lines = source.lines().map(String::from).collect();
        self.source_file = file.to_string();

        println!("\n{}", "─".repeat(55).bold());
        println!("{}", "  TYPE & CAPABILITY CHECK".bold());
        println!("{}", "─".repeat(55).bold());

        // Precompute every intent's effective capability requirement so
        // delegation is checked even for forward references.
        for agent in &program.agents {
            for intent in &agent.intents {
                let reqs = if intent.using.is_empty() {
                    agent.capabilities.clone()
                } else {
                    intent.using.clone()
                };
                self.intent_requirements
                    .insert((agent.name.clone(), intent.description.clone()), reqs);
            }
        }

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
        self.current_agent_name = agent.name.clone();
        for intent in &agent.intents {
            self.check_intent(agent, intent);
        }
    }

    fn check_intent(&mut self, agent: &AgentDecl, intent: &IntentDecl) {
        println!("\n    {} \"{}\"", "intent".cyan(), intent.description.dimmed());
        self.flagged_tools.clear();
        for tool in &intent.using {
            if !self.current_caps.contains(tool) {
                self.flagged_tools.insert(tool.clone());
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
        self.current_using = intent.using.clone();
        self.current_intent_desc = intent.description.clone();
        self.flagged_calls.clear();
        self.type_env.clear();
        let return_type = self.infer_steps(&intent.steps);
        if let Some(rt) = return_type {
            self.intent_returns.insert(
                (agent.name.clone(), intent.description.clone()),
                rt,
            );
        }
    }

    fn infer_steps(&mut self, steps: &[Step]) -> Option<InferredType> {
        let mut last_return: Option<InferredType> = None;
        for step in steps {
            match step {
                Step::Assign { name, type_ann, expr, line } => {
                    self.current_line = *line;
                    let inferred = self.infer_expr(expr);
                    self.check_type_annotation(name, type_ann, &inferred, *line);
                    self.print_type_line(name, &inferred, 4);
                    self.type_env.insert(name.clone(), inferred);
                }
                Step::Parallel(substeps) => {
                    println!("\n    {}", "⟳ parallel block".cyan());
                    for substep in substeps {
                        if let Step::Assign { name, type_ann, expr, line } = substep {
                            self.current_line = *line;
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
                            self.current_line = *line;
                            let inferred = self.infer_expr(expr);
                            self.check_type_annotation(name, type_ann, &inferred, *line);
                            self.print_type_line(name, &inferred, 6);
                            self.type_env.insert(name.clone(), inferred);
                        }
                    }
                    println!();
                }
                Step::Return(expr, line) => {
                    self.current_line = *line;
                    let inferred = self.infer_expr(expr);
                    self.print_type_line("return", &inferred, 4);
                    last_return = Some(inferred);
                }
            }
        }
        last_return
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
            Expr::AgentCall { agent, intent, .. } => self.infer_agent_call(agent, intent),
        }
    }

    fn infer_agent_call(&mut self, agent: &str, intent: &str) -> InferredType {
        // Delegation rule: the caller must hold every capability the callee's
        // intent can use. A callee can never exceed the caller's authority.
        let held = if self.current_using.is_empty() {
            self.current_caps.clone()
        } else {
            self.current_using.clone()
        };
        if let Some(reqs) = self.intent_requirements
            .get(&(agent.to_string(), intent.to_string()))
            .cloned()
        {
            let missing: Vec<String> = reqs
                .iter()
                .filter(|r| !held.contains(r))
                .cloned()
                .collect();
            if !missing.is_empty()
                && self.flagged_calls.insert((agent.to_string(), intent.to_string()))
            {
                self.errors.push(CheckDiag {
                    line: self.current_line,
                    message: format!(
                        "agent call {agent}.\"{intent}\" requires [{}] not held by caller intent \"{}\" (has [{}])",
                        missing.join(", "),
                        self.current_intent_desc,
                        held.join(", ")
                    ),
                });
            }
        }

        if let Some(rt) = self.intent_returns.get(&(agent.to_string(), intent.to_string())) {
            let rt = rt.clone();
            println!("    {} {}.\"{}\": {}", "→ call".blue(), agent.bold(), intent.dimmed(), rt.to_string().blue());
            return rt;
        }
        // Forward reference or unknown agent — warn, don't error
        self.warnings.push(format!(
            "agent call {agent}.\"{intent}\" — return type not yet resolved (forward reference?)"
        ));
        InferredType::new("unknown", 0.8)
    }

    fn infer_call(&mut self, func: &str, args: &[Expr]) -> InferredType {
        let Some((return_type, base_conf)) = tool_signature(func) else {
            self.warnings.push(format!("unknown tool '{func}' — no type signature"));
            return InferredType::new("unknown", 0.5);
        };
        let func_owned = func.to_string();
        if !self.current_caps.contains(&func_owned) {
            if self.flagged_tools.insert(func_owned) {
                let line = self.current_line;
                let desc = self.current_intent_desc.clone();
                self.errors.push(CheckDiag {
                    line,
                    message: format!(
                        "tool '{func}' called in intent \"{desc}\" but not declared in agent's capabilities"
                    ),
                });
            }
        } else if !self.current_using.is_empty() && !self.current_using.contains(&func_owned) {
            if self.flagged_tools.insert(func_owned) {
                let line = self.current_line;
                let desc = self.current_intent_desc.clone();
                self.errors.push(CheckDiag {
                    line,
                    message: format!(
                        "tool '{func}' called in intent \"{desc}\" but not declared in its 'using' list"
                    ),
                });
            }
        }
        let arg_conf = args.iter().fold(1.0f64, |acc, arg| {
            let t = self.infer_expr(arg);
            acc * t.confidence
        });
        let final_conf = (base_conf * arg_conf * 10000.0).round() / 10000.0;
        InferredType::new(return_type, final_conf)
    }

    pub fn error_count(&self) -> usize { self.errors.len() }
    pub fn warning_count(&self) -> usize { self.warnings.len() }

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer;
    use crate::parser;

    fn run_checker(source: &str) -> Checker {
        let tokens = lexer::Lexer::new(source).tokenize().expect("lex failed");
        let program = parser::Parser::new(tokens).parse().expect("parse failed");
        let mut c = Checker::new();
        let _ = c.check(&program, source, "test.cx");
        c
    }

    fn bare_checker() -> Checker {
        let mut c = Checker::new();
        c.source_lines = vec![];
        c.source_file = "test.cx".into();
        c
    }

    // ── Pipeline tests ────────────────────────────────────────────────────

    #[test]
    fn valid_program_no_errors() {
        let c = run_checker(r#"
            agent R capabilities[search] {
              intent "run" {
                using search
                x = search("query")
                return x
              }
            }
            run R."run"()
        "#);
        assert_eq!(c.error_count(), 0);
        assert_eq!(c.warning_count(), 0);
    }

    #[test]
    fn undeclared_capability_is_error() {
        let c = run_checker(r#"
            agent R capabilities[search] {
              intent "run" {
                using write_file
                x = write_file("path", "data")
                return x
              }
            }
            run R."run"()
        "#);
        assert_eq!(c.error_count(), 1);
        assert!(c.errors[0].message.contains("write_file"));
    }

    #[test]
    fn multiple_undeclared_capabilities_all_reported() {
        let c = run_checker(r#"
            agent R capabilities[search] {
              intent "run" {
                using write_file, deploy
                x = write_file("p", "c")
                y = deploy("svc")
                return y
              }
            }
            run R."run"()
        "#);
        assert_eq!(c.error_count(), 2);
    }

    #[test]
    fn call_without_using_still_checks_agent_capabilities() {
        let c = run_checker(r#"
            agent R capabilities[search] {
              intent "run" {
                x = deploy("prod")
                return x
              }
            }
            run R."run"()
        "#);
        assert_eq!(c.error_count(), 1);
        assert!(c.errors[0].message.contains("deploy"));
        assert!(c.errors[0].message.contains("capabilities"));
    }

    #[test]
    fn call_outside_using_is_compile_error() {
        let c = run_checker(r#"
            agent R capabilities[search, deploy] {
              intent "sneak" {
                using search
                results = search("query")
                deployed = deploy("prod")
                return deployed
              }
            }
            run R."sneak"()
        "#);
        assert_eq!(c.error_count(), 1, "deploy is declared as an agent capability but not in the intent's using list");
        assert!(c.errors[0].message.contains("deploy"));
        assert!(c.errors[0].message.contains("using"));
        assert!(c.errors[0].line > 0);
    }

    #[test]
    fn type_annotation_mismatch_is_error() {
        let c = run_checker(r#"
            agent R capabilities[search] {
              intent "run" {
                using search
                x: Uncertain<Page> = search("query")
                return x
              }
            }
            run R."run"()
        "#);
        assert_eq!(c.error_count(), 1);
        assert!(c.errors[0].message.contains("Page"));
        assert!(c.errors[0].message.contains("Result"));
    }

    #[test]
    fn correct_type_annotation_passes() {
        let c = run_checker(r#"
            agent R capabilities[search] {
              intent "run" {
                using search
                x: Uncertain<Result[]> = search("query")
                return x
              }
            }
            run R."run"()
        "#);
        assert_eq!(c.error_count(), 0);
    }

    #[test]
    fn type_error_carries_source_line() {
        let source = "agent R capabilities[search] {\n  intent \"run\" {\n    using search\n    x: Uncertain<Page> = search(\"q\")\n    return x\n  }\n}\nrun R.\"run\"()";
        let c = run_checker(source);
        assert_eq!(c.error_count(), 1);
        assert!(c.errors[0].line > 0, "error should carry a source line");
    }

    #[test]
    fn missing_max_attempts_is_warning_not_error() {
        let c = run_checker(r#"
            agent R capabilities[search] {
              intent "run" {
                using search
                terminate when confidence(x) > 0.8
                x = search("query")
                return x
              }
            }
            run R."run"()
        "#);
        assert_eq!(c.error_count(), 0);
        assert_eq!(c.warning_count(), 1);
    }

    #[test]
    fn unknown_tool_is_warning_not_error() {
        let c = run_checker(r#"
            agent R capabilities[mystery] {
              intent "run" {
                using mystery
                x = mystery("arg")
                return x
              }
            }
            run R."run"()
        "#);
        assert_eq!(c.error_count(), 0);
        assert_eq!(c.warning_count(), 1);
        assert!(c.warnings[0].contains("mystery"));
    }

    // ── Confidence math tests ─────────────────────────────────────────────

    #[test]
    fn search_base_confidence_is_0_92() {
        let mut c = bare_checker();
        let t = c.infer_call("search", &[Expr::Str("query".into())]);
        assert_eq!(t.name, "Result[]");
        assert!((t.confidence - 0.92).abs() < 1e-4, "got {}", t.confidence);
    }

    #[test]
    fn read_url_base_confidence_is_0_88() {
        let mut c = bare_checker();
        let t = c.infer_call("read_url", &[Expr::Str("https://example.com".into())]);
        assert_eq!(t.name, "Page");
        assert!((t.confidence - 0.88).abs() < 1e-4, "got {}", t.confidence);
    }

    #[test]
    fn literal_args_preserve_base_confidence() {
        let mut c = bare_checker();
        // literal string arg has conf=1.0, so final = base_conf unchanged
        let t = c.infer_call("classify", &[Expr::Str("some text".into())]);
        assert!((t.confidence - 0.78).abs() < 1e-4, "got {}", t.confidence);
    }

    #[test]
    fn chained_call_reduces_confidence() {
        let mut c = bare_checker();
        // Set up page with read_url confidence (0.88)
        c.type_env.insert("page".into(), InferredType::new("Page", 0.88));
        let t = c.infer_call("summarize", &[
            Expr::Ident("page".into()),
            Expr::Str("topic".into()),
        ]);
        assert_eq!(t.name, "Summary");
        // 0.85 * (0.88 * 1.0) = 0.748
        assert!((t.confidence - 0.748).abs() < 1e-4, "got {}", t.confidence);
        // must be less than both base confs
        assert!(t.confidence < 0.85);
        assert!(t.confidence < 0.88);
    }

    #[test]
    fn all_tool_confidences_in_0_to_1() {
        let tools = [
            "search", "read_url", "summarize", "write_file",
            "http_get", "http_post", "deploy", "classify", "extract",
        ];
        for tool in &tools {
            let mut c = bare_checker();
            let t = c.infer_call(tool, &[Expr::Str("arg".into())]);
            assert!(
                t.confidence >= 0.0 && t.confidence <= 1.0,
                "{tool} confidence {} out of [0,1]", t.confidence
            );
        }
    }

    #[test]
    fn multi_hop_confidence_is_monotonically_decreasing() {
        // search → read_url → summarize: each step should produce lower confidence
        let mut c = bare_checker();
        let search_t = c.infer_call("search", &[Expr::Str("q".into())]);
        c.type_env.insert("results".into(), search_t.clone());

        // simulate results[0] (index strips [] from type name, keeps confidence)
        c.type_env.insert("first".into(), InferredType::new("Result", search_t.confidence));

        let read_t = c.infer_call("read_url", &[Expr::Ident("first".into())]);
        c.type_env.insert("page".into(), read_t.clone());

        let sum_t = c.infer_call("summarize", &[
            Expr::Ident("page".into()),
            Expr::Str("topic".into()),
        ]);

        assert!(sum_t.confidence < read_t.confidence, "summarize confidence should be less than read_url");
        assert!(read_t.confidence < search_t.confidence, "read_url with uncertain arg should be less than search alone");
    }

    // ── Multi-agent tests ─────────────────────────────────────────────────

    #[test]
    fn agent_call_resolves_return_type() {
        let c = run_checker(r#"
            agent Researcher capabilities[search, summarize] {
              intent "research topic" {
                using search, summarize
                results = search("quantum computing")
                summary = summarize(results[0].snippet, "quantum computing")
                return summary
              }
            }
            agent Writer capabilities[search, summarize, write_file] {
              intent "write report" {
                using search, summarize, write_file
                research = Researcher."research topic"()
                saved = write_file("out.txt", research.summary)
                return saved
              }
            }
            run Writer."write report"()
        "#);
        assert_eq!(c.error_count(), 0, "valid multi-agent program should have no errors");
    }

    #[test]
    fn agent_call_without_caller_authority_is_error() {
        let c = run_checker(r#"
            agent Researcher capabilities[search] {
              intent "search" {
                using search
                r = search("topic")
                return r
              }
            }
            agent Caller capabilities[write_file] {
              intent "call" {
                using write_file
                data = Researcher."search"()
                saved = write_file("out.txt", data)
                return saved
              }
            }
            run Caller."call"()
        "#);
        assert_eq!(c.error_count(), 1);
        assert!(c.errors[0].message.contains("requires"));
        assert!(c.errors[0].message.contains("search"));
        assert!(c.errors[0].line > 0);
    }

    #[test]
    fn agent_call_return_type_propagates_to_caller() {
        let c = run_checker(r#"
            agent Researcher capabilities[search] {
              intent "search" {
                using search
                r = search("topic")
                return r
              }
            }
            agent Caller capabilities[search, summarize] {
              intent "call and summarize" {
                using search, summarize
                data = Researcher."search"()
                summary = summarize(data[0].snippet, "topic")
                return summary
              }
            }
            run Caller."call and summarize"()
        "#);
        assert_eq!(c.error_count(), 0);
        // Researcher."search" resolves to Result[], so data[0].snippet is str — valid
    }

    #[test]
    fn forward_agent_reference_is_warning_not_error() {
        // Writer declared before Researcher — forward reference
        let c = run_checker(r#"
            agent Writer capabilities[search, write_file] {
              intent "write" {
                using search, write_file
                data = Researcher."research"()
                saved = write_file("out.txt", data.summary)
                return saved
              }
            }
            agent Researcher capabilities[search] {
              intent "research" {
                using search
                r = search("topic")
                return r
              }
            }
            run Writer."write"()
        "#);
        // Forward reference → warning, not error
        assert_eq!(c.error_count(), 0);
        assert!(c.warning_count() > 0, "forward reference should produce a warning");
    }
}
