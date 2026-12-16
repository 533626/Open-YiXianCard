"""Emulation of JavaScript `String.prototype.localeCompare`（bun/ICU 根 locale）.

TS 版脚本用 `localeCompare` 排序路径与标识符；ICU 根 locale 的排序与字节序不同
（如 `_` < `.` < 字母、数字在字母前、小写在大写前）。本模块按 ICU 的多轮比较
（先全串 primary，再 tertiary 大小写）为 ASCII 可见字符复刻该顺序：

- 字符 primary 权重来自 bun 1.4 对单个 ASCII 字符 `localeCompare` 排序的实测
  （见 artifacts/evidence/engineering/ts2py-rust-scripts/icu-collation/ 的取证脚本与输出）；
- 字母大小写只差 tertiary（小写在前）；数字/标点为中性字符（tertiary 0）；
- 表外字符按码位排在 ASCII 之后（本仓库路径/标识符实际不含此类字符）。
"""
from __future__ import annotations

_PUNCT = " _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$"

_PRIMARY: dict[str, int] = {}
for _rank, _ch in enumerate(_PUNCT):
    _PRIMARY[_ch] = _rank
for _rank, _ch in enumerate("0123456789"):
    _PRIMARY[_ch] = len(_PUNCT) + _rank
for _rank, _ch in enumerate("abcdefghijklmnopqrstuvwxyz"):
    _PRIMARY[_ch] = len(_PUNCT) + 10 + _rank
    _PRIMARY[_ch.upper()] = len(_PUNCT) + 10 + _rank

_OTHER_BASE = len(_PRIMARY) + 1

_TERTIARY_LOWER = 1
_TERTIARY_UPPER = 2


def _is_lower(ch: str) -> bool:
    return "a" <= ch <= "z"


def _is_upper(ch: str) -> bool:
    return "A" <= ch <= "Z"


def collation_key(text: str) -> tuple[tuple[int, ...], tuple[int, ...]]:
    """Sort key reproducing ICU root-locale multi-pass ordering."""
    primaries: list[int] = []
    tertiaries: list[int] = []
    for ch in text:
        primaries.append(_PRIMARY.get(ch, _OTHER_BASE + ord(ch)))
        if _is_lower(ch):
            tertiaries.append(_TERTIARY_LOWER)
        elif _is_upper(ch):
            tertiaries.append(_TERTIARY_UPPER)
        else:
            tertiaries.append(0)
    return (tuple(primaries), tuple(tertiaries))


def locale_compare(left: str, right: str) -> int:
    """Sign-compatible replacement for `left.localeCompare(right)`."""
    left_key, right_key = collation_key(left), collation_key(right)
    if left_key < right_key:
        return -1
    if left_key > right_key:
        return 1
    return 0
