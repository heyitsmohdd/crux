from dataclasses import dataclass
from typing import Dict, List, Optional, Tuple
from .nodes import (
    Program, AgentDecl, IntentDecl, AssignStep, ReturnStep,
    ParallelBlock, TransactionBlock, CallExpr, Identifier,
    NumberLit, StringLit, BinaryExpr, ConfidenceExpr, IndexExpr, AttrExpr,
)


ANSI_RED    = '\033[91m'
ANSI_YELLOW = '\033[93m'
ANSI_GREEN  = '\033[92m'
ANSI_CYAN   = '\033[96m'
ANSI_RESET  = '\033[0m'
ANSI_BOLD   = '\033[1m'
ANSI_DIM    = '\033[2m'


@dataclass
class InferredType:
    name: str
    confidence: float = 1.0

    def __str__(self):
        if self.confidence < 1.0:
            return f"Uncertain<{self.name}, p={self.confidence:.2f}>"
        return self.name

    def propagate(self, other: 'InferredType') -> 'InferredType':
        return InferredType(self.name, round(self.confidence * other.confidence, 4))


TOOL_SIGNATURES: Dict[str, Tuple[InferredType, float]] = {
    'search':     (InferredType('Result[]'), 0.92),
    'read_url':   (InferredType('Page'),     0.88),
    'summarize':  (InferredType('Summary'),  0.85),
    'write_file': (InferredType('bool'),     0.99),
    'http_get':   (InferredType('Response'), 0.90),
    'http_post':  (InferredType('Response'), 0.90),
    'deploy':     (InferredType('bool'),     0.95),
    'classify':   (InferredType('Label'),    0.78),
    'extract':    (InferredType('str[]'),    0.82),
}


class CheckError(Exception):
    pass


class Checker:
    def __init__(self, program: Program):
        self.program = program
        self.errors: List[str] = []
        self.warnings: List[str] = []
        self.type_env: Dict[str, InferredType] = {}
        self.current_caps: List[str] = []
        self.inferred: Dict[str, Dict[str, InferredType]] = {}

    def err(self, msg: str):
        self.errors.append(msg)

    def warn(self, msg: str):
        self.warnings.append(msg)

    def check(self):
        print(f"\n{ANSI_BOLD}{'─'*55}{ANSI_RESET}")
        print(f"{ANSI_BOLD}  TYPE & CAPABILITY CHECK{ANSI_RESET}")
        print(f"{ANSI_BOLD}{'─'*55}{ANSI_RESET}")

        for agent in self.program.agents:
            self.check_agent(agent)

        if self.errors:
            print(f"\n{ANSI_RED}{ANSI_BOLD}  ERRORS ({len(self.errors)}){ANSI_RESET}")
            for e in self.errors:
                print(f"  {ANSI_RED}✗ {e}{ANSI_RESET}")
            raise CheckError(f"{len(self.errors)} type error(s) found")

        if self.warnings:
            print(f"\n{ANSI_YELLOW}  WARNINGS{ANSI_RESET}")
            for w in self.warnings:
                print(f"  {ANSI_YELLOW}⚠ {w}{ANSI_RESET}")

        print(f"\n  {ANSI_GREEN}✓ Check passed{ANSI_RESET}")

    def check_agent(self, agent: AgentDecl):
        print(f"\n  {ANSI_CYAN}agent {ANSI_BOLD}{agent.name}{ANSI_RESET}")
        print(f"  {ANSI_DIM}capabilities: [{', '.join(agent.capabilities)}]{ANSI_RESET}")

        self.current_caps = agent.capabilities
        self.inferred[agent.name] = {}

        for intent in agent.intents:
            self.check_intent(agent, intent)

    def check_intent(self, agent: AgentDecl, intent: IntentDecl):
        print(f"\n    {ANSI_CYAN}intent {ANSI_DIM}\"{intent.description}\"{ANSI_RESET}")

        for tool in intent.using:
            if tool not in self.current_caps:
                self.err(
                    f"Agent '{agent.name}' uses tool '{tool}' in intent "
                    f"\"{intent.description}\" but '{tool}' not in capabilities"
                )
            else:
                print(f"    {ANSI_GREEN}✓ cap:{ANSI_RESET} {tool}")

        if intent.terminate and intent.terminate.max_attempts is None:
            self.warn(
                f"Intent \"{intent.description}\" has no max_attempts — "
                f"termination not guaranteed"
            )

        self.type_env = {}
        self.infer_steps(intent.steps, agent.name)

    def infer_steps(self, steps: list, agent_name: str):
        for step in steps:
            if isinstance(step, AssignStep):
                inferred = self.infer_expr(step.expr)
                self.type_env[step.name] = inferred
                self.inferred[agent_name][step.name] = inferred
                self._print_type_line(step.name, inferred)

            elif isinstance(step, ParallelBlock):
                print(f"\n    {ANSI_CYAN}⟳ parallel block{ANSI_RESET}")
                for substep in step.steps:
                    if isinstance(substep, AssignStep):
                        inferred = self.infer_expr(substep.expr)
                        self.type_env[substep.name] = inferred
                        self.inferred[agent_name][substep.name] = inferred
                        self._print_type_line(substep.name, inferred, indent=6)
                print()

            elif isinstance(step, TransactionBlock):
                print(f"\n    {ANSI_CYAN}⟲ transaction block{ANSI_RESET}")
                for substep in step.steps:
                    if isinstance(substep, AssignStep):
                        inferred = self.infer_expr(substep.expr)
                        self.type_env[substep.name] = inferred
                        self._print_type_line(substep.name, inferred, indent=6)
                print()

            elif isinstance(step, ReturnStep):
                inferred = self.infer_expr(step.expr)
                self._print_type_line('return', inferred)

    def infer_expr(self, expr) -> InferredType:
        if isinstance(expr, StringLit):
            return InferredType('str', 1.0)

        if isinstance(expr, NumberLit):
            return InferredType('float' if '.' in str(expr.value) else 'int', 1.0)

        if isinstance(expr, Identifier):
            return self.type_env.get(expr.name, InferredType('unknown', 1.0))

        if isinstance(expr, CallExpr):
            return self.infer_call(expr)

        if isinstance(expr, IndexExpr):
            target_type = self.infer_expr(expr.target)
            inner = target_type.name.replace('[]', '')
            return InferredType(inner, target_type.confidence)

        if isinstance(expr, AttrExpr):
            target_type = self.infer_expr(expr.target)
            return InferredType('str', target_type.confidence)

        if isinstance(expr, BinaryExpr):
            left = self.infer_expr(expr.left)
            right = self.infer_expr(expr.right)
            return InferredType('bool', min(left.confidence, right.confidence))

        if isinstance(expr, ConfidenceExpr):
            return InferredType('float', 1.0)

        return InferredType('unknown', 1.0)

    def infer_call(self, call: CallExpr) -> InferredType:
        sig = TOOL_SIGNATURES.get(call.func)
        if sig is None:
            self.warn(f"Unknown tool '{call.func}' — no type signature")
            return InferredType('unknown', 0.5)

        base_type, base_confidence = sig
        arg_confidence = 1.0
        for arg in call.args:
            arg_type = self.infer_expr(arg)
            arg_confidence *= arg_type.confidence

        final_confidence = round(base_confidence * arg_confidence, 4)
        return InferredType(base_type.name, final_confidence)

    def _print_type_line(self, name: str, typ: InferredType, indent: int = 4):
        pad = ' ' * indent
        conf_color = (
            ANSI_GREEN if typ.confidence >= 0.85
            else ANSI_YELLOW if typ.confidence >= 0.70
            else ANSI_RED
        )
        type_str = str(typ)
        print(f"{pad}{ANSI_DIM}{name:15}{ANSI_RESET} : {conf_color}{type_str}{ANSI_RESET}")
