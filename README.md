<div align="center">

<img src="assets/WindTermPlus.png" width="112" alt="">

# WindTermPlus

**Local shells, SSH, and SFTP in one window, with an AI assistant that waits for your approval.**

An independent desktop terminal written in Rust, inspired by [WindTerm](https://github.com/kingToolbox/WindTerm).

<p>
  <img src="https://img.shields.io/badge/Rust-1.88%2B-b7410e?style=flat-square&logo=rust&logoColor=white" alt="Rust 1.88+">
  <img src="https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-1f6feb?style=flat-square" alt="macOS, Windows, Linux">
  <img src="https://img.shields.io/badge/MCP-Codex%20%7C%20Claude%20Code-6e40c9?style=flat-square" alt="MCP: Codex, Claude Code">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-2ea043?style=flat-square" alt="MIT"></a>
</p>

**English** · [简体中文](README.zh-CN.md)

[Quick start](#quick-start) · [AI assistant](#ai-assistant) · [SSH and SFTP](#ssh-sftp-and-server-resources) · [MCP](#codex-and-claude-code) · [Workspace](#terminal-workspace) · [Status](#windterm-and-project-status)

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/images/workspace-light.png">
  <img src="docs/images/workspace-dark.png" width="100%" alt="WindTermPlus with two SSH panes, the remote file list, saved sessions, command outline, and a local shell at the bottom">
</picture>

</div>

## Highlights

- **[Ask for a command](#ai-assistant).** Describe the task, check the suggestion, then insert or run it. Mistyped commands get a one-click fix.
- **[Work on remote hosts](#ssh-sftp-and-server-resources).** Browse and edit files, and watch CPU, memory, and network traffic over the SSH connection you already have.
- **[Bring Codex or Claude Code](#codex-and-claude-code).** Share a terminal with an external client, one session at a time. Every command waits for your approval.
- **[Arrange your workspace](#terminal-workspace).** Use tabs, split panes, foldable output, a command outline, and a bottom shell. Choose light or dark, five terminal fonts, 320 session icons, and your own shortcuts.

The interface is available in English and Simplified Chinese.

## Quick start

Download a package from [Releases](https://github.com/Bald-M/WindTermPlus/releases/latest): a `.dmg` for macOS (Apple Silicon or Intel), an installer or portable ZIP for Windows x86_64, or a `.deb` or portable `.tar.gz` for Linux x86_64. The packages are not signed by Apple or Microsoft. On macOS, open the app once, then choose **System Settings → Privacy & Security → Open Anyway**.

To run from source, install **Rust 1.88 or newer**. On macOS, also install the Xcode Command Line Tools. Run this command from the repository root. Cargo downloads dependencies on the first build.

```bash
cargo run --locked --release
```

Type in the bottom shell, or double-click a shell under **Shell sessions** to open it in the main area. Press <kbd>⌘N</kbd> on macOS or <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>N</kbd> on Windows and Linux to add an SSH host. The terminal and history suggestions work without an AI account.

<details>
<summary><b>Keyboard shortcuts</b></summary>

| Action | macOS | Windows / Linux |
| --- | --- | --- |
| New local tab | <kbd>⌘T</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>T</kbd> |
| New session | <kbd>⌘N</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>N</kbd> |
| Side by side | <kbd>⌘D</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>D</kbd> |
| Stack panes | <kbd>⇧⌘D</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Alt</kbd> <kbd>D</kbd> |
| AI assistant | <kbd>⌘I</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>I</kbd> |
| Edit locally | <kbd>⌘⌥L</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>L</kbd> |
| Find text | <kbd>⌘F</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>F</kbd> |
| Shortcuts | <kbd>⌘/</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Alt</kbd> <kbd>/</kbd> |
| Settings | <kbd>⌘,</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>,</kbd> |

</details>

<details>
<summary><b>Build an app or installer</b></summary>

All three scripts write to `dist/`. Check the [build prerequisites (中文)](docs/terminal.md#windows-和-linux) before cross-compiling.

| Platform | Command | Output |
| --- | --- | --- |
| macOS, current architecture | `./scripts/build-macos.sh` | App and ZIP. Launch with `open dist/WindTermPlus.app`. |
| Windows x86_64 | `./scripts/build-windows.sh` | Portable ZIP and per-user installer. Extract the ZIP and run `WindTermPlus.exe`. |
| Linux x86_64 | `./scripts/build-linux.sh` | Portable `.tar.gz` and Debian `.deb`. Extract the archive and run `./windterm-plus`. |

The macOS app is ad-hoc signed and unnotarized. Portable builds store settings in `data/` next to the executable.

</details>

## AI assistant

Ask **“Count HTTP 500 responses by path in `access.log`.”** The assistant suggests a command and explains how it works. Press `Tab` to insert it at the prompt. Check it, then press `Enter` to run it.

![WindTermPlus generates a command, inserts it into zsh, counts errors by path, and suggests the command again from history](docs/images/ai-command.gif)

```sh
awk '$9 == 500 {print $7}' access.log | sort | uniq -c
```

This example uses Unix tools and expects the HTTP status in field 9 and the request path in field 7. With the default settings, the model receives your question and basic session details. The local shell reads the log file.

### Check before you run

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/ai-confirm.png" width="100%" alt="The assistant marks rm -rf dist as risky and asks for a second Enter"><br>
      <b>Risky commands ask twice</b><br>
      Flagged commands need a second <kbd>Enter</kbd> by default. Multi-step tasks show one command at a time.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/correction.png" width="100%" alt="A wavy underline below grap with a suggestion to use grep"><br>
      <b>Typos are caught at the prompt</b><br>
      Click the suggestion, or press <kbd>Tab</kbd> when <b>Tab to fix</b> appears. Nothing runs automatically.
    </td>
  </tr>
</table>

Spelling checks run locally in integrated zsh and Bash sessions. Grey predictions keep priority, and known command prefixes and filenames keep their normal completion. Optional AI review shows both versions before you replace a line. [Command correction (中文)](docs/terminal.md#实时命令纠错)

> [!WARNING]
> Risk detection can miss dangerous operations. Review every command before you run it.

### Set up a model

<p align="center">
  <img src="docs/images/ai-settings.png" width="640" alt="AI Assistant settings with provider, base URL, API key, model, and confirmation options">
</p>

1. Open **Preferences → AI Assistant**. Choose a provider, check the base URL, and enter an API key if needed. Select a model or type its ID. Click **Test Connection**, then **Apply**.
2. At an empty prompt, press `⌘I` on macOS or `Ctrl+Shift+I` on Windows and Linux. With a model configured, you can also type `#`. Press `Enter` in the request field to generate a suggestion.
3. Edit, copy, or regenerate the suggestion. `Tab` inserts it without running it. `Enter` in the command field runs it directly. `Esc` closes the assistant.

| Where it runs | Supported services |
| --- | --- |
| On your computer | Ollama, LM Studio |
| Hosted | OpenAI, Anthropic (Claude), DeepSeek, Volcengine Ark, Qwen, Zhipu AI |
| Custom endpoint | Any service compatible with OpenAI Chat Completions |

### What the model receives

History suggestions stay on your computer and need no model or API key. Accept the grey text with `Tab` or `→`, or dismiss it with `Esc`. Local shells and SSH targets keep separate histories. When history has no match, the last argument completes from names in recent terminal output.

The features below send data to the service you configured.

| Feature | Default | What is sent |
| --- | --- | --- |
| Command generation | When you ask | Your request, OS, shell name, and session type (local or SSH) |
| **Share terminal context** | Off | Adds to command generation and prediction the working directory and exit status when available. With shell integration, also the current input and up to 10 recent commands |
| Attached output | Chosen per request | Up to 40 lines of terminal output |
| AI command review | Off | The current command line, OS, shell name, and session type, after a pause in typing |
| Live command prediction | Off | The current command line, OS, shell name, and session type, if history has no match. Requires shell integration. The local model is tried before the cloud |
| AI edit in a remote file | When you ask | Your request, the file name, the selected lines, and nearby code |
| Code suggestions in a remote file | Off | The file name and the code around the cursor, after a pause in typing |

Requests go directly to your chosen endpoint. WindTermPlus stores API keys in macOS Keychain, Windows Credential Manager, or Linux Secret Service. Lines that look like credentials are hidden before sending, but redaction can miss sensitive text. Review output before attaching it. [AI settings and shell integration (中文)](docs/terminal.md#ai-助手)

## SSH, SFTP, and server resources

![An SSH session with the Resources panel showing CPU, memory, processes, network traffic, and SSH time](docs/images/resources.png)

- **Connect with system OpenSSH.** Save hosts in groups and use your existing keys, agent, and jump hosts.
- **Watch the server.** Click **Resources** below an SSH pane to see CPU, memory, processes, and network traffic. It needs no agent on the server. Available on macOS and Linux for supported Linux hosts.
- **Manage remote files.** With SFTP enabled on macOS and Linux, **Filer** lists remote directories over the connection you already authenticated. Right-click to upload a file, download a directory, rename, move, or change permissions.
- **Transfer files in SFTP.** Open a separate SFTP session to the same host from the terminal’s right-click menu.

### Edit remote files

On macOS and Linux, double-click a text file in **Filer** to edit it, or press the space bar to preview it. The editor adds line numbers and syntax colors.

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/edit-request.png" width="100%" alt="The remote file editor with three selected lines of Python and the request Add a timeout and log failures"><br>
      <b>Describe the change</b><br>
      Select lines and press <kbd>⌘K</kbd>, or <kbd>Ctrl</kbd> <kbd>K</kbd> on Linux. This uses the model from your AI settings.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/edit-review.png" width="100%" alt="The suggested change shown as one removed line and six added lines, with Discard and Apply buttons"><br>
      <b>Review the difference</b><br>
      Apply or discard the result. The file on the server changes only when you save.
    </td>
  </tr>
</table>

[SSH and SFTP (中文)](docs/terminal.md#ssh-和-sftp) · [Remote file actions (中文)](docs/terminal.md#远程文件管理器) · [Server resources (中文)](docs/terminal.md#ssh-服务器资源)

## Codex and Claude Code

The **Model Context Protocol (MCP)** connector lets an external client inspect an open local or SSH terminal. MCP is off by default. It works without a model configured in WindTermPlus.

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/mcp-access.png" width="100%" alt="Confirm each run selected for one zsh session"><br>
      <b>Choose access per session</b><br>
      New connections start with no access.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/mcp-approval.png" width="100%" alt="A local MCP test client requests the last three checkout entries, with Deny and Run Once buttons"><br>
      <b>Approve each command</b><br>
      Check the target and the full command first.
    </td>
  </tr>
</table>

| Access | What the client can do |
| --- | --- |
| **No access** | Nothing. This is the default for every new connection. |
| **Read only** | Read recent output, and the working directory when available. |
| **Confirm each run** | Also request commands. Each one waits for you to click **Run Once** or **Deny**. |

1. In **Preferences → MCP Connectors**, enable MCP for this window. Only one window at a time can share sessions. With the client’s CLI installed, click **Connect** to update its user-level MCP configuration. Restart the client.
2. Ask the client to call `list_sessions`. The first list is empty. Match the returned `connection_id` with the number under **Session Access**, then choose an access level.
3. With **Confirm each run** selected, ask the client to find the last three requests to `/checkout` in `access.log`. Check the target terminal and full command before you click **Run Once**. Pressing `Enter` cannot approve a request.

> [!IMPORTANT]
> Even read-only access can expose output from before you granted access, and the client may send it to its model. Permissions expire on disconnect. **Revoke All** removes the selected connection’s permissions immediately.

[MCP setup and tools (中文)](docs/terminal.md#mcp-连接器)

## Terminal workspace

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/session-icons.png" width="100%" alt="Session settings with the icon picker open"><br>
      <b>Recognize every host</b><br>
      Pick from 320 icons, search by name, save favorites, or import a PNG or SVG.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/command-history.png" width="100%" alt="Command bar with a multi-line draft and the history list"><br>
      <b>Edit first, then run</b><br>
      Write multi-line commands in the bottom bar. Each pane keeps its own draft.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/shortcuts.png" width="100%" alt="Keyboard Shortcuts page in Preferences"><br>
      <b>Choose your own shortcuts</b><br>
      Search, reassign, disable, import, or export them from one page.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/themes.png" width="100%" alt="The same workspace, half in the dark theme and half in the light theme"><br>
      <b>Work in light or dark</b><br>
      Switch themes and terminal fonts under <b>Preferences</b>.
    </td>
  </tr>
</table>

- **Tabs and split panes.** Drag dividers, search scrollback, fold command output, and jump to earlier commands from **Outline**.
- **Language.** English is the default. To use Chinese, choose **Preferences → Appearance → Language → 简体中文 → Apply**.
- **History and logs.** WindTermPlus keeps its command history in memory by default and leaves session logging off. Your shell manages its own history separately. Saved history, session logs, and SSH startup commands can contain sensitive plain text.

*Screenshots use temporary settings, sample data, a disposable Linux container, and scripted AI replies. In the AI animation, zsh reads 296 sample log entries.*

## WindTerm and project status

Thank you to **kingToolbox** and the contributors to [WindTerm](https://github.com/kingToolbox/WindTerm). The original terminal layout, session management, and public source code guided this independent implementation.

| Status | Features |
| --- | --- |
| Available | Local shells, SSH, SFTP, tabs and split panes, AI assistant, MCP |
| Available on macOS and Linux | Remote file management and editing, server resources |
| Settings preview only | Telnet, raw TCP, serial |
| Not implemented yet | Script triggers, built-in editing of local files, tmux control mode, importing the original session library |

You can run external editors such as Vim in a pane. See the [changelog](CHANGELOG.md) for recent changes.

## Development

The app starts in [app/main.rs](app/main.rs). It uses eframe/egui and alacritty_terminal. Building the app requires no original WindTerm installation, Qt, Ghidra, or local analysis data.

| Path | Contents |
| --- | --- |
| [app/](app/) | Rust source, including [AI](app/ai/), [MCP](app/mcp/), and [UI](app/ui/) |
| [docs/terminal.md](docs/terminal.md) | Usage and development guide (中文) |
| [tools/](tools/) and [docs/analysis.md](docs/analysis.md) | Analysis tools and report for the original WindTerm, separate from the Rust build |
| [src/](src/) | Snapshot of the public upstream source |
| [AGENTS.md](AGENTS.md) | Working agreement |

<details>
<summary><b>Verification and original WindTerm analysis</b></summary>

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
python3 -B -m unittest discover -s tests -v
```

The Python tests use temporary directories. The full suite uses Git, `c++filt`, and Pillow with WebP and LittleCMS support. One color test also uses macOS display profiles.

The [verification guide](docs/terminal.md#验证真实会话) covers isolated desktop, SSH, SFTP, AI, and MCP tests. The analysis report measures how much of the original binary was analyzed. See [project status](#windterm-and-project-status) for feature gaps.

The local `workspace/` is ignored by Git. Back it up separately. After following the [reproduction guide](docs/reproduction.md), you can look up functions by their original C++ signatures.

```bash
python3 -B tools/show_fn.py -l 'SuperCommander::processTerminal'
python3 -B tools/show_fn.py -m 30 'SuperCommander::processTerminal'
```

</details>

## License

The [MIT License](LICENSE) covers original WindTermPlus code and documentation. The [upstream source snapshot](src/) retains its [Apache 2.0 license](src/LICENSE) and component-specific licenses. [Upstream documentation and images](docs/upstream/), [benchmarks](benchmarks/), [fonts](assets/fonts/), [icons](assets/icons/), and other third-party materials retain their respective terms.
