use super::*;

fn typography(s: &mut Sheet<'_>, cfg: &mut Settings) {
    let l = s.lang;
    let opt = &mut cfg.interface;
    s.group_box(l.pick("Features", "特征"), 9., 166.);
    s.pref_locked(
        40.,
        l.pick("Activate &multiple carets", "激活多个插入符号(&M)"),
        false,
        s.note(),
    );
    s.pref_check(
        70.,
        l.pick("&Alternate line background color", "交替行背景色(&A)"),
        &mut opt.alternate_rows,
    );
    s.pref_check(
        100.,
        l.pick("Automatically &copy selection", "自动复制选定内容(&C)"),
        &mut opt.local_copy,
    );
    s.pref_check(
        130.,
        l.pick("&Hide cursor when typing", "键入时隐藏光标(&H)"),
        &mut opt.hide_pointer,
    );
    s.group_box(l.pick("Spacing", "间距"), 172., 269.);
    for (y, name, suffix, value) in [
        (
            203.,
            l.pick("&Line spacing:", "行距:(&L)"),
            l.pick(" line height", " 行高"),
            &mut opt.line_spacing,
        ),
        (
            233.,
            l.pick("&Character spacing:", "字符间距:(&C)"),
            l.pick(" character width", " 字符宽度"),
            &mut opt.character_spacing,
        ),
    ] {
        s.caption(12., y + 12., name);
        s.number_or(
            s.pref(l.at(148., 93.), y),
            value,
            0.0..=2.,
            0.01,
            suffix,
            l.pick("Automatic", "自动"),
        );
    }
    s.group_box(l.pick("Zoom", "缩放"), 275., 342.);
    s.caption(12., 318., l.pick("&Zoom level:", "缩放级别:(&Z)"));
    let base = opt.font_base();
    let mut level = cfg.font_size - base;
    let original = level;
    s.number(
        s.pref(l.at(98., 93.), 306.),
        &mut level,
        (6. - base)..=(72. - base),
        1.,
        "",
    );
    if original != level {
        cfg.font_size = level + base;
    }
}

fn binary(s: &mut Sheet<'_>) {
    let l = s.lang;
    s.group_box(l.pick("Binary", "二进制"), 9., 166.);
    for (i, (name, val)) in [
        (l.pick("Binary &base:", "进制数:(&B)"), "16"),
        (l.pick("Binary &columns:", "每行列数:(&C)"), "16"),
        (l.pick("Binary &devision columns:", "分隔列数:(&D)"), "4"),
        (l.pick("Binary &grouped characters:", "分组字符:(&G)"), "1"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 40. + i as f32 * 30.;
        s.caption(12., y + 12., name);
        s.fixed_number(s.pref(l.at(205., 93.), y), val, s.note());
    }
    s.fixed_check(
        172.,
        l.pick("&Alternate column background color", "交替列背景色(&A)"),
        true,
        s.note(),
    );
}

fn caret(s: &mut Sheet<'_>, cfg: &mut Settings) {
    use crate::Cursor::*;
    let l = s.lang;
    s.group_box(l.pick("Caret", "插入符"), 9., 164.);
    let left = if l == Language::English { 69. } else { 70. };
    s.caption(12., 51.5, l.pick("&Shape:", "形状:(&S)"));
    let r = s.pref(left, 40.).with_max_y(s.at(0., 63.).y);
    s.option(
        r,
        &mut cfg.cursor,
        &[
            (Bar, l.pick("Line", "竖线")),
            (Block, l.pick("Block", "块")),
            (Rectangle, l.pick("Rectangle", "矩形")),
            (Underline, l.pick("Underline", "下划线")),
        ],
    );
    s.caption(12., 80.5, l.pick("&Blink:", "闪烁:(&B)"));
    let r = s.pref(left, 69.).with_max_y(s.at(0., 92.).y);
    s.option(
        r,
        &mut cfg.blink,
        &[(true, l.pick("Yes", "是")), (false, l.pick("No", "否"))],
    );
    s.caption(12., 110., l.pick("&Period:", "周期:(&P)"));
    // Earlier versions allowed longer periods. Showing the page must not change one.
    let longest = cfg.interface.blink_period.max(1.);
    s.number_or(
        s.pref(left, 98.),
        &mut cfg.interface.blink_period,
        0.0..=longest,
        0.1,
        l.pick(" seconds", " 秒"),
        l.pick("Fast", "快速"),
    );
    s.caption(12., 140., l.pick("&Width:", "宽度:(&W)"));
    s.number_or(
        s.pref(left, 128.),
        &mut cfg.interface.caret_width,
        0.0..=5.,
        0.1,
        l.pick(" pixels", " 像素"),
        l.pick("Hidden", "隐藏"),
    );
    if cfg.cursor != Bar {
        s.explain(
            s.pref(left, 128.),
            l.pick("Only the line shape has a width.", "仅竖线形状使用此宽度。"),
        );
    }
}

fn font(s: &mut Sheet<'_>, cfg: &mut Settings) {
    let l = s.lang;
    // Only a disabled number field of the dark theme is two points lower.
    let grown = if s.p.dark && cfg.interface.theme_fonts {
        0.
    } else {
        2.
    };
    s.group_box(l.pick("Default Font", "默认字体"), 9., 241. + grown);
    s.caption(
        12.,
        48.,
        l.pick(
            "Bold type indicates fixed-width fonts:",
            "粗体表示固定宽度字体:",
        ),
    );
    let bundled = l.pick(
        "The interface uses the bundled Roboto Mono and the system fallback for CJK text.",
        "界面使用内置 Roboto Mono，中日韩文字使用系统后备字体。",
    );
    for (i, (name, value)) in [
        (l.pick("Font family &1:", "字体系列 &1:"), "Roboto Mono"),
        (l.pick("Font family &2:", "字体系列 &2:"), ""),
        (l.pick("Font family &3:", "字体系列 &3:"), ""),
        (l.pick("Font family &4:", "字体系列 &4:"), ""),
        (
            l.pick("Font &weight:", "字体粗细:(&W)"),
            l.pick("Normal", "常规"),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 62. + i as f32 * 29.;
        s.caption(12., y + 11.5, name);
        s.inactive_field(s.pref(l.at(119., 93.), y), value, true, bundled);
    }
    s.caption(
        12.,
        218. + grown / 2.,
        l.pick("Font &size:", "字体大小:(&S)"),
    );
    let r = s.pref(l.at(119., 93.), 206. + grown / 2.);
    let pixels = l.pick(" pixels", " 像素");
    let opt = &mut cfg.interface;
    let old = opt.font_base();
    if opt.theme_fonts {
        s.inactive_number(
            r,
            &format!("{old}{pixels}"),
            l.pick(
                "Turn off Prefer theme fonts to change the size.",
                "取消“首选主题字体”后可更改字体大小。",
            ),
        );
    } else {
        s.number(r, &mut opt.base_size, 6.0..=72., 1., pixels);
    }
    s.check(
        247. + grown,
        l.pick("&Prefer theme fonts", "首选主题字体(&P)"),
        &mut opt.theme_fonts,
    );
    // The zoom level on the Text page is relative to this size.
    let change = opt.font_base() - old;
    if change != 0. {
        cfg.font_size = (cfg.font_size + change).clamp(6., 72.);
    }
}

fn highlight(s: &mut Sheet<'_>, opt: &mut crate::Interface) {
    let l = s.lang;
    s.group_box(l.pick("Highlight", "高亮"), 9., 196.);
    s.pref_check(
        40.,
        l.pick("Highlight the caret &line", "高亮插入符所在行(&L)"),
        &mut opt.caret_line,
    );
    s.pref_check(
        70.,
        l.pick("Highlight the caret &word", "高亮插入符所在词(&W)"),
        &mut opt.caret_word,
    );
    s.pref_locked(
        100.,
        l.pick("Highlight the current &fold", "高亮当前折叠(&F)"),
        false,
        s.note(),
    );
    s.pref_check(
        130.,
        l.pick("Highlight the current &pair", "高亮当前配对(&P)"),
        &mut opt.highlight_pair,
    );
    s.pref_check(
        160.,
        l.pick("Highlight the incremental &search", "高亮增量搜索(&S)"),
        &mut opt.incremental_search,
    );
}

fn wrap(s: &mut Sheet<'_>, cfg: &mut Settings) {
    use crate::MarkerStyle;
    let l = s.lang;
    let left = l.at(105., 93.);
    s.group_box(l.pick("Wrap", "换行"), 9., 105.);
    s.caption(12., 51.5, l.pick("Wrap &mode:", "换行模式:(&M)"));
    let r = s.pref(left, 40.);
    s.option(
        r,
        &mut cfg.session_defaults.local.wrap,
        &[
            (false, l.pick("No wrap", "不换行")),
            (true, l.pick("Wrap by character", "按字符换行")),
        ],
    );
    s.explain(
        r,
        l.pick(
            "Applies to new local sessions. A remote session has its own setting.",
            "应用于新的本地会话。远程会话在会话设置中单独设定。",
        ),
    );
    let opt = &mut cfg.interface;
    s.caption(12., 81., l.pick("Wrap &column:", "换行列:(&C)"));
    let mut column = f32::from(opt.wrap_column);
    s.number_or(
        s.pref(left, 69.),
        &mut column,
        0.0..=10_000.,
        1.,
        l.pick(" columns", " 列"),
        l.pick("Window edge", "窗口边缘"),
    );
    opt.wrap_column = column as u16;
    s.check(
        111.,
        l.pick("Show wrap &symbols", "显示换行符(&S)"),
        &mut opt.show_wrap,
    );
    let left = l.at(112., 93.);
    s.group_box(l.pick("Column Marker", "列标记"), 141., 237.);
    s.caption(12., 184., l.pick("&Columns:", "列:(&C)"));
    s.edit(
        s.pref(left, 172.),
        &mut opt.columns,
        "80, 100, 120, ...",
        false,
    );
    s.caption(12., 213.5, l.pick("&Marker style:", "标记样式:(&M)"));
    let r = s.pref(left, 202.);
    s.option(
        r,
        &mut opt.marker_style,
        &[
            (
                MarkerStyle::Background,
                l.pick("Background marker", "背景标记"),
            ),
            (MarkerStyle::Line, l.pick("Line marker", "行标记")),
        ],
    );
    s.check(
        243.,
        l.pick("Show column &markers", "显示列标记(&M)"),
        &mut opt.show_markers,
    );
}

pub(super) fn show(s: &mut Sheet<'_>, cfg: &mut Settings, page: Page) {
    use Page::*;
    match page {
        Text => typography(s, cfg),
        Binary => binary(s),
        Cursor => caret(s, cfg),
        Font => font(s, cfg),
        Highlight => highlight(s, &mut cfg.interface),
        Wrap => wrap(s, cfg),
        _ => unreachable!(),
    }
}
