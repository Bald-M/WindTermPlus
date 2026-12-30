# WindTermPlus 使用与开发

[首页](../README.zh-CN.md) · [项目约定](../AGENTS.md) · [原版分析资料](analysis.md)

## 启动

在 macOS 上安装 Rust 1.88 以上和 Xcode Command Line Tools。使用 `cargo run --locked` 启动开发版，使用 `cargo run --locked --release` 运行优化版。第一次构建需要联网下载依赖。

运行 `./scripts/build-macos.sh` 会将当前架构的可执行文件、图标和应用信息打包到 `dist/WindTermPlus.app`，并生成 `dist/WindTermPlus.zip`。脚本会校验应用信息和本地临时签名。用 `open dist/WindTermPlus.app` 启动，不会覆盖 `/Applications/WindTerm.app`。打包版未做 Developer ID 签名和 Apple 公证。当前实机验证范围为 macOS 15.2、Apple Silicon。

## Windows 和 Linux

当前只构建 x86_64。两个脚本都从仓库根目录运行，读取 `Cargo.toml` 的版本号，结果写入 `dist/`。

- `./scripts/build-windows.sh` 在 macOS 或 Linux 上交叉编译，需要 `cargo-xwin`、LLVM（提供 `llvm-rc`）、`makensis`、`zip` 和 Rust 目标 `x86_64-pc-windows-msvc`。首次运行会下载 Windows SDK。C 运行时静态链接，不需要安装 Visual C++ 运行库。
- `./scripts/build-linux.sh` 在 macOS 上通过 Docker 使用 `rust:1-bullseye` 构建，兼容 glibc 2.31 以上的系统。在 x86_64 Linux 上默认直接构建，需要 `objdump` 和 `dpkg-deb`，所需的最低 glibc 取决于本机，发布时加 `--docker`。

Windows 安装包写入 `%LOCALAPPDATA%\Programs\WindTermPlus`，并添加开始菜单快捷方式和卸载项。卸载不会删除 `%APPDATA%\WindTermPlus` 中的设置。安装包没有代码签名，SmartScreen 可能提示未知发布者。Linux 的 `.deb` 安装到 `/usr/bin/windterm-plus`，用 `sudo apt install ./文件名.deb` 安装可同时补齐依赖。便携版不会安装依赖，精简系统若提示缺少 `libxkbcommon-x11.so`，请安装 `libxkbcommon-x11-0`。

便携版靠程序旁的 `portable.txt` 识别，设置和保存的命令历史写入同目录的 `data/`。删除该文件后改用当前用户的配置目录。程序所在目录必须可写。

与 macOS 版的差异：

- 快捷键用 `Ctrl+Shift` 代替 `⌘`，用 `Ctrl+Shift+Alt` 代替 `⇧⌘`。例如 `Ctrl+Shift+T` 新建终端，`Ctrl+Shift+Alt+D` 上下分屏。`Ctrl+Tab` 不变。本地编辑命令用 `Ctrl+Shift+L`，清屏用 `Ctrl+Shift+Alt+L`，清除回滚历史用 `Ctrl+Shift+K`。终端右键菜单不显示快捷键。
- 终端中的 `Ctrl+C` 中断任务，`Ctrl+Shift+C` 复制。Windows 上有选中内容时，`Ctrl+C` 先复制并取消选择，再按一次才中断。`Ctrl+V` 和 `Ctrl+Shift+V` 都是粘贴。`Alt` 加字符发送 Meta 序列。
- Windows 的默认 Shell 是 Windows PowerShell，还会列出已安装的 PowerShell 7、命令提示符、Git Bash 和 WSL。拖入的路径按对应 Shell 的规则加引号。
- Windows 使用系统自带的 OpenSSH 客户端（`%SystemRoot%\System32\OpenSSH`）。缺少时在「设置 → 可选功能」中安装。该客户端不支持连接复用，因此没有「服务器资源」面板。
- 窗口不透明度和原生应用菜单仅在 macOS 上提供。显示需要 OpenGL 2.0 以上，部分远程桌面和虚拟机环境可能不满足。
- Linux 的文件和文件夹选择窗口需要 xdg-desktop-portal 或 zenity，两者都没有时点「浏览」不会弹出窗口，可直接填写路径。
- 中文依赖系统字体。Linux 需要安装 Noto Sans CJK 或文泉驿字体。

## 使用终端

启动时，底部「Shell」会运行登录 Shell。中间主区留给新会话。按 `⌘T`，或在右侧展开 `Shell sessions` 并双击本机已安装的 Shell，即可在主区打开终端。主区和底部各自保留标签和分屏，点击终端可切换输入焦点。

![默认启动界面，主区为空，底部 Shell 可直接输入](images/startup.png)

### 切换语言与外观

新安装和没有语言字段的旧配置默认使用英文。已有主题、字号、光标和会话会保留。旧配置中没有的选项沿用升级前的行为，只有新安装才采用 WindTerm 的默认值。其他版本写入的未知字段在保存时保留。

1. 按 `⌘,`，或选择 **Session → Preferences → Settings...**。macOS 系统菜单栏的 **Settings...** 也能打开同一窗口。
2. 在 **Appearance → Language** 中选择 **简体中文**，点击 **Apply**。窗口和 macOS 应用菜单立即切换，已经运行的 Shell 保留。点击 **Cancel** 可放弃草稿。
3. 要恢复英文，选择「外观 → 语言 → English → 应用设置」。界面语言与 Shell 的区域设置、远端程序的输出语言相互独立。

![外观设置中展开的语言菜单](images/language.png)

拖动偏好设置窗口的右下角可调整大小。窗口保持居中，两侧栏随宽度调整。主窗口空间充足时，最小尺寸为 576 × 570 点。调整大小不会应用或丢弃草稿，关闭后再次打开会恢复初始尺寸。

默认使用深色主题、13 pt 终端字体和橙色方块光标。「外观」还可以调整窗口不透明度，在 `dige-black`、`dige-black-and-white`、`dige-white` 和跟随系统之间切换。混合主题保留浅色工具栏和深色终端。展开「文本」，可在「插入符」调整光标形状和闪烁，在「字体」取消「首选主题字体」后可选择终端字体和字号。预览区可对比英文命令、数字和标点。点击「应用」保存选择，重新勾选「首选主题字体」可恢复默认字体和基础字号，保留自选值。

主题和窗口不透明度修改后立即预览，点击 **Apply** 才保存，**Cancel** 恢复原主题。其他设置在应用后生效，都不需要重新启动。

在 **Application → Local Shell...** 选择默认 Shell 和工作目录。应用启动时可以恢复上次打开的本地 Shell，也可以在主区打开最多四个指定的本地 Shell。启动设置不会自动连接远程主机。同一页的 **Restore Defaults** 把草稿恢复为默认值，点击 **Apply** 后生效。会话、默认会话设置（包括代理和换行模式）、界面语言、快捷键、AI 助手和命令输入框的选项不受影响。

**Search** 页管理终端右键菜单「在线搜索」使用的搜索引擎，选中文字后才会出现该菜单。引擎可以添加、删除、上移、下移和修改。查询网址用 `{q}` 表示搜索内容，图标由网址决定。

**Command History** 页设置保存的天数和条数，也可以清除保存在本机的历史。应用设置后立即清除超出限制的命令。没有时间记录的旧命令从升级后首次打开历史时开始计算天数。

悬停时提示“只读”的选项尚未实现，显示的是 WindTerm 的默认值。

### 工作区

- 左上「资源管理器」列出主区打开的窗格。右上「会话」可按标签、主机、分组或描述筛选已保存的连接，也能筛选本机 Shell。单击分组可以折叠或展开。默认双击关闭标签、中键重命名，可在 **设置 → 标签** 修改，也可右键重命名、复制会话或关闭标签。拖动标签可以调整顺序。指针在标签上停留 0.2 秒会切换过去，在 **设置 → 标签** 可以修改时间，填 0 关闭。关闭当前标签后回到上一个使用的标签。前十个标签带编号。正在输入框中打字、按住鼠标或打开菜单时不会切换。标签过多时先缩短宽度，仍放不下则在两端显示滚动箭头。复制会话会按相同配置启动新进程。同一会话的第二个标签显示为 `名称:2`，依此类推。后台窗格有未读输出时，标签和资源管理器中的名称变蓝，切换过去后恢复。
- 左下「文件管理器」从当前本地会话的启动目录开始浏览。双击目录进入，双击本地文件将带引号的路径插入该会话，双击远程文件则打开编辑窗口，见[远程文件管理器](#远程文件管理器)。水平滚动可查看名称、修改时间、类型、大小和权限，点击列标题排序。右键可复制名称或路径、刷新，macOS 上还能用默认编辑器打开本地文件。升序时目录排在文件前面，降序时排在后面。Unix 系统显示文件类型和权限位，Windows 显示只读状态。终端内的 `cd` 不会改变这里的目录。
- 右下「历史命令」从当前终端最近 200 行的可见回显识别常见提示符，单击条目可定位。自定义提示符可能无法识别。命令和下一条提示符都在可见区时，可点击行号旁的方框折叠或展开输出。搜索命中折叠行会自动展开。
- 「查看」可开关行号和时间戳，窄分屏会自动让出边栏空间。时间戳记录应用观察到该行内容的本机时间，不能作为远端执行日志。
- 窗口内的菜单按原版 WindTerm 2.7 排列。菜单栏的下拉菜单和各级子菜单不显示快捷键，原有快捷键仍可使用，常用组合键见下表。原版有而本应用尚未提供的功能显示为灰色。本应用自有的命令在 macOS 上从系统菜单栏打开，在 Windows 和 Linux 上附加在窗口内对应菜单的末尾。隐藏窗口内的菜单栏后，可从终端右键菜单恢复。
- 状态栏的系统名称打开语法方案菜单，选 `none` 可关闭当前窗格的高亮。其他尚未提供的方案显示为灰色。
- 右上角布局菜单可重新打开被关闭的窗格。「专注模式」可以临时改变全屏、置顶、工具栏和窗格的可见性，退出后恢复原布局。
- 右上角的图钉按钮让窗口始终显示在其他窗口前面，启用时图钉高亮，再次单击取消。它与「查看 → 窗口置顶」是同一个开关，重启应用后恢复为关闭。

![主区会话、文件管理器、命令折叠和会话树](images/session.png)

| 操作 | macOS 默认快捷键 |
|---|---|
| 新建本地终端、新建连接、选择文件夹 | `⌘T`、`⌘N`、`⌘O` |
| 左右分屏、上下分屏 | `⌘D`、`⇧⌘D` |
| 下一个窗格、切换窗格最大化 | `⌘]`、`⌘Enter` |
| 切换标签、定位前九个标签 | `Ctrl+Tab`、`⌘1` 至 `⌘9` |
| 关闭窗格、关闭整个标签页 | `⌘W`、`⇧⌘W` |
| 查找、下一个、上一个、退出查找 | `⌘F`、`Enter`、`Shift+Enter`、`Esc` |
| 在本地编辑命令、返回终端 | `⌘⌥L`、`Esc` |
| 输入框内执行、换行、浏览历史 | `Enter`、`Shift+Enter`、`↑` / `↓` |
| 打开 AI 助手 | `⌘I` |
| 采纳灰字预测、取消、切换候选 | `Tab` 或 `→`、`Esc`、`⌥↓` / `⌥↑` |
| 复制、粘贴、全选 | `⌘C`、`⌘V`、`⌘A` |
| 粘贴选中的文本 | `⇧⌘X` |
| 按上次条件查找下一个、上一个 | `⌥F3`、`⇧⌥F3` |
| 查找选中的文本、反向查找 | `⌘F3`、`⇧⌘F3` |
| 上一条、下一条命令 | `⇧⌘←`、`⇧⌘→` |
| 重新打开关闭的标签页 | `⇧⌘T` |
| 新建窗口 | `⇧⌘N` |
| 中断当前任务 | `Ctrl+C` |
| 放大、缩小、恢复默认字号 | `⌘+`、`⌘-`、`⌘0` |
| 清屏、清除回滚历史 | `⌘L`、`⇧⌘L` 或 `⌘K` |
| 选择命令、切换左侧窗格 | `Ctrl+Shift+/`、`⌘B` |
| 切换底部窗格、切换专注模式 | `⇧⌘B`、`⇧⌘F` |
| 偏好设置、键盘快捷键 | `⌘,`、`⌘/` |

拖动分隔条调整窗格大小。空间不足时只显示活动窗格，可按 `⌘]` 或使用标签栏右侧的列表切换。放大窗口后自动恢复原来的分屏。自动换行沿用同一行号，续行用 `-` 标记。

在终端右键菜单中，点击色点可高亮当前选中的单行文本。「高亮文本」可编辑当前会话中七种颜色各自对应的文本。清屏保留回滚历史，「全部清除」同时清除屏幕和回滚历史。

拖动选择文本，双击选词，三击选行。全屏程序接管鼠标时，按住 Shift 可改为本地选择。拖入本地文件会插入带引号的路径。多行粘贴或超过 4,096 字节的内容须确认后才发送给终端。

### 自定义快捷键

在 **偏好设置 → 键盘快捷键** 或 **帮助 → 键盘快捷键** 打开同一个管理页。macOS 默认按 `⌘/`，Windows 和 Linux 按 `Ctrl+Shift+Alt+/`。各平台的 `Ctrl+Shift+/` 都用于选择命令。即使取消了管理页的快捷键，仍能通过菜单打开它。

1. 在搜索框输入操作名、分类或组合键，例如「分屏」或 `Alt+F8`。「AI 助手」页的「管理快捷键」可直接筛选助手和预测操作，原来设置的按键会保留。
2. 点击操作或按键，直接按下新组合键。按 `Esc` 取消录入，按退格键或 `Delete` 取消绑定。如有冲突，先取消占用该按键的绑定，或录入其他按键。标为「备用」的按键可单独修改。
3. 修改过的行右侧有恢复按钮。「全部恢复默认」只重置快捷键。点击「应用设置」保存到本机并立即更新当前窗口。点「取消」放弃草稿。

「导出」将当前草稿中与默认值不同的绑定写入 JSON，包括取消的绑定，不包含连接、历史命令、模型地址或 API Key。「导入」以本机默认值为起点替换快捷键草稿，检查文件版本、操作名、按键和冲突。导入失败时原草稿不变。不同系统可用的按键有所不同，建议在相同系统之间迁移。

管理页控制应用操作。Windows 和 Linux 的 `Alt+F4` 由系统处理，不能重新分配。普通文字输入、`Ctrl+C` 等终端控制序列、系统保留键和输入框内的编辑按键仍由各自的环境处理。分配功能键或 `Alt` 组合键后，应用会在相应操作可用时优先处理它们。需要将这些按键发给终端程序时，可先取消对应绑定。没有灰字预测时，`Tab` 等默认预测键仍传给 Shell。

### 在本地编辑命令

按 `⌘⌥L` 或点击状态栏上方的输入框，在本地粘贴和修改命令。编辑时不需要等待服务器回显。核对左侧的目标窗格后，按 `Enter` 或点「执行」（英文界面为 **Run**，「历史」和「选项」分别为 **History** 和 **Options**）发送到该窗格并回车。和直接输入一样，内容会接在终端当前输入之后。请先确认终端正等待一条新命令。多行或超过 4,096 字节的命令须再次确认。取消会保留草稿。

- `Shift+Enter` 换行。长内容会自动折行，达到高度上限后可以滚动。`Esc` 把焦点交还终端。用快捷栏右端的 × 隐藏输入框，按 `⌘⌥L` 或从「查看」重新打开。
- 每个标签页和分屏窗格保留独立草稿。断开后仍可编辑，重新连接不会自动发送。关闭窗格或应用后丢弃草稿。
- 默认在终端按 `⌘V` 仍直接粘贴。在「选项」中勾选「终端粘贴先进入输入框」后，终端粘贴会显示输入框并追加至当前草稿末尾。输入框已聚焦时按光标或选区位置粘贴。查找、表单和批量发送栏的粘贴不变。
- 单行编辑时用 `↑` / `↓` 浏览历史，向下越过最新一条可恢复原草稿。多行编辑时用上下键移动光标。「历史」支持按关键词筛选，单击只回填，点 × 删除一条，「清空当前历史」清除当前目标在所选历史位置的记录。
- 输入框只记录由它提交的命令，无法判断服务器是否已执行成功。右下「历史命令」仍按终端回显定位输出。

### AI 助手

命令预测、拼写检查和自然语言生成都只给出建议，不会自行执行命令。历史预测和本地拼写检查不需要 API Key。在「偏好设置 → AI 助手」可分别关闭各项功能，关闭总开关后终端按键不再经过预测和助手。

#### 灰字预测

在命令行末尾输入时，匹配的历史命令以灰字显示在光标后。灰字只画在界面上，不写入终端、历史或输入缓冲。

- `Tab` 采纳全部，光标在行尾时 `→` 也可采纳，`Esc` 取消本次预测，`⌥↓` / `⌥↑` 切换候选。没有灰字和「Tab 修复」提示时，`Tab` 仍是 Shell 原生补全。
- 历史来源依次为当前会话、同一目标在本窗口中执行过的命令、命令输入框的历史和本机 Shell 的历史文件。历史没有匹配时，用终端最近 200 行输出中出现过的名称补全最后一个参数。仍没有匹配时才请求已启用的本地模型，最后请求已启用的云端模型。两种模型预测默认都关闭。
- 名称补全用于命令后的参数，至少输入两个字符，最近出现的名称优先。例如执行 `ll` 看到 `aabc` 后输入 `cat aab`，光标后显示灰色的 `c`。匹配在本机完成，不需要 Shell 集成或模型。已知工作目录的本地会话只提示实际存在的文件。含引号或反斜杠的命令行不提示。
- 用 `rm`、`rmdir`、`unlink` 删除或用 `mv` 移走的名称不再出现在名称补全中，`rm`、`cat`、`cd` 等需要该文件存在的历史命令也不再提示。`touch` 等可能重新创建它的命令仍会提示。名称在之后的输出或命令中再次出现时恢复。判断依据是终端最近的输出和执行过的命令，因此无法得知其他窗口、脚本或组合命令（如 `cd x && rm y`）删除的文件。遇到不准的提示时，按 `Esc` 取消后 `Tab` 交还给 Shell。
- 本地与 SSH、不同主机和账号的历史互不混用。本机 Shell 的历史文件只用于本地会话的匹配，不会用于 SSH，也不会作为文件上传。看起来含密码、令牌的命令不进入预测。开启命令栏的「隐私模式」后，不再记录新命令，也会暂停自动向模型请求预测和纠错。
- 密码输入、SSH 认证、Vim 等全屏程序运行时，或无法确认当前是命令行时，不显示预测。

#### 实时命令纠错

在「偏好设置 → AI 助手 → 实时命令纠错」配置。新建已加载集成脚本的 zsh 或 Bash 会话，在提示符后输入 `ps aux | grap`，停顿片刻。若当前环境没有 `grap`，会看到波浪线和 `grap → grep`。悬停可查看说明。

- **Tab 的优先级**。有灰字时仍采纳灰字。只有光标在疑似拼错的词尾、目标命令已知、没有匹配的命令前缀并显示「Tab 修复」时，普通 `Tab` 才替换该词。例如存在 `graph` 时，`grap` 的 Tab 仍由 Shell 补全。按键时 Shell 还会复查文件名前缀，若有匹配，仍尝试原生补全。检测到自定义 Tab 绑定、zsh 的自定义 `compctl` 或 Bash 的命令名补全时只提供点击替换。子命令仅在没有检测到可编程补全、较长单词漏字或相邻字母颠倒时提供 Tab 修复。若使用其他特殊补全插件，可关闭「用 Tab 修复拼写错误」，只用鼠标采纳。
- **局部修复**。在 `ps aux | grap -v PID` 中点击 `grap → grep` 即可保留其他参数和光标位置，也可以移到 `grap` 末尾，按提示修复。光标留在参数或路径上时不接管 Tab。`Esc` 忽略建议，`Enter` 提交当前输入，修复不会自动执行。
- **本地检查**。默认检查命令及常见子命令，如 `git chekout`。每次优先提示光标处的一项。忽略词典可用逗号或空格分隔。默认停顿 300 毫秒后检查，低灵敏度会跳过短词，高灵敏度允许较长单词有两处差异，额外候选只可点击。检查常用参数默认关闭，开启后会提示例如 `docker ps --al` 和 `sort -k`。只检查简单语句，跳过命令替换、重定向等复杂结构。
- **AI 语义纠错**。默认关闭。配置上方服务及模型后单独启用，输入停顿后会发送当前行，即使实时预测关闭。点击「AI 修改建议」核对原命令、修改位置和理由，再点「仅替换」改写整行。模型可以检查选项、分析管道逻辑或建议简化写法，可能误判意图。不会由 Tab 接受整行，也不会自动执行。输入变化、切换会话或取消会丢弃过期结果。
- **边界**。未确认提示符、全屏应用、隐私模式、以空格开头、疑似含凭据或超过 1024 字节的输入不检查。SSH 上需更新远端集成脚本并重新打开会话。词典按 Shell 实例缓存在当前会话的内存中，只接收命令、别名和函数的名称，不接收定义。若启用「记录所有会话输出」，原始日志也会保存携带这些名称的 OSC 7337 控制序列。旧脚本和 macOS 系统 Bash 3.2 只提供本地提示。新版脚本通过 ZLE 或支持查询绑定的 Readline（Emacs 模式）复核光标两侧内容，匹配后才会替换，不改绑 Tab。

#### 用自然语言生成命令

1. 打开「偏好设置 → AI 助手」，选择服务商，填写接口地址和所需的 API Key。点击模型输入框右侧的下拉箭头或「获取列表」选择模型，也可以手动输入模型 ID。选定模型后点击「测试连接」，再点击「应用设置」保存。
2. 在终端按 `⌘I`，或在空命令行输入前缀 `#`。前缀只在配置模型后生效，可更换为其他符号或留空关闭。以 `#` 开头输入 Shell 注释时请先关闭或更换前缀。
3. 输入需求，例如「在opt创建目录test1」，按回车生成。核对命令和说明，可以直接编辑命令、复制或重新生成。`↑` / `↓` 在需求和命令之间移动。
4. 按 `Tab` 将命令插入终端而不执行，按回车执行，按 `Esc` 关闭并返回终端。

需要多步的任务逐条显示，每一步都要单独确认。执行一步后焦点回到终端，看完结果再按 `⌘I` 继续下一步。切换标签、断开或重新连接会取消请求并关闭面板，结果不会进入其他会话。

删除、覆盖系统文件、修改权限、操作磁盘、提权、关机、结束进程和执行下载脚本等命令会显示警告，需再按一次回车才执行。无法确认终端正在等待命令时，执行和插入都需再按一次同一个键。命令行中已有内容时不会插入或执行，请先清空。结果出现后的 0.6 秒内不响应回车，避免误执行还没看到的命令。需求中没有提到提权时，会去掉模型自行添加的 `sudo`。含控制字符、不可见字符或换行的结果会被拦截。风险检测只能辅助判断，不能保证识别所有危险命令，执行前请自行核对。

#### 服务与密钥

内置 OpenAI、Anthropic (Claude)、DeepSeek、火山引擎（方舟）、通义千问、智谱 AI、Ollama 和 LM Studio 的地址，也可填写其他兼容 OpenAI Chat Completions 的地址。请求由本机直接发出，不经过中转服务，也不跟随跳转。

使用 Claude 时，在服务商中选择 **Anthropic (Claude)**，保留默认地址 `https://api.anthropic.com/v1`，填写工作区的 Anthropic API Key。点击模型下拉箭头获取并选择可用模型，也可以手动输入模型 ID。选定模型后点击「测试连接」，再点击「应用设置」。命令生成和云端预测使用 [Anthropic Messages API](https://platform.claude.com/docs/en/api/messages/create)。

使用火山引擎方舟时，选择 **Volcengine Ark**（火山引擎（方舟）），默认地址为 `https://ark.cn-beijing.volces.com/api/v3`。填写方舟 API Key，从下拉列表选择支持 Chat Completions 的模型，或手动输入方舟提供的模型 ID。通过方舟调用 DeepSeek 时也选择此服务商。点击「测试连接」验证所选模型后应用设置。

API Key 保存在 macOS 钥匙串的「WindTermPlus AI」项目中，Windows 使用凭据管理器，Linux 使用 Secret Service（如 GNOME 密钥环，需要已登录的桌面会话），不写入设置文件或日志。密钥按接口地址分别保存。更换地址后不会把旧密钥发往新地址，需要重新填写。除本机地址外，密钥只通过 HTTPS 发送。本地打包版使用临时签名，重新构建后 macOS 可能再次询问钥匙串访问权限。

#### 发送的内容

| 情况 | 发送的内容 |
|---|---|
| 默认生成命令 | 输入的需求、操作系统、Shell 名称、会话是本地还是 SSH |
| 勾选「允许使用终端上下文」 | 另含工作目录、当前输入、最近 10 条命令和退出状态。没有 Shell 集成时不含当前输入和最近命令 |
| 在面板中另外勾选附带终端输出 | 另含屏幕上最近 40 行输出，每次提问单独选择 |
| 开启 AI 语义纠错 | 当前命令行、操作系统、Shell 名称和会话类型。不附加历史、词典或屏幕输出。需要隐藏身份信息的命令会跳过 |
| 开启云端实时预测 | 停顿后发送当前命令行，已勾选终端上下文时另含上述上下文 |
| 在远程文件编辑窗口提交 AI 编辑 | 要求、文件名、选中的整行及附近代码。只在提交时发送 |
| 开启远程文件代码预测 | 停顿后发送文件名和光标附近的代码 |

发送前会隐去疑似凭据的行。命令生成和预测附带的终端上下文还会替换已知的主机名、用户名和主目录，远程文件中的这些内容则原样发送。替换依靠文本匹配，过短的名称、其他主机的地址或特殊格式的机密可能漏掉，附带输出前请先查看屏幕。SSH 会话首次生成命令时，会通过已有连接的独立通道执行一条只读命令识别系统和 Shell。

#### 编辑远程文件时使用 AI

适用于远程文件的编辑窗口（macOS 和 Linux），使用上方配置的服务和模型。AI 只修改窗口中的文本，保存到服务器仍需点击「保存」。

- **AI 编辑**。选中代码后按 `⌘K`（Linux 为 `Ctrl+K`），输入要求，例如「加上异常处理」，按回车生成。选区会扩展到整行。没有选中内容时，在空行处或当前行下方写新代码。「加注释」和「修复问题」可直接处理选中的代码。结果以红绿对比显示，按回车应用，按 `Esc` 放弃，应用后可用 `⌘Z` 撤销。
- **AI 预测**。默认关闭，在编辑窗口底部或「偏好设置 → AI 助手 → 行内预测」开启。在行尾停顿后显示灰字，可以有多行。按 `Tab` 接受，按 `Esc` 忽略，继续输入相同内容时灰字保留。没有灰字时 `Tab` 仍为缩进。停顿时长与命令预测共用「预测延迟」。请求失败后暂停 30 秒。

两者最多发送光标或选区之前 6,000 字节、之后 2,000 字节的内容，选区不超过 12,000 字节。AI 编辑的回复较长，至少等待 120 秒才算超时。疑似含凭据的行会隐去。选中或光标所在的行疑似含凭据时，AI 编辑会拒绝发送并提示行号，AI 预测会跳过。`.env`、私钥和 `.netrc` 等文件不做自动预测。识别依靠文本匹配，可能漏掉特殊格式的机密。响应速度取决于模型，自动预测建议选用较快的小模型。

#### Shell 集成

新建本地 zsh 和 bash 标签时会自动加载集成脚本，用来报告提示符、目录、退出状态和当前输入，不会修改用户的配置文件。远程主机不会自动安装。需要时在 AI 助手页复制 zsh 或 bash 脚本，放在远端的 `~/.zshrc` 或 `~/.bashrc` 末尾。升级脚本时替换旧版，重新打开 SSH 会话。

没有集成时，应用从屏幕识别常见提示符，只提供历史预测，不向模型发送实时输入。这种识别靠外观判断，提示符相似的其他程序中也可能出现历史灰字。自定义提示符可能无法识别。

已知限制：

- macOS 自带的 bash 3.2 只能识别以 `$`、`%` 或 `#` 加空格结尾的常见提示符。更新的 bash 中，提示符本身折行或调整窗口宽度后，当前行不显示预测，下一条提示符恢复。本机已验证 Bash 3.2 的提示和 Bash 5.3 的行内替换。
- 启动文件若直接覆盖 bash 的 `PROMPT_COMMAND` 或 zsh 的 `precmd_functions`，集成不会生效。前一种情况下 `PROMPT_COMMAND` 会保留为导出变量，可在启动文件中加一行 `export -n PROMPT_COMMAND`。
- 历史文件只读取主目录下的 `.zsh_history` 和 `.bash_history`，不支持自定义的 `HISTFILE`。
- 在本地标签中运行 tmux 或再手动执行 `ssh` 时，应用只能看到该程序正在运行，不提供预测，也不会插入或执行命令。请用 `⌘N` 建立 SSH 会话。
- fish 没有集成脚本，也未验证。
- Windows 的 cmd 和 PowerShell 没有集成脚本，只能识别默认提示符，并且无法判断是否有程序正在读取输入，因此执行命令始终需要再按一次回车。

### MCP 连接器

Codex 或 Claude Code 可以通过 MCP 访问已打开的本地和 SSH 终端。无需配置「AI 助手」的模型或 API Key。MCP 默认关闭，同一用户一次只能在一个窗口中启用。此页操作立即生效，关闭设置窗口不会撤销授权。

1. 把应用放在准备长期使用的位置。按 `⌘,` 打开 **MCP Connectors**（MCP 连接器），勾选 **Enable MCP for this window**（为此窗口启用 MCP）。
2. 在 Codex 或 Claude Code 旁点击 **Connect**（连接）。这会调用相应的 `codex` 或 `claude` 命令，在当前用户的 MCP 配置中添加名为 `windtermplus` 的 stdio 服务。**Configured** 表示已写入配置。若提示缺少命令行工具，安装客户端 CLI 后点击 **Refresh**（刷新）。也可用 **Copy JSON**（复制 JSON）取得供其他兼容客户端使用的配置。
3. 启动或重启对应客户端。看到 **Connected** 后，让客户端调用 `list_sessions`。第一次返回空列表是正常的。核对返回的 `connection_id` 与 **Session Access**（会话权限）中客户端名称旁的编号。名称只是标签，请勿授权来源不明的连接。
4. 为要共享的终端选择 **Read only**（只读）或 **Confirm each run**（逐次确认执行）。选择后关闭设置窗口。例如，可以让客户端“列出已授权的会话，读取指定终端最近 20 行，解释报错”。执行命令时，先核对请求窗口中的连接编号、会话编号、目标和完整命令。如果命令较长，请滚动到末尾。点击 **Run Once**（执行一次）提交命令。回车不会批准。请求超过 45 秒、输入发生变化或会话断开后失效。
5. 单个终端可改回 **No access**（无权限）。**Revoke All**（全部撤销）清除所选连接的全部权限。取消勾选或关闭应用窗口，会断开所有客户端并清除权限。重新打开应用后，先启用服务，再重启客户端并重新授权。**Disconnect**（断开）还会从客户端移除由当前应用路径注册的配置。移动应用前请先断开，以免留下旧路径。

| 工具 | 可见范围 |
|---|---|
| `list_sessions` | 本连接编号、获授权的会话编号、类型和权限。不会列出保存的连接或主机名 |
| `read_terminal` | 读取已完成的屏幕行，默认 40 行，最多 100 行。排除光标所在行和全屏程序 |
| `get_working_directory` | Shell 集成报告的最近目录，未收到目录信息时返回错误 |
| `execute_command` | 仅允许在识别到空命令行时请求发送一条命令。成功表示已发送，执行结果需另行读取 |

客户端启动同一可执行文件的 `--mcp-stdio` 模式，使用本机套接字或 Windows 命名管道，不监听网络端口。终端重新连接或客户端进程退出后，旧权限不再适用。MCP 不提供读取凭据库或 SFTP 文件的工具。即使只读也能看到授权前的近期输出，客户端可能将结果发送给它使用的模型。应用会尝试遮盖常见凭据、用户名和主机名，无法识别所有敏感内容。请只共享适合提供给该客户端的终端。

「最近操作」仅在内存中保留最近 32 次请求的时间、连接编号、工具、会话编号和结果，不记录命令正文和输出。Shell 自身的历史和手动启用的会话日志仍按原设置工作。

### 批量发送与断开

底部「发送」支持文本和 UTF-8 文本的十六进制表示。可选目标窗格、逐行或逐字符、计数和间隔。绿色三角形按输入内容发送，不会额外追加回车。多行、超长、重复或逐字符发送先展示确认窗口。换行可能执行命令。红色方块可停止发送，切换目标会话或关闭发送栏也会停止。

从工具栏断开会话会结束当前进程并保留标签和回滚内容。会话退出后标签变红，终端上方显示提示条，悬停可查看退出状态。按 `Enter`，或点击工具栏的重新连接按钮启动新进程。关闭提示条不影响重新连接。关闭仍在运行的会话会提示确认。有会话在运行时退出应用也会询问，默认选择 **No**（否），选择后回到原来打开的窗口，已填写的内容保留。勾选 **Don't show this message again**（不再显示此消息）并选择 **Yes**（是）后不再询问，可在偏好设置中重新勾选 **Show close window confirmation dialog**（显示关闭窗口确认对话框）恢复。请先在 Shell 或编辑器中保存工作。

## SSH 服务器资源

在 SSH 窗格底部点击 Sysmon 旁的 **Resources**（中文界面为「服务器资源」），左栏会切换到当前窗格的监控面板。按 ⌘B 隐藏或恢复面板，点击 × 恢复原侧栏。隐藏工具栏时先恢复工具栏。底栏默认显示，若看不到，在该连接的 **Property** 中打开 **Sysmon**（中文界面为「会话信息」）并重新连接。每个 SSH 窗格独立开关，只有面板可见时才会发起采样。首次采样后约两秒显示 CPU 和网速，选择网卡可切换流量曲线。SSH 耗时包含启动采样客户端和远端执行时间。

每个 SSH 终端使用独立的临时 OpenSSH 控制套接字，覆盖该连接的 ControlMaster、ControlPath 和 ControlPersist 配置。采样通过同一连接的独立通道读取 Linux 的 /proc，需要 sh 和 awk。进程列表使用 procps 的 ps，按进程生命周期平均 CPU 排序，仅显示短名称。服务器限制多通道或不提供相关命令时可能无法采样。无需安装代理或再次输入密码。

## SSH 和 SFTP

1. 按 `⌘N` 新建会话，在 **SSH → Session → Host** 填写主机名、SSH 别名、IPv4 或 IPv6 地址。支持 `用户@主机`，端口单独填写。标签、分组、描述和身份文件可留空。只传输文件时，打开 **SFTP → Open SFTP only**。主区地址栏也接受 `用户@主机`，回车先打开会话窗口核对参数。地址栏的下拉列表依次列出已打开的会话、最近关闭的会话、已保存的连接和本机 Shell。
2. 选择“连接”后，如果没有填写用户名或私钥，会弹出“登录”窗口。没有用户名时必须填写，然后输入密码或选择私钥文件。密码留空则使用 SSH 代理或 SSH 配置。确认后将配置放入侧边栏并启动系统客户端，配置完全相同的会话不会重复保存。取消则返回新建会话窗口。选择“保存”只保存，不连接。点击保存的条目按所选协议打开，右键可选择其他协议或编辑、删除。
3. 密码只用于本次连接，不写入设置、命令行参数或日志。只有系统 OpenSSH 询问该用户在该主机上的密码时，应用才会提交一次。通过跳板机或代理命令连接时不会自动提交，以免中间主机伪造密码提示，请在终端中输入。填写密码后，本次连接会启用密码认证并优先尝试，覆盖 SSH 配置中的 PasswordAuthentication 和 PreferredAuthentications。密码错误、需要验证码或私钥口令，或者两分钟内没有出现密码提示时，请在终端中输入。
4. 首次连接时，在终端中核对主机指纹。系统 OpenSSH 处理已知主机、代理、密钥和密码提示。请通过可信渠道核对意外的指纹变化。
5. macOS 和 Linux 上，启用 SFTP 后，左下「文件管理器」会在 SSH 登录成功后复用当前连接，自动列出 SFTP 起始目录。双击目录可进入，终端里的 `cd` 不会改变文件列表。Windows 或无法复用连接时，面板保留“打开 SFTP”入口。也可在 SSH 窗格的右键菜单中选择“打开 SFTP”，为同一主机另开文件传输会话。SFTP 可能再次请求认证。它是独立连接，初始目录可能与正在使用的 SSH Shell 不同。

![新建会话窗口中的 SSH 参数、分组、描述和 SFTP 开关](images/connection.png)

拖动 **New Session** 右下角可以调整大小。初始尺寸和拖动下限都为 640 × 636 点。主窗口空间不足时，左右两栏可以分别滚动。点击左上角的绿色按钮可放大或还原。进入默认设置再返回时保留当前草稿和窗口大小，关闭后再次新建会话会恢复初始大小。拉宽时，导航树与表单按 1:2 分配宽度。

导航树获得焦点后，用 `↑` / `↓` 换页，首尾相接，用 `←` / `→` 折叠和展开分组。`Tab` 依次经过导航树、表单和底部按钮。在单行输入框中按 `Enter` 等同于点击「连接」或「保存」，按 `Esc` 取消。下拉列表展开时，方向键、`Enter` 和 `Esc` 只作用于列表。灰色条目是原版提供但当前版本不支持的选项，不能选中。

### 远程文件管理器

在已登录的 SSH 会话中，右键点击 **Filer** 的空白区域，可在当前目录中新建文件、目录和符号链接，上传本地文件，复制目录路径或查看目录属性。点击文件或目录后，右键菜单还提供删除、重命名、移动、下载和所选项的属性。移动时填写目标目录，文件名保持不变。复制路径到终端只插入带引号的路径，不会自动执行。

快捷键仅在远程文件列表或其右键菜单获得焦点时生效，菜单不显示键位。macOS 使用下表中的组合键。Linux 用 `Ctrl+Shift` 代替 `⌘`，用 `Ctrl+Shift+Alt` 代替 `⇧⌘`。

| 操作 | 快捷键 |
|---|---|
| 预览选中的文件 | `空格` |
| 刷新、删除、重命名、移动到 | `F5`、`Delete`、`F2`、`F6` |
| 下载、上传到当前目录 | `F3`、`F4` |
| 新建目录、新建文件、新建符号链接 | `⇧⌘N`、`⌘N`、`⌘L` |
| 复制目录路径到终端、查看属性 | `F7`、`Alt+Enter` |

双击远程文件会打开编辑窗口，修改后点击「保存」或按 `⌘S`（Linux 为 `Ctrl+S`）写回服务器。选中文件后按空格以只读方式预览，再按空格或 `Esc` 关闭。两个窗口左侧都显示行号，自动换行的长行只编一个号，光标所在行会高亮，缩进的代码块左侧有竖线标出层级。Python、Shell、YAML、TOML、Nginx、Dockerfile 等文件按文件名、扩展名或首行识别类型并着色，Markdown 中标明语言的代码块按该语言着色。无法识别的类型和超过 2,000 字节的行显示为普通文本。只支持 UTF-8 文本，超过 512 KB 的文件只显示开头部分，不能编辑。关闭窗口或退出应用时，未保存的更改须选择保存或放弃。

保存时直接写入原文件，保留所有者、权限和换行符，编辑符号链接会修改它指向的文件。如果文件打开后在服务器上被改动，首次保存会提示并停止，再次保存才会覆盖。写入过程中连接中断可能留下不完整的文件，此时编辑窗口仍保留全部内容。

上传和下载确认后通过当前 SSH 连接在后台执行，不覆盖同名目标。一次可上传一个本地普通文件，不能上传符号链接。下载目录时包含隐藏项，遇到符号链接或特殊文件会停止。下载完整后才会在选定的目录中显示文件或文件夹。下载期间仍在变大的文件（如日志）只保存开始时的内容。新传输的文件仅允许当前用户读写。

在「属性」中输入三位或四位八进制数（例如 `640` 或 `0755`），点击「应用权限」即可更改普通文件或目录的权限。远端账户需要能打开目标且有权修改权限。符号链接的属性会显示链接目标，不能在这里修改目标权限。

删除目录会同时删除其中的全部内容，包括隐藏项，确认后无法撤销。删除符号链接会保留链接目标。

### 高级设置

在右侧会话树中右键点击已保存的连接，选择 **Property** 或按 `⌥Return` 编辑配置。点击 **Label** 右侧的图标打开选择器。点击 **Save** 写入，**Cancel** 放弃。**Session → Preferences → Session Settings...** 仅在当前连接能唯一匹配已保存的配置时可用。

选择器提供 320 个内置图标。左侧可切换分类，顶部可用中英文名称在当前分类中搜索，例如输入 `K8s`、`堡垒` 或 `PROD`。右键点击图标可收藏或取消收藏。最近使用保留最后选过的 20 个图标。

点击「导入图标」将 PNG 或静态 SVG 加入「自定义」，再点击图标应用到会话。单个文件最大 1 MiB，PNG 宽高均不超过 2048 像素。SVG 请使用独立矢量路径，不含文字、脚本、外部图片、滤镜或引用元素。最多保存 128 个自定义图标，相同图像会去重。图标库与会话草稿分开保存，取消会话编辑不会撤销导入、收藏或最近使用记录。迁移配置时，请同时复制 `settings.json` 同目录的 `session-icons.json`，其中包含图标名称、32 × 32 像素副本、收藏和最近使用记录。

右键菜单的 **Open** 可以选择 SSH 或 SFTP，**Duplicate** 生成可编辑的副本，**Move To...** 定位到分组输入框。保存后副本或新分组才会写入配置。**Remove** 会要求确认，**Import** 暂不可用。

在 **SSH → Authentication** 可分别填写 macOS、Linux 和 Windows 的身份文件路径。应用只在所在系统的标签中显示文件选择按钮，连接时使用该标签中的路径。其他平台的路径可以直接输入或粘贴。**View** 查看三个路径，**Clear** 确认后只清空当前草稿的路径，磁盘文件保持不变。取消勾选认证方式会通知 OpenSSH 禁用对应方式。勾选时仍遵循系统客户端的支持情况和已有 SSH 配置。主机指纹由系统 OpenSSH 核验。

![已保存会话的认证页，使用示例文件路径](images/authentication.png)

**Edit Default Settings...** 和 **Session → Preferences → Default Session Settings...** 用于修改新会话模板。从编辑窗口进入后，返回时保留原有草稿。模板可保存身份文件路径、跳板机别名、连接和终端选项，不会复制正在编辑的主机、账号、标签或分组。本地 Shell 的启动目录位于 **Shell → Process**。

**Connection** 的 TCP 保活、保活间隔和超时默认继承 OpenSSH 的配置。修改前界面上的勾选状态和秒数仅作示例。右键点击对应开关或数值可恢复继承。**Proxy** 列出原版的七种类型，目前只能选择不使用代理或单个 SSH 跳板机，其余跳板机输入框为只读。下拉列表提供未填写用户名且使用默认端口的已保存主机，其他主机请在 SSH 配置中定义别名后填写。**Agent** 控制是否使用身份代理。在 **SFTP** 勾选保留文件修改时间会启用系统客户端的 `-p` 参数，同时保留访问时间和文件权限。

macOS 上收到响铃时会播放系统提示音，并让窗格闪烁。终端的响铃提示、自动换行、换行模式、方向键、退格键与删除键、回滚和选词可单独设置。自定义选词分隔符时仍保留空格和制表符边界。数字小键盘的应用模式仍为只读。悬停可查看说明。

- **SSH → Authentication** 下的 **Execute command after authentication** 接受一行远端 POSIX Shell 命令。留空时沿用默认登录流程。填写后，OpenSSH 在认证成功后申请交互终端，按 **Delay** 指定的秒数等待，执行命令，再启动登录 Shell。延迟默认为 1 秒，可设为 0。此命令不发往本地终端或 SFTP。命令会出现在进程参数中，保存后以明文写入配置，请勿输入口令、令牌等敏感信息。
- **SSH → X11** 默认继承系统 SSH 配置。悬停可查看当前状态。点击 **No X display** 明确关闭转发并显示 **Session override**，点击 **External X display** 请求非受信任的 X11 转发。可填写显示地址，例如 `:0.0`，留空则沿用环境变量 `DISPLAY`。右键点击对应选项可恢复继承。需自行运行外部 X 服务器，应用不提供内置 X 服务器。
- **Ciphers**、**Key Exchange**、**MAC Hashes** 和 **Public Keys** 可以用箭头调整列表显示顺序。右键点击箭头恢复默认排列。实际协商沿用系统 OpenSSH 策略。
- **X/Y/Z Modem** 可保存首选协议、上传和下载目录、各协议的命令以及 X/Y 的包大小。勾选记住选项后，重新打开此页会定位到首选协议。预设不会执行命令或自动传输，文件收发仍使用 SFTP。

#### 终端输出日志

**Terminal → Logging** 默认为 **Log nothing**，不会写入会话日志。选 **Log printable output** 会滤掉终端控制序列，按行写入文本。选 **Log all session output** 会原样写入输出字节，包括控制序列。日志不单独记录按键，但回显的输入和程序输出可能含有敏感信息。请只在受信任的目录中保存。开启日志时，无法打开目标文件会阻止本次会话启动，写入过程中遇到错误则停止记录并提示。

文件名可以使用绝对路径、`~/` 开头的路径或单个文件名。单个文件名写入 `~/WindTermPlus/logs/`。默认模板 `%n_%Y-%m-%d_%H-%M-%S.log` 中的 `%n` 表示经过文件名清理的会话名。可打印输出的内容格式必须包含一个表示正文的 `%v`，例如 `[%H:%M:%S] %v`。手工输入时使用 `%%` 表示百分号。通过文件选择器指定的路径会自动转义百分号，文件名中的 `%Y` 等字符保持原样。

默认只创建新文件。多个同名会话在同一秒启动时，默认模板会在扩展名前依次加上 `-1`、`-2` 等后缀。自定义路径和模板遇到同名文件时仍会报错。**Append log file** 追加到已有文件，**Overwrite log file** 在首次写入有效输出时清空原文件。右键点击这两项可以恢复仅创建新文件。大小上限按 MiB 计算，追加时包括原有内容，0 表示不限。达到上限后停止记录。正常退出应用时会等待已排队的日志写完，所有会话合计最多等待 2 秒。磁盘长时间无响应或强制退出时，末尾内容仍可能缺失。

在 `sftp>` 提示符出现后，可直接输入 `ls`、`pwd`、`cd`、`lpwd`、`lcd`、`put`、`get`、`bye` 等命令，也可以通过文件管理器或右键菜单填写上传和下载表单。拖入一个本地文件会打开上传表单。表单会插入命令，核对路径后按回车执行。请留意同名文件可能被覆盖。

当前 Rust 版使用系统 OpenSSH 和 SFTP 客户端。Telnet、裸 TCP 和串口设置页仅供预览，不能连接。macOS 和 Linux 上的「文件管理器」可复用已登录的 SSH 连接浏览远程目录，详见[远程文件管理器](#远程文件管理器)。独立 SFTP 会话仍可使用 `sftp>` 命令。状态栏的「锁屏」显示当前系统的锁屏快捷键，「隧道」入口打开新建会话窗口，可填写跳板机别名，端口转发请写入系统 SSH 配置。**Sysmon** 显示当前终端尺寸和回滚信息，默认开启，可在会话设置中关闭。

### 本地数据

偏好设置（含 AI 服务地址和模型，不含 API Key）和保存的连接（包括从新建会话窗口连接的会话）写入 `~/Library/Application Support/WindTermPlus/settings.json`，Windows 为 `%APPDATA%\WindTermPlus\settings.json`，Linux 为 `~/.config/WindTermPlus/settings.json`。便携版写入程序旁的 `data/`，API Key 仍保存在系统凭据存储中。应用记录主机、用户名、端口、协议、显示名称、分组、描述及可选身份文件路径。配置为明文 JSON，请勿在描述等字段中填写凭据。应用通过同目录的 `settings.lock` 防止同时写入，并原子替换配置。在 macOS 和 Linux 上，配置文件仅当前用户可读写，Windows 沿用所在目录的权限。命令栏只更新本次更改的选项。损坏的配置会触发提示，本次运行不会覆盖原文件。

命令历史默认仅保留在当前窗口的内存中。远程历史按协议、主机或别名、用户名和端口区分，使用连接中填写的值。本地按 Shell 选项区分。每个历史位置默认合计保留最近 10,000 条、30 天。从旧版本升级时为 1,000 条、不限天数，可在「偏好设置 → 命令历史」修改。历史文件超过 32 MB 时丢弃最早的命令。同一目标的相同命令只保留最新一条。超过 16 KiB 的命令可发送但不记入历史。

在「选项」中主动选择「保存到本机（明文）」后，命令及上述目标信息写入设置文件旁的 `command-history.json`，macOS 和 Linux 上仅当前用户可读写。多个窗口同时写入时，应用通过同目录的 `command-history.lock` 避免覆盖，未能写入会显示提示。切换位置不会迁移或删除已有记录。如需删除本机历史，可在该位置清空对应目标的历史，或在「偏好设置 → 命令历史」清除全部。开启「隐私模式」可暂停记录新命令。输入框不会识别命令中的密码、令牌等敏感信息，请勿在此填写凭据，登录时请使用「登录」窗口或终端中的交互提示。

应用不读取原版 WindTerm 的会话库。登录密码可在「登录」窗口或终端中输入，应用不保存。密钥口令在终端中输入。终端输出日志默认关闭，主动开启后会在本地记录输出，包括回显内容。启用历史预测时会在内存中读取本机 Shell 的历史文件，不会修改。Shell 的历史记录和 OpenSSH 的已知主机仍由相应工具管理，钥匙串中只读写应用自己的 API Key。终端的 OSC 52 剪贴板访问默认关闭。

## 发布新版本

推送 `v` 开头的标签后，[发布工作流](../.github/workflows/release.yml)构建 macOS（Apple Silicon 和 Intel）、Windows 和 Linux 安装包，连同源码包和 `SHA256SUMS` 发布到 GitHub Releases。改动打包文件的 PR 只构建和检查安装包，不发布。

1. 更新 `Cargo.toml` 和 `Cargo.lock` 中的版本号，并在 [CHANGELOG.md](../CHANGELOG.md) 中将「Unreleased」的内容移到 `## [版本号] - 日期` 下。运行 `./scripts/release-notes.sh 版本号` 预览发布说明。
2. 合并到 `main` 并确认 CI 通过，再给该提交打标签并推送，例如 `git tag -a v0.1.0 -m "WindTermPlus 0.1.0"` 和 `git push origin v0.1.0`。标签须与 `Cargo.toml` 的版本一致，且位于 `main` 上，否则工作流会停止。

## 验证真实会话

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --locked --release
python3 -B -m unittest discover -s tests -v
```

默认 Rust 测试会启动临时 PTY，检查中英文、ANSI、组合字符、光标、尺寸更新、回滚、Ctrl+C、分屏和输入隔离。macOS 上还运行系统 Vim、Bash、OpenSSH 配置解析和本地 SFTP 子系统测试。

AI 功能的测试使用本机模拟服务、临时配置和内存中的示例密钥，不访问真实服务。默认测试和下方 SSH 集成测试都不访问钥匙串。单独的系统凭据库测试会写入一条示例值，读回后立即删除。

[GitHub Actions](../.github/workflows/ci.yml) 在 PR 和 `main` 更新时运行格式检查和 Python 测试，在 Linux、macOS、Windows 上运行 Clippy，并在 Linux 和 macOS 上运行全部默认 Rust 测试。Windows 只运行名称含 `windows_` 且不依赖 Unix 程序的测试。需要 sshd、系统凭据库或桌面窗口的检查仍在本机运行。

Linux 上可运行同一组命令。Windows 上依赖 `/bin/sh`、bash 或 zsh 的测试会失败，尚未改造。终端输入输出由名称以 `windows_` 开头的测试检查，需要在真实的 Windows 10 1809 或更高版本上运行，Wine 的伪控制台不完整。

以下 macOS 集成测试需要可用的 `/usr/sbin/sshd`、`/usr/bin/ssh-keygen` 和普通用户身份。每个临时服务只接受一个 `127.0.0.1` 连接，在独立目录创建测试密钥并固定主机公钥，随后删除。它们检查 SSH 远端 PTY、错误主机密钥拒绝、登录后启动命令、带认证的 SFTP 文件往返和远端目录列表，远程文件管理器的菜单、快捷键、文件操作和权限修改，SSH 会话的命令预测、系统识别和历史隔离，以及 MCP 授权后的 SSH 命令确认和输出读取，无需开启系统“远程登录”。

```bash
cargo test --locked --lib -- --ignored --skip a_sample_key_makes_a_round_trip_through_the_system_store
```

在已登录的 macOS 桌面上运行以下示例，程序会打开原生窗口、驱动隔离 Shell 并自动退出。手动检查 `target/desktop-check/` 中的截图。示例使用临时用户目录，示例主机不会发起网络连接。

```bash
cargo run --locked --example desktop -- commands
cargo run --locked --example desktop -- reference
cargo run --locked --example desktop -- dark
cargo run --locked --example desktop -- light
cargo run --locked --example desktop -- error
cargo run --locked --example desktop -- denied
cargo run --locked --example desktop -- demo
for scenario in terminal-menu terminal-menu-light shortcuts shortcuts-light shortcuts-compact ai ai-light correction correction-light correction-compact auth edit defaults advanced protocols protocols-light settings localized compact white mixed buttons buttons-light chrome chrome-light engines engines-light fonts fonts-light settings-light settings-zh states states-light; do
    cargo run --locked --example desktop -- "$scenario" || break
done
```

`correction`、`correction-light` 和 `correction-compact` 通过本机模拟模型检查深色、浅色和小窗口下的波浪线、Tab 修复、参数提醒及 AI 预览。macOS 可设置 `WINDTERM_TEST_BASH` 为新版 Bash 的绝对路径，再运行 `cargo test --locked --lib bash_correction` 验证 Readline。

`commands` 检查命令输入、回填前的历史列表、筛选、选项和多行确认。`reference` 在 1160 × 740 的客户区模拟键盘和鼠标操作，检查启动、会话树、命令折叠、查找、发送、菜单、专注模式和会话表单。`dark` 覆盖分屏、粘贴确认、窄窗口连续分屏和放大恢复，`light` 覆盖浅色设置、帮助、分屏和窄窗口命令历史。`error` 和 `denied` 分别使用无效目录和临时无访问权限目录。`demo` 用本地 Shell 和只读 Vim 验证分屏布局。

`shortcuts` 在临时配置下检查按键录入、冲突提示、应用后重新打开、按键筛选和空结果。`shortcuts-light` 与 `shortcuts-compact` 分别检查浅色和小窗口下的管理页，截图文件名以 `keys-` 开头。

`ai` 和 `ai-light` 用本机模拟服务检查灰字预测、命令生成、插入、高风险确认和 AI 助手设置页。`auth`、`edit`、`defaults` 分别覆盖新建、编辑、默认会话及图标选择。`advanced` 检查 SSH 侧栏的 21 项，`protocols` 检查其他协议页，`settings`、`settings-light` 和 `settings-zh` 分别以深色、浅色和中文遍历 22 个偏好设置页面，`states` 和 `states-light` 检查下拉菜单、搜索引擎编辑窗口和调整大小。`localized` 切换英文和简体中文，`compact` 覆盖 650 × 440 的小窗口。`white` 和 `mixed` 检查浅色和混合主题。示例使用临时配置和示例数据，退出后清理配置。

### 界面像素核对

在 1× 和 2× 的显示器上分别运行桌面示例，用 `WINDTERM_PLUS_TEST_POSITION="x,y"` 指定窗口的起始位置，按截图的原始尺寸逐通道比较。先对齐主题、活动标签、焦点和会话标记，再核对圆角。记录截图的色彩配置和是否包含原生窗口阴影。Display P3 与 sRGB 下的蓝色按钮需要转换到同一色彩空间后再比较。原生窗口单独截取时，边缘含透明像素，整窗实拍则包含后方界面的颜色。比较这两类截图时要单独记录透明区域。身份文件一律使用示例路径。

- `pages-new`、`pages-default` 和 `pages-edit` 依次打开三种会话窗口中每个协议的每一页，`pages-states` 覆盖下拉列表、悬停、焦点、折叠和拖动缩放等状态。场景名加 `-light` 切换到浅色主题。设置 `WINDTERM_PLUS_TEST_POSITION=x,y` 可把窗口放到另一台显示器，设置 `DESKTOP_LANG=zh` 可截取中文界面。多个场景同时启动时可能漏掉首次点击，截图后先核对活动标签。
- `edit-auth.png` 和 `edit-auth-active.png` 分别在主区为空和打开本地标签时展示同一张属性页。检查按钮边框、渐变、快捷键下划线以及四个角的透色。
- `icon-picker.png` 展示图标面板。核对分类、搜索框、导入按钮和选中状态。使用 `DESKTOP_LANG=zh DESKTOP_THEME=light cargo run --locked --example desktop -- edit` 检查中文浅色界面。
- `protocols` 和 `protocols-light` 在 Shell → Process 页分别保存 `v-process.png`、`white-process.png`。核对空环境变量表的分栏线、加号以及禁用的减号和修改按钮。
- `engines` 和 `engines-light` 分别在深色和浅色主题下打开搜索引擎列表，依次选中六行，再回到首行。初始画面为 `engines.png` 和 `white-engines.png`。切换后的文件名以 `engine-0.png` 至 `engine-5.png` 表示选中行，浅色文件带 `white-` 前缀。核对表头渐变、图标的半透明边缘、网址中的双斜杠和省略号。此示例不会发送搜索请求。
- `fonts` 和 `fonts-light` 在 Authentication 页的身份文件框中依次输入一短一长两个示例路径，分别保存获得焦点（`path-focus.png`、`path-long-focus.png`）和失去焦点（`path.png`、`path-long.png`）的画面。`terminal-text.png` 在终端打印中文、框线、字母和数字，`terminal-symbols.png` 打印表情、阿拉伯文、组合符号、箭头和全角字符。核对文字起点、光标、滚动位置和字形。
- `buttons` 和 `buttons-light` 分别在深色和浅色主题下悬停标题栏按钮，再按住「取消」和「编辑默认设置」并移到按钮外松开。检查关闭与缩放图标、悬停渐变、按下时的实色和松开后保留的焦点边框。随后核对勾选认证方式、切换平台、点击路径输入框和返回 macOS 时的导航选中行、文件选择按钮与输入框描边。
- `chrome` 和 `chrome-light` 依次保存新建会话窗口的活动、失焦和窗口按钮按下状态，以及「连接」和偏好设置「关闭」的普通、悬停、按下状态。文件名以 `chrome-` 或 `white-chrome-` 开头。原版截图用 `screencapture -l` 保留阴影，再合成到 `chrome-workbench.png` 上比较。加 `-o` 的截图不含阴影、内描边和外轮廓，只适合核对窗口内部。
- `white-general.png`、`white-bell.png` 和 `white-ssh.png` 分别用于检查浅色主题的开关、单选框和展开箭头。`white-logging.png`、`white-ciphers.png` 和 `white-x11.png` 用于核对禁用控件、列表选中行和边缘灰度。`white-preferences-resized.png` 和 `white-resized.png` 展示拖动偏好设置和新建会话窗口右下角后的结果。

应用内嵌 [Roboto Mono Regular 2.002](https://github.com/google/fonts/tree/5338537ef835a3d9ccf8faf386399f13a30605e2/apache/robotomono)（© 2015 Google Inc.），[Apache License 2.0](../assets/fonts/LICENSE.txt) 随 macOS 应用一同打包。在 macOS 上，单行文字通过 Core Text 按原版的规则栅格化：以名义字号绘制再放大，字形按设备像素的几分之一定位。界面文字按字体中每个字形的前进宽度排版，连字符和小写 `f` 比其他 ASCII 字形多一个字体单位。输入法预编辑仍由 egui 处理。新建窗口标题使用系统标题字体。

Core Graphics 按字号的 3% 划分像素内的位置。12 到 16.6 设备像素的文字有 3 个位置，到 33.3 为止有 2 个，更大的只有 1 个。原版的 Qt 在字体第一次绘制时确定位置数，之后换到其他倍率的显示器也不再改变。因此在 1× 显示器上启动和从 2× 显示器移过来的窗口，字形边缘略有不同，应用按同样的规则处理。换显示器时只重建字形图像，旧纹理随即释放。比较截图前先确认两边的文字首次绘制在同一倍率的显示器上。

字体缺少的字符依次由 Fira Code、系统界面字体及其回退列表补全。[FiraCode-Symbols.ttf](../assets/fonts/FiraCode-Symbols.ttf) 由 [symbol_font.py](../tools/symbol_font.py) 从原版附带的 Fira Code Retina 1.205 中提取，只含 Roboto Mono 没有的箭头、数学符号等字符，Windows 和 Linux 也使用，许可见 [FiraCode-OFL.txt](../assets/fonts/FiraCode-OFL.txt)。字母与组合符号先合成为一个字符。阿拉伯文、希伯来文、泰文、天城文和表情按整段交给 Core Text 排版，表情保留彩色，不随文字颜色变化。含有应用图标字体或控制字符的文字仍由 egui 绘制。自动换行的文字和多行编辑框遇到组合符号、复杂文字或表情时同样如此，使光标与文字对齐。

终端和发送窗口默认使用另一份字体。[RobotoMono-Terminal.ttf](../assets/fonts/RobotoMono-Terminal.ttf) 由 [terminal_font.py](../tools/terminal_font.py) 从原版附带的 RobotoMono Nerd Font（Roboto Mono 3.000，Nerd Fonts 3.3.0）中提取，包含内嵌常规字体的全部字符、框线和方块字符，以及几个常见提示符用到的括号，不含图标。许可见 [NerdFonts-LICENSE.txt](../assets/fonts/NerdFonts-LICENSE.txt)。终端始终按固定列宽定位。

另有四款内置的英文等宽字体，均使用 SIL Open Font License 1.1，无需在系统中安装。切换后，终端和发送窗口使用所选字体，菜单和标签页保持原样。新字体由 egui 绘制，缺字时先回退到默认终端字体，再使用原有的符号和系统字体。

| 字体来源 | 随包许可 |
|---|---|
| [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono/tree/v2.304) | [JetBrainsMono-OFL.txt](../assets/fonts/JetBrainsMono-OFL.txt) |
| [IBM Plex Mono](https://github.com/google/fonts/tree/d50d12f162efc7bde4ce60f64b03949c56c9f317/ofl/ibmplexmono) | [IBMPlexMono-OFL.txt](../assets/fonts/IBMPlexMono-OFL.txt) |
| [Source Code Pro](https://github.com/adobe-fonts/source-code-pro/tree/release) | [SourceCodePro-OFL.txt](../assets/fonts/SourceCodePro-OFL.txt) |
| [Space Mono](https://github.com/google/fonts/tree/d50d12f162efc7bde4ce60f64b03949c56c9f317/ofl/spacemono) | [SpaceMono-OFL.txt](../assets/fonts/SpaceMono-OFL.txt) |

单行输入框由 [line_edit.rs](../app/ui/line_edit.rs) 按 `QLineEdit` 的规则滚动、绘制选区和光标，编辑、剪贴板和输入法仍由 egui 负责。

[图标资源](../assets/icons/)和[圆角资源](../assets/ui/)按原版在隔离测试环境中的渲染结果校准。文件名中的尺寸为设备像素。`.a8` 按行保存覆盖率，`.ga8` 按像素保存预乘灰度和透明度。复选框、单选框与开关、工具栏和标记的排列见 [icons.rs](../app/ui/icons.rs)、[choice.rs](../app/ui/icons/choice.rs) 和 [toolbar.rs](../app/ui/icons/toolbar.rs)。预设图标使用保存预乘样本的透明 PNG，不能按普通透明图重新导出。窗口按钮使用预乘透明度的 RGBA。[窗口边框](../app/ui/dialogs/panel/frame.rs)按明暗主题、焦点和倍率分别保存圆角蒙版 `frame-*.a8`、预乘颜色 `frame-*.rgba` 和边线色样 `frame-*.rgb`。四个方向的圆角独立合成，轮廓外保留工作区背景。深色编辑页的 Save 与 Connect、Apply 共用默认按钮描边，原始 RGB 值为 (90, 158, 230)。窗口统一应用显示器色彩配置。请在[像素对照](#离线像素对照)时区分原始数值与转换结果。`rim-*.a8` 先保存圆角内侧的描边，再保存外侧的深色轮廓。窗口阴影按活动窗口、属性页和失焦窗口三组参数计算，只绘制在应用的客户区内。按钮根据宽度拉伸渐变中段，两端保持原有曲线。不同系统版本、缩放倍率和背后窗口内容仍可能影响最终颜色。

原版在 1× 屏上有几套略有差别的图标，应用按相同规则选用：

- 会话树、资源管理器和标签栏使用 `tree-16.png`。图标面板和属性页使用边缘较软的另一套，由 `markers-12.a8` 和 `presets-16.png` 提供。
- 图标在 2× 屏上画过之后，窗口移到 1× 屏时沿用缩小后的形态。工具栏图标取 `tools-16.a8` 中的第一套 1× 样本，图标面板取 `picker-16.png`。
- 只在 1× 屏上画过的工具栏图标取第二套 1× 样本。新建、断开、重新连接和同步的横线较软，其余图标只在个别边缘像素上相差一级。
- 表格下方的加号和减号在 1× 屏上首次绘制时占满 16 像素，从 2× 屏移过来时通常缩小为 8 像素。浅色主题的非空表格仍使用 16 像素图标。

两张 16 像素图集都按图标面板的顺序每行排十枚，保存预乘样本。绘制历史按图标和明暗主题分别记录，见 [toolbar.rs](../app/ui/icons/toolbar.rs) 中的 `Origin` 和 [session.rs](../app/ui/icons/session.rs)。

MCP 连接器的 [Codex 和 Claude 图标](../assets/icons/agents/)来自 [Lobe Icons](https://github.com/lobehub/lobe-icons)，许可见 [LobeHub-LICENSE.txt](../assets/icons/agents/LobeHub-LICENSE.txt)。

搜索引擎的[图标](../app/ui/icons/engines.rs)取自原版主题的 `images/logo.svg`。`engines-16.rgba` 和 `engines-32.rgba` 按列表顺序分别保存六枚普通图标和六枚选中图标，使用预乘 RGBA。首次在 1× 屏绘制时使用 `engines-16.rgba`。普通和选中状态分别记录绘制倍率。从 2× 屏移到 1× 屏后，只有同一图标的另一状态已在 2× 屏绘制过、当前状态尚未在 2× 屏绘制过时，才使用 `engines-native-16.rgba`。

网址中的双斜杠、权限列中连续的连字符等 37 种编程连字来自 [RobotoMono-Ligatures.ttf](../assets/fonts/RobotoMono-Ligatures.ttf)，由 [ligature_font.py](../tools/ligature_font.py) 从原版主题的 Roboto Mono 中提取，另含 12 个轮廓不同的标点。标签、按钮、标签页、树和表格使用连字，单行输入框和终端不使用。该字体由 Google Inc. 制作，Ilya Skriblovsky 加入源自 Fira Code（© 2015 Nikita Prokopov）的编程连字，许可见 [FiraCode-OFL.txt](../assets/fonts/FiraCode-OFL.txt)。

历史命令和快捷栏图标在 1× 与 2× 下分别保留边缘采样。预乘 RGBA 资源保留彩色描边在不同背景下的亮度。macOS 文件图标按扩展名和执行权限向 AppKit 查询，查询时只传文件类型。普通文档将 64 像素的图标缩到 32 像素，可执行文件使用 32 点图标的单倍版本。系统版本和文件类型关联会影响图标。文件列表中的类型名称取自[常见扩展名映射](../app/ui/files/attributes.rs)，未知类型显示扩展名。

### 离线像素对照

[visual_compare.py](../tools/visual_compare.py) 将同一色彩空间、相同尺寸的不透明 RGB 截图打包为可离线查看的 HTML。使用带 WebP 支持的 Pillow，运行 `python3 -B tools/visual_compare.py workspace/frames.json workspace/compare.html`。输入是一个 JSON 数组，每项记录一组画面。文件路径相对于清单目录，裁切框用物理像素表示左上角坐标、宽和高。

```json
[{
  "group": "SSH",
  "name": "Authentication",
  "theme": "深色",
  "scale": 2,
  "original": "reference.png",
  "current": {"file": "edit-auth-active.png", "crop": [520, 104, 1280, 1216]},
  "hide": [[478, 588, 698, 44]],
  "rim": [2, 1, 24]
}]
```

默认直接比较 RGB 数值。两张截图使用不同的 ICC 配置时，可在该组加上 `"match_profile": "current"`，由 Pillow 的 LittleCMS 将原图转换到当前图的色彩空间。选择 `"original"` 则反向转换。无内嵌配置的图像需明确指定来源，例如 `"original": {"file": "reference.png", "assume_icc": "sRGB.icc"}`。请在 `note` 中注明假设和配置来源。8 位色彩转换有舍入误差，不能据此在按钮绘制时单独转色。报告显示换算后的数值，移除图像元数据，避免浏览器再次转换。

只用临时配置与示例数据采集截图。`hide` 在裁切和可选的色彩转换后遮盖两图中的相同矩形，这些像素不写入报告，也不进入统计。`rim` 依次表示顶边厚度、左右和底边厚度、四角正方形边长。整图统计包括边缘，去边统计只使用实际保留的像素。任一通道差一级即记为不同。状态不匹配时设置 `"valid": false` 并在 `note` 里注明原因，该组可查看但不计入汇总。重复截取的局部区域会重复参与累计，比例只描述这批样本。

## 源码入口

| 位置 | 职责 |
|---|---|
| [main.rs](../app/main.rs)、[ui.rs](../app/ui.rs)、[ui/](../app/ui/) | eframe 桌面窗口、菜单、事件派发、表单和界面 |
| [language.rs](../app/language.rs)、[core_text.rs](../app/ui/core_text.rs)、[icons/](../app/ui/icons/) | 界面语言、macOS 字体栅格化和图标 |
| [forms/](../app/ui/dialogs/forms/)、[options.rs](../app/connection/options.rs) | 偏好设置、会话属性和连接参数 |
| [session.rs](../app/session.rs)、[session/](../app/session/) | 伪终端生命周期、回滚、选择、查找和真实会话测试 |
| [shortcuts.rs](../app/ui/shortcuts.rs)、[shortcuts/](../app/ui/shortcuts/)、[keyboard.rs](../app/ui/dialogs/keyboard.rs) | 应用快捷键、组合键校验、配置导入导出和按键录入 |
| [chrome/](../app/ui/chrome/) | 菜单栏、标签栏、查找栏和状态栏 |
| [monitor.rs](../app/monitor.rs)、[resources.rs](../app/ui/resources.rs) | SSH 服务器资源采样和监控面板 |
| [docks.rs](../app/ui/docks.rs)、[panels.rs](../app/ui/docks/panels.rs)、[files.rs](../app/ui/files.rs)、[sender.rs](../app/ui/sender.rs) | 可调布局、侧栏面板、文件管理器和发送栏 |
| [command_bar.rs](../app/ui/command_bar.rs)、[history.rs](../app/ui/command_bar/history.rs) | 本地命令编辑、历史记录和目标隔离 |
| [mcp/](../app/mcp/)、[mcp.rs](../app/ui/mcp.rs) | 本机 MCP 通信、客户端注册、会话授权与执行确认 |
| [ai/](../app/ai/) | 模型服务接口、凭据、上下文脱敏、命令检查和预测状态 |
| [correction.rs](../app/ai/correction.rs)、[交互](../app/ui/correction.rs)、[绘制](../app/ui/screen/correction.rs) | 命令拼写、参数检查和语义修改预览 |
| [assistant.rs](../app/ui/assistant.rs)、[suggestion.rs](../app/ui/suggestion.rs) | 自然语言面板和终端灰字预测 |
| [prompt.rs](../app/session/prompt.rs)、[integration.rs](../app/session/integration.rs)、[shell/](../assets/shell/) | 命令行状态识别和 Shell 集成脚本 |
| [screen.rs](../app/ui/screen.rs)、[pointer.rs](../app/ui/screen/pointer.rs) | 终端可见网格、字符样式、光标、选区、鼠标协议 |
| [connection.rs](../app/connection.rs)、[transfer.rs](../app/transfer.rs) | 本地和远程进程参数、传输路径及命令构造 |
| [input.rs](../app/input.rs) | 键盘、鼠标转义序列和文件参数引用 |
| [workspace.rs](../app/workspace.rs)、[layout.rs](../app/layout.rs) | 标签与窗格状态、分屏树和关闭后的布局恢复 |
| [settings.rs](../app/settings.rs) | 用户偏好与连接配置 |
| [ui/tests/](../app/ui/tests/) | 按功能分组的界面交互测试 |
| [desktop.rs](../examples/desktop.rs)、[scripts/](../scripts/)、[build.rs](../build.rs) | 桌面验证、各平台打包和 Windows 资源 |
