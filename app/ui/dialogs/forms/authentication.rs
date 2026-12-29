use super::*;
use crate::connection::Platform;
use controls::Sheet;

pub(super) fn platforms(sheet: &mut Sheet<'_>, platform: &mut Platform, y: f32, bottom: f32) {
    let all = [Platform::Mac, Platform::Linux, Platform::Windows];
    let tabs = [
        ("&macOS", 0., 9.),
        ("&Linux", 54., 8.),
        ("&Windows", 107., 8.34375),
    ];
    let mut current = all.iter().position(|v| v == platform).unwrap_or(0);
    tab_panel(sheet, tabs, 175., &mut current, y, bottom);
    *platform = all[current];
}

/// Three tabs above a framed page, as (name, left edge, text inset).
/// The shelf below them is `end` points wide.
pub(super) fn tab_panel(
    sheet: &mut Sheet<'_>,
    tabs: [(&str, f32, f32); 3],
    end: f32,
    current: &mut usize,
    y: f32,
    bottom: f32,
) {
    let p = sheet.p;
    let h = if p.dark { 24. } else { 27. };
    sheet.frame(y + h, bottom - y - h);
    let shelf = Rect::from_min_size(sheet.at(0., y), vec2(end, h));
    if p.dark {
        // Only an active outside tab continues the panel's upright edge.
        let left = if *current == 0 { 1. } else { 0. };
        let right = if *current == 2 { end - 1. } else { end };
        sheet.ui.painter().rect_filled(
            Rect::from_min_max(sheet.at(left, y + h), sheet.at(right, y + h + 1.)),
            0.,
            p.raised,
        );
    } else {
        sheet.ui.painter().rect_filled(shelf, 0., p.line);
    }
    for (i, (name, start, inset)) in tabs.into_iter().enumerate() {
        let (first, last) = (i == 0, i == 2);
        let stop = match tabs.get(i + 1) {
            Some(next) => next.1 - 1.,
            None if p.dark => end,
            None => end - 1.,
        };
        let r = Rect::from_min_size(sheet.at(start, y), vec2(stop - start, h));
        let response = hit(sheet.ui, r, &name.replace('&', ""));
        if response.clicked() {
            *current = i;
        }
        let hot = response.hovered();
        let selected = *current == i;
        let brush = sheet.ui.painter();
        if p.dark {
            // The selected tab owns the separator immediately before it.
            let tab = if selected && !first {
                r.with_min_x(r.left() - 1.)
            } else {
                r
            };
            let fill = if hot { p.line } else { p.inactive_tab };
            brush.rect_filled(tab, 0., fill);
            if selected {
                let left = tab.left() + if first { 1. } else { 0. };
                let right = tab.right() - if last { 1. } else { 0. };
                brush.rect_filled(
                    tab.with_min_x(left)
                        .with_max_x(right)
                        .with_min_y(tab.top() + 1.),
                    0.,
                    p.tab(),
                );
            }
        } else {
            let tab = if first {
                r.with_min_x(r.left() + 1.)
            } else {
                r
            };
            if !selected {
                let fill = if hot { p.tab() } else { theme::hex(0xdcdcdc) };
                brush.rect_filled(tab.with_max_y(tab.bottom() - 1.), 0., fill);
            } else if last {
                let tab = tab.with_max_x(shelf.right());
                brush.rect_filled(tab, 0., p.raised);
                brush.rect_filled(tab.with_max_y(tab.bottom() - 1.), 0., p.tab());
            } else {
                brush.rect_filled(tab.translate(vec2(0., 1.)), 0., p.tab());
            }
        }
        // The trailing light tab expands to the right instead of dropping a point.
        let inset = inset + if last && selected && !p.dark { 0.5 } else { 0. };
        let offset = if selected && (p.dark || !last) {
            1.
        } else {
            0.
        };
        controls::label(
            sheet.ui,
            r.left_center() + vec2(inset, offset - if p.dark { 0. } else { 0.5 }),
            name,
            if selected && p.dark {
                egui::Color32::WHITE
            } else {
                p.text
            },
        );
    }
}

pub(super) fn authentication(
    ui: &mut Ui,
    p: Palette,
    draft: &mut Server,
    form: &mut ConnectionForm,
    bottom: f32,
) {
    // Half of any height beyond the regular window goes to the framed area.
    let regular = if p.dark { 524. } else { 521. };
    let grown = ((bottom - regular) / 2.).floor().max(0.);
    let sheet = &mut Sheet::new(ui, p, 414. + grown);
    sheet.session_fields(&mut form.visited_fields, false);
    let lang = sheet.lang;
    sheet.caption(
        0.,
        17.,
        lang.pick("Automatic authentication methods:", "自动认证方式:"),
    );
    let options = &mut draft.options;
    for (index, (name, checked)) in [
        (
            lang.pick("Attempt &password authentication", "尝试密码认证"),
            &mut options.password,
        ),
        (
            lang.pick("Attempt &public-key authentication", "尝试公钥认证"),
            &mut options.public_key,
        ),
        (
            lang.pick(
                "Attempt &keyboard-interactive authentication",
                "尝试键盘交互认证",
            ),
            &mut options.interactive,
        ),
        (
            lang.pick(
                "Attempt &gssapi-with-mic authentication",
                "尝试 gssapi-with-mic 认证",
            ),
            &mut options.gssapi,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        sheet.check(31. + index as f32 * 30., name, checked);
    }
    sheet.caption(
        0.,
        159.,
        lang.pick("When session is authenticating:", "当会话正在认证时:"),
    );
    sheet.fixed_check(
        173.,
        lang.pick("&Verifying the server's fingerprint", "验证服务器指纹"),
        true,
        lang.pick(
            "The system SSH client verifies host keys according to your SSH configuration.",
            "主机密钥验证由系统 SSH 客户端依照 SSH 配置执行。",
        ),
    );
    let extra = if p.dark { 0. } else { 3. };
    let after = grown + if p.dark { 0. } else { -2. };
    let before = form.platform;
    let previous = sheet.ui.make_persistent_id(("identity", before as usize));
    let focused = sheet
        .ui
        .memory(|m| m.has_focus(previous) || m.had_focus_last_frame(previous));
    platforms(sheet, &mut form.platform, 204., 309. + after);
    sheet.caption(
        10.,
        246. + extra,
        lang.pick("&Identity file for authentication:", "用于认证的身份文件:"),
    );
    let identity = sheet.row(10., 260. + extra, sheet.width() - 20.);
    let path = draft.identity_for(form.platform);
    // Each platform owns its cursor and undo stack for this draft only.
    let slot = form.platform as usize;
    let id = sheet.ui.make_persistent_id(("identity", slot));
    let editor = if form.platform == Platform::HOST {
        sheet.path_with_hint(identity, path, false, "", Some(id))
    } else {
        // A local file picker cannot resolve paths on another platform.
        sheet.edit_with_id(identity, path, "", false, Some(id))
    };
    if before != form.platform && focused {
        editor.request_focus();
    }
    sheet.caption(
        0.,
        323. + after,
        lang.pick("&Execute command after authentication:", "认证后执行命令:"),
    );
    let cmd = sheet.row(0., 337. + after, sheet.width() - 112.);
    let tip = lang.pick(
        "Run one line in the remote POSIX shell after SSH authentication. Saved as plain text and visible in process arguments. Do not enter secrets.",
        "SSH 认证后在远端 POSIX Shell 中执行一行命令。命令以明文保存并出现在进程参数中，请勿填写密码等敏感信息。",
    );
    let options = &mut draft.options;
    // The identity picker adds one extra widget only on the host platform.
    let command_id = sheet.ui.make_persistent_id("startup-command");
    sheet
        .edit_with_id(
            cmd,
            &mut options.startup_command,
            "",
            false,
            Some(command_id),
        )
        .on_hover_text(tip);
    let delay = sheet.row(sheet.width() - 106., 337. + after, 106.);
    let mut seconds = f32::from(options.startup_delay);
    sheet.formatted_number(
        delay,
        &mut seconds,
        0.0..=65535.0,
        1.,
        (lang.pick("Delay: ", "延迟: "), lang.pick("s", "秒")),
        "",
    );
    options.startup_delay = seconds as u16;
    sheet.explain(delay, tip);
    sheet.caption(
        0.,
        375. + after,
        lang.pick("Saved automatic authentication:", "已保存的自动认证:"),
    );
    let half = ((sheet.width() - 6.) * 0.5).floor();
    let left = sheet.row(0., 389. + after, half + 1.);
    let right = sheet.row(half + 7., 389. + after, sheet.width() - half - 7.);
    let view = controls::button(sheet.ui, p, left, lang.pick("&View", "查看"), false, true);
    let clear = controls::button(sheet.ui, p, right, lang.pick("&Clear", "清除"), false, true);
    egui::Popup::menu(&view).show(|ui| {
        ui.set_max_width(350.);
        ui.label(lang.pick("Identity files", "身份文件"));
        for (os, name) in [
            (Platform::Mac, "macOS"),
            (Platform::Linux, "Linux"),
            (Platform::Windows, "Windows"),
        ] {
            let path = draft.identity_for(os);
            ui.label(format!(
                "{} · {}",
                name,
                if path.is_empty() {
                    lang.pick("SSH configuration", "SSH 配置")
                } else {
                    path.as_str()
                }
            ));
        }
        ui.label(lang.pick(
            "Passwords and key contents are never stored.",
            "应用不保存密码或密钥内容。",
        ));
    });
    egui::Popup::menu(&clear).show(|ui| {
        ui.set_max_width(300.);
        ui.label(lang.pick(
            "Clear the three file paths in this draft? Files on disk will not be deleted.",
            "清除此草稿中的三个文件路径？磁盘文件将保留。",
        ));
        if ui.button(lang.pick("Clear paths", "清除路径")).clicked() {
            draft.identity.clear();
            draft.options.other_identities = Default::default();
            ui.close();
        }
    });
}
