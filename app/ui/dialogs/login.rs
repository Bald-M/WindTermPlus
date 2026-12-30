//! Asks for what a new session lacks to sign in. The password is used for this
//! connection only and never becomes part of `Server` or `Settings`.
use super::*;

pub(in crate::ui) struct LoginForm {
    server: Server,
    /// The New Session window to return to.
    pub(super) parent: Option<Box<Dialog>>,
    ask_user: bool,
    use_key: bool,
    password: String,
    error: String,
    focus: bool,
}

fn password_id() -> egui::Id {
    egui::Id::new("login-password")
}

impl LoginForm {
    /// None if the session already names both the user and a private key.
    pub fn new(server: &Server) -> Option<Self> {
        let ask_user = server.user.is_empty();
        let use_key = !server.identity.is_empty();
        (ask_user || !use_key).then(|| Self {
            server: server.clone(),
            parent: None,
            ask_user,
            use_key,
            password: String::new(),
            error: String::new(),
            focus: true,
        })
    }

    /// The text field keeps undo snapshots of the password outside this form.
    pub fn forget(ctx: &Context) {
        ctx.data_mut(|data| data.remove::<egui::text_edit::TextEditState>(password_id()));
    }

    fn finish(&self, lang: crate::Language) -> Result<(Server, Option<String>), String> {
        let mut server = self.server.trimmed();
        if server.user.is_empty() {
            return Err(lang.pick("Enter a user name.", "请输入用户名。").into());
        }
        if self.use_key {
            if server.identity.is_empty() {
                return Err(lang
                    .pick("Choose a private key file.", "请选择私钥文件。")
                    .into());
            }
            server.options.public_key = true;
        } else {
            server.identity.clear();
        }
        server
            .client_args(server.protocol)
            .map_err(|e| e.text(lang))?;
        let password = (!self.use_key && !self.password.is_empty()).then(|| self.password.clone());
        Ok((server, password))
    }

    pub fn show(&mut self, ctx: &Context, ui: &mut Ui, p: Palette, app: &mut TerminalApp) {
        let lang = app.cfg.language;
        ui.label(self.server.url(self.server.protocol));
        let mut enter = false;
        let mut submitted = |ui: &Ui, input: &egui::Response| {
            enter |= input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        };
        if self.ask_user {
            caption(ui, p, lang.pick("User name", "用户名"));
            let input = ui.add(field(&mut self.server.user, ""));
            if std::mem::take(&mut self.focus) {
                input.request_focus();
            }
            submitted(ui, &input);
        }
        ui.horizontal(|ui| {
            for (key, name) in [
                (false, lang.pick("Password", "密码")),
                (true, lang.pick("Private key", "私钥")),
            ] {
                if ui.radio_value(&mut self.use_key, key, name).clicked() {
                    self.error.clear();
                    self.focus = true;
                }
            }
        });
        let input = if self.use_key {
            path_field(ui, &mut self.server.identity, "", false, &mut self.error)
        } else {
            ui.add(
                field(&mut self.password, "")
                    .id(password_id())
                    .password(true),
            )
        };
        if std::mem::take(&mut self.focus) {
            input.request_focus();
        }
        submitted(ui, &input);
        caption(
            ui,
            p,
            if self.use_key {
                lang.pick(
                    "If the key has a passphrase, enter it in the terminal.",
                    "如果私钥设有口令，请在终端中输入。",
                )
            } else {
                lang.pick(
                    "Not saved. Leave empty to use your SSH agent or configuration.",
                    "密码不会保存。留空则使用 SSH 代理或 SSH 配置。",
                )
            },
        );
        warning(ui, p, &self.error);
        if actions(ui, p, lang.pick("Connect", "连接")) || enter {
            match self.finish(lang) {
                Ok((server, password)) => {
                    self.parent = None;
                    app.connect_new(ctx, server, password);
                    ui.close();
                }
                Err(message) => self.error = message,
            }
        }
    }
}
