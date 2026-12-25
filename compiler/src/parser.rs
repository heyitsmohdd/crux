use crate::ast::*;
use crate::diag::{Diagnostic, Span};
use crate::lexer::{Token, TokenKind};

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    next_expr_id: u32,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser {
            tokens,
            pos: 0,
            next_expr_id: 0,
        }
    }

    pub fn parse(mut self) -> Result<Program, Diagnostic> {
        let mut items = Vec::new();
        while !self.at(&TokenKind::Eof) {
            items.push(self.parse_item()?);
        }
        Ok(Program {
            items,
            expr_count: self.next_expr_id,
        })
    }

    fn at(&self, kind: &TokenKind) -> bool {
        &self.peek().kind == kind
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn peek_span(&self) -> Span {
        self.peek().span
    }

    fn advance(&mut self) -> Token {
        let tok = self.tokens[self.pos.min(self.tokens.len() - 1)].clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        tok
    }

    fn expect(&mut self, kind: TokenKind, what: &str) -> Result<Token, Diagnostic> {
        if self.at(&kind) {
            Ok(self.advance())
        } else {
            Err(Diagnostic::new(
                "E_SYNTAX",
                format!("expected {}", what),
                self.peek_span(),
            ))
        }
    }

    fn expect_ident(&mut self, what: &str) -> Result<(String, Span), Diagnostic> {
        match &self.peek().kind {
            TokenKind::Ident(name) => {
                let name = name.clone();
                let span = self.advance().span;
                Ok((name, span))
            }
            _ => Err(Diagnostic::new(
                "E_SYNTAX",
                format!("expected {}", what),
                self.peek_span(),
            )),
        }
    }

    fn mk(&mut self, kind: ExprKind, span: Span) -> Expr {
        let id = self.next_expr_id;
        self.next_expr_id += 1;
        Expr { id, kind, span }
    }

    fn parse_item(&mut self) -> Result<Item, Diagnostic> {
        match &self.peek().kind {
            TokenKind::Import => self.parse_import(),
            TokenKind::Fn => self.parse_fn(),
            TokenKind::Struct => self.parse_struct(),
            TokenKind::Enum => self.parse_enum(),
            TokenKind::Test => self.parse_test(),
            _ => Err(Diagnostic::new(
                "E_SYNTAX",
                "expected top-level declaration (`import`, `fn`, `struct`, `enum`, or `test`)",
                self.peek_span(),
            )),
        }
    }

    fn parse_import(&mut self) -> Result<Item, Diagnostic> {
        let start = self.advance().span;
        let mut alias = None;
        if let TokenKind::Ident(_) = &self.peek().kind {
            alias = Some(self.expect_ident("import alias")?);
        }
        let (path, path_span) = match &self.peek().kind {
            TokenKind::Str(s) => {
                let s = s.clone();
                let span = self.advance().span;
                (s, span)
            }
            _ => {
                return Err(Diagnostic::new(
                    "E_SYNTAX",
                    "expected a quoted import path",
                    self.peek_span(),
                ));
            }
        };
        let mut span = start.join(path_span);
        if self.at(&TokenKind::Semi) {
            span = span.join(self.advance().span);
        }
        Ok(Item::Import(ImportDecl {
            alias,
            path,
            path_span,
            span,
        }))
    }

    fn parse_fn(&mut self) -> Result<Item, Diagnostic> {
        let start = self.advance().span;
        let (name, name_span) = self.expect_ident("function name")?;
        self.expect(TokenKind::LParen, "`(`")?;
        let mut params = Vec::new();
        if !self.at(&TokenKind::RParen) {
            loop {
                let (pname, pspan) = self.expect_ident("parameter name")?;
                self.expect(TokenKind::Colon, "`:` after parameter name")?;
                let ty = self.parse_type()?;
                let span = pspan.join(ty.span);
                params.push(Param {
                    name: pname,
                    name_span: pspan,
                    ty,
                    span,
                });
                if self.at(&TokenKind::Comma) {
                    self.advance();
                    if self.at(&TokenKind::RParen) {
                        break;
                    }
                } else {
                    break;
                }
            }
        }
        self.expect(TokenKind::RParen, "`)`")?;
        let ret = if self.at(&TokenKind::Arrow) {
            self.advance();
            Some(self.parse_type()?)
        } else {
            None
        };
        let body = self.parse_block()?;
        let span = start.join(body.span);
        Ok(Item::Fn(FnDecl {
            name,
            name_span,
            params,
            ret,
            body,
            span,
            reserved_names: Vec::new(),
        }))
    }

    fn parse_struct(&mut self) -> Result<Item, Diagnostic> {
        let start = self.advance().span;
        let (name, name_span) = self.expect_ident("struct name")?;
        self.expect(TokenKind::LBrace, "`{`")?;
        let mut fields = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            let (fname, fspan) = self.expect_ident("field name")?;
            self.expect(TokenKind::Colon, "`:` after field name")?;
            let ty = self.parse_type()?;
            let span = fspan.join(ty.span);
            fields.push(FieldDecl {
                name: fname,
                name_span: fspan,
                ty,
                span,
            });
            if self.at(&TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }
        let end = self.expect(TokenKind::RBrace, "`}`")?;
        Ok(Item::Struct(StructDecl {
            name,
            name_span,
            fields,
            span: start.join(end.span),
        }))
    }

    fn parse_enum(&mut self) -> Result<Item, Diagnostic> {
        let start = self.advance().span;
        let (name, name_span) = self.expect_ident("enum name")?;
        self.expect(TokenKind::LBrace, "`{`")?;
        let mut variants = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            let (vname, vspan) = self.expect_ident("variant name")?;
            let mut payload = Vec::new();
            let mut end_span = vspan;
            if self.at(&TokenKind::LParen) {
                self.advance();
                if !self.at(&TokenKind::RParen) {
                    loop {
                        payload.push(self.parse_type()?);
                        if self.at(&TokenKind::Comma) {
                            self.advance();
                            if self.at(&TokenKind::RParen) {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                }
                end_span = self.expect(TokenKind::RParen, "`)`")?.span;
            }
            variants.push(VariantDecl {
                name: vname,
                name_span: vspan,
                payload,
                span: vspan.join(end_span),
            });
            if self.at(&TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }
        let end = self.expect(TokenKind::RBrace, "`}`")?;
        Ok(Item::Enum(EnumDecl {
            name,
            name_span,
            variants,
            span: start.join(end.span),
        }))
    }

    fn parse_test(&mut self) -> Result<Item, Diagnostic> {
        let start = self.advance().span;
        let (name, name_span) = match &self.peek().kind {
            TokenKind::Str(s) => {
                let s = s.clone();
                let span = self.advance().span;
                (s, span)
            }
            _ => {
                return Err(Diagnostic::new(
                    "E_SYNTAX",
                    "expected string name after `test`",
                    self.peek_span(),
                ));
            }
        };
        let body = self.parse_block()?;
        let span = start.join(body.span);
        Ok(Item::Test(TestDecl {
            name,
            name_span,
            body,
            span,
            reserved_names: Vec::new(),
        }))
    }

    fn parse_type(&mut self) -> Result<TypeExpr, Diagnostic> {
        let (mut name, mut name_span) = self.expect_ident("type name")?;
        if self.at(&TokenKind::Dot) {
            self.advance();
            let (member, member_span) = self.expect_ident("type name")?;
            name = format!("{}.{}", name, member);
            name_span = name_span.join(member_span);
        }
        if name == "List" && self.at(&TokenKind::Lt) {
            self.advance();
            let inner = self.parse_type()?;
            let end = self.expect(TokenKind::Gt, "`>`")?;
            Ok(TypeExpr {
                kind: TypeExprKind::List(Box::new(inner)),
                span: name_span.join(end.span),
            })
        } else if name == "Option" && self.at(&TokenKind::Lt) {
            self.advance();
            let inner = self.parse_type()?;
            let end = self.expect(TokenKind::Gt, "`>`")?;
            Ok(TypeExpr {
                kind: TypeExprKind::Option(Box::new(inner)),
                span: name_span.join(end.span),
            })
        } else if name == "Result" && self.at(&TokenKind::Lt) {
            self.advance();
            let ok = self.parse_type()?;
            self.expect(TokenKind::Comma, "`,` between Result type arguments")?;
            let err = self.parse_type()?;
            let end = self.expect(TokenKind::Gt, "`>`")?;
            Ok(TypeExpr {
                kind: TypeExprKind::Result(Box::new(ok), Box::new(err)),
                span: name_span.join(end.span),
            })
        } else {
            Ok(TypeExpr {
                kind: TypeExprKind::Named(name),
                span: name_span,
            })
        }
    }

    fn parse_block(&mut self) -> Result<Block, Diagnostic> {
        let lbrace = self.expect(TokenKind::LBrace, "`{`")?;
        let mut stmts = Vec::new();
        let mut tail = None;
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            match &self.peek().kind {
                TokenKind::Let => stmts.push(Stmt::Let(self.parse_let()?)),
                TokenKind::Return => stmts.push(Stmt::Return(self.parse_return()?)),
                TokenKind::While => stmts.push(Stmt::While(self.parse_while()?)),
                TokenKind::For => stmts.push(Stmt::For(self.parse_for()?)),
                _ => {
                    let e = self.parse_expr(true)?;
                    if self.at(&TokenKind::Semi) {
                        self.advance();
                        stmts.push(Stmt::Expr(e));
                    } else if self.at(&TokenKind::RBrace) {
                        tail = Some(Box::new(e));
                        break;
                    } else if is_block_like(&e) {
                        stmts.push(Stmt::Expr(e));
                    } else {
                        return Err(Diagnostic::new(
                            "E_SYNTAX",
                            "expected `;` or `}` after expression",
                            self.peek_span(),
                        ));
                    }
                }
            }
        }
        let rbrace = self.expect(TokenKind::RBrace, "`}`")?;
        Ok(Block {
            stmts,
            tail,
            span: lbrace.span.join(rbrace.span),
        })
    }

    fn parse_let(&mut self) -> Result<LetStmt, Diagnostic> {
        let start = self.advance().span;
        let mutable = if self.at(&TokenKind::Mut) {
            self.advance();
            true
        } else {
            false
        };
        let (name, name_span) = self.expect_ident("variable name")?;
        let ty = if self.at(&TokenKind::Colon) {
            self.advance();
            Some(self.parse_type()?)
        } else {
            None
        };
        self.expect(TokenKind::Eq, "`=`")?;
        let value = self.parse_expr(true)?;
        let semi = self.expect(TokenKind::Semi, "`;`")?;
        Ok(LetStmt {
            name,
            name_span,
            mutable,
            ty,
            value,
            span: start.join(semi.span),
        })
    }

    fn parse_return(&mut self) -> Result<ReturnStmt, Diagnostic> {
        let start = self.advance().span;
        let value = if self.at(&TokenKind::Semi) {
            None
        } else {
            Some(self.parse_expr(true)?)
        };
        let semi = self.expect(TokenKind::Semi, "`;`")?;
        Ok(ReturnStmt {
            value,
            span: start.join(semi.span),
        })
    }

    fn parse_while(&mut self) -> Result<WhileStmt, Diagnostic> {
        let start = self.advance().span;
        let cond = self.parse_expr(false)?;
        let body = self.parse_block()?;
        Ok(WhileStmt {
            cond,
            body: body.clone(),
            span: start.join(body.span),
        })
    }

    fn parse_for(&mut self) -> Result<ForStmt, Diagnostic> {
        let start = self.advance().span;
        let (first, first_span) = self.expect_ident("loop variable")?;
        let (index, item) = if self.at(&TokenKind::Comma) {
            self.advance();
            let second = self.expect_ident("loop variable")?;
            (Some((first, first_span)), second)
        } else {
            (None, (first, first_span))
        };
        self.expect(TokenKind::In, "`in`")?;
        let iter = self.parse_expr(false)?;
        let body = self.parse_block()?;
        Ok(ForStmt {
            index,
            item,
            iter,
            span: start.join(body.span),
            body,
        })
    }

    fn parse_expr(&mut self, allow_struct: bool) -> Result<Expr, Diagnostic> {
        self.parse_assignment(allow_struct)
    }

    fn parse_assignment(&mut self, allow_struct: bool) -> Result<Expr, Diagnostic> {
        let left = self.parse_or(allow_struct)?;
        if self.at(&TokenKind::Eq) {
            self.advance();
            let right = self.parse_assignment(allow_struct)?;
            let span = left.span.join(right.span);
            Ok(self.mk(
                ExprKind::Assign {
                    target: Box::new(left),
                    value: Box::new(right),
                },
                span,
            ))
        } else {
            Ok(left)
        }
    }

    fn parse_or(&mut self, allow_struct: bool) -> Result<Expr, Diagnostic> {
        let mut left = self.parse_and(allow_struct)?;
        while self.at(&TokenKind::OrOr) {
            self.advance();
            let right = self.parse_and(allow_struct)?;
            let span = left.span.join(right.span);
            left = self.mk(
                ExprKind::Binary {
                    op: BinaryOp::Or,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            );
        }
        Ok(left)
    }

    fn parse_and(&mut self, allow_struct: bool) -> Result<Expr, Diagnostic> {
        let mut left = self.parse_equality(allow_struct)?;
        while self.at(&TokenKind::AndAnd) {
            self.advance();
            let right = self.parse_equality(allow_struct)?;
            let span = left.span.join(right.span);
            left = self.mk(
                ExprKind::Binary {
                    op: BinaryOp::And,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            );
        }
        Ok(left)
    }

    fn parse_equality(&mut self, allow_struct: bool) -> Result<Expr, Diagnostic> {
        let mut left = self.parse_comparison(allow_struct)?;
        loop {
            let op = if self.at(&TokenKind::EqEq) {
                BinaryOp::Eq
            } else if self.at(&TokenKind::BangEq) {
                BinaryOp::Ne
            } else {
                break;
            };
            self.advance();
            let right = self.parse_comparison(allow_struct)?;
            let span = left.span.join(right.span);
            left = self.mk(
                ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            );
        }
        Ok(left)
    }

    fn parse_comparison(&mut self, allow_struct: bool) -> Result<Expr, Diagnostic> {
        let mut left = self.parse_additive(allow_struct)?;
        loop {
            let op = if self.at(&TokenKind::Lt) {
                BinaryOp::Lt
            } else if self.at(&TokenKind::Le) {
                BinaryOp::Le
            } else if self.at(&TokenKind::Gt) {
                BinaryOp::Gt
            } else if self.at(&TokenKind::Ge) {
                BinaryOp::Ge
            } else {
                break;
            };
            self.advance();
            let right = self.parse_additive(allow_struct)?;
            let span = left.span.join(right.span);
            left = self.mk(
                ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            );
        }
        Ok(left)
    }

    fn parse_additive(&mut self, allow_struct: bool) -> Result<Expr, Diagnostic> {
        let mut left = self.parse_multiplicative(allow_struct)?;
        loop {
            let op = if self.at(&TokenKind::Plus) {
                BinaryOp::Add
            } else if self.at(&TokenKind::Minus) {
                BinaryOp::Sub
            } else {
                break;
            };
            self.advance();
            let right = self.parse_multiplicative(allow_struct)?;
            let span = left.span.join(right.span);
            left = self.mk(
                ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            );
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self, allow_struct: bool) -> Result<Expr, Diagnostic> {
        let mut left = self.parse_unary(allow_struct)?;
        loop {
            let op = if self.at(&TokenKind::Star) {
                BinaryOp::Mul
            } else if self.at(&TokenKind::Slash) {
                BinaryOp::Div
            } else if self.at(&TokenKind::Percent) {
                BinaryOp::Rem
            } else {
                break;
            };
            self.advance();
            let right = self.parse_unary(allow_struct)?;
            let span = left.span.join(right.span);
            left = self.mk(
                ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            );
        }
        Ok(left)
    }

    fn parse_unary(&mut self, allow_struct: bool) -> Result<Expr, Diagnostic> {
        let op = if self.at(&TokenKind::Bang) {
            Some(UnaryOp::Not)
        } else if self.at(&TokenKind::Minus) {
            Some(UnaryOp::Neg)
        } else {
            None
        };
        if let Some(op) = op {
            let start = self.advance().span;
            let inner = self.parse_unary(allow_struct)?;
            let span = start.join(inner.span);
            Ok(self.mk(
                ExprKind::Unary {
                    op,
                    expr: Box::new(inner),
                },
                span,
            ))
        } else {
            self.parse_postfix(allow_struct)
        }
    }

    fn parse_postfix(&mut self, allow_struct: bool) -> Result<Expr, Diagnostic> {
        let mut expr = self.parse_primary(allow_struct)?;
        loop {
            if self.at(&TokenKind::LParen) {
                self.advance();
                let mut args = Vec::new();
                if !self.at(&TokenKind::RParen) {
                    loop {
                        args.push(self.parse_expr(true)?);
                        if self.at(&TokenKind::Comma) {
                            self.advance();
                            if self.at(&TokenKind::RParen) {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                }
                let end = self.expect(TokenKind::RParen, "`)`")?;
                let span = expr.span.join(end.span);
                expr = self.mk(
                    ExprKind::Call {
                        callee: Box::new(expr),
                        args,
                    },
                    span,
                );
            } else if self.at(&TokenKind::Dot) {
                self.advance();
                let (name, name_span) = self.expect_ident("field or variant name")?;
                if allow_struct && self.at(&TokenKind::LBrace) {
                    if let ExprKind::Var(module) = &expr.kind {
                        let full_name = format!("{}.{}", module, name);
                        let full_name_span = expr.span.join(name_span);
                        expr = self.parse_struct_lit_fields(full_name, full_name_span, expr.span)?;
                        continue;
                    }
                }
                let span = expr.span.join(name_span);
                expr = self.mk(
                    ExprKind::Field {
                        base: Box::new(expr),
                        name,
                        name_span,
                    },
                    span,
                );
            } else if self.at(&TokenKind::LBracket) {
                self.advance();
                let index = self.parse_expr(true)?;
                let end = self.expect(TokenKind::RBracket, "`]`")?;
                let span = expr.span.join(end.span);
                expr = self.mk(
                    ExprKind::Index {
                        base: Box::new(expr),
                        index: Box::new(index),
                    },
                    span,
                );
            } else if self.at(&TokenKind::Question) {
                let end = self.advance().span;
                let span = expr.span.join(end);
                expr = self.mk(ExprKind::Try(Box::new(expr)), span);
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self, allow_struct: bool) -> Result<Expr, Diagnostic> {
        match &self.peek().kind {
            TokenKind::Int(v) => {
                let v = *v;
                let span = self.advance().span;
                Ok(self.mk(ExprKind::Int(v), span))
            }
            TokenKind::Float(v) => {
                let v = *v;
                let span = self.advance().span;
                Ok(self.mk(ExprKind::Float(v), span))
            }
            TokenKind::True => {
                let span = self.advance().span;
                Ok(self.mk(ExprKind::Bool(true), span))
            }
            TokenKind::False => {
                let span = self.advance().span;
                Ok(self.mk(ExprKind::Bool(false), span))
            }
            TokenKind::Str(s) => {
                let s = s.clone();
                let span = self.advance().span;
                Ok(self.mk(ExprKind::String(s), span))
            }
            TokenKind::Ident(name) => {
                let name = name.clone();
                let span = self.advance().span;
                if allow_struct && self.at(&TokenKind::LBrace) {
                    self.parse_struct_lit_fields(name, span, span)
                } else {
                    Ok(self.mk(ExprKind::Var(name), span))
                }
            }
            TokenKind::LParen => {
                self.advance();
                let e = self.parse_expr(true)?;
                self.expect(TokenKind::RParen, "`)`")?;
                Ok(e)
            }
            TokenKind::LBracket => {
                let start = self.advance().span;
                let mut elems = Vec::new();
                if !self.at(&TokenKind::RBracket) {
                    loop {
                        elems.push(self.parse_expr(true)?);
                        if self.at(&TokenKind::Comma) {
                            self.advance();
                            if self.at(&TokenKind::RBracket) {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                }
                let end = self.expect(TokenKind::RBracket, "`]`")?;
                Ok(self.mk(ExprKind::ListLit(elems), start.join(end.span)))
            }
            TokenKind::LBrace => {
                let block = self.parse_block()?;
                let span = block.span;
                Ok(self.mk(ExprKind::Block(block), span))
            }
            TokenKind::If => {
                let start = self.advance().span;
                self.parse_if_after_keyword(start)
            }
            TokenKind::Match => self.parse_match(),
            _ => Err(Diagnostic::new(
                "E_SYNTAX",
                "expected expression",
                self.peek_span(),
            )),
        }
    }

    fn parse_struct_lit_fields(
        &mut self,
        name: String,
        name_span: Span,
        start: Span,
    ) -> Result<Expr, Diagnostic> {
        self.expect(TokenKind::LBrace, "`{`")?;
        let mut fields = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            let (fname, fspan) = self.expect_ident("field name")?;
            self.expect(TokenKind::Colon, "`:` after field name")?;
            let value = self.parse_expr(true)?;
            fields.push((fname, fspan, value));
            if self.at(&TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }
        let end = self.expect(TokenKind::RBrace, "`}`")?;
        let full = start.join(end.span);
        Ok(self.mk(
            ExprKind::StructLit {
                name,
                name_span,
                fields,
            },
            full,
        ))
    }

    fn parse_if_after_keyword(&mut self, start: Span) -> Result<Expr, Diagnostic> {
        let cond = self.parse_expr(false)?;
        let then_block = self.parse_block()?;
        let mut end = then_block.span;
        let else_branch = if self.at(&TokenKind::Else) {
            self.advance();
            if self.at(&TokenKind::If) {
                let nested_start = self.advance().span;
                let nested = self.parse_if_after_keyword(nested_start)?;
                end = nested.span;
                Some(ElseBranch::If(Box::new(nested)))
            } else {
                let block = self.parse_block()?;
                end = block.span;
                Some(ElseBranch::Block(block))
            }
        } else {
            None
        };
        Ok(self.mk(
            ExprKind::If {
                cond: Box::new(cond),
                then_block,
                else_branch,
            },
            start.join(end),
        ))
    }

    fn parse_match(&mut self) -> Result<Expr, Diagnostic> {
        let start = self.advance().span;
        let scrutinee = self.parse_expr(false)?;
        self.expect(TokenKind::LBrace, "`{`")?;
        let mut arms = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            let pattern = self.parse_pattern()?;
            self.expect(TokenKind::FatArrow, "`=>`")?;
            let body = self.parse_expr(true)?;
            let span = pattern.span.join(body.span);
            arms.push(MatchArm {
                pattern,
                body,
                span,
            });
            if self.at(&TokenKind::Comma) {
                self.advance();
                if self.at(&TokenKind::RBrace) {
                    break;
                }
            } else if self.at(&TokenKind::RBrace) {
                break;
            } else {
                return Err(Diagnostic::new(
                    "E_SYNTAX",
                    "expected `,` or `}` after match arm",
                    self.peek_span(),
                ));
            }
        }
        let end = self.expect(TokenKind::RBrace, "`}`")?;
        Ok(self.mk(
            ExprKind::Match {
                scrutinee: Box::new(scrutinee),
                arms,
            },
            start.join(end.span),
        ))
    }

    fn parse_pattern(&mut self) -> Result<Pattern, Diagnostic> {
        match &self.peek().kind {
            TokenKind::Int(v) => {
                let v = *v;
                let span = self.advance().span;
                Ok(Pattern {
                    kind: PatternKind::Int(v),
                    span,
                })
            }
            TokenKind::Minus => {
                let start = self.advance().span;
                match &self.peek().kind {
                    TokenKind::Int(v) => {
                        let v = *v;
                        let end = self.advance().span;
                        let neg = v.checked_neg().ok_or_else(|| {
                            Diagnostic::new(
                                "E_LEX",
                                "integer pattern is out of range for Int",
                                start.join(end),
                            )
                        })?;
                        Ok(Pattern {
                            kind: PatternKind::Int(neg),
                            span: start.join(end),
                        })
                    }
                    _ => Err(Diagnostic::new(
                        "E_SYNTAX",
                        "expected integer after `-` in pattern",
                        self.peek_span(),
                    )),
                }
            }
            TokenKind::Str(s) => {
                let s = s.clone();
                let span = self.advance().span;
                Ok(Pattern {
                    kind: PatternKind::String(s),
                    span,
                })
            }
            TokenKind::True => {
                let span = self.advance().span;
                Ok(Pattern {
                    kind: PatternKind::Bool(true),
                    span,
                })
            }
            TokenKind::False => {
                let span = self.advance().span;
                Ok(Pattern {
                    kind: PatternKind::Bool(false),
                    span,
                })
            }
            TokenKind::Ident(name) => {
                let name = name.clone();
                let span = self.advance().span;
                if name == "_" {
                    return Ok(Pattern {
                        kind: PatternKind::Wildcard,
                        span,
                    });
                }
                if name == "None" {
                    if self.at(&TokenKind::LParen) {
                        return Err(Diagnostic::new(
                            "E_SYNTAX",
                            "`None` pattern does not take a payload",
                            span,
                        ));
                    }
                    return Ok(Pattern {
                        kind: PatternKind::OptionNone,
                        span,
                    });
                }
                if name == "Some" || name == "Ok" || name == "Err" {
                    if !self.at(&TokenKind::LParen) {
                        return Err(Diagnostic::new(
                            "E_SYNTAX",
                            format!("`{}` pattern requires a payload, e.g. `{}(x)`", name, name),
                            span,
                        ));
                    }
                    self.advance();
                    let inner = self.parse_pattern()?;
                    let end = self.expect(TokenKind::RParen, "`)`")?.span;
                    let kind = match name.as_str() {
                        "Some" => PatternKind::OptionSome(Box::new(inner)),
                        "Ok" => PatternKind::ResultOk(Box::new(inner)),
                        "Err" => PatternKind::ResultErr(Box::new(inner)),
                        _ => unreachable!(),
                    };
                    return Ok(Pattern {
                        kind,
                        span: span.join(end),
                    });
                }
                if self.at(&TokenKind::Dot) {
                    self.advance();
                    let (second, second_span) = self.expect_ident("variant name")?;
                    let (enum_name, enum_span, variant, variant_span) =
                        if self.at(&TokenKind::Dot) {
                            self.advance();
                            let (third, third_span) = self.expect_ident("variant name")?;
                            (
                                format!("{}.{}", name, second),
                                span.join(second_span),
                                third,
                                third_span,
                            )
                        } else {
                            (name, span, second, second_span)
                        };
                    let mut args = Vec::new();
                    let mut end = variant_span;
                    if self.at(&TokenKind::LParen) {
                        self.advance();
                        if !self.at(&TokenKind::RParen) {
                            loop {
                                args.push(self.parse_pattern()?);
                                if self.at(&TokenKind::Comma) {
                                    self.advance();
                                    if self.at(&TokenKind::RParen) {
                                        break;
                                    }
                                } else {
                                    break;
                                }
                            }
                        }
                        end = self.expect(TokenKind::RParen, "`)`")?.span;
                    }
                    Ok(Pattern {
                        kind: PatternKind::Variant {
                            enum_name,
                            enum_span,
                            variant,
                            variant_span,
                            args,
                        },
                        span: span.join(end),
                    })
                } else {
                    Ok(Pattern {
                        kind: PatternKind::Bind(name),
                        span,
                    })
                }
            }
            _ => Err(Diagnostic::new(
                "E_SYNTAX",
                "expected pattern",
                self.peek_span(),
            )),
        }
    }
}

fn is_block_like(e: &Expr) -> bool {
    matches!(
        e.kind,
        ExprKind::If { .. } | ExprKind::Match { .. } | ExprKind::Block(_)
    )
}
