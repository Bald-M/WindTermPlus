use super::{ALL, Chord, Settings};
use crate::language::local_format;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs::File, io::Read, path::Path};

// Only binding overrides travel between machines. Do not serialize Settings:
// it also holds session details, local paths and assistant configuration.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    version: u8,
    bindings: Vec<(String, String)>,
}

impl Settings {
    pub(in crate::ui) fn export_shortcuts(
        &self,
        path: &Path,
        settings: Option<&Path>,
    ) -> Result<(), String> {
        if let Some(active) = settings {
            // The native save dialog can point at our own active data files.
            let same = |other: &Path| {
                path == other
                    || path
                        .canonicalize()
                        .is_ok_and(|target| other.canonicalize().is_ok_and(|p| p == target))
            };
            if same(active) || same(&active.with_file_name("command-history.json")) {
                return Err(self
                    .language
                    .pick(
                        "Choose a file other than the active settings or history.",
                        "请选择当前设置和命令历史以外的文件。",
                    )
                    .to_owned());
            }
        }
        self.validate_shortcuts(self.language)?;
        let bindings = ALL
            .iter()
            .filter_map(|b| {
                let current = b.current(self);
                (current != b.default).then(|| {
                    (
                        b.id.to_owned(),
                        current.map(Chord::name).unwrap_or_default(),
                    )
                })
            })
            .collect();
        let bytes = serde_json::to_vec_pretty(&Profile {
            version: 1,
            bindings,
        })
        .map_err(|e| e.to_string())?;
        crate::settings::save_private(path, &bytes).map_err(|e| {
            local_format!(
                self.language,
                "Could not export shortcuts · {e}",
                "无法导出快捷键 · {e}"
            )
        })
    }

    pub(in crate::ui) fn import_shortcuts(&mut self, path: &Path) -> Result<(), String> {
        const LIMIT: u64 = 64 * 1024;
        let lang = self.language;
        let mut data = Vec::new();
        if path
            .metadata()
            .is_ok_and(|meta| !meta.is_file() || meta.len() > LIMIT)
        {
            return Err(lang
                .pick(
                    "Choose a shortcuts file up to 64 KiB.",
                    "请选择不超过 64 KiB 的快捷键文件。",
                )
                .to_owned());
        }
        File::open(path)
            .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut data))
            .map_err(|e| {
                local_format!(
                    lang,
                    "Could not read shortcuts · {e}",
                    "无法读取快捷键 · {e}"
                )
            })?;
        let invalid = || {
            lang.pick(
                "Invalid or unsupported shortcuts file.",
                "快捷键文件无效或版本不受支持。",
            )
            .to_owned()
        };
        if data.len() as u64 > LIMIT {
            return Err(invalid());
        }
        let profile: Profile = serde_json::from_slice(&data).map_err(|_| invalid())?;
        if profile.version != 1 {
            return Err(invalid());
        }
        let mut next = self.clone();
        next.reset_shortcuts();
        let mut seen = HashSet::new();
        for (id, value) in profile.bindings {
            let b = ALL.iter().find(|b| b.id == id).ok_or_else(invalid)?;
            if !seen.insert(id) {
                return Err(invalid());
            }
            let chord = if value.is_empty() {
                None
            } else {
                Some(Chord::parse(&value).ok_or_else(|| {
                    local_format!(
                        lang,
                        "Unsupported key for {}",
                        "不支持「{}」的按键",
                        b.title(lang)
                    )
                })?)
            };
            b.set(&mut next, chord);
        }
        next.validate_shortcuts(lang)?;
        *self = next;
        Ok(())
    }
}
