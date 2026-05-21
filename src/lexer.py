from dataclasses import dataclass
from enum import Enum, auto
from typing import List


class TT(Enum):
    AGENT = auto(); CAPABILITIES = auto(); INTENT = auto()
    USING = auto(); BUDGET = auto(); TERMINATE = auto()
    WHEN = auto(); MEMORY = auto(); WORKING = auto()
    LONGTERM = auto(); EPISODIC = auto(); PARALLEL = auto()
    RETURN = auto(); RUN = auto(); TRANSACTION = auto()
    OR = auto(); AND = auto(); CONFIDENCE = auto()
    UNCERTAIN = auto(); TOKENS = auto()
    IDENT = auto(); STRING = auto(); NUMBER = auto(); FLOAT = auto()
    LBRACE = auto(); RBRACE = auto(); LBRACKET = auto(); RBRACKET = auto()
    LPAREN = auto(); RPAREN = auto(); LT = auto(); GT = auto()
    COLON = auto(); COMMA = auto(); DOT = auto(); ARROW = auto()
    EQUALS = auto(); GT_EQ = auto(); LT_EQ = auto(); AT = auto()
    EOF = auto()


KEYWORDS = {
    'agent': TT.AGENT, 'capabilities': TT.CAPABILITIES, 'intent': TT.INTENT,
    'using': TT.USING, 'budget': TT.BUDGET, 'terminate': TT.TERMINATE,
    'when': TT.WHEN, 'memory': TT.MEMORY, 'working': TT.WORKING,
    'longterm': TT.LONGTERM, 'episodic': TT.EPISODIC, 'parallel': TT.PARALLEL,
    'return': TT.RETURN, 'run': TT.RUN, 'transaction': TT.TRANSACTION,
    'or': TT.OR, 'and': TT.AND, 'confidence': TT.CONFIDENCE,
    'Uncertain': TT.UNCERTAIN, 'tokens': TT.TOKENS,
}

SYM_MAP = {
    '{': TT.LBRACE, '}': TT.RBRACE, '[': TT.LBRACKET, ']': TT.RBRACKET,
    '(': TT.LPAREN, ')': TT.RPAREN, ':': TT.COLON, ',': TT.COMMA,
    '.': TT.DOT, '@': TT.AT, '=': TT.EQUALS,
}


@dataclass
class Token:
    type: TT
    value: str
    line: int


class LexError(Exception):
    pass


class Lexer:
    def __init__(self, source: str):
        self.source = source
        self.pos = 0
        self.line = 1

    def peek(self, offset: int = 0) -> str:
        idx = self.pos + offset
        return self.source[idx] if idx < len(self.source) else '\0'

    def advance(self) -> str:
        ch = self.source[self.pos]
        self.pos += 1
        if ch == '\n':
            self.line += 1
        return ch

    def skip_whitespace_and_comments(self):
        while self.pos < len(self.source):
            ch = self.peek()
            if ch in ' \t\r\n':
                self.advance()
            elif ch == '/' and self.peek(1) == '/':
                while self.pos < len(self.source) and self.peek() != '\n':
                    self.advance()
            else:
                break

    def read_string(self) -> str:
        self.advance()
        result = []
        while self.pos < len(self.source) and self.peek() != '"':
            result.append(self.advance())
        if self.pos >= len(self.source):
            raise LexError(f"Line {self.line}: unterminated string")
        self.advance()
        return ''.join(result)

    def read_number(self) -> tuple[str, bool]:
        result = []
        is_float = False
        while self.pos < len(self.source) and (self.peek().isdigit() or self.peek() in '._'):
            ch = self.advance()
            if ch == '.':
                is_float = True
            if ch != '_':
                result.append(ch)
        return ''.join(result), is_float

    def read_ident(self) -> str:
        result = []
        while self.pos < len(self.source) and (self.peek().isalnum() or self.peek() == '_'):
            result.append(self.advance())
        return ''.join(result)

    def tokenize(self) -> List[Token]:
        tokens = []
        while True:
            self.skip_whitespace_and_comments()
            if self.pos >= len(self.source):
                break

            ch = self.peek()
            ln = self.line

            if ch == '"':
                tokens.append(Token(TT.STRING, self.read_string(), ln))
            elif ch.isdigit():
                value, is_float = self.read_number()
                tokens.append(Token(TT.FLOAT if is_float else TT.NUMBER, value, ln))
            elif ch.isalpha() or ch == '_':
                value = self.read_ident()
                tokens.append(Token(KEYWORDS.get(value, TT.IDENT), value, ln))
            elif ch == '-' and self.peek(1) == '>':
                self.advance(); self.advance()
                tokens.append(Token(TT.ARROW, '->', ln))
            elif ch == '>' and self.peek(1) == '=':
                self.advance(); self.advance()
                tokens.append(Token(TT.GT_EQ, '>=', ln))
            elif ch == '<' and self.peek(1) == '=':
                self.advance(); self.advance()
                tokens.append(Token(TT.LT_EQ, '<=', ln))
            elif ch == '>':
                self.advance()
                tokens.append(Token(TT.GT, '>', ln))
            elif ch == '<':
                self.advance()
                tokens.append(Token(TT.LT, '<', ln))
            elif ch in SYM_MAP:
                self.advance()
                tokens.append(Token(SYM_MAP[ch], ch, ln))
            else:
                raise LexError(f"Line {self.line}: unknown character '{ch}'")

        tokens.append(Token(TT.EOF, '', self.line))
        return tokens
