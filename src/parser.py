from typing import List, Optional, Any
from .lexer import Token, TT
from .nodes import (
    Program, AgentDecl, MemoryDecl, IntentDecl, TerminateCondition,
    AssignStep, ReturnStep, ParallelBlock, TransactionBlock,
    CallExpr, Identifier, StringLit, NumberLit, IndexExpr, AttrExpr,
    BinaryExpr, ConfidenceExpr, UncertainTypeNode, RunStmt,
)


class ParseError(Exception):
    pass


class Parser:
    def __init__(self, tokens: List[Token]):
        self.tokens = tokens
        self.pos = 0

    def peek(self, offset: int = 0) -> Token:
        idx = self.pos + offset
        return self.tokens[idx] if idx < len(self.tokens) else self.tokens[-1]

    def advance(self) -> Token:
        tok = self.tokens[self.pos]
        self.pos += 1
        return tok

    def check(self, *types: TT) -> bool:
        return self.peek().type in types

    def expect(self, tt: TT, msg: str = '') -> Token:
        if self.peek().type != tt:
            tok = self.peek()
            raise ParseError(
                f"Line {tok.line}: expected {tt.name}, got {tok.type.name} '{tok.value}'"
                + (f" — {msg}" if msg else "")
            )
        return self.advance()

    def match(self, *types: TT) -> Optional[Token]:
        if self.check(*types):
            return self.advance()
        return None

    # ── top level ──────────────────────────────────────────────────────────────

    def parse(self) -> Program:
        agents = []
        runs = []
        while not self.check(TT.EOF):
            if self.check(TT.AGENT):
                agents.append(self.parse_agent())
            elif self.check(TT.RUN):
                runs.append(self.parse_run())
            else:
                tok = self.peek()
                raise ParseError(f"Line {tok.line}: unexpected token '{tok.value}'")
        return Program(agents=agents, runs=runs)

    # ── agent ──────────────────────────────────────────────────────────────────

    def parse_agent(self) -> AgentDecl:
        self.expect(TT.AGENT)
        name = self.expect(TT.IDENT, "agent name").value
        self.expect(TT.CAPABILITIES)
        caps = self.parse_capability_list()
        self.expect(TT.LBRACE)
        memories = []
        intents = []
        while not self.check(TT.RBRACE, TT.EOF):
            if self.check(TT.MEMORY):
                memories.append(self.parse_memory())
            elif self.check(TT.INTENT):
                intents.append(self.parse_intent())
            else:
                tok = self.peek()
                raise ParseError(f"Line {tok.line}: expected 'memory' or 'intent', got '{tok.value}'")
        self.expect(TT.RBRACE)
        return AgentDecl(name=name, capabilities=caps, memories=memories, intents=intents)

    def parse_capability_list(self) -> List[str]:
        self.expect(TT.LBRACKET)
        caps = []
        while not self.check(TT.RBRACKET, TT.EOF):
            caps.append(self.expect(TT.IDENT, "capability name").value)
            self.match(TT.COMMA)
        self.expect(TT.RBRACKET)
        return caps

    def parse_memory(self) -> MemoryDecl:
        self.expect(TT.MEMORY)
        scope_tok = self.advance()
        if scope_tok.type not in (TT.WORKING, TT.LONGTERM, TT.EPISODIC):
            raise ParseError(f"Line {scope_tok.line}: expected memory scope (working/longterm/episodic)")
        scope = scope_tok.value
        name = self.expect(TT.IDENT, "memory name").value
        self.expect(TT.COLON)
        value_type = self.parse_type_name()
        ttl = None
        if self.match(TT.AT):
            ttl_val = self.expect(TT.IDENT, "ttl value").value
            ttl = ttl_val
        return MemoryDecl(scope=scope, name=name, value_type=value_type, ttl=ttl)

    def parse_type_name(self) -> str:
        if self.check(TT.UNCERTAIN):
            self.advance()
            self.expect(TT.LT)
            inner = self.expect(TT.IDENT).value
            if self.check(TT.LBRACKET):
                self.advance(); self.expect(TT.RBRACKET)
                inner += '[]'
            self.expect(TT.GT)
            return f"Uncertain<{inner}>"
        name = self.expect(TT.IDENT).value
        if self.check(TT.LBRACKET):
            self.advance(); self.expect(TT.RBRACKET)
            name += '[]'
        return name

    # ── intent ─────────────────────────────────────────────────────────────────

    def parse_intent(self) -> IntentDecl:
        self.expect(TT.INTENT)
        description = self.expect(TT.STRING, "intent description").value
        self.expect(TT.LBRACE)

        using = []
        budget_tokens = None
        terminate = None
        steps = []

        while not self.check(TT.RBRACE, TT.EOF):
            if self.check(TT.USING):
                using = self.parse_using()
            elif self.check(TT.BUDGET):
                budget_tokens = self.parse_budget()
            elif self.check(TT.TERMINATE):
                terminate = self.parse_terminate()
            elif self.check(TT.PARALLEL):
                steps.append(self.parse_parallel())
            elif self.check(TT.TRANSACTION):
                steps.append(self.parse_transaction())
            elif self.check(TT.RETURN):
                steps.append(self.parse_return())
            else:
                steps.append(self.parse_assign_step())

        self.expect(TT.RBRACE)
        return IntentDecl(
            description=description, using=using, budget_tokens=budget_tokens,
            terminate=terminate, steps=steps,
        )

    def parse_using(self) -> List[str]:
        self.expect(TT.USING)
        tools = []
        tools.append(self.expect(TT.IDENT).value)
        while self.match(TT.COMMA):
            tools.append(self.expect(TT.IDENT).value)
        return tools

    def parse_budget(self) -> int:
        self.expect(TT.BUDGET)
        self.expect(TT.TOKENS)
        self.expect(TT.EQUALS)
        return int(self.expect(TT.NUMBER).value)

    def parse_terminate(self) -> TerminateCondition:
        self.expect(TT.TERMINATE)
        self.expect(TT.WHEN)
        cond = self.parse_expr()
        max_attempts = None
        if self.match(TT.OR):
            # attempts > N
            self.expect(TT.IDENT, "attempts")
            self.expect(TT.GT)
            max_attempts = int(self.expect(TT.NUMBER).value)
        return TerminateCondition(condition=cond, max_attempts=max_attempts)

    def parse_parallel(self) -> ParallelBlock:
        self.expect(TT.PARALLEL)
        self.expect(TT.LBRACE)
        steps = []
        while not self.check(TT.RBRACE, TT.EOF):
            steps.append(self.parse_assign_step())
        self.expect(TT.RBRACE)
        return ParallelBlock(steps=steps)

    def parse_transaction(self) -> TransactionBlock:
        self.expect(TT.TRANSACTION)
        self.expect(TT.LBRACE)
        steps = []
        while not self.check(TT.RBRACE, TT.EOF):
            steps.append(self.parse_assign_step())
        self.expect(TT.RBRACE)
        return TransactionBlock(steps=steps)

    def parse_return(self) -> ReturnStep:
        self.expect(TT.RETURN)
        return ReturnStep(expr=self.parse_expr())

    def parse_assign_step(self) -> AssignStep:
        name = self.expect(TT.IDENT, "variable name").value
        type_ann = None
        if self.match(TT.COLON):
            type_ann = self.parse_type_name()
        self.expect(TT.EQUALS)
        expr = self.parse_expr()
        return AssignStep(name=name, type_annotation=type_ann, expr=expr)

    # ── expressions ────────────────────────────────────────────────────────────

    def parse_expr(self) -> Any:
        return self.parse_binary()

    def parse_binary(self) -> Any:
        left = self.parse_primary()
        while self.check(TT.GT, TT.LT, TT.GT_EQ, TT.LT_EQ, TT.AND, TT.OR):
            op = self.advance().value
            right = self.parse_primary()
            left = BinaryExpr(left=left, op=op, right=right)
        return left

    def parse_primary(self) -> Any:
        tok = self.peek()

        if tok.type == TT.CONFIDENCE:
            self.advance()
            self.expect(TT.LPAREN)
            target = self.parse_expr()
            self.expect(TT.RPAREN)
            return ConfidenceExpr(target=target)

        if tok.type == TT.STRING:
            self.advance()
            return StringLit(value=tok.value)

        if tok.type in (TT.NUMBER, TT.FLOAT):
            self.advance()
            return NumberLit(value=float(tok.value))

        if tok.type == TT.IDENT:
            self.advance()
            node: Any = Identifier(name=tok.value)

            while True:
                if self.check(TT.LPAREN):
                    self.advance()
                    args = []
                    while not self.check(TT.RPAREN, TT.EOF):
                        args.append(self.parse_expr())
                        self.match(TT.COMMA)
                    self.expect(TT.RPAREN)
                    func_name = node.name if isinstance(node, Identifier) else str(node)
                    node = CallExpr(func=func_name, args=args)
                elif self.check(TT.LBRACKET):
                    self.advance()
                    idx = self.parse_expr()
                    self.expect(TT.RBRACKET)
                    node = IndexExpr(target=node, index=idx)
                elif self.check(TT.DOT):
                    self.advance()
                    attr = self.expect(TT.IDENT).value
                    node = AttrExpr(target=node, attr=attr)
                else:
                    break
            return node

        raise ParseError(f"Line {tok.line}: unexpected token '{tok.value}' in expression")

    # ── run statement ──────────────────────────────────────────────────────────

    def parse_run(self) -> RunStmt:
        self.expect(TT.RUN)
        agent_name = self.expect(TT.IDENT, "agent name").value
        self.expect(TT.DOT)
        intent_desc = self.expect(TT.STRING, "intent description").value
        self.expect(TT.LPAREN)
        args = []
        while not self.check(TT.RPAREN, TT.EOF):
            args.append(self.parse_expr())
            self.match(TT.COMMA)
        self.expect(TT.RPAREN)
        return RunStmt(agent=agent_name, intent_desc=intent_desc, args=args)
