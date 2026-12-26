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
2. **连环剑阵（1000064）+ 追击刻纹（13006）**：客户端漏存/恢复 `hadUsed` 导致 `13006` 失效；排位服务端正常触发。
3. **7149（开战体魄）**：客户端读上轮体魄；排位服务端对非镜像读开战天赋生效后的体魄。
4. **31001**：客户端扫描当前前 2/4 格（临时牌覆盖时可能匹配自身）；排位模式按实际装备牌判断。
5. **27023 与转势**：客户端在非李㵘（`4000005`）处空引用跳过崩拳加成清理；排位模式照常清理。
