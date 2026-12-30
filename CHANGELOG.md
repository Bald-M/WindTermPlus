# Changelog

This file lists notable user-facing changes to WindTermPlus. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

These changes will ship in the first release, 0.1.0.

### Added

**Terminal**

- A desktop terminal written in Rust, with local shells, tabs, and split panes.
- Search scrollback, fold command output, and jump back to earlier commands.
- Edit commands locally in the bottom command bar. Each pane keeps its own draft, and history is managed per target.
- Coloring for prompts, options, paths, and keywords.
- Drag tabs to reorder them, and reopen closed tabs. When a session disconnects, a notice appears and `Enter` reconnects.

**SSH and files**

- Connect and authenticate through system OpenSSH, and organize saved sessions in groups.
- Upload and download files in SFTP sessions. On macOS and Linux, Filer can browse remote directories over an SSH connection you already authenticated.
- View CPU, memory, network traffic, and processes on Linux servers over SSH. Available on macOS and Linux.
- Optional session output logs, SSH startup commands, and X11 options. Logging is off by default.

**AI assistant**

- Generate commands from plain language, then review them before inserting or running. Commands flagged as risky need a second confirmation by default.
- Suggestions appear after the cursor, with local history matched first. Local and cloud model predictions are off by default.
- Support for Ollama, LM Studio, OpenAI, Anthropic (Claude), DeepSeek, Volcengine Ark, Qwen, Zhipu AI, and other services compatible with OpenAI Chat Completions.
- Load and select models in settings. API keys are stored in the system keychain or credential service.

**MCP connector**

- Codex and Claude Code can access open terminals through MCP. This is off by default.
- Grant each session **Read only** or **Confirm each run** access, and revoke it at any time. New connections start with **No access**.

**Interface and settings**

- Workspace, menus, session settings, and preferences modeled on WindTerm 2.7, with light and dark themes.
- English and Simplified Chinese interfaces. English is the default.
- Add, remove, reorder, and edit search engines, or restore the default settings.

**Platforms and packages**

- Support for macOS, Windows, and Linux.
- Build scripts for a macOS app and ZIP, a Windows portable ZIP and installer, and a Linux portable `.tar.gz` and `.deb` package.

### Fixed

- The last part of a command's output is no longer lost when the command exits on Linux.
- Suggestions and the AI assistant now work when the system zsh configuration does not load the line editor, as on Alpine.
- Line-wrap arrows no longer cover text at the end of a line.
- `⌘K` on macOS now clears only the scrollback and no longer sends a control character to the running program.
- Input no longer reaches another pane when you switch focus or paste quickly.
- Saving settings from several windows at once no longer overwrites sessions.
- SFTP transfer button labels no longer wrap and overlap in a narrow Filer panel.

### Known limitations

- The Telnet, raw TCP, and serial settings pages are previews and cannot connect yet.
- Script triggers, a built-in editor, tmux control mode, and importing the original session library are not implemented yet.
- The macOS app is ad-hoc signed and unnotarized.

### License

- Original code and documentation use the [MIT License](LICENSE). Upstream and third-party materials keep their own licenses.
