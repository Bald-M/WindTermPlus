use super::*;
use crate::connection::Platform;
use controls::Sheet;

pub(super) fn platforms(sheet: &mut Sheet<'_>, platform: &mut Platform, y: f32, bottom: f32) {
    let p = sheet.p;
    let h = if p.dark { 24. } else { 27. };
    sheet.frame(y + h, bottom - y - h);
    let shelf = Rect::from_min_size(sheet.at(0., y), vec2(175., h));
    if p.dark {
        sheet.ui.painter().rect_filled(
            Rect::from_min_size(sheet.at(1., y + h), vec2(174., 1.)),
            0.,
            p.raised,
        );
    } else {
        sheet.ui.painter().rect_filled(shelf, 0., p.line);
    }
    for (choice, name, start, width) in [
        (Platform::Mac, "&macOS", 0., 53.),
        (Platform::Linux, "&Linux", 54., 52.),
        (
            Platform::Windows,
            "&Windows",
            107.,
            if p.dark { 68. } else { 67. },
        ),
    ] {
        let r = Rect::from_min_size(sheet.at(start, y), vec2(width, h));
        if hit(sheet.ui, r, &name[1..]).clicked() {
            *platform = choice;
        }
        let selected = *platform == choice;
        if p.dark {
            sheet.ui.painter().rect_filled(r, 0., p.inactive_tab);
        } else if !selected {
            sheet
                .ui
                .painter()
                .rect_filled(r.with_max_y(r.bottom() - 1.), 0., theme::hex(0xdcdcdc));
        }
        if selected {
            sheet.ui.painter().rect_filled(
                Rect::from_min_max(r.min + vec2(1., 1.), r.max + vec2(0., 1.)),
                0.,
                p.tab(),
            );
        }
        controls::label(
            sheet.ui,
            r.left_center()
                + vec2(
                    if choice == Platform::Mac {
                        9.
                    } else if choice == Platform::Windows {
                        8.34375
                    } else {
                        8.
                    },
                    if selected { 1. } else { 0. } - if p.dark { 0. } else { 0.5 },
                ),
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
) {
    let sheet = &mut Sheet::new(ui, p, 414.);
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
    let after = if p.dark { 0. } else { -2. };
    platforms(sheet, &mut form.platform, 204., 309. + after);
    sheet.caption(
        10.,
        246. + extra,
        lang.pick("&Identity file for authentication:", "用于认证的身份文件:"),
    );
    sheet.path(
        sheet.row(10., 260. + extra, sheet.width() - 20.),
        draft.identity_for(form.platform),
        false,
    );
    sheet.caption(
        0.,
        323. + after,
        lang.pick("&Execute command after authentication:", "认证后执行命令:"),
    );
    let cmd = sheet.row(0., 337. + after, sheet.width() - 112.);
    sheet.readout(cmd, "", false);
    let tip = lang.pick(
        "Automatic commands are not supported. Use Sender after connecting.",
        "当前不支持自动执行命令，请在连接后使用发送面板。",
    );
    sheet.explain(cmd, tip);
    let delay = sheet.row(sheet.width() - 106., 337. + after, 106.);
    sheet.readout(delay, lang.pick("Delay: 1s", "延迟: 1秒"), false);
    sheet.arrows(delay);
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
