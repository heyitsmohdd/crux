use std::collections::HashMap;
use std::fs;

use super::ast::*;
use super::parse_source;

#[derive(Debug, Clone)]
enum Value {
    Unit,
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
    Duration(String),
    List(Vec<Value>),
    Map(Vec<(String, Value)>),
    Record { name: String, fields: HashMap<String, Value> },
    Belief { value: Box<Value>, confidence: f64 },
    Option(Option<Box<Value>>),
    Result(Result<Box<Value>, Box<Value>>),
    Error { kind: String, message: String, retryable: bool },
    Provider(String),
}

impl Value {
    fn plain(&self) -> Value {
        match self {
            Value::Belief { value, .. } => (**value).clone(),
            other => other.clone(),
        }
    }

    fn confidence(&self) -> f64 {
        match self {
            Value::Belief { confidence, .. } => *confidence,
            _ => 1.0,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match self.plain() {
            Value::Bool(b) => Some(b),
            _ => None,
        }
    }

    fn as_int(&self) -> Option<i64> {
        match self.plain() {
            Value::Int(n) => Some(n),
            _ => None,
        }
    }

    fn as_float(&self) -> Option<f64> {
        match self.plain() {
            Value::Float(f) => Some(f),
            Value::Int(n) => Some(n as f64),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<String> {
        match self.plain() {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    fn display(&self) -> String {
        match self {
            Value::Unit => "()".into(),
            Value::Int(n) => n.to_string(),
            Value::Float(f) => f.to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Str(s) => format!("\"{s}\""),
            Value::Duration(d) => d.clone(),
            Value::List(items) => {
                let parts: Vec<String> = items.iter().map(Value::display).collect();
                format!("[{}]", parts.join(", "))
            }
            Value::Map(entries) => {
                let parts: Vec<String> = entries.iter().map(|(k, v)| format!("\"{k}\": {}", v.display())).collect();
                format!("{{{}}}", parts.join(", "))
            }
            Value::Record { name, fields } => {
                let mut parts: Vec<String> = fields.iter().map(|(k, v)| format!("{k}: {}", v.display())).collect();
                parts.sort();
                format!("{name} {{ {} }}", parts.join(", "))
            }
            Value::Belief { value, confidence } => format!("Belief({}, p={confidence:.2})", value.display()),
            Value::Option(Some(v)) => format!("Some({})", v.display()),
            Value::Option(None) => "None".into(),
            Value::Result(Ok(v)) => format!("Ok({})", v.display()),
            Value::Result(Err(e)) => format!("Err({})", e.display()),
            Value::Error { kind, message, .. } => format!("Error({kind}: {message})"),
            Value::Provider(name) => format!("{name}Provider"),
        }
    }
}

#[derive(Debug, Clone)]
struct RtError {
    kind: String,
    message: String,
    retryable: bool,
}

impl RtError {
    fn new(kind: &str, message: impl Into<String>, retryable: bool) -> Self {
        Self { kind: kind.into(), message: message.into(), retryable }
    }

    fn to_value(&self) -> Value {
        Value::Error {
            kind: self.kind.clone(),
            message: self.message.clone(),
            retryable: self.retryable,
        }
    }
}

impl From<Value> for RtError {
    fn from(value: Value) -> Self {
        match value.plain() {
            Value::Error { kind, message, retryable } => RtError { kind, message, retryable },
            other => RtError::new("runtime", format!("expected Error, got {}", other.display()), false),
        }
    }
}

#[derive(Debug, Clone, Default)]
struct BudgetState {
    tokens_limit: Option<i64>,
    calls_limit: Option<i64>,
    tokens_used: i64,
    calls_used: i64,
}

impl BudgetState {
    fn from_budget(budget: Option<&Budget>) -> Self {
        let mut state = BudgetState::default();
        if let Some(budget) = budget {
            if let Some(expr) = &budget.tokens {
                state.tokens_limit = eval_const_int(expr);
            }
            if let Some(expr) = &budget.calls {
                state.calls_limit = eval_const_int(expr);
            }
        }
        state
    }

    fn remaining_tokens(&self) -> Option<i64> {
        self.tokens_limit.map(|limit| (limit - self.tokens_used).max(0))
    }

    fn remaining_calls(&self) -> Option<i64> {
        self.calls_limit.map(|limit| (limit - self.calls_used).max(0))
    }

    fn reserve(&mut self, tokens: i64, calls: i64) -> Result<(), RtError> {
        if let Some(limit) = self.tokens_limit {
            if self.tokens_used + tokens > limit {
                return Err(RtError::new("budget_exceeded", format!("token budget {limit} exceeded before dispatch"), false));
            }
        }
        if let Some(limit) = self.calls_limit {
            if self.calls_used + calls > limit {
                return Err(RtError::new("budget_exceeded", format!("call budget {limit} exceeded before dispatch"), false));
            }
        }
        self.tokens_used += tokens;
        self.calls_used += calls;
        Ok(())
    }
}

fn eval_const_int(expr: &Expr) -> Option<i64> {
    match &expr.kind {
        ExprKind::Int(n) => Some(*n),
        _ => None,
    }
}

#[derive(Debug, Clone)]
struct Provider;

struct Runtime<'a> {
    program: &'a Program,
    providers: HashMap<String, Provider>,
    active_needs: Vec<Effect>,
    budget: BudgetState,
    trace: Vec<String>,
    seq: usize,
    test_mode: bool,
}

pub fn run_mock(source: &str) -> Result<String, String> {
    let program = parse_source(source).map_err(|e| format!("{}:{}: {}", e.span.line, e.span.col, e.message))?;
    let mut runtime = Runtime::new(&program);
    runtime.install_mock_providers();
    runtime.run_program()
}

pub fn run_tests(source: &str) -> Result<String, String> {
    let program = parse_source(source).map_err(|e| format!("{}:{}: {}", e.span.line, e.span.col, e.message))?;
    let mut runtime = Runtime::new(&program);
    runtime.run_tests()
}

impl<'a> Runtime<'a> {
    fn new(program: &'a Program) -> Self {
        Self {
            program,
            providers: HashMap::new(),
            active_needs: Vec::new(),
            budget: BudgetState::default(),
            trace: Vec::new(),
            seq: 0,
            test_mode: false,
        }
    }

    fn install_mock_providers(&mut self) {
        for slot in ["fs", "clock", "llm", "net"] {
            self.providers.insert(slot.into(), Provider);
        }
    }

    fn trace_event(&mut self, kind: &str, detail: &str) {
        self.seq += 1;
        let escaped = detail.replace('\\', "\\\\").replace('"', "\\\"");
        self.trace.push(format!("{{\"seq\":{},\"kind\":\"{}\",\"detail\":\"{}\"}}", self.seq, kind, escaped));
    }

    fn write_trace(&self) {
        let _ = fs::write("crux-trace.jsonl", self.trace.join("\n") + "\n");
    }

    fn run_program(&mut self) -> Result<String, String> {
        if self.program.runs.is_empty() {
            return Err("no `run` statements in program".into());
        }
        let runs = self.program.runs.clone();
        let mut last = Value::Unit;
        for run in &runs {
            match self.eval_run(run) {
                Ok(value) => {
                    last = value;
                    println!("  run {} -> {}", run.path.join("."), last.display());
                }
                Err(err) => {
                    self.trace_event("error", &format!("{}: {}", err.kind, err.message));
                    self.write_trace();
                    return Err(format!("{}: {} (trace written to crux-trace.jsonl)", err.kind, err.message));
                }
            }
        }
        Ok(format!("mock run passed: {}", last.display()))
    }

    fn eval_run(&mut self, run: &RunStmt) -> Result<Value, RtError> {
        if run.path.len() != 2 {
            return Err(RtError::new("runtime", "run requires Agent.intent", false));
        }
        let agent = self.program.agents.iter().find(|a| a.name == run.path[0]).cloned()
            .ok_or_else(|| RtError::new("runtime", format!("unknown agent `{}`", run.path[0]), false))?;
        let intent = agent.intents.iter().find(|i| i.name == run.path[1]).cloned()
            .ok_or_else(|| RtError::new("runtime", format!("unknown intent `{}.{}`", run.path[0], run.path[1]), false))?;
        let mut env = HashMap::new();
        for (arg, param) in run.args.iter().zip(intent.params.iter()) {
            let value = self.eval_expr(&arg.value, &mut env)?;
            env.insert(param.name.clone(), value);
        }
        self.call_intent(&agent.name, &intent, env)
    }

    fn run_tests(&mut self) -> Result<String, String> {
        if self.program.tests.is_empty() {
            return Err("no `test` declarations in program".into());
        }
        self.test_mode = true;
        let tests = self.program.tests.clone();
        let mut passed = 0;
        let mut failed = 0;
        for test in &tests {
            self.providers.clear();
            self.trace.clear();
            self.seq = 0;
            let mut env = HashMap::new();
            for binding in &test.with {
                let value = self.eval_expr(&binding.value, &mut env).map_err(|e| e.message)?;
                let _ = match value {
                    Value::Provider(kind) => kind,
                    _ => "unknown".into(),
                };
                self.providers.insert(binding.key.clone(), Provider);
            }
            self.active_needs.clear();
            self.budget = BudgetState::default();
            let result = self.eval_block(&test.body, &mut env);
            match result {
                Ok(_) => {
                    passed += 1;
                    println!("  PASS  {}", test.name);
                }
                Err(err) => {
                    failed += 1;
                    println!("  FAIL  {} — {}: {}", test.name, err.kind, err.message);
                }
            }
        }
        if failed > 0 {
            Err(format!("{failed} test(s) failed, {passed} passed"))
        } else {
            Ok(format!("{passed} test(s) passed"))
        }
    }

    fn call_intent(&mut self, agent_name: &str, intent: &IntentDecl, mut env: HashMap<String, Value>) -> Result<Value, RtError> {
        let parent_budget = self.budget.clone();
        let mut child = BudgetState::from_budget(intent.budget.as_ref());
        if let Some(parent_rem) = parent_budget.remaining_tokens() {
            child.tokens_limit = Some(child.tokens_limit.map_or(parent_rem, |c| c.min(parent_rem)));
        }
        if let Some(parent_rem) = parent_budget.remaining_calls() {
            child.calls_limit = Some(child.calls_limit.map_or(parent_rem, |c| c.min(parent_rem)));
        }
        self.budget = child;
        let parent_needs = self.active_needs.clone();
        self.active_needs = intent.needs.clone();
        self.trace_event("intent", &format!("{agent_name}.{}", intent.name));

        // Working memory defaults are available inside intents.
        if let Some(agent) = self.program.agents.iter().find(|a| a.name == agent_name).cloned() {
            for memory in &agent.memories {
                if memory.scope == "working" {
                    let value = if let Some(init) = &memory.init {
                        self.eval_expr(init, &mut env)?
                    } else {
                        self.default_for_type(&memory.ty)
                    };
                    env.insert(memory.name.clone(), value);
                }
            }
        }

        let result = match self.eval_block(&intent.body, &mut env) {
            Ok(BlockOutcome::Value(v)) => Ok(v),
            Ok(BlockOutcome::Return(v)) => Ok(v),
            Err(err) => Err(err),
        };

        let used = self.budget.clone();
        self.budget = parent_budget;
        self.budget.tokens_used += used.tokens_used;
        self.budget.calls_used += used.calls_used;
        self.active_needs = parent_needs;

        result.map(|value| match value {
            Value::Result(Ok(inner)) => *inner,
            other => other,
        })
    }

    fn eval_block(&mut self, block: &Block, env: &mut HashMap<String, Value>) -> Result<BlockOutcome, RtError> {
        for stmt in &block.stmts {
            if let Some(value) = self.eval_stmt(stmt, env)? {
                return Ok(BlockOutcome::Return(value));
            }
        }
        if let Some(tail) = &block.tail {
            let value = self.eval_expr(tail, env)?;
            Ok(BlockOutcome::Value(value))
        } else {
            Ok(BlockOutcome::Value(Value::Unit))
        }
    }

    fn eval_stmt(&mut self, stmt: &Stmt, env: &mut HashMap<String, Value>) -> Result<Option<Value>, RtError> {
        match &stmt.kind {
            StmtKind::Let { name, value, .. } => {
                let value = self.eval_expr(value, env)?;
                env.insert(name.clone(), value);
                Ok(None)
            }
            StmtKind::Assign { name, value } => {
                let value = self.eval_expr(value, env)?;
                env.insert(name.clone(), value);
                Ok(None)
            }
            StmtKind::Return(value) => {
                let value = match value {
                    Some(value) => self.eval_expr(value, env)?,
                    None => Value::Unit,
                };
                Ok(Some(value))
            }
            StmtKind::Ensure { cond, else_value } => {
                let cond_value = self.eval_expr(cond, env)?;
                let ok = cond_value.as_bool().unwrap_or(false);
                if !ok {
                    let err = if let Some(else_value) = else_value {
                        let value = self.eval_expr(else_value, env)?;
                        RtError::from(value)
                    } else {
                        RtError::new("assert", "ensure condition failed", false)
                    };
                    return Err(err);
                }
                Ok(None)
            }
            StmtKind::Expr(expr) => {
                self.eval_expr(expr, env)?;
                Ok(None)
            }
            StmtKind::If { cond, then_block, else_block } => {
                let cond_value = self.eval_expr(cond, env)?;
                if cond_value.as_bool().unwrap_or(false) {
                    match self.eval_block(then_block, env)? {
                        BlockOutcome::Return(v) => Ok(Some(v)),
                        BlockOutcome::Value(_) => Ok(None),
                    }
                } else if let Some(else_block) = else_block {
                    match self.eval_block(else_block, env)? {
                        BlockOutcome::Return(v) => Ok(Some(v)),
                        BlockOutcome::Value(_) => Ok(None),
                    }
                } else {
                    Ok(None)
                }
            }
            StmtKind::For { var, iter, body } => {
                let iter_value = self.eval_expr(iter, env)?.plain();
                if let Value::List(items) = iter_value {
                    for item in items {
                        env.insert(var.clone(), item);
                        if let BlockOutcome::Return(v) = self.eval_block(body, env)? {
                            return Ok(Some(v));
                        }
                    }
                }
                Ok(None)
            }
            StmtKind::While { cond, body } => {
                let mut guard = 0;
                while self.eval_expr(cond, env)?.as_bool().unwrap_or(false) {
                    guard += 1;
                    if guard > 10_000 {
                        return Err(RtError::new("runtime", "while loop iteration limit reached", false));
                    }
                    if let BlockOutcome::Return(v) = self.eval_block(body, env)? {
                        return Ok(Some(v));
                    }
                }
                Ok(None)
            }
            StmtKind::Parallel(stmts) => {
                for stmt in stmts {
                    if let Some(value) = self.eval_stmt(stmt, env)? {
                        return Ok(Some(value));
                    }
                }
                Ok(None)
            }
            StmtKind::Break | StmtKind::Continue => Ok(None),
        }
    }

    fn eval_expr(&mut self, expr: &Expr, env: &mut HashMap<String, Value>) -> Result<Value, RtError> {
        match &expr.kind {
            ExprKind::Str(s) => Ok(Value::Str(s.clone())),
            ExprKind::Int(n) => Ok(Value::Int(*n)),
            ExprKind::Float(f) => Ok(Value::Float(*f)),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Duration(d) => Ok(Value::Duration(d.clone())),
            ExprKind::Ident(name) => {
                if name == "None" {
                    return Ok(Value::Option(None));
                }
                if name == "()" {
                    return Ok(Value::Unit);
                }
                env.get(name).cloned().ok_or_else(|| RtError::new("runtime", format!("unknown variable `{name}`"), false))
            }
            ExprKind::List(items) => {
                let mut values = Vec::new();
                for item in items {
                    values.push(self.eval_expr(item, env)?);
                }
                Ok(Value::List(values))
            }
            ExprKind::Map(entries) => {
                let mut values = Vec::new();
                for (k, v) in entries {
                    let key = self.eval_expr(k, env)?.as_str().unwrap_or_default();
                    let value = self.eval_expr(v, env)?;
                    values.push((key, value));
                }
                Ok(Value::Map(values))
            }
            ExprKind::RecordLit { name, fields } => {
                let mut values = HashMap::new();
                for (field, value) in fields {
                    values.insert(field.clone(), self.eval_expr(value, env)?);
                }
                Ok(Value::Record { name: name.clone(), fields: values })
            }
            ExprKind::Call { callee, args } => self.eval_call(callee, args, expr.span, env),
            ExprKind::Field { target, name } => {
                let value = self.eval_expr(target, env)?;
                self.field_value(value, name)
            }
            ExprKind::Index { target, index } => {
                let target_value = self.eval_expr(target, env)?;
                let index_value = self.eval_expr(index, env)?;
                let idx = index_value.as_int().ok_or_else(|| RtError::new("bounds", "index must be Int", false))?;
                let belief = target_value.confidence();
                let is_belief = matches!(target_value, Value::Belief { .. });
                let plain = target_value.plain();
                let value = match plain {
                    Value::List(items) => {
                        if idx < 0 || idx as usize >= items.len() {
                            return Err(RtError::new("bounds", format!("index {idx} out of bounds for list of length {}", items.len()), false));
                        }
                        items[idx as usize].clone()
                    }
                    Value::Map(entries) => {
                        let key = index_value.as_str().unwrap_or_default();
                        entries.into_iter().find(|(k, _)| k == &key).map(|(_, v)| v)
                            .ok_or_else(|| RtError::new("bounds", format!("missing map key `{key}`"), false))?
                    }
                    other => return Err(RtError::new("bounds", format!("cannot index {}", other.display()), false)),
                };
                if is_belief {
                    Ok(Value::Belief { value: Box::new(value), confidence: belief })
                } else {
                    Ok(value)
                }
            }
            ExprKind::Binary { left, op, right } => {
                let l = self.eval_expr(left, env)?;
                let r = self.eval_expr(right, env)?;
                let belief = matches!(l, Value::Belief { .. }) || matches!(r, Value::Belief { .. });
                let confidence = l.confidence().min(r.confidence());
                let result = self.binary_op(&l.plain(), op, &r.plain())?;
                if belief {
                    Ok(Value::Belief { value: Box::new(result), confidence })
                } else {
                    Ok(result)
                }
            }
            ExprKind::Unary { op, expr: inner } => {
                let value = self.eval_expr(inner, env)?;
                let belief = matches!(value, Value::Belief { .. });
                let confidence = value.confidence();
                let result = match (op.as_str(), value.plain()) {
                    ("!", Value::Bool(b)) => Value::Bool(!b),
                    ("-", Value::Int(n)) => Value::Int(-n),
                    ("-", Value::Float(f)) => Value::Float(-f),
                    _ => return Err(RtError::new("runtime", format!("cannot apply `{op}`"), false)),
                };
                if belief {
                    Ok(Value::Belief { value: Box::new(result), confidence })
                } else {
                    Ok(result)
                }
            }
            ExprKind::Try(inner) => {
                let value = self.eval_expr(inner, env)?;
                match value.plain() {
                    Value::Result(Ok(v)) => Ok(*v),
                    Value::Result(Err(e)) => Err(RtError::from(*e)),
                    other => Err(RtError::new("runtime", format!("`?` expects Result, got {}", other.display()), false)),
                }
            }
            ExprKind::Ask { ty, args } => {
                self.check_provider("llm")?;
                for arg in args {
                    self.eval_expr(&arg.value, env)?;
                }
                self.budget.reserve(100, 1)?;
                self.trace_event("effect", "ask");
                let value = self.default_for_type(ty);
                Ok(Value::Result(Ok(Box::new(Value::Belief { value: Box::new(value), confidence: 0.9 }))))
            }
            ExprKind::If { cond, then_block, else_branch } => {
                let cond_value = self.eval_expr(cond, env)?;
                if cond_value.as_bool().unwrap_or(false) {
                    match self.eval_block(then_block, env)? {
                        BlockOutcome::Value(v) | BlockOutcome::Return(v) => Ok(v),
                    }
                } else if let Some(branch) = else_branch {
                    self.eval_expr(branch, env)
                } else {
                    Ok(Value::Unit)
                }
            }
            ExprKind::Match { value, arms } => {
                let subject = self.eval_expr(value, env)?;
                for arm in arms {
                    let mut arm_env = env.clone();
                    if self.match_pattern(&arm.pattern, &subject, &mut arm_env) {
                        if let Some(guard) = &arm.guard {
                            if !self.eval_expr(guard, &mut arm_env)?.as_bool().unwrap_or(false) {
                                continue;
                            }
                        }
                        return self.eval_expr(&arm.body, &mut arm_env);
                    }
                }
                Err(RtError::new("runtime", "no match arm matched", false))
            }
            ExprKind::Transaction(block) => {
                match self.eval_block(block, env) {
                    Ok(BlockOutcome::Value(v)) | Ok(BlockOutcome::Return(v)) => {
                        Ok(Value::Result(Ok(Box::new(v))))
                    }
                    Err(err) => Ok(Value::Result(Err(Box::new(err.to_value())))),
                }
            }
            ExprKind::Retry { args, body } => {
                let mut max = 3i64;
                for arg in args {
                    if arg.name.as_deref() == Some("max") {
                        if let Some(n) = self.eval_expr(&arg.value, env)?.as_int() {
                            max = n;
                        }
                    }
                }
                for _ in 0..max.max(1) {
                    match self.eval_block(body, env) {
                        Ok(BlockOutcome::Value(v)) | Ok(BlockOutcome::Return(v)) => {
                            return Ok(Value::Result(Ok(Box::new(v))));
                        }
                        Err(err) => return Ok(Value::Result(Err(Box::new(err.to_value())))),
                    }
                }
                Ok(Value::Result(Err(Box::new(Value::Error {
                    kind: "retry".into(),
                    message: "retry attempts exhausted".into(),
                    retryable: true,
                }))))
            }
            ExprKind::Block(block) => match self.eval_block(block, env)? {
                BlockOutcome::Value(v) | BlockOutcome::Return(v) => Ok(v),
            },
        }
    }

    fn eval_call(&mut self, callee: &Expr, args: &[Arg], span: Span, env: &mut HashMap<String, Value>) -> Result<Value, RtError> {
        if let ExprKind::Ident(name) = &callee.kind {
            match name.as_str() {
                "len" => {
                    let value = self.eval_expr(&args[0].value, env)?;
                    let belief = matches!(value, Value::Belief { .. });
                    let confidence = value.confidence();
                    let len = match value.plain() {
                        Value::Str(s) => s.chars().count() as i64,
                        Value::List(items) => items.len() as i64,
                        Value::Map(entries) => entries.len() as i64,
                        other => return Err(RtError::new("runtime", format!("len() cannot measure {}", other.display()), false)),
                    };
                    let result = Value::Int(len);
                    return Ok(if belief { Value::Belief { value: Box::new(result), confidence } } else { result });
                }
                "confidence" => {
                    let value = self.eval_expr(&args[0].value, env)?;
                    return Ok(Value::Float(value.confidence()));
                }
                "provenance" => {
                    let _ = self.eval_expr(&args[0].value, env)?;
                    return Ok(Value::List(Vec::new()));
                }
                "confident" => {
                    let cond = self.eval_expr(&args[0].value, env)?;
                    let min = args.get(1).and_then(|a| self.eval_expr(&a.value, env).ok()).and_then(|v| v.as_float()).unwrap_or(0.0);
                    let value = cond.as_bool().unwrap_or(false);
                    return Ok(Value::Bool(value && cond.confidence() >= min));
                }
                "checked" => {
                    let value = self.eval_expr(&args[0].value, env)?;
                    let min = args.get(1).and_then(|a| self.eval_expr(&a.value, env).ok()).and_then(|v| v.as_float()).unwrap_or(0.0);
                    if value.confidence() >= min {
                        return Ok(Value::Option(Some(Box::new(value.plain()))));
                    }
                    return Ok(Value::Option(None));
                }
                "support" => {
                    let a = self.eval_expr(&args[0].value, env)?;
                    let b = self.eval_expr(&args[1].value, env)?;
                    let p = 1.0 - (1.0 - a.confidence()) * (1.0 - b.confidence());
                    let value = a.as_bool().unwrap_or(false) || b.as_bool().unwrap_or(false);
                    return Ok(Value::Belief { value: Box::new(Value::Bool(value)), confidence: p });
                }
                "error" => {
                    let kind = args.first().and_then(|a| self.eval_expr(&a.value, env).ok()).and_then(|v| v.as_str()).unwrap_or_else(|| "error".into());
                    let message = args.get(1).and_then(|a| self.eval_expr(&a.value, env).ok()).and_then(|v| v.as_str()).unwrap_or_default();
                    let retryable = args.get(2).and_then(|a| self.eval_expr(&a.value, env).ok()).and_then(|v| v.as_bool()).unwrap_or(false);
                    return Ok(Value::Error { kind, message, retryable });
                }
                "fail" => {
                    let message = args.first().and_then(|a| self.eval_expr(&a.value, env).ok()).and_then(|v| v.as_str()).unwrap_or_else(|| "assertion failed".into());
                    return Ok(Value::Error { kind: "assert".into(), message, retryable: false });
                }
                "Ok" => {
                    let value = self.eval_expr(&args[0].value, env)?;
                    return Ok(Value::Result(Ok(Box::new(value))));
                }
                "Err" => {
                    let value = self.eval_expr(&args[0].value, env)?;
                    return Ok(Value::Result(Err(Box::new(value))));
                }
                "Some" => {
                    let value = self.eval_expr(&args[0].value, env)?;
                    return Ok(Value::Option(Some(Box::new(value))));
                }
                "now" => {
                    self.check_provider("clock")?;
                    self.budget.reserve(1, 1)?;
                    return Ok(Value::Result(Ok(Box::new(Value::Belief { value: Box::new(Value::Int(0)), confidence: 1.0 }))));
                }
                "sleep" => {
                    self.check_provider("clock")?;
                    let _ = self.eval_expr(&args[0].value, env)?;
                    return Ok(Value::Result(Ok(Box::new(Value::Unit))));
                }
                "mem_fs" => return Ok(Value::Provider("fs".into())),
                "fixed_clock" => return Ok(Value::Provider("clock".into())),
                "deny_net" | "fixture_net" => return Ok(Value::Provider("net".into())),
                "scripted_llm" => return Ok(Value::Provider("llm".into())),
                "fixture_mcp" => return Ok(Value::Provider("mcp".into())),
                _ => {}
            }

            if let Some(tool) = self.program.tools.iter().find(|t| t.name == *name).cloned() {
                let mut values = Vec::new();
                for arg in args {
                    values.push(self.eval_expr(&arg.value, env)?);
                }
                return self.call_tool(&tool, values, span);
            }

            if let Some(fun) = self.program.fns.iter().find(|f| f.name == *name).cloned() {
                let mut call_env = HashMap::new();
                for (arg, param) in args.iter().zip(fun.params.iter()) {
                    let value = self.eval_expr(&arg.value, env)?;
                    call_env.insert(param.name.clone(), value);
                }
                let parent_needs = self.active_needs.clone();
                self.active_needs = fun.needs.clone();
                let result = match self.eval_block(&fun.body, &mut call_env) {
                    Ok(BlockOutcome::Value(v)) | Ok(BlockOutcome::Return(v)) => Ok(v),
                    Err(err) => Err(err),
                };
                self.active_needs = parent_needs;
                return result;
            }

            return Err(RtError::new("runtime", format!("unknown function or tool `{name}`"), false));
        }

        if let ExprKind::Field { target, name } = &callee.kind {
            if let ExprKind::Ident(agent_name) = &target.kind {
                if agent_name == "memory" {
                    for arg in args {
                        self.eval_expr(&arg.value, env)?;
                    }
                    return match name.as_str() {
                        "get" => Ok(Value::Result(Ok(Box::new(Value::Option(None))))),
                        "put" | "append" => Ok(Value::Result(Ok(Box::new(Value::Unit)))),
                        "read" => Ok(Value::Result(Ok(Box::new(Value::List(Vec::new()))))),
                        _ => Err(RtError::new("runtime", format!("unknown memory operation `memory.{name}`"), false)),
                    };
                }
                if let Some(agent) = self.program.agents.iter().find(|a| a.name == *agent_name).cloned() {
                    if let Some(intent) = agent.intents.iter().find(|i| i.name == *name).cloned() {
                        let mut call_env = HashMap::new();
                        for (arg, param) in args.iter().zip(intent.params.iter()) {
                            let value = self.eval_expr(&arg.value, env)?;
                            call_env.insert(param.name.clone(), value);
                        }
                        return match self.call_intent(agent_name, &intent, call_env) {
                            Ok(value) => Ok(Value::Result(Ok(Box::new(value)))),
                            Err(err) => Ok(Value::Result(Err(Box::new(err.to_value())))),
                        };
                    }
                }
            }
            let target_value = self.eval_expr(target, env)?;
            if let Value::Map(entries) = target_value.plain() {
                let key = args.first().and_then(|a| self.eval_expr(&a.value, env).ok()).and_then(|v| v.as_str()).unwrap_or_default();
                return match name.as_str() {
                    "get" => Ok(Value::Option(entries.into_iter().find(|(k, _)| k == &key).map(|(_, v)| Box::new(v)))),
                    "has" => Ok(Value::Bool(entries.iter().any(|(k, _)| k == &key))),
                    _ => Err(RtError::new("runtime", format!("unknown map method `{name}`"), false)),
                };
            }
        }

        Err(RtError::new("runtime", "expression is not callable", false))
    }

    fn call_tool(&mut self, tool: &ToolDecl, args: Vec<Value>, span: Span) -> Result<Value, RtError> {
        if !self.test_mode && !tool.needs.iter().all(|need| self.active_needs.iter().any(|held| held.covers(need))) {
            return Err(RtError::new("effect_denied", format!("tool `{}` needs effects not held by caller", tool.name), false));
        }
        for effect in &tool.needs {
            let slot = if effect.kind == EffectKind::Mcp {
                format!("mcp({})", effect.pattern.clone().unwrap_or_default())
            } else {
                effect.kind.slot().to_string()
            };
            self.check_provider(&slot)?;
        }
        self.budget.reserve(100, 1)?;
        self.trace_event("effect", &format!("tool:{}", tool.name));

        let input_confidence = args.iter().map(Value::confidence).fold(1.0_f64, f64::min);
        let confidence = (input_confidence * tool.quality.unwrap_or(1.0)).clamp(0.0, 1.0);
        let value = self.mock_tool_value(tool, &args);
        let _ = span;
        Ok(Value::Result(Ok(Box::new(Value::Belief { value: Box::new(value), confidence }))))
    }

    fn mock_tool_value(&mut self, tool: &ToolDecl, args: &[Value]) -> Value {
        match tool.name.as_str() {
            "echo" => args.first().cloned().unwrap_or(Value::Str("echo".into())),
            "search" => {
                let record_name = match &tool.ret {
                    Type::Named { name, args } if name == "List" => match args.first() {
                        Some(Type::Named { name, .. }) => name.clone(),
                        _ => "SearchResult".into(),
                    },
                    Type::Named { name, .. } => name.clone(),
                    _ => "SearchResult".into(),
                };
                let item = self.default_record(&record_name, Some(&tool.name));
                if matches!(tool.ret, Type::Named { ref name, .. } if name == "List") {
                    Value::List(vec![item])
                } else {
                    item
                }
            }
            "list_items" => {
                let record_name = match &tool.ret {
                    Type::Named { name, args } if name == "List" => match args.first() {
                        Some(Type::Named { name, .. }) => name.clone(),
                        _ => "Item".into(),
                    },
                    _ => "Item".into(),
                };
                let item = self.default_record(&record_name, Some(&tool.name));
                if matches!(tool.ret, Type::Named { ref name, .. } if name == "List") {
                    Value::List(vec![item])
                } else {
                    item
                }
            }
            "read_url" => {
                if let Type::Named { name, .. } = &tool.ret {
                    self.default_record(name, Some("page"))
                } else {
                    Value::Str("mock page content".into())
                }
            }
            "summarize" => {
                if let Type::Named { name, .. } = &tool.ret {
                    self.default_record(name, Some("summary"))
                } else {
                    Value::Str("mock summary".into())
                }
            }
            _ => self.default_for_type(&tool.ret),
        }
    }

    fn default_record(&mut self, name: &str, hint: Option<&str>) -> Value {
        let mut fields = HashMap::new();
        if let Some(record) = self.program.records.iter().find(|r| r.name == name).cloned() {
            for field in &record.fields {
                let value = match field.name.as_str() {
                    "url" => Value::Str("https://api.example.com/result".into()),
                    "content" => Value::Str("mock page content".into()),
                    "text" => Value::Str("mock summary".into()),
                    "title" => Value::Str("Mock result".into()),
                    "snippet" => Value::Str("mock snippet".into()),
                    _ => {
                        if let Some(hint) = hint {
                            let _ = hint;
                        }
                        self.default_for_type(&field.ty)
                    }
                };
                fields.insert(field.name.clone(), value);
            }
        }
        Value::Record { name: name.into(), fields }
    }

    fn default_for_type(&mut self, ty: &Type) -> Value {
        match ty {
            Type::Unit => Value::Unit,
            Type::Refinement { base, .. } => self.default_for_type(base),
            Type::Named { name, args } => match name.as_str() {
                "Int" => Value::Int(0),
                "Float" => Value::Float(0.0),
                "Bool" => Value::Bool(false),
                "Str" => Value::Str("mock".into()),
                "Duration" => Value::Duration("0s".into()),
                "List" => Value::List(Vec::new()),
                "Map" => Value::Map(Vec::new()),
                "Option" => Value::Option(None),
                "Belief" | "Uncertain" => {
                    let inner = args.first().map(|t| self.default_for_type(t)).unwrap_or(Value::Unit);
                    Value::Belief { value: Box::new(inner), confidence: 0.9 }
                }
                "Result" => {
                    let ok = args.first().map(|t| self.default_for_type(t)).unwrap_or(Value::Unit);
                    Value::Result(Ok(Box::new(ok)))
                }
                _ => self.default_record(name, None),
            },
        }
    }

    fn check_provider(&self, slot: &str) -> Result<(), RtError> {
        if self.providers.contains_key(slot) {
            return Ok(());
        }
        // Mock runs install the four broad slots; an MCP slot is only available
        // when explicitly provided (test) or via the mock set.
        Err(RtError::new("provider", format!("no provider bound for `{slot}`"), false))
    }

    fn field_value(&self, value: Value, name: &str) -> Result<Value, RtError> {
        match value {
            Value::Belief { value, confidence } => match name {
                "value" => Ok(*value),
                "confidence" => Ok(Value::Float(confidence)),
                "provenance" => Ok(Value::List(Vec::new())),
                _ => {
                    let field = self.field_value(*value, name)?;
                    Ok(Value::Belief { value: Box::new(field), confidence })
                }
            },
            Value::Record { fields, .. } => fields.get(name).cloned().ok_or_else(|| RtError::new("runtime", format!("record has no field `{name}`"), false)),
            Value::Error { kind, message, retryable } => match name {
                "kind" => Ok(Value::Str(kind)),
                "message" => Ok(Value::Str(message)),
                "retryable" => Ok(Value::Bool(retryable)),
                "detail" => Ok(Value::Option(None)),
                _ => Err(RtError::new("runtime", format!("Error has no field `{name}`"), false)),
            },
            other => Err(RtError::new("runtime", format!("cannot access field `{name}` on {}", other.display()), false)),
        }
    }

    fn binary_op(&self, left: &Value, op: &str, right: &Value) -> Result<Value, RtError> {
        match op {
            "&&" => Ok(Value::Bool(left.as_bool().unwrap_or(false) && right.as_bool().unwrap_or(false))),
            "||" => Ok(Value::Bool(left.as_bool().unwrap_or(false) || right.as_bool().unwrap_or(false))),
            "==" => Ok(Value::Bool(self.values_equal(left, right))),
            "!=" => Ok(Value::Bool(!self.values_equal(left, right))),
            "<" | "<=" | ">" | ">=" => {
                let (a, b) = if let (Some(a), Some(b)) = (left.as_float(), right.as_float()) {
                    (a, b)
                } else if let (Some(a), Some(b)) = (left.as_str(), right.as_str()) {
                    return Ok(Value::Bool(match op {
                        "<" => a < b,
                        "<=" => a <= b,
                        ">" => a > b,
                        _ => a >= b,
                    }));
                } else {
                    return Err(RtError::new("runtime", "comparison operands are not comparable", false));
                };
                Ok(Value::Bool(match op {
                    "<" => a < b,
                    "<=" => a <= b,
                    ">" => a > b,
                    _ => a >= b,
                }))
            }
            "+" | "-" | "*" | "/" | "%" => {
                if let (Some(a), Some(b)) = (left.as_str(), right.as_str()) {
                    if op == "+" {
                        return Ok(Value::Str(format!("{a}{b}")));
                    }
                }
                if matches!(left, Value::Float(_)) || matches!(right, Value::Float(_)) {
                    let a = left.as_float().unwrap_or(0.0);
                    let b = right.as_float().unwrap_or(0.0);
                    let result = match op {
                        "+" => a + b,
                        "-" => a - b,
                        "*" => a * b,
                        "/" => {
                            if b == 0.0 { return Err(RtError::new("arithmetic", "division by zero", false)); }
                            a / b
                        }
                        _ => return Err(RtError::new("arithmetic", "remainder not supported for Float", false)),
                    };
                    return Ok(Value::Float(result));
                }
                let a = left.as_int().unwrap_or(0);
                let b = right.as_int().unwrap_or(0);
                let result = match op {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    "/" => {
                        if b == 0 { return Err(RtError::new("arithmetic", "division by zero", false)); }
                        a / b
                    }
                    _ => {
                        if b == 0 { return Err(RtError::new("arithmetic", "remainder by zero", false)); }
                        a % b
                    }
                };
                Ok(Value::Int(result))
            }
            _ => Err(RtError::new("runtime", format!("unknown operator `{op}`"), false)),
        }
    }

    fn values_equal(&self, left: &Value, right: &Value) -> bool {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Float(a), Value::Float(b)) => a == b,
            (Value::Int(a), Value::Float(b)) | (Value::Float(b), Value::Int(a)) => *a as f64 == *b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Duration(a), Value::Duration(b)) => a == b,
            _ => false,
        }
    }

    fn match_pattern(&self, pattern: &str, value: &Value, env: &mut HashMap<String, Value>) -> bool {
        let plain = value.plain();
        if pattern == "_" {
            return true;
        }
        if let Some(inner) = pattern.strip_prefix("Some(").and_then(|p| p.strip_suffix(')')) {
            if let Value::Option(Some(v)) = plain {
                env.insert(inner.to_string(), *v);
                return true;
            }
            return false;
        }
        if pattern == "None" {
            return matches!(plain, Value::Option(None));
        }
        if let Some(inner) = pattern.strip_prefix("Ok(").and_then(|p| p.strip_suffix(')')) {
            if let Value::Result(Ok(v)) = plain {
                env.insert(inner.to_string(), *v);
                return true;
            }
            return false;
        }
        if let Some(inner) = pattern.strip_prefix("Err(").and_then(|p| p.strip_suffix(')')) {
            if let Value::Result(Err(v)) = plain {
                env.insert(inner.to_string(), *v);
                return true;
            }
            return false;
        }
        match plain {
            Value::Str(s) => pattern.trim_matches('"') == s,
            Value::Int(n) => pattern.parse::<i64>().map(|p| p == n).unwrap_or(false),
            Value::Bool(b) => pattern == b.to_string(),
            _ => false,
        }
    }
}

enum BlockOutcome {
    Value(Value),
    Return(Value),
}
