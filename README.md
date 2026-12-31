# Open-YiXianCard

非官方《弈仙牌》Rust 战斗引擎与八席整局环境，规则目标为原作 Steam build **27803900**。项目独立于游戏开发者与发行商；游戏名称、商标及第三方材料归各自权利人所有，见 [NOTICE](NOTICE) 与 [LICENSE](LICENSE)。

> Unofficial deterministic Rust battle engine and 8-player whole-match environment for *YiXianPai* (Steam build 27803900), with an NDJSON server (`global_env serve`) and a minimal Python client (`env-rust/python/env_serve_client.py`).

## 组件

- **战斗引擎**（[engine-rust/src/lib.rs](engine-rust/src/lib.rs)）：单场战斗确定性结算，输出胜负、行动次数、生命差、事件与追踪数据。
- **整局环境**（[env-rust/src/lib.rs](env-rust/src/lib.rs)）：八席回合推进、卡池、突破、布阵与结算，支持无赛季与仙魔赛季。固定 `seed` 可复现，支持多局批量推进（`BatchEnv`）和工作区分支（`fork` / `sanitizePrivate`）。
- **Python 客户端入口**（[env-rust/python/env_serve_client.py](env-rust/python/env_serve_client.py)）：零依赖 NDJSON 客户端 `EnvServeClient`，直接通过标准输入/输出驱动 `global_env serve`。

## 构建与运行

以下命令在仓库根目录执行（Windows CMD / PowerShell 与 Linux / macOS 通用）：

```bash
cargo test --locked --manifest-path engine-rust/Cargo.toml
cargo test --locked --manifest-path env-rust/Cargo.toml
cargo build --release --locked --manifest-path env-rust/Cargo.toml --bin global_env
cargo run --locked --manifest-path env-rust/Cargo.toml --bin global_env -- smoke
```

### Python 最小示例

直接复用 `env-rust/python/env_serve_client.py`。下面示例演示席位 0 发送计划（合成、选仙命、布阵），其余 7 席使用内置 `beam` 束搜索：

```python
import sys
sys.path.insert(0, "env-rust/python")
from env_serve_client import EnvServeClient

roster = [{"characterId": 1000001, "careerId": 2 + (i % 4)} for i in range(8)]
with EnvServeClient() as client:
    res = client.cmd({
        "cmd": "reset",
        "configs": [{"seed": 42, "seasonMechanism": 0, "maxRounds": 20, "roster": roster}],
    })
    while not res["views"][0]["done"]:
        seat0 = res["views"][0]["seats"][0]
        my_plan = {
            "upgrade": True,
            "talentChoice": 0 if seat0["talentCandidates"] else None,
            "deploy": seat0["hand"][: len(seat0["grid"])],
            "beamBudget": "none",
        }
        bot_plan = {"upgrade": True, "beamBudget": "lite"}
        res = client.cmd({"cmd": "round", "plans": [[my_plan] + [bot_plan] * 7]})
    view = res["views"][0]
    print("round:", view["round"], "placements:", view["placements"])
```

批量推进时可在单次 `reset` / `round` 中传入多份 `configs` / `plans` 并行运行多局。

## 观测、动作与服务协议速查

### 观测 `views[match]` 与 `views[match].seats[seat]`

| 路径 / 字段 | 说明 |
| --- | --- |
| `round` / `phase` / `done` / `placements` / `nextOpponents` | 当前轮次、阶段、是否终局、八席名次（未淘汰为 `null`）、下轮对手席位 |
| `seats[s].hand` / `grid` / `level` / `exp` / `life` / `chance` | 手牌 ID、场上卡槽（0 为空槽）、境界、修为、命元、剩余换牌次数 |
| `seats[s].talents` / `talentCandidates` / `daoyunCandidates` | 已选仙命、当前待选突破仙命、当前待选道韵 |
| `seats[s].handCap` / `chanceCap` / `expToNextBreakthrough` / `poolRemaining` | 手牌上限、换牌上限、距下次突破修为、牌池剩余统计 |
| `seats[s].xianMo` / `perms` | 仙魔赛季策略/计数器状态、永久属性字典 |

### 动作计划 `plans[match][seat]`（[SeatPlan](env-rust/src/global_env/batch.rs)）

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `replaceCards` / `refineCards` | `int[]` | 本回合要换牌 / 炼化的手牌 ID 列表 |
| `upgrade` | `bool` | 是否自动合成升星 |
| `deploy` | `int[]` | 期望上阵卡组顺序；留空且启用束搜索时由引擎自动排阵 |
| `talentChoice` / `talentRank` | `int?` / `int[]` | 突破仙命选择索引 / 优先级列表 |
| `xianmoChoice` / `xianmoUses` | `int?` / `int[]` | 仙魔策略选择索引 / 主动施放策略 ID 列表 |
| `beamBudget` / `beamOpponents` | `"full"\|"lite"\|"none"` / `int[]` | 内置束搜索预算与目标对手；置 `"none"` 则严格按 `deploy` 出阵 |

### `global_env serve` 常用命令（[global_env.rs](env-rust/src/bin/global_env.rs)）

| `cmd` | 用途 |
| --- | --- |
| `ping` | 健康检查与能力探测 |
| `reset` | 批量初始化工作区（支持 `configs`、`policyViews: true`） |
| `round` | 按 `[match][seat]` 计划推进整回合，返回 `views` 与 `reports` |
| `begin_round` / `replace_wave` / `finish_round` | 将单回合拆成三阶段（发牌与窗口 → 换牌/炼化 → 布阵与战斗） |
| `fork` / `drop_workspace` | 复制或释放工作区分支（`sanitizePrivate: true` 可剥离其他席位私密信息） |
| `beam` / `duel` | 内置布阵束搜索 / 指定双方单场对决 |

## 规则边界与说明

- 环境只返回原生对局状态（名次、命元、战斗记录等），不内置特定 reward shaping；实验复现请锁定 Git commit 与每局 `seed`。
- 默认按客户端逻辑结算（不还原空引用崩溃等偶然 bug）；部分卡池与事件抽样概率为模拟假设，共鸣需显式传入 `talentResonances` 或调用 `MatchState::select_resonance`。

## 本地回放复演

可在本地用 `replay_import` 复演自备的 `.bin` / `.json` / `.jsonl` 回放文件（`--round N` 仅跑第 N 轮），按胜方、行动次数与生命差判定 `exact`：

```bash
cargo run --release --locked --manifest-path engine-rust/Cargo.toml --bin replay_import -- <record.bin|record.json|record.jsonl>
```

加上 `--ranked-server` 可对照标准排位（`gameMode=3`，`subMode=0` 或缺省）并额外核对命元伤害与最终命元；导出的 fixture 通过 `source.rankedServerRules` 记录该模式。

<details>
<summary>端服分叉口径与指定共鸣离线对局说明</summary>

当前 `--ranked-server` 保留的已知端服分叉：

1. **魔剑·七伤（469）**：客户端提前快照双方负面层数；排位服务端在首段结算后读取。

### 指定共鸣的离线对局

在 `env-rust` 的准备阶段，对完成 attach 的对局调用 `MatchState::select_resonance(seat, id)`。也可在 `global_env` 重置请求中传入 `configs[i].talentResonances`，数组按座位排列，0 表示不选。未提供时不自动分配共鸣。选择奖励只结算一次，载入快照沿用已有的选择与消耗记录。

共鸣的轮数门槛按整局轮数判断。单场输入需要提供 `source.round` 和玩家的共鸣编号。普通排位分片可能不含共鸣选择字段，核对这些分片只能验证对应模式的战斗。共鸣触发和跨轮效果另有指定初始状态的测试。

</details>

## Contributing

非常欢迎提交 Issue 与 Pull Request：
- 被采纳的 PR 会保留原作者署名，通过全套 Rust 测试与回放校验后合入并关闭 PR；
- 合入提交会自动附带 `Co-authored-by:` 署名，确保贡献者在 GitHub 贡献记录中正常显示。

<!-- 仅补录自动化前的历史漏记 PR；后续新 PR 保留 Git Author 由导出工作流自动署名，不再往此列表追加。 -->
### 贡献者与致谢

- **sharpobject**：PR #1（按顺序维护门派与副职牌池）。
- **Airexplosion**：PR #3（`replay_import` 可选 `--ranked-server` 排位复演模式）、PR #5（补齐百家开局/突破仙命、好奇心、血脉潜能与后期发牌规则）。
