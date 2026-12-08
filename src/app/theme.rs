use gpui::{App, Window};
use gpui_component::{Theme, ThemeConfig, highlighter::HighlightTheme};
use std::{io::Write, path::Path, rc::Rc};

#[derive(Clone, Copy)]
pub(super) struct BundledTheme {
    id: &'static str,
    json: &'static str,
}

pub(super) const BUNDLED_THEMES: [BundledTheme; 4] = [
    BundledTheme {
        id: "light",
        json: include_str!("../../themes/light.json"),
    },
    BundledTheme {
        id: "dark",
        json: include_str!("../../themes/dark.json"),
    },
    BundledTheme {
        id: "catppuccin",
        json: include_str!("../../themes/catppuccin.json"),
    },
    BundledTheme {
        id: "tokyo-night",
        json: include_str!("../../themes/tokyo-night.json"),
    },
];

impl BundledTheme {
    pub(super) fn load(directory: &Path) -> Self {
        match std::fs::read_to_string(directory.join("theme")) {
            Ok(id) => BUNDLED_THEMES
                .into_iter()
                .find(|theme| theme.id == id.trim())
                .unwrap_or(BUNDLED_THEMES[0]),
            Err(error) => {
                if error.kind() != std::io::ErrorKind::NotFound {
                    tracing::warn!(%error, "Cannot read theme preference");
                }
                BUNDLED_THEMES[0]
            }
        }
    }

    pub(super) fn save(self, directory: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(directory)?;
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        writeln!(file, "{}", self.id)?;
        file.persist(directory.join("theme"))?;
        Ok(())
    }

    pub(super) fn config(self) -> Rc<ThemeConfig> {
        Rc::new(serde_json::from_str(self.json).expect("bundled theme must be valid"))
    }

    pub(super) fn apply(config: &Rc<ThemeConfig>, window: Option<&mut Window>, cx: &mut App) {
        let theme = Theme::global_mut(cx);
        theme.highlight_theme = if config.mode.is_dark() {
            HighlightTheme::default_dark()
        } else {
            HighlightTheme::default_light()
        };
        theme.apply_config(config);
        if let Some(window) = window {
            window.refresh();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Hsla, Rgba};

    #[test]
    fn bundled_themes_apply_distinct_palettes() {
        let mut theme = Theme::default();
        let mut backgrounds = Vec::new();
        for choice in BUNDLED_THEMES {
            let config = choice.config();
            assert!(!config.name.is_empty());
            theme.apply_config(&config);
            assert_eq!(theme.theme_name(), &config.name);
            assert_eq!(theme.is_dark(), choice.id != "light");
            let background: Hsla =
                Rgba::try_from(config.colors.background.as_ref().unwrap().as_ref())
                    .expect("bundled background should be a valid color")
                    .into();
            assert_eq!(theme.background, background);
            assert!(!backgrounds.contains(&background));
            backgrounds.push(background);
        }
    }

    #[test]
    fn theme_preference_defaults_to_light_and_can_be_replaced() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path();
        assert_eq!(BundledTheme::load(path).id, "light");
        for choice in BUNDLED_THEMES {
            choice.save(path).unwrap();
            assert_eq!(BundledTheme::load(path).id, choice.id);
        }
        std::fs::write(path.join("theme"), "unknown").unwrap();
        assert_eq!(BundledTheme::load(path).id, "light");
    }
}
