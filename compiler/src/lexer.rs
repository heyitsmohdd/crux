use thiserror::Error;

#[derive(Debug, Clone, PartialEq)]
pub enum TT {
    Agent, Capabilities, Intent,
    Using, Budget, Terminate,
    When, Memory, Working,
    Longterm, Episodic, Parallel,
    Return, Run, Transaction,
    Or, And, Confidence,
    Uncertain, Tokens,
    Ident, Str, Number, Float,
    LBrace, RBrace, LBracket, RBracket,
    LParen, RParen, Lt, Gt,
    Colon, Comma, Dot, Arrow,
    Equals, GtEq, LtEq, At,
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub tt: TT,
    pub value: String,
    pub line: usize,
}

#[derive(Error, Debug)]
#[error("Line {line}: {msg}")]
pub struct LexError {
    pub line: usize,
    pub msg: String,
}

pub struct Lexer {
    source: Vec<char>,
    pos: usize,
    line: usize,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        Self { source: source.chars().collect(), pos: 0, line: 1 }
    }

    fn peek(&self, offset: usize) -> char {
        self.source.get(self.pos + offset).copied().unwrap_or('\0')
    }

    fn advance(&mut self) -> char {
        let ch = self.source[self.pos];
        self.pos += 1;
        if ch == '\n' { self.line += 1; }
        ch
    }

    fn skip_whitespace_and_comments(&mut self) {
        loop {
            let ch = self.peek(0);
            if matches!(ch, ' ' | '\t' | '\r' | '\n') {
                self.advance();
            } else if ch == '/' && self.peek(1) == '/' {
                while self.pos < self.source.len() && self.peek(0) != '\n' {
                    self.advance();
                }
            } else {
                break;
            }
        }
    }

    fn read_string(&mut self) -> Result<String, LexError> {
        self.advance();
        let mut result = String::new();
        while self.pos < self.source.len() && self.peek(0) != '"' {
            result.push(self.advance());
        }
        if self.pos >= self.source.len() {
            return Err(LexError { line: self.line, msg: "unterminated string".into() });
        }
        self.advance();
        Ok(result)
    }

    fn read_number(&mut self) -> (String, bool) {
        let mut result = String::new();
        let mut is_float = false;
        while self.pos < self.source.len() {
            let ch = self.peek(0);
            if ch.is_ascii_digit() || ch == '.' || ch == '_' {
                self.advance();
                if ch == '.' { is_float = true; }
                if ch != '_' { result.push(ch); }
            } else {
                break;
            }
        }
        (result, is_float)
    }

    fn read_ident(&mut self) -> String {
        let mut result = String::new();
        while self.pos < self.source.len() {
            let ch = self.peek(0);
            if ch.is_alphanumeric() || ch == '_' {
                result.push(self.advance());
            } else {
                break;
            }
        }
        result
    }

    fn keyword(s: &str) -> Option<TT> {
        match s {
            "agent"       => Some(TT::Agent),
            "capabilities"=> Some(TT::Capabilities),
            "intent"      => Some(TT::Intent),
            "using"       => Some(TT::Using),
            "budget"      => Some(TT::Budget),
            "terminate"   => Some(TT::Terminate),
            "when"        => Some(TT::When),
            "memory"      => Some(TT::Memory),
            "working"     => Some(TT::Working),
            "longterm"    => Some(TT::Longterm),
            "episodic"    => Some(TT::Episodic),
            "parallel"    => Some(TT::Parallel),
            "return"      => Some(TT::Return),
            "run"         => Some(TT::Run),
            "transaction" => Some(TT::Transaction),
            "or"          => Some(TT::Or),
            "and"         => Some(TT::And),
            "confidence"  => Some(TT::Confidence),
            "Uncertain"   => Some(TT::Uncertain),
            "tokens"      => Some(TT::Tokens),
            _             => None,
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();
        loop {
            self.skip_whitespace_and_comments();
            if self.pos >= self.source.len() { break; }

            let ch = self.peek(0);
            let ln = self.line;

            let tok = match ch {
                '"' => {
                    let s = self.read_string()?;
                    Token { tt: TT::Str, value: s, line: ln }
                }
                c if c.is_ascii_digit() => {
                    let (val, is_float) = self.read_number();
                    Token { tt: if is_float { TT::Float } else { TT::Number }, value: val, line: ln }
                }
                c if c.is_alphabetic() || c == '_' => {
                    let ident = self.read_ident();
                    let tt = Self::keyword(&ident).unwrap_or(TT::Ident);
                    Token { tt, value: ident, line: ln }
                }
                '-' if self.peek(1) == '>' => {
                    self.advance(); self.advance();
                    Token { tt: TT::Arrow, value: "->".into(), line: ln }
                }
                '>' if self.peek(1) == '=' => {
                    self.advance(); self.advance();
                    Token { tt: TT::GtEq, value: ">=".into(), line: ln }
                }
                '<' if self.peek(1) == '=' => {
                    self.advance(); self.advance();
                    Token { tt: TT::LtEq, value: "<=".into(), line: ln }
                }
                '>' => { self.advance(); Token { tt: TT::Gt,       value: ">".into(), line: ln } }
                '<' => { self.advance(); Token { tt: TT::Lt,       value: "<".into(), line: ln } }
                '{' => { self.advance(); Token { tt: TT::LBrace,   value: "{".into(), line: ln } }
                '}' => { self.advance(); Token { tt: TT::RBrace,   value: "}".into(), line: ln } }
                '[' => { self.advance(); Token { tt: TT::LBracket, value: "[".into(), line: ln } }
                ']' => { self.advance(); Token { tt: TT::RBracket, value: "]".into(), line: ln } }
                '(' => { self.advance(); Token { tt: TT::LParen,   value: "(".into(), line: ln } }
                ')' => { self.advance(); Token { tt: TT::RParen,   value: ")".into(), line: ln } }
                ':' => { self.advance(); Token { tt: TT::Colon,    value: ":".into(), line: ln } }
                ',' => { self.advance(); Token { tt: TT::Comma,    value: ",".into(), line: ln } }
                '.' => { self.advance(); Token { tt: TT::Dot,      value: ".".into(), line: ln } }
                '@' => { self.advance(); Token { tt: TT::At,       value: "@".into(), line: ln } }
                '=' => { self.advance(); Token { tt: TT::Equals,   value: "=".into(), line: ln } }
                _ => return Err(LexError { line: ln, msg: format!("unknown character '{ch}'") }),
            };
            tokens.push(tok);
        }
        tokens.push(Token { tt: TT::Eof, value: String::new(), line: self.line });
        Ok(tokens)
    }
}
