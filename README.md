<img align="right" src="assets/WindTermPlus.png" width="48" alt="">

# WindTermPlus

**English** · [简体中文](README.zh-CN.md) · [Start](#quick-start) · [MCP](#codex-and-claude-code) · [MIT](LICENSE)

WindTermPlus brings local shells, SSH, and SFTP into one window on **macOS, Windows, and Linux**. Ask the AI assistant to draft a command or share selected terminals with Codex and Claude Code. Inspired by [WindTerm](https://github.com/kingToolbox/WindTerm), the app is built independently in Rust.

## AI assistant

Ask **“Count HTTP 500 responses by path in `access.log`.”** The assistant suggests a command and explains how it works. Press `Tab` to insert it at the prompt. Check it, then press `Enter` to run it.

![WindTermPlus generates a command, inserts it into zsh, counts errors by path, and suggests the command again from history](docs/images/ai-command.gif)

*The demo uses a scripted reply from a local test service. The command runs in zsh against 296 sample log entries. Eight of the 13 errors came from `/checkout`.*

```sh
awk '$9 == 500 {print $7}' access.log | sort | uniq -c
```

This example uses Unix tools. Check that your log puts the HTTP status in field 9 and the request path in field 7. With the default settings, the model receives your question and basic session details. The local shell reads the log file.

### Set up a model

1. Open **Preferences → AI Assistant**. Choose a provider, check the base URL, and enter an API key if needed. Select a model or type its ID. Click **Test Connection**, then **Apply**.
2. At an empty prompt, press `⌘I` on macOS or `Ctrl+Shift+I` on Windows and Linux. With a model configured, you can also type `#`. Press `Enter` in the request field to generate a suggestion.
3. Edit, copy, or regenerate the suggestion. `Tab` inserts it without running it. `Enter` in the command field runs it directly. `Esc` closes the assistant.

For multi-step tasks, the assistant shows one command at a time. Check the output before reopening the assistant for the next step. By default, flagged commands require a second confirmation. Risk detection can miss dangerous operations, so **review every command**.

Run a **local model** with Ollama or LM Studio, or choose a **hosted service** such as OpenAI, Anthropic (Claude), DeepSeek, Volcengine Ark, Qwen, or Zhipu AI. Custom endpoints compatible with OpenAI Chat Completions are also supported.

### What the model receives

| Feature | Behavior |
| --- | --- |
| History suggestions | Matching runs locally without a model or API key. Local shells and SSH targets have separate histories. Only local sessions use the shell’s history file. Accept the grey text with `Tab` or `→`, or dismiss it with `Esc`. |
| Command generation | By default, the configured service receives your request, OS, shell name, and session type (local or SSH). |
| Optional context | **Share terminal context** adds the working directory and exit status when available. With shell integration, it can also include the current input and up to 10 recent commands. Attach up to 40 lines of output separately for each request. |
| Live model suggestions | Local and cloud predictions are off by default and require shell integration. WindTermPlus checks history first, then the local model if enabled. If neither returns a match and cloud prediction is on, it sends the current command line to the configured service. |

Requests go directly to your chosen endpoint. WindTermPlus stores API keys in macOS Keychain, Windows Credential Manager, or Linux Secret Service. Redaction can miss sensitive text. Review output before attaching it. [AI settings and shell integration (中文)](docs/terminal.md#ai-助手)

## Codex and Claude Code

The **Model Context Protocol (MCP)** connector lets an external client inspect an open local or SSH terminal. MCP is off by default. It works without a model configured in WindTermPlus.

1. In **Preferences → MCP Connectors**, enable MCP for this window. Only one window at a time can share sessions. With the client’s CLI installed, click **Connect** to update its user-level MCP configuration. Restart the client.
2. Ask the client to call `list_sessions`. Match the returned `connection_id` with the number under **Session Access**. New connections have **No access**, so the first list is empty. Choose **Read only** to share recent output and the working directory when available. **Confirm each run** also lets the client request commands.
3. With **Confirm each run** selected, ask the client to find the last three requests to `/checkout` in `access.log`. Check the target terminal and full command, then click **Run Once** or **Deny**. Pressing `Enter` cannot approve a request.

<p align="center">
  <img src="docs/images/mcp-access.png" width="400" alt="Confirm each run selected for one zsh session">
  <img src="docs/images/mcp-approval.png" width="400" alt="A local MCP test client requests the last three checkout entries, with Deny and Run Once buttons">
</p>

Even read-only access can expose output from before you granted access. The client may send it to its model. Permissions expire on disconnect. Choose **Revoke All** to remove the selected connection’s permissions immediately. [MCP setup and tools (中文)](docs/terminal.md#mcp-连接器)

## Terminal workspace

![WindTermPlus showing error logs beside a routing file open in read-only Vim, with the access log in the bottom shell](docs/images/terminal.png)

- **Tabs and split panes.** Drag dividers, search scrollback, fold command output, and jump to earlier commands from **Outline**. The bottom command bar keeps a separate draft for each pane.
- **Command correction.** In an integrated zsh or Bash session, a wavy underline marks a possible typo such as `grap` in `ps aux | grap`. Click the suggestion or press `Tab` when **Tab to fix** appears. Grey predictions keep priority, and known command prefixes and filenames keep their normal completion. Optional AI review shows both versions before you replace a line. [Command correction (中文)](docs/terminal.md#实时命令纠错)
- **Keyboard shortcuts.** Choose **Preferences → Keyboard Shortcuts** or press `⌘/` on macOS (`Ctrl+Shift+Alt+/` on Windows and Linux) to search, reassign, disable, reset, import, or export [shortcuts (中文)](docs/terminal.md#自定义快捷键).
- **SSH and SFTP.** Organize saved sessions, authenticate through system OpenSSH, and upload or download files in SFTP. On macOS and Linux, **Filer** can reuse an authenticated SSH connection to browse remote directories when SFTP is enabled. Right-click in **Filer** to manage remote files, upload a file, or download a directory over that connection. [Remote file actions and shortcuts (中文)](docs/terminal.md#远程文件管理器)
- **Server resources.** On macOS and Linux, inspect CPU, memory, network traffic, and processes on supported Linux hosts over SSH.
- **Appearance.** Switch between light and dark themes. The default language is English. Choose **Preferences → Appearance → Language → 简体中文 → Apply** to switch to Chinese.

[Startup](docs/images/startup.png) · [Session window](docs/images/session.png) · [Language settings](docs/images/language.png) · [SSH authentication](docs/images/authentication.png)

## Quick start

Install **Rust 1.88 or newer**. On macOS, also install the Xcode Command Line Tools. Run this command from the repository root. Cargo downloads dependencies on the first build.

```bash
cargo run --locked --release
```

Type in the bottom shell or double-click a shell under **Shell sessions** to open it in the main area. The terminal and history suggestions work without an AI account.

| Action | macOS | Windows / Linux |
| --- | --- | --- |
| New local tab | <kbd>⌘T</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>T</kbd> |
| New session | <kbd>⌘N</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>N</kbd> |
| Side by side | <kbd>⌘D</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>D</kbd> |
| Stack panes | <kbd>⇧⌘D</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Alt</kbd> <kbd>D</kbd> |
| Edit locally | <kbd>⌘⌥L</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>L</kbd> |
| Find text | <kbd>⌘F</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>F</kbd> |
| Settings | <kbd>⌘,</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>,</kbd> |

### Build packages

All three scripts write to `dist/`. Check the [build prerequisites (中文)](docs/terminal.md#windows-和-linux) before cross-compiling.

- **macOS** · `./scripts/build-macos.sh` builds an app and ZIP for the current architecture. The app is ad-hoc signed and unnotarized. Launch it with `open dist/WindTermPlus.app`.
- **Windows x86_64** · `./scripts/build-windows.sh` produces a portable ZIP and a per-user installer. To use the portable build, extract the ZIP and run `WindTermPlus.exe`.
- **Linux x86_64** · `./scripts/build-linux.sh` produces a portable `.tar.gz` and a Debian `.deb` package. To use the portable build, extract the archive and run `./windterm-plus`.

Portable builds store settings in `data/` next to the executable. WindTermPlus keeps its command history in memory by default and leaves session logging off. Your shell manages its own history separately. Saved history, session logs, and SSH startup commands can contain sensitive plain text.

## WindTerm and project status

Thank you to **kingToolbox** and the contributors to [WindTerm](https://github.com/kingToolbox/WindTerm). The original terminal layout, session management, and public source code guided this independent implementation.

A few parts of the original experience are still incomplete. Telnet, raw TCP, and serial settings are previews only. Script triggers, the built-in editor, tmux control mode, and importing the original session library are still missing. You can run external editors such as Vim in a pane.

## Development

The app starts in [app/main.rs](app/main.rs). It uses eframe/egui and alacritty_terminal. Building the app requires no original WindTerm installation, Qt, Ghidra, or local analysis data.

[Usage and development (中文)](docs/terminal.md) · [Rust source](app/) · [AI](app/ai/) · [MCP](app/mcp/) · [Working agreement](AGENTS.md)

<details>
<summary>Verification and original WindTerm analysis</summary>

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
python3 -B -m unittest discover -s tests -v
```

The Python tests use temporary directories. The full suite uses Git, `c++filt`, and Pillow with WebP and LittleCMS support. One color test also uses macOS display profiles.

The [verification guide](docs/terminal.md#验证真实会话) covers isolated desktop, SSH, SFTP, AI, and MCP tests. The [analysis tools](tools/) and [report](docs/analysis.md) are separate from the Rust build. The report measures how much of the original binary was analyzed. See [project status](#windterm-and-project-status) for feature gaps.

The local `workspace/` is ignored by Git. Back it up separately. After following the [reproduction guide](docs/reproduction.md), you can look up functions by their original C++ signatures.

```bash
python3 -B tools/show_fn.py -l 'SuperCommander::processTerminal'
python3 -B tools/show_fn.py -m 30 'SuperCommander::processTerminal'
```

</details>

## License

The [MIT License](LICENSE) covers original WindTermPlus code and documentation. The [upstream source snapshot](src/) retains its [Apache 2.0 license](src/LICENSE) and component-specific licenses. [Upstream documentation and images](docs/upstream/), [benchmarks](benchmarks/), [fonts](assets/fonts/), [icons](assets/icons/), and other third-party materials retain their respective terms.
