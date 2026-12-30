//! Per-profile library. Custom IDs are append-only offsets, never file paths.
use super::{SessionIcon, egui};
use crate::{
    language::UiError,
    settings::{save_private, with_write_lock},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use egui::{ColorImage, Context, Id, Pos2, Rect, Ui, vec2};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};

mod import;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Library {
    #[serde(skip)]
    path: Option<PathBuf>,
    pub favorites: Vec<SessionIcon>,
    pub recent: Vec<SessionIcon>,
    custom: Vec<Custom>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Custom {
    name: String,
    // Fixed 32x32 premultiplied RGBA. Never reopen or execute imported content.
    pixels: String,
}

fn key() -> Id {
    Id::new("session-icon-library")
}

pub(in crate::ui) fn install(ctx: &Context, settings: Option<&Path>) {
    let path = settings.map(|p| p.with_file_name("session-icons.json"));
    let mut library = path
        .as_deref()
        .and_then(|p| Library::read(p).ok())
        .unwrap_or_default();
    library.path = path;
    ctx.data_mut(|d| d.insert_temp(key(), Arc::new(library)));
}

pub(super) fn current(ctx: &Context) -> Arc<Library> {
    ctx.data(|d| d.get_temp(key())).unwrap_or_default()
}

fn failed() -> UiError {
    UiError::new("Cannot update icon library", "无法更新图标库")
}

// Reject pipes and devices before reading, including on application startup.
fn read_small_file(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let mut bytes = Vec::new();
    file.take(1_048_577).read_to_end(&mut bytes)?;
    if bytes.len() > 1_048_576 {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

impl Library {
    fn read(path: &Path) -> Result<Self, UiError> {
        let bytes = match read_small_file(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(failed().with_detail(e)),
        };
        let library: Self = serde_json::from_slice(&bytes).map_err(|e| failed().with_detail(e))?;
        for (items, limit) in [
            (&library.recent, 20),
            (
                &library.favorites,
                usize::from(SessionIcon::COUNT) + library.custom.len(),
            ),
        ] {
            let mut seen = std::collections::HashSet::new();
            if items.len() > limit
                || items
                    .iter()
                    .any(|i| !seen.insert(i.index()) || !library.contains(*i))
            {
                return Err(failed());
            }
        }
        if library.custom.len() > usize::from(SessionIcon::CUSTOM_LIMIT)
            || library
                .custom
                .iter()
                .any(|c| c.name.chars().count() > 48 || c.image().is_none())
        {
            return Err(failed());
        }
        Ok(library)
    }

    // Re-read under the same lock as the write so two windows cannot allocate
    // the same custom ID or lose one another's favorites.
    fn update<T>(
        &self,
        ctx: &Context,
        edit: impl FnOnce(&mut Self) -> Result<T, UiError>,
    ) -> Result<T, UiError> {
        let (next, result) = if let Some(path) = &self.path {
            with_write_lock(path, failed, || {
                let mut next = Self::read(path)?;
                next.path = Some(path.clone());
                let result = edit(&mut next)?;
                let bytes = serde_json::to_vec(&next).map_err(|e| failed().with_detail(e))?;
                save_private(path, &bytes).map_err(|e| failed().with_detail(e))?;
                Ok((next, result))
            })?
        } else {
            let mut next = self.clone();
            let result = edit(&mut next)?;
            (next, result)
        };
        ctx.data_mut(|d| d.insert_temp(key(), Arc::new(next)));
        Ok(result)
    }

    fn contains(&self, icon: SessionIcon) -> bool {
        icon.index() < usize::from(SessionIcon::COUNT) || self.custom(icon).is_some()
    }

    fn custom(&self, icon: SessionIcon) -> Option<&Custom> {
        self.custom
            .get(icon.index().checked_sub(usize::from(SessionIcon::CUSTOM))?)
    }

    pub fn name(&self, icon: SessionIcon) -> Option<&str> {
        self.custom(icon).map(|c| c.name.as_str())
    }

    pub fn imported(&self) -> impl Iterator<Item = SessionIcon> {
        (0..self.custom.len())
            .map(|i| SessionIcon::try_from(SessionIcon::CUSTOM + i as u16).unwrap())
    }

    pub fn favorite(&self, ctx: &Context, icon: SessionIcon) -> Result<(), UiError> {
        let remove = self.favorites.contains(&icon);
        self.update(ctx, |next| {
            if !next.contains(icon) {
                return Err(failed());
            }
            next.favorites.retain(|i| *i != icon);
            if !remove {
                next.favorites.insert(0, icon);
            }
            Ok(())
        })
    }

    pub fn remember(&self, ctx: &Context, icon: SessionIcon) -> Result<(), UiError> {
        self.update(ctx, |next| {
            if !next.contains(icon) {
                return Err(failed());
            }
            next.recent.retain(|i| *i != icon);
            next.recent.insert(0, icon);
            next.recent.truncate(20);
            Ok(())
        })
    }

    pub fn import(&self, ctx: &Context, file: &Path) -> Result<SessionIcon, UiError> {
        let pixels = STANDARD.encode(import::load(file)?);
        let name = file
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .filter(|c| !c.is_control())
            .take(48)
            .collect::<String>();
        self.update(ctx, |next| {
            if let Some(pos) = next.custom.iter().position(|c| c.pixels == pixels) {
                return Ok(SessionIcon::try_from(SessionIcon::CUSTOM + pos as u16).unwrap());
            }
            let icon = SessionIcon::try_from(SessionIcon::CUSTOM + next.custom.len() as u16)
                .map_err(|_| {
                    UiError::new(
                        "Custom icon limit reached (128)",
                        "自定义图标已达上限（128 个）",
                    )
                })?;
            next.custom.push(Custom { name, pixels });
            Ok(icon)
        })
    }
}

impl Custom {
    fn image(&self) -> Option<ColorImage> {
        let bytes = STANDARD.decode(&self.pixels).ok()?;
        (bytes.len() == 32 * 32 * 4).then(|| ColorImage::from_rgba_premultiplied([32; 2], &bytes))
    }
}

pub(super) fn paint(ui: &Ui, center: Pos2, icon: SessionIcon) {
    let library = current(ui.ctx());
    let Some(custom) = library.custom(icon) else {
        return super::marker(ui, center, SessionIcon::DEFAULT);
    };
    let id = key().with(&custom.pixels);
    super::super::bitmap(
        ui,
        Rect::from_center_size(center, vec2(16., 16.)),
        id,
        || custom.image().unwrap(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imported_icons_and_lists_survive_restart_and_concurrent_windows() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("settings.json");
        let start = || {
            let ctx = Context::default();
            install(&ctx, Some(&config));
            ctx
        };
        let a = start();
        let b = start();
        let file = dir.path().join("节点.svg");
        fs::write(&file, r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 8"><rect width="16" height="8" fill="red"/></svg>"#).unwrap();
        let icon = current(&a).import(&a, &file).unwrap();
        assert_eq!(icon.index(), 32768);
        assert_eq!(current(&a).import(&a, &file).unwrap(), icon);
        fs::remove_file(file).unwrap();
        let png = dir.path().join("app.png");
        fs::write(&png, include_bytes!("../../../../assets/WindTermPlus.png")).unwrap();
        let second = current(&b).import(&b, &png).unwrap();
        assert_eq!(second.index(), 32769);
        current(&a).favorite(&a, icon).unwrap();
        current(&b).remember(&b, second).unwrap();
        current(&a).remember(&a, icon).unwrap();
        let c = start();
        let saved = current(&c);
        assert_eq!(saved.recent, [icon, second]);
        assert_eq!(saved.favorites, [icon]);
        assert_eq!(saved.name(icon), Some("节点"));
        let img = saved.custom(icon).unwrap().image().unwrap();
        assert_eq!(img[(16, 16)], egui::Color32::RED);
        assert_eq!(img[(16, 2)].a(), 0);
        saved.favorite(&c, icon).unwrap();
        assert!(current(&start()).favorites.is_empty());
        assert_eq!(serde_json::from_str::<SessionIcon>("32768").unwrap(), icon);
        assert!(serde_json::from_str::<SessionIcon>("32896").is_err());
    }

    #[test]
    fn import_rejects_invalid_large_external_and_empty_content() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.svg");
        for content in [
            "not an icon",
            "<svg/>",
            r#"<svg xmlns="http://www.w3.org/2000/svg"><image href="file:///example.png"/><circle r="1"/></svg>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg"><script/><circle r="1"/></svg>"#,
        ] {
            fs::write(&path, content).unwrap();
            assert!(import::load(&path).is_err());
        }
        fs::write(&path, vec![0; 1_048_577]).unwrap();
        assert!(import::load(&path).is_err());
        let ctx = Context::default();
        let file = dir.path().join("session-icons.json");
        fs::write(&file, "broken").unwrap();
        install(&ctx, Some(&dir.path().join("settings.json")));
        assert!(current(&ctx).favorite(&ctx, SessionIcon::DEFAULT).is_err());
        assert_eq!(fs::read_to_string(file).unwrap(), "broken");
    }
}
