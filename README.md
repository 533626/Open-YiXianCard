# Open-YiXianCard 战斗引擎与整局环境

非官方的《弈仙牌》Rust 模拟器。战斗引擎负责单场结算，整局环境负责多席位的回合推进和决策。项目独立于游戏开发者和发行商；游戏名称、商标及其他第三方材料归各自权利人所有，详见 [NOTICE](NOTICE) 和 [LICENSE](LICENSE)。

## 引擎

引擎从已解析的战斗初始状态运行至终局，处理卡牌、状态、伤害、治疗、资源与行动，并提供战斗结果、事件和追踪数据。规则以原作 Steam build **27404676** 为目标。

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
