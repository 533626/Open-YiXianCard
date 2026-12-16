#!/usr/bin/env python3
"""Rust card-effect catalog（data/card-effect-catalog.json）是 Rust 可执行卡牌的审计清单，
由人随 Card_* handler 增删维护；Rust 单测按 handler 双向校验。本脚本只做规范化
（去重、归一化 base id、升序），--check 校验文件已是规范形。

Python port of `generate-card-effect-catalog.ts`（TS→Python 迁移，见
artifacts/evidence/engineering/ts2py-rust-scripts/card-effect-catalog/ 的等价性证据）。
"""
from __future__ import annotations

import json
import os
import sys

engine_root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
output_path = os.path.join(engine_root, "data", "card-effect-catalog.json")


def normalize_base_id(card_id: int) -> int:
    if card_id in (0, 10_000, 20_000):
        return 0
    return card_id - (card_id % 1_000_000) // 10_000 * 10_000


def main() -> None:
    with open(output_path, "r", encoding="utf-8") as handle:
        current = handle.read()
    parsed = json.loads(current)
    executable_base_ids_raw = parsed.get("executableBaseIds") if isinstance(parsed, dict) else None
    schema_version = parsed.get("schemaVersion") if isinstance(parsed, dict) else None
    schema_version_ok = isinstance(schema_version, int) and not isinstance(schema_version, bool) \
        and schema_version == 1
    if (
        not isinstance(parsed, dict)
        or not schema_version_ok
        or not isinstance(executable_base_ids_raw, list)
        or len(executable_base_ids_raw) == 0
        or not all(isinstance(item, int) and not isinstance(item, bool) for item in executable_base_ids_raw)
    ):
        raise ValueError("Rust card-effect catalog is malformed")
    executable_base_ids = sorted({normalize_base_id(item) for item in executable_base_ids_raw})

    output = json.dumps(
        {
            "schemaVersion": 1,
            "source":
                "Audited Rust card-effect dispatch; normalized base IDs verified bidirectionally against Rust handlers",
            "executableBaseIds": executable_base_ids,
        },
        indent=2,
        ensure_ascii=False,
    ) + "\n"

    if "--check" in sys.argv[1:]:
        if current != output:
            raise ValueError(
                "Rust card-effect catalog is not normalized; run python3 engine-rust/scripts/generate_card_effect_catalog.py",
            )
    else:
        with open(output_path, "w", encoding="utf-8") as handle:
            handle.write(output)


if __name__ == "__main__":
    try:
        main()
    except ValueError as error:
        print(f"error: {error}", file=sys.stderr)
        sys.exit(1)
