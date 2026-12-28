use alacritty_terminal::term::TermMode;
use eframe::egui::{Key, Modifiers};

// egui delivers printable characters separately as Text or IME Commit events.
pub fn key(key: Key, mods: Modifiers, mode: TermMode) -> Vec<u8> {
    use Key::*;
    if mods.mac_cmd {
        return match key {
            ArrowLeft => vec![1],
            ArrowRight => vec![5],
            _ => vec![],
        };
    }
    if mods.alt && !mods.ctrl && !mods.shift {
        match key {
            ArrowLeft => return b"\x1bb".to_vec(),
            ArrowRight => return b"\x1bf".to_vec(),
            Backspace => return b"\x1b\x7f".to_vec(),
            _ => (),
        }
    }
    let m = 1 + u8::from(mods.shift) + 2 * u8::from(mods.alt) + 4 * u8::from(mods.ctrl);
    let cursor = |suffix: char, app: bool| {
        if m != 1 {
            format!("\x1b[1;{m}{suffix}")
        } else if app {
            format!("\x1bO{suffix}")
        } else {
            format!("\x1b[{suffix}")
        }
    };
    let numeric = |n: u8| {
        if m == 1 {
            format!("\x1b[{n}~")
        } else {
            format!("\x1b[{n};{m}~")
        }
    };
    let app = mode.contains(TermMode::APP_CURSOR);
    let encoded = match key {
        ArrowUp => cursor('A', app),
        ArrowDown => cursor('B', app),
        ArrowRight => cursor('C', app),
        ArrowLeft => cursor('D', app),
        Home => cursor('H', app),
        End => cursor('F', app),
        F1 => cursor('P', true),
        F2 => cursor('Q', true),
        F3 => cursor('R', true),
        F4 => cursor('S', true),
        Insert => numeric(2),
        Delete => numeric(3),
        PageUp => numeric(5),
        PageDown => numeric(6),
        F5 => numeric(15),
        F6 => numeric(17),
        F7 => numeric(18),
        F8 => numeric(19),
        F9 => numeric(20),
        F10 => numeric(21),
        F11 => numeric(23),
        F12 => numeric(24),
        Tab if mods.shift => "\x1b[Z".into(),
        Enter if mode.contains(TermMode::LINE_FEED_NEW_LINE) => "\r\n".into(),
        _ => {
            let byte = match key {
                Enter => b'\r',
                Escape => 27,
                Backspace if mods.ctrl => 8,
                Backspace => 127,
                Tab => 9,
                _ if mods.ctrl => match key {
                    Space | Num2 => 0,
                    OpenBracket | Num3 => 27,
                    Backslash | Num4 => 28,
                    CloseBracket | Num5 => 29,
                    Num6 => 30,
                    Minus | Num7 | Slash => 31,
                    Num8 | Questionmark => 127,
                    _ => match key.name().as_bytes() {
                        [letter] if letter.is_ascii_alphabetic() => letter & 0x1f,
                        _ => return vec![],
                    },
                },
                _ => return vec![],
            };
            return if mods.alt { vec![27, byte] } else { vec![byte] };
        }
    };
    encoded.into_bytes()
}

pub fn mouse(mode: TermMode, code: u8, col: usize, row: usize, up: bool) -> Vec<u8> {
    if mode.contains(TermMode::SGR_MOUSE) {
        let suffix = if up { 'm' } else { 'M' };
        return format!("\x1b[<{code};{};{}{suffix}", col + 1, row + 1).into_bytes();
    }
    let utf8 = mode.contains(TermMode::UTF8_MOUSE);
    if row.max(col) >= if utf8 { 2015 } else { 223 } {
        return vec![];
    }
    let mut bytes = b"\x1b[M".to_vec();
    bytes.push(32 + if up { code | 3 } else { code });
    for p in [col + 33, row + 33] {
        if utf8 {
            bytes.extend_from_slice(
                char::from_u32(p as u32)
                    .unwrap()
                    .encode_utf8(&mut [0; 4])
                    .as_bytes(),
            );
        } else {
            bytes.push(p as u8);
        }
    }
    bytes
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quoting {
    Sftp,
    Posix,
    PowerShell,
    Cmd,
    Wsl,
}

pub fn file_arg(file: &str, quoting: Quoting, lang: crate::Language) -> Result<String, String> {
    if file.is_empty() || file.chars().any(char::is_control) {
        return Err(lang
            .pick(
                "Cannot insert an empty path or a path containing control characters.",
                "无法插入含有控制字符或空白的文件路径",
            )
            .into());
    }
    Ok(match quoting {
        Quoting::Sftp => format!("\"{}\"", file.replace('\\', "\\\\").replace('"', "\\\"")),
        Quoting::Posix => format!("'{}'", file.replace('\'', "'\\''")),
        Quoting::PowerShell => format!("'{}'", file.replace('\'', "''")),
        Quoting::Wsl => format!("\"$(wslpath '{}')\"", file.replace('\'', "'\\''")),
        // Windows file names cannot contain a double quote.
        Quoting::Cmd => format!("\"{file}\""),
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_respects_tty_modes_and_command_shortcuts() {
        assert_eq!(key(Key::C, Modifiers::CTRL, TermMode::NONE), [3]);
        assert!(key(Key::C, Modifiers::MAC_CMD, TermMode::NONE).is_empty());
        assert!(key(Key::A, Modifiers::NONE, TermMode::NONE).is_empty());
        assert_eq!(
            key(Key::ArrowUp, Modifiers::NONE, TermMode::APP_CURSOR),
            b"\x1bOA"
        );
        assert_eq!(
            key(Key::ArrowUp, Modifiers::NONE, TermMode::NONE),
            b"\x1b[A"
        );
        assert_eq!(
            key(Key::ArrowRight, Modifiers::CTRL, TermMode::NONE),
            b"\x1b[1;5C"
        );
        assert_eq!(key(Key::Tab, Modifiers::SHIFT, TermMode::NONE), b"\x1b[Z");
        assert_eq!(key(Key::F5, Modifiers::NONE, TermMode::NONE), b"\x1b[15~");
        assert_eq!(key(Key::Backspace, Modifiers::NONE, TermMode::NONE), [127]);
    }

    #[test]
    fn mouse_coordinates_are_one_based_and_release_is_distinct() {
        assert_eq!(mouse(TermMode::SGR_MOUSE, 0, 9, 4, false), b"\x1b[<0;10;5M");
        assert_eq!(mouse(TermMode::SGR_MOUSE, 0, 9, 4, true), b"\x1b[<0;10;5m");
        assert_eq!(mouse(TermMode::NONE, 0, 0, 0, true), b"\x1b[M#!!");
    }

    #[test]
    fn path_drops_are_quoted_and_cannot_submit_a_command() {
        assert_eq!(
            file_arg("/tmp/a b'c", Quoting::Posix, crate::Language::default()).unwrap(),
            r#"'/tmp/a b'\''c'"#
        );
        assert_eq!(
            file_arg("/tmp/a b", Quoting::Sftp, crate::Language::default()).unwrap(),
            r#""/tmp/a b""#
        );
        assert_eq!(
            file_arg(r"C:\a b'c", Quoting::PowerShell, Default::default()).unwrap(),
            r"'C:\a b''c'"
        );
        assert_eq!(
            file_arg(r"C:\a b", Quoting::Cmd, Default::default()).unwrap(),
            r#""C:\a b""#
        );
        assert_eq!(
            file_arg(r"C:\a b", Quoting::Wsl, Default::default()).unwrap(),
            r#""$(wslpath 'C:\a b')""#
        );
        assert!(file_arg("/tmp/a\nb", Quoting::Posix, crate::Language::default()).is_err());
    }
}
