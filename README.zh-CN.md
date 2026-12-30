<img align="right" src="assets/WindTermPlus.png" width="48" alt="">

# WindTermPlus

[English](README.md) · **简体中文** · [入门](#快速开始) · [MCP](#codex-和-claude-code) · [MIT](LICENSE)

WindTermPlus 将本地 Shell、SSH 和 SFTP 放在同一个窗口里，支持 **macOS、Windows 和 Linux**。你可以让 AI 助手起草命令，也可以把选定的终端授权给 Codex 或 Claude Code。这款桌面终端受 [WindTerm](https://github.com/kingToolbox/WindTerm) 启发，使用 Rust 独立开发。

## AI 助手

试着输入 **「统计 `access.log` 中每个路径返回 HTTP 500 的次数」**。助手会给出命令并解释它的作用。按 `Tab` 把命令插入终端，核对后再按回车执行。

![WindTermPlus 生成命令并插入 zsh，按路径统计错误次数，再次输入时从历史记录补全命令](docs/images/ai-command.zh-CN.gif)

*演示使用本机模拟服务提供的预设回复。zsh 实际读取了 296 条示例访问记录，统计出的 13 次错误中有 8 次来自 `/checkout`。*

```sh
awk '$9 == 500 {print $7}' access.log | sort | uniq -c
```

示例使用 Unix 命令行工具。执行前请确认日志的第 9 个字段是 HTTP 状态码，第 7 个字段是请求路径。在这个例子中，默认发送给模型的只有需求和基本会话信息，日志文件由本地 Shell 读取。

### 配置模型

1. 打开 **偏好设置 → AI 助手**，选择服务商，核对接口地址，按需填写 API Key。在下拉列表选择模型或手动填写模型 ID。点击 **测试连接**，再点击 **应用设置**。
2. 在空命令行按 `⌘I`（macOS）或 `Ctrl+Shift+I`（Windows 和 Linux）。配置模型后，也可以输入 `#` 唤起助手。写下需求，在需求框按回车生成建议。
3. 你可以编辑、复制或重新生成建议。按 `Tab` 只插入命令，在命令框按回车可直接执行，按 `Esc` 关闭助手。

多步任务会逐条展示命令。每执行一步，先查看终端输出，再打开助手继续下一步。默认情况下，助手标记为高风险的命令需要二次确认。风险检测可能遗漏危险操作，**执行前请逐条核对**。

**本地模型**可通过 Ollama 或 LM Studio 接入。**云端服务**支持 OpenAI、Anthropic（Claude）、DeepSeek、火山引擎（方舟）、通义千问和智谱 AI。也可以填写其他兼容 OpenAI Chat Completions 的接口地址。

### 模型会收到哪些内容

| 功能 | 工作方式 |
| --- | --- |
| 历史补全 | 在本机匹配，无需模型或 API Key。本地和 SSH 会话分别匹配各自的历史。只有本地会话会用到 Shell 历史文件。按 `Tab` 或 `→` 采纳灰字建议，按 `Esc` 取消。 |
| 生成命令 | 默认向配置的服务发送你的需求、操作系统、Shell 名称及会话类型（本地或 SSH）。 |
| 可选上下文 | 勾选 **允许使用终端上下文** 后，可附带工作目录和退出状态。有 Shell 集成时还可附带当前输入和最近 10 条命令。每次提问可单独选择附带最多 40 行终端输出。 |
| 模型实时预测 | 本地和云端预测默认都关闭，均需 Shell 集成。历史中没有匹配项时，可先尝试已启用的本机模型。若仍无建议，启用云端预测后，所选服务会收到当前命令行。 |

请求由本机直接发往所选服务。API Key 保存在 macOS 钥匙串、Windows 凭据管理器或 Linux Secret Service 中。自动脱敏可能遗漏敏感信息，附带输出前请先检查。[AI 设置与 Shell 集成](docs/terminal.md#ai-助手)

## Codex 和 Claude Code

通过 **模型上下文协议（MCP）**，外部客户端可以访问已打开的本地或 SSH 终端。MCP 默认关闭，可独立于内置 AI 助手使用，无需在 WindTermPlus 中配置模型。

1. 打开 **偏好设置 → MCP 连接器**，为当前窗口启用 MCP。同一时间只能有一个窗口共享会话。安装对应客户端的命令行工具后，点击 **连接** 更新用户级 MCP 配置，再重启客户端。
2. 让客户端调用 `list_sessions`，核对返回的 `connection_id` 与 **会话权限** 中的编号。新连接默认 **无权限**，首次返回的会话列表为空。选择 **只读** 可以共享近期输出以及可用的工作目录信息。选择 **逐次确认执行** 还允许客户端申请执行命令。
3. 选中 **逐次确认执行** 后，可以让客户端从 `access.log` 中找出最近 3 条访问 `/checkout` 的记录。核对目标终端和完整命令后，点击 **执行一次** 或 **拒绝**。按回车不会批准请求。

<p align="center">
  <img src="docs/images/mcp-access.zh-CN.png" width="400" alt="为指定的 zsh 会话选择逐次确认执行">
  <img src="docs/images/mcp-approval.zh-CN.png" width="400" alt="本机 MCP 测试客户端申请查看最近三条结账请求，可拒绝或执行一次">
</p>

只读权限也允许客户端查看授权前的近期输出。客户端可能将这些内容发送给所用的模型。连接断开后授权失效，也可以点击 **全部撤销** 立即清除所选连接的权限。[MCP 配置与工具说明](docs/terminal.md#mcp-连接器)

## 终端工作区

![WindTermPlus 左侧显示错误日志，右侧用只读 Vim 打开路由配置，底部 Shell 显示访问日志](docs/images/terminal.zh-CN.png)

- **多标签和分屏**。拖动分隔线调整布局，搜索回滚内容，折叠命令输出，或从「历史命令」跳回之前执行的位置。底部命令栏为每个窗格保留独立草稿。
- **命令纠错**。在已集成的 zsh 或 Bash 会话中，疑似拼错的命令下方会出现波浪线，例如 `ps aux | grap` 里的 `grap`。点击建议或在出现「Tab 修复」时按 `Tab`。灰字预测优先，已知命令前缀和文件名保留原生补全。可选的 AI 语义纠错会在整行替换前展示修改预览。[实时命令纠错](docs/terminal.md#实时命令纠错)
- **自定义快捷键**。在「偏好设置 → 键盘快捷键」或按 `⌘/`（Windows 和 Linux 为 `Ctrl+Shift+Alt+/`）打开管理页，可搜索、修改、取消、恢复、导入或导出[快捷键](docs/terminal.md#自定义快捷键)。
- **SSH 和 SFTP**。分组管理会话，通过系统 OpenSSH 认证，在 SFTP 会话中上传和下载文件。macOS 和 Linux 开启 SFTP 后，「文件管理器」可复用已登录的 SSH 连接浏览远程目录。右键点击「文件管理器」可管理远程文件、上传文件或下载目录。[远程文件操作与快捷键](docs/terminal.md#远程文件管理器)
- **服务器资源**。在 macOS 和 Linux 上，通过 SSH 查看受支持 Linux 主机的 CPU、内存、网络流量和进程。
- **外观和语言**。支持深浅主题。界面默认使用英文，选择 **Preferences → Appearance → Language → 简体中文 → Apply** 即可切换中文。

[启动界面](docs/images/startup.png) · [会话窗口](docs/images/session.png) · [语言设置](docs/images/language.png) · [SSH 认证](docs/images/authentication.png)

## 快速开始

安装 **Rust 1.88 或更新版本**。macOS 还需安装 Xcode Command Line Tools。在仓库根目录运行下列命令。首次构建时，Cargo 会下载依赖。

```bash
cargo run --locked --release
```

启动后可直接在底部 Shell 输入命令，也可以在右侧「Shell 会话」中双击 Shell 名称，在主区打开终端。使用终端和历史补全无需 AI 账号。

| 操作 | macOS | Windows / Linux |
| --- | --- | --- |
| 本地终端 | <kbd>⌘T</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>T</kbd> |
| 新建会话 | <kbd>⌘N</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>N</kbd> |
| 左右分屏 | <kbd>⌘D</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>D</kbd> |
| 上下分屏 | <kbd>⇧⌘D</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Alt</kbd> <kbd>D</kbd> |
| 本地编辑 | <kbd>⌘⌥L</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>L</kbd> |
| 回滚搜索 | <kbd>⌘F</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>F</kbd> |
| 偏好设置 | <kbd>⌘,</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>,</kbd> |

### 构建安装包

三个脚本都将结果写入 `dist/`。交叉编译前请先查看[构建依赖与平台差异](docs/terminal.md#windows-和-linux)。

- **macOS** · `./scripts/build-macos.sh` 为当前机器架构生成应用和 ZIP 压缩包。应用使用本地临时签名，未经 Apple 公证。用 `open dist/WindTermPlus.app` 启动。
- **Windows x86_64** · `./scripts/build-windows.sh` 生成 ZIP 便携版和当前用户安装包。使用便携版时，解压后运行 `WindTermPlus.exe`。
- **Linux x86_64** · `./scripts/build-linux.sh` 生成 `.tar.gz` 便携版和 Debian `.deb` 安装包。使用便携版时，解压后运行 `./windterm-plus`。

便携版将设置放在程序旁的 `data/` 目录。WindTermPlus 默认只在内存中保留命令历史，会话日志默认关闭。各个 Shell 仍会自行管理历史记录。保存的历史、会话日志和 SSH 启动命令可能含有明文敏感信息。

## 致敬 WindTerm 与复刻进度

向 **kingToolbox** 和 [WindTerm 原项目](https://github.com/kingToolbox/WindTerm) 的贡献者致敬。原版的终端布局、会话管理方式和公开源码为 WindTermPlus 的独立实现提供了重要参考。感谢你们分享这些成果。

WindTermPlus 仍有少部分功能未完整复刻。Telnet、裸 TCP 和串口设置页仅供预览，暂时无法连接。脚本触发器、内置编辑器、tmux 控制模式和原版会话库导入也尚未实现。可以在窗格中运行 Vim 等外部编辑器。

## 开发与验证

应用入口是 [app/main.rs](app/main.rs)，使用 eframe/egui 和 alacritty_terminal。构建应用无需安装原版 WindTerm、Qt 或 Ghidra，也无需准备本地分析数据。

[使用与开发](docs/terminal.md) · [Rust 源码](app/) · [AI](app/ai/) · [MCP](app/mcp/) · [协作约定](AGENTS.md)

<details>
<summary>验证命令与原版 WindTerm 分析</summary>

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
python3 -B -m unittest discover -s tests -v
```

Python 测试使用临时目录。完整运行需要 Git、`c++filt` 和支持 WebP 与 LittleCMS 的 Pillow。其中一项色彩测试还需使用 macOS 的显示器色彩配置文件。

[验证指南](docs/terminal.md#验证真实会话)涵盖隔离环境下的桌面、SSH、SFTP、AI 和 MCP 测试。[分析工具](tools/)和[分析报告](docs/analysis.md)独立于 Rust 应用构建。报告中的覆盖率只衡量原版二进制的分析范围，功能进度见[复刻进度](#致敬-windterm-与复刻进度)。

Git 忽略本地 `workspace/`，请单独备份。按[复现指南](docs/reproduction.md)准备数据后，可通过原始 C++ 签名查询函数。

```bash
python3 -B tools/show_fn.py -l 'SuperCommander::processTerminal'
python3 -B tools/show_fn.py -m 30 'SuperCommander::processTerminal'
```

</details>

## 开源协议

WindTermPlus 的原创代码和文档采用 [MIT 许可证](LICENSE)。[上游源码快照](src/)保留 [Apache 2.0 许可证](src/LICENSE)及各组件自己的许可。[上游文档与图片](docs/upstream/)、[基准测试](benchmarks/)、[字体](assets/fonts/)、[图标](assets/icons/)和其他第三方材料沿用各自的许可条款。
