# WindTermPlus

WindTermPlus 用符号表、Ghidra 伪代码和上游公开源码交叉分析 macOS 版 WindTerm。仓库提供分析工具、报告和部分上游源码，无法直接编译完整的 WindTerm 应用。

[分析报告](docs/analysis.md) · [复现指南](docs/reproduction.md) · [上游组件](src/README.md) · [协作约定](AGENTS.md)

## 快速开始

在仓库根目录运行以下命令。测试使用临时目录和小样本，无需安装 WindTerm 或 Ghidra。完整测试需要 Python 3.8 以上、Git 和 `c++filt`，缺少 `c++filt` 时会跳过符号处理测试。

```bash
python3 -B -m unittest discover -s tests -v
```

已有本机分析数据时，可以直接查询函数。新克隆的仓库不包含 `workspace/`，请先按[复现指南](docs/reproduction.md)准备数据。

```bash
python3 -B tools/show_fn.py -l 'SuperCommander::processTerminal'
python3 -B tools/show_fn.py -m 30 'SuperCommander::processTerminal'
```

## 目录

| 路径 | 用途 |
|---|---|
| [tools/](tools/) | Python 数据处理、查询工具和 Ghidra 脚本 |
| [tests/](tests/) | 验证目录布局、工具读写和 Git 忽略规则 |
| [docs/](docs/) | 分析报告、复现步骤和[上游说明与配图](docs/upstream/) |
| [src/](src/) | 上游公开的 Pty、Protocols、Utility、Widgets、Onigmo 和 libssh 代码快照 |
| [benchmarks/](benchmarks/) | 上游基准测试脚本，运行时会在当前目录生成测试数据 |
| [.github/](.github/) | Pull Request 模板 |
| `workspace/` | 仅本地保存的符号、资源、伪代码、Ghidra 工程、工具链链接和日志 |

## 分析快照

目标应用的 `Info.plist` 标注 2.6.0，二进制自报 2.7.0。此次分析记录了 **13,581 个函数，分布在 738 个伪代码文件中**。自研类清单覆盖率为 **96.1%**（10,163 / 10,574），该比例只反映类清单的覆盖程度。

目标清单和完成记录的地址集合一致。有 57 个地址在两张表中的类名不同，均有同址别名。核对时以函数头的 `entry` 地址为准。详细数据、架构和局限见[分析报告](docs/analysis.md)。

## 维护与来源

- 改动工具或文档前阅读 [AGENTS.md](AGENTS.md)。[CLAUDE.md](CLAUDE.md) 引用同一份约定。
- `workspace/` 由 Git 忽略，需单独备份。不要在此工程中使用会删除忽略文件的清理命令。
- 上游材料来自 [kingToolbox/WindTerm](https://github.com/kingToolbox/WindTerm)。参见 [src/LICENSE](src/LICENSE) 和各组件的许可文件。含测试私钥的 libssh 样本仅保留在本机，详见 [.gitignore](.gitignore)。
