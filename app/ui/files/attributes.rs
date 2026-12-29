//! Metadata used by the local file list. No content sniffing or file opens.
use super::{Entry, fs};
use crate::Language;

pub(super) fn mode(metadata: &fs::Metadata) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        metadata.mode()
    }
    #[cfg(not(unix))]
    u32::from(metadata.permissions().readonly())
}

impl Entry {
    pub(super) fn executable(&self) -> bool {
        cfg!(unix)
            && self
                .mode
                .is_some_and(|mode| mode & 0o170000 == 0o100000 && mode & 0o111 != 0)
    }

    pub(super) fn kind(&self, lang: Language) -> &str {
        if self.directory {
            return lang.pick("Directory", "目录");
        }
        if self.symlink {
            return lang.pick("Symbolic link", "符号链接");
        }
        #[cfg(unix)]
        match self.mode.unwrap_or_default() & 0o170000 {
            0o010000 => return lang.pick("Named pipe", "命名管道"),
            0o020000 => return lang.pick("Character device", "字符设备"),
            0o060000 => return lang.pick("Block device", "块设备"),
            0o140000 => return lang.pick("Socket", "套接字"),
            _ => {}
        }
        match self.extension.as_str() {
            "" if self.executable() => lang.pick("Execute File", "可执行文件"),
            "" => lang.pick("File", "文件"),
            "txt" => lang.pick("plain text document", "纯文本文档"),
            "sh" | "bash" | "zsh" => lang.pick("shell script", "Shell 脚本"),
            "md" | "markdown" => lang.pick("Markdown document", "Markdown 文档"),
            "rs" => lang.pick("Rust source code", "Rust 源代码"),
            "png" => lang.pick("PNG image", "PNG 图像"),
            "py" => lang.pick("Python script", "Python 脚本"),
            "json" => lang.pick("JSON document", "JSON 文档"),
            "pdf" => lang.pick("PDF document", "PDF 文档"),
            other => other,
        }
    }

    pub(super) fn permissions(&self, _lang: Language) -> String {
        let Some(mode) = self.mode else {
            return String::new();
        };
        #[cfg(unix)]
        return unix_mode(mode);
        #[cfg(not(unix))]
        if mode == 0 {
            _lang.pick("Normal", "普通").into()
        } else {
            _lang.pick("Read-only", "只读").into()
        }
    }
}

#[cfg(unix)]
fn unix_mode(mode: u32) -> String {
    let mut label = String::with_capacity(10);
    label.push(match mode & 0o170000 {
        0o010000 => 'p',
        0o020000 => 'c',
        0o040000 => 'd',
        0o060000 => 'b',
        0o100000 => '-',
        0o120000 => 'l',
        0o140000 => 's',
        _ => '?',
    });
    for (shift, special, flag) in [(6, 0o4000, 's'), (3, 0o2000, 's'), (0, 0o1000, 't')] {
        let bits = mode >> shift;
        label.push(if bits & 4 != 0 { 'r' } else { '-' });
        label.push(if bits & 2 != 0 { 'w' } else { '-' });
        label.push(match (mode & special != 0, bits & 1 != 0) {
            (true, true) => flag,
            (true, false) => flag.to_ascii_uppercase(),
            (false, true) => 'x',
            (false, false) => '-',
        });
    }
    label
}

#[cfg(unix)]
#[test]
fn special_modes_preserve_whether_the_execute_bit_is_set() {
    assert_eq!(unix_mode(0o104754), "-rwsr-xr--");
    assert_eq!(unix_mode(0o102640), "-rw-r-S---");
    assert_eq!(unix_mode(0o041777), "drwxrwxrwt");
    assert_eq!(unix_mode(0o041664), "drw-rw-r-T");
}
