//! Load the bundled zsh and bash hooks into new local shells, without editing
//! any of the user's shell configuration.
use crate::connection::Launch;
use std::{fs, path::Path};

const ZSH: &str = include_str!("../../assets/shell/windterm.zsh");
const ZSHENV: &str = include_str!("../../assets/shell/zshenv");
const BASH: &str = include_str!("../../assets/shell/windterm.bash");

fn install(path: &Path, contents: &str) -> std::io::Result<()> {
    if fs::read(path).is_ok_and(|old| old == contents.as_bytes()) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    crate::settings::save_private(path, contents.as_bytes())
}

/// Best effort: without the hooks the shell starts normally and only familiar
/// prompts are recognized.
pub(crate) fn prepare(launch: &mut Launch, dir: &Path) {
    let name = launch.program.rsplit('/').next().unwrap_or_default();
    match name {
        "zsh" => {
            let dir = dir.join("zsh");
            if install(&dir.join("windterm.zsh"), ZSH)
                .and_then(|()| install(&dir.join(".zshenv"), ZSHENV))
                .is_err()
            {
                return;
            }
            if let Ok(old) = std::env::var("ZDOTDIR") {
                launch.env.push(("WINDTERM_ZDOTDIR".into(), old));
            }
            launch
                .env
                .push(("ZDOTDIR".into(), dir.to_string_lossy().into_owned()));
        }
        "bash" => {
            let path = dir.join("windterm.bash");
            if install(&path, BASH).is_err() {
                return;
            }
            let mut hook = r#". "$WINDTERM_BASH""#.to_owned();
            if let Ok(old) = std::env::var("PROMPT_COMMAND")
                && !old.is_empty()
            {
                hook = format!("{hook};{old}");
            }
            launch.env.extend([
                ("WINDTERM_BASH".into(), path.to_string_lossy().into_owned()),
                ("PROMPT_COMMAND".into(), hook),
            ]);
        }
        _ => (),
    }
}

/// The same hooks as text, for the user to add on a remote host.
pub(crate) fn script(shell: &str) -> &'static str {
    if shell == "bash" { BASH } else { ZSH }
}
