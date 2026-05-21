import time
import random
import threading
from dataclasses import dataclass
from typing import Any, Dict, List, Optional

from .nodes import (
    Program, AgentDecl, IntentDecl, AssignStep, ReturnStep,
    ParallelBlock, TransactionBlock, CallExpr, Identifier,
    StringLit, NumberLit, IndexExpr, AttrExpr, BinaryExpr, ConfidenceExpr,
    RunStmt,
)

ANSI_RED    = '\033[91m'
ANSI_YELLOW = '\033[93m'
ANSI_GREEN  = '\033[92m'
ANSI_CYAN   = '\033[96m'
ANSI_BLUE   = '\033[94m'
ANSI_MAGENTA= '\033[95m'
ANSI_RESET  = '\033[0m'
ANSI_BOLD   = '\033[1m'
ANSI_DIM    = '\033[2m'

CONFIDENCE_THRESHOLD = 0.80


@dataclass
class UncertainValue:
    value: Any
    confidence: float
    type_name: str

    def __repr__(self):
        return f"{self.type_name}(confidence={self.confidence:.2f})"


MOCK_LLM_RESPONSES = {
    'search': lambda q: UncertainValue(
        value=[
            {'url': f'https://wiki.example.com/{q.replace(" ", "_")}', 'title': f'{q} — Overview', 'snippet': f'Comprehensive overview of {q}...'},
            {'url': f'https://papers.example.com/{q.replace(" ", "_")}', 'title': f'Recent advances in {q}', 'snippet': f'New research on {q} shows...'},
            {'url': f'https://blog.example.com/{q.replace(" ", "_")}', 'title': f'Practical guide: {q}', 'snippet': f'How to apply {q} in practice...'},
        ],
        confidence=round(random.uniform(0.88, 0.96), 3),
        type_name='Result[]'
    ),
    'read_url': lambda url: UncertainValue(
        value={'url': url, 'content': f'<article>Content from {url}. This page covers relevant information about the topic in depth. Key points: definition, history, applications, future directions.</article>', 'word_count': random.randint(800, 3000)},
        confidence=round(random.uniform(0.82, 0.94), 3),
        type_name='Page'
    ),
    'summarize': lambda pages, topic: UncertainValue(
        value={
            'topic': topic,
            'summary': f'{topic.capitalize()} is a rapidly evolving field with significant implications. Key findings synthesized from {len(pages)} sources indicate promising developments in efficiency and accuracy. Expert consensus suggests continued growth over the next decade.',
            'key_points': [f'Point {i+1} about {topic}' for i in range(3)],
            'word_count': 150,
        },
        confidence=round(random.uniform(0.74, 0.89), 3),
        type_name='Summary'
    ),
    'write_file': lambda path, content: UncertainValue(
        value=True, confidence=0.99, type_name='bool'
    ),
    'deploy': lambda svc: UncertainValue(
        value=True, confidence=round(random.uniform(0.90, 0.98), 3), type_name='bool'
    ),
    'classify': lambda text: UncertainValue(
        value={'label': 'POSITIVE', 'score': 0.82},
        confidence=round(random.uniform(0.70, 0.88), 3),
        type_name='Label'
    ),
    'extract': lambda page, query: UncertainValue(
        value=[f'Fact 1 about {query}', f'Fact 2 about {query}', f'Fact 3 about {query}'],
        confidence=round(random.uniform(0.76, 0.88), 3),
        type_name='str[]'
    ),
}


class RuntimeError_(Exception):
    pass


class Runtime:
    def __init__(self, program: Program):
        self.program = program
        self.agents: Dict[str, AgentDecl] = {a.name: a for a in program.agents}
        self.tokens_used = 0

    def run(self):
        print(f"\n{ANSI_BOLD}{'─'*55}{ANSI_RESET}")
        print(f"{ANSI_BOLD}  EXECUTION{ANSI_RESET}")
        print(f"{ANSI_BOLD}{'─'*55}{ANSI_RESET}")

        for run_stmt in self.program.runs:
            self.execute_run(run_stmt)

    def execute_run(self, run_stmt: RunStmt):
        agent = self.agents.get(run_stmt.agent)
        if not agent:
            raise RuntimeError_(f"Agent '{run_stmt.agent}' not defined")

        intent = self._find_intent(agent, run_stmt.intent_desc)
        if not intent:
            raise RuntimeError_(f"Intent \"{run_stmt.intent_desc}\" not found in {run_stmt.agent}")

        print(f"\n  {ANSI_CYAN}{ANSI_BOLD}{run_stmt.agent}{ANSI_RESET}{ANSI_CYAN}.{run_stmt.intent_desc}{ANSI_RESET}")

        args = [self._eval_expr(arg, {}) for arg in run_stmt.args]
        env = {}
        if args:
            env['__args__'] = args

        result = self._execute_intent(agent, intent, args, env)

        print(f"\n  {ANSI_BOLD}RESULT{ANSI_RESET}")
        if isinstance(result, UncertainValue):
            conf_color = (
                ANSI_GREEN if result.confidence >= CONFIDENCE_THRESHOLD
                else ANSI_RED
            )
            print(f"  type       : {result.type_name}")
            print(f"  confidence : {conf_color}{result.confidence:.2f}{ANSI_RESET}")

            if isinstance(result.value, dict):
                for key, val in result.value.items():
                    if isinstance(val, str) and len(val) > 80:
                        val = val[:80] + '...'
                    print(f"  {key:10} : {ANSI_DIM}{val}{ANSI_RESET}")
            else:
                print(f"  value      : {ANSI_DIM}{result.value}{ANSI_RESET}")

            if result.confidence < CONFIDENCE_THRESHOLD:
                print(f"\n  {ANSI_RED}{ANSI_BOLD}⚠ HUMAN REVIEW REQUIRED{ANSI_RESET}")
                print(f"  {ANSI_RED}Confidence {result.confidence:.2f} < threshold {CONFIDENCE_THRESHOLD:.2f}{ANSI_RESET}")
                print(f"  {ANSI_YELLOW}Agent flagged this result for human verification.{ANSI_RESET}")
            else:
                print(f"\n  {ANSI_GREEN}✓ Confidence threshold met ({result.confidence:.2f} ≥ {CONFIDENCE_THRESHOLD:.2f}){ANSI_RESET}")

        print(f"\n  {ANSI_DIM}tokens used: ~{self.tokens_used}{ANSI_RESET}")

    def _find_intent(self, agent: AgentDecl, desc: str) -> Optional[IntentDecl]:
        return next((i for i in agent.intents if i.description == desc), None)

    def _execute_intent(self, agent: AgentDecl, intent: IntentDecl, args: list, env: dict) -> Any:
        if intent.budget_tokens:
            print(f"\n  {ANSI_DIM}budget: {intent.budget_tokens} tokens{ANSI_RESET}")

        max_attempts = (
            intent.terminate.max_attempts
            if intent.terminate and intent.terminate.max_attempts
            else 5
        )
        attempt = 0
        result = None

        while attempt < max_attempts:
            attempt += 1
            result = self._run_steps(agent, intent.steps, env, args)

            if intent.terminate and isinstance(result, UncertainValue):
                if self._eval_terminate(intent.terminate, result, attempt):
                    break
            else:
                break

        return result

    def _eval_terminate(self, terminate, result: UncertainValue, attempts: int) -> bool:
        if terminate.max_attempts and attempts >= terminate.max_attempts:
            print(f"  {ANSI_YELLOW}⚠ max attempts ({attempts}) reached{ANSI_RESET}")
            return True
        if result.confidence >= CONFIDENCE_THRESHOLD:
            return True
        print(f"  {ANSI_YELLOW}↺ confidence {result.confidence:.2f} < {CONFIDENCE_THRESHOLD:.2f}, retrying...{ANSI_RESET}")
        return False

    def _run_steps(self, agent: AgentDecl, steps: list, env: dict, args: list) -> Any:
        result = None
        for step in steps:
            if isinstance(step, AssignStep):
                value = self._eval_expr(step.expr, env, args)
                env[step.name] = value
                self._print_step(step.name, value)

            elif isinstance(step, ParallelBlock):
                result = self._run_parallel(step, env, args)

            elif isinstance(step, TransactionBlock):
                result = self._run_transaction(step, env, args, agent)

            elif isinstance(step, ReturnStep):
                result = self._eval_expr(step.expr, env, args)

        return result if result is not None else env.get(list(env.keys())[-1]) if env else None

    def _run_parallel(self, block: ParallelBlock, env: dict, args: list) -> Any:
        names = [s.name for s in block.steps if isinstance(s, AssignStep)]
        print(f"\n  {ANSI_BLUE}⟳ parallel[{', '.join(names)}]{ANSI_RESET}")

        results: Dict[str, Any] = {}
        lock = threading.Lock()

        def run_step(step: AssignStep):
            value = self._eval_expr(step.expr, env, args)
            with lock:
                results[step.name] = value

        threads = [
            threading.Thread(target=run_step, args=(s,))
            for s in block.steps if isinstance(s, AssignStep)
        ]
        for t in threads:
            t.start()
        for t in threads:
            t.join()

        for name, value in results.items():
            env[name] = value
            self._print_step(name, value, indent=4)

        print()
        return list(results.values())[-1] if results else None

    def _run_transaction(self, block: TransactionBlock, env: dict, args: list, agent: AgentDecl) -> Any:
        print(f"\n  {ANSI_MAGENTA}⟲ transaction (auto-rollback on failure){ANSI_RESET}")
        snapshots: Dict[str, Any] = dict(env)

        try:
            result = None
            for step in block.steps:
                if isinstance(step, AssignStep):
                    value = self._eval_expr(step.expr, env, args)
                    env[step.name] = value
                    self._print_step(step.name, value, indent=4)
                    result = value
            print(f"    {ANSI_GREEN}✓ transaction committed{ANSI_RESET}\n")
            return result
        except Exception as e:
            print(f"    {ANSI_RED}✗ transaction failed — rolling back: {e}{ANSI_RESET}\n")
            env.clear()
            env.update(snapshots)
            return None

    def _eval_expr(self, expr, env: dict, args: list = None) -> Any:
        if args is None:
            args = []

        if isinstance(expr, StringLit):
            return expr.value

        if isinstance(expr, NumberLit):
            return expr.value

        if isinstance(expr, Identifier):
            if expr.name in env:
                return env[expr.name]
            if args:
                return args[0]
            return None

        if isinstance(expr, CallExpr):
            return self._eval_call(expr, env, args)

        if isinstance(expr, IndexExpr):
            target = self._eval_expr(expr.target, env, args)
            idx = int(self._eval_expr(expr.index, env, args))
            if isinstance(target, UncertainValue):
                items = target.value
                return UncertainValue(
                    value=items[idx] if isinstance(items, list) and idx < len(items) else items,
                    confidence=target.confidence,
                    type_name=target.type_name.replace('[]', '')
                )
            if isinstance(target, list):
                return target[idx] if idx < len(target) else None
            return target

        if isinstance(expr, AttrExpr):
            target = self._eval_expr(expr.target, env, args)
            if isinstance(target, UncertainValue):
                val = target.value
                if isinstance(val, dict):
                    return UncertainValue(
                        value=val.get(expr.attr, ''),
                        confidence=target.confidence,
                        type_name='str'
                    )
            return target

        if isinstance(expr, BinaryExpr):
            left = self._eval_expr(expr.left, env, args)
            right = self._eval_expr(expr.right, env, args)
            left_val = left.confidence if isinstance(left, UncertainValue) else left
            right_val = right.value if isinstance(right, UncertainValue) else right
            ops = {'>': left_val > right_val, '<': left_val < right_val,
                   '>=': left_val >= right_val, '<=': left_val <= right_val}
            return ops.get(expr.op, False)

        if isinstance(expr, ConfidenceExpr):
            target = self._eval_expr(expr.target, env, args)
            if isinstance(target, UncertainValue):
                return target.confidence
            return 1.0

        return None

    def _eval_call(self, call: CallExpr, env: dict, args: list) -> UncertainValue:
        evaled_args = [self._eval_expr(a, env, args) for a in call.args]
        raw_args = [a.value if isinstance(a, UncertainValue) else a for a in evaled_args]

        self.tokens_used += random.randint(150, 400)
        time.sleep(0.05)

        mock_fn = MOCK_LLM_RESPONSES.get(call.func)
        if mock_fn is None:
            return UncertainValue(value=None, confidence=0.5, type_name='unknown')

        if len(raw_args) == 0:
            result = mock_fn('')
        elif len(raw_args) == 1:
            result = mock_fn(raw_args[0])
        else:
            result = mock_fn(*raw_args[:2])

        arg_confidence = 1.0
        for a in evaled_args:
            if isinstance(a, UncertainValue):
                arg_confidence *= a.confidence

        result.confidence = round(result.confidence * arg_confidence, 3)
        return result

    def _print_step(self, name: str, value: Any, indent: int = 2):
        pad = ' ' * indent
        if isinstance(value, UncertainValue):
            conf_color = (
                ANSI_GREEN if value.confidence >= CONFIDENCE_THRESHOLD
                else ANSI_YELLOW if value.confidence >= 0.65
                else ANSI_RED
            )
            print(f"{pad}→ {name:12} {conf_color}[p={value.confidence:.2f}]{ANSI_RESET} {ANSI_DIM}{value.type_name}{ANSI_RESET}")
        else:
            print(f"{pad}→ {name:12} {ANSI_DIM}{value}{ANSI_RESET}")
