# Open-YiXianCard 战斗引擎与整局环境

非官方的《弈仙牌》Rust 模拟器。战斗引擎负责单场结算，整局环境负责多席位的回合推进和决策。项目独立于游戏开发者和发行商；游戏名称、商标及其他第三方材料归各自权利人所有，详见 [NOTICE](NOTICE) 和 [LICENSE](LICENSE)。

## 引擎

引擎从已解析的战斗初始状态运行至终局，处理卡牌、状态、伤害、治疗、资源与行动，并提供战斗结果、事件和追踪数据。规则以原作 Steam build **27644787** 为目标。

## 整局环境

[env-rust](env-rust/src/lib.rs) 提供八席对局、卡池、突破、布阵和结算。它调用同一套战斗引擎，支持无赛季和仙魔赛季。部分抽样概率采用模拟假设，未建模的效果可能返回错误。

在仓库根目录启动 `global_env serve .`，每行输入一条 JSON 命令。以下命令加载公开规则表并检查服务是否返回 `"pong":true`。

```bash
echo '{"cmd":"ping"}' | cargo run --locked --manifest-path env-rust/Cargo.toml --bin global_env -- serve .
```

使用 [MatchConfig](env-rust/src/global_env.rs) 传入随机种子、赛季、八席角色与副职、回合上限。用 `reset` 创建对局，后续命令沿用同一个进程内的状态。完整命令见 [global_env](env-rust/src/bin/global_env.rs)。

## 本地回放转换

用 `replay_import` 在本地复演原版客户端的 `.bin` 记录或第三方镜像的 JSON / JSONL 记录。工具会读取仙魔效果的选择参数，并用公开的引擎卡表与等级生命表还原战斗。

安装 Rust 和 Cargo 后，在仓库根目录运行以下命令。

```bash
cargo run --release --manifest-path engine-rust/Cargo.toml --bin replay_import -- <record.bin|record.json|record.jsonl>
```

可加 `--round N` 只跑第 N 轮。输入文件省略时间戳、玩家 UID 和姓名。工具只在本地处理记录，仓库不分发对局语料。

逐轮 JSON 报告对照记录值 `expected` 与复演值 `actual`。胜方、行动次数和双方生命值之差三项全部相同，`exact` 才为真。任一可执行轮次不匹配时，退出码非零。

## 构建与使用

安装 Rust 和 Cargo 后，在仓库根目录运行：

```bash
cargo check --manifest-path engine-rust/Cargo.toml --locked
cargo build --release --manifest-path engine-rust/Cargo.toml --locked
cargo test --manifest-path engine-rust/Cargo.toml --locked
cargo test --manifest-path env-rust/Cargo.toml --locked
```

Rust 库入口及公开类型见 [engine-rust/src/lib.rs](engine-rust/src/lib.rs)。调用方负责准备符合引擎契约的战斗初始状态；部分数据加载接口以仓库根目录为输入。

## 已知端服差异（Steam build 27644787）

引擎默认以 `27644787` 客户端逻辑为准，但**不还原**客户端空引用崩溃等偶然 bug。以下 6 项在 `27644787` 客户端源码与排位服务端实测回放之间存在已观测分叉，特此记录：

1. **魔剑·七伤（469）**：客户端在 `Card_469.cs` 提前快照双方负面层数；排位服务端在首段结算后再读对方负面层数。
2. **连环剑阵（1000064）+ 追击刻纹（13006）**：基础版 `Card_64.cs` 保存并恢复了 `hadUsed`，但 `Card_1000064.cs` 漏存漏恢复导致 `13006` 失效；排位服务端未受该漏写影响。
3. **7149（开战体魄）**：客户端读 `GetLastRoundPermanentBuffValue(BuffType.TiPo)`；排位服务端对非镜像读开战天赋生效后的体魄。
4. **31001（前四格剑牌判定）**：客户端扫当前 `battleDeckCardItemList[0..num]`（临时牌覆盖槽位会自满）；排位服务端查栈底物理牌。
5. **1009 与天赋 52（末三格升级）**：客户端未排除天赋 52 替换格；排位服务端跳过天赋 52 替换格。
6. **27023 与转势（崩拳加成清理）**：客户端 `CardActionBase.cs:7824-7829` 先判 `characterBattleAnimator_ != null`，下一行却无条件调用 `PlayAnimation`，导致非李㵘（`4000005`）空引用并跳过清理；引擎不还原该崩溃 bug，如实记录此客户端缺陷与服务端正常清理行为的差异。

`30010`、`13018`/`30005` 顺序、`木灵·春风拂 + 幻·金灵印`、`狂剑·双龙`、`30014`、`云剑·唤雨 + 察体` 与 `39002`（+5 换牌机会）均已与 `27644787` 对齐，不列入上述分叉。
