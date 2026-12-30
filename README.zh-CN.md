<div align="center">

<img src="assets/WindTermPlus.png" width="112" alt="">

# WindTermPlus

**本地 Shell、SSH 和 SFTP 同在一个窗口，AI 助手起草命令，由你确认执行。**

受 [WindTerm](https://github.com/kingToolbox/WindTerm) 启发、使用 Rust 独立开发的桌面终端。

<p>
  <img src="https://img.shields.io/badge/Rust-1.88%2B-b7410e?style=flat-square&logo=rust&logoColor=white" alt="Rust 1.88+">
  <img src="https://img.shields.io/badge/%E5%B9%B3%E5%8F%B0-macOS%20%7C%20Windows%20%7C%20Linux-1f6feb?style=flat-square" alt="macOS, Windows, Linux">
  <img src="https://img.shields.io/badge/MCP-Codex%20%7C%20Claude%20Code-6e40c9?style=flat-square" alt="MCP: Codex, Claude Code">
  <a href="LICENSE"><img src="https://img.shields.io/badge/%E8%AE%B8%E5%8F%AF-MIT-2ea043?style=flat-square" alt="MIT"></a>
</p>

[English](README.md) · **简体中文**

[快速开始](#快速开始) · [AI 助手](#ai-助手) · [SSH 与 SFTP](#sshsftp-与服务器资源) · [MCP](#codex-和-claude-code) · [工作区](#终端工作区) · [复刻进度](#致敬-windterm-与复刻进度)

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/workspace-light.zh-CN.png">
  <img src="docs/images/workspace-dark.zh-CN.png" width="100%" alt="WindTermPlus 主界面，包含两个 SSH 窗格、远程文件列表、会话树、历史命令和底部本地 Shell">
</picture>

</div>

## 功能一览

- **[用一句话生成命令](#ai-助手)**。描述任务，核对建议后再插入或执行。拼错的命令点一下即可修正。
- **[直接操作远程主机](#sshsftp-与服务器资源)**。复用已登录的 SSH 连接，浏览和编辑文件，查看 CPU、内存和网络流量。
- **[接入 Codex 或 Claude Code](#codex-和-claude-code)**。按会话授权外部客户端使用终端，每条命令都由你批准。
- **[自由安排工作区](#终端工作区)**。支持多标签、分屏、输出折叠、历史命令定位和底部 Shell，还有深浅主题、5 款终端字体、320 个会话图标和自定义快捷键。

界面支持简体中文和英文。

## 快速开始

从 [Releases](https://github.com/Bald-M/WindTermPlus/releases/latest) 下载：macOS 用 `.dmg`（Apple Silicon 或 Intel），Windows x86_64 用安装包或 ZIP 便携版，Linux x86_64 用 `.deb` 或 `.tar.gz` 便携版。这些包没有 Apple 或 Microsoft 签名。macOS 上先打开一次应用，再到「系统设置 → 隐私与安全性」点「仍要打开」。

从源码运行时，安装 **Rust 1.88 或更新版本**。macOS 还需安装 Xcode Command Line Tools。在仓库根目录运行下列命令。首次构建时，Cargo 会下载依赖。

```bash
cargo run --locked --release
```

启动后可直接在底部 Shell 输入命令，也可以在右侧「Shell 会话」中双击 Shell 名称，在主区打开终端。按 <kbd>⌘N</kbd>（macOS）或 <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>N</kbd>（Windows 和 Linux）添加 SSH 主机。使用终端和历史补全无需 AI 账号。

<details>
<summary><b>常用快捷键</b></summary>

| 操作 | macOS | Windows / Linux |
| --- | --- | --- |
| 本地终端 | <kbd>⌘T</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>T</kbd> |
| 新建会话 | <kbd>⌘N</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>N</kbd> |
| 左右分屏 | <kbd>⌘D</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>D</kbd> |
| 上下分屏 | <kbd>⇧⌘D</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Alt</kbd> <kbd>D</kbd> |
| AI 助手 | <kbd>⌘I</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>I</kbd> |
| 本地编辑 | <kbd>⌘⌥L</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>L</kbd> |
| 回滚搜索 | <kbd>⌘F</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>F</kbd> |
| 键盘快捷键 | <kbd>⌘/</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Alt</kbd> <kbd>/</kbd> |
| 偏好设置 | <kbd>⌘,</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>,</kbd> |

</details>

<details>
<summary><b>构建应用或安装包</b></summary>

三个脚本都将结果写入 `dist/`。交叉编译前请先查看[构建依赖与平台差异](docs/terminal.md#windows-和-linux)。

| 平台 | 命令 | 产物 |
| --- | --- | --- |
| macOS，当前架构 | `./scripts/build-macos.sh` | 应用和 ZIP。用 `open dist/WindTermPlus.app` 启动。 |
| Windows x86_64 | `./scripts/build-windows.sh` | ZIP 便携版和当前用户安装包。解压 ZIP 后运行 `WindTermPlus.exe`。 |
| Linux x86_64 | `./scripts/build-linux.sh` | `.tar.gz` 便携版和 Debian `.deb`。解压后运行 `./windterm-plus`。 |

macOS 应用使用本地临时签名，未经 Apple 公证。便携版将设置放在程序旁的 `data/` 目录。

</details>

## AI 助手

试着输入 **「统计 `access.log` 中每个路径返回 HTTP 500 的次数」**。助手会给出命令并解释它的作用。按 `Tab` 把命令插入终端，核对后再按回车执行。

![WindTermPlus 生成命令并插入 zsh，按路径统计错误次数，再次输入时从历史记录补全命令](docs/images/ai-command.zh-CN.gif)

```sh
awk '$9 == 500 {print $7}' access.log | sort | uniq -c
```

示例使用 Unix 命令行工具，要求日志的第 9 个字段是 HTTP 状态码，第 7 个字段是请求路径。在这个例子中，默认发送给模型的只有需求和基本会话信息，日志文件由本地 Shell 读取。

### 先核对，再执行

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/ai-confirm.zh-CN.png" width="100%" alt="助手将 rm -rf dist 标记为高风险，要求再次按回车确认"><br>
      <b>高风险命令需要二次确认</b><br>
      默认情况下，标记为高风险的命令要再按一次回车才会执行。多步任务逐条展示。
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/correction.zh-CN.png" width="100%" alt="grap 下方显示波浪线，并建议改为 grep"><br>
      <b>输入时发现拼写错误</b><br>
      点击建议，或在出现「Tab 修复」时按 <kbd>Tab</kbd>。修正后不会自动执行。
    </td>
  </tr>
</table>

拼写检查在本机完成，适用于已集成的 zsh 和 Bash 会话。灰字预测优先，已知命令前缀和文件名保留原生补全。可选的 AI 语义纠错会在整行替换前展示修改预览。[实时命令纠错](docs/terminal.md#实时命令纠错)

> [!WARNING]
> 风险检测可能遗漏危险操作，执行前请逐条核对。

### 配置模型

<p align="center">
  <img src="docs/images/ai-settings.zh-CN.png" width="640" alt="AI 助手设置页，包含服务商、接口地址、API Key、模型和确认选项">
</p>

1. 打开 **偏好设置 → AI 助手**，选择服务商，核对接口地址，按需填写 API Key。在下拉列表选择模型或手动填写模型 ID。点击 **测试连接**，再点击 **应用设置**。
2. 在空命令行按 `⌘I`（macOS）或 `Ctrl+Shift+I`（Windows 和 Linux）。配置模型后，也可以输入 `#` 唤起助手。写下需求，在需求框按回车生成建议。
3. 你可以编辑、复制或重新生成建议。按 `Tab` 只插入命令，在命令框按回车可直接执行，按 `Esc` 关闭助手。

| 运行位置 | 支持的服务 |
| --- | --- |
| 本机 | Ollama、LM Studio |
| 云端 | OpenAI、Anthropic（Claude）、DeepSeek、火山引擎（方舟）、通义千问、智谱 AI |
| 自定义地址 | 其他兼容 OpenAI Chat Completions 的服务 |

### 模型会收到哪些内容

历史补全只在本机进行，无需模型或 API Key。按 `Tab` 或 `→` 采纳灰字建议，按 `Esc` 取消。本地和 SSH 会话分别匹配各自的历史。历史没有匹配时，用终端近期输出中的名称补全最后一个参数。

下列功能会向你配置的服务发送数据。

| 功能 | 默认状态 | 发送内容 |
| --- | --- | --- |
| 生成命令 | 提问时发送 | 你的需求、操作系统、Shell 名称和会话类型（本地或 SSH） |
| **允许使用终端上下文** | 关闭 | 生成和预测命令时，附带可用的工作目录和退出状态。有 Shell 集成时，还包括当前输入和最近 10 条命令 |
| 附带终端输出 | 每次提问单独选择 | 最多 40 行终端输出 |
| AI 语义纠错 | 关闭 | 输入停顿后，发送当前命令行、操作系统、Shell 名称和会话类型 |
| 命令实时预测 | 关闭 | 历史没有匹配时，发送当前命令行、操作系统、Shell 名称和会话类型。需要 Shell 集成，先尝试本机模型，再尝试云端 |
| 用 AI 编辑远程文件 | 提交时发送 | 你的要求、文件名、选中的行和附近代码 |
| 远程文件代码预测 | 关闭 | 输入停顿后，发送文件名和光标附近的代码 |

请求由本机直接发往所选服务。API Key 保存在 macOS 钥匙串、Windows 凭据管理器或 Linux Secret Service 中。疑似含凭据的行会在发送前隐去，但自动脱敏可能遗漏敏感信息，附带输出前请先检查。[AI 设置与 Shell 集成](docs/terminal.md#ai-助手)

## SSH、SFTP 与服务器资源

![SSH 会话左侧的服务器资源面板，显示 CPU、内存、进程、网络流量和 SSH 耗时](docs/images/resources.zh-CN.png)

- **通过系统 OpenSSH 连接**。分组保存主机，沿用现有的密钥、代理和跳板机。
- **查看服务器状态**。点击 SSH 窗格底部的 **服务器资源**，查看 CPU、内存、进程和网络流量，服务器上无需安装代理程序。可在 macOS 和 Linux 上监控受支持的 Linux 主机。
- **管理远程文件**。在 macOS 和 Linux 上启用 SFTP 后，「文件管理器」会复用已登录的连接列出远程目录。右键可上传文件、下载目录、重命名、移动或修改权限。
- **通过 SFTP 传输**。在终端右键菜单中，可为同一主机另开 SFTP 会话。

### 编辑远程文件

在 macOS 和 Linux 上，双击「文件管理器」中的文本文件即可编辑，按空格预览。编辑窗口显示行号和语法高亮。

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/edit-request.zh-CN.png" width="100%" alt="远程文件编辑窗口中选中三行 Python 代码，并输入要求：加上超时，失败时记录日志"><br>
      <b>说出要改什么</b><br>
      选中代码后按 <kbd>⌘K</kbd>，Linux 为 <kbd>Ctrl</kbd> <kbd>K</kbd>。使用 AI 设置中的模型。
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/edit-review.zh-CN.png" width="100%" alt="建议的修改显示为删除一行、新增六行，可放弃或应用"><br>
      <b>核对差异再应用</b><br>
      可应用或放弃结果。保存后才会修改服务器上的文件。
    </td>
  </tr>
</table>

[SSH 和 SFTP](docs/terminal.md#ssh-和-sftp) · [远程文件操作](docs/terminal.md#远程文件管理器) · [服务器资源](docs/terminal.md#ssh-服务器资源)

## Codex 和 Claude Code

通过 **模型上下文协议（MCP）**，外部客户端可以访问已打开的本地或 SSH 终端。MCP 默认关闭，可独立于内置 AI 助手使用，无需在 WindTermPlus 中配置模型。

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/mcp-access.zh-CN.png" width="100%" alt="为指定的 zsh 会话选择逐次确认执行"><br>
      <b>按会话授权</b><br>
      新连接默认没有任何权限。
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/mcp-approval.zh-CN.png" width="100%" alt="本机 MCP 测试客户端申请查看最近三条结账请求，可拒绝或执行一次"><br>
      <b>逐条批准命令</b><br>
      先核对目标终端和完整命令。
    </td>
  </tr>
</table>

| 权限 | 客户端可以做什么 |
| --- | --- |
| **无权限** | 不能访问。每个新连接的默认设置。 |
| **只读** | 读取近期输出，以及可用的工作目录信息。 |
| **逐次确认执行** | 还可申请执行命令，每次都等待你点击 **执行一次** 或 **拒绝**。 |

1. 打开 **偏好设置 → MCP 连接器**，为当前窗口启用 MCP。同一时间只能有一个窗口共享会话。安装对应客户端的命令行工具后，点击 **连接** 更新用户级 MCP 配置，再重启客户端。
2. 让客户端调用 `list_sessions`，首次返回的列表为空。核对返回的 `connection_id` 与 **会话权限** 中的编号，再选择权限。
3. 选中 **逐次确认执行** 后，可以让客户端从 `access.log` 中找出最近 3 条访问 `/checkout` 的记录。核对目标终端和完整命令，再点击 **执行一次**。按回车不会批准请求。

> [!IMPORTANT]
> 只读权限也允许客户端查看授权前的近期输出，客户端可能将这些内容发送给所用的模型。连接断开后授权失效，也可以点击 **全部撤销** 立即清除所选连接的权限。

[MCP 配置与工具说明](docs/terminal.md#mcp-连接器)

## 终端工作区

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/session-icons.zh-CN.png" width="100%" alt="会话设置中打开的图标选择器"><br>
      <b>一眼认出每台主机</b><br>
      320 个图标可搜索和收藏，也能导入 PNG 或 SVG。
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/command-history.zh-CN.png" width="100%" alt="命令栏中的多行草稿和历史列表"><br>
      <b>先编辑，再执行</b><br>
      在底部命令栏编写多行命令，每个窗格保留独立草稿。
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/shortcuts.zh-CN.png" width="100%" alt="偏好设置中的键盘快捷键页面"><br>
      <b>快捷键由你决定</b><br>
      在同一页搜索、修改、取消、导入或导出快捷键。
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/themes.zh-CN.png" width="100%" alt="同一个工作区，一半为深色主题，一半为浅色主题"><br>
      <b>深色浅色随你选</b><br>
      在 <b>偏好设置</b> 中切换主题和终端字体。
    </td>
  </tr>
</table>

- **多标签和分屏**。拖动分隔线调整布局，搜索回滚内容，折叠命令输出，或从「历史命令」跳回之前执行的位置。
- **语言**。界面默认使用英文，选择 **Preferences → Appearance → Language → 简体中文 → Apply** 即可切换中文。
- **历史与日志**。WindTermPlus 默认只在内存中保留命令历史，会话日志默认关闭。各个 Shell 仍会自行管理历史记录。保存的历史、会话日志和 SSH 启动命令可能含有明文敏感信息。

*截图使用临时配置、示例数据、一次性 Linux 容器和预设的 AI 回复。AI 动图中，zsh 实际读取了 296 条示例访问记录。*

## 致敬 WindTerm 与复刻进度

向 **kingToolbox** 和 [WindTerm 原项目](https://github.com/kingToolbox/WindTerm) 的贡献者致敬。原版的终端布局、会话管理方式和公开源码为 WindTermPlus 的独立实现提供了重要参考。感谢你们分享这些成果。

| 状态 | 功能 |
| --- | --- |
| 可用 | 本地 Shell、SSH、SFTP、多标签和分屏、AI 助手、MCP |
| 可用于 macOS 和 Linux | 远程文件管理与编辑、服务器资源 |
| 仅可预览设置页 | Telnet、裸 TCP、串口 |
| 尚未实现 | 脚本触发器、用内置编辑器编辑本地文件、tmux 控制模式、原版会话库导入 |

可以在窗格中运行 Vim 等外部编辑器。近期变化见[更新日志（英文）](CHANGELOG.md)。

## 开发与验证

应用入口是 [app/main.rs](app/main.rs)，使用 eframe/egui 和 alacritty_terminal。构建应用无需安装原版 WindTerm、Qt 或 Ghidra，也无需准备本地分析数据。

| 路径 | 内容 |
| --- | --- |
| [app/](app/) | Rust 源码，包含 [AI](app/ai/)、[MCP](app/mcp/) 和 [UI](app/ui/) |
| [docs/terminal.md](docs/terminal.md) | 使用与开发指南 |
| [tools/](tools/) 和 [docs/analysis.md](docs/analysis.md) | 原版 WindTerm 的分析工具与报告，独立于 Rust 应用构建 |
| [src/](src/) | 上游公开源码快照 |
| [AGENTS.md](AGENTS.md) | 协作约定 |

<details>
<summary><b>验证命令与原版 WindTerm 分析</b></summary>

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
python3 -B -m unittest discover -s tests -v
```

Python 测试使用临时目录。完整运行需要 Git、`c++filt` 和支持 WebP 与 LittleCMS 的 Pillow。其中一项色彩测试还需使用 macOS 的显示器色彩配置文件。

[验证指南](docs/terminal.md#验证真实会话)涵盖隔离环境下的桌面、SSH、SFTP、AI 和 MCP 测试。分析报告中的覆盖率只衡量原版二进制的分析范围，功能进度见[复刻进度](#致敬-windterm-与复刻进度)。

Git 忽略本地 `workspace/`，请单独备份。按[复现指南](docs/reproduction.md)准备数据后，可通过原始 C++ 签名查询函数。

```bash
python3 -B tools/show_fn.py -l 'SuperCommander::processTerminal'
python3 -B tools/show_fn.py -m 30 'SuperCommander::processTerminal'
```

</details>

## 开源协议

WindTermPlus 的原创代码和文档采用 [MIT 许可证](LICENSE)。[上游源码快照](src/)保留 [Apache 2.0 许可证](src/LICENSE)及各组件自己的许可。[上游文档与图片](docs/upstream/)、[基准测试](benchmarks/)、[字体](assets/fonts/)、[图标](assets/icons/)和其他第三方材料沿用各自的许可条款。
