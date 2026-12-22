use thiserror::Error;
use crate::lexer::{Token, TT};
use crate::nodes::*;

#[derive(Error, Debug)]
#[error("Line {line}: {msg}")]
pub struct ParseError {
    pub line: usize,
    pub msg: String,
}

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self, offset: usize) -> &Token {
        let idx = self.pos + offset;
        self.tokens.get(idx).unwrap_or_else(|| self.tokens.last().unwrap())
    }

    fn advance(&mut self) -> Token {
        let tok = self.tokens[self.pos].clone();
        self.pos += 1;
        tok
    }

    fn check(&self, tt: &TT) -> bool {
        &self.peek(0).tt == tt
    }

    fn check_either(&self, a: &TT, b: &TT) -> bool {
        self.check(a) || self.check(b)
    }

    fn expect(&mut self, tt: TT, hint: &str) -> Result<Token, ParseError> {
        if self.peek(0).tt != tt {
            let tok = self.peek(0);
            let suffix = if hint.is_empty() { String::new() } else { format!(" — {hint}") };
            return Err(ParseError {
                line: tok.line,
                msg: format!("expected {:?}, got {:?} '{}'{}",  tt, tok.tt, tok.value, suffix),
            });
        }
        Ok(self.advance())
    }

    fn match_tt(&mut self, tt: &TT) -> bool {
        if self.check(tt) { self.advance(); true } else { false }
    }

    pub fn parse(&mut self) -> Result<Program, ParseError> {
        let mut agents = Vec::new();
        let mut runs = Vec::new();
        while !self.check(&TT::Eof) {
            if self.check(&TT::Agent) {
                agents.push(self.parse_agent()?);
            } else if self.check(&TT::Run) {
                runs.push(self.parse_run()?);
            } else {
                let tok = self.peek(0);
                return Err(ParseError { line: tok.line, msg: format!("unexpected token '{}'", tok.value) });
            }
        }
        Ok(Program { agents, runs })
    }

    fn parse_agent(&mut self) -> Result<AgentDecl, ParseError> {
        self.expect(TT::Agent, "")?;
        let name = self.expect(TT::Ident, "agent name")?.value;
        self.expect(TT::Capabilities, "")?;
        let capabilities = self.parse_capability_list()?;
        self.expect(TT::LBrace, "")?;
        let mut memories = Vec::new();
        let mut intents = Vec::new();
        while !self.check_either(&TT::RBrace, &TT::Eof) {
            if self.check(&TT::Memory) {
                memories.push(self.parse_memory()?);
            } else if self.check(&TT::Intent) {
                intents.push(self.parse_intent()?);
            } else {
                let tok = self.peek(0);
                return Err(ParseError {
                    line: tok.line,
                    msg: format!("expected 'memory' or 'intent', got '{}'", tok.value),
                });
            }
        }
        self.expect(TT::RBrace, "")?;
        Ok(AgentDecl { name, capabilities, memories, intents })
    }

    fn parse_capability_list(&mut self) -> Result<Vec<String>, ParseError> {
        self.expect(TT::LBracket, "")?;
        let mut caps = Vec::new();
        while !self.check_either(&TT::RBracket, &TT::Eof) {
            caps.push(self.expect(TT::Ident, "capability name")?.value);
            self.match_tt(&TT::Comma);
        }
        self.expect(TT::RBracket, "")?;
        Ok(caps)
    }

    fn parse_memory(&mut self) -> Result<MemoryDecl, ParseError> {
        self.expect(TT::Memory, "")?;
        let scope_tok = self.advance();
        if !matches!(scope_tok.tt, TT::Working | TT::Longterm | TT::Episodic) {
            return Err(ParseError {
                line: scope_tok.line,
                msg: "expected memory scope: working, longterm, or episodic".into(),
            });
        }
        let scope = scope_tok.value;
        let name = self.expect(TT::Ident, "memory name")?.value;
        self.expect(TT::Colon, "")?;
        let value_type = self.parse_type_name()?;
        let ttl = if self.match_tt(&TT::At) {
            Some(self.expect(TT::Ident, "ttl value")?.value)
        } else {
            None
        };
        Ok(MemoryDecl { scope, name, value_type, ttl })
    }

    fn parse_type_name(&mut self) -> Result<String, ParseError> {
        if self.check(&TT::Uncertain) {
            self.advance();
            self.expect(TT::Lt, "")?;
            let mut inner = self.expect(TT::Ident, "type name")?.value;
            if self.check(&TT::LBracket) {
                self.advance();
                self.expect(TT::RBracket, "")?;
                inner.push_str("[]");
            }
            self.expect(TT::Gt, "")?;
            return Ok(format!("Uncertain<{inner}>"));
        }
        let mut name = self.expect(TT::Ident, "type name")?.value;
        if self.check(&TT::LBracket) {
            self.advance();
            self.expect(TT::RBracket, "")?;
            name.push_str("[]");
        }
        Ok(name)
    }

    fn parse_intent(&mut self) -> Result<IntentDecl, ParseError> {
        self.expect(TT::Intent, "")?;
        let description = self.expect(TT::Str, "intent description")?.value;
        self.expect(TT::LBrace, "")?;
        let mut using = Vec::new();
        let mut budget_tokens = None;
        let mut terminate = None;
        let mut steps = Vec::new();
        while !self.check_either(&TT::RBrace, &TT::Eof) {
            if self.check(&TT::Using) {
                using = self.parse_using()?;
            } else if self.check(&TT::Budget) {
                budget_tokens = Some(self.parse_budget()?);
            } else if self.check(&TT::Terminate) {
                terminate = Some(self.parse_terminate()?);
            } else if self.check(&TT::Parallel) {
                steps.push(self.parse_parallel()?);
            } else if self.check(&TT::Transaction) {
                steps.push(self.parse_transaction()?);
            } else if self.check(&TT::Return) {
                steps.push(self.parse_return()?);
            } else {
                steps.push(self.parse_assign_step()?);
            }
        }
        self.expect(TT::RBrace, "")?;
        Ok(IntentDecl { description, using, budget_tokens, terminate, steps })
    }

    fn parse_using(&mut self) -> Result<Vec<String>, ParseError> {
        self.expect(TT::Using, "")?;
        let mut tools = vec![self.expect(TT::Ident, "tool name")?.value];
        while self.match_tt(&TT::Comma) {
            tools.push(self.expect(TT::Ident, "tool name")?.value);
        }
        Ok(tools)
    }

    fn parse_budget(&mut self) -> Result<u32, ParseError> {
        self.expect(TT::Budget, "")?;
        self.expect(TT::Tokens, "")?;
        self.expect(TT::Equals, "")?;
        let val = self.expect(TT::Number, "token count")?.value;
        Ok(val.parse().unwrap_or(0))
    }

    fn parse_terminate(&mut self) -> Result<TerminateCondition, ParseError> {
        self.expect(TT::Terminate, "")?;
        self.expect(TT::When, "")?;
        let condition = self.parse_and_condition()?;
        let max_attempts = if self.match_tt(&TT::Or) {
            self.expect(TT::Ident, "attempts")?;
            self.expect(TT::Gt, "")?;
            let val = self.expect(TT::Number, "attempt count")?.value;
            Some(val.parse().unwrap_or(5))
        } else {
            None
        };
        Ok(TerminateCondition { condition, max_attempts })
    }

    fn parse_and_condition(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_comparison()?;
        while self.check(&TT::And) {
            let op = self.advance().value;
            let right = self.parse_comparison()?;
            left = Expr::Binary { left: Box::new(left), op, right: Box::new(right) };
        }
        Ok(left)
    }

    fn parse_parallel(&mut self) -> Result<Step, ParseError> {
        self.expect(TT::Parallel, "")?;
        self.expect(TT::LBrace, "")?;
        let mut steps = Vec::new();
        while !self.check_either(&TT::RBrace, &TT::Eof) {
            steps.push(self.parse_assign_step()?);
        }
        self.expect(TT::RBrace, "")?;
        Ok(Step::Parallel(steps))
    }

    fn parse_transaction(&mut self) -> Result<Step, ParseError> {
        self.expect(TT::Transaction, "")?;
        self.expect(TT::LBrace, "")?;
        let mut steps = Vec::new();
        while !self.check_either(&TT::RBrace, &TT::Eof) {
            steps.push(self.parse_assign_step()?);
        }
        self.expect(TT::RBrace, "")?;
        Ok(Step::Transaction(steps))
    }

    fn parse_return(&mut self) -> Result<Step, ParseError> {
        let line = self.peek(0).line;
        self.expect(TT::Return, "")?;
        Ok(Step::Return(self.parse_expr()?, line))
    }

    fn parse_assign_step(&mut self) -> Result<Step, ParseError> {
        let name_tok = self.expect(TT::Ident, "variable name")?;
        let name = name_tok.value;
        let line = name_tok.line;
        let type_ann = if self.match_tt(&TT::Colon) {
            Some(self.parse_type_name()?)
        } else {
            None
        };
        self.expect(TT::Equals, "")?;
        let expr = self.parse_expr()?;
        Ok(Step::Assign { name, type_ann, expr, line })
    }

    fn parse_expr(&mut self) -> Result<Expr, ParseError> {
        self.parse_logical()
    }

    fn parse_logical(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_comparison()?;
        while matches!(self.peek(0).tt, TT::And | TT::Or) {
            let op = self.advance().value;
            let right = self.parse_comparison()?;
            left = Expr::Binary { left: Box::new(left), op, right: Box::new(right) };
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_primary()?;
        while matches!(self.peek(0).tt, TT::Gt | TT::Lt | TT::GtEq | TT::LtEq) {
            let op = self.advance().value;
            let right = self.parse_primary()?;
            left = Expr::Binary { left: Box::new(left), op, right: Box::new(right) };
        }
        Ok(left)
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        let tok = self.peek(0).clone();
        match &tok.tt {
            TT::Confidence => {
                self.advance();
                self.expect(TT::LParen, "")?;
                let target = self.parse_expr()?;
                self.expect(TT::RParen, "")?;
                Ok(Expr::Confidence(Box::new(target)))
            }
            TT::Str => {
                self.advance();
                Ok(Expr::Str(tok.value))
            }
            TT::Number | TT::Float => {
                self.advance();
                Ok(Expr::Num(tok.value.parse().unwrap_or(0.0)))
            }
            TT::Ident => {
                self.advance();
                let mut node = Expr::Ident(tok.value);
                loop {
                    if self.check(&TT::LParen) {
                        self.advance();
                        let mut args = Vec::new();
                        while !self.check_either(&TT::RParen, &TT::Eof) {
                            args.push(self.parse_expr()?);
                            self.match_tt(&TT::Comma);
                        }
                        self.expect(TT::RParen, "")?;
                        let func = match &node {
                            Expr::Ident(name) => name.clone(),
                            _ => "unknown".into(),
                        };
                        node = Expr::Call { func, args };
                    } else if self.check(&TT::LBracket) {
                        self.advance();
                        let idx = self.parse_expr()?;
                        self.expect(TT::RBracket, "")?;
                        node = Expr::Index { target: Box::new(node), index: Box::new(idx) };
                    } else if self.check(&TT::Dot) {
                        self.advance();
                        if self.check(&TT::Str) {
                            // Agent."intent desc"(args) — cross-agent call
                            let intent = self.advance().value;
                            self.expect(TT::LParen, "agent call arguments")?;
                            let mut call_args = Vec::new();
                            while !self.check_either(&TT::RParen, &TT::Eof) {
                                call_args.push(self.parse_expr()?);
                                self.match_tt(&TT::Comma);
                            }
                            self.expect(TT::RParen, "")?;
                            let agent = match node {
                                Expr::Ident(ref name) => name.clone(),
                                _ => return Err(ParseError {
                                    line: tok.line,
                                    msg: "agent name must be a simple identifier".into(),
                                }),
                            };
                            node = Expr::AgentCall { agent, intent, args: call_args };
                        } else {
                            let attr = self.expect(TT::Ident, "attribute name")?.value;
                            node = Expr::Attr { target: Box::new(node), attr };
                        }
                    } else {
                        break;
                    }
                }
                Ok(node)
            }
            _ => Err(ParseError {
                line: tok.line,
                msg: format!("unexpected token '{}' in expression", tok.value),
            }),
        }
    }

    fn parse_run(&mut self) -> Result<RunStmt, ParseError> {
        self.expect(TT::Run, "")?;
        let agent = self.expect(TT::Ident, "agent name")?.value;
        self.expect(TT::Dot, "")?;
        let intent_desc = self.expect(TT::Str, "intent description")?.value;
        self.expect(TT::LParen, "")?;
        let mut args = Vec::new();
        while !self.check_either(&TT::RParen, &TT::Eof) {
            args.push(self.parse_expr()?);
            self.match_tt(&TT::Comma);
        }
        self.expect(TT::RParen, "")?;
        Ok(RunStmt { agent, intent_desc, args })
    }
}
