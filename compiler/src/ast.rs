// Spans are kept on every AST node for diagnostics, even where the current
// checker/codegen only consults a subset of them.
#![allow(dead_code)]

use crate::diag::Span;

pub type ExprId = u32;

#[derive(Clone, Debug)]
pub struct Program {
    pub items: Vec<Item>,
    pub expr_count: u32,
}

#[derive(Clone, Debug)]
pub enum Item {
    Import(ImportDecl),
    Fn(FnDecl),
    Struct(StructDecl),
    Enum(EnumDecl),
    Test(TestDecl),
}

impl Item {
    pub fn name(&self) -> &str {
        match self {
            Item::Import(i) => &i.path,
            Item::Fn(f) => &f.name,
            Item::Struct(s) => &s.name,
            Item::Enum(e) => &e.name,
            Item::Test(t) => &t.name,
        }
    }

    pub fn span(&self) -> Span {
        match self {
            Item::Import(i) => i.span,
            Item::Fn(f) => f.span,
            Item::Struct(s) => s.span,
            Item::Enum(e) => e.span,
            Item::Test(t) => t.span,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ImportDecl {
    pub alias: Option<(String, Span)>,
    pub path: String,
    pub path_span: Span,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct FnDecl {
    pub name: String,
    pub name_span: Span,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
    pub body: Block,
    pub span: Span,
    /// Original module-local names and import aliases that locals may not shadow.
    pub reserved_names: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub name_span: Span,
    pub ty: TypeExpr,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct StructDecl {
    pub name: String,
    pub name_span: Span,
    pub fields: Vec<FieldDecl>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct FieldDecl {
    pub name: String,
    pub name_span: Span,
    pub ty: TypeExpr,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct EnumDecl {
    pub name: String,
    pub name_span: Span,
    pub variants: Vec<VariantDecl>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct VariantDecl {
    pub name: String,
    pub name_span: Span,
    pub payload: Vec<TypeExpr>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct TestDecl {
    pub name: String,
    pub name_span: Span,
    pub body: Block,
    pub span: Span,
    pub reserved_names: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct TypeExpr {
    pub kind: TypeExprKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum TypeExprKind {
    Named(String),
    List(Box<TypeExpr>),
    Option(Box<TypeExpr>),
    Result(Box<TypeExpr>, Box<TypeExpr>),
}

#[derive(Clone, Debug)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub tail: Option<Box<Expr>>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Let(LetStmt),
    Return(ReturnStmt),
    While(WhileStmt),
    For(ForStmt),
    Expr(Expr),
}

impl Stmt {
    pub fn span(&self) -> Span {
        match self {
            Stmt::Let(s) => s.span,
            Stmt::Return(s) => s.span,
            Stmt::While(s) => s.span,
            Stmt::For(s) => s.span,
            Stmt::Expr(e) => e.span,
        }
    }
}

#[derive(Clone, Debug)]
pub struct LetStmt {
    pub name: String,
    pub name_span: Span,
    pub mutable: bool,
    pub ty: Option<TypeExpr>,
    pub value: Expr,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct ReturnStmt {
    pub value: Option<Expr>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct WhileStmt {
    pub cond: Expr,
    pub body: Block,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct ForStmt {
    pub index: Option<(String, Span)>,
    pub item: (String, Span),
    pub iter: Expr,
    pub body: Block,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub id: ExprId,
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    Int(i64),
    Float(f64),
    Bool(bool),
    String(String),
    Var(String),
    ListLit(Vec<Expr>),
    StructLit {
        name: String,
        name_span: Span,
        fields: Vec<(String, Span, Expr)>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Assign {
        target: Box<Expr>,
        value: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    Field {
        base: Box<Expr>,
        name: String,
        name_span: Span,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    If {
        cond: Box<Expr>,
        then_block: Block,
        else_branch: Option<ElseBranch>,
    },
    Match {
        scrutinee: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    Try(Box<Expr>),
    Block(Block),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Not,
    Neg,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

#[derive(Clone, Debug)]
pub enum ElseBranch {
    Block(Block),
    If(Box<Expr>),
}

#[derive(Clone, Debug)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub body: Expr,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Pattern {
    pub kind: PatternKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum PatternKind {
    Wildcard,
    Bind(String),
    Int(i64),
    String(String),
    Bool(bool),
    Variant {
        enum_name: String,
        enum_span: Span,
        variant: String,
        variant_span: Span,
        args: Vec<Pattern>,
    },
    OptionSome(Box<Pattern>),
    OptionNone,
    ResultOk(Box<Pattern>),
    ResultErr(Box<Pattern>),
}

impl Pattern {
    pub fn is_catch_all(&self) -> bool {
        matches!(self.kind, PatternKind::Wildcard | PatternKind::Bind(_))
    }
}

/// True when every path through this block leaves the enclosing function
/// (via `return`) before reaching the end of the block. Used for return checking
/// and so codegen never assigns an unreachable block value.
pub fn block_diverges(block: &Block) -> bool {
    for stmt in &block.stmts {
        if stmt_diverges(stmt) {
            return true;
        }
    }
    block
        .tail
        .as_ref()
        .map(|e| expr_diverges(e))
        .unwrap_or(false)
}

pub fn stmt_diverges(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Return(_) => true,
        Stmt::Let(s) => expr_diverges(&s.value),
        Stmt::While(_) | Stmt::For(_) => false,
        Stmt::Expr(e) => expr_diverges(e),
    }
}

pub fn expr_diverges(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Bool(_)
        | ExprKind::String(_)
        | ExprKind::Var(_) => false,
        ExprKind::ListLit(elems) => elems.iter().any(expr_diverges),
        ExprKind::StructLit { fields, .. } => fields.iter().any(|(_, _, e)| expr_diverges(e)),
        ExprKind::Unary { expr, .. } => expr_diverges(expr),
        ExprKind::Binary { op, left, right } => match op {
            BinaryOp::And | BinaryOp::Or => expr_diverges(left),
            _ => expr_diverges(left) || expr_diverges(right),
        },
        ExprKind::Assign { value, .. } => expr_diverges(value),
        ExprKind::Call { args, .. } => args.iter().any(expr_diverges),
        ExprKind::Field { base, .. } => expr_diverges(base),
        ExprKind::Index { base, index } => expr_diverges(base) || expr_diverges(index),
        ExprKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            if expr_diverges(cond) {
                return true;
            }
            match else_branch {
                Some(ElseBranch::Block(b)) => block_diverges(then_block) && block_diverges(b),
                Some(ElseBranch::If(e)) => block_diverges(then_block) && expr_diverges(e),
                None => false,
            }
        }
        ExprKind::Match { scrutinee, arms } => {
            if expr_diverges(scrutinee) {
                return true;
            }
            !arms.is_empty() && arms.iter().all(|a| expr_diverges(&a.body))
        }
        ExprKind::Try(inner) => expr_diverges(inner),
        ExprKind::Block(b) => block_diverges(b),
    }
}
