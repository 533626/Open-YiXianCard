"""Zero-dependency NDJSON client for `global_env serve`."""
from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
from typing import Any, Mapping, Sequence

try:
    import orjson
except ImportError:
    orjson = None

_DEFAULT_REPO_ROOT = Path(__file__).resolve().parents[2]


def _default_serve_bin(repo_root: Path) -> Path:
    suffix = ".exe" if os.name == "nt" else ""
    rel = repo_root / "env-rust" / "target" / "release" / f"global_env{suffix}"
    if rel.exists():
        return rel
    return repo_root / "env-rust" / "target" / "debug" / f"global_env{suffix}"


class EnvServeClient:
    """NDJSON `global_env serve` subprocess client (`YIXIAN_REAL_INITIATIVE=1` default)."""

    def __init__(
        self,
        serve_bin: Path | str | None = None,
        env_root: Path | str | None = None,
        *,
        real_initiative: bool | None = None,
    ) -> None:
        self.env_root = Path(env_root) if env_root is not None else _DEFAULT_REPO_ROOT
        self.serve_bin = (
            Path(serve_bin) if serve_bin is not None else _default_serve_bin(self.env_root)
        )
        if not self.serve_bin.exists():
            raise FileNotFoundError(
                f"global_env binary not found at {self.serve_bin}; "
                "build it with `cargo build --release --locked --manifest-path env-rust/Cargo.toml --bin global_env`"
            )
        sub_env = dict(os.environ)
        if real_initiative is not None:
            sub_env["YIXIAN_REAL_INITIATIVE"] = "1" if real_initiative else "0"
        elif "YIXIAN_REAL_INITIATIVE" not in sub_env:
            sub_env["YIXIAN_REAL_INITIATIVE"] = "1"

        self.real_initiative = sub_env.get("YIXIAN_REAL_INITIATIVE") == "1"
        self.proc = subprocess.Popen(
            [str(self.serve_bin), "serve", str(self.env_root)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            bufsize=1,
            env=sub_env,
        )

        try:
            pong = self.cmd({"cmd": "ping"})
            if sub_env.get("YIXIAN_ROBUST_BEAM") == "1" and pong.get("robustBeam") is not True:
                raise RuntimeError("native server did not enable robust beam planning")
            caps = pong.get("capabilities") or ()
        except Exception:
            self.close()
            raise
        self.supports_delta_views = "deltaViews" in caps
        self.supports_cached_ranks = "cachedRanks" in caps
        self.supports_public_boards = "publicBoards" in caps
        self.supports_fork = "fork" in caps
        self.supports_workspaces = "workspaces" in caps
        self.supports_memory_fuse = "memoryFuse" in caps

    def _encode(self, payload: Mapping[str, Any]) -> str:
        if orjson is None:
            return json.dumps(payload, separators=(",", ":"))
        try:
            return orjson.dumps(payload).decode("utf-8")
        except TypeError:
            return json.dumps(payload, separators=(",", ":"))

    def cmd(self, req: Mapping[str, Any], *, workspace: str | None = None) -> dict[str, Any]:
        assert self.proc.stdin is not None and self.proc.stdout is not None
        payload = req if workspace is None or "workspace" in req else {**req, "workspace": workspace}
        wire = self._encode(payload)
        self.proc.stdin.write(wire + "\n")
        self.proc.stdin.flush()
        line = self.proc.stdout.readline()
        if not line:
            raise RuntimeError(
                f"env serve closed the stream for {payload.get('cmd')!r} (exit={self.proc.poll()})"
            )
        resp = json.loads(line) if orjson is None else orjson.loads(line)
        if not resp.get("ok"):
            raise RuntimeError(f"env error: {resp}")
        return resp

    def fork(
        self,
        specs: Sequence[Mapping[str, Any] | tuple[int, int]],
        *,
        src: str = "main",
        dst: str = "branch",
        seat: int = 0,
        sanitize: bool = True,
        return_views: bool = True,
    ) -> dict[str, Any]:
        """Clone selected matches from `src` into workspace `dst` under fresh CRN seeds."""
        wire_specs = [
            dict(spec)
            if isinstance(spec, Mapping)
            else {"matchIndex": int(spec[0]), "branchSeed": int(spec[1])}
            for spec in specs
        ]
        return self.cmd({
            "cmd": "fork",
            "src": src,
            "dst": dst,
            "seat": int(seat),
            "sanitizePrivate": bool(sanitize),
            "returnViews": bool(return_views),
            "specs": wire_specs,
        })

    def close(self) -> None:
        if self.proc.poll() is not None:
            return
        try:
            if self.proc.stdin is not None:
                self.proc.stdin.close()
        except OSError:
            pass
        try:
            self.proc.wait(timeout=2.0)
        except subprocess.TimeoutExpired:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=2.0)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(timeout=2.0)
        finally:
            if self.proc.stdout is not None:
                try:
                    self.proc.stdout.close()
                except OSError:
                    pass

    def __enter__(self) -> EnvServeClient:
        return self

    def __exit__(self, *_exc: Any) -> None:
        self.close()
