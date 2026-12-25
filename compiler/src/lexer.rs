use crate::diag::{Diagnostic, Span};

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Import,
    Fn,
    Struct,
    Enum,
    Let,
    Mut,
    If,
    Else,
    While,
    For,
    In,
    Return,
    Match,
    Test,
    True,
    False,
    Ident(String),
    Int(i64),
    Float(f64),
    Str(String),

    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    EqEq,
    BangEq,
    Lt,
    Le,
    Gt,
    Ge,
    AndAnd,
    OrOr,
    Bang,
    Eq,
    Arrow,
    FatArrow,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Colon,
    Semi,
    Dot,
    Question,
    Eof,
}

pub struct Lexer<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(src: &'a str) -> Self {
        Lexer {
            src,
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    pub fn tokenize(mut self) -> Result<Vec<Token>, Diagnostic> {
        let mut tokens = Vec::new();
        loop {
            self.skip_trivia()?;
            let start = self.pos;
            if self.pos >= self.bytes.len() {
                tokens.push(Token {
                    kind: TokenKind::Eof,
                    span: Span::new(start, start),
                });
                break;
            }
            let kind = self.lex_token()?;
            tokens.push(Token {
                kind,
                span: Span::new(start, self.pos),
            });
        }
        Ok(tokens)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<u8> {
        self.bytes.get(self.pos + offset).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        Some(b)
    }

    fn skip_trivia(&mut self) -> Result<(), Diagnostic> {
        loop {
            match self.peek() {
                Some(b' ') | Some(b'\t') | Some(b'\r') | Some(b'\n') => {
                    self.pos += 1;
                }
                Some(b'/') if self.peek_at(1) == Some(b'/') => {
                    self.pos += 2;
                    while let Some(b) = self.peek() {
                        if b == b'\n' {
                            break;
                        }
                        self.pos += 1;
                    }
                }
                Some(b'/') if self.peek_at(1) == Some(b'*') => {
                    let start = self.pos;
                    self.pos += 2;
                    let mut closed = false;
                    while self.pos < self.bytes.len() {
                        if self.peek() == Some(b'*') && self.peek_at(1) == Some(b'/') {
                            self.pos += 2;
                            closed = true;
                            break;
                        }
                        self.pos += 1;
                    }
                    if !closed {
                        return Err(Diagnostic::new(
                            "E_LEX",
                            "unterminated block comment",
                            Span::new(start, self.pos),
                        ));
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn lex_token(&mut self) -> Result<TokenKind, Diagnostic> {
        let start = self.pos;
        let b = self.bytes[self.pos];
        match b {
            b'0'..=b'9' => self.lex_number(),
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => self.lex_ident(),
            b'"' => self.lex_string(),
            b'+' => {
                self.pos += 1;
                Ok(TokenKind::Plus)
            }
            b'-' => {
                self.pos += 1;
                if self.peek() == Some(b'>') {
                    self.pos += 1;
                    Ok(TokenKind::Arrow)
                } else {
                    Ok(TokenKind::Minus)
                }
            }
            b'*' => {
                self.pos += 1;
                Ok(TokenKind::Star)
            }
            b'/' => {
                self.pos += 1;
                Ok(TokenKind::Slash)
            }
            b'%' => {
                self.pos += 1;
                Ok(TokenKind::Percent)
            }
            b'(' => {
                self.pos += 1;
                Ok(TokenKind::LParen)
            }
            b')' => {
                self.pos += 1;
                Ok(TokenKind::RParen)
            }
            b'{' => {
                self.pos += 1;
                Ok(TokenKind::LBrace)
            }
            b'}' => {
                self.pos += 1;
                Ok(TokenKind::RBrace)
            }
            b'[' => {
                self.pos += 1;
                Ok(TokenKind::LBracket)
            }
            b']' => {
                self.pos += 1;
                Ok(TokenKind::RBracket)
            }
            b',' => {
                self.pos += 1;
                Ok(TokenKind::Comma)
            }
            b':' => {
                self.pos += 1;
                Ok(TokenKind::Colon)
            }
            b';' => {
                self.pos += 1;
                Ok(TokenKind::Semi)
            }
            b'.' => {
                self.pos += 1;
                Ok(TokenKind::Dot)
            }
            b'?' => {
                self.pos += 1;
                Ok(TokenKind::Question)
            }
            b'=' => {
                self.pos += 1;
                match self.peek() {
                    Some(b'=') => {
                        self.pos += 1;
                        Ok(TokenKind::EqEq)
                    }
                    Some(b'>') => {
                        self.pos += 1;
                        Ok(TokenKind::FatArrow)
                    }
                    _ => Ok(TokenKind::Eq),
                }
            }
            b'!' => {
                self.pos += 1;
                if self.peek() == Some(b'=') {
                    self.pos += 1;
                    Ok(TokenKind::BangEq)
                } else {
                    Ok(TokenKind::Bang)
                }
            }
            b'<' => {
                self.pos += 1;
                if self.peek() == Some(b'=') {
                    self.pos += 1;
                    Ok(TokenKind::Le)
                } else {
                    Ok(TokenKind::Lt)
                }
            }
            b'>' => {
                self.pos += 1;
                if self.peek() == Some(b'=') {
                    self.pos += 1;
                    Ok(TokenKind::Ge)
                } else {
                    Ok(TokenKind::Gt)
                }
            }
            b'&' => {
                self.pos += 1;
                if self.peek() == Some(b'&') {
                    self.pos += 1;
                    Ok(TokenKind::AndAnd)
                } else {
                    Err(Diagnostic::new(
                        "E_LEX",
                        "unexpected character `&` (did you mean `&&`?)",
                        Span::new(start, self.pos),
                    ))
                }
            }
            b'|' => {
                self.pos += 1;
                if self.peek() == Some(b'|') {
                    self.pos += 1;
                    Ok(TokenKind::OrOr)
                } else {
                    Err(Diagnostic::new(
                        "E_LEX",
                        "unexpected character `|` (did you mean `||`?)",
                        Span::new(start, self.pos),
                    ))
                }
            }
            _ => {
                let ch = self.src[self.pos..].chars().next().unwrap_or('?');
                self.pos += ch.len_utf8();
                Err(Diagnostic::new(
                    "E_LEX",
                    format!("unexpected character `{}`", ch),
                    Span::new(start, self.pos),
                ))
            }
        }
    }

    fn lex_ident(&mut self) -> Result<TokenKind, Diagnostic> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_alphanumeric() || b == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        let text = &self.src[start..self.pos];
        if text.starts_with("__") {
            return Err(Diagnostic::new(
                "E_RESERVED_IDENT",
                format!("identifier `{}` is reserved; names may not start with `__`", text),
                Span::new(start, self.pos),
            ));
        }
        let kind = match text {
            "import" => TokenKind::Import,
            "fn" => TokenKind::Fn,
            "struct" => TokenKind::Struct,
            "enum" => TokenKind::Enum,
            "let" => TokenKind::Let,
            "mut" => TokenKind::Mut,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "while" => TokenKind::While,
            "for" => TokenKind::For,
            "in" => TokenKind::In,
            "return" => TokenKind::Return,
            "match" => TokenKind::Match,
            "test" => TokenKind::Test,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            other => TokenKind::Ident(other.to_string()),
        };
        Ok(kind)
    }

    fn lex_number(&mut self) -> Result<TokenKind, Diagnostic> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() || b == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        let int_end = self.pos;
        let mut is_float = false;
        if self.peek() == Some(b'.')
            && self.peek_at(1).map(|b| b.is_ascii_digit()).unwrap_or(false)
        {
            is_float = true;
            self.pos += 1;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() || b == b'_' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        let raw = &self.src[start..self.pos];
        let clean: String = raw.chars().filter(|c| *c != '_').collect();
        if clean.is_empty() || clean == "." {
            return Err(Diagnostic::new(
                "E_LEX",
                "malformed number literal",
                Span::new(start, self.pos),
            ));
        }
        if is_float {
            let v: f64 = clean.parse().map_err(|_| {
                Diagnostic::new(
                    "E_LEX",
                    format!("invalid float literal `{}`", raw),
                    Span::new(start, self.pos),
                )
            })?;
            if !v.is_finite() {
                return Err(Diagnostic::new(
                    "E_LEX",
                    format!("float literal `{}` is out of range", raw),
                    Span::new(start, self.pos),
                ));
            }
            Ok(TokenKind::Float(v))
        } else {
            let _ = int_end;
            let v: i64 = clean.parse().map_err(|_| {
                Diagnostic::new(
                    "E_LEX",
                    format!("integer literal `{}` is out of range for Int", raw),
                    Span::new(start, self.pos),
                )
            })?;
            Ok(TokenKind::Int(v))
        }
    }

    fn lex_string(&mut self) -> Result<TokenKind, Diagnostic> {
        let start = self.pos;
        self.pos += 1; // opening quote
        let mut out = String::new();
        loop {
            let Some(b) = self.peek() else {
                return Err(Diagnostic::new(
                    "E_LEX",
                    "unterminated string literal",
                    Span::new(start, self.pos),
                ));
            };
            match b {
                b'"' => {
                    self.pos += 1;
                    return Ok(TokenKind::Str(out));
                }
                b'\n' | b'\r' => {
                    return Err(Diagnostic::new(
                        "E_LEX",
                        "unterminated string literal",
                        Span::new(start, self.pos),
                    ));
                }
                b'\\' => {
                    self.pos += 1;
                    let Some(esc) = self.bump() else {
                        return Err(Diagnostic::new(
                            "E_LEX",
                            "unterminated string literal",
                            Span::new(start, self.pos),
                        ));
                    };
                    match esc {
                        b'n' => out.push('\n'),
                        b't' => out.push('\t'),
                        b'r' => out.push('\r'),
                        b'\\' => out.push('\\'),
                        b'"' => out.push('"'),
                        b'0' => out.push('\0'),
                        other => {
                            return Err(Diagnostic::new(
                                "E_LEX",
                                format!("invalid escape sequence `\\{}`", other as char),
                                Span::new(self.pos - 2, self.pos),
                            ));
                        }
                    }
                }
                _ => {
                    let ch = self.src[self.pos..].chars().next().unwrap();
                    self.pos += ch.len_utf8();
                    out.push(ch);
                }
            }
        }
    }
}
