"""A sandboxed arithmetic evaluator.

Expressions are parsed to an AST and walked with an explicit visitor, so no
``eval`` is involved: attribute access, comprehensions, lambdas, imports, and
calls to anything outside a small whitelist are all rejected before evaluation.
"""

from __future__ import annotations

import ast
import math
import operator
from collections.abc import Callable
from typing import TYPE_CHECKING

from python_mcp_server.models import ExpressionResult

if TYPE_CHECKING:  # pragma: no cover - typing only
    from mcp.server.fastmcp import FastMCP

_MAX_EXPRESSION_CHARS = 500
_MAX_NODES = 200
_MAX_EXPONENT = 1_024

_BINARY: dict[type[ast.operator], Callable[[float, float], object]] = {
    ast.Add: operator.add,
    ast.Sub: operator.sub,
    ast.Mult: operator.mul,
    ast.Div: operator.truediv,
    ast.FloorDiv: operator.floordiv,
    ast.Mod: operator.mod,
    ast.Pow: operator.pow,
}
_UNARY: dict[type[ast.unaryop], Callable[[float], object]] = {
    ast.UAdd: operator.pos,
    ast.USub: operator.neg,
}
_CONSTANTS: dict[str, float] = {"pi": math.pi, "e": math.e, "tau": math.tau}
_FUNCTIONS: dict[str, Callable[..., object]] = {
    name: getattr(math, name)
    for name in (
        "sqrt",
        "sin",
        "cos",
        "tan",
        "asin",
        "acos",
        "atan",
        "atan2",
        "log",
        "log2",
        "log10",
        "exp",
        "floor",
        "ceil",
        "fabs",
        "hypot",
        "degrees",
        "radians",
        "gcd",
        "lcm",
        "factorial",
    )
}
_FUNCTIONS.update({"abs": abs, "round": round, "min": min, "max": max, "pow": pow})


def _evaluate(node: ast.AST) -> float:
    """Recursively evaluate a whitelisted AST node."""
    if isinstance(node, ast.Expression):
        return _evaluate(node.body)
    if isinstance(node, ast.Constant):
        if isinstance(node.value, bool) or not isinstance(node.value, (int, float)):
            raise TypeError("only numeric literals are allowed")
        return float(node.value)
    if isinstance(node, ast.Name):
        if node.id in _CONSTANTS:
            return _CONSTANTS[node.id]
        raise ValueError(f"unknown name {node.id!r}")
    if isinstance(node, ast.BinOp) and type(node.op) in _BINARY:
        left = _evaluate(node.left)
        right = _evaluate(node.right)
        if isinstance(node.op, ast.Pow) and abs(right) > _MAX_EXPONENT:
            raise ValueError("exponent is too large")
        return float(_BINARY[type(node.op)](left, right))
    if isinstance(node, ast.UnaryOp) and type(node.op) in _UNARY:
        return float(_UNARY[type(node.op)](_evaluate(node.operand)))
    if isinstance(node, ast.Call):
        if not isinstance(node.func, ast.Name) or node.func.id not in _FUNCTIONS:
            raise ValueError("only whitelisted functions may be called")
        if node.keywords:
            raise ValueError("keyword arguments are not supported")
        args = [_evaluate(arg) for arg in node.args]
        return float(_FUNCTIONS[node.func.id](*args))
    raise ValueError(f"unsupported expression element: {type(node).__name__}")


def _format(value: float) -> str:
    """Render *value* without a trailing ``.0`` for integral results."""
    return str(int(value)) if value.is_integer() else repr(value)


def evaluate_expression(expression: str) -> ExpressionResult:
    """Evaluate a mathematical expression safely.

    Supports ``+ - * / // % **``, parentheses, the constants ``pi``/``e``/``tau``,
    and whitelisted ``math`` functions such as ``sqrt``, ``sin``, ``log``, and
    ``factorial``. Attribute access, variables, and arbitrary calls are rejected.

    Args:
        expression: The arithmetic expression to evaluate, for example
            ``"sqrt(2) * (3 + 4)"``.

    Returns:
        An ``ExpressionResult`` with the numeric value and a formatted string.

    Raises:
        ValueError: if the expression is empty, too long, unparseable, uses a
            disallowed construct, or does not evaluate to a finite number.
    """
    if not expression or not expression.strip():
        raise ValueError("expression must not be empty")
    if len(expression) > _MAX_EXPRESSION_CHARS:
        raise ValueError("expression is too long")
    try:
        tree = ast.parse(expression, mode="eval")
    except SyntaxError as exc:
        raise ValueError(f"could not parse expression: {exc.msg}") from exc
    if sum(1 for _ in ast.walk(tree)) > _MAX_NODES:
        raise ValueError("expression is too complex")
    try:
        value = _evaluate(tree)
    except (TypeError, ZeroDivisionError, OverflowError, RecursionError) as exc:
        raise ValueError(f"could not evaluate expression: {exc}") from exc
    if not math.isfinite(value):
        raise ValueError("result is not a finite number")
    return ExpressionResult(
        expression=expression,
        result=value,
        formatted=_format(value),
    )


def register(mcp: FastMCP) -> None:
    """Attach the calculator tool to *mcp*."""
    mcp.tool()(evaluate_expression)
