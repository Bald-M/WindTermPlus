# WindTerm 2.6.0 反编译报告（REA 流程 + 开源片段对照 + 全量伪代码）

> 本报告的可编译性结论和第 7 节的路线评估针对原版 WindTerm。独立的 Rust 版已可构建，详见[使用与开发](terminal.md)。
>
> 目标：本机 `/Applications/WindTerm.app`（Info.plist 写 2.6.0、二进制自报 2.7.0，macOS x86_64）
> 方法：REA（reverse-engineer-anything）流程 + 完整符号表驱动 + 数据/资源层解析 + Ghidra 12.2 无头伪代码（官方包缺 macOS 反编译器，用包内源码自建）
> 开源对照：`https://github.com/kingtoolbox/windterm`（master，`src/` 下 Pty、Onigmo、libssh、Protocols、Widgets、Utility）
> 本地分析产物位于仓库根目录下的 `workspace/`，详见[复现指南](reproduction.md)。

---

## 1. 目标身份（观测）

| 项目 | 观测值 | 证据 |
|---|---|---|
| 版本 | 2.6.0（`CFBundleGetInfoString`）；字符串层自报 `2.7.0`（`SuperApplication::init` 里 `setApplicationVersion("2.7.0",5)`） | `Contents/Info.plist`、`workspace/decompiled/SuperApplication.c` |
| Bundle ID | `KingToolbox.WindTerm` | 同上 |
| 主二进制 | `Contents/MacOS/WindTerm`，15,978,608 B，Mach-O 64-bit **x86_64**（非通用二进制，Apple Silicon 上走 Rosetta） | `file`、`lipo -info` |
| `__TEXT` | vmaddr `0x100000000`，vmsize `0xAA4000`，fileoff 0 | `otool -l` |
| 符号表 | `LC_SYMTAB nsyms = 50214`；`nm -p` 47,527 行，其中**已定义函数 27,423 个地址**，去重后 **35,369** 条名字、**1,365 个类/命名空间** | `workspace/symbols/nm_posix.txt`、`workspace/meta/symbols_addr.tsv`、`workspace/symbols/symbols_unique.txt.inventory.json` |
| 剥离状态 | **未 strip**（完整 C++ 符号：命名空间、模板实例、lambda `::$_0`） | `nm` |
| Qt | 5.15.2（Core/Gui/Widgets/Network/Qml/Svg/Multimedia/SerialPort/OpenGL/PrintSupport/DBus） | `otool -L` |
| 动态依赖 | `libssh.4.dylib` **4.8.7**、`libcrypto.1.1.dylib`、`libssl.1.1.dylib`、`libz.1.12.11` | `Frameworks/`、`otool -L` |
| 静态链接 | OpenSSL（`_EVP_*` 在主二进制内）、PCRE2、Onigmo、yaml-cpp、jsoncpp、spdlog、fmt、boost 片段、xxHash | 符号表、伪代码调用点 |
| 代码签名/公平 | 无授权/试用/序列号代码路径（字符串层无 license/activate/trial） | 字符串检索 |
| 外联行为 | 字符串层无厂商回连域名，仅 `application.searchEngines` 里用户可配的搜索 URL | `global/wind.config` |

---

## 2. 二进制构成（符号归属统计）

按符号名前缀归类（35,369 条去重符号）：

| 占比 | 归属 | 说明 |
|---:|---|---|
| 62.2% | WindTerm 自研 | 21,986 条，核心业务 |
| 17.9% | libc++/std | 6,346 |
| 11.5% | Qt | 4,068 |
| 2.1% | Scintilla 派生（`Editor`/`Document`/`Surface`/`C*`） | 740 |
| 1.7% | boost | 592 |
| 1.1% | jsoncpp（`Json::Value`） | 380 |
| 1.0% | yaml-cpp | 367 |
| 1.0% | spdlog | 363 |
| 0.5% | libssh（`Ssh::`，另有独立 dylib，但包装层静态编入主二进制 129 个函数） | 194 |
| 0.3% | 仓库开源片段（`Cryptographic`/`Pty`/`TelnetProtocol`/`Splitter`/`PopupWidget`/`ScrollBar`…） | 112 |
| 0.3% | fmt | 107 |
| 0.2% | Onigmo（`onig*`） | 76 |
| 0.1% | PCRE2 | 37 |

> 结论：WindTerm 是「Qt 应用壳 + 自研终端内核 + Scintilla 魔改编辑器 + 开源网络/基础库」的组合体，自研占比 6 成以上。

---

## 3. 顶层架构（由符号、伪代码与资源共同确认）

```
main()                                            0x1000cb5f0  (workspace/decompiled/main.c)
└─ SuperApplication (QApplication 子类, 92 函数)
   ├─ init() / initSSH() / loadGlobalConfigs() / loadHistory()
   ├─ option()/saveOptions()/encryptOption()/decryptOption()/requestMasterPassword()
   ├─ createWindow() → MainWindow (132 函数)
   │  ├─ createJsEngine() → JsEngine (18)
   │  ├─ loadActions()/loadKeymaps()/loadActionKeymaps()   ← global/wind.actions, wind.keymaps
   │  ├─ createWidgets() → KitWindow(172) → KitGroup/KitPane/KitView/KitDock (KitFactory)
   │  │   └─ TerminalWidget(233) 或 TextEdit/EditorView 或 FilerPane(64)/TransferPane/…
   │  └─ MuxDesktop(68) ↔ Tmux(76)             ← tmux control mode
   ├─ CTerminalConfig(99)  单例配置/会话/密钥库
   └─ SessionConnector(33) → SuperSession(153) → SshBridge(89) → Ssh::Session/Channel/Sftp(113) → libssh.4.dylib
                                             ↳ SuperPty(14)/UnixPty(16)（本地 Shell）/ TelnetCommander(31) / SerialBridge
```

### 3.1 终端内核：`SuperCommander`(272) + `SuperTerm`(392) + `TerminalScreen`(83) + `TerminalCharset`(22)

- 自研 VT 状态机，**数据驱动**：`terminal/terms/*.term`（vt52、vt100、vt102、vt220、vt340、vt420、vt520、xterm、xterm-256color、tmux-256color 共 10 个，JSON 格式）。
- `.term` 的 `input.match` 是一条约 17 KB 的 PCRE2 正则，**命名捕获组名即控制函数名**（`MoveCursorUp`、`EraseLine`、`SetDecMode`…）；装载入口 `SuperTerm::Info::setRegex(bool, Pcre2::Regex*, Pcre2::FirstChars*)`（`workspace/decompiled/SuperTerm__Info.c`），组名大小写折叠后与 `SuperTerm::moveCursorUp()` 等 camelCase 方法一一对应。
- **本轮更正（伪代码证据）**：VT 分派用的是 WindTerm 自封装的 **`Pcre2::Regex`（PCRE2 + JIT + 首字符位图 `Pcre2::FirstChars`）**——不是 Onigmo，也不是 `QRegularExpression`。
  - `Pcre2::Regex` 15 函数、`Pcre2::JitContext` 8、`Pcre2::FirstChars` 4（`workspace/decompiled/Pcre2*.c`），`Pcre2::Regex::threadJitContext()` 为每个线程取 JIT 上下文。
  - Onigmo 只服务**编辑器**侧（`CRegex`、`DeluxeRegex`、`OnigStringIterator`、`Document`）。
  - `QRegularExpression` 只出现在 **tmux 控制模式**解析（`SuperTerm::readTmuxText`、`writeTmuxCommand`、`onTmuxPaneNameChanged`）。
- 分派链（`workspace/decompiled/SuperCommander.c`）：
  `SuperCommander::processTerminal(bytes,n)` → `SuperTerm::regex(is8BitC1Control()^1)` 选 normal/application 两个正则之一 → `Pcre2::Regex::threadJitContext()` + `SuperTerm::firstCharBits()` 用 256 位首字符位图找候选起点 → `Pcre2::Regex::match` → `matchBegin/matchEnd` 取每个命名组 → `SuperCommander::doAction(name, regex, jit, …)`：XXH3-64 哈希 + `QHash<QByteArray, ActionMethod>` 查表 → 直接调成员函数指针。
  表由 `SuperCommander::initControlFunctions()`（2,780 字节）与 `ActionHandler::initActionMethods()`（1,151 字节）建立。
  正则不可用或无匹配时走快路 `SuperTerm::readText`（纯文本连续写入，含 codec/encoding 转换）或 `readTmuxText`。
- **控制函数落在 `SuperCommander` 而不是 `SuperTerm`**：`moveCursorUp`/`scrollUp`/`setMode`/`notifyIterm2`/`reportDeviceAttributesOne`/`shiftLockingOne`… 都在 `SuperCommander` 里，热路径直接读写屏幕内部字段（如 `SuperCommander::moveCursorUp` 经 `this+0x80`（SuperTerm*）→ `+0x80`（screen）→ `+0xc4` cursor row），只有一部分下沉到 `SuperTerm`。
- 命名组解析率（`tools/term_groups.py`，xterm-256color.term）：`input.match` 17,047 字符、274 处命名组、**184 个唯一组名**；**140 个**能对到方法（`SuperTerm` 88 个、`SuperCommander` 137 个，有重叠），38 个是纯参数组（`count`/`column`/`type`/`area`/`modes`/`renditions`…），6 个（`IgnoreControlCharacter`/`ReservedForEmacsShell`/`SetWindowFont`/`SetWindowLog`/`SetWindowXproperty`/`StartOfString`）在二进制里没有任何同名方法，被 `doAction` 的默认分支吸收（等价 no-op / 占位）。
- `output.normal` / `output.application`：键盘输出表（normal / application cursor key 两种模式），248 / 156 项；`deviceAttributes`：DA1/DA2/XTVERSION 应答串。

### 3.2 编辑器内核：Scintilla 魔改（`Editor` 429 / `Document` 425 / `TextView` 454）

- 保留 Scintilla 原有骨架：`Editor`(≈EditView)、`Document`、`ViewStyle`、`SurfaceImpl`、`LineLayout`、`Decoration`、`Partitioning`、`ScintillaQt`、`ScintillaEditBase`、`PieceTable`、`RunStylesTemplate`。
- 改名/重写为 `C*`：`CDisplay`、`CSelection`、`CRange`、`CPositionHandler`、`CSuperDraw`、`CSuperUndo`、`CSuperFold`、`CSuperComplete`、`CSuperIndent`、`CSuperEncoding`、`CSuperBufferBase`。
- 新增 `Super*` 能力层：`SuperScope`/`SuperOutline`/`SuperPair`/`SuperMask`/`SuperFile`/`SuperFolder`/`SuperBridge`。

### 3.3 会话与协议层

- `SuperSession`(153)：`asyncAuthPassword`/`asyncAuthPublicKey`/`asyncAuthInteractive`/`asyncAuthGssapiWithMic`/`asyncAuthAgent`/`asyncAuthOneKey`、`asyncVerifyKnownHost`、`asyncOpenTunnelForwarding`、`asyncCreateTransfer`、`asyncCreateCommander`。
- `SshBridge`(89)：`openSession`/`createShell`/`openChannel`/`createSftp`/`openLocalForwarding`/`openRemoteForwarding`/`openDynamicForwarding`/`openX11Channel`/`openAgentForwardingChannel` —— 与 libssh 4.8.7 API 一一映射。
- `Ssh::Session`/`Ssh::Channel`/`Ssh::Sftp`/`Ssh::Factory`（静态编入主二进制，113 函数）：`authPassword`→`_ssh_userauth_password`、`authInteractivePrompts`、`sftpOpen` 等薄封装。
- 本地 Shell：`SuperPty`(14)/`UnixPty`(16)，仓库 `src/Pty` 的 ptyqt 派生物（macOS 走 `posix_openpt` + `QProcess`）。
- Telnet：`TelnetCommander`(31) + `TelnetProtocol`（仓库 `src/Protocols`）。
- 串口：`SerialBridge`/`SerialCommander`（QtSerialPort）。

### 3.4 脚本层（关键设计）

- `JsEngine`(18)：`init()` 里建 `QJSEngine` → `installExtensions(QJSEngine::AllExtensions)`，把 **`application`（SuperApplication）**、**`window`（MainWindow）**、`King`、`MuxPane` 四个元对象注入全局，然后对每个注入对象执行 `Object.freeze(%1)` 冻结（`workspace/decompiled/JsEngine.c`，字符串 `"Object.freeze(%1)"` 0x11 字节）。
- 因此 **UI 命令层是脚本化的**：`global/wind.actions` 526 条动作中 **480 条**带 `script` 字段（JS lambda），`global/wind.keymaps` 531 条为**正则驱动的按键序列**（Vim 风格 `keys: "(?P<count>\\d*),..."` + `modes`）。

### 3.5 传输层

- `TransferCenter`(53) / `TransferTask`(77) / `SftpTransfer`(40) / `LocalTransfer`(40) / `SftpFolder`/`SftpFileItem`；`Modem`(24) = X/Y/Zmodem（`vendors/lrzsz`）。
- `TransferTask::controllCongestion(int, TransferTask::Controller&)` 是自带拥塞控制（分块 + 窗口），不是简单循环拷贝。

### 3.6 配置与主题

- `global/wind.config`（应用级选项）、`wind.actions`、`wind.keymaps`、`wind.variables`、`global/themes/{default,dige-black,dige-white,dige-black-and-white}`（`gui.theme`/`scheme.theme`/`icon.theme` + 音频、字体、图片）。
- `terminal/configs/*.config`（session/statusbar/menu/toolbar/triggers）、`terminal/schemes/*`（每 shell 的 `.lexer/.outline/.fold/.complete/.pair/.system/.appletbar`）、`terminal/commands/**`（**3,809** 个命令定义）、`terminal/protocols/telnet.protocol`、`terminal/applets/sysmon/*`。
- 本地化：`global/locales/*.locale` 共 **34** 种语言。

---

## 4. 加密与主密码：源码 ↔ 二进制逐条对照（已完成）

开源实现 `src/Utility/Cryptographic.cpp` 与二进制 `Cryptographic::*`（0x1005b8ac0 起，8 函数）完全一致：

| 环节 | 源码 | 二进制证据 |
|---|---|---|
| 套件 | `EVP_aes_256_cbc()` | `0x1005b8c79 callq _EVP_aes_256_cbc` |
| 调用形式 | `EVP_CipherInit_ex(ctx, cipher, nullptr, key, iv, enc)` | `0x1005b8c98 callq _EVP_CipherInit_ex`（rdx=0，r9d=enc） |
| 缓冲区 | `data.length() + EVP_MAX_BLOCK_LENGTH` | `0x1005b8c64 movl 0x4(%rax),%esi; addl $0x20,%esi`（+32 字节） |
| KDF | `QPasswordDigestor::deriveKeyPbkdf2(QCryptographicHash::Sha3_512, pwd, salt, 100000, 48)` | `pbkdf2` @0x1005b9230：`movl $0xe,%esi`（=14=Sha3_512）、`movl $0x186a0,%r8d`（=100000）、`movl $0x30,%r9d`（=48） |
| key/iv 切分 | key=pbkdf2[0..32]，iv=pbkdf2[32..48] | `Cryptographic::decrypt` 伪代码：`fromRawData(data+0x00, 0x20)` + `fromRawData(data+0x20, 0x10)` 后 `doCrypt(..., enc=0)` |
| 存储编码 | `encrypt(): base64(AES-CBC)`；`decrypt(): fromBase64 → AES-CBC` | `Cryptographic::decrypt/@0x1005b8ac0` 首条即 `QByteArray::fromBase64` |
| salt | `base64(SHA512(QByteArray::number(random64)))` | `Cryptographic::salt` 同构 |

**结论**：主密码体系 = PBKDF2-HMAC-SHA3-512(100k) 派生 48 B → AES-256-CBC 加密 → Base64 落盘。
受保护字段实测样本：`~/.wind/profiles/default.v10/terminal/onekeys.config` 的 `"auth"` 字段（Base64、68 字节明文块对齐）、`user.config` 的 `application.fingerprint`（64 B 指纹，base64）。

对应 C++ 侧封装：`SuperApplication::encryptOption/decryptOption/requestMasterPassword`、`CTerminalConfig::isMasterPasswordValid`（1814 字节，含 KDF+比对）/`changeMasterPassword`、`SessionConnector::tryDecryptUserSession`。

---

## 5. 会话与用户数据（观测）

`~/.wind/profiles/default.v10/`：
- `user.config`：应用级覆盖项（语言、masterPassword 开关、缩放、上次上传目录）。
- `terminal/user.sessions`：**JSON 数组**，每项 `session.uuid`/`label`/`protocol`/`target`/`group`/`icon`/`system` + `process.arguments`/`process.workingDirectory`（变量 `${HomeDir}`）。
- `terminal/ssh/known_hosts`：`host keytype base64key`（OpenSSH 兼容格式，无 hashed hostname）。
- `terminal/schemes/{macos,linux}/commands.history`、`terminal/reopen.history`、`terminal/onekeys.config`（一键登录，凭据字段加密）。
- `MacOS/temp/<时间戳>/<host>/<user>/`：会话级临时目录（文件传输落地）。

---

## 6. 反编译代码（Ghidra 12.2 无头，**覆盖全部函数地址**）

### 6.1 产出规模

| 指标 | 数值 |
|---|---|
| 函数地址覆盖 | **27,417 / 27,423 = 100.0%**（`coverage.py` 首行输出；缺口 6 个为 Ghidra pcode 失败的第三方函数，见下） |
| `workspace/decompiled/` 文件数 | **748**（730 自研类 + `Ssh::*` 6 + `main` + `global_static_init` + `foreign_*` 10 个第三方分桶） |
| 反编译函数数 | **27,417** |
| 语料体积 | 93 MB 伪代码 |
| 自研类函数覆盖 | **10,163 / 10,574 = 96.1%**（类清单口径，见 `workspace/coverage.tsv`；余下为符号表碎片，无业务逻辑） |
| 二进制内已定义函数地址 | 27,423（含 std/boost/Qt 模板实例、Onigmo/pcre2/spdlog/xxHash 内部） |
| 单文件最大（自研） | `TextView.c` 454 函数、`Editor.c` 429、`Document.c` 425、`SuperTerm.c` 392、`SuperCommander.c` 272 |
| 第三方分桶 | `foreign_free.c` 6,581、`foreign_std.c` 2,837、`foreign_qt.c` 1,566、`foreign_boost.c` 1,341、`foreign_yaml.c` 432、`foreign_json.c` 386、`foreign_spdlog.c` 179、`foreign_thunks.c` 454、`foreign_fmt.c`、`foreign_misc.c` |
| 额外收录 | `Ssh::Session/Channel/Sftp/Factory` 113、`_GLOBAL__sub_I_*` 37 个静态初始化器、`main`、`QtPrivate::QFunctorSlotObject`/`FunctorCall` 647 |
| 索引 | `workspace/decompiled/_index.md`（按函数数排序）、`workspace/decompiled/_names.tsv`（24,091 条标识符 ↔ 原始签名） |

6 个未恢复地址：`100000000`（Mach-O 头/`start` 桩）与 5 个第三方函数（`1005e52e0`、`10064b800`、`100765000`、`100800720`、`100805040`），Ghidra 报 `pcode error: Unable to resolve constructor`，均在 `foreign_free` 分桶，不属自研代码。

> 口径提醒：这一节的所有百分比都是**反编译覆盖率**。它不等于源码还原度，也不等于可编译度——见 §6.10。

### 6.2 可读性处理（自动化流水线）

```
nm -p                              → workspace/symbols/nm_posix.txt
tools/build_symbol_table.py        → workspace/meta/symbols_addr.tsv   (地址 / 类型 / mangled / c++filt 反混淆)
tools/build_targets.py             → workspace/targets/decompile_targets.tsv  (addr, label, 签名)
  Ghidra analyzeHeadless -postScript DecompileList.java  → workspace/decompiled_run/{_parts,_done.tsv}  (可续跑)
tools/beautify.py                  → workspace/decompiled/*.c  (按类合并、命名、排序、别名注释)
tools/class_index.py / coverage.py / show_fn.py  → workspace/decompiled/_index.md / workspace/coverage.tsv / 单函数查询
```

命名规则：
- `Class::method(...)` → `Class__method`；重载冲突时追加参数类型标签，如 `SuperApplication_SuperApplication__void`、`CTerminalConfig_option_QByteArray`；析构函数 → `Class__dtor_Class`；lambda → `..._lambda0_op_call`。
- 数据符号：`QArrayData::shared_null` → `QArrayData_shared_null`，虚表 → `vtable_SuperApplication`。
- **ICF（相同代码折叠）别名**保留在注释里：`/* aliases (identical-code folded at this address): … */`（全二进制 317 个地址被折叠，最多 138 个名字共址）。
- 每个函数上方保留原始 `Class::method(...)  @entry size` 注释，可直接回查 `workspace/symbols/symbols_unique.txt`。

### 6.3 启动链伪代码（`main.c` → `SuperApplication.c`）

```c
/* workspace/decompiled/main.c  _main @1000cb5f0 */
undefined4 entry(undefined4 argc, undefined8 argv)
{
  QCoreApplication_setAttribute(0x14,1);      /* AA_EnableHighDpiScaling  */
  QCoreApplication_setAttribute(0xd,1);       /* AA_UseHighDpiPixmaps     */
  QGuiApplication_setHighDpiScaleFactorRoundingPolicy(5);  /* PassThrough */
  SuperApplication_SuperApplication(&app,&argc,argv);
  SuperApplication_init(&app);
  return QApplication_exec();
}
```

`SuperApplication::init()`（661 字节）只做四件事，全部有调用点为证：

```c
/* SuperApplication::init() @100260520 */
QCoreApplication_setOrganizationName("WindTerm");     /* fromLatin1_helper("WindTerm",8) */
QCoreApplication_setApplicationName("WindTerm");
QCoreApplication_setApplicationVersion("2.7.0",5);
SuperApplication_setAppStyle();
_ssh_init();                                          /* libssh 全局初始化 */
QObject_connect(aboutToQuit      → SuperApplication_onAboutToQuit);
QObject_connect(optionChanged    → SuperApplication_onOptionChanged);
```

真正的装配（配置、主题、内存池）在 `setup()`，但**没有任何符号直接调用 `setup()`**：构造函数里
`QTimer::singleShot(0, this, functor)` 把引导延后到事件循环第一拍，而那个 lambda 被内联进了
`QtPrivate::QFunctorSlotObject<SuperApplication::SuperApplication(int&,char**)::$_0,…>::impl`
（`workspace/decompiled/QtPrivate__QFunctorSlotObject.c` @0x100269de0，37 字节）：

```c
/* 该 trampoline 的 case 1 分支 == SuperApplication::setup() 内联体 */
SuperApplication_loadGlobalConfigs();
this->watcher      = new FileWatcher(this);        /* this+0x18 */
this->memoryPool   = new CyclicMemoryPool(this);   /* this+0x28 */
gui.theme          = CGlobalConfig_option(__OPTION_APP_THEME_GUI  /* "application.themeGui" */, "default");
SuperApplication_setTheme(this, theme);
this->startupMsecs = QDateTime_currentMSecsSinceEpoch();     /* this+0x38 */
timeout = CGlobalConfig_option(__OPTION_APP_LOCKSCREEN_TIMEOUT /* "application.lockScreenTimeout" */, 0) * 60000;
this->lockScreenTimeout = (0xea5e < timeout - 1) ? 60000 : timeout;  /* this+0x30，默认 60s */
```

这解释了为什么单看 `setup()` 找不到调用者，也给出了 `SuperApplication` 的四个字段偏移（`+0x18/+0x28/+0x30/+0x38`）—— 与 `fileWatcher()`/`allocMemoryBlock()` 等访问器互证。

再往外一层，`loadHistory()`/`openWindow()` 各调用一次 `createWindow(QByteArray)`，在窗口恢复时重建 `MainWindow`。

### 6.4 终端数据泵（`SuperCommander.c`）

```c
/* SuperCommander::processTerminal(char const*, int) @1002e1870 */
bVar3 = SuperTerm_is8BitC1Control(term);
regex = SuperTerm_regex(term, bVar3 ^ 1);          /* normal / application 两个 Pcre2::Regex */
if (regex == 0) {
  if (isTmuxControlMode(term)) SuperTerm_readTmuxText(term, p, n);
  else                         SuperTerm_readText(term, p, n);   /* 纯文本快路 */
} else {
  jit   = Pcre2_Regex_threadJitContext();
  bits  = SuperTerm_firstCharBits(term, bVar3 ^ 1);   /* 256 位首字符位图 */
  ... 用位图跳到候选字节，Pcre2::Regex::match + matchBegin/matchEnd 取命名组
       → SuperCommander::doAction(name, regex, jit, len)           /* XXH3-64 + QHash → 成员函数指针 */
}
```

解读：WindTerm 的 VT 解析不是手写 switch 状态机，而是**一条大正则 + 首字符位图 + PCRE2 JIT**；`doAction` 用 XXH3 把捕获组名映射到 `ActionMethod`（名字 + 成员函数指针），真正的控制函数在 `SuperCommander`（137 个组名命中），`SuperTerm` 承担其中 88 个带参数的实现。
因此「支持哪些控制序列」完全由 `.term` 文件决定：新增一条 `(?<MyControl>…)` 组并注册同名方法即可扩展，不用碰二进制的 switch。`SuperTerm::readText` 只是正则不可用时的 fallback（打印可见文本），不是主路径。

`doAction` 里没有按字符串逐个 `if` 比较的原因也在伪代码里能看到：它先取 `Pcre2::Regex::captureNames()`，再走 QHash；未命中方法的 6 个组名（`StartOfString`/`ReservedForEmacsShell`/`IgnoreControlCharacter`/`SetWindowFont`/`SetWindowLog`/`SetWindowXproperty`）落到默认分支，语义上是占位或 no-op。

### 6.5 脚本层（`JsEngine.c`）

```c
/* JsEngine::init() @1001333d0 + lambda $_1 @100133680 */
engine = new QJSEngine(this);
QJSEngine_installExtensions(engine, 0xffffffff /*AllExtensions*/, &value);
define("King",       &King_staticMetaObject);       /* Q_NAMESPACE 枚举 */
define("MuxPane",    &MuxPane_staticMetaObject);
define("application", SuperApplication_Instance());
define("window",      qobject_cast<MainWindow*>(...));
/* 每个 define 里： */
QJSValue_setProperty(globalObject, name, newQMetaObject(...));
JsEngine_evaluate("Object.freeze(%1)");             /* 冻结，脚本无法改写全局对象 */
```

即用户脚本能调 `application.*`/`window.*` 的全部 Qt 槽，但**不能替换**这两个全局对象 —— 这是 WindTerm 的脚本沙箱边界。`JsEngine::checkScript`/`evaluate`/`callWithInstance` 是动作（`wind.actions` 里 480 条 JS）的执行入口。

### 6.6 SSH 层

```c
/* SshBridge::openSession() @1003a3dd0 */
SshBridge_closeSession();
*(long*)(this+0x70) = Ssh_Factory_createSession();      /* Ssh::Factory::createSession() */

/* SuperSession::asyncAuthPassword(pwd, user) @1002ead60 */
asyncMessage(9 /*King::MessageType::AuthPassword*/, QVariant(pwd), QVariant(user));

/* Ssh::Session::authPassword(user, pwd) @100112cd0 */
Ssh_Session_setUser(this, user);
_ssh_userauth_password(*this, /*auth_fn*/0, pwd.constData());
```

解读：`SuperSession` 只发消息（`asyncMessage` + 枚举），真正落到 libssh 的是 `Ssh::*` 薄封装；`SshBridge` 持有 `Ssh::Session*`（偏移 +0x70），把 libssh 的阻塞 API 包成 Qt 线程/信号模型。

### 6.7 触发器与传输

- `TriggerCenter`(37)：`addTriggerRule`/`executeTriggerRule`/`executeConnectionTrigger`/`triggerActions`/`startProcessDetached`，规则来自 `terminal/configs/triggers.config`，动作可以是发键、跑脚本、通知。
- `TransferTask`(77)：`updateDirection`/`addItem`/`asyncCalculateItems`/`trySendTaskProgress`/`controllCongestion`/`requestCalculateChunk` —— 分块 + 拥塞控制 + 进度节流。
- 传输目标抽象：`@TransferTask::Type` + `SuperTransfer`（源/目的各一个，`SftpTransfer`/`LocalTransfer` 实现）。

### 6.8 源码 ↔ 伪代码结构对照（`UnixPty`）

`src/Pty/UnixPty.cpp` 的成员布局在伪代码里可逐字段对上：

| 伪代码 | 推断字段 | 源码依据 |
|---|---|---|
| `param_1[8]` + `QProcess_*` 调用 | `QProcess m_shellProcess`（内嵌子对象） | `UnixPty.cpp: ::posix_openpt / QProcess` |
| `param_1[10] = -1` | 子进程句柄/pid 初值 | `m_handleMaster` |
| `operator_new(0x18)` + `QProcess_setProcessChannelMode(1)` | 读通道模式 MergedChannels | `setProcessChannelMode` |
| `_malloc(0x800)` @`param_1[0xd]` | 2 KB 读缓冲区，`stop()` 里 `_free` | `m_readBuffer` |

`TerminalScreen`(83)/`TerminalCharset`(22) 同理可与 `.term` 里的 `deviceAttributes`/字符集表互证。

### 6.9 局限与残余未知

1. **无 DWARF**：无局部变量名、无结构体定义；伪代码里的 `param_1[0x11]`、`*(long*)(this+0x70)` 是按调用约定与构造顺序推断的字段偏移，需按构造函数交叉验证（本报告 §6.8 是这种做法的示范）。
2. **虚调用**：经虚表的调用在伪代码里表现为 `(*(code**)(obj))(...)` + `UNK_100ac*` 指针，具体落到哪个 override 需按 vtable 布局推。
3. **ICF 折叠**：317 个地址被多个符号共用（最多 138 个），函数体真实但「属于哪个类」只在别名注释里体现。
4. **内联**：lambda、模板实例被大量内联，名字留在符号表但函数体已并入调用者；`doAction` 的哈希分派表就是内联后的形态。
5. **第三方代码**：std/boost/Qt 模板实例、Onigmo/pcre2/spdlog/xxHash 内部已按命名空间分桶收录（`foreign_*.c`），但它们是 Ghidra 伪代码，且多数有上游源码（`src/`），分析价值低于自研部分。
6. 伪代码里 `WARNING: Could not recover jumptable at …` ×2,916、`WARNING: Treating indirect jump as call` ×2,919，集中在跨 TU static 构造与跳转表，属 Ghidra 对 `-noanalysis` 导入的已知限制；重跑 `-process` 带分析会改善但需数小时。
7. **Qt 模板 trampoline 已单独收录**（626+21），因为 `QTimer::singleShot`/`QObject::connect` 的回调 lambda 会被内联进 `QtPrivate::QFunctorSlotObject<…>::impl` —— 见 §6.3，`SuperApplication::setup()` 的真实执行路径就在这些 trampoline 里。

### 6.10 覆盖 ≠ 可编译（重要口径）

2026-12-27 复核：`clang -fsyntax-only -x c` 逐文件检查 `workspace/decompiled/*.c`，**748 个文件中只有 2 个通过**（`int_QtMetaTypePrivate__QSequentialIterableImpl.c`、`void_const__QtMetaTypePrivate__QSequentialIterableImpl.c`，都是几乎空的 trampoline 文件），其余 746 个在语法层就失败。

这不是"反编译漏了函数"，而是**Ghidra 伪代码本身不是 C**：

| 伪代码里的东西 | 原因 |
|---|---|
| `undefined8`、`undefined1`、`undefined4`、`code`、`byte` | Ghidra 的准类型，没有任何头文件定义它们 |
| `CONCAT44`、`SUB168`、`LOCK()/UNLOCK()`、`in_stack_…` | 反编译器为合并寄存器/栈片段造的宏 |
| 所有跨文件调用（`SuperTerm_readText(...)`、`QString_fromLatin1_helper(...)`） | 只有名字，没有声明；参数个数与顺序来自调用约定 |
| `param_1[0x11]`、`*(long *)(this + 0x70)` | 结构体布局未知，字段用偏移代替 |
| `(*(code *)PTR_xxx)(...)`、`UNK_100ac…` | 虚调用/间接跳转目标未解析 |

因此本仓库的语料定位是**可读的二进制事实记录**：用来读逻辑、查偏移、核对常量、交叉验证上游源码。它能回答"这个函数做了什么"，不能直接替代源码参与编译。

要把 `src/` 加上伪代码变成能编、能跑的 WindTerm，缺的不是覆盖率，而是**从零重建的源码工程**（类型/结构体/类声明/构建系统/Qt 环境），见 §7 的构建就绪矩阵。

---

## 7. 可行性结论

1. **可读性极高**：未 strip，符号完整，类/方法/命名空间直接可读，等于拿到「头文件级」结构；分析侧已把 **27,417 个函数（100.0% 的函数地址）** 整理成按类命名、可检索的语料。
2. **数据驱动部分不需要逆向**：`.term`、`wind.actions`、`wind.keymaps`、`schemes/*`、`commands/**` 都是明文，改这些即可定制行为（终端能力、快捷键、补全、折叠、触发器）—— 这是当前唯一零成本可定制的路径。
3. **加密体系已完全还原**（源码 + 二进制 + 伪代码三方互证），可写独立工具解/加密 WindTerm 配置字段。
4. **无授权校验**：不存在 license/序列号逻辑，无需 patch 即可长期使用。
5. **反编译完成度**：函数地址 100.0%（27,417/27,423，6 个第三方 pcode 失败）；自研类清单 96.1%，余下是符号表碎片。
6. **源码可编译度：0%**。仓库里 WindTerm 自有源码只有 `src/` 的 10 个 cpp / 15 个头 / 约 2,900 行（Pty、Protocols、Widgets、Utility），且没有应用级构建文件；二进制里自研代码约 10,574 个函数。伪代码不是 C（§6.10），不构成可编译源码。
7. **限制**：无 DWARF，结构体布局需按构造/使用点推断；虚分派目标需按 vtable 推。

### 7.1 构建就绪矩阵

| 编译 WindTerm.app 需要 | 现状 | 补齐方式 |
|---|---|---|
| 应用级 `CMakeLists.txt` / 构建目标 | ❌ 不存在（只有 `src/libssh/CMakeLists.txt`） | 新建；需覆盖 Qt5 Widgets/Network/Qml/Svg/SerialPort/Multimedia/PrintSupport |
| Qt 5.15 开发环境（含 `QFrame`、`QtGlobal` 等头文件） | ❌ 本机未安装（`pkg-config Qt5Core` 失败，无 `~/Qt`） | `brew install qt@5`（x86_64 需 Rosetta 下安装，或改 arm64 构建） |
| `main` / `SuperApplication` / `MainWindow` | ❌ 仅伪代码 | 按 §6.3 重建骨架 |
| `SuperTerm` / `SuperCommander` / `TerminalScreen`（VT 内核） | ❌ 仅伪代码 + `.term` 数据 | 自研实现，控制序列由 `.term` 驱动 |
| `SuperSession` / `SshBridge` / `Ssh::*`（SSH 会话层） | ⚠️ `src/libssh` 是改进版 libssh 0.95，WindTerm 的包装层仅伪代码 | 复用 `src/libssh`，重写包装层 |
| `Editor` / `Document` / `TextView`（Scintilla 魔改） | ❌ 仅伪代码；Scintilla 本体可从上游取 | 取 Scintilla 5.x，重写 `C*`/`Super*` 能力层 |
| `Pty` / `Protocols` / `Utility` / `Widgets` | ✅ `src/` 有源码（约 2,900 行） | 直接编；`Utility` 依赖 Qt + OpenSSL |
| Onigmo（编辑器正则） | ✅ `src/Onigmo` 57 个 `.c` | 直接编 |
| 资源与数据（`.term`/主题/语言/命令定义） | ✅ 从 `.app` 里可原样取出 | 作为运行时资源打包 |

结论：分析工作已经到位；**"能编译、能运行、能二次开发"是另一个工程**，取决于是否要按 §7.1 逐模块重建（参见下方规模估计）。

### 7.2 若要重建，规模与路线

自研代码规模：10,574 个函数 / 714 个类，按伪代码平均规模粗估约 25–40 万行 C++。三条路线：

| 路线 | 做法 | 代价 | 适用 |
|---|---|---|---|
| A. 数据/脚本层定制 | 只改 `wind.actions`/`wind.keymaps`/`.term`/主题/命令定义 | 低（小时级） | 定制快捷键、终端能力、自动化 |
| B. 最小可运行终端 | 自写 Qt5 窗口 + `src/Pty` + 自己实现的 VT 解析（按 `.term` 语义）+ 文件传输 | 中（人月级，1–3 个月） | 要一个能跑的同类终端 |
| C. 完整同构重建 | 按 714 个类的伪代码逐模块重写，含 SSH/编辑器/传输/tmux/触发器 | 高（人数年级） | 目标是替代原应用 |

现实建议：先 B（拿到可编译、可运行、可扩展的骨架），把 `SuperTerm`/`SuperCommander` 用 `.term` 驱动的最小实现跑通，再按需把 C 的模块逐个搬进来。

## 8. 复现步骤

[复现指南](reproduction.md)按顺序列出了目标核对、符号提取、首次导入、断点续跑、合并与查询命令。已经生成的数据保存在 `workspace/`。
