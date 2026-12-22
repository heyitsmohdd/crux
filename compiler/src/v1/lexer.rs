use std::fmt;

use super::ast::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Ident,
    Str,
    Int,
    Float,
    Duration,
    Punct,
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub text: String,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct LexError {
    pub message: String,
    pub span: Span,
}

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.span.line, self.span.col, self.message)
    }
}

pub struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    col: usize,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        Self { chars: source.chars().collect(), pos: 0, line: 1, col: 1 }
    }

    pub fn tokenize(mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();
        loop {
            self.skip_space_and_comments();
            let span = Span::new(self.line, self.col);
            let Some(ch) = self.peek(0) else { break };

            if ch == '"' {
                let text = self.read_string()?;
                tokens.push(Token { kind: TokenKind::Str, text, span });
                continue;
            }
            if ch.is_ascii_digit() {
                let (kind, text) = self.read_number()?;
                tokens.push(Token { kind, text, span });
                continue;
            }
            if ch.is_alphabetic() || ch == '_' {
                let text = self.read_ident();
                tokens.push(Token { kind: TokenKind::Ident, text, span });
                continue;
            }

            let text = self.read_punct()?;
            tokens.push(Token { kind: TokenKind::Punct, text, span });
        }
        tokens.push(Token {
            kind: TokenKind::Eof,
            text: String::new(),
            span: Span::new(self.line, self.col),
        });
        Ok(tokens)
    }

    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.chars.get(self.pos).copied()?;
        self.pos += 1;
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn skip_space_and_comments(&mut self) {
        loop {
            while matches!(self.peek(0), Some(' ' | '\t' | '\r' | '\n')) {
                self.bump();
            }
            if self.peek(0) == Some('/') && self.peek(1) == Some('/') {
                while let Some(ch) = self.peek(0) {
                    if ch == '\n' {
                        break;
                    }
                    self.bump();
                }
                continue;
            }
            break;
        }
    }

    fn read_string(&mut self) -> Result<String, LexError> {
        let start = Span::new(self.line, self.col);
        let triple = self.peek(1) == Some('"') && self.peek(2) == Some('"');
        let quote_count = if triple { 3 } else { 1 };
        for _ in 0..quote_count {
            self.bump();
        }

        let mut out = String::new();
        loop {
            let Some(ch) = self.peek(0) else {
                return Err(LexError { message: "unterminated string".into(), span: start });
            };
            if triple {
                if ch == '"' && self.peek(1) == Some('"') && self.peek(2) == Some('"') {
                    self.bump();
                    self.bump();
                    self.bump();
                    return Ok(out);
                }
            } else if ch == '"' {
                self.bump();
                return Ok(out);
            }

            self.bump();
            if ch != '\\' {
                out.push(ch);
                continue;
            }
            let Some(esc) = self.bump() else {
                return Err(LexError { message: "unterminated escape".into(), span: start });
            };
            out.push(match esc {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                '"' => '"',
                '\\' => '\\',
                '{' => '{',
                '}' => '}',
                other => other,
            });
        }
    }

    fn read_number(&mut self) -> Result<(TokenKind, String), LexError> {
        let start = Span::new(self.line, self.col);
        let mut text = String::new();
        let mut is_float = false;

        while let Some(ch) = self.peek(0) {
            if ch.is_ascii_digit() || ch == '_' {
                self.bump();
                if ch != '_' {
                    text.push(ch);
                }
            } else {
                break;
            }
        }

        if self.peek(0) == Some('.') && matches!(self.peek(1), Some(c) if c.is_ascii_digit()) {
            is_float = true;
            text.push('.');
            self.bump();
            while let Some(ch) = self.peek(0) {
                if ch.is_ascii_digit() || ch == '_' {
                    self.bump();
                    if ch != '_' {
                        text.push(ch);
                    }
                } else {
                    break;
                }
            }
        }

        if matches!(self.peek(0), Some('e' | 'E')) {
            let mut look = 1;
            if matches!(self.peek(look), Some('+' | '-')) {
                look += 1;
            }
            if matches!(self.peek(look), Some(c) if c.is_ascii_digit()) {
                is_float = true;
                text.push(self.bump().unwrap());
                if matches!(self.peek(0), Some('+' | '-')) {
                    text.push(self.bump().unwrap());
                }
                while matches!(self.peek(0), Some(c) if c.is_ascii_digit()) {
                    text.push(self.bump().unwrap());
                }
            }
        }

        if !is_float {
            let unit = match (self.peek(0), self.peek(1)) {
                (Some('m'), Some('s')) => Some("ms"),
                (Some('s'), _) => Some("s"),
                (Some('m'), _) => Some("m"),
                (Some('h'), _) => Some("h"),
                (Some('d'), _) => Some("d"),
                _ => None,
            };
            if let Some(unit) = unit {
                if unit == "ms" {
                    self.bump();
                    self.bump();
                } else {
                    self.bump();
                }
                text.push_str(unit);
                return Ok((TokenKind::Duration, text));
            }
        }

        if text.is_empty() {
            return Err(LexError { message: "invalid number".into(), span: start });
        }
        Ok((if is_float { TokenKind::Float } else { TokenKind::Int }, text))
    }

    fn read_ident(&mut self) -> String {
        let mut text = String::new();
        while let Some(ch) = self.peek(0) {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                text.push(self.bump().unwrap());
            } else {
                break;
            }
        }
        text
    }

    fn read_punct(&mut self) -> Result<String, LexError> {
        let span = Span::new(self.line, self.col);
        let two = match (self.peek(0), self.peek(1)) {
            (Some('-'), Some('>')) => Some("->"),
            (Some('='), Some('>')) => Some("=>"),
            (Some('='), Some('=')) => Some("=="),
            (Some('!'), Some('=')) => Some("!="),
            (Some('<'), Some('=')) => Some("<="),
            (Some('>'), Some('=')) => Some(">="),
            (Some('&'), Some('&')) => Some("&&"),
            (Some('|'), Some('|')) => Some("||"),
            _ => None,
        };
        if let Some(text) = two {
            self.bump();
            self.bump();
            return Ok(text.into());
        }
        let ch = self.bump().unwrap();
        if "+-*/%!?:;,.(){}[]<>|=".contains(ch) {
            Ok(ch.to_string())
        } else {
            Err(LexError { message: format!("unexpected character '{ch}'"), span })
        }
    }
}
