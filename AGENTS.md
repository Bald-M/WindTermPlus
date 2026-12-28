# WindTermPlus Working Agreement

This repository maintains WindTermPlus, an independent desktop terminal written in Rust. It also keeps the static analysis tools and reports for the original WindTerm, along with part of the upstream source code. The Rust app is independent of the workspace for analyzing the original. `README.md`, `AGENTS.md`, and `CLAUDE.md` are in English, and `README.zh-CN.md` is the Chinese README. Keep the two READMEs in sync. Project documentation and analysis conclusions under `docs/` stay in Chinese. Preserve original symbols, file names, and addresses.

Before changing code, configuration, or project documentation, read and follow `~/.agents/skills/automatic-dev-delivery/SKILL.md` on the local machine. Check the working tree, branches, and remotes, and create a task branch first. If there is no remote, verify and commit locally. Do not create a remote repository on your own.

## Where to start

| Task | Look here first |
|---|---|
| Build or run the Rust app | [Usage and development](docs/terminal.md), [Cargo.toml](Cargo.toml), [app entry point](app/main.rs) |
| Change terminals, connections, or transfers | [Sessions](app/session.rs), [connections](app/connection.rs), [transfers](app/transfer.rs), [input](app/input.rs) |
| Change windows or settings | [UI](app/ui/), [tabs](app/workspace.rs), [settings](app/settings.rs) |
| Learn about the project and the reproduction process | [README.md](README.md), [reproduction guide](docs/reproduction.md), [main report](docs/analysis.md) |
| Find classes, functions, or call sites | `workspace/decompiled/_index.md`, the [query tool](tools/show_fn.py), the corresponding `.c` file |
| Check identifiers and addresses | `workspace/decompiled/_names.tsv`, `workspace/meta/symbols_addr.tsv`, `workspace/meta/*.meta.txt` |
| Change processing logic or check statistics | [Tools directory](tools/), [default paths](tools/project_paths.py), `workspace/coverage.tsv` |
| Compare with the upstream implementation | [Notes on the public components](src/README.md) and the corresponding modules under `src/` |

## Changes and verification

- The Rust project root is the repository root. Start the app with `cargo run --locked`, and build the local app with `./scripts/build-macos.sh`. `./scripts/build-windows.sh` and `./scripts/build-linux.sh` build the portable packages and installers. Keep `Cargo.lock`, and do not commit `target/` or `dist/`. `src/` is an upstream snapshot. Do not turn it into the Rust source directory.
- For Rust changes, run `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked --all-targets`. For changes that involve SSH, SFTP, or desktop interaction, follow the [verification guide](docs/terminal.md#验证真实会话) and use temporary configuration and local test services. Do not read, export, or commit the user's real connections or credentials.
- A fresh clone does not contain `workspace/`. First run `python3 -B -m unittest discover -s tests -v`, which checks the tools in temporary directories. The full tests require Git and `c++filt`. For documentation changes, check relative links, commands, and cited data.
- To change generation logic, edit the scripts under `tools/`. Default paths are defined centrally in `tools/project_paths.py`. Avoid depending on the caller's current directory. Keep `src/`, `docs/upstream/`, and `benchmarks/` as they are upstream.
- Put generated files and local data in `workspace/`. Avoid editing them by hand or force-adding them to Git. The upstream libssh test samples that contain private keys are also excluded. Do not write real sessions, credentials, or private keys to reports, samples, or logs.
- `workspace/engine` points to an external toolchain. Do not follow this link when cleaning recursively, and do not use `git clean -fdx` to delete the local workspace. Keep `workspace/ghidra_project/`, and the matching `_done.tsv` and `_parts/` in `workspace/decompiled_run/`. Use a separate workspace when switching binaries, so that completed addresses are not reused.
- Rerun steps that write data only when the task requires it. To test generation scripts, copy the tools and the data they depend on to a temporary directory, then compare address sets, function headers, and statistics. `class_index.py` writes `_index.md` in the specified directory. `coverage.py` always writes `workspace/coverage.tsv` in the project that contains the script.

## Queries and evidence

If the pseudocode is already available locally, run these read-only queries from the repository root. You do not need to start the app or Ghidra.

```bash
python3 -B tools/show_fn.py -l 'SuperCommander::processTerminal'
python3 -B tools/show_fn.py -m 30 'SuperCommander::processTerminal'
```

- `show_fn.py` matches substrings of the original signature. List candidates with `-l` first, then narrow the search with the full signature. `-m 30` shows the first 30 lines of the first match. The tool also exits normally when nothing matches, so check the output when verifying.
- To find call sites, first look up the identifier in `_names.tsv`, then use ripgrep to search for definitions and calls. For example, `rg --no-ignore -n -F 'SuperCommander_processTerminal(' workspace/decompiled -g '*.c'`. Limit the search directory to avoid traversing the whole workspace.
- When citing a function, give the file, the original C++ signature, and `entry`. For example, `SuperCommander::processTerminal(char const*, int)` in `SuperCommander.c` corresponds to `1002e1870`, which is zero-padded to `00000001002e1870` in the first column of the address table.
- One address may have several aliases. When the class names in the target list and the shards differ, check the `aliases` comment and the symbol table by address. Distinguish direct observations, comparisons with upstream source, and inferences, especially for types, field offsets, and virtual call targets.
- Distinguish the number of target addresses, the number of pseudocode functions, and in-house class coverage. `tools/coverage.py` counts by class, and the count for each class is capped at the number listed for that class.
