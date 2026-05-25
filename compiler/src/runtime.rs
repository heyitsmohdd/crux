use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use colored::Colorize;
use rand::Rng;
use thiserror::Error;
use crate::nodes::*;
use crate::anthropic;

const CONFIDENCE_THRESHOLD: f64 = 0.80;

#[derive(Error, Debug)]
#[error("Runtime error: {0}")]
pub struct RuntimeError(pub String);

#[derive(Debug, Clone)]
pub struct UncertainValue {
    pub value: Value,
    pub confidence: f64,
    pub type_name: String,
}

#[derive(Debug, Clone)]
pub enum Value {
    Str(String),
    Num(f64),
    Bool(bool),
    List(Vec<Value>),
    Map(HashMap<String, Value>),
    Uncertain(Box<UncertainValue>),
    Null,
}

impl Value {
    fn as_display(&self) -> String {
        match self {
            Value::Str(s)  => s.clone(),
            Value::Num(n)  => n.to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Uncertain(u) => u.value.as_display(),
            Value::List(items) => format!("[{}]", items.iter().map(|v| v.as_display()).collect::<Vec<_>>().join(", ")),
            Value::Map(_)  => "{...}".into(),
            Value::Null    => "null".into(),
        }
    }

    fn as_f64(&self) -> f64 {
        match self {
            Value::Num(n)  => *n,
            Value::Bool(b) => if *b { 1.0 } else { 0.0 },
            Value::Uncertain(u) => u.value.as_f64(),
            _ => 0.0,
        }
    }
}

fn to_bool(v: &Value) -> bool {
    match v {
        Value::Bool(b)      => *b,
        Value::Num(n)       => *n != 0.0,
        Value::Str(s)       => !s.is_empty(),
        Value::Uncertain(u) => u.confidence >= CONFIDENCE_THRESHOLD,
        Value::List(items)  => !items.is_empty(),
        Value::Map(_)       => true,
        Value::Null         => false,
    }
}

fn mock_search(query: &str) -> UncertainValue {
    let conf = rand::thread_rng().gen_range(0.88..=0.96_f64);
    let q = query.replace(' ', "_");
    let mut item1 = HashMap::new();
    item1.insert("url".into(),     Value::Str(format!("https://wiki.example.com/{q}")));
    item1.insert("title".into(),   Value::Str(format!("{query} — Overview")));
    item1.insert("snippet".into(), Value::Str(format!("Comprehensive overview of {query}...")));
    let mut item2 = HashMap::new();
    item2.insert("url".into(),     Value::Str(format!("https://papers.example.com/{q}")));
    item2.insert("title".into(),   Value::Str(format!("Recent advances in {query}")));
    item2.insert("snippet".into(), Value::Str(format!("New research on {query} shows...")));
    UncertainValue {
        value: Value::List(vec![Value::Map(item1), Value::Map(item2)]),
        confidence: (conf * 1000.0).round() / 1000.0,
        type_name: "Result[]".into(),
    }
}

fn mock_read_url(url: &str) -> UncertainValue {
    let conf = rand::thread_rng().gen_range(0.82..=0.94_f64);
    let word_count = rand::thread_rng().gen_range(800..3000) as f64;
    let mut m = HashMap::new();
    m.insert("url".into(),        Value::Str(url.into()));
    m.insert("content".into(),    Value::Str(format!("<article>Content from {url}. Key points: definition, history, applications.</article>")));
    m.insert("word_count".into(), Value::Num(word_count));
    UncertainValue { value: Value::Map(m), confidence: (conf * 1000.0).round() / 1000.0, type_name: "Page".into() }
}

fn mock_summarize(topic: &str) -> UncertainValue {
    let conf = rand::thread_rng().gen_range(0.74..=0.89_f64);
    let mut m = HashMap::new();
    m.insert("topic".into(),      Value::Str(topic.into()));
    m.insert("summary".into(),    Value::Str(format!("{topic} is a rapidly evolving field. Key findings indicate promising developments in efficiency and accuracy.")));
    m.insert("word_count".into(), Value::Num(150.0));
    UncertainValue { value: Value::Map(m), confidence: (conf * 1000.0).round() / 1000.0, type_name: "Summary".into() }
}

fn mock_write_file(_path: &str, _content: &str) -> UncertainValue {
    UncertainValue { value: Value::Bool(true), confidence: 0.99, type_name: "bool".into() }
}

fn mock_deploy(_svc: &str) -> UncertainValue {
    let conf = rand::thread_rng().gen_range(0.90..=0.98_f64);
    UncertainValue { value: Value::Bool(true), confidence: (conf * 1000.0).round() / 1000.0, type_name: "bool".into() }
}

fn mock_http_get(url: &str) -> UncertainValue {
    let conf = rand::thread_rng().gen_range(0.85..=0.95_f64);
    let mut m = HashMap::new();
    m.insert("url".into(),    Value::Str(url.into()));
    m.insert("status".into(), Value::Num(200.0));
    m.insert("body".into(),   Value::Str(format!("{{\"data\": \"response from {url}\"}}")));
    UncertainValue { value: Value::Map(m), confidence: (conf * 1000.0).round() / 1000.0, type_name: "Response".into() }
}

fn mock_http_post(url: &str, body: &str) -> UncertainValue {
    let conf = rand::thread_rng().gen_range(0.85..=0.95_f64);
    let truncated: String = body.chars().take(50).collect();
    let mut m = HashMap::new();
    m.insert("url".into(),    Value::Str(url.into()));
    m.insert("status".into(), Value::Num(201.0));
    m.insert("body".into(),   Value::Str(format!("{{\"created\": true, \"sent\": \"{truncated}\"}}")));
    UncertainValue { value: Value::Map(m), confidence: (conf * 1000.0).round() / 1000.0, type_name: "Response".into() }
}

fn mock_classify(text: &str) -> UncertainValue {
    let conf = rand::thread_rng().gen_range(0.70..=0.88_f64);
    let label: String = text.chars().take(10).collect();
    UncertainValue { value: Value::Str(format!("category:{label}")), confidence: (conf * 1000.0).round() / 1000.0, type_name: "Label".into() }
}

fn mock_extract(text: &str) -> UncertainValue {
    let conf = rand::thread_rng().gen_range(0.75..=0.88_f64);
    let prefix: String = text.chars().take(8).collect();
    let items = vec![
        Value::Str(format!("key_fact_1_{prefix}")),
        Value::Str("key_fact_2".into()),
        Value::Str("key_fact_3".into()),
    ];
    UncertainValue { value: Value::List(items), confidence: (conf * 1000.0).round() / 1000.0, type_name: "str[]".into() }
}

fn json_to_value(json: serde_json::Value, func: &str) -> (Value, String) {
    let type_name = match func {
        "search"    => "Result[]",
        "read_url"  => "Page",
        "summarize" => "Summary",
        "write_file" | "deploy" => "bool",
        "http_get" | "http_post" => "Response",
        "classify"  => "Label",
        "extract"   => "str[]",
        _           => "unknown",
    };

    let value = match json {
        serde_json::Value::Bool(b)   => Value::Bool(b),
        serde_json::Value::Number(n) => Value::Num(n.as_f64().unwrap_or(0.0)),
        serde_json::Value::String(s) => Value::Str(s),
        serde_json::Value::Array(items) => {
            let vals: Vec<Value> = items.into_iter().map(|v| match v {
                serde_json::Value::String(s) => Value::Str(s),
                serde_json::Value::Object(m) => {
                    let map: HashMap<String, Value> = m.into_iter()
                        .map(|(k, v)| (k, Value::Str(v.to_string().trim_matches('"').to_string())))
                        .collect();
                    Value::Map(map)
                }
                other => Value::Str(other.to_string()),
            }).collect();
            Value::List(vals)
        }
        serde_json::Value::Object(m) => {
            let map: HashMap<String, Value> = m.into_iter()
                .map(|(k, v)| (k, Value::Str(v.to_string().trim_matches('"').to_string())))
                .collect();
            Value::Map(map)
        }
        serde_json::Value::Null => Value::Null,
    };
    (value, type_name.into())
}

pub struct Runtime {
    pub agents: HashMap<String, AgentDecl>,
    pub tokens_used: u32,
    current_budget: Option<u32>,
    working_memory: HashMap<String, HashMap<String, Value>>,
    api_key: Option<String>,
}

impl Runtime {
    pub fn new(program: &Program, api_key: Option<String>) -> Self {
        Self {
            agents: program.agents.iter().map(|a| (a.name.clone(), a.clone())).collect(),
            tokens_used: 0,
            current_budget: None,
            working_memory: HashMap::new(),
            api_key,
        }
    }

    pub fn run(&mut self, program: &Program) -> Result<(), RuntimeError> {
        println!("\n{}", "─".repeat(55).bold());
        println!("{}", "  EXECUTION".bold());
        println!("{}", "─".repeat(55).bold());
        for run_stmt in &program.runs {
            self.execute_run(run_stmt)?;
        }
        Ok(())
    }

    fn execute_run(&mut self, run_stmt: &RunStmt) -> Result<(), RuntimeError> {
        let agent = self.agents.get(&run_stmt.agent)
            .ok_or_else(|| RuntimeError(format!("Agent '{}' not defined", run_stmt.agent)))?
            .clone();
        let intent = agent.intents.iter().find(|i| i.description == run_stmt.intent_desc)
            .ok_or_else(|| RuntimeError(format!("Intent \"{}\" not found in {}", run_stmt.intent_desc, run_stmt.agent)))?
            .clone();

        println!("\n  {}{}{}", run_stmt.agent.bold().cyan(), ".".cyan(), run_stmt.intent_desc.cyan());

        self.tokens_used = 0;
        self.current_budget = intent.budget_tokens;

        let agent_name = run_stmt.agent.clone();
        let mut env: HashMap<String, Value> = self.working_memory
            .get(&agent_name)
            .cloned()
            .unwrap_or_default();

        if !env.is_empty() {
            println!("  {}", format!("working memory: {} var(s) restored", env.len()).dimmed());
        }

        let args: Vec<Value> = run_stmt.args.iter().map(|a| self.eval_expr(a, &env, &[])).collect();
        let result = self.execute_intent(&intent, &args, &mut env)?;

        let agent_decl = self.agents.get(&agent_name).cloned();
        if let Some(decl) = agent_decl {
            let working_names: Vec<String> = decl.memories.iter()
                .filter(|m| m.scope == "working")
                .map(|m| m.name.clone())
                .collect();
            let mem = self.working_memory.entry(agent_name).or_default();
            for key in &working_names {
                if let Some(val) = env.get(key) {
                    mem.insert(key.clone(), val.clone());
                }
            }
        }

        println!("\n  {}", "RESULT".bold());
        self.print_result(&result);
        println!("\n  {}", format!("tokens used: ~{}", self.tokens_used).dimmed());
        Ok(())
    }

    fn execute_intent(&mut self, intent: &IntentDecl, args: &[Value], env: &mut HashMap<String, Value>) -> Result<Value, RuntimeError> {
        if let Some(budget) = intent.budget_tokens {
            println!("\n  {}", format!("budget: {budget} tokens").dimmed());
        }
        let max_attempts = intent.terminate.as_ref().and_then(|t| t.max_attempts).unwrap_or(5);
        let mut result = Value::Null;

        for attempt in 1..=max_attempts {
            result = self.run_steps(&intent.steps, env, args)?;
            if let Some(term) = &intent.terminate.clone() {
                if self.should_terminate(term, &result, attempt, env) { break; }
            } else {
                break;
            }
        }
        Ok(result)
    }

    fn should_terminate(&mut self, terminate: &TerminateCondition, result: &Value, attempt: u32, env: &HashMap<String, Value>) -> bool {
        let mut eval_env = env.clone();
        eval_env.insert("attempts".into(), Value::Num(attempt as f64));
        eval_env.insert("result".into(), result.clone());

        match self.eval_expr(&terminate.condition, &eval_env, &[]) {
            Value::Bool(true) => true,
            _ => {
                let conf = match result {
                    Value::Uncertain(u) => u.confidence,
                    _ => 1.0,
                };
                println!("  {}", format!("↺ attempt {attempt}: confidence {conf:.2}, retrying...").yellow());
                false
            }
        }
    }

    fn run_steps(&mut self, steps: &[Step], env: &mut HashMap<String, Value>, args: &[Value]) -> Result<Value, RuntimeError> {
        let mut result = Value::Null;
        for step in steps {
            match step {
                Step::Assign { name, expr, .. } => {
                    let value = self.eval_expr(expr, env, args);
                    self.print_step(name, &value, 2);
                    env.insert(name.clone(), value);
                }
                Step::Parallel(substeps) => {
                    result = self.run_parallel(substeps, env, args);
                }
                Step::Transaction(substeps) => {
                    result = self.run_transaction(substeps, env, args);
                }
                Step::Return(expr) => {
                    result = self.eval_expr(expr, env, args);
                }
            }
        }
        if matches!(result, Value::Null) {
            if let Some(last_val) = env.values().last() {
                result = last_val.clone();
            }
        }
        Ok(result)
    }

    fn run_parallel(&mut self, substeps: &[Step], env: &mut HashMap<String, Value>, args: &[Value]) -> Value {
        let names: Vec<String> = substeps.iter().filter_map(|s| {
            if let Step::Assign { name, .. } = s { Some(name.clone()) } else { None }
        }).collect();
        println!("\n  {}", format!("⟳ parallel[{}]", names.join(", ")).blue());

        let shared_results: Arc<Mutex<HashMap<String, Value>>> = Arc::new(Mutex::new(HashMap::new()));
        let env_snapshot = env.clone();
        let args_owned = args.to_vec();
        let agents_clone = self.agents.clone();
        let api_key_clone = self.api_key.clone();

        std::thread::scope(|scope| {
            for substep in substeps {
                if let Step::Assign { name, expr, .. } = substep {
                    let env_clone = env_snapshot.clone();
                    let args_clone = args_owned.clone();
                    let results_ref = Arc::clone(&shared_results);
                    let name_clone = name.clone();
                    let expr_clone = expr.clone();
                    let agents_ref = agents_clone.clone();
                    let key_clone = api_key_clone.clone();
                    scope.spawn(move || {
                        let mut mini_rt = Runtime { agents: agents_ref, tokens_used: 0, current_budget: None, working_memory: HashMap::new(), api_key: key_clone };
                        let val = mini_rt.eval_expr(&expr_clone, &env_clone, &args_clone);
                        results_ref.lock().unwrap().insert(name_clone, val);
                    });
                }
            }
        });

        let results = Arc::try_unwrap(shared_results).unwrap().into_inner().unwrap();
        let mut last = Value::Null;
        for substep in substeps {
            if let Step::Assign { name, .. } = substep {
                if let Some(val) = results.get(name) {
                    self.print_step(name, val, 4);
                    env.insert(name.clone(), val.clone());
                    last = val.clone();
                }
            }
        }
        println!();
        last
    }

    fn run_transaction(&mut self, substeps: &[Step], env: &mut HashMap<String, Value>, args: &[Value]) -> Value {
        println!("\n  {}", "⟲ transaction (auto-rollback on failure)".magenta());
        let snapshot = env.clone();
        let mut last = Value::Null;
        let mut failed = false;

        for substep in substeps {
            if let Step::Assign { name, expr, .. } = substep {
                let value = self.eval_expr(expr, env, args);
                match &value {
                    Value::Null => {
                        println!("    {}", format!("✗ transaction failed at '{name}' — rolling back").red());
                        failed = true;
                        break;
                    }
                    _ => {
                        self.print_step(name, &value, 4);
                        env.insert(name.clone(), value.clone());
                        last = value;
                    }
                }
            }
        }

        if failed {
            *env = snapshot;
        } else {
            println!("    {}", "✓ transaction committed".green());
        }
        println!();
        last
    }

    pub fn eval_expr(&mut self, expr: &Expr, env: &HashMap<String, Value>, args: &[Value]) -> Value {
        match expr {
            Expr::Str(s) => Value::Str(s.clone()),
            Expr::Num(n) => Value::Num(*n),
            Expr::Ident(name) => {
                env.get(name).cloned()
                    .unwrap_or_else(|| args.first().cloned().unwrap_or(Value::Null))
            }
            Expr::Call { func, args: call_args } => {
                let evaled: Vec<Value> = call_args.iter().map(|a| self.eval_expr(a, env, args)).collect();
                self.eval_call(func, &evaled)
            }
            Expr::Index { target, index } => {
                let t = self.eval_expr(target, env, args);
                let i = self.eval_expr(index, env, args).as_f64() as usize;
                match t {
                    Value::Uncertain(u) => match u.value {
                        Value::List(items) => {
                            let item = items.get(i).cloned().unwrap_or(Value::Null);
                            Value::Uncertain(Box::new(UncertainValue {
                                value: item,
                                confidence: u.confidence,
                                type_name: u.type_name.replace("[]", ""),
                            }))
                        }
                        other => Value::Uncertain(Box::new(UncertainValue { value: other, confidence: u.confidence, type_name: u.type_name })),
                    }
                    Value::List(items) => items.get(i).cloned().unwrap_or(Value::Null),
                    other => other,
                }
            }
            Expr::Attr { target, attr } => {
                let t = self.eval_expr(target, env, args);
                match t {
                    Value::Uncertain(u) => match &u.value {
                        Value::Map(m) => Value::Uncertain(Box::new(UncertainValue {
                            value: m.get(attr).cloned().unwrap_or(Value::Null),
                            confidence: u.confidence,
                            type_name: "str".into(),
                        })),
                        _ => Value::Uncertain(u),
                    }
                    other => other,
                }
            }
            Expr::Binary { left, op, right } => {
                match op.as_str() {
                    "or" | "and" => {
                        let lv = self.eval_expr(left, env, args);
                        let rv = self.eval_expr(right, env, args);
                        let result = if op == "or" {
                            to_bool(&lv) || to_bool(&rv)
                        } else {
                            to_bool(&lv) && to_bool(&rv)
                        };
                        Value::Bool(result)
                    }
                    _ => {
                        let lv = self.eval_expr(left, env, args);
                        let rv = self.eval_expr(right, env, args);
                        let l = match &lv { Value::Uncertain(u) => u.confidence, _ => lv.as_f64() };
                        let r = match &rv { Value::Uncertain(u) => u.value.as_f64(), _ => rv.as_f64() };
                        let result = match op.as_str() {
                            ">"  => l > r,
                            "<"  => l < r,
                            ">=" => l >= r,
                            "<=" => l <= r,
                            _    => false,
                        };
                        Value::Bool(result)
                    }
                }
            }
            Expr::Confidence(target) => {
                let t = self.eval_expr(target, env, args);
                match t {
                    Value::Uncertain(u) => Value::Num(u.confidence),
                    _ => Value::Num(1.0),
                }
            }
        }
    }

    fn eval_call(&mut self, func: &str, args: &[Value]) -> Value {
        let raw: Vec<String> = args.iter().map(|a| match a {
            Value::Uncertain(u) => u.value.as_display(),
            other => other.as_display(),
        }).collect();

        let arg_conf = args.iter().fold(1.0f64, |acc, a| match a {
            Value::Uncertain(u) => acc * u.confidence,
            _ => acc,
        });

        let mut result = if let Some(key) = self.api_key.clone() {
            self.call_live(&key, func, &raw)
        } else {
            self.call_mock(func, &raw)
        };

        if let Some(budget) = self.current_budget {
            if self.tokens_used > budget {
                println!("  {}", format!("⚠ token budget ({budget}) exceeded at ~{} tokens", self.tokens_used).red());
            }
        }

        result.confidence = (result.confidence * arg_conf * 1000.0).round() / 1000.0;
        Value::Uncertain(Box::new(result))
    }

    fn call_live(&mut self, api_key: &str, func: &str, raw: &[String]) -> UncertainValue {
        match anthropic::call_tool(api_key, func, raw) {
            Ok(result) => {
                self.tokens_used += result.tokens_used;
                let (value, type_name) = json_to_value(result.value, func);
                UncertainValue { value, confidence: result.confidence, type_name }
            }
            Err(e) => {
                eprintln!("  {} {func}(): {e}", "⚠ API error:".red());
                self.call_mock(func, raw)
            }
        }
    }

    fn call_mock(&mut self, func: &str, raw: &[String]) -> UncertainValue {
        self.tokens_used += rand::thread_rng().gen_range(150..400);
        match func {
            "search"     => mock_search(raw.first().map(String::as_str).unwrap_or("")),
            "read_url"   => mock_read_url(raw.first().map(String::as_str).unwrap_or("")),
            "summarize"  => mock_summarize(raw.get(1).or(raw.first()).map(String::as_str).unwrap_or("")),
            "write_file" => mock_write_file(
                raw.first().map(String::as_str).unwrap_or(""),
                raw.get(1).map(String::as_str).unwrap_or(""),
            ),
            "deploy"     => mock_deploy(raw.first().map(String::as_str).unwrap_or("")),
            "http_get"   => mock_http_get(raw.first().map(String::as_str).unwrap_or("")),
            "http_post"  => mock_http_post(
                raw.first().map(String::as_str).unwrap_or(""),
                raw.get(1).map(String::as_str).unwrap_or(""),
            ),
            "classify"   => mock_classify(raw.first().map(String::as_str).unwrap_or("")),
            "extract"    => mock_extract(raw.first().map(String::as_str).unwrap_or("")),
            _ => UncertainValue { value: Value::Null, confidence: 0.5, type_name: "unknown".into() },
        }
    }

    fn print_result(&self, value: &Value) {
        match value {
            Value::Uncertain(u) => {
                let conf_str = format!("{:.2}", u.confidence);
                let colored_conf = if u.confidence >= CONFIDENCE_THRESHOLD {
                    conf_str.green().to_string()
                } else {
                    conf_str.red().to_string()
                };
                println!("  type       : {}", u.type_name);
                println!("  confidence : {colored_conf}");
                match &u.value {
                    Value::Map(m) => {
                        for (k, v) in m {
                            let vs = v.as_display();
                            let display = if vs.len() > 80 { format!("{}...", &vs[..80]) } else { vs };
                            println!("  {:<10} : {}", k, display.dimmed());
                        }
                    }
                    other => println!("  value      : {}", other.as_display().dimmed()),
                }
                if u.confidence < CONFIDENCE_THRESHOLD {
                    println!("\n  {}", "⚠ HUMAN REVIEW REQUIRED".red().bold());
                    println!("  {}", format!("Confidence {:.2} < threshold {:.2}", u.confidence, CONFIDENCE_THRESHOLD).red());
                    println!("  {}", "Agent flagged this result for human verification.".yellow());
                } else {
                    println!("\n  {}", format!("✓ Confidence threshold met ({:.2} ≥ {:.2})", u.confidence, CONFIDENCE_THRESHOLD).green());
                }
            }
            other => println!("  value: {}", other.as_display()),
        }
    }

    fn print_step(&self, name: &str, value: &Value, indent: usize) {
        let pad = " ".repeat(indent);
        match value {
            Value::Uncertain(u) => {
                let conf_str = format!("[p={:.2}]", u.confidence);
                let colored_conf = if u.confidence >= CONFIDENCE_THRESHOLD {
                    conf_str.green().to_string()
                } else if u.confidence >= 0.65 {
                    conf_str.yellow().to_string()
                } else {
                    conf_str.red().to_string()
                };
                println!("{}→ {:<12} {} {}", pad, name, colored_conf, u.type_name.dimmed());
            }
            other => println!("{}→ {:<12} {}", pad, name, other.as_display().dimmed()),
        }
    }
}
