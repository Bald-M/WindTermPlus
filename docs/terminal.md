# WindTermPlus 使用与开发

[首页](../README.md) · [项目约定](../AGENTS.md) · [原版分析资料](analysis.md)

## 启动

在 macOS 上安装 Rust 1.88 以上和 Xcode Command Line Tools。使用 `cargo run --locked` 启动开发版，使用 `cargo run --locked --release` 运行优化版。第一次构建需要联网下载依赖。

运行 `./scripts/build-macos.sh` 会将当前架构的可执行文件、图标和应用信息打包到 `dist/WindTermPlus.app`，并生成 `dist/WindTermPlus.zip`。脚本会校验应用信息和本地临时签名。用 `open dist/WindTermPlus.app` 启动，不会覆盖 `/Applications/WindTerm.app`。打包版未做 Developer ID 签名和 Apple 公证。当前实机验证范围为 macOS 15.2、Apple Silicon。

## 使用终端

打开应用会启动一个登录 Shell。侧边栏可以打开新的本地终端，或选择工作目录。标签栏的下拉菜单可选默认 Shell、zsh、bash 和 sh。双击标签重命名，右键可以复制会话或关闭标签。复制会话会启动一个使用相同配置的新进程，不复制原进程的内存、当前命令或认证状态。

| 操作 | macOS 快捷键 |
|---|---|
| 新建本地终端、新建连接、选择文件夹 | `⌘T`、`⌘N`、`⌘O` |
| 左右分屏、上下分屏 | `⌘D`、`⇧⌘D` |
| 下一个窗格、切换窗格最大化 | `⌘]`、`⌘Enter` |
| 切换标签、定位前九个标签 | `Ctrl+Tab`、`⌘1` 至 `⌘9` |
| 关闭窗格、关闭整个标签页 | `⌘W`、`⇧⌘W` |
| 查找、下一个、上一个、退出查找 | `⌘F`、`Enter`、`Shift+Enter`、`Esc` |
| 复制、粘贴、全选 | `⌘C`、`⌘V`、`⌘A` |
| 中断当前任务 | `Ctrl+C` |
| 放大、缩小、恢复默认字号 | `⌘+`、`⌘-`、`⌘0` |
| 清除回滚历史、切换侧边栏 | `⌘K`、`⌘B` |
| 偏好设置、快捷键帮助 | `⌘,`、`⌘/` |

拖动分隔条调整窗格大小。拖动选择文本，双击选词，三击选行。全屏程序接管鼠标时，按住 Shift 可改为本地选择。拖入本地文件会插入带引号的路径。多行粘贴或超过 4,096 字节的内容须确认后才发送给终端。

会话退出后可查看最后的输出和状态，点击“重新打开”启动新进程。关闭仍在运行的会话会提示确认。请先在 Shell 或编辑器中保存工作。

## SSH 和 SFTP

1. 在“新建连接”中选择 SSH 或 SFTP，填写主机名、SSH 别名、IPv4 或 IPv6 地址。用户名、端口、名称、身份文件可留空。端口要单独填写。
2. 选择“连接”直接启动系统客户端，选择“保存”将配置放入侧边栏。点击保存的条目按所选协议打开，右键可选择其他协议或编辑、删除。
3. 首次连接时，在终端中核对主机指纹。系统 OpenSSH 处理已知主机、代理、密钥和密码提示。请通过可信渠道核对意外的指纹变化。
4. 在 SSH 窗格底栏选择“打开 SFTP”可为同一主机另开文件传输会话。SFTP 可能再次请求认证。它是独立连接，初始目录可能与正在使用的 SSH Shell 不同。

在 `sftp>` 提示符出现后，可直接输入 `ls`、`pwd`、`cd`、`lpwd`、`lcd`、`put`、`get`、`bye` 等命令，也可以通过底栏或右键菜单填写上传和下载表单。拖入一个本地文件会打开上传表单。表单会插入命令，核对路径后按回车执行。请留意同名文件可能被覆盖。

### 本地数据

偏好设置和明确保存的连接写入 `~/Library/Application Support/WindTermPlus/settings.json`。应用记录主机、用户名、端口、协议、显示名称及可选身份文件路径。配置为明文 JSON，在 macOS 上以仅当前用户可读写的权限原子替换。损坏的配置会触发提示，本次运行不会覆盖原文件。

应用不保存登录密码、密钥内容、口令和终端滚屏，也不读取原版 WindTerm 的会话库。Shell 的历史记录、OpenSSH 的已知主机和系统钥匙串仍由相应工具管理。终端的 OSC 52 剪贴板访问默认关闭。

## 验证真实会话

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --locked --release
python3 -B -m unittest discover -s tests -v
```

默认 Rust 测试会启动临时 PTY，检查中英文、ANSI、组合字符、光标、尺寸更新、回滚、Ctrl+C、分屏和输入隔离。macOS 上还运行系统 Vim、Bash、OpenSSH 配置解析和本地 SFTP 子系统测试。

以下三个 macOS 集成测试需要可用的 `/usr/sbin/sshd`、`/usr/bin/ssh-keygen` 和普通用户身份。每项测试只接受一个 `127.0.0.1` 上的临时连接，在独立目录创建测试密钥并固定主机公钥，随后删除。它们检查 SSH 远端 PTY、错误主机密钥拒绝和带认证的 SFTP 文件往返，无需开启系统“远程登录”。

```bash
cargo test --locked --lib session::openssh_tests -- --ignored
```

在已登录的 macOS 桌面上运行以下示例，程序会打开原生窗口、驱动隔离 Shell 并自动退出。手动检查 `target/desktop-check/` 中的截图。示例使用临时用户目录，示例主机不会发起网络连接。

```bash
cargo run --locked --example desktop -- dark
cargo run --locked --example desktop -- light
cargo run --locked --example desktop -- error
cargo run --locked --example desktop -- demo
```

`dark` 覆盖标签、分屏、搜索、连接表单、粘贴确认和窄窗口，`light` 覆盖浅色设置和帮助，`error` 覆盖启动失败和空窗口，`demo` 运行只读 Vim 并生成首页的分屏实拍图。

## 源码入口

| 位置 | 职责 |
|---|---|
| [main.rs](../app/main.rs)、[ui/](../app/ui/) | eframe 桌面窗口、菜单、事件派发、表单和界面 |
| [session.rs](../app/session.rs)、[session/](../app/session/) | 伪终端生命周期、回滚、选择、查找和真实会话测试 |
| [screen.rs](../app/ui/screen.rs)、[pointer.rs](../app/ui/screen/pointer.rs) | 终端可见网格、字符样式、光标、选区、鼠标协议 |
| [connection.rs](../app/connection.rs)、[transfer.rs](../app/transfer.rs) | 本地和远程进程参数、传输路径及命令构造 |
| [input.rs](../app/input.rs) | 键盘、鼠标转义序列和文件参数引用 |
| [workspace.rs](../app/workspace.rs)、[layout.rs](../app/layout.rs) | 标签与窗格状态、分屏树和关闭后的布局恢复 |
| [settings.rs](../app/settings.rs) | 用户偏好与连接配置 |
| [desktop.rs](../examples/desktop.rs)、[build-macos.sh](../scripts/build-macos.sh) | 桌面验证和 macOS 打包 |
