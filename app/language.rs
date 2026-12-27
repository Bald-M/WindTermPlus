use eframe::egui;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Language {
    #[default]
    English,
    SimplifiedChinese,
}

impl Language {
    pub(crate) fn pick(self, english: &'static str, chinese: &'static str) -> &'static str {
        match self {
            Self::English => english,
            Self::SimplifiedChinese => chinese,
        }
    }

    // Each native window owns its language. Previewing a preference must not
    // translate a live session, or affect another window in the same process.
    pub(crate) fn install(self, ctx: &egui::Context) {
        ctx.data_mut(|data| data.insert_temp(egui::Id::new("ui-language"), self));
    }

    pub(crate) fn current(ctx: &egui::Context) -> Self {
        ctx.data(|data| data.get_temp(egui::Id::new("ui-language")))
            .unwrap_or_default()
    }
}

// Translate the format string, never file names, tab titles or terminal data.
macro_rules! local_format {
    ($language:expr, $en:literal, $zh:literal $(, $arg:expr)* $(,)?) => {
        match $language {
            $crate::Language::English => format!($en $(, $arg)*),
            $crate::Language::SimplifiedChinese => format!($zh $(, $arg)*),
        }
    };
}
pub(crate) use local_format;
