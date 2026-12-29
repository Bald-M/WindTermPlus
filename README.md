# WindTermPlus

English · [简体中文](README.zh-CN.md)

WindTermPlus is an independent desktop terminal written in Rust. It runs on macOS, Windows, and Linux, and supports local shells, SSH, SFTP, multiple tabs, draggable split panes, scrollback search, Chinese text input, and light and dark themes. The interface is drawn with eframe / egui, and alacritty_terminal handles the pseudoterminal and VT sequences.

[Usage and development](docs/terminal.md) · [Rust source](app/) · [Analysis of the original](docs/analysis.md) · [Working agreement](AGENTS.md)

The documents under `docs/` are written in Chinese.

![A WindTermPlus window with a local shell and read-only Vim in split panes, and sample connections and command history on the right](docs/images/terminal.png)

[Default startup view](docs/images/startup.png) · [Session window](docs/images/session.png) · [Language selection](docs/images/language.png) · [SSH authentication settings](docs/images/authentication.png)

## Run the Rust version

You need Rust 1.88 or later and the Xcode Command Line Tools. Run the following command from the repository root. The first build downloads the Cargo dependencies.

```bash
cargo run --locked --release
```

To build a double-clickable macOS app and a zip archive:

```bash
./scripts/build-macos.sh
open dist/WindTermPlus.app
```

The script creates `dist/WindTermPlus.app` and `dist/WindTermPlus.zip` for the current machine's architecture. The app is ad-hoc signed locally and is not notarized by Apple. The build does not depend on the original WindTerm, Qt, Ghidra, or any files in `workspace/`.

- After launch, you can type commands directly in the shell at the bottom. Press `⌘T` to open a local terminal in the main area, or expand `Shell sessions` on the right and double-click a shell name.
- Press `⌘N` to create a session, `⌘D` to split left and right, and `⇧⌘D` to split top and bottom. Drag the divider to resize panes.
- Press `⌘⌥L` to edit a command locally in the input box at the bottom, then press Return to run it. **History** searches past commands and fills them back in. **Options** can send terminal pastes to the input box first. [Instructions](docs/terminal.md#在本地编辑命令)
- In an integrated zsh or Bash session, a wavy underline marks a possible typo such as `grap` in `ps aux | grap`. Click the suggestion or press Tab when **Tab to fix** appears. Grey predictions keep priority, and known command prefixes and filenames keep their normal completion. Optional AI review shows both versions before you replace a line. [Command correction](docs/terminal.md#实时命令纠错)
- As you type, commands from history appear in grey after the cursor. Press Tab or → to accept. Press `⌘I`, or type `#` on an empty command line once a model is set, to describe a task in plain language. The generated command is only a suggestion: Tab inserts it, and Return runs it. Set the service and API key in **Preferences → AI Assistant**. [Instructions](docs/terminal.md#ai-助手)
- Press `⌘F` to search the scrollback, `⌘,` to open preferences, and `⌘/` to view keyboard shortcuts.
- The interface defaults to English. To switch to Chinese, press `⌘,` and choose **Appearance → Language → 简体中文 → Apply**. The current window and the macOS application menu switch immediately. To switch back, choose **外观 → 语言 → English → 应用设置**.
- Right-click a session in the session tree and choose **Property**, then open **SSH → Authentication** to set the authentication method and identity file path. **Session → Preferences → Default Session Settings...** changes the defaults for new sessions.
- Connections use the system OpenSSH. The app saves preferences and only the connection parameters you explicitly choose to save. Command history stays in memory by default, with an option to save it locally in plain text. The system client asks for passwords and key passphrases in the terminal.
- Session logging is off by default. **Terminal → Logging** can save printable or raw output. Logs and saved SSH startup commands are plain text and may contain sensitive data. [Session settings](docs/terminal.md#高级设置)
- API keys are stored in the macOS Keychain. Requests go directly to the service you configure. By default a request contains only your text, the operating system and shell names, and whether the session is local or SSH.

The current implementation covers common terminal workflows. The following features of the original WindTerm are not implemented yet: Telnet, raw TCP, serial ports, script triggers, the built-in editor, the graphical remote file tree, tmux control mode, and migration of the original session library. You can run external programs such as Vim in the terminal.

### Windows and Linux

Both platforms have a portable package and an installer, all for x86_64.

| File | Notes |
|---|---|
| `WindTermPlus_<version>_Windows_Portable_x86_64.zip` | Extract and run `WindTermPlus.exe` |
| `WindTermPlus_<version>_Windows_Setup_x86_64.exe` | Installs for the current user without administrator rights |
| `WindTermPlus_<version>_Linux_Portable_x86_64.tar.gz` | Extract and run `./windterm-plus`. Requires glibc 2.31 or later |
| `WindTermPlus_<version>_Linux_Setup_x86_64.deb` | For Debian 11, Ubuntu 20.04, and later |

The portable packages keep settings in a `data/` directory next to the program. On both platforms, `Ctrl+Shift` replaces `⌘`, and `Ctrl+Shift+Alt` replaces `⇧⌘`.

```bash
./scripts/build-windows.sh
./scripts/build-linux.sh
```

Both scripts can run on macOS and write to `dist/`. See [usage and development](docs/terminal.md#windows-和-linux) for the required tools and platform differences.

## Verification

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
python3 -B -m unittest discover -s tests -v
```

The [verification guide](docs/terminal.md#验证真实会话) also covers local SSH login, AI features over SSH, SFTP round trips, host key changes, and desktop screenshot tests.

## Separate tools for analyzing the original

The repository also keeps a cross-analysis of the macOS version of WindTerm, based on its symbol table, Ghidra pseudocode, and public source code. The Python tests for the analysis tools use temporary directories. A full run requires Python 3.8 or later, Git, and `c++filt`.

If you already have the analysis data locally, you can query functions directly. A fresh clone does not contain `workspace/`, so follow the [reproduction guide](docs/reproduction.md) to prepare the data first.

```bash
python3 -B tools/show_fn.py -l 'SuperCommander::processTerminal'
python3 -B tools/show_fn.py -m 30 'SuperCommander::processTerminal'
```

## Directory layout

| Path | Purpose |
|---|---|
| [app/](app/) | Rust desktop app, session management, terminal display, and unit tests |
| [Cargo.toml](Cargo.toml), [Cargo.lock](Cargo.lock) | Build entry point and dependency versions |
| [assets/](assets/), [scripts/](scripts/) | Icons, app metadata, shell integration scripts, and the packaging scripts for each platform |
| [examples/](examples/) | Desktop verification programs that use an isolated shell |
| [tools/](tools/), [tools/ghidra/](tools/ghidra/) | Python data processing and query tools, and Ghidra scripts |
| [tests/](tests/) | Checks for the directory layout, tool reads and writes, and Git ignore rules |
| [docs/](docs/) | Analysis report, reproduction steps, and [upstream notes and images](docs/upstream/) |
| [src/](src/) | Snapshot of the public upstream code for Pty, Protocols, Utility, Widgets, Onigmo, and libssh |
| [benchmarks/](benchmarks/) | Upstream benchmark scripts, which generate test data in the current directory when run |
| [.github/](.github/) | Pull request template |
| `workspace/` | Symbols, resources, pseudocode, Ghidra project, toolchain link, and logs, stored only locally |

## Analysis snapshot of the original WindTerm

The target app's `Info.plist` says 2.6.0, while the binary reports itself as 2.7.0. This analysis recorded **27,417 functions (100.0% of the 27,423 defined function addresses)** across **748 pseudocode files** in `workspace/decompiled/`. Coverage of the in-house class list is **96.1%** (10,163 / 10,574).

Read these three measures separately:

| Measure | Value | Meaning |
|---|---|---|
| Function address coverage | 27,417 / 27,423 = 100.0% | Every defined function in the binary has pseudocode, except 6 third-party functions whose pcode failed |
| In-house class list coverage | 10,163 / 10,574 = 96.1% | Measured against the class list; the remainder is symbol table fragments and folded stubs |
| Syntax check of the original's pseudocode | 2 / 748 | Only 2 of 748 files pass `clang -fsyntax-only` |

These figures describe only the analysis of the original binary. The upstream `src/` contains only some components and cannot be compiled into the original app on its own. The Rust version's entry point is [app/main.rs](app/main.rs), and its build does not compile the original's pseudocode or the C++ snapshot.

The target list and the completion records contain the same set of addresses. For 57 addresses, the class names differ between the two tables, and all of them have aliases at the same address. When checking, rely on the `entry` address in the function header. See the [analysis report](docs/analysis.md) for detailed data, architecture, and limitations.

## Maintenance and sources

- Read [AGENTS.md](AGENTS.md) before changing tools or documentation. [CLAUDE.md](CLAUDE.md) refers to the same agreement.
- Update [README.zh-CN.md](README.zh-CN.md) together with this file.
- `workspace/` is ignored by Git and needs its own backup. Do not use cleanup commands that delete ignored files in this project.
- Upstream material comes from [kingToolbox/WindTerm](https://github.com/kingToolbox/WindTerm). See [src/LICENSE](src/LICENSE) and each component's license file. The libssh samples that contain test private keys are kept only on the local machine. See [.gitignore](.gitignore) for details.
