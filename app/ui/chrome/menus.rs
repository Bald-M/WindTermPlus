//! Contents of the menu bar and of the menus around the work area, in the
//! original's order and wording. Items for features this app does not have
//! stay in place but disabled.
use super::*;
use crate::ui::popup::{self, Item, Row, item, submenu};

type Rows = Vec<Row<Command>>;

impl TerminalApp {
    /// An item without a counterpart in this app.
    fn off(&self, en: &'static str, zh: &'static str, keys: &'static str) -> Item<Command> {
        item(self.cfg.language.pick(en, zh), keys, None)
    }

    /// Disabled items without shortcuts. A dash stands for a separator.
    fn all_off(&self, labels: &[(&'static str, &'static str)]) -> Rows {
        labels
            .iter()
            .map(|&(en, zh)| match en {
                "-" => Row::Rule,
                _ => self.off(en, zh, "").into(),
            })
            .collect()
    }

    /// The pane that the commands of the menus act on.
    fn target_id(&self) -> Option<u64> {
        self.desk.active_id()
    }

    pub(super) fn top_menu(&self, index: usize) -> Rows {
        let mut rows = match index {
            0 => self.session_rows(),
            1 => self.edit_rows(),
            2 => self.search_rows(),
            3 => self.selection_rows(),
            4 => self.goto_rows(),
            5 => self.view_rows(),
            6 => self.mode_rows(),
            7 => self.tool_rows(),
            8 => self.window_rows(),
            _ => self.help_rows(),
        };
        // On macOS the system menu bar carries the commands that the
        // original does not have. Other platforms list them here.
        if !cfg!(target_os = "macos") {
            rows.extend(self.own_rows(index));
        }
        rows
    }

    fn own_rows(&self, index: usize) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let own: &[(&str, &'static str, Command)] = match index {
            0 => &[
                (l.pick("New Local Shell", "新建本地终端"), "Meta+T", New),
                (
                    l.pick("Open in Folder...", "在文件夹中打开…"),
                    "Meta+O",
                    Folder,
                ),
            ],
            1 => &[
                (
                    l.pick("Edit Command", "编辑命令"),
                    "Meta+L",
                    FocusCommandBar,
                ),
                (l.pick("AI Command...", "AI 命令…"), "", Assistant),
                (l.pick("Clear Scrollback", "清除回滚历史"), "Meta+K", Clear),
            ],
            8 => &[
                (l.pick("Next Pane", "下一个窗格"), "Meta+]", NextPane),
                (
                    l.pick("Maximize or Restore Pane", "最大化或还原窗格"),
                    "Meta+Return",
                    Maximize,
                ),
            ],
            9 => &[(l.pick("WindTerm Project", "WindTerm 项目"), "", Project)],
            _ => &[],
        };
        if own.is_empty() {
            return Vec::new();
        }
        let items = own
            .iter()
            .map(|&(label, keys, command)| item(label, keys, command).into());
        std::iter::once(Row::Rule).chain(items).collect()
    }

    fn session_rows(&self) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let main = self.target_id();
        let live = main.is_some_and(|id| self.desk.panes[&id].live());
        let mut recent = submenu(l.pick("Open Rece&nt", "打开最近的会话"), self.recent_rows());
        if self.recent.is_empty() {
            recent = recent.dynamic();
        }
        vec![
            item(l.pick("&New Session", "新建会话…"), "Meta+N", Connect)
                .icon()
                .into(),
            item(l.pick("New &Window", "新建窗口"), "Meta+Shift+N", NewWindow).into(),
            Row::Rule,
            item(
                l.pick("&Disconnect Session", "断开会话"),
                "",
                main.filter(|_| live).map(Disconnect),
            )
            .into(),
            item(
                l.pick("&Reconnect Session", "重新连接会话"),
                "",
                main.filter(|_| !live).map(Reconnect),
            )
            .into(),
            Row::Rule,
            item(l.pick("&Open Session...", "打开会话…"), "", FocusSessions)
                .room("Meta+O")
                .into(),
            recent.into(),
            Row::Rule,
            self.off("&Save Session", "保存会话", "Meta+S").into(),
            self.off("Save Se&lection As...", "所选内容另存为…", "Meta+Shift+S")
                .into(),
            Row::Rule,
            submenu(l.pick("&Log", "日志"), self.log_rows(None)).into(),
            Row::Rule,
            submenu(
                l.pick("&Preferences", "偏好设置"),
                vec![
                    item(l.pick("&Settings...", "设置…"), "", Settings).into(),
                    item(
                        l.pick("Session &Settings...", "会话设置…"),
                        "",
                        main.and_then(|id| self.session_settings(id)),
                    )
                    .into(),
                    item(
                        l.pick("&Default Session Settings...", "默认会话设置…"),
                        "",
                        EditDefaults,
                    )
                    .into(),
                    Row::Rule,
                    item(
                        l.pick("&Profiles Directory...", "配置目录…"),
                        "",
                        self.path
                            .as_ref()
                            .and_then(|path| path.parent())
                            .filter(|dir| dir.is_dir())
                            .map(|_| ProfilesDirectory),
                    )
                    .into(),
                ],
            )
            .into(),
            Row::Rule,
            item(
                l.pick("&Close View", "关闭标签页"),
                "Meta+Shift+W",
                main.map(|_| CloseTab),
            )
            .into(),
            item(
                l.pick("Close &All Views", "关闭所有标签页"),
                "",
                main.map(|_| CloseTabs(Others::All(self.desk.focused))),
            )
            .into(),
            item(l.pick("Close &Window", "关闭窗口"), "Meta+Shift+Q", Quit).into(),
            Row::Rule,
            item(l.pick("E&xit", "退出"), "Alt+F4", Quit).into(),
        ]
    }

    fn reopen_row(&self) -> Row<Command> {
        let label = self
            .cfg
            .language
            .pick("&Reopen Closed View", "重新打开关闭的标签页");
        item(label, "Meta+Shift+T", Command::Recent(0))
            .icon()
            .into()
    }

    fn recent_urls(&self) -> Vec<(String, Row<Command>)> {
        let row = |(i, target): (usize, &Target)| {
            let url = target.url();
            let row = item(url.replace('&', "＆"), "", Command::Recent(i)).into();
            (url, row)
        };
        self.recent.iter().enumerate().map(row).collect()
    }

    pub(super) fn recent_rows(&self) -> Rows {
        if self.recent.is_empty() {
            return self.all_off(&[("[Recent urls is empty]", "[最近的地址为空]")]);
        }
        let l = self.cfg.language;
        let mut rows = vec![self.reopen_row(), Row::Rule];
        rows.extend(self.recent_urls().into_iter().map(|(_, row)| row));
        rows.push(Row::Rule);
        rows.push(
            item(
                l.pick("&Clear Recent Urls", "清除最近的地址"),
                "",
                Command::ClearRecent,
            )
            .into(),
        );
        rows
    }

    fn edit_rows(&self) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let main = self.target_id();
        let mut rows = vec![
            item(l.pick("&Copy", "复制"), "Shift+Del", Copy)
                .icon()
                .into(),
            item(l.pick("&Paste", "粘贴"), "Shift+Ins", Paste).into(),
        ];
        // The original hides this item until a session is open.
        if main.is_some() {
            rows.push(self.paste_selected());
        }
        rows.push(Row::Rule);
        rows.extend(self.name_rows(main));
        rows.push(Row::Rule);
        rows.push(
            submenu(
                l.pick("&IntelliSense", "智能补全"),
                vec![
                    item(
                        l.pick("Complete &History", "补全历史命令"),
                        "",
                        main.map(|_| FocusCommandBar),
                    )
                    .room("Alt+R")
                    .into(),
                ],
            )
            .into(),
        );
        rows
    }

    fn paste_selected(&self) -> Row<Command> {
        item(
            self.cfg
                .language
                .pick("Paste &Selected Text", "粘贴选中的文本"),
            "Meta+Shift+X",
            Command::PasteSelection,
        )
        .into()
    }

    fn name_rows(&self, id: Option<u64>) -> [Row<Command>; 2] {
        let l = self.cfg.language;
        [
            item(
                l.pick("Copy Session &Name", "复制会话名称"),
                "",
                id.map(Command::CopyName),
            )
            .into(),
            item(
                l.pick("Copy Session &Url", "复制会话地址"),
                "",
                id.map(Command::CopyUrl),
            )
            .into(),
        ]
    }

    fn engine_rows(&self) -> Rows {
        let engines = self.cfg.search_engines.iter().enumerate();
        engines
            .map(|(i, engine)| {
                // Menu labels mark a mnemonic with this character.
                let name = engine.name.replace('&', "＆");
                item(name, "", Command::SearchOnline(i)).icon().into()
            })
            .collect()
    }

    fn search_rows(&self) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        vec![
            item(l.pick("&Find...", "查找…"), "Meta+F", Find)
                .icon()
                .into(),
            submenu(l.pick("&Search Online", "在线搜索"), self.engine_rows())
                .dynamic()
                .into(),
            Row::Rule,
            item(
                l.pick("Find &Next", "查找下一个"),
                "Alt+F3",
                FindNext(false),
            )
            .into(),
            item(
                l.pick("Find &Previous", "查找上一个"),
                "Alt+Shift+F3",
                FindNext(true),
            )
            .into(),
            item(
                l.pick("Find Ne&xt Selection", "查找下一个选中内容"),
                "Meta+F3",
                FindSelection(false),
            )
            .into(),
            item(
                l.pick("Find Pre&vious Selection", "查找上一个选中内容"),
                "Meta+Shift+F3",
                FindSelection(true),
            )
            .into(),
            Row::Rule,
            item(
                l.pick("&Highlight Text...", "高亮文本…"),
                "",
                HighlightEditor,
            )
            .into(),
        ]
    }

    fn selection_rows(&self) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let mut select = vec![
            item(l.pick("&All", "全部"), "Meta+Shift+A", SelectAll).into(),
            Row::Rule,
        ];
        select.extend(self.all_off(&[
            ("&Word", "单词"),
            ("&Line", "行"),
            ("&Paragraph", "段落"),
            ("-", ""),
            ("&Pair", "括号对"),
            // The original shows the name of the action here.
            ("Text.SelectCommand", "命令"),
            ("&Fold", "折叠块"),
            ("&Scope", "作用域"),
            ("&Indentation", "缩进块"),
        ]));
        let mut rows = vec![
            submenu(l.pick("&Select", "选择"), select).into(),
            submenu(l.pick("Select &To", "选择到"), self.all_off(SELECT_TO)).into(),
            submenu(
                l.pick("Select &Column To", "列选择到"),
                self.all_off(SELECT_COLUMN),
            )
            .into(),
            Row::Rule,
        ];
        rows.extend(self.all_off(&[
            ("Activate &Next Selection", "激活下一个选择"),
            ("Activate &Previous Selection", "激活上一个选择"),
            ("-", ""),
            ("&Lock Selection", "锁定选择"),
            ("&Drop Selection", "丢弃选择"),
        ]));
        rows.push(item(l.pick("&Cancel Selection", "取消选择"), "", CancelSelection).into());
        rows.extend(self.all_off(&[
            ("-", ""),
            ("&Split Selection", "拆分选择"),
            ("&Invert Selection", "反转选择"),
            ("&Switch Stream And Column", "切换流选择与列选择"),
            ("E&xchange Caret And Anchor", "交换光标与锚点"),
        ]));
        rows
    }

    fn goto_rows(&self) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let main = self.target_id();
        let ends = |start, end| self.all_off(&[start, end]);
        vec![
            item(l.pick("Goto &Address Bar", "转到地址栏"), "", FocusAddress)
                .room("Alt+D")
                .into(),
            Row::Rule,
            item(l.pick("Goto &Session...", "转到会话…"), "", FocusSessions)
                .room("Alt+O")
                .into(),
            self.off("Goto &Position...", "转到位置…", "Alt+G").into(),
            self.off("Goto &Symbol...", "转到符号…", "Alt+'").into(),
            Row::Rule,
            self.off("Char &Left", "向左一个字符", "").into(),
            self.off("Char &Right", "向右一个字符", "").into(),
            self.off("Line &Up", "上一行", "Up").into(),
            self.off("Line &Down", "下一行", "Down").into(),
            Row::Rule,
            submenu(
                l.pick("&Word", "单词"),
                self.all_off(&[
                    ("Previous &Word", "上一个单词"),
                    ("Previous Word &End", "上一个单词结尾"),
                    ("Previous Word &Part", "上一个单词部分"),
                    ("-", ""),
                    ("Next &Word", "下一个单词"),
                    ("Next Word &End", "下一个单词结尾"),
                    ("Next Word &Part", "下一个单词部分"),
                ]),
            )
            .into(),
            submenu(
                l.pick("&Page", "页"),
                vec![
                    item(l.pick("&Previous Page", "上一页"), "", ScrollPage(1)).into(),
                    item(l.pick("&Next Page", "下一页"), "", ScrollPage(-1)).into(),
                    Row::Rule,
                    self.off("&Previous Stuttered Page", "上一个半页", "")
                        .into(),
                    self.off("&Next Stuttered Page", "下一个半页", "").into(),
                ],
            )
            .into(),
            submenu(
                l.pick("&Paragraph", "段落"),
                ends(
                    ("&Previous Paragraph", "上一段"),
                    ("&Next Paragraph", "下一段"),
                ),
            )
            .into(),
            submenu(
                l.pick("&Command", "命令"),
                vec![
                    item(
                        l.pick("Goto &Previous Command", "转到上一条命令"),
                        "Meta+Shift+Left",
                        main.map(|_| StepPrompt(-1)),
                    )
                    .into(),
                    item(
                        l.pick("Goto &Next Command", "转到下一条命令"),
                        "Meta+Shift+Right",
                        main.map(|_| StepPrompt(1)),
                    )
                    .into(),
                ],
            )
            .into(),
            submenu(
                l.pick("&Fold", "折叠块"),
                ends(
                    ("&Previous Fold", "上一个折叠"),
                    ("&Next Fold", "下一个折叠"),
                ),
            )
            .into(),
            submenu(
                l.pick("&Scope", "作用域"),
                ends(
                    ("&Previous Scope", "上一个作用域"),
                    ("&Next Scope", "下一个作用域"),
                ),
            )
            .into(),
            submenu(
                l.pick("&Indentation", "缩进"),
                ends(
                    ("&Previous Indentation", "上一个缩进"),
                    ("&Next Indentation", "下一个缩进"),
                ),
            )
            .into(),
            Row::Rule,
            submenu(
                l.pick("&Pair", "括号对"),
                self.all_off(&[
                    ("&Start Of Pair", "括号对开头"),
                    ("&End Of Pair", "括号对结尾"),
                    ("-", ""),
                    ("&Previous Pair", "上一个括号对"),
                    ("&Next Pair", "下一个括号对"),
                ]),
            )
            .into(),
            submenu(
                l.pick("&Line", "行"),
                ends(("&Home Of Line", "行首"), ("&End Of Line", "行尾")),
            )
            .into(),
            submenu(
                l.pick("&Document", "文档"),
                vec![
                    item(l.pick("&Start Of Document", "文档开头"), "", ScrollTop).into(),
                    item(l.pick("&End Of Document", "文档结尾"), "", ScrollBottom).into(),
                ],
            )
            .into(),
        ]
    }

    pub(in crate::ui) fn pane_rows(&self) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let layout = self.docks.layout;
        // Chords with the Option key would swallow composed characters, so
        // only their column is kept.
        let panel = |label: &str, panel: Panel| {
            item(label, "", TogglePanel(panel))
                .room("Alt+W, Alt+E")
                .icon()
                .choice(layout.visible[panel as usize])
                .into()
        };
        vec![
            panel(l.pick("&Explorer", "资源管理器"), Panel::Explorer),
            panel(l.pick("&Filer", "文件管理器"), Panel::Files),
            panel(l.pick("&Outline", "历史命令"), Panel::History),
            item(l.pick("&Sender", "发送"), "", ToggleTool(true))
                .choice(layout.bottom)
                .into(),
            panel(l.pick("&Session", "会话"), Panel::Sessions),
            item("&Shell", "", ToggleTool(false))
                .choice(layout.bottom)
                .into(),
            self.off("&Transfer", "传输", "Alt+W, Alt+T").into(),
        ]
    }

    fn view_rows(&self) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let interface = &self.cfg.interface;
        // Only macOS can change the opacity of the window.
        let opacity = |percent| cfg!(target_os = "macos").then_some(Opacity(percent));
        let [menu, status, quick] = self.bar_rows();
        vec![
            self.off("&Anything Palette...", "全局面板…", "Alt+S")
                .icon()
                .into(),
            self.off("&Command Palette...", "命令面板…", "Alt+;").into(),
            self.off("&Mux/Tmux Palette...", "Mux/Tmux 面板…", "Alt+B")
                .into(),
            Row::Rule,
            self.off("Hex &Base", "十六进制基数", "").parent().into(),
            self.off("Hex &Columns", "十六进制列数", "").parent().into(),
            self.off("Hex &Group Chars", "十六进制分组", "")
                .parent()
                .into(),
            Row::Rule,
            submenu(
                l.pick("&Bars", "工具条"),
                vec![
                    menu,
                    status,
                    submenu(
                        l.pick("&Toolbar", "工具栏"),
                        self.all_off(&[
                            ("[Toolbar list is empty]", "[工具栏列表为空]"),
                            ("-", ""),
                            ("&Customize...", "自定义…"),
                        ]),
                    )
                    .into(),
                    Row::Rule,
                    quick,
                ],
            )
            .into(),
            submenu(l.pick("&Panes", "窗格"), self.pane_rows()).into(),
            Row::Rule,
            self.off("S&yntax Schemes", "语法方案", "").parent().into(),
            Row::Rule,
            item(
                l.pick("Highlight Caret &Line", "高亮光标所在行"),
                "",
                ToggleCaretLine,
            )
            .choice(interface.caret_line)
            .into(),
            Row::Rule,
            submenu(
                l.pick("&Margins", "边栏"),
                vec![
                    self.off("Margin &Blank", "空白边栏", "Alt+T, Alt+B")
                        .choice(true)
                        .into(),
                    item(l.pick("Margin &Number", "行号边栏"), "", ToggleNumbers)
                        .room("Alt+T, Alt+N")
                        .choice(self.docks.numbers)
                        .into(),
                    self.off("Margin &Fold", "折叠边栏", "Alt+T, Alt+F")
                        .choice(true)
                        .into(),
                    self.off("Margin &Symbol", "符号边栏", "Alt+T, Alt+S")
                        .into(),
                    item(l.pick("Margin &Timestamp", "时间戳边栏"), "", ToggleTime)
                        .room("Alt+T, Alt+T")
                        .choice(self.docks.timestamp)
                        .into(),
                ],
            )
            .into(),
            submenu(
                l.pick("&Symbols", "符号"),
                vec![
                    self.off("Line &Endings", "行尾符", "Alt+T, Alt+E")
                        .icon()
                        .check(false)
                        .into(),
                    Row::Rule,
                    self.off("&Column Marker", "列标记", "Alt+T, Alt+L")
                        .choice(!interface.columns.is_empty())
                        .into(),
                    self.off("&Indent Guides", "缩进参考线", "Alt+T, Alt+I")
                        .check(false)
                        .into(),
                    self.wrap_symbols(),
                ],
            )
            .into(),
            self.off("&White Spaces", "空白字符", "").parent().into(),
            Row::Rule,
            submenu(
                l.pick("&Folds", "折叠"),
                self.all_off(&[
                    ("&Fold", "折叠"),
                    ("&Unfold", "展开"),
                    ("-", ""),
                    ("Fold &Inside", "折叠内部"),
                    ("Unfold &Inside", "展开内部"),
                    ("-", ""),
                    ("Fold &All", "全部折叠"),
                    ("Unfold &All", "全部展开"),
                ]),
            )
            .into(),
            Row::Rule,
            submenu(l.pick("&Zoom", "缩放"), {
                let mut rows = self.zoom_rows();
                rows.push(Row::Rule);
                rows.push(item(l.pick("&Reset Zoom", "重置缩放"), "", Zoom(0)).into());
                rows
            })
            .into(),
            submenu(
                l.pick("Window &Opacity", "窗口不透明度"),
                vec![
                    item(l.pick("&Transparent", "透明"), "", opacity(20)).into(),
                    item(l.pick("&Translucent", "半透明"), "", opacity(50)).into(),
                    item(l.pick("&Opaque", "不透明"), "", opacity(100)).into(),
                    Row::Rule,
                    item(
                        l.pick("Custom &Opacity...", "自定义不透明度…"),
                        "",
                        Settings,
                    )
                    .into(),
                ],
            )
            .into(),
        ]
    }

    fn wrap_symbols(&self) -> Row<Command> {
        item(
            self.cfg.language.pick("&Wrap Symbols", "换行符号"),
            "",
            Command::ToggleWrapSymbols,
        )
        .room("Alt+T, Alt+W")
        .check(self.cfg.interface.show_wrap)
        .into()
    }

    fn zoom_rows(&self) -> Rows {
        let l = self.cfg.language;
        vec![
            item(l.pick("Zoom &In", "放大"), "Meta+=", Command::Zoom(1))
                .icon()
                .into(),
            item(l.pick("Zoom &Out", "缩小"), "Meta+-", Command::Zoom(-1)).into(),
        ]
    }

    fn mode_rows(&self) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        vec![
            self.off("&Remote Mode", "远程模式", "")
                .choice(self.target_id().is_some())
                .into(),
            self.off("&Local Mode", "本地模式", "Ctrl+Return").into(),
            Row::Rule,
            self.off("&Hex Edit", "十六进制编辑", "Alt+M, Alt+H").into(),
            Row::Rule,
            self.off("&Word Wrap", "自动换行", "Alt+M, Alt+W")
                .check(true)
                .into(),
            self.off("&Virtual Space", "虚拟空格", "")
                .check(false)
                .into(),
            self.off("&Multiple Caret", "多光标", "").into(),
            Row::Rule,
            item(l.pick("&Focus Mode", "专注模式"), "Meta+Shift+F", FocusMode)
                .icon()
                .into(),
            item(
                l.pick("Focus Mode &Settings...", "专注模式设置…"),
                "",
                FocusSettings,
            )
            .into(),
            Row::Rule,
            item(l.pick("&Full Screen", "全屏"), "", Fullscreen).into(),
            item(l.pick("&Always On Top", "窗口置顶"), "", ToggleOnTop)
                .choice(self.on_top)
                .into(),
            Row::Rule,
            self.off("&Lock Screen", "锁屏", "Meta+Alt+L").into(),
            Row::Rule,
            self.off("&Debug Mode", "调试模式", "").into(),
        ]
    }

    fn log_rows(&self, settings: Option<Command>) -> Rows {
        let mut rows = self.all_off(&[
            ("&Start...", "开始…"),
            ("S&top", "停止"),
            ("-", ""),
            ("&Pause", "暂停"),
            ("&Resume", "继续"),
            ("-", ""),
            ("Open &Log File", "打开日志文件"),
            ("Open Log &Folder", "打开日志文件夹"),
            ("-", ""),
        ]);
        rows.push(
            item(
                self.cfg.language.pick("&Settings...", "设置…"),
                "",
                settings,
            )
            .into(),
        );
        rows
    }

    fn binary_rows(&self, keys: &'static str) -> Rows {
        let mut binary = self.all_off(&[
            ("Send &XModem...", "发送 XModem…"),
            ("Send &YModem...", "发送 YModem…"),
            ("Send &ZModem...", "发送 ZModem…"),
            ("-", ""),
            ("Receive &XModem...", "接收 XModem…"),
            ("Receive &YModem...", "接收 YModem…"),
            ("Receive &ZModem...", "接收 ZModem…"),
        ]);
        binary.extend([Row::Rule, self.off("&Cancel", "取消", keys).into()]);
        binary
    }

    fn tool_rows(&self) -> Rows {
        let l = self.cfg.language;
        vec![
            self.off("&Sync Input...", "同步输入…", "Meta+Shift+M")
                .icon()
                .into(),
            Row::Rule,
            self.off("&OneKeys...", "一键登录…", "Meta+T, Meta+K")
                .into(),
            self.off("T&riggers...", "触发器…", "Meta+T, Meta+T").into(),
            item(l.pick("T&unnels...", "隧道…"), "", Command::Connect).into(),
            Row::Rule,
            submenu(
                l.pick("&Transfer Binary", "二进制传输"),
                self.binary_rows("Meta+C"),
            )
            .into(),
        ]
    }

    fn split_rows(&self, id: Option<u64>) -> [Row<Command>; 2] {
        // Named after the direction in which the views are laid out.
        let l = self.cfg.language;
        [
            (
                l.pick("Split View &Horizontally", "左右分屏"),
                "Meta+D",
                Axis::Across,
            ),
            (
                l.pick("Split View &Vertically", "上下分屏"),
                "Meta+Shift+D",
                Axis::Down,
            ),
        ]
        .map(|(label, keys, axis)| item(label, keys, id.map(|_| Command::Split(axis))).into())
    }

    fn window_rows(&self) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let main = self.target_id();
        let mut rows = Vec::from(self.split_rows(main));
        rows.extend([
            Row::Rule,
            self.off("Split Group &Horizontally", "左右拆分分组", "")
                .icon()
                .into(),
            self.off("Split Group &Vertically", "上下拆分分组", "")
                .into(),
            submenu(
                l.pick("&Merge To Group", "合并到分组"),
                vec![self.off("A", "A", "").choice(true).into()],
            )
            .dynamic()
            .into(),
            self.off("Close Group", "关闭分组", "Alt+W, Alt+G").into(),
            Row::Rule,
            item(
                l.pick("Activate &Next View", "激活下一个标签页"),
                "Ctrl+Tab",
                Cycle(1),
            )
            .into(),
            item(
                l.pick("Activate &Previous View", "激活上一个标签页"),
                "",
                Cycle(-1),
            )
            // The working chord, Ctrl+Shift+Tab, would widen the menu.
            .room("Alt+[")
            .into(),
            Row::Rule,
            self.off("Windows &Manager...", "窗口管理器…", "").into(),
            Row::Rule,
            self.off("[Windows list is empty]", "[窗口列表为空]", "")
                .into(),
        ]);
        rows
    }

    fn help_rows(&self) -> Rows {
        let l = self.cfg.language;
        vec![
            item(l.pick("&Help", "帮助"), "", Command::Help).into(),
            self.off(
                concat!("&About WindTermPlus ", env!("CARGO_PKG_VERSION"), "..."),
                concat!("关于 WindTermPlus ", env!("CARGO_PKG_VERSION"), "…"),
                "",
            )
            .into(),
        ]
    }

    fn bar_rows(&self) -> [Row<Command>; 3] {
        use Command::*;
        let l = self.cfg.language;
        let layout = self.docks.layout;
        [
            item(l.pick("&Menu Bar", "菜单栏"), "", ToggleMenu)
                .room("Alt+W, Alt+M")
                .choice(layout.menu)
                .into(),
            item(l.pick("&Status Bar", "状态栏"), "", ToggleStatus)
                .room("Alt+W, Alt+U")
                .choice(layout.status)
                .into(),
            item(l.pick("&Quick Bar", "快捷栏"), "", ToggleQuick)
                .room("Alt+W, Alt+Q")
                .choice(layout.quick)
                .into(),
        ]
    }

    /// The Window Layout button.
    pub(super) fn layout_rows(&self) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let layout = self.docks.layout;
        let mut rows = vec![
            item(l.pick("&Left Docks", "左侧窗格"), "", ToggleSidebar)
                .choice(layout.visible[..2].contains(&true))
                .into(),
            item(l.pick("&Right Docks", "右侧窗格"), "", ToggleRight)
                .choice(layout.visible[2..].contains(&true))
                .into(),
            item(l.pick("&Bottom Docks", "底部窗格"), "", ToggleBottom)
                .choice(layout.bottom)
                .into(),
            Row::Rule,
        ];
        rows.extend(self.bar_rows());
        rows.push(Row::Rule);
        rows.extend(self.pane_rows());
        rows
    }

    /// The gear of a dock. Its own pane is the checked one.
    pub(in crate::ui) fn dock_rows(&self, own: &[Command]) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let pane = |label: &str, command: Command| {
            item(label, "", command)
                .icon()
                .choice(own.contains(&command))
                .into()
        };
        vec![
            self.off("&Split", "拆分", "").into(),
            self.off("&Float", "浮动", "").into(),
            Row::Rule,
            pane(
                l.pick("&Explorer", "资源管理器"),
                TogglePanel(Panel::Explorer),
            ),
            pane(l.pick("&Filer", "文件管理器"), TogglePanel(Panel::Files)),
            pane(l.pick("&Outline", "历史命令"), TogglePanel(Panel::History)),
            pane(l.pick("&Sender", "发送"), ToggleTool(true)),
            pane(l.pick("&Session", "会话"), TogglePanel(Panel::Sessions)),
            pane("&Shell", ToggleTool(false)),
            self.off("&Transfer", "传输", "").into(),
        ]
    }

    /// The plus button of a tab bar.
    pub(super) fn add_rows(&self, dock: bool) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let saved = self
            .cfg
            .servers
            .iter()
            .enumerate()
            .map(|(i, server)| {
                item(
                    server.label().replace('&', "＆"),
                    "",
                    Saved(i, server.protocol),
                )
                .into()
            })
            .collect::<Rows>();
        let saved = if saved.is_empty() {
            self.all_off(&[("[Session list is empty]", "[会话列表为空]")])
        } else {
            saved
        };
        let mut rows = vec![
            item(l.pick("New Session", "新建会话"), "", Connect)
                .icon()
                .into(),
            submenu(l.pick("&All Sessions", "所有会话"), saved).into(),
            Row::Title(l.pick("Shell Sessions", "Shell 会话").into()),
        ];
        rows.extend(self.docks.shells.iter().map(|&shell| {
            let command = if dock {
                DockShellAs(shell)
            } else {
                NewShell(shell)
            };
            item(shell.label(), "", command).into()
        }));
        if !dock && !self.recent.is_empty() {
            rows.push(Row::Title(l.pick("Recent Sessions", "最近的会话").into()));
            let mut recent = self.recent_urls();
            recent.sort_by(|a, b| a.0.cmp(&b.0));
            rows.extend(recent.into_iter().map(|(_, row)| row));
        }
        rows
    }

    /// The overflow button at the end of the session toolbar.
    pub(super) fn more_rows(&self, id: Option<u64>) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let on = |command| id.map(|_| command);
        let mut rows = vec![
            item(l.pick("&Copy", "复制"), "Shift+Del", on(Copy))
                .icon()
                .into(),
            item(l.pick("&Paste", "粘贴"), "Shift+Ins", on(Paste)).into(),
        ];
        if id.is_some() {
            rows.push(self.paste_selected());
        }
        rows.extend([
            Row::Rule,
            self.off("&Save Session", "保存会话", "Meta+S").into(),
            Row::Rule,
            self.off("&Word Wrap", "自动换行", "Alt+M, Alt+W")
                .check(true)
                .into(),
            self.off("Line &Endings", "行尾符", "Alt+T, Alt+E")
                .check(false)
                .into(),
            self.wrap_symbols(),
            Row::Rule,
        ]);
        rows.extend(self.zoom_rows());
        rows.push(Row::Rule);
        rows.extend(self.split_rows(id));
        rows.push(item(l.pick("&Full Screen", "全屏"), "", Fullscreen).into());
        rows.extend(self.transfer_rows(id));
        rows
    }

    /// File transfer is only offered by sessions that can carry it out.
    fn transfer_rows(&self, id: Option<u64>) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let mut rows = Vec::new();
        match id.map(|id| &self.desk.panes[&id].target) {
            Some(target) if target.sftp_source().is_some() => {
                rows.push(Row::Rule);
                rows.push(item(l.pick("Open SFTP", "打开 SFTP"), "", Sftp).into());
            }
            Some(Target::Remote(Protocol::Sftp, _)) => rows.extend([
                Row::Rule,
                item(l.pick("Upload File...", "上传文件…"), "", Upload).into(),
                item(l.pick("Download File...", "下载文件…"), "", Download).into(),
            ]),
            _ => (),
        }
        rows
    }

    /// The menu of a tab, or of the row of one pane in the Explorer. `whole`
    /// closes every pane of a split together.
    pub(in crate::ui) fn view_menu(&self, id: u64, explorer: bool, whole: bool) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let live = self.desk.panes[&id].live();
        let color = self
            .off("Set Tab &Color", "设置标签颜色", "")
            .parent()
            .into();
        let sync = self.off("&Sync Input", "同步输入", "").parent().into();
        let rename = item(l.pick("&Rename View", "重命名标签页"), "", Rename(id)).into();
        let mut rows = if explorer {
            vec![
                color,
                Row::Rule,
                sync,
                Row::Rule,
                item(l.pick("&Duplicate View", "复制会话"), "", Duplicate(id)).into(),
                rename,
            ]
        } else {
            vec![
                color,
                sync,
                rename,
                Row::Rule,
                item(l.pick("&Duplicate Session", "复制会话"), "", Duplicate(id)).into(),
                self.off("&Duplicate SSH Channel", "复制 SSH 通道", "")
                    .into(),
            ]
        };
        rows.push(Row::Rule);
        rows.extend(self.name_rows(Some(id)));
        rows.extend([
            Row::Rule,
            item(
                l.pick("&Reconnect Session", "重新连接会话"),
                "",
                (!live).then_some(Reconnect(id)),
            )
            .icon()
            .into(),
            self.off("&Save Session", "保存会话", "Meta+S").into(),
            Row::Rule,
        ]);
        rows.extend(self.split_rows((self.desk.active_id() == Some(id)).then_some(id)));
        rows.extend([
            Row::Rule,
            self.off("&Split To Group", "拆分到分组", "")
                .parent()
                .into(),
            self.off("&Move To Group", "移动到分组", "").parent().into(),
            Row::Rule,
            item(l.pick("&Close View", "关闭标签页"), "", Close(id, whole)).into(),
            item(
                l.pick("Close &All Views", "关闭所有标签页"),
                "",
                CloseTabs(Others::All(
                    self.desk.tab_of(id).map_or(Group::Main, |t| t.group),
                )),
            )
            .into(),
            item(
                l.pick("Close All Views But &Active", "关闭其他标签页"),
                "",
                CloseTabs(Others::But(id)),
            )
            .into(),
            item(
                l.pick("Close All Views To The &Right", "关闭右侧标签页"),
                "",
                CloseTabs(Others::After(id)),
            )
            .into(),
            Row::Rule,
        ]);
        if !self.recent.is_empty() {
            rows.extend([self.reopen_row(), Row::Rule]);
        }
        rows.push(
            item(
                l.pick("Session &Settings...", "会话设置…"),
                "",
                self.session_settings(id),
            )
            .into(),
        );
        rows
    }

    pub(super) fn group_rows(&self, id: Option<u64>) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let mut rows = Vec::from(self.split_rows(id));
        rows.extend([
            Row::Rule,
            item(
                l.pick("Next Pane", "下一个窗格"),
                "Meta+]",
                id.map(|_| NextPane),
            )
            .into(),
            item(
                l.pick("Maximize or Restore Pane", "最大化或还原窗格"),
                "",
                id.map(|_| Maximize),
            )
            .into(),
        ]);
        rows
    }

    /// The context menu of the terminal text.
    pub(in crate::ui) fn terminal_rows(&self, id: u64, row: Option<i32>) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        let session = self.desk.panes[&id].session.as_ref().ok();
        let selected = session.is_some_and(|s| s.selected_text().is_some());
        let command = session.is_some_and(|s| s.command_at(row, false).is_some());
        let log = match self.session_settings(id) {
            Some(Edit(index)) => Some(LogSettings(index)),
            _ => None,
        };
        let mut rows = vec![
            item(l.pick("&Copy", "复制"), "", selected.then_some(Copy))
                .icon()
                .into(),
            item(
                l.pick("Copy &Command", "复制命令"),
                "",
                command.then_some(CopyPromptInput(row)),
            )
            .into(),
            Row::Rule,
            item(l.pick("&Paste", "粘贴"), "", Paste).into(),
            item(
                l.pick("Paste Selected Text", "粘贴选中文本"),
                "",
                selected.then_some(PasteSelection),
            )
            .into(),
            Row::Rule,
            Row::Colors(Highlight),
            item(
                l.pick("&Highlight Text...", "高亮文本…"),
                "",
                HighlightEditor,
            )
            .into(),
            Row::Rule,
            item(l.pick("&Find...", "查找…"), "", Find).into(),
            submenu(l.pick("Search &Online", "在线搜索"), self.engine_rows()).into(),
            Row::Rule,
            item(l.pick("Clear &Scrollback", "清除回滚历史"), "", Clear).into(),
            item(l.pick("Clea&r Screen", "清屏"), "", ClearScreen).into(),
            item(l.pick("Clear &All", "全部清除"), "", ClearAll).into(),
            Row::Rule,
            item(l.pick("Select &All", "全选"), "", SelectAll).into(),
            item(
                l.pick("Select &Command", "选择命令"),
                "",
                command.then_some(SelectPromptInput(row)),
            )
            .into(),
            Row::Rule,
            item(
                l.pick("Goto &Previous Command", "跳到上一条命令"),
                "",
                StepPrompt(-1),
            )
            .into(),
            item(
                l.pick("Goto &Next Command", "跳到下一条命令"),
                "",
                StepPrompt(1),
            )
            .into(),
            Row::Rule,
            self.off("Session &Triggers...", "会话触发器…", "").into(),
            Row::Rule,
            submenu(
                l.pick("&Transfer Binary", "二进制传输"),
                self.binary_rows(""),
            )
            .into(),
            Row::Rule,
            submenu(l.pick("&Log", "日志"), self.log_rows(log)).into(),
            Row::Rule,
            submenu(
                l.pick("Reset", "重置"),
                vec![
                    item(l.pick("Reset &Terminal", "重置终端"), "", ResetTerminal).into(),
                    item(l.pick("Reset &Highlights", "清除高亮"), "", ResetHighlights).into(),
                ],
            )
            .into(),
        ];
        if !self.docks.layout.menu {
            rows.push(Row::Rule);
            rows.push(item(l.pick("Show &Menu Bar", "显示菜单栏"), "", ToggleMenu).into());
        }
        rows
    }

    pub(super) fn tunnel_rows(&self) -> Rows {
        vec![
            item(
                self.cfg.language.pick("Tunnel &Settings...", "隧道设置…"),
                "",
                Command::Connect,
            )
            .into(),
        ]
    }

    fn session_settings(&self, id: u64) -> Option<Command> {
        let Target::Remote(_, active) = &self.desk.panes[&id].target else {
            return None;
        };
        // Don't resolve a session by display name or host alone. Both can be
        // shared by distinct accounts and by connections opened without saving.
        let mut matches = self
            .cfg
            .servers
            .iter()
            .enumerate()
            .filter(|(_, s)| *s == active);
        let (index, _) = matches.next()?;
        matches.next().is_none().then_some(Command::Edit(index))
    }

    #[cfg(target_os = "macos")]
    pub(in crate::ui) fn saved_menu_index(&self, ctx: &Context) -> Option<usize> {
        (0..self.cfg.servers.len())
            .find(|i| egui::Popup::is_id_open(ctx, egui::Id::new(("saved-session", i))))
    }

    /// The colour schemes of a session. Only its own scheme is available.
    pub(super) fn scheme_rows(&self, id: u64) -> Rows {
        let pane = &self.desk.panes[&id];
        let own = match pane.target {
            Target::Local(Shell::Cmd, ..) => "cmd",
            Target::Local(Shell::Wsl, ..) => "linux",
            Target::Local(..) if cfg!(windows) => "powershell",
            Target::Local(..) => std::env::consts::OS,
            _ => "linux",
        };
        let row = |name: &'static str| {
            let command = match name {
                "none" => Some(Command::Plain(id, true)),
                _ if name == own => Some(Command::Plain(id, false)),
                _ => None,
            };
            let on = if pane.plain { "none" } else { own };
            item(name, "", command).choice(name == on).into()
        };
        let names = [
            "cmd",
            "dumb",
            "linux",
            "macos",
            "none",
            "powershell",
            "routeros",
        ];
        names.into_iter().map(row).collect()
    }

    /// The context menu of an installed shell, which has no saved settings.
    /// A folder has nothing to open.
    pub(in crate::ui) fn shell_rows(&self, shell: Option<Shell>) -> Rows {
        use Command::*;
        let l = self.cfg.language;
        vec![
            item(l.pick("&Open", "打开"), "", shell.map(NewShell)).into(),
            Row::Rule,
            self.off("&Duplicate", "复制会话", "").icon().into(),
            self.off("&Move To...", "移动到…", "").into(),
            self.off("&Remove", "移除", "").into(),
            Row::Rule,
            item(l.pick("&New Session", "新建会话"), "", Connect).into(),
            self.off("&Import", "导入", "").parent().into(),
            Row::Rule,
            item(l.pick("&Property", "属性"), "", shell.map(|_| EditDefaults))
                .room("Alt+P")
                .into(),
        ]
    }

    /// The context menu of a saved session.
    pub(in crate::ui) fn saved_menu(
        &self,
        response: &egui::Response,
        index: usize,
        p: Palette,
        pending: &mut Option<Command>,
    ) {
        use Command::*;
        use egui::{Modifiers, Popup};
        let l = self.cfg.language;
        let server = &self.cfg.servers[index];
        let id = egui::Id::new(("saved-session", index));
        let ctx = &response.ctx;
        if Popup::is_id_open(ctx, id) && pending.is_none() {
            // A focused item owns Return.
            let idle = ctx.memory(|m| m.focused().is_none());
            let pressed = ctx.input_mut(|input| {
                [
                    (Modifiers::ALT, Key::Enter, Edit(index)),
                    (Modifiers::COMMAND, Key::D, DuplicateSaved(index)),
                    (Modifiers::NONE, Key::Delete, Delete(index)),
                    (Modifiers::NONE, Key::Enter, Saved(index, server.protocol)),
                ]
                .into_iter()
                .filter(|(mods, key, _)| idle || *key != Key::Enter || mods.alt)
                .find_map(|(mods, key, cmd)| input.consume_key(mods, key).then_some(cmd))
            });
            if pressed.is_some() {
                *pending = pressed;
                Popup::close_id(ctx, id);
                return;
            }
        }
        let rows = || {
            let open = item(l.pick("&Open", "打开"), "", Saved(index, server.protocol));
            let open = if server.options.sftp {
                open.with(vec![
                    item(
                        l.pick("Open &SSH", "打开 SSH"),
                        "",
                        Saved(index, Protocol::Ssh),
                    )
                    .into(),
                    item(
                        l.pick("Open S&FTP", "打开 SFTP"),
                        "",
                        Saved(index, Protocol::Sftp),
                    )
                    .into(),
                ])
            } else {
                open
            };
            vec![
                open.into(),
                Row::Rule,
                item(l.pick("&Duplicate", "复制会话"), "", DuplicateSaved(index))
                    .icon()
                    .into(),
                item(l.pick("&Move To...", "移动到…"), "", MoveSaved(index)).into(),
                item(l.pick("&Remove", "移除"), "", Delete(index)).into(),
                Row::Rule,
                item(l.pick("&New Session", "新建会话"), "", Connect).into(),
                self.off("&Import", "导入", "").parent().into(),
                Row::Rule,
                item(l.pick("&Property", "属性"), "", Edit(index)).into(),
            ]
        };
        let chosen = popup::show(Popup::context_menu(response).id(id), p, rows);
        if chosen.is_some() {
            *pending = chosen;
        }
    }
}

const SELECT_TO: &[(&str, &str)] = &[
    ("Previous &Char", "上一个字符"),
    ("Previous &Word", "上一个单词"),
    ("Previous Word &End", "上一个单词结尾"),
    ("Previous Word &Part", "上一个单词部分"),
    ("Previous &Line", "上一行"),
    ("Previous &Page", "上一页"),
    ("Previous &Pair", "上一个括号对"),
    ("Previous &Paragraph", "上一段"),
    ("Previous &Fold", "上一个折叠"),
    ("Previous &Scope", "上一个作用域"),
    ("Previous &Stuttered Page", "上一个半页"),
    ("Previous &Indentation", "上一个缩进"),
    ("-", ""),
    ("Next &Char", "下一个字符"),
    ("Next &Word", "下一个单词"),
    ("Next Word &End", "下一个单词结尾"),
    ("Next Word &Part", "下一个单词部分"),
    ("Next &Line", "下一行"),
    ("Next &Page", "下一页"),
    ("Next &Pair", "下一个括号对"),
    ("Next &Paragraph", "下一段"),
    ("Next &Fold", "下一个折叠"),
    ("Next &Scope", "下一个作用域"),
    ("Next &Stuttered Page", "下一个半页"),
    ("Next &Indentation", "下一个缩进"),
    ("-", ""),
    ("Start Of &Pair", "括号对开头"),
    ("Home Of &Line", "行首"),
    ("Start Of &Document", "文档开头"),
    ("-", ""),
    ("End Of &Pair", "括号对结尾"),
    ("End Of &Line", "行尾"),
    ("End Of &Document", "文档结尾"),
];

const SELECT_COLUMN: &[(&str, &str)] = &[
    ("Previous &Char", "上一个字符"),
    ("Previous &Line", "上一行"),
    ("Previous &Page", "上一页"),
    ("Previous &Paragraph", "上一段"),
    ("-", ""),
    ("Next &Char", "下一个字符"),
    ("Next &Line", "下一行"),
    ("Next &Page", "下一页"),
    ("Next &Paragraph", "下一段"),
    ("-", ""),
    ("&Home Of Line", "行首"),
    ("&End Of Line", "行尾"),
];
