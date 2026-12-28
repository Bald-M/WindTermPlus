use crate::connection::expand_home;
use crate::input::{Quoting, file_arg};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Upload,
    Download,
}

#[derive(Debug)]
pub struct Transfer {
    pub direction: Direction,
    pub local: String,
    pub remote: String,
}

impl Transfer {
    // The command is inserted for review into the existing OpenSSH SFTP prompt.
    // Only the person using that authenticated session can submit it.
    pub fn command(&self, lang: crate::Language) -> Result<String, String> {
        let local = expand_home(&self.local);
        if self.local.is_empty() || !local.is_absolute() {
            return Err(lang
                .pick(
                    "Choose a local file or folder with an absolute path.",
                    "请选择本地文件或目录，路径必须为绝对路径",
                )
                .into());
        }
        let path = local
            .to_str()
            .ok_or(lang.pick("The local path is not valid UTF-8.", "本地路径不是 UTF-8"))?;
        // SFTP treats a backslash in a local path as a glob escape.
        #[cfg(windows)]
        let path = &path.replace('\\', "/");
        let path = file_arg(path, Quoting::Sftp, lang)?;
        let remote = if self.remote.starts_with('-') {
            format!("./{}", self.remote)
        } else {
            self.remote.clone()
        };
        match self.direction {
            Direction::Upload => {
                if !local.is_file() {
                    return Err(lang
                        .pick(
                            "The local file to upload was not found.",
                            "找不到要上传的本地文件",
                        )
                        .into());
                }
                if remote.is_empty() {
                    return Ok(format!("put {path}"));
                }
                Ok(format!(
                    "put {path} {}",
                    file_arg(&remote, Quoting::Sftp, lang)?
                ))
            }
            Direction::Download => {
                if remote.is_empty() {
                    return Err(lang
                        .pick(
                            "Enter the remote path to download.",
                            "请填写要下载的远程文件路径",
                        )
                        .into());
                }
                if !local.is_dir() && !local.parent().is_some_and(|d| d.is_dir()) {
                    return Err(lang
                        .pick(
                            "The local destination directory does not exist.",
                            "本地目标目录不存在",
                        )
                        .into());
                }
                Ok(format!(
                    "get {} {path}",
                    file_arg(&remote, Quoting::Sftp, lang)?
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quoted(path: &std::path::Path) -> String {
        path.to_str()
            .unwrap()
            .replace(std::path::MAIN_SEPARATOR, "/")
    }

    #[test]
    fn upload_requires_an_existing_file_and_never_submits_the_line() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a b");
        let mut upload = Transfer {
            direction: Direction::Upload,
            local: file.to_string_lossy().into_owned(),
            remote: "".into(),
        };
        assert!(upload.command(crate::Language::default()).is_err());
        std::fs::write(&file, "").unwrap();
        assert_eq!(
            upload.command(crate::Language::default()).unwrap(),
            format!("put \"{}\"", quoted(&file))
        );
        upload.remote = "my folder/renamed".into();
        assert_eq!(
            upload.command(crate::Language::default()).unwrap(),
            format!("put \"{}\" \"my folder/renamed\"", quoted(&file))
        );
        upload.remote = "a\nbye".into();
        assert!(upload.command(crate::Language::default()).is_err());
    }

    #[test]
    fn download_requires_a_remote_path_and_separates_filename_from_options() {
        let dir = tempfile::tempdir().unwrap();
        let mut get = Transfer {
            direction: Direction::Download,
            local: dir.path().to_string_lossy().into_owned(),
            remote: "".into(),
        };
        assert!(get.command(crate::Language::default()).is_err());
        get.remote = "-R".into();
        assert_eq!(
            get.command(crate::Language::default()).unwrap(),
            format!("get \"./-R\" \"{}\"", quoted(dir.path()))
        );
        get.local = "relative/path".into();
        assert!(get.command(crate::Language::default()).is_err());
    }
}
