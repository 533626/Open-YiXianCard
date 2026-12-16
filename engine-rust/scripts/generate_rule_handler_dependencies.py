#!/usr/bin/env python3
"""Regenerate data/rule-handler-dependencies.json from the static Rust source scan.

Python port of `generate-rule-handler-dependencies.ts`（TS→Python 迁移，见
artifacts/evidence/engineering/ts2py-rust-scripts/rule-handler-dependencies/ 的等价性证据）。
"""
from __future__ import annotations

import json
import os
import sys

from lib.rust_handler_dependency_extraction import extract_rust_handler_dependency_index

engine_root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
output_path = os.path.join(engine_root, "data", "rule-handler-dependencies.json")


def main() -> None:
    index = extract_rust_handler_dependency_index(engine_root)
    output = json.dumps(index, indent=2, ensure_ascii=False) + "\n"

    if "--check" in sys.argv[1:]:
        with open(output_path, "r", encoding="utf-8") as handle:
            current = handle.read()
        if current != output:
            raise ValueError(
                "Rust static handler dependency index is stale; run python3 engine-rust/scripts/generate_rule_handler_dependencies.py",
            )
    else:
        with open(output_path, "w", encoding="utf-8") as handle:
            handle.write(output)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, RuntimeError) as error:
        print(f"error: {error}", file=sys.stderr)
        sys.exit(1)
