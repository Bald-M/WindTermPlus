use super::*;

fn typography(s: &mut Sheet<'_>, cfg: &mut Settings) {
    let l = s.lang;
    let opt = &mut cfg.interface;
    s.group_box(l.pick("Features", "功能"), 9., 166.);
    s.pref_locked(
        40.,
        l.pick("Activate &multiple carets", "激活多个插入符"),
        false,
        s.note(),
    );
    s.pref_check(
        70.,
        l.pick("&Alternate line background color", "交替显示行背景色"),
        &mut opt.alternate_rows,
    );
    s.pref_check(
        100.,
        l.pick("Automatically &copy selection", "自动复制选区"),
        &mut opt.local_copy,
    );
    s.pref_locked(
        130.,
        l.pick("&Hide cursor when typing", "输入时隐藏鼠标指针"),
        false,
        s.note(),
    );
    s.group_box(l.pick("Spacing", "间距"), 172., 269.);
    for (y, name) in [
        (203., l.pick("&Line spacing:", "行间距:")),
        (233., l.pick("&Character spacing:", "字符间距:")),
    ] {
        s.caption(12., y + 12., name);
        s.fixed_number(s.pref(148., y), l.pick("Automatic", "自动"), s.note());
    }
    s.group_box(l.pick("Zoom", "缩放"), 275., 342.);
    s.caption(12., 318., l.pick("&Zoom level:", "缩放等级:"));
    let mut level = cfg.font_size - 13.;
    let original = level;
    s.number(s.pref(98., 306.), &mut level, -3.0..=19., 1., "");
    if original != level {
        cfg.font_size = level + 13.;
    }
}

fn binary(s: &mut Sheet<'_>) {
    let l = s.lang;
    s.group_box(l.pick("Binary", "二进制"), 9., 166.);
    for (i, (name, val)) in [
        (l.pick("Binary &base:", "进制:"), "16"),
        (l.pick("Binary &columns:", "列数:"), "16"),
        (l.pick("Binary &division columns:", "分隔列:"), "4"),
        (l.pick("Binary &grouped characters:", "分组字符数:"), "1"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 40. + i as f32 * 30.;
        s.caption(12., y + 12., name);
        s.fixed_number(s.pref(205., y), val, s.note());
    }
    s.fixed_check(
        172.,
        l.pick("&Alternate column background color", "交替显示列背景色"),
        true,
        s.note(),
    );
}

fn caret(s: &mut Sheet<'_>, cfg: &mut Settings) {
    use crate::Cursor::*;
    let l = s.lang;
    s.group_box(l.pick("Caret", "插入符"), 9., 164.);
    let left = if l == Language::English { 69. } else { 82. };
    s.caption(12., 51.5, l.pick("&Shape:", "形状:"));
    let shapes = [Block, Bar, Underline];
    if let Some(i) = s.combo(
        s.pref(left, 40.).with_max_y(s.at(0., 63.).y),
        &[
            l.pick("Block", "方块"),
            l.pick("Bar", "竖线"),
            l.pick("Underline", "下划线"),
        ],
        shapes
            .iter()
            .position(|style| *style == cfg.cursor)
            .unwrap_or_default(),
    ) {
        cfg.cursor = shapes[i];
    }
    s.caption(12., 80.5, l.pick("&Blink:", "闪烁"));
    if let Some(i) = s.combo(
        s.pref(left, 69.).with_max_y(s.at(0., 92.).y),
        &[l.pick("No", "否"), l.pick("Yes", "是")],
        usize::from(cfg.blink),
    ) {
        cfg.blink = i == 1;
    }
    s.caption(12., 110., l.pick("&Period:", "周期:"));
    s.number(
        s.pref(left, 98.),
        &mut cfg.interface.blink_period,
        0.1..=5.,
        0.1,
        l.pick(" seconds", " 秒"),
    );
    s.caption(12., 140., l.pick("&Width:", "宽度:"));
    s.number(
        s.pref(left, 128.),
        &mut cfg.interface.caret_width,
        0.5..=5.,
        0.1,
        l.pick(" pixels", " 像素"),
    );
}

fn font(s: &mut Sheet<'_>, cfg: &mut Settings) {
    let l = s.lang;
    s.group_box(l.pick("Default Font", "默认字体"), 9., 241.);
    s.caption(
        12.,
        48.,
        l.pick(
            "Bold type indicates fixed-width fonts:",
            "粗体表示等宽字体:",
        ),
    );
    for (i, (name, value)) in [
        (l.pick("Font family &1:", "字体 1:"), "Roboto Mono"),
        (l.pick("Font family &2:", "字体 2:"), ""),
        (l.pick("Font family &3:", "字体 3:"), ""),
        (l.pick("Font family &4:", "字体 4:"), ""),
        (l.pick("Font &weight:", "字重:"), l.pick("Normal", "常规")),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 62. + i as f32 * 29.;
        s.caption(12., y + 11.5, name);
        s.inactive_field(s.pref(119., y), value, true, s.note());
    }
    s.caption(12., 218., l.pick("Font &size:", "字号:"));
    s.number_box(
        s.pref(119., 206.),
        &mut cfg.font_size,
        10.0..=32.,
        1.,
        l.pick(" pixels", " 像素"),
        true,
    );
    s.fixed_check(
        247.,
        l.pick("&Prefer theme fonts", "优先使用主题字体"),
        true,
        l.pick(
            "The interface uses the bundled Roboto Mono and the system fallback for CJK text.",
            "界面使用内置 Roboto Mono，中日韩文字使用系统后备字体。",
        ),
    );
}

fn highlight(s: &mut Sheet<'_>, opt: &mut crate::Interface) {
    let l = s.lang;
    s.group_box(l.pick("Highlight", "高亮"), 9., 196.);
    s.pref_check(
        40.,
        l.pick("Highlight the caret &line", "高亮插入符所在行"),
        &mut opt.caret_line,
    );
    s.pref_locked(
        70.,
        l.pick("Highlight the caret &word", "高亮插入符所在词"),
        false,
        s.note(),
    );
    s.pref_locked(
        100.,
        l.pick("Highlight the current &fold", "高亮当前折叠"),
        false,
        s.note(),
    );
    s.pref_check(
        130.,
        l.pick("Highlight the current &prompt", "高亮当前提示符"),
        &mut opt.highlight_prompt,
    );
    s.pref_locked(
        160.,
        l.pick("Highlight the incremental &search", "高亮增量搜索"),
        true,
        l.pick(
            "Matches are highlighted while searching.",
            "搜索时高亮匹配项。",
        ),
    );
}

fn wrap(s: &mut Sheet<'_>, opt: &mut crate::Interface) {
    let l = s.lang;
    s.group_box(l.pick("Wrap", "换行"), 9., 105.);
    s.caption(12., 51.5, l.pick("Wrap &mode:", "换行模式:"));
    s.fixed(
        s.pref(105., 40.),
        l.pick("Wrap by character", "按字符换行"),
        true,
    );
    s.caption(12., 81., l.pick("Wrap &column:", "换行列:"));
    s.fixed_number(
        s.pref(105., 69.),
        l.pick("Window edge", "窗口边缘"),
        s.note(),
    );
    s.check(
        111.,
        l.pick("Show wrap &symbols", "显示换行符"),
        &mut opt.show_wrap,
    );
    s.group_box(l.pick("Column Marker", "列标记"), 141., 237.);
    s.caption(12., 184., l.pick("&Columns:", "列:"));
    s.edit(
        s.pref(112., 172.),
        &mut opt.columns,
        "80, 100, 120, ...",
        false,
    );
    s.caption(12., 213.5, l.pick("&Marker style:", "标记样式:"));
    s.fixed(s.pref(112., 202.), l.pick("Line marker", "竖线"), true);
    s.check(
        243.,
        l.pick("Show column &markers", "显示列标记"),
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
        Wrap => wrap(s, &mut cfg.interface),
        _ => unreachable!(),
    }
}
