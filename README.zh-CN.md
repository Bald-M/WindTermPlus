# WindTermPlus

[English](README.md) · 简体中文

WindTermPlus 是用 Rust 独立实现的桌面终端。支持 macOS、Windows 和 Linux，提供本地 Shell、SSH、SFTP、多标签、可拖动分屏、回滚搜索、中文输入和深浅主题。主程序使用 eframe / egui 绘制界面，由 alacritty_terminal 处理伪终端和 VT 序列。

[使用与开发](docs/terminal.md) · [Rust 源码](app/) · [原版分析报告](docs/analysis.md) · [协作约定](AGENTS.md)

![WindTermPlus 实际窗口中的本地 Shell 和只读 Vim 分屏，右侧为示例连接和历史命令](docs/images/terminal.png)

[默认启动界面](docs/images/startup.png) · [会话窗口](docs/images/session.png) · [语言选择](docs/images/language.png) · [SSH 认证设置](docs/images/authentication.png)

## 运行 Rust 版

准备 Rust 1.88 或更新版本和 Xcode Command Line Tools。在仓库根目录运行以下命令。首次构建需要下载 Cargo 依赖。

```bash
cargo run --locked --release
```

生成可双击的 macOS 应用和压缩包。

```bash
./scripts/build-macos.sh
open dist/WindTermPlus.app
```

脚本生成当前机器架构的 `dist/WindTermPlus.app` 和 `dist/WindTermPlus.zip`。使用本地临时签名，未进行 Apple 公证。构建不依赖原版 WindTerm、Qt、Ghidra 或 `workspace/` 中的文件。

- 启动后可以直接在底部 Shell 输入命令。按 `⌘T` 在主区打开本地终端，或在右侧展开 `Shell sessions` 并双击 Shell 名称。
- 按 `⌘N` 新建会话，`⌘D` 左右分屏，`⇧⌘D` 上下分屏。拖动分隔线调整窗格大小。
- 按 `⌘⌥L` 在底部输入框本地编辑命令，按回车执行。**History**（历史）可搜索并回填命令，**Options**（选项）可让终端粘贴先进入输入框。[使用说明](docs/terminal.md#在本地编辑命令)
- 在已集成的 zsh 或 Bash 会话中，疑似拼错的命令下方会出现波浪线，例如 `ps aux | grap` 里的 `grap`。点击建议或在出现「Tab 修复」时按 Tab。灰字预测优先，已知命令前缀和文件名保留原生补全。可选的 AI 语义纠错会在整行替换前展示修改预览。[实时命令纠错](docs/terminal.md#实时命令纠错)
- 输入时，历史中匹配的命令以灰字显示在光标后，按 Tab 或 → 采纳。按 `⌘I`，或在配置模型后于空命令行输入 `#`，即可用自然语言描述任务。生成的命令只是建议，按 Tab 插入，按回车执行。在「偏好设置 → AI 助手」配置服务和 API Key。[使用说明](docs/terminal.md#ai-助手)
- 按 `⌘F` 搜索历史，`⌘,` 打开偏好设置，`⌘/` 查看快捷键。
- 界面默认使用英文。按 `⌘,`，选择 **Appearance → Language → 简体中文 → Apply**，当前窗口和 macOS 应用菜单会立即切换。选择「外观 → 语言 → English → 应用设置」可切回英文。
- 在会话树右键选择 **Property**，打开 **SSH → Authentication** 设置认证方式和身份文件路径。**Session → Preferences → Default Session Settings...** 修改新会话使用的默认值。
- 连接使用系统 OpenSSH。应用保存偏好设置和明确选择保存的连接参数。命令历史默认只留在内存，可选本机明文保存。密码和密钥口令由系统客户端在终端中询问。
- 会话日志默认关闭。可在 **终端 → 日志** 选择记录可打印输出或原始输出。日志和已保存的 SSH 启动命令均为明文，可能包含敏感信息。[会话设置](docs/terminal.md#高级设置)
- API Key 保存在 macOS 钥匙串。请求直接发往所配置的服务，默认只含输入的文字、操作系统和 Shell 名称，以及会话是本地还是 SSH。

当前实现覆盖常用终端工作流。原版 WindTerm 的 Telnet、裸 TCP、串口、脚本触发器、内置编辑器、图形化远程文件树、tmux 控制模式和原版会话库迁移尚未实现。可以在终端中运行 Vim 等外部程序。

### Windows 和 Linux

两个平台各有便携版和安装包，均为 x86_64。

| 文件 | 说明 |
|---|---|
| `WindTermPlus_<版本>_Windows_Portable_x86_64.zip` | 解压后运行 `WindTermPlus.exe` |
| `WindTermPlus_<版本>_Windows_Setup_x86_64.exe` | 为当前用户安装，不需要管理员权限 |
| `WindTermPlus_<版本>_Linux_Portable_x86_64.tar.gz` | 解压后运行 `./windterm-plus`，需要 glibc 2.31 以上 |
| `WindTermPlus_<版本>_Linux_Setup_x86_64.deb` | 适用于 Debian 11、Ubuntu 20.04 及更新版本 |

便携版把设置保存在程序旁的 `data/` 目录。两个平台用 `Ctrl+Shift` 代替 `⌘`，用 `Ctrl+Shift+Alt` 代替 `⇧⌘`。

```bash
./scripts/build-windows.sh
./scripts/build-linux.sh
```

两个脚本都可以在 macOS 上运行，结果写入 `dist/`。所需工具和平台差异见[使用与开发](docs/terminal.md#windows-和-linux)。

## 验证

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
python3 -B -m unittest discover -s tests -v
```

[验证指南](docs/terminal.md#验证真实会话)还包含本机 SSH 登录、SSH 上的 AI 功能、SFTP 往返、主机密钥变化以及桌面截图测试。

## 独立的原版分析工具

仓库还保留了对 macOS 版 WindTerm 的符号表、Ghidra 伪代码和公开源码的交叉分析。分析工具的 Python 测试使用临时目录，完整运行需要 Python 3.8 以上、Git 和 `c++filt`。

已有本机分析数据时，可以直接查询函数。新克隆的仓库不包含 `workspace/`，请先按[复现指南](docs/reproduction.md)准备数据。

```bash
python3 -B tools/show_fn.py -l 'SuperCommander::processTerminal'
python3 -B tools/show_fn.py -m 30 'SuperCommander::processTerminal'
```

## 目录

| 路径 | 用途 |
|---|---|
| [app/](app/) | Rust 桌面应用、会话管理、终端显示和单元测试 |
| [Cargo.toml](Cargo.toml)、[Cargo.lock](Cargo.lock) | 构建入口与依赖版本 |
| [assets/](assets/)、[scripts/](scripts/) | 图标、应用元数据、Shell 集成脚本和各平台打包脚本 |
| [examples/](examples/) | 使用隔离 Shell 的桌面验证程序 |
| [tools/](tools/)、[tools/ghidra/](tools/ghidra/) | Python 数据处理和查询工具、Ghidra 脚本 |
| [tests/](tests/) | 验证目录布局、工具读写和 Git 忽略规则 |
| [docs/](docs/) | 分析报告、复现步骤和[上游说明与配图](docs/upstream/) |
| [src/](src/) | 上游公开的 Pty、Protocols、Utility、Widgets、Onigmo 和 libssh 代码快照 |
| [benchmarks/](benchmarks/) | 上游基准测试脚本，运行时会在当前目录生成测试数据 |
| [.github/](.github/) | Pull Request 模板 |
| `workspace/` | 仅本地保存的符号、资源、伪代码、Ghidra 工程、工具链链接和日志 |

## 原版 WindTerm 分析快照

目标应用的 `Info.plist` 标注 2.6.0，二进制自报 2.7.0。此次分析记录了 **27,417 个函数（27,423 个已定义函数地址的 100.0%）**，分布在 **748 个伪代码文件**（`workspace/decompiled/`）中；自研类清单覆盖率为 **96.1%**（10,163 / 10,574）。

三个口径要分开看：

| 口径 | 数值 | 含义 |
|---|---|---|
| 函数地址覆盖 | 27,417 / 27,423 = 100.0% | 二进制里每个已定义函数都有伪代码（6 个第三方函数 pcode 失败） |
| 自研类清单覆盖 | 10,163 / 10,574 = 96.1% | 类清单口径，余下是符号表碎片与折叠桩 |
| 原版伪代码的语法检查 | 2 / 748 | `clang -fsyntax-only` 只通过 2 / 748 个文件 |

这些统计仅描述原版二进制的分析结果。上游 `src/` 仅包含部分组件，无法单独编译出原版应用。Rust 版的构建入口在 [app/main.rs](app/main.rs)，不编译原版的伪代码或 C++ 快照。

目标清单和完成记录的地址集合一致。有 57 个地址在两张表中的类名不同，均有同址别名。核对时以函数头的 `entry` 地址为准。详细数据、架构和局限见[分析报告](docs/analysis.md)。

## 维护与来源

- 改动工具或文档前阅读 [AGENTS.md](AGENTS.md)。[CLAUDE.md](CLAUDE.md) 引用同一份约定。
- 修改本文件时同步更新英文版 [README.md](README.md)。
- `workspace/` 由 Git 忽略，需单独备份。不要在此工程中使用会删除忽略文件的清理命令。
- 上游材料来自 [kingToolbox/WindTerm](https://github.com/kingToolbox/WindTerm)。参见 [src/LICENSE](src/LICENSE) 和各组件的许可文件。含测试私钥的 libssh 样本仅保留在本机，详见 [.gitignore](.gitignore)。
