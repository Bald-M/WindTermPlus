# Changelog

This file lists notable user-facing changes to WindTermPlus. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.1.0] - 2026-12-30

The first release.

### Added

**Terminal**

- A desktop terminal written in Rust, with local shells, tabs, and split panes.
- Search scrollback, fold command output, and jump back to earlier commands.
- Edit commands locally in the bottom command bar. Each pane keeps its own draft, and history is managed per target.
- Coloring for prompts, options, paths, and keywords.
- Drag tabs to reorder them, and reopen closed tabs. When a session disconnects, a notice appears and `Enter` reconnects.
- Mistyped commands and common subcommands get a wavy underline and a suggested fix in integrated zsh and Bash sessions. Click the suggestion, or press `Tab` when **Tab to fix** appears. Checks run locally, and fixes never run the command.

**SSH and files**

- Connect and authenticate through system OpenSSH, and organize saved sessions in groups. Connecting from **New Session** asks for a missing user name and a password or private key, and saves the session without the password. Behind a jump host or proxy, the password is never submitted automatically, so enter it in the terminal.
- Upload and download files in SFTP sessions. On macOS and Linux, Filer can browse remote directories over an SSH connection you already authenticated.
- Right-click in the remote file list to create, upload, download, rename, move, or delete items, and to change permissions, all over the current SSH connection. Directories can be downloaded whole. Available on macOS and Linux.
- Double-click a remote text file to edit it in a window and save it back, or press the space bar for a read-only preview. Both show line numbers, highlight the current line, mark indentation levels with vertical guides, and color the syntax of common languages and configuration files, including fenced code in Markdown. Available on macOS and Linux.
- View CPU, memory, network traffic, and processes on Linux servers over SSH. Available on macOS and Linux.
- Optional session output logs, SSH startup commands, and X11 options. Logging is off by default.

**AI assistant**

- Generate commands from plain language, then review them before inserting or running. Commands flagged as risky need a second confirmation by default.
- Suggestions appear after the cursor, with local history matched first. If history has no match, the last argument completes from names in recent terminal output, including over SSH. Files you removed are no longer suggested. Local and cloud model predictions are off by default.
- Support for Ollama, LM Studio, OpenAI, Anthropic (Claude), DeepSeek, Volcengine Ark, Qwen, Zhipu AI, and other services compatible with OpenAI Chat Completions.
- Load and select models in settings. API keys are stored in the system keychain or credential service.
- Write code with AI while editing a remote file. Press `⌘K` (`Ctrl+K` on Linux) to change the selected lines or write code at the cursor, and review the difference before applying it. Optional grey suggestions appear at the end of a line and `Tab` accepts them. They are off by default. Lines that look like credentials are hidden before anything is sent. Available on macOS and Linux.
- Optional AI review of the current command line, with a preview of the change before you replace it. This is off by default.

**MCP connector**

- Codex and Claude Code can access open terminals through MCP. This is off by default.
- Grant each session **Read only** or **Confirm each run** access, and revoke it at any time. New connections start with **No access**.

**Interface and settings**

- Workspace, menus, session settings, and preferences modeled on WindTerm 2.7, with light and dark themes.
- English and Simplified Chinese interfaces. English is the default.
- A pin button in the menu bar keeps the window on top of other windows.
- Quitting with sessions still running asks for confirmation, with **No** as the default. You can turn the message off and restore it in preferences.
- Custom keyboard shortcuts. Search, reassign, disable, or reset them, with conflict warnings and JSON import and export.
- A library of 320 session icons with categories, search, favorites, and recently used icons. You can also import PNG and static SVG files.
- Four more built-in terminal fonts: JetBrains Mono, IBM Plex Mono, Source Code Pro, and Space Mono.
- Add, remove, reorder, and edit search engines, or restore the default settings.

**Platforms and packages**

- Support for macOS, Windows, and Linux.
- Downloads for macOS (Apple Silicon and Intel), Windows, and Linux on GitHub Releases, with the source code and SHA-256 checksums.
- Build scripts for a macOS app and ZIP, a Windows portable ZIP and installer, and a Linux portable `.tar.gz` and `.deb` package.

### Fixed

- The last part of a command's output is no longer lost when the command exits on Linux.
- Suggestions and the AI assistant now work when the system zsh configuration does not load the line editor, as on Alpine.
- Line-wrap arrows no longer cover text at the end of a line.
- `⌘K` on macOS now clears only the scrollback and no longer sends a control character to the running program.
- Input no longer reaches another pane when you switch focus or paste quickly.
- Saving settings from several windows at once no longer overwrites sessions.
- SFTP transfer button labels no longer wrap and overlap in a narrow Filer panel.
- The app no longer crashes when a folder contains a file with an invalid modification date.
- Terminal output attached to an AI request no longer includes the end of a credential whose first rows were cut off.
- Command warnings now also cover `bash -ce`, redirections with `>&`, and long options of `xargs`, `sudo`, `timeout`, and similar commands.
- Quitting with a dialog open no longer discards what was typed in it. Answer **No** to return to it.
- A click outside a dialog no longer discards what was typed in it.
- `Enter` and `Esc` in the address bar or a dialog no longer go to an open find bar.
- The AI assistant responds to its keys again after input method composition is interrupted by a change of focus.
- The command history popup stays responsive with thousands of commands.
- Downloads to exFAT and other disks without exclusive rename no longer fail at the end.
- Downloading a file that is still growing, such as a log, no longer fails.
- An upload that times out now tries to remove its partial file from the server.
- Saving settings no longer replaces a `settings.json` that is a symbolic link.
- Reopening a session log right after it closes no longer fails occasionally on macOS and Linux.
- A single failed connection no longer stops the MCP service.
- Adding MCP to Codex or Claude Code installed through npm with Homebrew or in `/usr/local` now works when the app is opened from Finder. On Windows, npm versions on the `PATH` are now found.

### Known limitations

- The Telnet, raw TCP, and serial settings pages are previews and cannot connect yet.
- The built-in editor opens only remote text files. Editing local files in the app is not supported yet.
- Script triggers, tmux control mode, and importing the original session library are not implemented yet.
- The macOS app is ad-hoc signed and unnotarized. The Windows installer is not signed. Both need your confirmation the first time you open them.

### License

- Original code and documentation use the [MIT License](LICENSE). Upstream and third-party materials keep their own licenses.

[Unreleased]: https://github.com/Bald-M/WindTermPlus/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Bald-M/WindTermPlus/releases/tag/v0.1.0
