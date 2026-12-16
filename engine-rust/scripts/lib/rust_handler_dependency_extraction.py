"""Static scan of Rust replay card-dispatch sources.

Sole implementation; the TS mirror and its bun test were retired.
Native contract: analysis/tests/test_rust_handler_dependency_extraction.py.
"""
from __future__ import annotations

import os
import re
from dataclasses import dataclass
from typing import Iterable, Optional

from .icu_collation import collation_key

_JS_WS = "[ \\t\\n\\v\\f\\r\\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000\\ufeff]"

LIFECYCLE_FUNCTIONS = [
    ("catalog-resolution", "Catalog 预检", "flow_card_effect.rs", "resolve_card_effect_before_execution"),
    ("before-execute", "出牌前钩子", "flow_card_effect.rs", "apply_before_execute_effect_hooks"),
    ("body", "卡牌主体 dispatch", "flow_card_effect.rs", "apply_card_effect_body"),
    ("printed-effects", "配置印刷字段", "flow_card_effect.rs", "apply_regular_printed_card_effects"),
    ("action-again", "再动判定", "action_again.rs", "resolve_card_action_again"),
    ("after-effect", "牌后钩子", "flow_card_effect.rs", "apply_regular_after_card_effect_hooks"),
    ("completed-hooks", "完成钩子", "elements_late.rs", "apply_card_completed_hooks"),
    ("completion", "完成态结算", "flow.rs", "complete_card_effect_repetition"),
]


@dataclass(frozen=True)
class RustSourceFile:
    path: str
    content: str


@dataclass(frozen=True)
class RustFunction:
    path: str
    line: int
    function: str
    body: str


def extract_rust_handler_dependency_index(engine_root: str) -> dict:
    """Static source scan only. It neither executes cards nor claims semantic proof."""
    replay_root = os.path.join(engine_root, "src", "replay")
    source_files = _read_rust_sources(engine_root, replay_root)
    return extract_rust_handler_dependency_index_from_sources(source_files)


def extract_rust_handler_dependency_index_from_sources(source_files: Iterable[RustSourceFile]) -> dict:
    functions = [entry for source in source_files for entry in extract_rust_functions(source)]
    lifecycle = []
    for lifecycle_id, label, file_name, function_name in LIFECYCLE_FUNCTIONS:
        location = next(
            (entry for entry in functions
             if entry.path.endswith(f"/replay/{file_name}") and entry.function == function_name),
            None,
        )
        if location is None:
            raise RuntimeError(f"static lifecycle source moved or missing: {file_name}::{function_name}")
        lifecycle.append({
            "id": lifecycle_id,
            "label": label,
            "location": {"path": location.path, "line": location.line, "function": location.function},
        })

    routes_by_card: dict[int, list[dict]] = {}
    for function_entry in functions:
        kind = _handler_kind(function_entry.function)
        if kind is None:
            continue
        for base_id in extract_match_base_ids(function_entry.body):
            routes = routes_by_card.setdefault(base_id, [])
            routes.append({
                "path": function_entry.path,
                "line": function_entry.line,
                "function": function_entry.function,
                "kind": kind,
            })

    handlers = []
    for base_id in sorted(routes_by_card):
        routes = _dedupe_routes(routes_by_card[base_id])
        routes.sort(key=lambda route: (
            collation_key(route["path"]), route["line"], collation_key(route["function"])))
        handlers.append({"baseId": base_id, "routes": routes})

    return {
        "schemaVersion": "rust-static-handler-dependencies-v1",
        "source": "Static scan of Rust replay card-dispatch match arms. Each route is a source location, not original-game evidence or a runtime call trace.",
        "policy": "Lifecycle stages are verified by named Rust functions. Handler routes cover direct numeric match arms only; unrouted cards remain explicit rather than inferred.",
        "lifecycle": lifecycle,
        "handlers": handlers,
        "totals": {
            "handlerRoutes": sum(len(handler["routes"]) for handler in handlers),
            "routedCards": len(handlers),
        },
    }


_FN_MATCHER = re.compile(r"\bfn\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(")
_MATCH_BASE_MATCHER = re.compile(r"\bmatch" + _JS_WS + r"+(?:base_id|normalized_base_id\([^)]*\))" + _JS_WS + r"*\{")
_TOP_LEVEL_ARM = re.compile(r"(?:^|\n)" + _JS_WS + r"*([0-9][0-9_]*(?:" + _JS_WS + r"*\|" + _JS_WS + r"*[0-9][0-9_]*)*)" + _JS_WS + r"*=>")
_NUMERIC_ARM = re.compile(r"^" + _JS_WS + r"*[0-9][0-9_]*(?:" + _JS_WS + r"*\|" + _JS_WS + r"*[0-9][0-9_]*)*" + _JS_WS + r"*$")
_NUMERIC_TOKEN = re.compile(r"[0-9][0-9_]*")


def extract_rust_functions(source: RustSourceFile) -> list[RustFunction]:
    functions: list[RustFunction] = []
    for match in _FN_MATCHER.finditer(source.content):
        function_name = match.group(1)
        signature_start = match.start()
        body_start = source.content.find("{", signature_start)
        if body_start < 0:
            continue
        body_end = _matching_brace(source.content, body_start)
        if body_end < 0:
            continue
        functions.append(RustFunction(
            path=source.path,
            line=_line_for_offset(source.content, signature_start),
            function=function_name,
            body=source.content[body_start + 1:body_end],
        ))
    return functions


def extract_match_base_ids(function_body: str) -> list[int]:
    ids: set[int] = set()
    for match in _MATCH_BASE_MATCHER.finditer(function_body):
        if _brace_depth_at(function_body, match.start()) != 0:
            continue
        body_start = match.start() + len(match.group(0)) - 1
        body_end = _matching_brace(function_body, body_start)
        if body_end < 0:
            continue
        for pattern in _top_level_match_patterns(function_body[body_start + 1:body_end]):
            if not _NUMERIC_ARM.match(pattern):
                continue
            for token in _NUMERIC_TOKEN.findall(pattern):
                ids.add(int(token.replace("_", "")))
    return sorted(ids)


def _read_rust_sources(engine_root: str, replay_root: str) -> list[RustSourceFile]:
    paths = _collect_rust_paths(replay_root)
    kept = [path for path in paths if not re.search(r"/(?:tests(?:_|\.rs)|test_support\.rs)", path)]
    return [RustSourceFile(
        path=os.path.relpath(path, engine_root).replace("\\", "/"),
        content=_read_text(path),
    ) for path in kept]


def _read_text(path: str) -> str:
    with open(path, "r", encoding="utf-8", errors="replace") as handle:
        return handle.read()


def _collect_rust_paths(root: str) -> list[str]:
    paths: list[str] = []
    for current, _dirs, files in os.walk(root):
        for name in files:
            if name.endswith(".rs"):
                paths.append(os.path.join(current, name))
    return paths


def _handler_kind(function_name: str) -> Optional[str]:
    if function_name == "apply_card_effect_fallback":
        return "fallback"
    if function_name.startswith("apply_") and "card_effect" in function_name:
        return "typed"
    return None


def _top_level_match_patterns(match_body: str) -> list[str]:
    outer_arms = _hide_nested_blocks(match_body)
    return [match.group(1) for match in _TOP_LEVEL_ARM.finditer(outer_arms)]


def _hide_nested_blocks(source: str) -> str:
    depth = 0
    result: list[str] = []
    index = 0
    length = len(source)
    while index < length:
        next_index = _skip_rust_literal_or_comment(source, index)
        if next_index > index:
            result.append(re.sub(r"[^\n]", " ", source[index:next_index]))
            index = next_index
            continue
        char = source[index]
        if char == "{":
            depth += 1
            result.append(" ")
            index += 1
            continue
        if char == "}":
            depth = max(0, depth - 1)
            result.append(" ")
            index += 1
            continue
        result.append(char if (depth == 0 or char == "\n") else " ")
        index += 1
    return "".join(result)


def _matching_brace(source: str, opening_offset: int) -> int:
    depth = 0
    index = opening_offset
    length = len(source)
    while index < length:
        next_index = _skip_rust_literal_or_comment(source, index)
        if next_index > index:
            index = next_index
            continue
        char = source[index]
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return index
        index += 1
    return -1


def _brace_depth_at(source: str, until: int) -> int:
    depth = 0
    index = 0
    while index < until:
        next_index = _skip_rust_literal_or_comment(source, index)
        if next_index > index:
            index = next_index
            continue
        char = source[index]
        if char == "{":
            depth += 1
        elif char == "}":
            depth = max(0, depth - 1)
        index += 1
    return depth


def _skip_rust_literal_or_comment(source: str, index: int) -> int:
    if source.startswith("//", index):
        end = source.find("\n", index + 2)
        return len(source) if end < 0 else end
    if source.startswith("/*", index):
        end = source.find("*/", index + 2)
        return len(source) if end < 0 else end + 2
    quote = source[index]
    if quote != '"' and quote != "'":
        return index
    cursor = index + 1
    length = len(source)
    while cursor < length:
        if source[cursor] == "\\":
            cursor += 2
            continue
        if source[cursor] == quote:
            return cursor + 1
        cursor += 1
    return length


def _line_for_offset(source: str, offset: int) -> int:
    return source.count("\n", 0, offset) + 1


def _dedupe_routes(routes: list[dict]) -> list[dict]:
    seen: dict[tuple, dict] = {}
    for route in routes:
        key = (route["kind"], route["path"], route["line"], route["function"])
        seen.setdefault(key, route)
    return list(seen.values())
