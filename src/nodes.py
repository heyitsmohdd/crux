from dataclasses import dataclass, field
from typing import Optional, List, Any


@dataclass
class UncertainTypeNode:
    inner: str
    confidence: Optional[float] = None

    def __str__(self):
        if self.confidence is not None:
            return f"Uncertain<{self.inner}, p={self.confidence:.2f}>"
        return f"Uncertain<{self.inner}>"


@dataclass
class MemoryDecl:
    scope: str
    name: str
    value_type: str
    ttl: Optional[str] = None


@dataclass
class CallExpr:
    func: str
    args: List[Any]


@dataclass
class Identifier:
    name: str


@dataclass
class StringLit:
    value: str


@dataclass
class NumberLit:
    value: float


@dataclass
class IndexExpr:
    target: Any
    index: Any


@dataclass
class AttrExpr:
    target: Any
    attr: str


@dataclass
class BinaryExpr:
    left: Any
    op: str
    right: Any


@dataclass
class ConfidenceExpr:
    target: Any


@dataclass
class ParallelBlock:
    steps: List[Any]


@dataclass
class TransactionBlock:
    steps: List[Any]


@dataclass
class AssignStep:
    name: str
    type_annotation: Optional[Any]
    expr: Any


@dataclass
class ReturnStep:
    expr: Any


@dataclass
class TerminateCondition:
    condition: Any
    max_attempts: Optional[int] = None


@dataclass
class IntentDecl:
    description: str
    using: List[str]
    budget_tokens: Optional[int]
    terminate: Optional[TerminateCondition]
    steps: List[Any]


@dataclass
class AgentDecl:
    name: str
    capabilities: List[str]
    memories: List[MemoryDecl]
    intents: List[IntentDecl]


@dataclass
class RunStmt:
    agent: str
    intent_desc: str
    args: List[Any]


@dataclass
class Program:
    agents: List[AgentDecl]
    runs: List[RunStmt]
