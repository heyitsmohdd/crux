#![allow(dead_code)]

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub col: usize,
}

impl Span {
    pub fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.col)
    }
}

#[derive(Debug, Clone)]
pub enum Type {
    Named { name: String, args: Vec<Type> },
    Unit,
    Refinement {
        name: String,
        base: Box<Type>,
        predicate: Box<Expr>,
    },
}

impl Type {
    pub fn named(name: &str) -> Self {
        Type::Named { name: name.into(), args: Vec::new() }
    }

    pub fn display_name(&self) -> String {
        match self {
            Type::Named { name, args } if args.is_empty() => name.clone(),
            Type::Named { name, args } => {
                let inner = args.iter().map(Type::display_name).collect::<Vec<_>>().join(", ");
                format!("{name}<{inner}>")
            }
            Type::Unit => "()".into(),
            Type::Refinement { name, base, .. } => {
                format!("{{ {name}: {} | ... }}", base.display_name())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectKind {
    Llm,
    Clock,
    NetGet,
    NetPost,
    FsRead,
    FsWrite,
    Mcp,
}

impl EffectKind {
    pub fn slot(&self) -> &'static str {
        match self {
            EffectKind::Llm => "llm",
            EffectKind::Clock => "clock",
            EffectKind::NetGet | EffectKind::NetPost => "net",
            EffectKind::FsRead | EffectKind::FsWrite => "fs",
            EffectKind::Mcp => "mcp",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            EffectKind::Llm => "llm",
            EffectKind::Clock => "clock",
            EffectKind::NetGet => "net.get",
            EffectKind::NetPost => "net.post",
            EffectKind::FsRead => "fs.read",
            EffectKind::FsWrite => "fs.write",
            EffectKind::Mcp => "mcp",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    pub kind: EffectKind,
    pub pattern: Option<String>,
    pub span: Span,
}

impl Effect {
    pub fn display(&self) -> String {
        match &self.pattern {
            Some(p) if self.kind == EffectKind::Mcp => format!("mcp({p})"),
            Some(p) => format!("{}(\"{p}\")", self.kind.label()),
            None => self.kind.label().to_string(),
        }
    }

    pub fn covers(&self, other: &Effect) -> bool {
        if self.kind != other.kind {
            return false;
        }
        match (&self.pattern, &other.pattern) {
            (None, None) => true,
            (Some(a), Some(b)) => pattern_covers(a, b, matches!(self.kind, EffectKind::FsRead | EffectKind::FsWrite)),
            _ => false,
        }
    }
}

fn pattern_covers(outer: &str, inner: &str, path_glob: bool) -> bool {
    if outer == "*" || outer == inner {
        return true;
    }
    if path_glob {
        return glob_covers(outer, inner);
    }
    if let Some(suffix) = outer.strip_prefix("*.") {
        return inner.ends_with(&format!(".{suffix}")) && inner.len() > suffix.len() + 1;
    }
    false
}

fn glob_covers(outer: &str, inner: &str) -> bool {
    let outer_parts: Vec<&str> = outer.split('/').collect();
    let inner_parts: Vec<&str> = inner.split('/').collect();
    let mut oi = 0;
    let mut ii = 0;
    while oi < outer_parts.len() {
        match outer_parts[oi] {
            "**" => {
                if oi + 1 == outer_parts.len() {
                    return true;
                }
                while ii < inner_parts.len() {
                    if glob_covers(&outer_parts[oi + 1..].join("/"), &inner_parts[ii..].join("/")) {
                        return true;
                    }
                    ii += 1;
                }
                return false;
            }
            "*" => {
                if ii >= inner_parts.len() {
                    return false;
                }
            }
            literal => {
                if ii >= inner_parts.len() || inner_parts[ii] != literal {
                    return false;
                }
            }
        }
        oi += 1;
        ii += 1;
    }
    ii == inner_parts.len()
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Duration(String),
    Ident(String),
    List(Vec<Expr>),
    Map(Vec<(Expr, Expr)>),
    RecordLit { name: String, fields: Vec<(String, Expr)> },
    Call { callee: Box<Expr>, args: Vec<Arg> },
    Field { target: Box<Expr>, name: String },
    Index { target: Box<Expr>, index: Box<Expr> },
    Binary { left: Box<Expr>, op: String, right: Box<Expr> },
    Unary { op: String, expr: Box<Expr> },
    Try(Box<Expr>),
    Ask { ty: Box<Type>, args: Vec<Arg> },
    If { cond: Box<Expr>, then_block: Box<Block>, else_branch: Option<Box<Expr>> },
    Match { value: Box<Expr>, arms: Vec<MatchArm> },
    Transaction(Box<Block>),
    Retry { args: Vec<Arg>, body: Box<Block> },
    Block(Box<Block>),
}

#[derive(Debug, Clone)]
pub struct Arg {
    pub name: Option<String>,
    pub value: Expr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MatchArm {
    pub pattern: String,
    pub guard: Option<Expr>,
    pub body: Expr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub tail: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    Let { name: String, mutable: bool, ty: Option<Type>, value: Expr },
    Assign { name: String, value: Expr },
    Return(Option<Expr>),
    Ensure { cond: Expr, else_value: Option<Expr> },
    Expr(Expr),
    If { cond: Expr, then_block: Block, else_block: Option<Block> },
    For { var: String, iter: Expr, body: Block },
    While { cond: Expr, body: Block },
    Parallel(Vec<Stmt>),
    Break,
    Continue,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub ty: Type,
    pub default: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct RecordDecl {
    pub name: String,
    pub fields: Vec<FieldDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FieldDecl {
    pub name: String,
    pub ty: Type,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub name: String,
    pub variants: Vec<VariantDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct VariantDecl {
    pub name: String,
    pub payload: Option<Type>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AliasDecl {
    pub name: String,
    pub ty: Type,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ServerDecl {
    pub name: String,
    pub url: String,
    pub auth: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ToolSource {
    Host(String),
    Mcp(String),
}

#[derive(Debug, Clone)]
pub struct ToolDecl {
    pub name: String,
    pub params: Vec<Param>,
    pub ret: Type,
    pub source: ToolSource,
    pub needs: Vec<Effect>,
    pub quality: Option<f64>,
    pub readonly: bool,
    pub idempotent: bool,
    pub compensate: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FnDecl {
    pub name: String,
    pub params: Vec<Param>,
    pub ret: Type,
    pub needs: Vec<Effect>,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AgentDecl {
    pub name: String,
    pub needs: Vec<Effect>,
    pub memories: Vec<MemoryDecl>,
    pub intents: Vec<IntentDecl>,
    pub external: bool,
    pub url: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct IntentDecl {
    pub name: String,
    pub params: Vec<Param>,
    pub ret: Type,
    pub needs: Vec<Effect>,
    pub budget: Option<Budget>,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Budget {
    pub tokens: Option<Expr>,
    pub calls: Option<Expr>,
    pub wall: Option<String>,
    pub usd: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MemoryDecl {
    pub scope: String,
    pub name: String,
    pub ty: Type,
    pub value_ty: Option<Type>,
    pub init: Option<Expr>,
    pub ttl: Option<String>,
    pub max_entries: Option<u64>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ProviderBinding {
    pub key: String,
    pub value: Expr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct TestDecl {
    pub name: String,
    pub with: Vec<ProviderBinding>,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct RunStmt {
    pub path: Vec<String>,
    pub args: Vec<Arg>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ImportDecl {
    pub path: String,
    pub alias: Option<String>,
    pub names: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone, Default)]
pub struct Program {
    pub version: Option<String>,
    pub imports: Vec<ImportDecl>,
    pub records: Vec<RecordDecl>,
    pub enums: Vec<EnumDecl>,
    pub aliases: Vec<AliasDecl>,
    pub servers: Vec<ServerDecl>,
    pub tools: Vec<ToolDecl>,
    pub fns: Vec<FnDecl>,
    pub agents: Vec<AgentDecl>,
    pub tests: Vec<TestDecl>,
    pub runs: Vec<RunStmt>,
}
