# 本地分析工作区

[返回首页](../README.zh-CN.md) · [查看分析报告](analysis.md)

所有命令都从仓库根目录运行。脚本通过 [project_paths.py](../tools/project_paths.py) 定位默认输入和输出。Git 忽略整个 `workspace/`，克隆仓库只会取得代码和文档。

## 已有数据

本机的旧目录已经归位，继续使用时无需重新导入。迁移其他副本时，先确认目标目录为空，保留分片与完成记录的配对关系。

| 旧位置 | 当前位置 |
|---|---|
| 根目录的 `nm_posix.txt`、`nm_demangled.txt`、`symbols_unique.txt`、`symbols_unique.txt.inventory.json` | `workspace/symbols/` |
| 根目录的 `actions.json`、`keymaps.json` | `workspace/resources/` |
| `tools/decompile_targets.tsv`、`tools/targets_summary.txt` | `workspace/targets/` |
| `report/coverage.tsv` | `workspace/coverage.tsv` |
| `meta/`、`decompiled/`、`decompiled_run/`、`ghidra_project/`、`logs/` | 保留原目录名，移入 `workspace/` |
| `engine` | `workspace/engine`，仍指向仓库外的工具链 |

仅查询已有伪代码时，只需要 `workspace/decompiled/*.c` 和 Python 3。先按原始签名列出候选，查看函数时默认选择首个匹配。

```bash
python3 -B tools/show_fn.py -l 'SuperCommander::'
python3 -B tools/show_fn.py -m 30 'SuperCommander::processTerminal'
```

`workspace/decompiled/_index.md` 按函数数列出文件。`_names.tsv` 可将 C++ 签名对应到伪代码标识符。原始地址保存在 `workspace/meta/symbols_addr.tsv`。

## 从新克隆准备数据

以下步骤会写入工作区。复用之前的工作区时先核对二进制版本并备份已有数据。分析不同二进制时分别保存工作区，避免按旧地址跳过新函数。

### 1. 提取符号

本次快照使用 macOS 的 `nm`、`otool`、`c++filt` 和安装在 `/Applications` 的 WindTerm。先核对目标，再生成符号文件。下面的去重步骤保留原快照按空白拆分并跳过前两列的统计方式，以便复核历史数字。

```bash
BIN=/Applications/WindTerm.app/Contents/MacOS/WindTerm
file "$BIN"
otool -l "$BIN" | grep -A4 LC_SYMTAB
mkdir -p workspace/symbols
nm -p "$BIN" > workspace/symbols/nm_posix.txt
nm -C "$BIN" > workspace/symbols/nm_demangled.txt
python3 - <<'PY'
from pathlib import Path

symbols = Path('workspace/symbols')
with (symbols / 'nm_demangled.txt').open() as source:
    names = {' '.join(row.split()[2:]) for row in source}
(symbols / 'symbols_unique.txt').write_text('\n'.join(sorted(names)) + '\n')
PY
python3 tools/build_symbol_table.py
python3 tools/inventory.py workspace/symbols/symbols_unique.txt
python3 tools/build_targets.py           # 自研 + Ssh::* + Qt trampoline + 静态初始化器 + main
python3 tools/build_targets.py --all     # 另加第三方分桶，得到覆盖全部函数地址的清单
```

这一步会在 `workspace/meta/` 写入地址表，在 `workspace/symbols/` 写入类清单，并在 `workspace/targets/` 写入目标清单和摘要。

### 2. 导入或复用 Ghidra 工程

本机使用 Ghidra 12.2、可在 macOS 上运行的反编译器和 JDK 25。`workspace/engine` 是指向本地工具链目录的符号链接。若安装位置不同，请按实际路径设置下面两个变量。

```bash
export JAVA_HOME="$PWD/workspace/engine/jdk25/Contents/Home"
HEADLESS="$PWD/workspace/engine/ghidra_12.2_PUBLIC/support/analyzeHeadless"
mkdir -p workspace/ghidra_project
if [ ! -f workspace/ghidra_project/WT.gpr ]; then
  "$HEADLESS" "$PWD/workspace/ghidra_project" WT \
    -import /Applications/WindTerm.app/Contents/MacOS/WindTerm -noanalysis
fi
```

### 3. 生成或继续写入分片

在同一终端运行。脚本会跳过 `workspace/decompiled_run/_done.tsv` 中标记为 `ok` 的地址，向同目录下的 `_parts/*.c.part` 追加结果。中断后可以重跑本步。

```bash
# 自研代码（默认清单）
"$HEADLESS" "$PWD/workspace/ghidra_project" WT \
  -process WindTerm -noanalysis -scriptPath "$PWD/tools/ghidra" \
  -postScript DecompileList.java "$PWD/workspace/targets/decompile_targets.tsv" \
  "$PWD/workspace/decompiled_run"

# 追加第三方分桶，直到 pending targets=0（本快照实测：13,581 + 13,842 个地址，13,836 成功、6 个 pcode 失败）
"$HEADLESS" "$PWD/workspace/ghidra_project" WT \
  -process WindTerm -noanalysis -scriptPath "$PWD/tools/ghidra" \
  -postScript DecompileList.java "$PWD/workspace/targets/decompile_targets_all.tsv" \
  "$PWD/workspace/decompiled_run"
```

两个清单共用同一份 `_done.tsv`，已完成的地址不会重跑。

### 4. 合并、索引和统计

已有完整分片、符号表和类清单时，可以从这一步开始。省略目录参数即使用 `workspace/` 下的默认路径。

```bash
python3 tools/beautify.py
python3 tools/class_index.py
python3 tools/coverage.py
```

`beautify.py` 按类合并分片、去重并记录别名。`class_index.py` 在输入目录写入 `_index.md`。`coverage.py` 即使指定其他输入目录也会写入 `workspace/coverage.tsv`；它的首行输出是**函数地址覆盖率**，其后是类清单覆盖率，两者口径不同，不要混用。

当前快照的期望值：

```
function addresses: defined=27423  decompiled=27417  coverage=100.0%  missing=6
own classes: 714  inventory functions: 10574  decompiled headers=... matched-in-own: 10163 (96.1%)
```

## 其他工具

- `python3 -B tools/term_groups.py` 用本机 WindTerm 的 `xterm-256color.term` 对照 `SuperTerm` 和 `SuperCommander`，也可传入其他 `.term` 文件路径。
- `tools/jsonish.py` 读取含注释的资源文件。`workspace/resources/` 中的本机快照有 526 条动作和 531 条键位记录。
- `tools/meta_dump.py` 与 `tools/qmeta_strings.py` 用于核对 Qt 元数据。前者把结果写入 `workspace/meta/`。
- `tools/ghidra/DecompileSymbols.java` 和 `tools/ghidra/patterns*.txt` 保留了旧版按模式选取目标的方式。当前流程使用 `tools/ghidra/DecompileList.java`。

## 覆盖与可编译性检查

伪代码不是 C，无法编译。用下面两条命令可以复现这一结论（见[分析报告](analysis.md)第 6.10 节）：

```bash
python3 -B tools/coverage.py                       # 函数地址覆盖率与类清单覆盖率
ok=0; fail=0
for f in workspace/decompiled/*.c; do
  if clang -fsyntax-only -x c "$f" 2>/dev/null; then ok=$((ok+1)); else fail=$((fail+1)); fi
done
echo "pass=$ok fail=$fail"                         # 本快照：pass=2 fail=746
```

## 后续分析方向

- 扩大覆盖范围前先检查 `tools/build_targets.py` 的筛选条件。仅启用 Ghidra 完整分析不会自动扩充目标清单；需要第三方代码时用 `--all`。
- 参考[分析报告](analysis.md)第 6.3 节的字段偏移示例，对照构造函数与访问器，记录 `SuperTerm`、`SuperCommander` 和 `CTerminalConfig` 的字段布局。
- 对照虚表和调用点补充虚分派目标，保留推断依据和不确定项。
