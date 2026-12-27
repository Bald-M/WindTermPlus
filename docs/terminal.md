# WindTermPlus 使用与开发

[首页](../README.md) · [项目约定](../AGENTS.md) · [原版分析资料](analysis.md)

## 启动

在 macOS 上安装 Rust 1.88 以上和 Xcode Command Line Tools。使用 `cargo run --locked` 启动开发版，使用 `cargo run --locked --release` 运行优化版。第一次构建需要联网下载依赖。

运行 `./scripts/build-macos.sh` 会将当前架构的可执行文件、图标和应用信息打包到 `dist/WindTermPlus.app`，并生成 `dist/WindTermPlus.zip`。脚本会校验应用信息和本地临时签名。用 `open dist/WindTermPlus.app` 启动，不会覆盖 `/Applications/WindTerm.app`。打包版未做 Developer ID 签名和 Apple 公证。当前实机验证范围为 macOS 15.2、Apple Silicon。

## 使用终端

启动时，底部「Shell」会运行登录 Shell。中间主区留给新会话。按 `⌘T`，或在右侧展开 `Shell sessions` 并双击本机已安装的 Shell，即可在主区打开终端。主区和底部各自保留标签和分屏，点击终端可切换输入焦点。

![默认启动界面，主区为空，底部 Shell 可直接输入](images/startup.png)

界面按 macOS 版 WindTerm 的中文布局实现。默认使用深色主题、13 pt 等宽字体和橙色方块光标。已有配置中的字号和光标选项会保留。

按 `⌘,` 打开偏好设置。选择「外观」，在主题下拉框中切换 `dige-black`、`dige-white` 或跟随系统。展开「文本」，可在「插入符」中调整光标形状和闪烁，在「字体」中预览字号。点击「应用设置」保存，按 Esc 放弃本次修改。语言和窗口不透明度只读，灰色导航项暂不可用。

- 左上「资源管理器」列出主区打开的窗格。右上「会话」可按标签、主机、分组或描述筛选已保存的连接，也能筛选本机 Shell。单击分组可以折叠或展开。双击标签重命名，右键可复制会话或关闭标签。复制会话会按相同配置启动新进程。
- 左下「文件管理器」从当前本地会话的启动目录开始浏览。双击目录进入，双击文件将带引号的路径插入该会话。可点列标题排序，水平滚动查看修改时间和大小。终端内的 `cd` 不会改变这里的目录。
- 右下「历史命令」从当前终端最近 200 行的可见回显识别常见提示符，单击条目可定位。自定义提示符可能无法识别。命令和下一条提示符都在可见区时，可点击行号旁的方框折叠或展开输出。搜索命中折叠行会自动展开。
- 「查看」可开关行号和时间戳，窄分屏会自动让出边栏空间。时间戳记录应用观察到该行内容的本机时间，不能作为远端执行日志。
- 右上角布局菜单可重新打开被关闭的窗格。「专注模式」可以临时改变全屏、置顶、工具栏和窗格的可见性，退出后恢复原布局。

![主区会话、文件管理器、命令折叠和会话树](images/session.png)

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
| 清除回滚历史、切换左侧窗格 | `⌘K`、`⌘B` |
| 切换底部窗格、切换专注模式 | `⇧⌘B`、`⇧⌘F` |
| 偏好设置、快捷键帮助 | `⌘,`、`⌘/` |

拖动分隔条调整窗格大小。空间不足时只显示活动窗格，可按 `⌘]` 或使用标签栏右侧的列表切换。放大窗口后自动恢复原来的分屏。自动换行沿用同一行号，续行用 `-` 标记。

拖动选择文本，双击选词，三击选行。全屏程序接管鼠标时，按住 Shift 可改为本地选择。拖入本地文件会插入带引号的路径。多行粘贴或超过 4,096 字节的内容须确认后才发送给终端。

底部「发送」支持文本和 UTF-8 文本的十六进制表示。可选目标窗格、逐行或逐字符、计数和间隔。绿色三角形按输入内容发送，不会额外追加回车。多行、超长、重复或逐字符发送先展示确认窗口。换行可能执行命令。红色方块可停止发送，切换目标会话或关闭发送栏也会停止。

从工具栏断开会话会结束当前进程并保留标签和回滚内容。会话退出后可查看最后的输出和状态，点击“重新打开”启动新进程。关闭仍在运行的会话会提示确认。请先在 Shell 或编辑器中保存工作。

## SSH 服务器资源

在 SSH 窗格底部点击 Sysmon 旁的「服务器资源」，左栏会切换到当前窗格的监控面板。按 ⌘B 隐藏或恢复面板，点击 × 恢复原侧栏。隐藏工具栏时先恢复工具栏。每个 SSH 窗格独立开关，只有面板可见时才会发起采样。首次采样后约两秒显示 CPU 和网速，选择网卡可切换流量曲线。SSH 耗时包含启动采样客户端和远端执行时间。

每个 SSH 终端使用独立的临时 OpenSSH 控制套接字，覆盖该连接的 ControlMaster、ControlPath 和 ControlPersist 配置。采样通过同一连接的独立通道读取 Linux 的 /proc，需要 sh 和 awk。进程列表使用 procps 的 ps，按进程生命周期平均 CPU 排序，仅显示短名称。服务器限制多通道或不提供相关命令时可能无法采样。无需安装代理或再次输入密码。

## SSH 和 SFTP

1. 按 `⌘N` 新建会话，在「SSH」页填写主机名、SSH 别名、IPv4 或 IPv6 地址。只传输文件时，开启「仅打开 SFTP 会话」。用户名、端口、标签、分组、描述和身份文件可留空。端口要单独填写。主区地址栏也接受 `用户@主机`，按回车后先打开会话窗口核对参数，即使有同名标签也不会直接连接。
2. 选择“连接”直接启动系统客户端，选择“保存”将配置放入侧边栏。点击保存的条目按所选协议打开，右键可选择其他协议或编辑、删除。
3. 首次连接时，在终端中核对主机指纹。系统 OpenSSH 处理已知主机、代理、密钥和密码提示。请通过可信渠道核对意外的指纹变化。
4. 在左下文件管理器或 SSH 窗格的右键菜单中选择“打开 SFTP”可为同一主机另开文件传输会话。SFTP 可能再次请求认证。它是独立连接，初始目录可能与正在使用的 SSH Shell 不同。

![新建会话窗口中的 SSH 参数、分组、描述和 SFTP 开关](images/connection.png)

在 `sftp>` 提示符出现后，可直接输入 `ls`、`pwd`、`cd`、`lpwd`、`lcd`、`put`、`get`、`bye` 等命令，也可以通过文件管理器或右键菜单填写上传和下载表单。拖入一个本地文件会打开上传表单。表单会插入命令，核对路径后按回车执行。请留意同名文件可能被覆盖。

当前 Rust 版使用系统 OpenSSH 和 SFTP 客户端。Telnet、裸 TCP 和串口入口未启用。远程目录浏览仍使用 `sftp>` 命令。状态栏的「锁屏」显示 macOS 锁屏快捷键，「隧道」入口提示如何使用系统 SSH 配置，「Sysmon」显示当前终端尺寸和回滚信息。

### 本地数据

偏好设置和明确保存的连接写入 `~/Library/Application Support/WindTermPlus/settings.json`。应用记录主机、用户名、端口、协议、显示名称、分组、描述及可选身份文件路径。配置为明文 JSON，请勿在描述等字段中填写凭据。应用在 macOS 上以仅当前用户可读写的权限原子替换配置。损坏的配置会触发提示，本次运行不会覆盖原文件。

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
cargo run --locked --example desktop -- reference
cargo run --locked --example desktop -- dark
cargo run --locked --example desktop -- light
cargo run --locked --example desktop -- error
cargo run --locked --example desktop -- denied
cargo run --locked --example desktop -- demo
```

`reference` 在 1160 × 740 的客户区模拟键盘和鼠标操作，检查启动、会话树、命令折叠、查找、发送、菜单、专注模式和会话表单。`dark` 覆盖分屏、粘贴确认、窄窗口连续分屏和放大恢复，`light` 覆盖浅色设置、帮助及分屏。`error` 和 `denied` 分别使用无效目录和临时无访问权限目录。`demo` 运行只读 Vim，生成首页的分屏实拍图。

应用内嵌 [Roboto Mono Regular](https://github.com/googlefonts/RobotoMono/tree/111eb14e367888c9374da4da0b018e72cf8ac46d)，[SIL 开放字体许可证](../assets/fonts/OFL.txt) 随 macOS 应用一同打包。中文字符使用系统字体回退。

## 源码入口

| 位置 | 职责 |
|---|---|
| [main.rs](../app/main.rs)、[ui/](../app/ui/) | eframe 桌面窗口、菜单、事件派发、表单和界面 |
| [session.rs](../app/session.rs)、[session/](../app/session/) | 伪终端生命周期、回滚、选择、查找和真实会话测试 |
| [docks.rs](../app/ui/docks.rs)、[files.rs](../app/ui/files.rs)、[sender.rs](../app/ui/sender.rs) | 可调布局、文件管理器和发送栏 |
| [screen.rs](../app/ui/screen.rs)、[pointer.rs](../app/ui/screen/pointer.rs) | 终端可见网格、字符样式、光标、选区、鼠标协议 |
| [connection.rs](../app/connection.rs)、[transfer.rs](../app/transfer.rs) | 本地和远程进程参数、传输路径及命令构造 |
| [input.rs](../app/input.rs) | 键盘、鼠标转义序列和文件参数引用 |
| [workspace.rs](../app/workspace.rs)、[layout.rs](../app/layout.rs) | 标签与窗格状态、分屏树和关闭后的布局恢复 |
| [settings.rs](../app/settings.rs) | 用户偏好与连接配置 |
| [desktop.rs](../examples/desktop.rs)、[build-macos.sh](../scripts/build-macos.sh) | 桌面验证和 macOS 打包 |
