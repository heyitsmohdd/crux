use std::collections::{HashMap, HashSet};

use super::ast::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    fn label(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    pub span: Span,
    pub help: Option<String>,
}

impl Diagnostic {
    pub fn render(&self, file: &str) -> String {
        let mut out = format!(
            "{}[{}]: {}\n  --> {}:{}:{}",
            self.severity.label(),
            self.code,
            self.message,
            file,
            self.span.line,
            self.span.col
        );
        if let Some(help) = &self.help {
            out.push_str(&format!("\n  help: {help}"));
        }
        out
    }
}

#[derive(Debug, Clone, Default)]
pub struct CheckResult {
    pub diagnostics: Vec<Diagnostic>,
    pub checked_declarations: usize,
}

impl CheckResult {
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(|d| d.severity == Severity::Error)
    }
}

pub fn check(program: &Program, strict: bool) -> CheckResult {
    let mut checker = Checker::new(program, strict);
    checker.run();
    CheckResult {
        diagnostics: checker.diagnostics,
        checked_declarations: checker.checked,
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Ty {
    Int,
    Float,
    Bool,
    Str,
    Duration,
    Unit,
    Data,
    Instant,
    Error,
    List(Box<Ty>),
    Map(Box<Ty>, Box<Ty>),
    Option(Box<Ty>),
    Result(Box<Ty>, Box<Ty>),
    Belief(Box<Ty>),
    Named(String),
    Unknown,
}

impl Ty {
    fn named(name: &str) -> Self {
        Ty::Named(name.into())
    }

    fn display(&self) -> String {
        match self {
            Ty::Int => "Int".into(),
            Ty::Float => "Float".into(),
            Ty::Bool => "Bool".into(),
            Ty::Str => "Str".into(),
            Ty::Duration => "Duration".into(),
            Ty::Unit => "()".into(),
            Ty::Data => "Data".into(),
            Ty::Instant => "Instant".into(),
            Ty::Error => "Error".into(),
            Ty::List(t) => format!("List<{}>", t.display()),
            Ty::Map(k, v) => format!("Map<{}, {}>", k.display(), v.display()),
            Ty::Option(t) => format!("Option<{}>", t.display()),
            Ty::Result(t, e) => format!("Result<{}, {}>", t.display(), e.display()),
            Ty::Belief(t) => format!("Belief<{}>", t.display()),
            Ty::Named(n) => n.clone(),
            Ty::Unknown => "_".into(),
        }
    }

    fn is_belief(&self) -> bool {
        matches!(self, Ty::Belief(_))
    }

    fn unwrap_belief(&self) -> Ty {
        match self {
            Ty::Belief(inner) => (**inner).clone(),
            other => other.clone(),
        }
    }

    fn lift(&self, belief: bool) -> Ty {
        if belief {
            Ty::Belief(Box::new(self.clone()))
        } else {
            self.clone()
        }
    }
}

fn unify(a: &Ty, b: &Ty) -> Option<Ty> {
    if a == b {
        return Some(a.clone());
    }
    match (a, b) {
        (Ty::Unknown, other) | (other, Ty::Unknown) => Some(other.clone()),
        (Ty::Int, Ty::Float) | (Ty::Float, Ty::Int) => Some(Ty::Float),
        (Ty::List(x), Ty::List(y)) => unify(x, y).map(|t| Ty::List(Box::new(t))),
        (Ty::Map(k1, v1), Ty::Map(k2, v2)) => {
            let k = unify(k1, k2)?;
            let v = unify(v1, v2)?;
            Some(Ty::Map(Box::new(k), Box::new(v)))
        }
        (Ty::Option(x), Ty::Option(y)) => unify(x, y).map(|t| Ty::Option(Box::new(t))),
        (Ty::Result(o1, e1), Ty::Result(o2, e2)) => {
            let o = unify(o1, o2)?;
            let e = unify(e1, e2)?;
            Some(Ty::Result(Box::new(o), Box::new(e)))
        }
        (Ty::Belief(x), Ty::Belief(y)) => unify(x, y).map(|t| Ty::Belief(Box::new(t))),
        (Ty::Belief(x), other) | (other, Ty::Belief(x)) => {
            unify(x, other).map(|t| Ty::Belief(Box::new(t)))
        }
        _ => None,
    }
}

fn assignable(from: &Ty, to: &Ty) -> bool {
    if from == to || matches!(from, Ty::Unknown) || matches!(to, Ty::Unknown) {
        return true;
    }
    match (from, to) {
        (_, Ty::Data) => true,
        (Ty::Int, Ty::Float) => true,
        (Ty::List(a), Ty::List(b)) => assignable(a, b),
        (Ty::Map(k1, v1), Ty::Map(k2, v2)) => assignable(k1, k2) && assignable(v1, v2),
        (Ty::Option(a), Ty::Option(b)) => assignable(a, b),
        (Ty::Result(o1, e1), Ty::Result(o2, e2)) => assignable(o1, o2) && assignable(e1, e2),
        (Ty::Belief(a), Ty::Belief(b)) => assignable(a, b),
        (Ty::Named(a), Ty::Named(b)) => a == b,
        _ => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Body,
    Test,
}

#[derive(Debug, Clone)]
struct Ctx {
    needs: Vec<Effect>,
    ret: Option<Ty>,
    ret_refinement: Option<Expr>,
    error_context: bool,
    mode: Mode,
    agent: Option<String>,
    intent: Option<String>,
    in_loop: bool,
    in_transaction: bool,
    in_retry: bool,
}

impl Ctx {
    fn body(needs: Vec<Effect>, ret: Option<Ty>) -> Self {
        Self {
            needs,
            ret,
            ret_refinement: None,
            error_context: true,
            mode: Mode::Body,
            agent: None,
            intent: None,
            in_loop: false,
            in_transaction: false,
            in_retry: false,
        }
    }

    fn test() -> Self {
        Self {
            needs: Vec::new(),
            ret: Some(Ty::Unit),
            ret_refinement: None,
            error_context: true,
            mode: Mode::Test,
            agent: None,
            intent: None,
            in_loop: false,
            in_transaction: false,
            in_retry: false,
        }
    }
}

#[derive(Debug, Clone)]
struct VarInfo {
    ty: Ty,
    mutable: bool,
}

#[derive(Debug, Clone, Default)]
struct Facts {
    nonempty: HashSet<String>,
    min_len: HashMap<String, i64>,
    at_least: HashMap<String, i64>,
}

impl Facts {
    fn add(&mut self, cond: &Expr) {
        match &cond.kind {
            ExprKind::Call { callee, args } if is_ident(callee, "confident") => {
                if let Some(first) = args.first() {
                    self.add(&first.value);
                }
            }
            ExprKind::Binary { left, op, right } if op == "&&" => {
                self.add(left);
                self.add(right);
            }
            ExprKind::Binary { left, op, right } => {
                if let (Some(name), Some(n)) = (len_arg_name(left), int_literal(right)) {
                    match op.as_str() {
                        ">" if n >= 0 => {
                            self.nonempty.insert(name.clone());
                            self.min_len.insert(name, n + 1);
                        }
                        ">=" if n >= 1 => {
                            self.nonempty.insert(name.clone());
                            self.min_len.insert(name, n);
                        }
                        "==" if n >= 1 => {
                            self.nonempty.insert(name.clone());
                            self.min_len.insert(name, n);
                        }
                        _ => {}
                    }
                }
                if let (Some(name), Some(n)) = (ident_name(left), int_literal(right)) {
                    if matches!(op.as_str(), ">=" | "==") {
                        self.at_least.insert(name, n);
                    }
                }
            }
            _ => {}
        }
    }

    fn min_len_of(&self, name: &str) -> i64 {
        if let Some(n) = self.min_len.get(name) {
            return *n;
        }
        if self.nonempty.contains(name) {
            return 1;
        }
        0
    }
}

#[derive(Debug, Clone, Default)]
struct Env {
    vars: HashMap<String, VarInfo>,
    facts: Facts,
}

impl Env {
    fn bind(&mut self, name: &str, ty: Ty, mutable: bool) {
        self.vars.insert(name.into(), VarInfo { ty, mutable });
        self.facts.nonempty.remove(name);
        self.facts.min_len.remove(name);
        self.facts.at_least.remove(name);
    }

    fn get(&self, name: &str) -> Option<&VarInfo> {
        self.vars.get(name)
    }
}

struct Symbols {
    records: HashMap<String, RecordDecl>,
    enums: HashMap<String, EnumDecl>,
    aliases: HashMap<String, Type>,
    tools: HashMap<String, ToolDecl>,
    fns: HashMap<String, FnDecl>,
    intents: HashMap<(String, String), IntentDecl>,
    agents: HashMap<String, AgentDecl>,
    servers: HashMap<String, ServerDecl>,
}

struct Checker<'a> {
    program: &'a Program,
    strict: bool,
    diagnostics: Vec<Diagnostic>,
    checked: usize,
    symbols: Symbols,
    seen_agents: HashSet<String>,
    seen_intents: HashSet<(String, String)>,
}

impl<'a> Checker<'a> {
    fn new(program: &'a Program, strict: bool) -> Self {
        Self {
            program,
            strict,
            diagnostics: Vec::new(),
            checked: 0,
            symbols: Symbols {
                records: HashMap::new(),
                enums: HashMap::new(),
                aliases: HashMap::new(),
                tools: HashMap::new(),
                fns: HashMap::new(),
                intents: HashMap::new(),
                agents: HashMap::new(),
                servers: HashMap::new(),
            },
            seen_agents: HashSet::new(),
            seen_intents: HashSet::new(),
        }
    }

    fn run(&mut self) {
        self.collect_symbols();
        self.check_records();
        self.check_enums();
        self.check_aliases();
        self.check_servers();
        self.check_tools();
        self.check_fns();
        self.check_agents();
        self.check_tests();
        self.check_runs();
    }

    fn collect_symbols(&mut self) {
        for record in &self.program.records {
            if self.symbols.records.insert(record.name.clone(), record.clone()).is_some() {
                self.error("E_TYPE_MISMATCH", record.span, format!("record `{}` is declared more than once", record.name));
            }
        }
        for en in &self.program.enums {
            if self.symbols.enums.insert(en.name.clone(), en.clone()).is_some() {
                self.error("E_TYPE_MISMATCH", en.span, format!("enum `{}` is declared more than once", en.name));
            }
        }
        for alias in &self.program.aliases {
            if self.symbols.aliases.insert(alias.name.clone(), alias.ty.clone()).is_some() {
                self.error("E_TYPE_MISMATCH", alias.span, format!("type `{}` is declared more than once", alias.name));
            }
        }
        for server in &self.program.servers {
            if self.symbols.servers.insert(server.name.clone(), server.clone()).is_some() {
                self.error("E_TYPE_MISMATCH", server.span, format!("server `{}` is declared more than once", server.name));
            }
        }
        for tool in &self.program.tools {
            if self.symbols.tools.insert(tool.name.clone(), tool.clone()).is_some() {
                self.error("E_TYPE_MISMATCH", tool.span, format!("tool `{}` is declared more than once", tool.name));
            }
        }
        for fun in &self.program.fns {
            if self.symbols.fns.insert(fun.name.clone(), fun.clone()).is_some() {
                self.error("E_TYPE_MISMATCH", fun.span, format!("fn `{}` is declared more than once", fun.name));
            }
        }
        for agent in &self.program.agents {
            if !self.seen_agents.insert(agent.name.clone()) {
                self.error("E_TYPE_MISMATCH", agent.span, format!("agent `{}` is declared more than once", agent.name));
                continue;
            }
            self.symbols.agents.insert(agent.name.clone(), agent.clone());
            for intent in &agent.intents {
                let key = (agent.name.clone(), intent.name.clone());
                if !self.seen_intents.insert(key.clone()) {
                    self.error(
                        "E_TYPE_MISMATCH",
                        intent.span,
                        format!("intent `{}.{}` is declared more than once", agent.name, intent.name),
                    );
                }
                self.symbols.intents.insert(key, intent.clone());
            }
        }
    }

    fn check_records(&mut self) {
        let records: Vec<RecordDecl> = self.program.records.clone();
        for record in &records {
            let mut names = HashSet::new();
            for field in &record.fields {
                if !names.insert(field.name.clone()) {
                    self.error("E_TYPE_MISMATCH", field.span, format!("duplicate field `{}` in record `{}`", field.name, record.name));
                }
                self.check_type(&field.ty, field.span);
            }
        }
    }

    fn check_enums(&mut self) {
        let enums: Vec<EnumDecl> = self.program.enums.clone();
        for en in &enums {
            let mut names = HashSet::new();
            for variant in &en.variants {
                if !names.insert(variant.name.clone()) {
                    self.error("E_TYPE_MISMATCH", variant.span, format!("duplicate variant `{}` in enum `{}`", variant.name, en.name));
                }
                if let Some(payload) = &variant.payload {
                    self.check_type(payload, variant.span);
                }
            }
        }
    }

    fn check_aliases(&mut self) {
        let aliases: Vec<AliasDecl> = self.program.aliases.clone();
        for alias in &aliases {
            self.check_type(&alias.ty, alias.span);
        }
    }

    fn check_servers(&mut self) {
        let servers: Vec<ServerDecl> = self.program.servers.clone();
        for server in &servers {
            if server.url.is_empty() {
                self.error("E_TYPE_MISMATCH", server.span, "server URL must not be empty");
            }
        }
    }

    fn check_tools(&mut self) {
        let tools: Vec<ToolDecl> = self.program.tools.clone();
        for tool in &tools {
            self.checked += 1;
            let mut seen = HashSet::new();
            for param in &tool.params {
                if !seen.insert(param.name.clone()) {
                    self.error("E_TYPE_MISMATCH", param.span, format!("duplicate parameter `{}` in tool `{}`", param.name, tool.name));
                }
                self.check_type(&param.ty, param.span);
            }
            self.check_type(&tool.ret, tool.span);
            self.check_effects(&tool.needs, tool.span);
            if let Some(q) = tool.quality {
                if !(0.0..=1.0).contains(&q) {
                    self.error("E_TYPE_MISMATCH", tool.span, format!("quality for tool `{}` must be in [0,1]", tool.name));
                }
            }
            if let ToolSource::Mcp(server) = &tool.source {
                if !self.symbols.servers.contains_key(server) {
                    self.error("E_UNKNOWN_NAME", tool.span, format!("unknown MCP server `{server}`"));
                }
            }
            if let Some(compensate) = &tool.compensate {
                let mut env = Env::default();
                let mut ctx = Ctx::body(tool.needs.clone(), None);
                ctx.error_context = false;
                self.infer_expr(compensate, &mut env, &ctx);
            }
        }
    }

    fn check_fns(&mut self) {
        let fns: Vec<FnDecl> = self.program.fns.clone();
        for fun in &fns {
            self.checked += 1;
            self.check_type(&fun.ret, fun.span);
            self.check_effects(&fun.needs, fun.span);
            let ret_ty = self.type_from_ast(&fun.ret);
            let mut env = Env::default();
            let mut seen = HashSet::new();
            for param in &fun.params {
                if !seen.insert(param.name.clone()) {
                    self.error("E_TYPE_MISMATCH", param.span, format!("duplicate parameter `{}` in fn `{}`", param.name, fun.name));
                }
                self.check_type(&param.ty, param.span);
                env.bind(&param.name, self.type_from_ast(&param.ty), false);
            }
            let mut ctx = Ctx::body(fun.needs.clone(), Some(ret_ty));
            ctx.error_context = is_result(&fun.ret);
            ctx.ret_refinement = refinement_predicate(&fun.ret);
            self.check_block(&fun.body, &mut env, &ctx);
        }
    }

    fn check_agents(&mut self) {
        let agents: Vec<AgentDecl> = self.program.agents.clone();
        for agent in &agents {
            self.checked += 1;
            self.check_effects(&agent.needs, agent.span);
            if agent.external {
                continue;
            }

            let mut memory_env = Env::default();
            for memory in &agent.memories {
                self.check_type(&memory.ty, memory.span);
                if let Some(value_ty) = &memory.value_ty {
                    self.check_type(value_ty, memory.span);
                }
                if let Some(init) = &memory.init {
                    let mut ctx = Ctx::body(Vec::new(), None);
                    ctx.error_context = false;
                    let init_ty = self.infer_expr(init, &mut memory_env, &ctx);
                    let declared = self.type_from_ast(&memory.ty);
                    if !assignable(&init_ty, &declared) {
                        self.error(
                            "E_TYPE_MISMATCH",
                            init.span,
                            format!("memory `{}` initializer has type `{}`, expected `{}`", memory.name, init_ty.display(), declared.display()),
                        );
                    }
                }
                memory_env.bind(&memory.name, self.type_from_ast(&memory.ty), true);
            }

            for intent in &agent.intents {
                self.checked += 1;
                for effect in &intent.needs {
                    if !agent.needs.iter().any(|held| held.covers(effect)) {
                        self.error(
                            "E_EFFECT_OUTSIDE_AGENT",
                            effect.span,
                            format!(
                                "intent `{}.{}` requires effect `{}` which is not in the agent's needs",
                                agent.name, intent.name, effect.display()
                            ),
                        );
                    }
                }
                self.check_budget(intent.budget.as_ref(), intent.span);
                self.check_type(&intent.ret, intent.span);
                let ret_ty = self.type_from_ast(&intent.ret);
                let mut env = memory_env.clone();
                let mut seen = HashSet::new();
                for param in &intent.params {
                    if !seen.insert(param.name.clone()) {
                        self.error("E_TYPE_MISMATCH", param.span, format!("duplicate parameter `{}` in intent `{}.{}`", param.name, agent.name, intent.name));
                    }
                    self.check_type(&param.ty, param.span);
                    env.bind(&param.name, self.type_from_ast(&param.ty), false);
                }
                let mut ctx = Ctx::body(intent.needs.clone(), Some(ret_ty));
                ctx.agent = Some(agent.name.clone());
                ctx.intent = Some(intent.name.clone());
                ctx.ret_refinement = refinement_predicate(&intent.ret);
                self.check_block(&intent.body, &mut env, &ctx);
            }
        }
    }

    fn check_tests(&mut self) {
        let tests: Vec<TestDecl> = self.program.tests.clone();
        for test in &tests {
            self.checked += 1;
            let mut bound: HashSet<String> = HashSet::new();
            for binding in &test.with {
                if !is_provider_slot(&binding.key) {
                    self.error("E_PROVIDER_KIND", binding.span, format!("`{}` is not a provider slot", binding.key));
                    continue;
                }
                bound.insert(binding.key.clone());
                let actual = self.provider_kind(&binding.value);
                let expected = binding.key.split('(').next().unwrap_or("");
                if let Some(actual) = actual {
                    if actual != expected {
                        self.error(
                            "E_PROVIDER_KIND",
                            binding.span,
                            format!("slot `{}` expects a {} provider, got a {} provider", binding.key, expected, actual),
                        );
                    }
                } else {
                    self.error("E_UNKNOWN_NAME", binding.value.span, "unknown provider constructor");
                }
            }

            let mut env = Env::default();
            let ctx = Ctx::test();
            self.check_block(&test.body, &mut env, &ctx);

            let mut visited = HashSet::new();
            let mut effects = Vec::new();
            self.collect_effects_block(&test.body, &mut visited, &mut effects);
            let mut seen_slots = HashSet::new();
            for effect in &effects {
                let slot = if effect.kind == EffectKind::Mcp {
                    format!("mcp({})", effect.pattern.clone().unwrap_or_default())
                } else {
                    effect.kind.slot().to_string()
                };
                if !bound.contains(&slot) && seen_slots.insert(slot.clone()) {
                    self.error(
                        "E_TEST_EFFECT_UNPROVIDED",
                        effect.span,
                        format!("test `{}` reaches effect `{}` but no `{}` provider is bound", test.name, effect.display(), slot),
                    );
                }
            }
        }
    }

    fn check_runs(&mut self) {
        let runs: Vec<RunStmt> = self.program.runs.clone();
        for run in &runs {
            self.checked += 1;
            if run.path.len() != 2 {
                self.error("E_UNKNOWN_NAME", run.span, "run requires `Agent.intent`");
                continue;
            }
            let agent_name = &run.path[0];
            let intent_name = &run.path[1];
            let Some(intent) = self.symbols.intents.get(&(agent_name.clone(), intent_name.clone())).cloned() else {
                self.error("E_UNKNOWN_NAME", run.span, format!("unknown intent `{agent_name}.{intent_name}`"));
                continue;
            };
            if run.args.len() != intent.params.len() {
                self.error(
                    "E_TYPE_MISMATCH",
                    run.span,
                    format!(
                        "`{agent_name}.{intent_name}` expects {} argument(s), got {}",
                        intent.params.len(),
                        run.args.len()
                    ),
                );
                continue;
            }
            let mut env = Env::default();
            let ctx = Ctx::body(intent.needs.clone(), Some(self.type_from_ast(&intent.ret)));
            for (arg, param) in run.args.iter().zip(intent.params.iter()) {
                let arg_ty = self.infer_expr(&arg.value, &mut env, &ctx);
                let expected = self.type_from_ast(&param.ty);
                if !assignable(&arg_ty, &expected) {
                    self.error(
                        "E_TYPE_MISMATCH",
                        arg.span,
                        format!("argument `{}` has type `{}`, expected `{}`", param.name, arg_ty.display(), expected.display()),
                    );
                }
                self.check_refinement(&param.ty, &arg.value, &arg_ty, arg.span);
            }
        }
    }

    fn check_block(&mut self, block: &Block, env: &mut Env, ctx: &Ctx) {
        for stmt in &block.stmts {
            self.check_stmt(stmt, env, ctx);
        }
        if let Some(tail) = &block.tail {
            let ty = self.infer_expr(tail, env, ctx);
            if let Some(ret) = &ctx.ret {
                if !assignable(&ty, ret) {
                    self.error(
                        "E_TYPE_MISMATCH",
                        tail.span,
                        format!("block value has type `{}`, expected `{}`", ty.display(), ret.display()),
                    );
                }
            }
        }
    }

    fn check_stmt(&mut self, stmt: &Stmt, env: &mut Env, ctx: &Ctx) {
        match &stmt.kind {
            StmtKind::Let { name, mutable, ty, value } => {
                let inferred = self.infer_expr(value, env, ctx);
                if let Some(annotation) = ty {
                    self.check_type(annotation, stmt.span);
                    let declared = self.type_from_ast(annotation);
                    if !assignable(&inferred, &declared) {
                        self.error(
                            "E_TYPE_MISMATCH",
                            stmt.span,
                            format!("`{name}` has type `{}`, expected `{}`", inferred.display(), declared.display()),
                        );
                    }
                    self.check_refinement(annotation, value, &inferred, stmt.span);
                    env.bind(name, declared, *mutable);
                } else {
                    env.bind(name, inferred, *mutable);
                }
            }
            StmtKind::Assign { name, value } => {
                let Some(info) = env.get(name).cloned() else {
                    self.error("E_UNKNOWN_NAME", stmt.span, format!("unknown variable `{name}`"));
                    return;
                };
                if !info.mutable {
                    self.error("E_TYPE_MISMATCH", stmt.span, format!("cannot assign to immutable `{name}`"));
                }
                let inferred = self.infer_expr(value, env, ctx);
                if !assignable(&inferred, &info.ty) {
                    self.error(
                        "E_TYPE_MISMATCH",
                        stmt.span,
                        format!("cannot assign `{}` to `{name}: {}`", inferred.display(), info.ty.display()),
                    );
                }
            }
            StmtKind::Return(value) => {
                let inferred = match value {
                    Some(value) => self.infer_expr(value, env, ctx),
                    None => Ty::Unit,
                };
                if let Some(ret) = &ctx.ret {
                    if !assignable(&inferred, ret) {
                        self.error(
                            "E_TYPE_MISMATCH",
                            stmt.span,
                            format!("return type is `{}`, expected `{}`", inferred.display(), ret.display()),
                        );
                    }
                }
                if let (Some(expr), Some(predicate)) = (value, &ctx.ret_refinement) {
                    self.check_refinement_expr(predicate, expr, &inferred, stmt.span);
                }
            }
            StmtKind::Ensure { cond, else_value } => {
                if !ctx.error_context {
                    self.error("E_ENSURE_CONTEXT", stmt.span, "`ensure` is only allowed in an error-returning context");
                }
                let ty = self.infer_expr(cond, env, ctx);
                if ty.is_belief() && ty.unwrap_belief() == Ty::Bool {
                    self.error("E_CONDITION_BELIEF", cond.span, "`ensure` condition must be a plain Bool; use `confident(cond, p)`");
                } else if ty != Ty::Bool && ty != Ty::Unknown {
                    self.error("E_TYPE_MISMATCH", cond.span, format!("`ensure` condition must be Bool, got `{}`", ty.display()));
                }
                if let Some(else_value) = else_value {
                    let err_ty = self.infer_expr(else_value, env, ctx);
                    if !assignable(&err_ty, &Ty::Error) {
                        self.error("E_TYPE_MISMATCH", else_value.span, format!("`ensure ... else` value must be Error, got `{}`", err_ty.display()));
                    }
                }
                env.facts.add(cond);
            }
            StmtKind::Expr(expr) => {
                self.infer_expr(expr, env, ctx);
            }
            StmtKind::If { cond, then_block, else_block } => {
                self.check_condition(cond, env, ctx);
                let mut then_env = env.clone();
                then_env.facts.add(cond);
                self.check_block(then_block, &mut then_env, ctx);
                if let Some(else_block) = else_block {
                    let mut else_env = env.clone();
                    self.check_block(else_block, &mut else_env, ctx);
                }
            }
            StmtKind::For { var, iter, body } => {
                let iter_ty = self.infer_expr(iter, env, ctx);
                let elem = match iter_ty.unwrap_belief() {
                    Ty::List(inner) => *inner,
                    Ty::Unknown => Ty::Unknown,
                    other => {
                        self.error("E_TYPE_MISMATCH", iter.span, format!("`for` iterates List<T>, got `{}`", other.display()));
                        Ty::Unknown
                    }
                };
                let mut body_env = env.clone();
                body_env.bind(var, elem, false);
                let mut loop_ctx = ctx.clone();
                loop_ctx.in_loop = true;
                self.check_block(body, &mut body_env, &loop_ctx);
            }
            StmtKind::While { cond, body } => {
                self.check_condition(cond, env, ctx);
                let mut body_env = env.clone();
                body_env.facts.add(cond);
                let mut loop_ctx = ctx.clone();
                loop_ctx.in_loop = true;
                self.check_block(body, &mut body_env, &loop_ctx);
            }
            StmtKind::Parallel(stmts) => {
                for stmt in stmts {
                    self.check_stmt(stmt, env, ctx);
                }
            }
            StmtKind::Break | StmtKind::Continue => {
                if !ctx.in_loop {
                    self.error("E_TYPE_MISMATCH", stmt.span, "`break`/`continue` outside a loop");
                }
            }
        }
    }

    fn check_condition(&mut self, cond: &Expr, env: &mut Env, ctx: &Ctx) {
        let ty = self.infer_expr(cond, env, ctx);
        if ty.is_belief() && ty.unwrap_belief() == Ty::Bool {
            self.error("E_CONDITION_BELIEF", cond.span, "control-flow condition is `Belief<Bool>`; use `confident(cond, p)`");
        } else if ty != Ty::Bool && ty != Ty::Unknown {
            self.error("E_TYPE_MISMATCH", cond.span, format!("condition must be Bool, got `{}`", ty.display()));
        }
    }

    fn infer_expr(&mut self, expr: &Expr, env: &mut Env, ctx: &Ctx) -> Ty {
        match &expr.kind {
            ExprKind::Str(_) => Ty::Str,
            ExprKind::Int(_) => Ty::Int,
            ExprKind::Float(_) => Ty::Float,
            ExprKind::Bool(_) => Ty::Bool,
            ExprKind::Duration(_) => Ty::Duration,
            ExprKind::Ident(name) => {
                if name == "()" {
                    return Ty::Unit;
                }
                if name == "None" {
                    return Ty::Option(Box::new(Ty::Unknown));
                }
                match env.get(name) {
                    Some(info) => info.ty.clone(),
                    None => {
                        if let Some(tool) = self.symbols.tools.get(name).cloned() {
                            let _ = tool;
                        }
                        self.error("E_UNKNOWN_NAME", expr.span, format!("unknown name `{name}`"));
                        Ty::Unknown
                    }
                }
            }
            ExprKind::List(items) => {
                let mut elem = Ty::Unknown;
                for item in items {
                    let ty = self.infer_expr(item, env, ctx);
                    elem = unify(&elem, &ty).unwrap_or(Ty::Unknown);
                }
                Ty::List(Box::new(elem))
            }
            ExprKind::Map(entries) => {
                let mut key = Ty::Unknown;
                let mut value = Ty::Unknown;
                for (k, v) in entries {
                    let kt = self.infer_expr(k, env, ctx);
                    let vt = self.infer_expr(v, env, ctx);
                    key = unify(&key, &kt).unwrap_or(Ty::Unknown);
                    value = unify(&value, &vt).unwrap_or(Ty::Unknown);
                }
                Ty::Map(Box::new(key), Box::new(value))
            }
            ExprKind::RecordLit { name, fields } => {
                let Some(record) = self.symbols.records.get(name).cloned() else {
                    self.error("E_UNKNOWN_NAME", expr.span, format!("unknown record `{name}`"));
                    return Ty::Unknown;
                };
                let mut seen = HashSet::new();
                for (field_name, value) in fields {
                    if !seen.insert(field_name.clone()) {
                        self.error("E_TYPE_MISMATCH", value.span, format!("duplicate field `{field_name}` in `{name}` literal"));
                    }
                    let Some(field) = record.fields.iter().find(|f| &f.name == field_name) else {
                        self.error("E_UNKNOWN_NAME", value.span, format!("record `{name}` has no field `{field_name}`"));
                        continue;
                    };
                    let value_ty = self.infer_expr(value, env, ctx);
                    let expected = self.type_from_ast(&field.ty);
                    if !assignable(&value_ty, &expected) {
                        self.error(
                            "E_TYPE_MISMATCH",
                            value.span,
                            format!("field `{name}.{field_name}` has type `{}`, expected `{}`", value_ty.display(), expected.display()),
                        );
                    }
                    self.check_refinement(&field.ty, value, &value_ty, value.span);
                }
                for field in &record.fields {
                    if !fields.iter().any(|(n, _)| n == &field.name) && !is_option(&field.ty) {
                        self.error("E_TYPE_MISMATCH", expr.span, format!("missing field `{}` in `{name}` literal", field.name));
                    }
                }
                Ty::named(name)
            }
            ExprKind::Call { callee, args } => self.infer_call(callee, args, expr.span, env, ctx),
            ExprKind::Field { target, name } => self.infer_field(target, name, expr.span, env, ctx),
            ExprKind::Index { target, index } => self.infer_index(target, index, expr.span, env, ctx),
            ExprKind::Binary { left, op, right } => self.infer_binary(left, op, right, expr.span, env, ctx),
            ExprKind::Unary { op, expr: inner } => {
                let ty = self.infer_expr(inner, env, ctx);
                match op.as_str() {
                    "!" => ty.lift(ty.is_belief()),
                    "-" => ty.lift(ty.is_belief()),
                    _ => ty,
                }
            }
            ExprKind::Try(inner) => {
                let ty = self.infer_expr(inner, env, ctx);
                if !ctx.error_context {
                    self.error("E_TYPE_MISMATCH", expr.span, "`?` is only allowed in an error-returning context");
                }
                match ty.unwrap_belief() {
                    Ty::Result(ok, _) => *ok,
                    Ty::Unknown => Ty::Unknown,
                    other => {
                        self.error("E_TYPE_MISMATCH", expr.span, format!("`?` expects Result<T, Error>, got `{}`", other.display()));
                        Ty::Unknown
                    }
                }
            }
            ExprKind::Ask { ty, args } => {
                self.check_effect_required(&Effect { kind: EffectKind::Llm, pattern: None, span: expr.span }, ctx, expr.span, "ask<T>");
                for arg in args {
                    self.infer_expr(&arg.value, env, ctx);
                }
                self.check_type(ty, expr.span);
                Ty::Result(Box::new(Ty::Belief(Box::new(self.type_from_ast(ty)))), Box::new(Ty::Error))
            }
            ExprKind::If { cond, then_block, else_branch } => {
                self.check_condition(cond, env, ctx);
                let mut then_env = env.clone();
                then_env.facts.add(cond);
                let then_ty = self.infer_block(then_block, &mut then_env, ctx);
                let else_ty = match else_branch {
                    Some(branch) => {
                        let mut else_env = env.clone();
                        self.infer_expr(branch, &mut else_env, ctx)
                    }
                    None => Ty::Unit,
                };
                match unify(&then_ty, &else_ty) {
                    Some(ty) => ty,
                    None => {
                        self.error(
                            "E_TYPE_MISMATCH",
                            expr.span,
                            format!("`if` branches have incompatible types `{}` and `{}`", then_ty.display(), else_ty.display()),
                        );
                        Ty::Unknown
                    }
                }
            }
            ExprKind::Match { value, arms } => {
                let value_ty = self.infer_expr(value, env, ctx);
                let mut result = Ty::Unknown;
                for arm in arms {
                    let mut arm_env = env.clone();
                    self.bind_pattern(&arm.pattern, &value_ty, &mut arm_env);
                    if let Some(guard) = &arm.guard {
                        self.check_condition(guard, &mut arm_env, ctx);
                    }
                    let arm_ty = self.infer_expr(&arm.body, &mut arm_env, ctx);
                    result = unify(&result, &arm_ty).unwrap_or(Ty::Unknown);
                }
                result
            }
            ExprKind::Transaction(block) => {
                let mut inner_ctx = ctx.clone();
                inner_ctx.in_transaction = true;
                let ty = self.infer_block(block, &mut env.clone(), &inner_ctx);
                Ty::Result(Box::new(ty), Box::new(Ty::Error))
            }
            ExprKind::Retry { args, body } => {
                let mut inner_ctx = ctx.clone();
                inner_ctx.in_retry = true;
                for arg in args {
                    if let Some(name) = &arg.name {
                        if name != "max" && name != "until" {
                            self.error("E_UNKNOWN_NAME", arg.span, format!("unknown retry argument `{name}`"));
                        }
                    }
                    self.infer_expr(&arg.value, env, ctx);
                }
                let ty = self.infer_block(body, &mut env.clone(), &inner_ctx);
                Ty::Result(Box::new(ty), Box::new(Ty::Error))
            }
            ExprKind::Block(block) => self.infer_block(block, &mut env.clone(), ctx),
        }
    }

    fn infer_block(&mut self, block: &Block, env: &mut Env, ctx: &Ctx) -> Ty {
        for stmt in &block.stmts {
            self.check_stmt(stmt, env, ctx);
        }
        match &block.tail {
            Some(tail) => self.infer_expr(tail, env, ctx),
            None => Ty::Unit,
        }
    }

    fn infer_call(&mut self, callee: &Expr, args: &[Arg], span: Span, env: &mut Env, ctx: &Ctx) -> Ty {
        if let ExprKind::Ident(name) = &callee.kind {
            match name.as_str() {
                "len" => {
                    if args.len() != 1 {
                        self.error("E_TYPE_MISMATCH", span, "`len` takes exactly one argument");
                    }
                    let ty = args.first().map(|a| self.infer_expr(&a.value, env, ctx)).unwrap_or(Ty::Unknown);
                    let plain = ty.unwrap_belief();
                    if !matches!(plain, Ty::Str | Ty::List(_) | Ty::Unknown | Ty::Map(_, _)) {
                        self.error("E_TYPE_MISMATCH", span, format!("`len` expects Str or List, got `{}`", plain.display()));
                    }
                    return Ty::Int.lift(ty.is_belief());
                }
                "confidence" => {
                    if let Some(arg) = args.first() {
                        self.infer_expr(&arg.value, env, ctx);
                    }
                    return Ty::Float;
                }
                "provenance" => {
                    if let Some(arg) = args.first() {
                        self.infer_expr(&arg.value, env, ctx);
                    }
                    return Ty::List(Box::new(Ty::named("Evidence")));
                }
                "confident" => {
                    let cond_ty = args.first().map(|a| self.infer_expr(&a.value, env, ctx)).unwrap_or(Ty::Unknown);
                    if !matches!(cond_ty.unwrap_belief(), Ty::Bool | Ty::Unknown) {
                        self.error("E_TYPE_MISMATCH", span, format!("`confident` expects Bool or Belief<Bool>, got `{}`", cond_ty.display()));
                    }
                    if let Some(min) = args.get(1) {
                        self.infer_expr(&min.value, env, ctx);
                    }
                    return Ty::Bool;
                }
                "checked" => {
                    let value_ty = args.first().map(|a| self.infer_expr(&a.value, env, ctx)).unwrap_or(Ty::Unknown);
                    if let Some(min) = args.get(1) {
                        self.infer_expr(&min.value, env, ctx);
                    }
                    let inner = value_ty.unwrap_belief();
                    return Ty::Option(Box::new(inner));
                }
                "support" => {
                    for arg in args {
                        let ty = self.infer_expr(&arg.value, env, ctx);
                        if ty.unwrap_belief() != Ty::Bool && ty != Ty::Unknown {
                            self.error("E_TYPE_MISMATCH", arg.span, format!("`support` expects Belief<Bool>, got `{}`", ty.display()));
                        }
                    }
                    return Ty::Belief(Box::new(Ty::Bool));
                }
                "error" | "fail" => {
                    for arg in args {
                        self.infer_expr(&arg.value, env, ctx);
                    }
                    return Ty::Error;
                }
                "now" => {
                    self.check_effect_required(&Effect { kind: EffectKind::Clock, pattern: None, span }, ctx, span, "now()");
                    return Ty::Result(Box::new(Ty::Belief(Box::new(Ty::Instant))), Box::new(Ty::Error));
                }
                "sleep" => {
                    self.check_effect_required(&Effect { kind: EffectKind::Clock, pattern: None, span }, ctx, span, "sleep()");
                    for arg in args {
                        self.infer_expr(&arg.value, env, ctx);
                    }
                    return Ty::Result(Box::new(Ty::Unit), Box::new(Ty::Error));
                }
                "Ok" => {
                    let inner = args.first().map(|a| self.infer_expr(&a.value, env, ctx)).unwrap_or(Ty::Unit);
                    return Ty::Result(Box::new(inner), Box::new(Ty::Unknown));
                }
                "Err" => {
                    for arg in args {
                        self.infer_expr(&arg.value, env, ctx);
                    }
                    return Ty::Result(Box::new(Ty::Unknown), Box::new(Ty::Error));
                }
                "Some" => {
                    let inner = args.first().map(|a| self.infer_expr(&a.value, env, ctx)).unwrap_or(Ty::Unit);
                    return Ty::Option(Box::new(inner));
                }
                "mem_fs" => return Ty::named("FsProvider"),
                "fixed_clock" => return Ty::named("ClockProvider"),
                "deny_net" | "fixture_net" => return Ty::named("NetProvider"),
                "scripted_llm" => return Ty::named("LlmProvider"),
                "fixture_mcp" => return Ty::named("McpProvider"),
                _ => {}
            }

            if let Some(tool) = self.symbols.tools.get(name).cloned() {
                self.check_call_args(&tool.params, args, env, ctx, span, &format!("tool `{name}`"));
                self.check_effect_coverage(&tool.needs, ctx, span, "E_EFFECT_UNCOVERED", &format!("tool `{name}`"));
                return Ty::Result(
                    Box::new(Ty::Belief(Box::new(self.type_from_ast(&tool.ret)))),
                    Box::new(Ty::Error),
                );
            }

            if let Some(fun) = self.symbols.fns.get(name).cloned() {
                self.check_call_args(&fun.params, args, env, ctx, span, &format!("fn `{name}`"));
                self.check_effect_coverage(&fun.needs, ctx, span, "E_DELEGATION", &format!("fn `{name}`"));
                return self.type_from_ast(&fun.ret);
            }

            self.error("E_UNKNOWN_NAME", span, format!("unknown function or tool `{name}`"));
            for arg in args {
                self.infer_expr(&arg.value, env, ctx);
            }
            return Ty::Unknown;
        }

        if let ExprKind::Field { target, name } = &callee.kind {
            if let ExprKind::Ident(agent_name) = &target.kind {
                if let Some(intent) = self.symbols.intents.get(&(agent_name.clone(), name.clone())).cloned() {
                    self.check_call_args(&intent.params, args, env, ctx, span, &format!("intent `{agent_name}.{name}`"));
                    self.check_effect_coverage(&intent.needs, ctx, span, "E_DELEGATION", &format!("intent `{agent_name}.{name}`"));
                    return Ty::Result(Box::new(self.type_from_ast(&intent.ret)), Box::new(Ty::Error));
                }
                if agent_name == "memory" {
                    return self.infer_memory_call(name, args, span, env, ctx);
                }
            }
            let target_ty = self.infer_expr(target, env, ctx);
            if let Ty::Map(_, value) = target_ty.unwrap_belief() {
                match name.as_str() {
                    "get" => {
                        if let Some(arg) = args.first() {
                            self.infer_expr(&arg.value, env, ctx);
                        }
                        return Ty::Option(Box::new((*value).clone()));
                    }
                    "has" => {
                        if let Some(arg) = args.first() {
                            self.infer_expr(&arg.value, env, ctx);
                        }
                        return Ty::Bool;
                    }
                    _ => {}
                }
            }
        }

        self.error("E_TYPE_MISMATCH", span, "expression is not callable");
        for arg in args {
            self.infer_expr(&arg.value, env, ctx);
        }
        Ty::Unknown
    }

    fn infer_memory_call(&mut self, name: &str, args: &[Arg], span: Span, env: &mut Env, ctx: &Ctx) -> Ty {
        for arg in args {
            self.infer_expr(&arg.value, env, ctx);
        }
        match name {
            "get" => Ty::Result(Box::new(Ty::Option(Box::new(Ty::Belief(Box::new(Ty::Unknown))))), Box::new(Ty::Error)),
            "put" | "append" => Ty::Result(Box::new(Ty::Unit), Box::new(Ty::Error)),
            "read" => Ty::Result(Box::new(Ty::List(Box::new(Ty::Belief(Box::new(Ty::Unknown))))), Box::new(Ty::Error)),
            _ => {
                self.error("E_UNKNOWN_NAME", span, format!("unknown memory operation `memory.{name}`"));
                Ty::Unknown
            }
        }
    }

    fn check_call_args(&mut self, params: &[Param], args: &[Arg], env: &mut Env, ctx: &Ctx, span: Span, what: &str) {
        if args.len() != params.len() {
            self.error(
                "E_TYPE_MISMATCH",
                span,
                format!("{what} expects {} argument(s), got {}", params.len(), args.len()),
            );
        }
        for (arg, param) in args.iter().zip(params.iter()) {
            if let Some(name) = &arg.name {
                if name != &param.name {
                    self.error("E_TYPE_MISMATCH", arg.span, format!("{what} has no parameter `{name}`"));
                }
            }
            let arg_ty = self.infer_expr(&arg.value, env, ctx);
            let expected = self.type_from_ast(&param.ty);
            let plain_arg = arg_ty.unwrap_belief();
            if !assignable(&plain_arg, &expected) {
                self.error(
                    "E_TYPE_MISMATCH",
                    arg.span,
                    format!("argument `{}` of {what} has type `{}`, expected `{}`", param.name, arg_ty.display(), expected.display()),
                );
            }
            self.check_refinement(&param.ty, &arg.value, &plain_arg, arg.span);
        }
    }

    fn infer_field(&mut self, target: &Expr, name: &str, span: Span, env: &mut Env, ctx: &Ctx) -> Ty {
        let target_ty = self.infer_expr(target, env, ctx);
        match target_ty {
            Ty::Belief(inner) => match name {
                "value" => {
                    if self.strict {
                        self.error("E_UNCHECKED_BELIEF", span, "`.value` discards confidence and provenance");
                    } else {
                        self.warn("W_UNCHECKED_BELIEF", span, "`.value` discards confidence and provenance");
                    }
                    (*inner).clone()
                }
                "confidence" => Ty::Float,
                "provenance" => Ty::List(Box::new(Ty::named("Evidence"))),
                _ => self.field_of(&inner, name, span),
            },
            other => self.field_of(&other, name, span),
        }
    }

    fn field_of(&mut self, ty: &Ty, name: &str, span: Span) -> Ty {
        match ty {
            Ty::Named(record_name) => {
                if let Some(record) = self.symbols.records.get(record_name).cloned() {
                    if let Some(field) = record.fields.iter().find(|f| f.name == name) {
                        return self.type_from_ast(&field.ty);
                    }
                }
                if record_name == "Error" {
                    return match name {
                        "kind" | "message" => Ty::Str,
                        "retryable" => Ty::Bool,
                        "detail" => Ty::Option(Box::new(Ty::Str)),
                        _ => Ty::Unknown,
                    };
                }
                self.error("E_UNKNOWN_NAME", span, format!("type `{record_name}` has no field `{name}`"));
                Ty::Unknown
            }
            Ty::Error => match name {
                "kind" | "message" => Ty::Str,
                "retryable" => Ty::Bool,
                "detail" => Ty::Option(Box::new(Ty::Str)),
                _ => Ty::Unknown,
            },
            Ty::Unknown => Ty::Unknown,
            _ => {
                self.error("E_TYPE_MISMATCH", span, format!("type `{}` has no field `{name}`", ty.display()));
                Ty::Unknown
            }
        }
    }

    fn infer_index(&mut self, target: &Expr, index: &Expr, span: Span, env: &mut Env, ctx: &Ctx) -> Ty {
        let target_ty = self.infer_expr(target, env, ctx);
        let index_ty = self.infer_expr(index, env, ctx);
        if !matches!(index_ty, Ty::Int | Ty::Unknown) {
            self.error("E_TYPE_MISMATCH", index.span, format!("list index must be Int, got `{}`", index_ty.display()));
        }
        let belief = target_ty.is_belief();
        match target_ty.unwrap_belief() {
            Ty::List(inner) => {
                self.check_bounds(target, index, env, span);
                (*inner).clone().lift(belief)
            }
            Ty::Map(_, value) => (*value).clone().lift(belief),
            Ty::Unknown => Ty::Unknown,
            other => {
                self.error("E_TYPE_MISMATCH", span, format!("cannot index `{}`", other.display()));
                Ty::Unknown
            }
        }
    }

    fn check_bounds(&mut self, target: &Expr, index: &Expr, env: &Env, span: Span) {
        let Some(name) = ident_name(target) else { return };
        let Some(idx) = int_literal(index) else {
            let min = env.facts.min_len_of(&name);
            if min == 0 {
                self.error(
                    "E_BOUNDS_UNPROVEN",
                    span,
                    format!("index into `{name}` is not proven to be within `0..len({name})`"),
                );
            }
            return;
        };
        let min = env.facts.min_len_of(&name);
        if idx < 0 || idx >= min {
            self.error(
                "E_BOUNDS_UNPROVEN",
                span,
                format!("index {idx} is not proven to be within `0..len({name})`; guard with `ensure confident(len({name}) > {idx}, p)`"),
            );
        }
    }

    fn infer_binary(&mut self, left: &Expr, op: &str, right: &Expr, span: Span, env: &mut Env, ctx: &Ctx) -> Ty {
        let lt = self.infer_expr(left, env, ctx);
        let rt = self.infer_expr(right, env, ctx);
        let belief = lt.is_belief() || rt.is_belief();
        let l = lt.unwrap_belief();
        let r = rt.unwrap_belief();
        match op {
            "&&" | "||" => {
                for (ty, e) in [(&l, left), (&r, right)] {
                    if *ty != Ty::Bool && *ty != Ty::Unknown {
                        self.error("E_TYPE_MISMATCH", e.span, format!("`{op}` expects Bool, got `{}`", ty.display()));
                    }
                }
                Ty::Bool.lift(belief)
            }
            "==" | "!=" | "<" | "<=" | ">" | ">=" => {
                if !assignable(&l, &r) && !assignable(&r, &l) {
                    self.error("E_TYPE_MISMATCH", span, format!("cannot compare `{}` with `{}`", l.display(), r.display()));
                }
                Ty::Bool.lift(belief)
            }
            "+" | "-" | "*" | "/" | "%" => {
                if l == Ty::Str && op == "+" && r == Ty::Str {
                    return Ty::Str.lift(belief);
                }
                let numeric = |t: &Ty| matches!(t, Ty::Int | Ty::Float | Ty::Duration | Ty::Unknown);
                if !numeric(&l) || !numeric(&r) {
                    self.error("E_TYPE_MISMATCH", span, format!("`{op}` expects numeric operands, got `{}` and `{}`", l.display(), r.display()));
                }
                let result = if l == Ty::Float || r == Ty::Float { Ty::Float } else { Ty::Int };
                result.lift(belief)
            }
            _ => Ty::Unknown,
        }
    }

    fn bind_pattern(&mut self, pattern: &str, value_ty: &Ty, env: &mut Env) {
        let plain = value_ty.unwrap_belief();
        if let Some(inner) = pattern.strip_prefix("Some(").and_then(|p| p.strip_suffix(')')) {
            if let Ty::Option(ty) = &plain {
                env.bind(inner, (**ty).clone(), false);
            }
        } else if let Some(inner) = pattern.strip_prefix("Ok(").and_then(|p| p.strip_suffix(')')) {
            if let Ty::Result(ty, _) = &plain {
                env.bind(inner, (**ty).clone(), false);
            }
        } else if let Some(inner) = pattern.strip_prefix("Err(").and_then(|p| p.strip_suffix(')')) {
            env.bind(inner, Ty::Error, false);
        } else if let Some((enum_name, rest)) = pattern.split_once('.') {
            if let Some(inner) = rest.strip_suffix(')').and_then(|r| r.split_once('(').map(|(_, v)| v)) {
                if let Some(en) = self.symbols.enums.get(enum_name).cloned() {
                    if let Some(variant) = en.variants.iter().find(|v| rest.starts_with(&v.name)) {
                        if let Some(payload) = &variant.payload {
                            env.bind(inner, self.type_from_ast(payload), false);
                        }
                    }
                }
            }
        } else if let Some(inner) = pattern.strip_suffix(')').and_then(|p| p.split_once('(').map(|(_, v)| v)) {
            if let Ty::Named(enum_name) = &plain {
                if let Some(en) = self.symbols.enums.get(enum_name).cloned() {
                    if let Some(variant) = en.variants.iter().find(|v| pattern.starts_with(&v.name)) {
                        if let Some(payload) = &variant.payload {
                            env.bind(inner, self.type_from_ast(payload), false);
                        }
                    }
                }
            }
        }
    }

    fn check_effect_required(&mut self, required: &Effect, ctx: &Ctx, span: Span, what: &str) {
        if ctx.mode == Mode::Test {
            return;
        }
        if !ctx.needs.iter().any(|held| held.covers(required)) {
            self.error(
                "E_EFFECT_UNCOVERED",
                span,
                format!("{what} needs effect `{}` which is not declared in `needs`", required.display()),
            );
        }
    }

    fn check_effect_coverage(&mut self, required: &[Effect], ctx: &Ctx, span: Span, code: &str, what: &str) {
        if ctx.mode == Mode::Test {
            return;
        }
        for effect in required {
            if !ctx.needs.iter().any(|held| held.covers(effect)) {
                self.error(
                    code,
                    span,
                    format!("{what} needs effect `{}` which is not held by the caller", effect.display()),
                );
            }
        }
    }

    fn check_effects(&mut self, effects: &[Effect], span: Span) {
        let mut seen = HashSet::new();
        for effect in effects {
            let key = format!("{}:{:?}", effect.kind.label(), effect.pattern);
            if !seen.insert(key) {
                self.error("E_TYPE_MISMATCH", effect.span, format!("duplicate effect `{}`", effect.display()));
            }
        }
        let _ = span;
    }

    fn check_budget(&mut self, budget: Option<&Budget>, span: Span) {
        let Some(budget) = budget else { return };
        if let Some(tokens) = &budget.tokens {
            if !is_nonneg_int(tokens) {
                self.error("E_BUDGET_INVALID", tokens.span, "budget `tokens` must be a non-negative Int literal");
            }
        }
        if let Some(calls) = &budget.calls {
            if !is_nonneg_int(calls) {
                self.error("E_BUDGET_INVALID", calls.span, "budget `calls` must be a non-negative Int literal");
            }
        }
        if let Some(usd) = &budget.usd {
            self.error("E_BUDGET_INVALID", usd.span, "`usd` budgets are P1 and rejected by the P0 checker");
        }
        if budget.tokens.is_none() && budget.calls.is_none() && budget.wall.is_none() && budget.usd.is_none() {
            self.error("E_BUDGET_INVALID", span, "empty budget clause");
        }
    }

    fn check_type(&mut self, ty: &Type, span: Span) {
        match ty {
            Type::Unit => {}
            Type::Named { name, args } => {
                match name.as_str() {
                    "Int" | "Float" | "Bool" | "Str" | "Duration" | "Data" | "Instant" | "Error" => {
                        if !args.is_empty() {
                            self.error("E_TYPE_MISMATCH", span, format!("`{name}` takes no type arguments"));
                        }
                    }
                    "List" | "Option" | "Belief" | "Uncertain" => {
                        if args.len() != 1 {
                            self.error("E_TYPE_MISMATCH", span, format!("`{name}` takes exactly one type argument"));
                        }
                    }
                    "Map" | "Result" => {
                        if args.len() != 2 {
                            self.error("E_TYPE_MISMATCH", span, format!("`{name}` takes exactly two type arguments"));
                        }
                    }
                    _ => {
                        if !self.symbols.records.contains_key(name)
                            && !self.symbols.enums.contains_key(name)
                            && !self.symbols.aliases.contains_key(name)
                        {
                            self.error("E_UNKNOWN_NAME", span, format!("unknown type `{name}`"));
                        }
                    }
                }
                for arg in args {
                    self.check_type(arg, span);
                }
            }
            Type::Refinement { base, predicate, .. } => {
                self.check_type(base, span);
                self.check_predicate_domain(predicate, span);
            }
        }
    }

    fn check_predicate_domain(&mut self, expr: &Expr, span: Span) {
        match &expr.kind {
            ExprKind::Binary { left, op, right } if op == "&&" => {
                self.check_predicate_domain(left, span);
                self.check_predicate_domain(right, span);
            }
            ExprKind::Binary { left, op, right }
                if matches!(op.as_str(), "==" | "<" | "<=" | ">" | ">=") =>
            {
                if !is_linear_term(left) || !is_linear_term(right) {
                    self.error("E_REFINE_UNSUPPORTED", span, "refinement predicate is outside the P0 linear domain");
                }
            }
            ExprKind::Binary { op, .. } if op == "!=" || op == "||" => {
                self.error("E_REFINE_UNSUPPORTED", span, format!("`{op}` is outside the P0 refinement domain"));
            }
            ExprKind::Unary { .. } => {
                self.error("E_REFINE_UNSUPPORTED", span, "negation is outside the P0 refinement domain");
            }
            _ => {
                self.error("E_REFINE_UNSUPPORTED", span, "refinement predicate is outside the P0 linear domain");
            }
        }
    }

    fn check_refinement(&mut self, declared: &Type, value: &Expr, inferred: &Ty, span: Span) {
        if let Some(predicate) = refinement_predicate(declared) {
            self.check_refinement_expr(&predicate, value, inferred, span);
        }
    }

    fn check_refinement_expr(&mut self, predicate: &Expr, value: &Expr, inferred: &Ty, span: Span) {
        let var = refinement_var(predicate);
        let Some(var) = var else { return };
        let Some(op) = refinement_op(predicate) else { return };
        let Some(bound) = refinement_bound(predicate) else { return };
        if let ExprKind::Int(n) = value.kind {
            let ok = match op {
                ">" => n > bound,
                ">=" => n >= bound,
                "<" => n < bound,
                "<=" => n <= bound,
                "==" => n == bound,
                _ => true,
            };
            if !ok {
                self.error(
                    "E_REFINE_UNPROVEN",
                    span,
                    format!("value `{n}` does not satisfy refinement `{var} {op} {bound}`"),
                );
            }
        } else if matches!(inferred, Ty::Str) {
            if let ExprKind::Str(s) = &value.kind {
                if predicate_uses_len(predicate) && op == ">" && s.chars().count() as i64 <= bound {
                    self.error("E_REFINE_UNPROVEN", span, "string does not satisfy its length refinement");
                }
            }
        }
    }

    fn type_from_ast(&self, ty: &Type) -> Ty {
        self.type_from_ast_depth(ty, 0)
    }

    fn type_from_ast_depth(&self, ty: &Type, depth: usize) -> Ty {
        if depth > 32 {
            return Ty::Unknown;
        }
        match ty {
            Type::Unit => Ty::Unit,
            Type::Refinement { base, .. } => self.type_from_ast_depth(base, depth + 1),
            Type::Named { name, args } => match name.as_str() {
                "Int" => Ty::Int,
                "Float" => Ty::Float,
                "Bool" => Ty::Bool,
                "Str" => Ty::Str,
                "Duration" => Ty::Duration,
                "Data" => Ty::Data,
                "Instant" => Ty::Instant,
                "Error" => Ty::Error,
                "List" => Ty::List(Box::new(args.first().map(|a| self.type_from_ast_depth(a, depth + 1)).unwrap_or(Ty::Unknown))),
                "Map" => Ty::Map(
                    Box::new(args.first().map(|a| self.type_from_ast_depth(a, depth + 1)).unwrap_or(Ty::Unknown)),
                    Box::new(args.get(1).map(|a| self.type_from_ast_depth(a, depth + 1)).unwrap_or(Ty::Unknown)),
                ),
                "Option" => Ty::Option(Box::new(args.first().map(|a| self.type_from_ast_depth(a, depth + 1)).unwrap_or(Ty::Unknown))),
                "Result" => Ty::Result(
                    Box::new(args.first().map(|a| self.type_from_ast_depth(a, depth + 1)).unwrap_or(Ty::Unknown)),
                    Box::new(args.get(1).map(|a| self.type_from_ast_depth(a, depth + 1)).unwrap_or(Ty::Error)),
                ),
                "Belief" | "Uncertain" => Ty::Belief(Box::new(args.first().map(|a| self.type_from_ast_depth(a, depth + 1)).unwrap_or(Ty::Unknown))),
                other => {
                    if let Some(alias) = self.symbols.aliases.get(other) {
                        self.type_from_ast_depth(alias, depth + 1)
                    } else {
                        Ty::named(other)
                    }
                }
            },
        }
    }

    fn provider_kind(&self, expr: &Expr) -> Option<&'static str> {
        if let ExprKind::Call { callee, .. } = &expr.kind {
            if let ExprKind::Ident(name) = &callee.kind {
                return match name.as_str() {
                    "mem_fs" => Some("fs"),
                    "fixed_clock" => Some("clock"),
                    "deny_net" | "fixture_net" => Some("net"),
                    "scripted_llm" => Some("llm"),
                    "fixture_mcp" => Some("mcp"),
                    _ => None,
                };
            }
        }
        None
    }

    fn collect_effects_block(&mut self, block: &Block, visited: &mut HashSet<String>, out: &mut Vec<Effect>) {
        for stmt in &block.stmts {
            self.collect_effects_stmt(stmt, visited, out);
        }
        if let Some(tail) = &block.tail {
            self.collect_effects_expr(tail, visited, out);
        }
    }

    fn collect_effects_stmt(&mut self, stmt: &Stmt, visited: &mut HashSet<String>, out: &mut Vec<Effect>) {
        match &stmt.kind {
            StmtKind::Let { value, .. } | StmtKind::Assign { value, .. } | StmtKind::Expr(value) => {
                self.collect_effects_expr(value, visited, out)
            }
            StmtKind::Return(value) => {
                if let Some(value) = value {
                    self.collect_effects_expr(value, visited, out);
                }
            }
            StmtKind::Ensure { cond, else_value } => {
                self.collect_effects_expr(cond, visited, out);
                if let Some(value) = else_value {
                    self.collect_effects_expr(value, visited, out);
                }
            }
            StmtKind::If { cond, then_block, else_block } => {
                self.collect_effects_expr(cond, visited, out);
                self.collect_effects_block(then_block, visited, out);
                if let Some(block) = else_block {
                    self.collect_effects_block(block, visited, out);
                }
            }
            StmtKind::For { iter, body, .. } => {
                self.collect_effects_expr(iter, visited, out);
                self.collect_effects_block(body, visited, out);
            }
            StmtKind::While { cond, body } => {
                self.collect_effects_expr(cond, visited, out);
                self.collect_effects_block(body, visited, out);
            }
            StmtKind::Parallel(stmts) => {
                for stmt in stmts {
                    self.collect_effects_stmt(stmt, visited, out);
                }
            }
            StmtKind::Break | StmtKind::Continue => {}
        }
    }

    fn collect_effects_expr(&mut self, expr: &Expr, visited: &mut HashSet<String>, out: &mut Vec<Effect>) {
        match &expr.kind {
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(name) = &callee.kind {
                    match name.as_str() {
                        "ask" => out.push(Effect { kind: EffectKind::Llm, pattern: None, span: expr.span }),
                        "now" | "sleep" => out.push(Effect { kind: EffectKind::Clock, pattern: None, span: expr.span }),
                        _ => {
                            if let Some(tool) = self.symbols.tools.get(name).cloned() {
                                for effect in &tool.needs {
                                    out.push(effect.clone());
                                }
                            } else if let Some(fun) = self.symbols.fns.get(name).cloned() {
                                let key = format!("fn:{}", fun.name);
                                if visited.insert(key) {
                                    for effect in &fun.needs {
                                        out.push(effect.clone());
                                    }
                                    self.collect_effects_block(&fun.body, visited, out);
                                }
                            }
                        }
                    }
                } else if let ExprKind::Field { target, name } = &callee.kind {
                    if let ExprKind::Ident(agent_name) = &target.kind {
                        if let Some(intent) = self.symbols.intents.get(&(agent_name.clone(), name.clone())).cloned() {
                            let key = format!("intent:{agent_name}.{name}");
                            if visited.insert(key) {
                                for effect in &intent.needs {
                                    out.push(effect.clone());
                                }
                                self.collect_effects_block(&intent.body, visited, out);
                            }
                        }
                    }
                }
                for arg in args {
                    self.collect_effects_expr(&arg.value, visited, out);
                }
            }
            ExprKind::Ask { args, .. } => {
                out.push(Effect { kind: EffectKind::Llm, pattern: None, span: expr.span });
                for arg in args {
                    self.collect_effects_expr(&arg.value, visited, out);
                }
            }
            ExprKind::List(items) => {
                for item in items {
                    self.collect_effects_expr(item, visited, out);
                }
            }
            ExprKind::Map(entries) => {
                for (k, v) in entries {
                    self.collect_effects_expr(k, visited, out);
                    self.collect_effects_expr(v, visited, out);
                }
            }
            ExprKind::RecordLit { fields, .. } => {
                for (_, v) in fields {
                    self.collect_effects_expr(v, visited, out);
                }
            }
            ExprKind::Field { target, .. } | ExprKind::Unary { expr: target, .. } | ExprKind::Try(target) => {
                self.collect_effects_expr(target, visited, out)
            }
            ExprKind::Index { target, index } => {
                self.collect_effects_expr(target, visited, out);
                self.collect_effects_expr(index, visited, out);
            }
            ExprKind::Binary { left, right, .. } => {
                self.collect_effects_expr(left, visited, out);
                self.collect_effects_expr(right, visited, out);
            }
            ExprKind::If { cond, then_block, else_branch } => {
                self.collect_effects_expr(cond, visited, out);
                self.collect_effects_block(then_block, visited, out);
                if let Some(branch) = else_branch {
                    self.collect_effects_expr(branch, visited, out);
                }
            }
            ExprKind::Match { value, arms } => {
                self.collect_effects_expr(value, visited, out);
                for arm in arms {
                    self.collect_effects_expr(&arm.body, visited, out);
                }
            }
            ExprKind::Transaction(block) => self.collect_effects_block(block, visited, out),
            ExprKind::Retry { args, body } => {
                for arg in args {
                    self.collect_effects_expr(&arg.value, visited, out);
                }
                self.collect_effects_block(body, visited, out);
            }
            ExprKind::Block(block) => self.collect_effects_block(block, visited, out),
            ExprKind::Str(_) | ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_)
            | ExprKind::Duration(_) | ExprKind::Ident(_) => {}
        }
    }

    fn error(&mut self, code: &str, span: Span, message: impl Into<String>) {
        self.diagnostics.push(Diagnostic {
            code: code.into(),
            severity: Severity::Error,
            message: message.into(),
            span,
            help: None,
        });
    }

    fn warn(&mut self, code: &str, span: Span, message: impl Into<String>) {
        self.diagnostics.push(Diagnostic {
            code: code.into(),
            severity: Severity::Warning,
            message: message.into(),
            span,
            help: None,
        });
    }
}

fn is_ident(expr: &Expr, name: &str) -> bool {
    matches!(&expr.kind, ExprKind::Ident(n) if n == name)
}

fn ident_name(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Ident(name) => Some(name.clone()),
        _ => None,
    }
}

fn len_arg_name(expr: &Expr) -> Option<String> {
    if let ExprKind::Call { callee, args } = &expr.kind {
        if is_ident(callee, "len") && args.len() == 1 {
            return ident_name(&args[0].value);
        }
    }
    None
}

fn int_literal(expr: &Expr) -> Option<i64> {
    match &expr.kind {
        ExprKind::Int(n) => Some(*n),
        _ => None,
    }
}

fn is_nonneg_int(expr: &Expr) -> bool {
    matches!(expr.kind, ExprKind::Int(n) if n >= 0)
}

fn is_result(ty: &Type) -> bool {
    matches!(ty, Type::Named { name, .. } if name == "Result")
}

fn is_option(ty: &Type) -> bool {
    matches!(ty, Type::Named { name, .. } if name == "Option")
}

fn refinement_predicate(ty: &Type) -> Option<Expr> {
    match ty {
        Type::Refinement { predicate, .. } => Some((**predicate).clone()),
        _ => None,
    }
}

fn refinement_var(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Binary { left, .. } => ident_name(left),
        _ => None,
    }
}

fn refinement_op(expr: &Expr) -> Option<&str> {
    match &expr.kind {
        ExprKind::Binary { op, .. } => Some(op),
        _ => None,
    }
}

fn refinement_bound(expr: &Expr) -> Option<i64> {
    match &expr.kind {
        ExprKind::Binary { right, .. } => int_literal(right),
        _ => None,
    }
}

fn predicate_uses_len(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Call { callee, .. } => is_ident(callee, "len"),
        ExprKind::Binary { left, right, .. } => predicate_uses_len(left) || predicate_uses_len(right),
        _ => false,
    }
}

fn is_linear_term(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Ident(_) => true,
        ExprKind::Call { callee, args } => is_ident(callee, "len") && args.len() == 1,
        ExprKind::Binary { left, right, op } => {
            (op == "+" || op == "-") && is_linear_term(left) && is_linear_term(right)
        }
        _ => false,
    }
}

fn is_provider_slot(key: &str) -> bool {
    matches!(key, "fs" | "clock" | "llm" | "net") || (key.starts_with("mcp(") && key.ends_with(')'))
}
