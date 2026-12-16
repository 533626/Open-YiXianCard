#!/usr/bin/env python3
"""引擎 PGO（配置文件引导优化）构建：插桩构建 → 跑训练负载 → 合并 profile → 优化构建 → 拷入 target/release。

训练输入由 OYX_PGO_ROUNDS 指定，目录中每个 JSON 对应一场战斗。
PGO 只影响代码布局 / 内联 / 分支预测，不改语义：产物须与普通构建逐场一致（脚本末尾跑 strict 复核）。

产物拷进 target/release/：源码不变时普通 `cargo build --release` 视为最新、不覆盖；源码一变就按普通构建重编
（规则永远是最新源码，只是暂时失去 PGO，重跑本脚本即可）。

  python3 engine-rust/scripts/build_pgo.py                      # solve_deck_batch / replay_slice / solve_deck
  python3 engine-rust/scripts/build_pgo.py --extra <dir>        # 另加一份回放语料目录参与训练

Python port of `build-pgo.ts`（TS→Python 迁移，见
artifacts/evidence/engineering/ts2py-rust-scripts/build-pgo/ 的等价性证据；manifest 的 `created`
时间戳与 profdata/二进制哈希属 PGO 管线固有非确定字段（见 run-determinism.txt），
等价对比时排除，其余字段须与 TS 版一致）。
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from datetime import datetime, timezone

repo_root = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
engine_root = os.path.normpath(os.path.join(repo_root, "engine-rust"))
pgo_root = os.path.normpath(os.path.join(engine_root, "target", "pgo"))
profile_dir = os.path.join(pgo_root, "raw")
merged_profile = os.path.join(pgo_root, "merged.profdata")
BINS = ["solve_deck_batch", "replay_slice", "solve_deck"]
training_root = os.environ.get("OYX_PGO_ROUNDS", "")


class BuildError(Exception):
    pass


def js_timestamp_now() -> str:
    """与 new Date().toISOString() 同形：2026-10-29T12:34:56.789Z。"""
    now = datetime.now(timezone.utc)
    return now.strftime("%Y-%m-%dT%H:%M:%S.") + f"{now.microsecond // 1000:03d}Z"


def js_number(value) -> int | float:
    """Mimic JS `Number()` for the value shapes that occur in fixtures（当前语料只有整数 id）。"""
    if isinstance(value, bool):
        return 1 if value else 0
    if isinstance(value, (int, float)):
        return value
    if isinstance(value, str):
        text = value.strip()
        if text == "":
            return 0
        try:
            return int(text, 10)
        except ValueError:
            return float(text)
    raise BuildError(f"无法按 Number() 解释 fixture id：{value!r}")


def _js_dumps(value) -> str:
    """与 JSON.stringify 无缩进形态一致（键序保持插入序，紧凑分隔符，非 ASCII 不转义）。"""
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False)


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def source_hashes() -> dict[str, str]:
    paths = [
        os.path.join(engine_root, "Cargo.toml"),
        os.path.join(engine_root, "Cargo.lock"),
        os.path.join(engine_root, "build.rs"),
    ]
    for folder in ("src", "data"):
        folder_root = os.path.join(engine_root, folder)
        for current, _dirs, files in os.walk(folder_root):
            for name in files:
                paths.append(os.path.join(current, name))
    result: dict[str, str] = {}
    for path in sorted(paths):
        rel = os.path.relpath(path, repo_root)
        with open(path, "rb") as handle:
            result[rel] = sha256_hex(handle.read())
    return result


def run(cmd: list[str], env: dict[str, str] | None = None, stdin: str | None = None) -> str:
    merged_env = {**os.environ, **(env or {})}
    proc = subprocess.run(
        cmd,
        cwd=repo_root,
        env=merged_env,
        input=stdin.encode("utf-8") if stdin is not None else None,
        stdin=None if stdin is not None else subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=None,
    )
    if proc.returncode != 0:
        raise BuildError(f"命令失败（{proc.returncode}）：{' '.join(cmd)}")
    return proc.stdout.decode("utf-8", errors="replace")


def llvm_profdata() -> str:
    sysroot = run(["rustc", "--print", "sysroot"]).strip()
    match = re.search(r"host: (\S+)", run(["rustc", "-vV"]))
    host = match.group(1) if match else ""
    path = os.path.join(sysroot, "lib", "rustlib", host, "bin", "llvm-profdata")
    if not os.path.exists(path):
        raise BuildError(f"缺 llvm-profdata：先执行 `rustup component add llvm-tools`（查找路径 {path}）")
    return path


def cargo_build(target_dir: str, rustflags: str) -> None:
    bin_args: list[str] = []
    for bin_name in BINS:
        bin_args += ["--bin", bin_name]
    run(["cargo", "build", "--release", "--manifest-path", os.path.join(engine_root, "Cargo.toml"), *bin_args,
         "--target-dir", target_dir], env={"RUSTFLAGS": rustflags})


def fixture_files(root: str) -> list[str]:
    out: list[str] = []
    for current, _dirs, files in os.walk(root):
        for name in files:
            if name.endswith(".json"):
                out.append(os.path.join(current, name))
    return sorted(out)


def batch_training_input() -> str:
    """training_root 语料 → solve_deck_batch 常驻模式请求（整份 fixture + 我方现阵为卡组，compact 回复），练批服务路径。"""
    lines: list[str] = []
    batch: list[dict] = []
    for path in fixture_files(training_root):
        with open(path, "r", encoding="utf-8", errors="replace") as handle:
            fixture = json.load(handle)
        players = (fixture or {}).get("players") if isinstance(fixture, dict) else None
        cards = (((players or {}).get("p1") or {}).get("cards")) if isinstance(players, dict) else None
        ids = [js_number(card.get("id")) for card in (cards or [])]
        if not ids:
            continue
        deck = (list(ids) + [ids[0]] * 8)[:8]
        batch.append({"id": str(len(batch)), "fixture": fixture, "side": "p1", "scoreProfile": "hpDelta",
                      "deck": deck, "battleSeeds": [42]})
        if len(batch) == 64:
            lines.append(_js_dumps({"requests": batch, "compact": True}))
            batch = []
    if batch:
        lines.append(_js_dumps({"requests": batch, "compact": True}))
    return "\n".join(lines) + "\n"


def parse_args(argv: list[str]) -> tuple[list[str], str]:
    extra: list[str] = []
    release = os.path.join(engine_root, "target", "release")
    index = 0
    while index < len(argv):
        arg = argv[index]
        if arg == "--":
            index += 1
            continue
        if arg == "--extra" and index + 1 < len(argv):
            index += 1
            extra.append(os.path.abspath(argv[index]))
        elif arg == "--output-dir" and index + 1 < len(argv):
            index += 1
            release = os.path.abspath(argv[index])
        else:
            raise BuildError(f"未知参数或缺少值：{arg}")
        index += 1
    return extra, release


def main() -> None:
    if not os.path.isdir(training_root) or not fixture_files(training_root):
        raise BuildError("请设置 OYX_PGO_ROUNDS 指向非空训练目录")
    extra, release = parse_args(sys.argv[1:])

    profdata = llvm_profdata()
    sources = source_hashes()
    shutil.rmtree(profile_dir, ignore_errors=True)
    os.makedirs(profile_dir, exist_ok=True)
    gen_dir = os.path.join(pgo_root, "gen")
    use_dir = os.path.join(pgo_root, "use")

    print("1/4 插桩构建")
    cargo_build(gen_dir, f"-Cprofile-generate={profile_dir}")
    print("2/4 训练负载：training_root 严格回放 + 批评估" + (f" + {', '.join(extra)}" if extra else ""))
    gen = lambda bin_name: os.path.join(gen_dir, "release", bin_name)
    run([gen("replay_slice"), "--strict", training_root])
    for directory in extra:
        run([gen("replay_slice"), "--admission", directory])
    run([gen("solve_deck_batch"), "--serve"], env={"SOLVE_DECK_BATCH_THREADS": "1"}, stdin=batch_training_input())
    print("3/4 合并 profile")
    run([profdata, "merge", "-o", merged_profile, profile_dir])
    print("4/4 优化构建")
    cargo_build(use_dir, f"-Cprofile-use={merged_profile} -Cllvm-args=-pgo-warn-missing-function=false")
    strict = json.loads(run([os.path.join(use_dir, "release", "replay_slice"), "--strict", training_root]))
    if strict["total"] != strict["exact"]:
        raise BuildError(f"PGO 产物 strict 复核失败：{strict['exact']}/{strict['total']}")
    admission = json.loads(run([os.path.join(use_dir, "release", "replay_slice"), "--admission", training_root]))
    if _js_dumps(sources) != _js_dumps(source_hashes()):
        raise BuildError("PGO 构建期间源码变化，拒绝发布产物")
    os.makedirs(release, exist_ok=True)
    artifacts: dict[str, str] = {}
    for bin_name in BINS:
        staged = os.path.join(use_dir, "release", bin_name)
        with open(staged, "rb") as handle:
            artifacts[bin_name] = sha256_hex(handle.read())
        pending = os.path.join(release, f"{bin_name}.pgo-{os.getpid()}")
        shutil.copyfile(staged, pending)
        shutil.copymode(staged, pending)
        installed = os.path.join(release, bin_name)
        os.replace(pending, installed)
        if not os.access(installed, os.X_OK):
            raise BuildError(f"PGO 产物不可执行：{installed}")
    with open(merged_profile, "rb") as handle:
        merged_profile_sha = sha256_hex(handle.read())
    manifest = {
        "schema": "engine-pgo-v1",
        "created": js_timestamp_now(),
        "rustc": run(["rustc", "-vV"]).strip(),
        "sources": sources,
        "artifacts": artifacts,
        "training": {"training_root": training_root, "extra": extra, "mergedProfileSha256": merged_profile_sha},
        "strict": strict,
        "admission": admission,
    }
    with open(os.path.join(release, "PGO_MANIFEST.json"), "w", encoding="utf-8") as handle:
        handle.write(json.dumps(manifest, indent=2, ensure_ascii=False))
    with open(os.path.join(pgo_root, "BUILT"), "w", encoding="utf-8") as handle:
        handle.write(f"{js_timestamp_now()} strict {strict['exact']}/{strict['total']}\n")
    print(f"完成：{' / '.join(BINS)} → {release}（strict {strict['exact']}/{strict['total']} exact）")


if __name__ == "__main__":
    try:
        main()
    except BuildError as error:
        print(f"error: {error}", file=sys.stderr)
        sys.exit(1)
