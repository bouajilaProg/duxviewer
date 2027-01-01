use super::Preferences;
use crate::app::shortcuts::{self, Overrides};
use crate::core::services::history::RECENT_LIMIT;
use serde::Deserialize;
use std::path::Path;

const SHORTCUTS_FILE: &str = "shortcuts.json";
const ARROW_PAGE_NAVIGATION_FILE: &str = "arrow-page-navigation";

#[derive(Deserialize)]
#[serde(untagged)]
enum StoredPreferences {
    Current(Preferences),
    Legacy(Overrides),
}

impl Preferences {
    pub(in crate::app) fn load(directory: &Path) -> Self {
        let mut preferences = match std::fs::File::open(directory.join(SHORTCUTS_FILE)) {
            Ok(file) => match serde_json::from_reader::<_, StoredPreferences>(file) {
                Ok(StoredPreferences::Current(preferences)) => preferences,
                Ok(StoredPreferences::Legacy(shortcuts)) => Self {
                    shortcuts,
                    ..Self::default()
                },
                Err(error) => {
                    tracing::warn!(%error, "Cannot read saved preferences");
                    Self::default()
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let mut preferences = Self::default();
                if std::fs::read_to_string(directory.join(ARROW_PAGE_NAVIGATION_FILE))
                    .is_ok_and(|value| value.trim() == "false")
                {
                    preferences.shortcuts.insert("previous_page".into(), None);
                    preferences.shortcuts.insert("next_page".into(), None);
                }
                preferences
            }
            Err(error) => {
                tracing::warn!(%error, "Cannot read saved preferences");
                Self::default()
            }
        };
        preferences.history.recent_limit = preferences.history.recent_limit.clamp(1, RECENT_LIMIT);
        preferences.reading.zoom_percent = preferences.reading.zoom_percent.clamp(25, 300);
        preferences.reading.scroll_percent = preferences.reading.scroll_percent.clamp(25, 300);
        preferences.reading.page_spacing = preferences.reading.page_spacing.min(96);
        let overrides = &mut preferences.shortcuts;
        let conflicts = shortcuts::conflicts(overrides);
        // A newly introduced default must not erase an existing custom binding.
        for id in [
            "scroll_up",
            "scroll_down",
            "focus_files_path",
            "toggle_fullscreen",
        ] {
            if conflicts.contains(id) && !overrides.contains_key(id) {
                overrides.insert(id.into(), None);
            }
        }
        for shortcut in shortcuts::all() {
            if let Some(key) = overrides.get(shortcut.id)
                && let Err(error) = shortcut.validate(key.as_deref())
            {
                tracing::warn!(%error, "Ignoring invalid saved shortcuts");
                overrides.clear();
                break;
            }
        }
        if !shortcuts::conflicts(overrides).is_empty() {
            tracing::warn!("Ignoring conflicting saved shortcuts");
            overrides.clear();
        }
        preferences
    }

    pub(super) fn save(&self, directory: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(directory)?;
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.persist(directory.join(SHORTCUTS_FILE))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{ARROW_PAGE_NAVIGATION_FILE, Preferences, SHORTCUTS_FILE};
    use crate::app::{settings::preferences::StartupPreferences, shortcuts};

    #[test]
    fn fullscreen_default_preserves_existing_f11_binding() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path();
        let fullscreen = shortcuts::all()
            .find(|shortcut| shortcut.id == "toggle_fullscreen")
            .unwrap();
        assert_eq!(fullscreen.keys(&Preferences::load(path).shortcuts), ["f11"]);

        std::fs::write(path.join(SHORTCUTS_FILE), r#"{"find":"f11"}"#).unwrap();
        let preferences = Preferences::load(path);
        assert_eq!(preferences.shortcuts["find"].as_deref(), Some("f11"));
        assert!(fullscreen.keys(&preferences.shortcuts).is_empty());
        assert!(shortcuts::conflicts(&preferences.shortcuts).is_empty());
    }

    #[test]
    fn clamps_out_of_range_values_from_disk() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(
            directory.path().join(SHORTCUTS_FILE),
            r#"{"history":{"recent_limit":0},"reading":{"zoom_percent":1,"scroll_percent":500,"page_spacing":200}}"#,
        )
        .unwrap();

        let preferences = Preferences::load(directory.path());
        assert_eq!(preferences.history.recent_limit, 1);
        assert_eq!(preferences.reading.zoom_percent, 25);
        assert_eq!(preferences.reading.scroll_percent, 300);
        assert_eq!(preferences.reading.page_spacing, 96);
    }

    #[test]
    fn startup_preferences_keep_existing_defaults_and_round_trip() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(
            directory.path().join(SHORTCUTS_FILE),
            r#"{"history":{"recent_limit":4}}"#,
        )
        .unwrap();
        let mut preferences = Preferences::load(directory.path());
        assert!(!preferences.startup.restore_session);
        assert!(preferences.startup.show_welcome);
        assert!(!preferences.startup.remember_window);
        assert!(preferences.show_link_destinations);
        assert_eq!(preferences.history.recent_limit, 4);

        std::fs::write(
            directory.path().join(SHORTCUTS_FILE),
            r#"{"history":{"recent_limit":4},"startup":{"open_in":"new_tab","restore_session":true}}"#,
        )
        .unwrap();
        preferences = Preferences::load(directory.path());
        assert!(preferences.startup.restore_session);
        assert_eq!(preferences.history.recent_limit, 4);

        preferences.startup = StartupPreferences {
            restore_session: true,
            show_welcome: false,
            remember_window: true,
        };
        preferences.save(directory.path()).unwrap();
        assert!(Preferences::load(directory.path()) == preferences);
    }

    #[test]
    fn shortcuts_persist_and_respect_the_legacy_arrow_preference() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path();
        std::fs::write(path.join(ARROW_PAGE_NAVIGATION_FILE), "false\n").unwrap();

        let mut preferences = Preferences::load(path);
        assert_eq!(preferences.shortcuts.get("previous_page"), Some(&None));
        let next_page = shortcuts::all()
            .find(|shortcut| shortcut.id == "next_page")
            .unwrap();
        next_page
            .set(&mut preferences.shortcuts, Some("ctrl-o".into()))
            .unwrap();
        assert_eq!(
            shortcuts::conflicts(&preferences.shortcuts),
            ["next_page", "open"].into_iter().collect()
        );
        next_page
            .set(&mut preferences.shortcuts, Some("ctrl-n".into()))
            .unwrap();
        preferences.save(path).unwrap();
        assert_eq!(Preferences::load(path).shortcuts, preferences.shortcuts);

        Preferences::default().save(path).unwrap();
        assert!(Preferences::load(path).shortcuts.is_empty());
    }

    #[test]
    fn history_preferences_round_trip_and_legacy_shortcuts_still_load() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path();
        std::fs::write(
            path.join(super::SHORTCUTS_FILE),
            r#"{"next_page":"ctrl-n"}"#,
        )
        .unwrap();
        let mut preferences = Preferences::load(path);
        assert_eq!(
            preferences
                .shortcuts
                .get("next_page")
                .and_then(|key| key.as_deref()),
            Some("ctrl-n")
        );
        assert!(preferences.history.recent_enabled);
        assert!(preferences.reading == crate::app::settings::ReadingPreferences::default());
        preferences.history.private_reading = true;
        preferences.history.recent_enabled = false;
        preferences.history.clear_on_exit = true;
        preferences.history.recent_limit = 11;
        preferences.save(path).unwrap();
        assert!(Preferences::load(path) == preferences);
    }

    #[test]
    fn reading_preferences_supply_defaults_and_restore_zoom_from_session_history() {
        use crate::app::settings::ZoomMode;
        use crate::core::services::history::{History, ReadingPosition};

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path();
        let mut preferences = Preferences::default();
        preferences.reading.zoom_mode = ZoomMode::ActualSize;
        preferences.reading.zoom_percent = 125;
        preferences.reading.continuous = false;
        preferences.reading.facing_pages = true;
        preferences.reading.scroll_percent = 150;
        preferences.reading.page_spacing = 12;
        preferences.reading.crop_margins = true;
        preferences.save(path).unwrap();
        let mut preferences = Preferences::load(path);
        assert_eq!(preferences.reading.opening_zoom(None).1, 1.25);
        assert!(preferences.reading.opening_zoom(None).0 == ZoomMode::ActualSize);
        assert!(!preferences.reading.continuous);
        assert!(preferences.reading.facing_pages && preferences.reading.crop_margins);
        assert_eq!(preferences.reading.page_spacing, 12);
        assert_eq!(preferences.reading.scroll_factor(), 1.5);

        let document = path.join("sample.pdf");
        let mut history = History::load(path);
        history.record_document(1, Some(&document), None).unwrap();
        history
            .set_position(
                &document,
                history.position_revision(),
                ReadingPosition {
                    page: 7,
                    fit: ZoomMode::Custom.history_value(),
                    zoom: 1.75,
                    ..ReadingPosition::default()
                },
            )
            .unwrap();
        let restored = History::load(path);
        let saved = restored.position(&restored.session()[0]);
        assert_eq!(saved.unwrap().page, 7);
        let (mode, zoom) = preferences.reading.opening_zoom(saved);
        assert!(mode == ZoomMode::Custom);
        assert_eq!(zoom, 1.75);

        preferences.reading.remember_position = false;
        let (mode, zoom) = preferences.reading.opening_zoom(saved);
        assert!(mode == ZoomMode::ActualSize);
        assert_eq!(zoom, 1.25);
    }

    #[test]
    fn saved_remaps_take_precedence_over_new_defaults() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path();
        let mut preferences = Preferences::default();
        preferences
            .shortcuts
            .insert("next_page".into(), Some("down".into()));
        preferences
            .shortcuts
            .insert("find".into(), Some("ctrl-l".into()));
        preferences.save(path).unwrap();
        let shortcuts = Preferences::load(path).shortcuts;
        assert_eq!(
            shortcuts.get("next_page").and_then(|key| key.as_deref()),
            Some("down")
        );
        assert_eq!(shortcuts.get("scroll_down"), Some(&None));
        assert_eq!(
            shortcuts.get("find").and_then(|key| key.as_deref()),
            Some("ctrl-l")
        );
        assert_eq!(shortcuts.get("focus_files_path"), Some(&None));
    }
}
