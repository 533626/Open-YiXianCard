#!/usr/bin/env python3
"""运行时命名审计：禁止把采集批次号（wave-NNN）写进 Rust 运行时路径与标识符。

Python port of `audit-runtime-provenance.ts`（TS→Python 迁移，见
artifacts/evidence/engineering/ts2py-rust-scripts/audit-runtime-provenance/ 的等价性证据，
含正/负样例逐字节对比）。
"""
from __future__ import annotations

import os
import re
import sys

from lib.icu_collation import collation_key

repo_root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
runtime_roots = [
    {"root": os.path.join(repo_root, "engine-rust", "src")},
]

_JS_WS = "[ \\t\\n\\v\\f\\r\\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000\\ufeff]"

batch_name = re.compile(r"waves?[-_]?[0-9]{3}", re.IGNORECASE)
batch_identifier = re.compile(r"waves?_?[0-9]{3}", re.IGNORECASE)

_RAW_STRING = re.compile(r"(?:b|c)?r(#{0,255})\"")
_CFG_TEST = re.compile("#" + _JS_WS + r"*\[" + _JS_WS + r"*cfg" + _JS_WS + r"*\([^\]]*\btest\b[^\]]*\)" + _JS_WS + r"*\]", re.ASCII)
_IDENTIFIER = re.compile(r"\b[A-Za-z_][A-Za-z0-9_]*\b", re.ASCII)
_IMPORT_PATH = re.compile(
    "#" + _JS_WS + r"*\[" + _JS_WS + r"*path" + _JS_WS + r"*=" + _JS_WS + r'*"([^"]+)"' + _JS_WS + r"*\]"
    r"|\binclude(?:_str|_bytes)?!" + _JS_WS + r"*\(" + _JS_WS + r'*"([^"]+)"' + _JS_WS + r"*\)",
    re.ASCII,
)
_TEST_FILE_NAME = re.compile(r"(?:^|[._-])(?:test|tests|spec)(?:[._-]|$)")

violations: list[dict] = []


def main() -> None:
    for runtime in runtime_roots:
        for path in walk(runtime["root"], ".rs"):
            repo_path = os.path.relpath(path, repo_root)
            if is_test_file(repo_path):
                continue

            if batch_name.search(repo_path):
                violations.append({"path": repo_path, "kind": "file path", "value": repo_path})

            with open(path, "r", encoding="utf-8", errors="replace") as handle:
                source = handle.read()
            audit_rust(repo_path, source)

    violations.sort(key=_violation_sort_key)

    if len(violations) > 0:
        print("runtime provenance naming violations:", file=sys.stderr)
        for violation in violations:
            line = violation.get("line")
            location = violation["path"] if line is None else f"{violation['path']}:{line}:{violation['column']}"
            print(
                f"- {location}: {violation['kind']} uses evidence batch name: {violation['value']}",
                file=sys.stderr,
            )
        print(
            "Use mechanism/lifecycle names in runtime syntax; keep wave IDs only in tests, scripts, fixtures, generated evidence, comments, and evidence string values.",
            file=sys.stderr,
        )
        sys.exit(1)

    print(
        "runtime provenance naming audit ok: Rust runtime paths and identifiers are mechanism-based",
    )


def audit_rust(path: str, source: str) -> None:
    code = mask_rust_cfg_test_items(mask_rust_comments_and_literals(source))
    for match in _IDENTIFIER.finditer(code):
        value = match.group(0)
        offset = match.start()
        if not batch_identifier.search(value):
            continue
        line, column = line_and_column(source, offset)
        violations.append({"path": path, "line": line, "column": column, "kind": "identifier", "value": value})

    for match in _IMPORT_PATH.finditer(source):
        if code[match.start()] == " ":
            continue
        value = match.group(1) if match.group(1) is not None else match.group(2)
        if not value or not batch_name.search(value):
            continue
        value_offset = match.start() + match.group(0).index(value)
        line, column = line_and_column(source, value_offset)
        violations.append({"path": path, "line": line, "column": column, "kind": "import path", "value": value})


def mask_rust_comments_and_literals(source: str) -> str:
    masked = list(source)

    def mask(start: int, end: int) -> None:
        for index in range(start, end):
            if masked[index] != "\n" and masked[index] != "\r":
                masked[index] = " "

    index = 0
    length = len(source)
    while index < length:
        if source.startswith("//", index):
            end = source.find("\n", index + 2)
            stop = length if end == -1 else end
            mask(index, stop)
            index = stop
            continue
        if source.startswith("/*", index):
            depth = 1
            cursor = index + 2
            while cursor < length and depth > 0:
                if source.startswith("/*", cursor):
                    depth += 1
                    cursor += 2
                elif source.startswith("*/", cursor):
                    depth -= 1
                    cursor += 2
                else:
                    cursor += 1
            mask(index, cursor)
            index = cursor
            continue

        raw = _RAW_STRING.match(source, index)
        if raw:
            hashes = raw.group(1) or ""
            closing = f'"{hashes}'
            content_start = index + len(raw.group(0))
            closing_index = source.find(closing, content_start)
            end = length if closing_index == -1 else closing_index + len(closing)
            mask(index, end)
            index = end
            continue

        if source[index] == '"':
            end = find_quoted_literal_end(source, index, '"')
            mask(index, end)
            index = end
            continue
        if source[index] == "'":
            end = find_rust_char_literal_end(source, index)
            if end is not None:
                mask(index, end)
                index = end
                continue
        index += 1
    return "".join(masked)


def mask_rust_cfg_test_items(code: str) -> str:
    masked = list(code)
    for match in _CFG_TEST.finditer(code):
        cursor = match.end()
        while cursor < len(code):
            if _is_js_whitespace(code[cursor]):
                cursor += 1
                continue
            if code.startswith("#[", cursor):
                end = code.find("]", cursor + 2)
                if end == -1:
                    break
                cursor = end + 1
                continue
            break

        end = cursor
        while end < len(code) and code[end] != ";" and code[end] != "{":
            end += 1
        if end < len(code) and code[end] == ";":
            end += 1
        elif end < len(code) and code[end] == "{":
            depth = 1
            end += 1
            while end < len(code) and depth > 0:
                if code[end] == "{":
                    depth += 1
                elif code[end] == "}":
                    depth -= 1
                end += 1
        for index in range(match.start(), end):
            if masked[index] != "\n" and masked[index] != "\r":
                masked[index] = " "
    return "".join(masked)


def _is_js_whitespace(ch: str) -> bool:
    return bool(re.match(_JS_WS + r"$", ch))


def find_quoted_literal_end(source: str, start: int, quote: str) -> int:
    cursor = start + 1
    length = len(source)
    while cursor < length:
        if source[cursor] == "\\":
            cursor += 2
            continue
        if source[cursor] == quote:
            return cursor + 1
        cursor += 1
    return length


def find_rust_char_literal_end(source: str, start: int) -> int | None:
    cursor = start + 1
    if cursor < len(source) and source[cursor] == "\\":
        cursor += 2
    else:
        cursor += 1
    if cursor >= len(source) or source[cursor] != "'":
        return None
    return cursor + 1


def line_and_column(source: str, offset: int) -> tuple[int, int]:
    before = source[:offset]
    last_newline = before.rfind("\n")
    return (before.count("\n") + 1, offset - last_newline)


def _violation_sort_key(violation: dict):
    return (
        collation_key(violation["path"]),
        violation.get("line") or 0,
        violation.get("column") or 0,
        collation_key(violation["kind"]),
        collation_key(violation["value"]),
    )


def is_test_file(repo_path: str) -> bool:
    parts = repo_path.split(os.sep)
    file = os.path.basename(repo_path)
    return ("__tests__" in parts or "tests" in parts
            or bool(_TEST_FILE_NAME.search(file)))


def walk(directory: str, extension: str) -> list[str]:
    paths: list[str] = []
    for current, _dirs, files in os.walk(directory):
        for name in files:
            path = os.path.join(current, name)
            if path.endswith(extension):
                paths.append(path)
    return paths


if __name__ == "__main__":
    main()
