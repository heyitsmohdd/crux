use std::fmt;

use super::ast::*;
use super::lexer::{Token, TokenKind};

#[derive(Debug, Clone)]
pub struct ParseError {
    pub message: String,
    pub span: Span,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.span.line, self.span.col, self.message)
    }
}

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    pub fn parse(&mut self) -> Result<Program, ParseError> {
        let mut program = Program::default();

        if self.at("crux") {
            self.bump();
            let version = self.bump();
            if !matches!(version.kind, TokenKind::Int | TokenKind::Float) {
                return self.err_at(version.span, "expected version number after 'crux'");
            }
            self.expect(";")?;
            program.version = Some(version.text);
        }

        while self.at("import") {
            program.imports.push(self.parse_import()?);
        }

        while !self.at_eof() {
            let token = self.peek().clone();
            match token.text.as_str() {
                "record" => program.records.push(self.parse_record()?),
                "enum" => program.enums.push(self.parse_enum()?),
                "type" => program.aliases.push(self.parse_alias()?),
                "server" => program.servers.push(self.parse_server()?),
                "tool" => program.tools.push(self.parse_tool()?),
                "fn" => program.fns.push(self.parse_fn()?),
                "agent" => program.agents.push(self.parse_agent(false)?),
                "extern" => {
                    self.bump();
                    if !self.at("agent") {
                        return self.err_at(self.peek().span, "expected 'agent' after 'extern'");
                    }
                    program.agents.push(self.parse_agent(true)?);
                }
                "test" => program.tests.push(self.parse_test()?),
                "run" => program.runs.push(self.parse_run()?),
                _ => {
                    return self.err_at(
                        token.span,
                        format!("unexpected token '{}' at top level", token.text),
                    )
                }
            }
        }

        Ok(program)
    }

    fn parse_import(&mut self) -> Result<ImportDecl, ParseError> {
        let span = self.expect("import")?.span;
        let path = self.expect_kind(TokenKind::Str, "import path")?.text;
        let mut alias = None;
        let mut names = Vec::new();
        if self.eat("as") {
            alias = Some(self.ident()?);
        } else if self.eat("{") {
            while !self.at("}") {
                names.push(self.ident()?);
                if !self.eat(",") {
                    break;
                }
            }
            self.expect("}")?;
        }
        self.expect(";")?;
        Ok(ImportDecl { path, alias, names, span })
    }

    fn parse_record(&mut self) -> Result<RecordDecl, ParseError> {
        let span = self.expect("record")?.span;
        let name = self.ident()?;
        self.expect("{")?;
        let mut fields = Vec::new();
        while !self.at("}") {
            let fspan = self.peek().span;
            let fname = self.ident()?;
            self.expect(":")?;
            let ty = self.parse_type()?;
            fields.push(FieldDecl { name: fname, ty, span: fspan });
            if !self.eat(",") {
                break;
            }
        }
        self.expect("}")?;
        Ok(RecordDecl { name, fields, span })
    }

    fn parse_enum(&mut self) -> Result<EnumDecl, ParseError> {
        let span = self.expect("enum")?.span;
        let name = self.ident()?;
        self.expect("{")?;
        let mut variants = Vec::new();
        while !self.at("}") {
            let vspan = self.peek().span;
            let vname = self.ident()?;
            let payload = if self.eat("(") {
                let ty = self.parse_type()?;
                self.expect(")")?;
                Some(ty)
            } else {
                None
            };
            variants.push(VariantDecl { name: vname, payload, span: vspan });
            if !self.eat(",") {
                break;
            }
        }
        self.expect("}")?;
        Ok(EnumDecl { name, variants, span })
    }

    fn parse_alias(&mut self) -> Result<AliasDecl, ParseError> {
        let span = self.expect("type")?.span;
        let name = self.ident()?;
        self.expect("=")?;
        let ty = self.parse_type()?;
        self.expect(";")?;
        Ok(AliasDecl { name, ty, span })
    }

    fn parse_server(&mut self) -> Result<ServerDecl, ParseError> {
        let span = self.expect("server")?.span;
        let name = self.ident()?;
        self.expect("at")?;
        let url = self.expect_kind(TokenKind::Str, "server URL")?.text;
        let auth = if self.eat("auth") {
            if self.eat("env") {
                self.expect("(")?;
                let var = self.expect_kind(TokenKind::Str, "environment variable")?.text;
                self.expect(")")?;
                Some(format!("env({var})"))
            } else {
                self.expect("none")?;
                Some("none".into())
            }
        } else {
            None
        };
        self.expect(";")?;
        Ok(ServerDecl { name, url, auth, span })
    }

    fn parse_tool(&mut self) -> Result<ToolDecl, ParseError> {
        let span = self.expect("tool")?.span;
        let name = self.ident()?;
        let params = self.parse_params()?;
        self.expect("->")?;
        let ret = self.parse_type()?;
        self.expect("from")?;
        let source = if self.eat("host") {
            ToolSource::Host(self.expect_kind(TokenKind::Str, "host adapter name")?.text)
        } else if self.eat("mcp") {
            ToolSource::Mcp(self.ident()?)
        } else {
            return self.err_at(self.peek().span, "expected 'host' or 'mcp' after 'from'");
        };
        let needs = self.parse_needs()?;
        let mut quality = None;
        let mut readonly = false;
        let mut idempotent = false;
        let mut compensate = None;
        while !self.at(";") {
            if self.eat("quality") {
                let token = self.bump();
                quality = Some(token.text.parse::<f64>().map_err(|_| ParseError {
                    message: "quality must be a number in [0,1]".into(),
                    span: token.span,
                })?);
            } else if self.eat("readonly") {
                readonly = true;
            } else if self.eat("idempotent") {
                idempotent = true;
            } else if self.eat("compensate") {
                compensate = Some(self.parse_expr()?);
            } else {
                return self.err_at(
                    self.peek().span,
                    format!("unexpected tool clause '{}'", self.peek().text),
                );
            }
        }
        self.expect(";")?;
        Ok(ToolDecl {
            name,
            params,
            ret,
            source,
            needs,
            quality,
            readonly,
            idempotent,
            compensate,
            span,
        })
    }

    fn parse_fn(&mut self) -> Result<FnDecl, ParseError> {
        let span = self.expect("fn")?.span;
        let name = self.ident()?;
        let params = self.parse_params()?;
        self.expect("->")?;
        let ret = self.parse_type()?;
        let needs = self.parse_needs()?;
        let body = self.parse_block()?;
        Ok(FnDecl { name, params, ret, needs, body, span })
    }

    fn parse_agent(&mut self, external: bool) -> Result<AgentDecl, ParseError> {
        let span = self.expect("agent")?.span;
        let name = self.ident()?;
        let url = if external {
            self.expect("at")?;
            Some(self.expect_kind(TokenKind::Str, "external agent URL")?.text)
        } else {
            None
        };
        self.expect("{")?;
        let mut needs = Vec::new();
        let mut memories = Vec::new();
        let mut intents = Vec::new();
        while !self.at("}") {
            if self.at("needs") {
                needs = self.parse_needs()?;
            } else if self.at("memory") {
                memories.push(self.parse_memory()?);
            } else if self.at("intent") {
                if external {
                    intents.push(self.parse_intent_signature()?);
                } else {
                    intents.push(self.parse_intent()?);
                }
            } else {
                return self.err_at(
                    self.peek().span,
                    format!("expected 'needs', 'memory' or 'intent', got '{}'", self.peek().text),
                );
            }
        }
        self.expect("}")?;
        Ok(AgentDecl { name, needs, memories, intents, external, url, span })
    }

    fn parse_intent_signature(&mut self) -> Result<IntentDecl, ParseError> {
        let span = self.expect("intent")?.span;
        let name = self.ident()?;
        let params = self.parse_params()?;
        self.expect("->")?;
        let ret = self.parse_type()?;
        let needs = self.parse_needs()?;
        let budget = if self.at("budget") { Some(self.parse_budget()?) } else { None };
        self.expect(";")?;
        Ok(IntentDecl {
            name,
            params,
            ret,
            needs,
            budget,
            body: Block { stmts: Vec::new(), tail: None, span },
            span,
        })
    }

    fn parse_intent(&mut self) -> Result<IntentDecl, ParseError> {
        let span = self.expect("intent")?.span;
        let name = self.ident()?;
        let params = self.parse_params()?;
        self.expect("->")?;
        let ret = self.parse_type()?;
        let needs = self.parse_needs()?;
        let budget = if self.at("budget") { Some(self.parse_budget()?) } else { None };
        let body = self.parse_block()?;
        Ok(IntentDecl { name, params, ret, needs, budget, body, span })
    }

    fn parse_memory(&mut self) -> Result<MemoryDecl, ParseError> {
        let span = self.expect("memory")?.span;
        let scope = self.ident()?;
        let name = self.ident()?;
        self.expect(":")?;
        let mut ty = self.parse_type()?;
        let mut value_ty = None;
        if scope == "longterm" {
            self.expect("->")?;
            value_ty = Some(self.parse_type()?);
            ty = Type::Named { name: "Map".into(), args: vec![ty, value_ty.clone().unwrap()] };
        }
        let mut init = None;
        let mut ttl = None;
        let mut max_entries = None;
        if self.eat("=") {
            init = Some(self.parse_expr()?);
        }
        loop {
            if self.eat("ttl") {
                let token = self.bump();
                if token.kind != TokenKind::Duration {
                    return self.err_at(token.span, "ttl requires a duration literal");
                }
                ttl = Some(token.text);
            } else if self.eat("max_entries") {
                let token = self.expect_kind(TokenKind::Int, "max_entries count")?;
                max_entries = Some(token.text.parse().unwrap_or(0));
            } else {
                break;
            }
        }
        self.expect(";")?;
        Ok(MemoryDecl { scope, name, ty, value_ty, init, ttl, max_entries, span })
    }

    fn parse_budget(&mut self) -> Result<Budget, ParseError> {
        let span = self.expect("budget")?.span;
        self.expect("{")?;
        let mut budget = Budget { tokens: None, calls: None, wall: None, usd: None, span };
        while !self.at("}") {
            let key = self.ident()?;
            self.expect(":")?;
            match key.as_str() {
                "tokens" => budget.tokens = Some(self.parse_expr()?),
                "calls" => budget.calls = Some(self.parse_expr()?),
                "usd" => budget.usd = Some(self.parse_expr()?),
                "wall" => {
                    let token = self.bump();
                    if token.kind != TokenKind::Duration {
                        return self.err_at(token.span, "wall budget requires a duration literal");
                    }
                    budget.wall = Some(token.text);
                }
                _ => {
                    return self.err_at(
                        self.peek().span,
                        format!("unknown budget item '{key}'"),
                    )
                }
            }
            if !self.eat(",") {
                break;
            }
        }
        self.expect("}")?;
        Ok(budget)
    }

    fn parse_test(&mut self) -> Result<TestDecl, ParseError> {
        let span = self.expect("test")?.span;
        let name = self.expect_kind(TokenKind::Str, "test name")?.text;
        self.expect("{")?;
        let mut with = Vec::new();
        if self.at("with") {
            self.bump();
            self.expect("{")?;
            while !self.at("}") {
                let bspan = self.peek().span;
                let key = self.parse_provider_key()?;
                self.expect("=")?;
                let value = self.parse_expr()?;
                with.push(ProviderBinding { key, value, span: bspan });
                if !self.eat(",") {
                    break;
                }
            }
            self.expect("}")?;
            self.expect(";")?;
        }
        let body = if self.at("{") {
            let block = self.parse_block()?;
            self.expect("}")?;
            block
        } else {
            let block = self.parse_block_body(span)?;
            self.expect("}")?;
            block
        };
        Ok(TestDecl { name, with, body, span })
    }

    fn parse_provider_key(&mut self) -> Result<String, ParseError> {
        let key = self.ident()?;
        if key == "mcp" && self.eat("(") {
            let server = self.ident()?;
            self.expect(")")?;
            Ok(format!("mcp({server})"))
        } else {
            Ok(key)
        }
    }

    fn parse_run(&mut self) -> Result<RunStmt, ParseError> {
        let span = self.expect("run")?.span;
        let mut path = vec![self.ident()?];
        while self.eat(".") {
            path.push(self.ident()?);
        }
        let args = self.parse_args()?;
        self.expect(";")?;
        Ok(RunStmt { path, args, span })
    }

    fn parse_needs(&mut self) -> Result<Vec<Effect>, ParseError> {
        self.expect("needs")?;
        self.expect("{")?;
        let mut effects = Vec::new();
        while !self.at("}") {
            effects.push(self.parse_effect()?);
            if !self.eat(",") {
                break;
            }
        }
        self.expect("}")?;
        Ok(effects)
    }

    fn parse_effect(&mut self) -> Result<Effect, ParseError> {
        let span = self.peek().span;
        let head = self.ident()?;
        let (kind, pattern) = match head.as_str() {
            "llm" => (EffectKind::Llm, None),
            "clock" => (EffectKind::Clock, None),
            "net" => {
                self.expect(".")?;
                let verb = self.ident()?;
                let kind = match verb.as_str() {
                    "get" => EffectKind::NetGet,
                    "post" => EffectKind::NetPost,
                    _ => return self.err_at(self.peek().span, "expected net.get or net.post"),
                };
                self.expect("(")?;
                let pattern = self.expect_kind(TokenKind::Str, "host pattern")?.text;
                self.expect(")")?;
                (kind, Some(pattern))
            }
            "fs" => {
                self.expect(".")?;
                let verb = self.ident()?;
                let kind = match verb.as_str() {
                    "read" => EffectKind::FsRead,
                    "write" => EffectKind::FsWrite,
                    _ => return self.err_at(self.peek().span, "expected fs.read or fs.write"),
                };
                self.expect("(")?;
                let pattern = self.expect_kind(TokenKind::Str, "path glob")?.text;
                self.expect(")")?;
                (kind, Some(pattern))
            }
            "mcp" => {
                self.expect("(")?;
                let server = self.ident()?;
                self.expect(")")?;
                (EffectKind::Mcp, Some(server))
            }
            other => {
                return self.err_at(span, format!("unknown effect '{other}'"));
            }
        };
        Ok(Effect { kind, pattern, span })
    }

    fn parse_params(&mut self) -> Result<Vec<Param>, ParseError> {
        self.expect("(")?;
        let mut params = Vec::new();
        while !self.at(")") {
            let span = self.peek().span;
            let name = self.ident()?;
            self.expect(":")?;
            let ty = self.parse_type()?;
            let default = if self.eat("=") { Some(self.parse_expr()?) } else { None };
            params.push(Param { name, ty, default, span });
            if !self.eat(",") {
                break;
            }
        }
        self.expect(")")?;
        Ok(params)
    }

    fn parse_type(&mut self) -> Result<Type, ParseError> {
        if self.at("(") && self.peek_n(1).text == ")" {
            self.bump();
            self.bump();
            return Ok(Type::Unit);
        }
        if self.eat("{") {
            let name = self.ident()?;
            self.expect(":")?;
            let base = self.parse_type()?;
            self.expect("|")?;
            let predicate = self.parse_expr()?;
            self.expect("}")?;
            return Ok(Type::Refinement { name, base: Box::new(base), predicate: Box::new(predicate) });
        }
        let name = self.ident()?;
        let mut args = Vec::new();
        if self.eat("<") {
            while !self.at(">") {
                args.push(self.parse_type()?);
                if !self.eat(",") {
                    break;
                }
            }
            self.expect(">")?;
        }
        Ok(Type::Named { name, args })
    }

    fn parse_block(&mut self) -> Result<Block, ParseError> {
        let span = self.peek().span;
        self.expect("{")?;
        let block = self.parse_block_body(span)?;
        self.expect("}")?;
        Ok(block)
    }

    fn parse_block_body(&mut self, span: Span) -> Result<Block, ParseError> {
        let mut stmts = Vec::new();
        let mut tail = None;
        while !self.at("}") && !self.at_eof() {
            if self.starts_stmt() {
                stmts.push(self.parse_stmt()?);
            } else {
                let expr = self.parse_expr()?;
                if self.eat(";") {
                    let espan = expr.span;
                    stmts.push(Stmt { kind: StmtKind::Expr(expr), span: espan });
                } else {
                    tail = Some(expr);
                    break;
                }
            }
        }
        Ok(Block { stmts, tail, span })
    }

    fn starts_stmt(&self) -> bool {
        match self.peek().text.as_str() {
            "let" | "return" | "ensure" | "if" | "for" | "while" | "parallel"
            | "break" | "continue" => true,
            _ => {
                self.peek().kind == TokenKind::Ident
                    && self.peek_n(1).text == "="
                    && self.peek_n(1).kind == TokenKind::Punct
            }
        }
    }

    fn parse_stmt(&mut self) -> Result<Stmt, ParseError> {
        let span = self.peek().span;
        match self.peek().text.as_str() {
            "let" => {
                self.bump();
                let mutable = self.eat("mut");
                let name = self.ident()?;
                let ty = if self.eat(":") { Some(self.parse_type()?) } else { None };
                self.expect("=")?;
                let value = self.parse_expr()?;
                self.expect(";")?;
                Ok(Stmt { kind: StmtKind::Let { name, mutable, ty, value }, span })
            }
            "return" => {
                self.bump();
                let value = if self.at(";") { None } else { Some(self.parse_expr()?) };
                self.expect(";")?;
                Ok(Stmt { kind: StmtKind::Return(value), span })
            }
            "ensure" => {
                self.bump();
                let cond = self.parse_expr()?;
                let else_value = if self.eat("else") { Some(self.parse_expr()?) } else { None };
                self.expect(";")?;
                Ok(Stmt { kind: StmtKind::Ensure { cond, else_value }, span })
            }
            "if" => {
                self.bump();
                let cond = self.parse_expr()?;
                let then_block = self.parse_block()?;
                let else_block = if self.eat("else") {
                    if self.at("if") {
                        let nested = self.parse_stmt()?;
                        Some(Block {
                            stmts: vec![nested],
                            tail: None,
                            span,
                        })
                    } else {
                        Some(self.parse_block()?)
                    }
                } else {
                    None
                };
                Ok(Stmt { kind: StmtKind::If { cond, then_block, else_block }, span })
            }
            "for" => {
                self.bump();
                let var = self.ident()?;
                self.expect("in")?;
                let iter = self.parse_expr()?;
                let body = self.parse_block()?;
                Ok(Stmt { kind: StmtKind::For { var, iter, body }, span })
            }
            "while" => {
                self.bump();
                let cond = self.parse_expr()?;
                let body = self.parse_block()?;
                Ok(Stmt { kind: StmtKind::While { cond, body }, span })
            }
            "parallel" => {
                self.bump();
                self.expect("{")?;
                let mut stmts = Vec::new();
                while !self.at("}") && !self.at_eof() {
                    let stmt = self.parse_stmt()?;
                    if !matches!(stmt.kind, StmtKind::Let { .. }) {
                        return self.err_at(stmt.span, "parallel blocks may contain only let statements");
                    }
                    stmts.push(stmt);
                }
                self.expect("}")?;
                Ok(Stmt { kind: StmtKind::Parallel(stmts), span })
            }
            "break" => {
                self.bump();
                self.expect(";")?;
                Ok(Stmt { kind: StmtKind::Break, span })
            }
            "continue" => {
                self.bump();
                self.expect(";")?;
                Ok(Stmt { kind: StmtKind::Continue, span })
            }
            _ => {
                let name = self.ident()?;
                self.expect("=")?;
                let value = self.parse_expr()?;
                self.expect(";")?;
                Ok(Stmt { kind: StmtKind::Assign { name, value }, span })
            }
        }
    }

    fn parse_expr(&mut self) -> Result<Expr, ParseError> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_and()?;
        while self.at("||") {
            let op = self.bump().text;
            let right = self.parse_and()?;
            let span = left.span;
            left = Expr { kind: ExprKind::Binary { left: Box::new(left), op, right: Box::new(right) }, span };
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_cmp()?;
        while self.at("&&") {
            let op = self.bump().text;
            let right = self.parse_cmp()?;
            let span = left.span;
            left = Expr { kind: ExprKind::Binary { left: Box::new(left), op, right: Box::new(right) }, span };
        }
        Ok(left)
    }

    fn parse_cmp(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_add()?;
        if matches!(self.peek().text.as_str(), "==" | "!=" | "<" | "<=" | ">" | ">=") {
            let op = self.bump().text;
            let right = self.parse_add()?;
            let span = left.span;
            left = Expr { kind: ExprKind::Binary { left: Box::new(left), op, right: Box::new(right) }, span };
        }
        Ok(left)
    }

    fn parse_add(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_mul()?;
        while matches!(self.peek().text.as_str(), "+" | "-") {
            let op = self.bump().text;
            let right = self.parse_mul()?;
            let span = left.span;
            left = Expr { kind: ExprKind::Binary { left: Box::new(left), op, right: Box::new(right) }, span };
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_unary()?;
        while matches!(self.peek().text.as_str(), "*" | "/" | "%") {
            let op = self.bump().text;
            let right = self.parse_unary()?;
            let span = left.span;
            left = Expr { kind: ExprKind::Binary { left: Box::new(left), op, right: Box::new(right) }, span };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        if matches!(self.peek().text.as_str(), "!" | "-") {
            let span = self.peek().span;
            let op = self.bump().text;
            let expr = self.parse_unary()?;
            return Ok(Expr { kind: ExprKind::Unary { op, expr: Box::new(expr) }, span });
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.parse_primary()?;
        loop {
            if self.eat("?") {
                let span = expr.span;
                expr = Expr { kind: ExprKind::Try(Box::new(expr)), span };
            } else if self.eat(".") {
                let name = self.ident()?;
                let span = expr.span;
                expr = Expr { kind: ExprKind::Field { target: Box::new(expr), name }, span };
            } else if self.at("(") {
                let span = expr.span;
                let args = self.parse_args()?;
                expr = Expr { kind: ExprKind::Call { callee: Box::new(expr), args }, span };
            } else if self.eat("[") {
                let index = self.parse_expr()?;
                self.expect("]")?;
                let span = expr.span;
                expr = Expr { kind: ExprKind::Index { target: Box::new(expr), index: Box::new(index) }, span };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        let token = self.peek().clone();
        let span = token.span;
        match token.kind {
            TokenKind::Str => {
                self.bump();
                Ok(Expr { kind: ExprKind::Str(token.text), span })
            }
            TokenKind::Int => {
                self.bump();
                Ok(Expr { kind: ExprKind::Int(token.text.parse().unwrap_or(0)), span })
            }
            TokenKind::Float => {
                self.bump();
                Ok(Expr { kind: ExprKind::Float(token.text.parse().unwrap_or(0.0)), span })
            }
            TokenKind::Duration => {
                self.bump();
                Ok(Expr { kind: ExprKind::Duration(token.text), span })
            }
            TokenKind::Ident => match token.text.as_str() {
                "true" => {
                    self.bump();
                    Ok(Expr { kind: ExprKind::Bool(true), span })
                }
                "false" => {
                    self.bump();
                    Ok(Expr { kind: ExprKind::Bool(false), span })
                }
                "if" => self.parse_if_expr(),
                "match" => self.parse_match_expr(),
                "transaction" => {
                    self.bump();
                    let block = self.parse_block()?;
                    Ok(Expr { kind: ExprKind::Transaction(Box::new(block)), span })
                }
                "retry" => {
                    self.bump();
                    let args = self.parse_args()?;
                    let body = self.parse_block()?;
                    Ok(Expr { kind: ExprKind::Retry { args, body: Box::new(body) }, span })
                }
                "ask" if self.peek_n(1).text == "<" => {
                    self.bump();
                    self.expect("<")?;
                    let ty = self.parse_type()?;
                    self.expect(">")?;
                    let args = self.parse_args()?;
                    Ok(Expr { kind: ExprKind::Ask { ty: Box::new(ty), args }, span })
                }
                _ => {
                    self.bump();
                    let name = token.text;
                    if self.at("{") {
                        self.parse_record_literal(name, span)
                    } else {
                        Ok(Expr { kind: ExprKind::Ident(name), span })
                    }
                }
            },
            TokenKind::Punct if token.text == "(" => {
                self.bump();
                if self.eat(")") {
                    return Ok(Expr { kind: ExprKind::Ident("()".into()), span });
                }
                let expr = self.parse_expr()?;
                self.expect(")")?;
                Ok(expr)
            }
            TokenKind::Punct if token.text == "[" => {
                self.bump();
                let mut items = Vec::new();
                while !self.at("]") {
                    items.push(self.parse_expr()?);
                    if !self.eat(",") {
                        break;
                    }
                }
                self.expect("]")?;
                Ok(Expr { kind: ExprKind::List(items), span })
            }
            TokenKind::Punct if token.text == "{" => {
                self.bump();
                let mut entries = Vec::new();
                while !self.at("}") {
                    let key = self.parse_expr()?;
                    self.expect(":")?;
                    let value = self.parse_expr()?;
                    entries.push((key, value));
                    if !self.eat(",") {
                        break;
                    }
                }
                self.expect("}")?;
                Ok(Expr { kind: ExprKind::Map(entries), span })
            }
            _ => self.err_at(span, format!("unexpected token '{}' in expression", token.text)),
        }
    }

    fn parse_record_literal(&mut self, name: String, span: Span) -> Result<Expr, ParseError> {
        self.expect("{")?;
        let mut fields = Vec::new();
        while !self.at("}") {
            let field = self.ident()?;
            self.expect(":")?;
            let value = self.parse_expr()?;
            fields.push((field, value));
            if !self.eat(",") {
                break;
            }
        }
        self.expect("}")?;
        Ok(Expr { kind: ExprKind::RecordLit { name, fields }, span })
    }

    fn parse_if_expr(&mut self) -> Result<Expr, ParseError> {
        let span = self.expect("if")?.span;
        let cond = self.parse_expr()?;
        let then_block = self.parse_block()?;
        self.expect("else")?;
        let else_branch = if self.at("if") {
            Box::new(self.parse_if_expr()?)
        } else {
            let block = self.parse_block()?;
            Box::new(Expr { kind: ExprKind::Block(Box::new(block.clone())), span: block.span })
        };
        Ok(Expr {
            kind: ExprKind::If { cond: Box::new(cond), then_block: Box::new(then_block), else_branch: Some(else_branch) },
            span,
        })
    }

    fn parse_match_expr(&mut self) -> Result<Expr, ParseError> {
        let span = self.expect("match")?.span;
        let value = self.parse_expr()?;
        self.expect("{")?;
        let mut arms = Vec::new();
        while !self.at("}") {
            let aspan = self.peek().span;
            let pattern = self.parse_pattern()?;
            let guard = if self.eat("if") { Some(self.parse_expr()?) } else { None };
            self.expect("=>")?;
            let body = if self.at("{") {
                let block = self.parse_block()?;
                Expr { kind: ExprKind::Block(Box::new(block.clone())), span: block.span }
            } else {
                self.parse_expr()?
            };
            arms.push(MatchArm { pattern, guard, body, span: aspan });
            if !self.eat(",") {
                continue;
            }
        }
        self.expect("}")?;
        Ok(Expr { kind: ExprKind::Match { value: Box::new(value), arms }, span })
    }

    fn parse_pattern(&mut self) -> Result<String, ParseError> {
        if self.eat("_") {
            return Ok("_".into());
        }
        let token = self.peek().clone();
        match token.kind {
            TokenKind::Str | TokenKind::Int | TokenKind::Float => {
                self.bump();
                Ok(token.text)
            }
            TokenKind::Ident => {
                self.bump();
                let mut pattern = token.text;
                if self.eat(".") {
                    pattern.push('.');
                    pattern.push_str(&self.ident()?);
                }
                if self.eat("(") {
                    pattern.push('(');
                    if !self.at(")") {
                        pattern.push_str(&self.parse_pattern()?);
                    }
                    self.expect(")")?;
                    pattern.push(')');
                }
                Ok(pattern)
            }
            TokenKind::Punct if token.text == "[" => {
                self.bump();
                let mut parts = Vec::new();
                while !self.at("]") {
                    parts.push(self.parse_pattern()?);
                    if !self.eat(",") {
                        break;
                    }
                }
                self.expect("]")?;
                Ok(format!("[{}]", parts.join(", ")))
            }
            _ => self.err_at(token.span, "expected a match pattern"),
        }
    }

    fn parse_args(&mut self) -> Result<Vec<Arg>, ParseError> {
        self.expect("(")?;
        let mut args = Vec::new();
        while !self.at(")") {
            let span = self.peek().span;
            let name = if self.peek().kind == TokenKind::Ident
                && self.peek_n(1).text == ":"
                && self.peek_n(1).kind == TokenKind::Punct
            {
                let name = self.bump().text;
                self.expect(":")?;
                Some(name)
            } else {
                None
            };
            let value = self.parse_expr()?;
            args.push(Arg { name, value, span });
            if !self.eat(",") {
                break;
            }
        }
        self.expect(")")?;
        Ok(args)
    }

    fn peek(&self) -> &Token {
        self.tokens.get(self.pos).unwrap_or_else(|| self.tokens.last().unwrap())
    }

    fn peek_n(&self, n: usize) -> &Token {
        self.tokens.get(self.pos + n).unwrap_or_else(|| self.tokens.last().unwrap())
    }

    fn at(&self, text: &str) -> bool {
        self.peek().text == text
    }

    fn at_eof(&self) -> bool {
        self.peek().kind == TokenKind::Eof
    }

    fn bump(&mut self) -> Token {
        let token = self.peek().clone();
        if !self.at_eof() {
            self.pos += 1;
        }
        token
    }

    fn eat(&mut self, text: &str) -> bool {
        if self.at(text) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn ident(&mut self) -> Result<String, ParseError> {
        let token = self.peek().clone();
        if token.kind == TokenKind::Ident {
            self.bump();
            Ok(token.text)
        } else {
            self.err_at(token.span, format!("expected identifier, got '{}'", token.text))
        }
    }

    fn expect(&mut self, text: &str) -> Result<Token, ParseError> {
        let token = self.peek().clone();
        if token.text == text {
            self.bump();
            Ok(token)
        } else {
            self.err_at(
                token.span,
                format!("expected '{text}', got '{}'", if token.text.is_empty() { "<eof>" } else { &token.text }),
            )
        }
    }

    fn expect_kind(&mut self, kind: TokenKind, hint: &str) -> Result<Token, ParseError> {
        let token = self.peek().clone();
        if token.kind == kind {
            self.bump();
            Ok(token)
        } else {
            self.err_at(token.span, format!("expected {hint}, got '{}'", token.text))
        }
    }

    fn err_at<T>(&self, span: Span, message: impl Into<String>) -> Result<T, ParseError> {
        Err(ParseError { message: message.into(), span })
    }
}
