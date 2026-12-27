# WindTermPlus 工作约定

本仓库维护独立的 Rust 桌面终端 WindTermPlus，并保留原版 WindTerm 的静态分析工具、报告和上游部分源码。Rust 应用与原版分析工作区独立。项目说明和分析结论沿用中文，保留原始符号、文件名和地址。

修改代码、配置或项目文档前，先读取并遵循本机的 `~/.agents/skills/automatic-dev-delivery/SKILL.md`。检查工作树、分支和远程，先建任务分支。没有远程时在本地验证和提交，不自行创建远程仓库。

## 从哪里开始

| 任务 | 先看 |
|---|---|
| 构建或运行 Rust 应用 | [使用与开发](docs/terminal.md)、[Cargo.toml](Cargo.toml)、[应用入口](app/main.rs) |
| 调整终端、连接和传输 | [会话](app/session.rs)、[连接](app/connection.rs)、[传输](app/transfer.rs)、[输入](app/input.rs) |
| 调整窗口和配置 | [界面](app/ui/)、[标签页](app/workspace.rs)、[配置](app/settings.rs) |
| 了解项目和复现流程 | [README.md](README.md)、[复现指南](docs/reproduction.md)、[主报告](docs/analysis.md) |
| 找类、函数或调用点 | `workspace/decompiled/_index.md`、[查询工具](tools/show_fn.py)、对应的 `.c` 文件 |
| 核对标识符和地址 | `workspace/decompiled/_names.tsv`、`workspace/meta/symbols_addr.tsv`、`workspace/meta/*.meta.txt` |
| 修改处理逻辑或核对统计 | [工具目录](tools/)、[默认路径](tools/project_paths.py)、`workspace/coverage.tsv` |
| 对照上游实现 | [公开组件说明](src/README.md) 和 `src/` 下的对应模块 |

## 修改和验证

- Rust 项目根目录就是仓库根目录。用 `cargo run --locked` 启动，`./scripts/build-macos.sh` 生成本机应用。保留 `Cargo.lock`，不要提交 `target/` 或 `dist/`。`src/` 是上游快照，不要把它改成 Rust 的源码目录。
- Rust 改动运行 `cargo fmt --all -- --check`、`cargo clippy --locked --all-targets -- -D warnings` 和 `cargo test --locked --all-targets`。涉及 SSH、SFTP 或桌面交互时按[验证指南](docs/terminal.md#验证真实会话)使用临时配置和本机测试服务。不得读取、导出或提交用户的真实连接和凭据。
- 新克隆没有 `workspace/`。先用 `python3 -B -m unittest discover -s tests -v` 在临时目录验证工具。完整测试需要 Git 和 `c++filt`。文档改动检查相对链接、命令和所引数据。
- 修改生成逻辑时改 `tools/` 下的脚本。默认路径集中在 `tools/project_paths.py`，避免依赖调用者当前目录。保留 `src/`、`docs/upstream/` 和 `benchmarks/` 的上游原貌。
- 生成物和本地数据放在 `workspace/`。避免手改它们或强制加入 Git。上游 libssh 含私钥的测试样本也已排除。不要把真实会话、凭据或私钥写入报告、样例和日志。
- `workspace/engine` 指向外部工具链。不要跟随该链接做递归清理，不要用 `git clean -fdx` 删除本地工作区。保留 `workspace/ghidra_project/`，以及 `workspace/decompiled_run/` 中配套的 `_done.tsv` 和 `_parts/`。换二进制时隔离工作区，避免复用已完成地址。
- 仅在任务需要时重跑写入步骤。测试生成脚本时复制工具和依赖数据到临时目录，对比地址集合、函数头和统计。`class_index.py` 写入指定目录的 `_index.md`，`coverage.py` 始终写入脚本所在项目的 `workspace/coverage.tsv`。

## 查询和证据

已有本机伪代码时在仓库根目录执行以下只读查询，无需启动应用或 Ghidra。

```bash
python3 -B tools/show_fn.py -l 'SuperCommander::processTerminal'
python3 -B tools/show_fn.py -m 30 'SuperCommander::processTerminal'
```

- `show_fn.py` 按原始签名做子串匹配。先用 `-l` 列出候选，再用完整签名缩小范围。`-m 30` 显示首个命中的前 30 行。未命中也会正常退出，验证时要检查输出。
- 查调用点时，先在 `_names.tsv` 找到标识符，再用 ripgrep 搜索定义和调用。例如 `rg --no-ignore -n -F 'SuperCommander_processTerminal(' workspace/decompiled -g '*.c'`。限定搜索目录，避免遍历整个工作区。
- 引用函数时写出文件、原始 C++ 签名和 `entry`。例如 `SuperCommander.c` 中的 `SuperCommander::processTerminal(char const*, int)` 对应 `1002e1870`，地址表首列补齐为 `00000001002e1870`。
- 同一地址可能有多个别名。目标清单和分片类名不同时，按地址核对 `aliases` 注释和符号表。区分直接观测、上游源码对照与推断，尤其是类型、字段偏移和虚调用目标。
- 区分目标地址数、伪代码函数数和自研类覆盖率。`tools/coverage.py` 按类统计，每类计入数最多为该类清单数。
