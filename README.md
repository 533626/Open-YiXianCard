# Open-YiXianCard 战斗引擎

非官方的《弈仙牌》单场战斗引擎，以 Rust 实现。输入已解析的战斗初始状态，模拟卡牌效果、状态、伤害和行动，输出战斗结果及事件。项目独立于游戏开发者和发行商；游戏名称、商标及其他第三方材料归各自权利人所有，详见 [NOTICE](NOTICE) 和 [LICENSE](LICENSE)。

## 引擎

引擎从已解析的战斗初始状态运行至终局，处理卡牌、状态、伤害、治疗、资源与行动，并提供战斗结果、事件和追踪数据。Rust 库同时支持原生和 WebAssembly 构建；规则以原作 Steam build **27321790** 为目标。

## 本地回放转换

用 `replay_import` 在本地复演原版客户端的 `.bin` 记录或第三方镜像的 JSON / JSONL 记录。工具会读取仙魔效果的选择参数，并用公开的引擎卡表与等级生命表还原战斗。

安装 Rust 和 Cargo 后，在仓库根目录运行以下命令。

```bash
cargo run --release --manifest-path engine-rust/Cargo.toml --bin replay_import -- <record.bin|record.json|record.jsonl>
```

可加 `--round N` 只跑第 N 轮，也可用 `--write-fixtures DIR` 将每轮的战斗输入写到指定目录。输入文件省略时间戳、玩家 UID 和姓名。工具只在本地处理记录，仓库不分发对局语料。

逐轮 JSON 报告对照记录值 `expected` 与复演值 `actual`。胜方、行动次数和双方生命值之差三项全部相同，`exact` 才为真。任一可执行轮次不匹配时，退出码非零。

## S10 天梯复核

在 78 个房间的 10,039 条分轮记录中，按房间、轮次和对阵双方去重后共 5,154 战。**5,152 战**的三项结果与记录一致。另两战均涉及「水灵·泉涌」在仙魔效果生效前的结算。逐步复演中，引擎与目标版本原版客户端的行动、状态和终局均一致，胜方与记录不同。记录本身无法确认服务端构建版本。

## 回放验证

历史批次覆盖 [sharpobject/yxp_replays](https://huggingface.co/datasets/sharpobject/yxp_replays) 的 120 个分片（34910000–35029000），包含普通、练习和天梯模式。开发仓当时核验了 491,287 条可执行回放，其中 491,280 条的四项终局指标完全匹配，另 7 条经逐局复核确认存在原版客户端与服务端记录分歧。这批历史结果与上面的 S10 天梯复核分开统计。

感谢 **sharpobject** 公开弈仙牌对局语料。

## 构建与使用

安装 Rust 和 Cargo 后，在仓库根目录运行：

```bash
cargo check --manifest-path engine-rust/Cargo.toml --locked
cargo build --release --manifest-path engine-rust/Cargo.toml --locked
cargo test --manifest-path engine-rust/Cargo.toml --locked
```

公开树的测试不依赖私有 fixture。Rust 库入口及公开类型见 [engine-rust/src/lib.rs](engine-rust/src/lib.rs)。调用方负责准备符合引擎契约的战斗初始状态；部分数据加载接口以仓库根目录为输入。
