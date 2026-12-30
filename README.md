# Open-YiXianCard

非官方《弈仙牌》Rust 战斗引擎与整局环境，规则目标为原作 Steam build **27685464**。项目独立于游戏开发者与发行商；游戏名称、商标及第三方材料归各自权利人所有，见 [NOTICE](NOTICE) 与 [LICENSE](LICENSE)。

## 组件

- **战斗引擎**（[engine-rust/src/lib.rs](engine-rust/src/lib.rs)）：单场战斗确定性结算，输出胜负、行动次数、生命差、事件与追踪数据。
- **整局环境**（[env-rust/src/lib.rs](env-rust/src/lib.rs)）：八席回合推进、卡池、突破、布阵与结算，支持无赛季与仙魔赛季（部分抽样概率为模拟假设）。配置见 [MatchConfig](env-rust/src/global_env.rs)，服务协议见 [global_env](env-rust/src/bin/global_env.rs)。

## 构建与运行

以下命令在仓库根目录执行（Windows CMD / PowerShell 与 Linux / macOS 通用）：

```
cargo test --locked --manifest-path engine-rust/Cargo.toml
cargo test --locked --manifest-path env-rust/Cargo.toml
cargo run --locked --manifest-path env-rust/Cargo.toml --bin global_env -- smoke
```

如需启动交互式整局环境服务，运行 `cargo run --locked --manifest-path env-rust/Cargo.toml --bin global_env -- serve .`，随后通过标准输入按行发送 JSON 命令（如 `{"cmd":"ping"}`）。

## 本地回放复演

仓库不分发对局语料。可在本地用 `replay_import` 复演 `.bin` / `.json` / `.jsonl` 记录（`--round N` 仅跑第 N 轮），按胜方、行动次数与生命差判定 `exact`：

```
cargo run --release --locked --manifest-path engine-rust/Cargo.toml --bin replay_import -- <record.bin|record.json|record.jsonl>
```

加上 `--ranked-server` 可对照标准排位（`gameMode=3`，`subMode=0` 或缺省）并额外核对命元伤害与最终命元；导出的 fixture 通过 `source.rankedServerRules` 记录该模式。

默认按客户端逻辑结算（不还原空引用崩溃等偶然 bug）。当前 `--ranked-server` 保留的已知端服分叉：

1. **魔剑·七伤（469）**：客户端提前快照双方负面层数；排位服务端在首段结算后读取。
2. **临时牌调用（如连环剑阵 1000064、幻·引气剑 262）+ 追击刻纹（13006）**：客户端执行内部临时牌后会把外层槽位 `hadUsed` 置为 `true`，导致外层首次使用的 `13006` 失效；排位服务端保留外层 `hadUsed`，正常触发。
3. **7149（开战体魄）**：客户端读上轮体魄；排位服务端对非镜像读开战天赋生效后的体魄。
4. **31001**：客户端扫描当前前 2/4 格（临时牌覆盖时可能匹配自身）；排位模式按实际装备牌判断。
5. **27023 与转势**：客户端在非李㵘（`4000005`）处空引用跳过崩拳加成清理；排位模式照常清理。
6. **轰雷掣电（4000063、4000091）** 在 `001.0008.0012` 的录像中出现过三种规则。未指定 `--ranked-hexagram` 时，`--ranked-server`（`gameMode=3`）默认与历史排位一致按 `legacy`（随机前 `HasBuff(GuaXiang)`）判断，普通客户端模式按 `current`（`ConsumeGuaXiangForRandom()` 返回值，含 `31014` 耗灵气转卦象）判断；可显式传入 `--ranked-hexagram current|legacy|flagged` 覆盖（`flagged` 逐段读取 `[伤害, 0/1]` 并按标志返灵，适用于 `gameMode=1/2/3` 含标志录像）。仅凭版本号无法区分这些录像。

### 指定共鸣的离线对局

在 `env-rust` 的准备阶段，对完成 attach 的对局调用 `MatchState::select_resonance(seat, id)`。也可在 `global_env` 重置请求中传入 `configs[i].talentResonances`，数组按座位排列，0 表示不选。未提供时不自动分配共鸣。选择奖励只结算一次，载入快照沿用已有的选择与消耗记录。

共鸣的轮数门槛按整局轮数判断。单场输入需要提供 `source.round` 和玩家的共鸣编号。普通排位分片可能不含共鸣选择字段，核对这些分片只能验证对应模式的战斗。共鸣触发和跨轮效果另有指定初始状态的测试。

## Contributing

本仓库是私有开发仓库的**单向导出仓库**（私有仓库保留原版取证语料、自动化验证与训练代码，公开树按清单自动导出）。

非常欢迎提交 Issue 与 Pull Request：
- 被采纳的 PR 会保留原作者署名 cherry-pick / 移植回私有 `main`，通过全套 Rust 测试、导出门禁与回放校验后，经自动导出提交同步回本仓库并关闭 PR；
- 公开导出提交会自动附带 `Co-authored-by:` 署名，确保贡献者在 GitHub 贡献记录中正常显示。

<!-- 仅补录自动化前的历史漏记 PR；后续新 PR 保留 Git Author 由导出工作流自动署名，不再往此列表追加。 -->
### 贡献者与致谢

- **sharpobject**：PR #1（按顺序维护门派与副职牌池），以及持续维护 Hugging Face 对局数据集 [sharpobject/yxp_replays](https://huggingface.co/datasets/sharpobject/yxp_replays)。
- **Airexplosion**：PR #3（`replay_import` 可选 `--ranked-server` 排位复演模式）、PR #5（补齐百家开局/突破仙命、好奇心、血脉潜能与后期发牌规则）。
