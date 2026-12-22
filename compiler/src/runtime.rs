use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use colored::Colorize;
use thiserror::Error;
use crate::backend::ToolBackend;
use crate::nodes::*;

const CONFIDENCE_THRESHOLD: f64 = 0.80;

#[derive(Error, Debug)]
#[error("Runtime error: {0}")]
pub struct RuntimeError(pub String);

#[derive(Debug)]
struct BranchOutcome {
    value: Value,
    tokens_used: u32,
    trace: Vec<serde_json::Value>,
    budget_error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UncertainValue {
    pub value: Value,
    pub confidence: f64,
    pub type_name: String,
    pub schema_score: f64,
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

fn json_to_value(json: serde_json::Value, func: &str) -> (Value, String) {
    let type_name = match func {
        "search"                   => "Result[]",
        "read_url"                 => "Page",
        "summarize"                => "Summary",
        "write_file" | "deploy"    => "bool",
        "http_get" | "http_post"   => "Response",
        "classify"                 => "Label",
        "extract"                  => "str[]",
        _                          => "unknown",
    };

    let value = match json {
        serde_json::Value::Bool(b)   => Value::Bool(b),
        serde_json::Value::Number(n) => Value::Num(n.as_f64().unwrap_or(0.0)),
        serde_json::Value::String(s) => Value::Str(s),
        serde_json::Value::Array(items) => {
            let vals = items.into_iter().map(|v| match v {
                serde_json::Value::String(s) => Value::Str(s),
                serde_json::Value::Object(m) => {
                    let map = m.into_iter()
                        .map(|(k, v)| (k, Value::Str(v.to_string().trim_matches('"').to_string())))
                        .collect();
                    Value::Map(map)
                }
                other => Value::Str(other.to_string()),
            }).collect();
            Value::List(vals)
        }
        serde_json::Value::Object(m) => {
            let map = m.into_iter()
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
    backend: Arc<dyn ToolBackend>,
    allowed_tools: HashSet<String>,
    trace: Vec<serde_json::Value>,
    budget_exceeded: Option<String>,
}

impl Runtime {
    pub fn new(program: &Program, backend: Arc<dyn ToolBackend>) -> Self {
        Self {
            agents: program.agents.iter().map(|a| (a.name.clone(), a.clone())).collect(),
            tokens_used: 0,
            current_budget: None,
            working_memory: HashMap::new(),
            backend,
            allowed_tools: HashSet::new(),
            trace: Vec::new(),
            budget_exceeded: None,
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
        self.trace.clear();
        self.budget_exceeded = None;

        let agent_name = run_stmt.agent.clone();
        let mut env: HashMap<String, Value> = self.working_memory
            .get(&agent_name)
            .cloned()
            .unwrap_or_default();

        if !env.is_empty() {
            println!("  {}", format!("working memory: {} var(s) restored", env.len()).dimmed());
        }

        let args: Vec<Value> = run_stmt.args.iter().map(|a| self.eval_expr(a, &env, &[])).collect();
        let result = match self.execute_intent(&intent, &agent.capabilities, &args, &mut env, None) {
            Ok(result) => result,
            Err(e) => {
                self.write_error_trace(&run_stmt.agent, &run_stmt.intent_desc, &e.to_string());
                return Err(e);
            }
        };

        let agent_decl = self.agents.get(&agent_name).cloned();
        if let Some(decl) = agent_decl {
            let working_names: Vec<String> = decl.memories.iter()
                .filter(|m| m.scope == "working")
                .map(|m| m.name.clone())
                .collect();
            let mem = self.working_memory.entry(agent_name.clone()).or_default();
            for key in &working_names {
                if let Some(val) = env.get(key) {
                    mem.insert(key.clone(), val.clone());
                }
            }
        }

        println!("\n  {}", "RESULT".bold());
        self.print_result(&result);
        println!("\n  {}", format!("tokens used: ~{}", self.tokens_used).dimmed());

        self.write_trace(&run_stmt.agent, &run_stmt.intent_desc, &result);
        Ok(())
    }

    fn write_trace(&self, agent: &str, intent: &str, result: &Value) {
        let result_confidence = match result {
            Value::Uncertain(u) => u.confidence,
            _ => 1.0,
        };
        let trace_doc = serde_json::json!({
            "agent": agent,
            "intent": intent,
            "steps": self.trace,
            "result_confidence": result_confidence,
            "tokens_used": self.tokens_used,
            "budget": self.current_budget,
        });
        if let Ok(json) = serde_json::to_string_pretty(&trace_doc) {
            if std::fs::write("crux-trace.json", json).is_ok() {
                println!("  {}", "trace → crux-trace.json".dimmed());
            }
        }
    }

    fn write_error_trace(&self, agent: &str, intent: &str, error: &str) {
        let trace_doc = serde_json::json!({
            "agent": agent,
            "intent": intent,
            "steps": self.trace,
            "error": error,
            "tokens_used": self.tokens_used,
            "budget": self.current_budget,
        });
        if let Ok(json) = serde_json::to_string_pretty(&trace_doc) {
            if std::fs::write("crux-trace.json", json).is_ok() {
                println!("  {}", "trace → crux-trace.json".dimmed());
            }
        }
    }

    fn execute_intent(
        &mut self,
        intent: &IntentDecl,
        agent_caps: &[String],
        args: &[Value],
        env: &mut HashMap<String, Value>,
        parent_allowed: Option<&HashSet<String>>,
    ) -> Result<Value, RuntimeError> {
        let mut allowed: HashSet<String> = if intent.using.is_empty() {
            agent_caps.iter().cloned().collect()
        } else {
            intent.using.iter().cloned().collect()
        };
        // Authority attenuation: a callee can never use more than the caller holds.
        if let Some(parent) = parent_allowed {
            allowed.retain(|tool| parent.contains(tool));
        }
        self.allowed_tools = allowed;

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
                    if let Some(msg) = self.budget_exceeded.clone() {
                        return Err(RuntimeError(msg));
                    }
                    self.print_step(name, &value, 2);
                    if let Value::Uncertain(u) = &value {
                        self.trace.push(serde_json::json!({
                            "name": name,
                            "confidence": u.confidence,
                            "schema_score": u.schema_score,
                            "type": u.type_name,
                        }));
                    }
                    env.insert(name.clone(), value);
                }
                Step::Parallel(substeps) => {
                    result = self.run_parallel(substeps, env, args);
                    if let Some(msg) = self.budget_exceeded.clone() {
                        return Err(RuntimeError(msg));
                    }
                }
                Step::Transaction(substeps) => {
                    result = self.run_transaction(substeps, env, args);
                    if let Some(msg) = self.budget_exceeded.clone() {
                        return Err(RuntimeError(msg));
                    }
                }
                Step::Return(expr, _) => {
                    result = self.eval_expr(expr, env, args);
                    if let Some(msg) = self.budget_exceeded.clone() {
                        return Err(RuntimeError(msg));
                    }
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

        let shared_results: Arc<Mutex<HashMap<String, BranchOutcome>>> = Arc::new(Mutex::new(HashMap::new()));
        let env_snapshot = env.clone();
        let args_owned = args.to_vec();
        let agents_clone = self.agents.clone();
        let backend_ref = Arc::clone(&self.backend);
        let allowed_tools_clone = self.allowed_tools.clone();
        let parent_tokens = self.tokens_used;
        let parent_budget = self.current_budget;

        std::thread::scope(|scope| {
            for substep in substeps {
                if let Step::Assign { name, expr, .. } = substep {
                    let env_clone = env_snapshot.clone();
                    let args_clone = args_owned.clone();
                    let results_ref = Arc::clone(&shared_results);
                    let name_clone = name.clone();
                    let expr_clone = expr.clone();
                    let agents_ref = agents_clone.clone();
                    let backend_clone = Arc::clone(&backend_ref);
                    let tools_clone = allowed_tools_clone.clone();
                    scope.spawn(move || {
                        let mut mini_rt = Runtime {
                            agents: agents_ref,
                            tokens_used: parent_tokens,
                            current_budget: parent_budget,
                            working_memory: HashMap::new(),
                            backend: backend_clone,
                            allowed_tools: tools_clone,
                            trace: Vec::new(),
                            budget_exceeded: None,
                        };
                        let val = mini_rt.eval_expr(&expr_clone, &env_clone, &args_clone);
                        let outcome = BranchOutcome {
                            value: val,
                            tokens_used: mini_rt.tokens_used.saturating_sub(parent_tokens),
                            trace: mini_rt.trace,
                            budget_error: mini_rt.budget_exceeded,
                        };
                        results_ref.lock().unwrap().insert(name_clone, outcome);
                    });
                }
            }
        });

        let mut outcomes = Arc::try_unwrap(shared_results).unwrap().into_inner().unwrap();

        // Aggregate tokens from all branches and enforce the hard budget.
        for outcome in outcomes.values() {
            self.tokens_used += outcome.tokens_used;
            self.trace.extend(outcome.trace.iter().cloned());
            if self.budget_exceeded.is_none() {
                if let Some(err) = &outcome.budget_error {
                    self.budget_exceeded = Some(err.clone());
                }
            }
        }
        if self.budget_exceeded.is_none() {
            if let Some(budget) = self.current_budget {
                if self.tokens_used > budget {
                    self.budget_exceeded = Some(format!(
                        "token budget exceeded (~{} of {} tokens used) across parallel branches",
                        self.tokens_used, budget
                    ));
                }
            }
        }

        // Consistency scoring: mean schema_score across all parallel Uncertain results.
        // When one source is incomplete, all sources get penalized — we can't trust
        // consensus built on unreliable inputs.
        let schema_scores: Vec<f64> = outcomes.values()
            .filter_map(|o| if let Value::Uncertain(u) = &o.value { Some(u.schema_score) } else { None })
            .collect();

        let consistency_score = if schema_scores.len() > 1 {
            let mean = schema_scores.iter().sum::<f64>() / schema_scores.len() as f64;
            (mean * 1000.0).round() / 1000.0
        } else {
            1.0
        };

        if consistency_score < 0.99 && schema_scores.len() > 1 {
            println!("  {}",
                format!("⟳ parallel consistency: {:.0}% — source quality diverged, propagating penalty",
                    consistency_score * 100.0).yellow());
            for outcome in outcomes.values_mut() {
                if let Value::Uncertain(u) = &mut outcome.value {
                    u.confidence = ((u.confidence * consistency_score) * 1000.0).round() / 1000.0;
                }
            }
        }

        let parallel_trace: Vec<serde_json::Value> = substeps.iter()
            .filter_map(|s| if let Step::Assign { name, .. } = s { outcomes.get(name) } else { None })
            .filter_map(|o| if let Value::Uncertain(u) = &o.value {
                Some(serde_json::json!({
                    "confidence": u.confidence,
                    "schema_score": u.schema_score,
                    "type": u.type_name,
                }))
            } else { None })
            .collect();
        self.trace.push(serde_json::json!({
            "parallel": parallel_trace,
            "consistency_score": consistency_score,
        }));

        let mut last = Value::Null;
        for substep in substeps {
            if let Step::Assign { name, .. } = substep {
                if let Some(outcome) = outcomes.get(name) {
                    self.print_step(name, &outcome.value, 4);
                    env.insert(name.clone(), outcome.value.clone());
                    last = outcome.value.clone();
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
                if self.budget_exceeded.is_some() {
                    failed = true;
                    break;
                }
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
                                schema_score: u.schema_score,
                            }))
                        }
                        other => Value::Uncertain(Box::new(UncertainValue {
                            value: other,
                            confidence: u.confidence,
                            type_name: u.type_name,
                            schema_score: u.schema_score,
                        })),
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
                            schema_score: u.schema_score,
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
            Expr::AgentCall { agent, intent, args: call_args } => {
                let evaled: Vec<Value> = call_args.iter()
                    .map(|a| self.eval_expr(a, env, args))
                    .collect();
                self.eval_agent_call(agent, intent, &evaled)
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

    fn eval_agent_call(&mut self, agent_name: &str, intent_desc: &str, call_args: &[Value]) -> Value {
        let agent = match self.agents.get(agent_name).cloned() {
            Some(a) => a,
            None => {
                eprintln!("  {} unknown agent '{agent_name}'", "⚠ call error:".red());
                return Value::Null;
            }
        };
        let intent = match agent.intents.iter().find(|i| i.description == intent_desc).cloned() {
            Some(i) => i,
            None => {
                eprintln!("  {} intent \"{intent_desc}\" not found in {agent_name}", "⚠ call error:".red());
                return Value::Null;
            }
        };

        println!("\n  {} {}.\"{intent_desc}\"", "⤷ calling".blue().bold(), agent_name.bold().blue());

        let mut sub_env: HashMap<String, Value> = self.working_memory
            .get(agent_name)
            .cloned()
            .unwrap_or_default();

        let saved_tools = self.allowed_tools.clone();
        let saved_budget = self.current_budget;
        if let Some(callee_budget) = intent.budget_tokens {
            let callee_limit = self.tokens_used.saturating_add(callee_budget);
            self.current_budget = Some(match saved_budget {
                Some(parent_limit) => parent_limit.min(callee_limit),
                None => callee_limit,
            });
        }

        let outcome = self.execute_intent(
            &intent,
            &agent.capabilities,
            call_args,
            &mut sub_env,
            Some(&saved_tools),
        );
        self.allowed_tools = saved_tools;
        self.current_budget = saved_budget;

        match outcome {
            Ok(result) => {
                let working_names: Vec<String> = agent.memories.iter()
                    .filter(|m| m.scope == "working")
                    .map(|m| m.name.clone())
                    .collect();
                let mem = self.working_memory.entry(agent_name.to_string()).or_default();
                for key in &working_names {
                    if let Some(val) = sub_env.get(key) {
                        mem.insert(key.clone(), val.clone());
                    }
                }
                println!("  {} {}.\"{intent_desc}\"", "⤷ returned".blue(), agent_name.blue());
                result
            }
            Err(e) => {
                if self.budget_exceeded.is_none() {
                    eprintln!("  {} {e}", "⚠ agent call failed:".red());
                }
                Value::Null
            }
        }
    }

    fn eval_call(&mut self, func: &str, args: &[Value]) -> Value {
        if !self.allowed_tools.contains(func) {
            eprintln!("  {} '{}' blocked — not in the active capability set",
                "✗ capability:".red().bold(), func);
            self.trace.push(serde_json::json!({ "capability_violation": func }));
            return Value::Uncertain(Box::new(UncertainValue {
                value: Value::Null,
                confidence: 0.0,
                type_name: "blocked".into(),
                schema_score: 0.0,
            }));
        }

        if let Some(budget) = self.current_budget {
            if self.tokens_used >= budget {
                self.budget_exceeded = Some(format!(
                    "token budget exceeded ({} of {} tokens used) before calling '{func}'",
                    self.tokens_used, budget
                ));
                return Value::Uncertain(Box::new(UncertainValue {
                    value: Value::Null,
                    confidence: 0.0,
                    type_name: "budget".into(),
                    schema_score: 0.0,
                }));
            }
        }

        let raw: Vec<String> = args.iter().map(|a| match a {
            Value::Uncertain(u) => u.value.as_display(),
            other => other.as_display(),
        }).collect();

        let arg_conf = args.iter().fold(1.0f64, |acc, a| match a {
            Value::Uncertain(u) => acc * u.confidence,
            _ => acc,
        });

        let uncertain = match self.backend.call(func, &raw) {
            Ok(response) => {
                self.tokens_used += response.tokens_used;
                if response.schema_score < 0.99 {
                    println!("  {} {func}() schema {:.0}% — missing/null fields reduce confidence",
                        "⚠ partial:".yellow(),
                        response.schema_score * 100.0);
                }
                let (value, type_name) = json_to_value(response.value, func);
                UncertainValue { value, confidence: response.confidence, type_name, schema_score: response.schema_score }
            }
            Err(e) => {
                eprintln!("  {} {func}(): {e}", "⚠ backend error:".red());
                UncertainValue { value: Value::Null, confidence: 0.0, type_name: "unknown".into(), schema_score: 0.0 }
            }
        };

        if let Some(budget) = self.current_budget {
            if self.tokens_used > budget {
                self.budget_exceeded = Some(format!(
                    "token budget exceeded (~{} of {} tokens used) while calling '{func}'",
                    self.tokens_used, budget
                ));
                return Value::Uncertain(Box::new(UncertainValue {
                    value: Value::Null,
                    confidence: 0.0,
                    type_name: "budget".into(),
                    schema_score: 0.0,
                }));
            }
        }

        let final_conf = (uncertain.confidence * arg_conf * 1000.0).round() / 1000.0;
        Value::Uncertain(Box::new(UncertainValue { confidence: final_conf, ..uncertain }))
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
                if u.schema_score < 0.99 {
                    println!("  schema     : {}", format!("{:.0}% complete — missing fields reduced confidence", u.schema_score * 100.0).yellow());
                }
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
                let schema_tag = if u.schema_score < 0.99 {
                    format!(" {}", format!("[schema:{:.0}%]", u.schema_score * 100.0).red())
                } else {
                    String::new()
                };
                println!("{}→ {:<12} {}{} {}", pad, name, colored_conf, schema_tag, u.type_name.dimmed());
            }
            other => println!("{}→ {:<12} {}", pad, name, other.as_display().dimmed()),
        }
    }
}
