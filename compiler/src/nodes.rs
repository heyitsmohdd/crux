#![allow(dead_code)]

#[derive(Debug, Clone)]
pub enum Expr {
    Str(String),
    Num(f64),
    Ident(String),
    Call { func: String, args: Vec<Expr> },
    Index { target: Box<Expr>, index: Box<Expr> },
    Attr { target: Box<Expr>, attr: String },
    Binary { left: Box<Expr>, op: String, right: Box<Expr> },
    Confidence(Box<Expr>),
    AgentCall { agent: String, intent: String, args: Vec<Expr> },
}

#[derive(Debug, Clone)]
pub enum Step {
    Assign { name: String, type_ann: Option<String>, expr: Expr, line: usize },
    Return(Expr, usize),
    Parallel(Vec<Step>),
    Transaction(Vec<Step>),
}

#[derive(Debug, Clone)]
pub struct TerminateCondition {
    pub condition: Expr,
    pub max_attempts: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct IntentDecl {
    pub description: String,
    pub using: Vec<String>,
    pub budget_tokens: Option<u32>,
    pub terminate: Option<TerminateCondition>,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone)]
pub struct MemoryDecl {
    pub scope: String,
    pub name: String,
    pub value_type: String,
    pub ttl: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AgentDecl {
    pub name: String,
    pub capabilities: Vec<String>,
    pub memories: Vec<MemoryDecl>,
    pub intents: Vec<IntentDecl>,
}

#[derive(Debug, Clone)]
pub struct RunStmt {
    pub agent: String,
    pub intent_desc: String,
    pub args: Vec<Expr>,
}

#[derive(Debug, Clone)]
pub struct Program {
    pub agents: Vec<AgentDecl>,
    pub runs: Vec<RunStmt>,
}
