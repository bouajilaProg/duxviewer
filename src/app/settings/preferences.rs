use crate::app::shortcuts::Overrides;
use crate::core::services::history::MAX_RECENT;
use gpui::Global;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(in crate::app) struct Preferences {
    pub(in crate::app) shortcuts: Overrides,
    pub(in crate::app) history: HistoryPreferences,
    pub(in crate::app) reading: ReadingPreferences,
    pub(in crate::app) startup: StartupPreferences,
    pub(in crate::app) show_link_destinations: bool,
}

impl Global for Preferences {}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            shortcuts: Overrides::default(),
            history: HistoryPreferences::default(),
            reading: ReadingPreferences::default(),
            startup: StartupPreferences::default(),
            show_link_destinations: true,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(in crate::app) struct StartupPreferences {
    pub(in crate::app) restore_session: bool,
    pub(in crate::app) show_welcome: bool,
    pub(in crate::app) remember_window: bool,
    pub(in crate::app) open_in: OpenDestination,
}

impl Default for StartupPreferences {
    fn default() -> Self {
        Self {
            restore_session: false,
            show_welcome: true,
            remember_window: false,
            open_in: OpenDestination::CurrentTab,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::app) enum OpenDestination {
    #[default]
    CurrentTab,
    NewTab,
    NewWindow,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ZoomMode {
    Custom,
    #[default]
    FitWidth,
    FitPage,
    ActualSize,
}

impl ZoomMode {
    pub(crate) fn from_history(value: u8) -> Self {
        match value {
            0 => Self::Custom,
            2 => Self::FitPage,
            3 => Self::ActualSize,
            _ => Self::FitWidth,
        }
    }

    pub(crate) fn history_value(self) -> u8 {
        match self {
            Self::Custom => 0,
            Self::FitWidth => 1,
            Self::FitPage => 2,
            Self::ActualSize => 3,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ReadingPreferences {
    pub(crate) remember_position: bool,
    pub(crate) zoom_mode: ZoomMode,
    pub(crate) zoom_percent: u16,
    pub(crate) continuous: bool,
    pub(crate) scroll_percent: u16,
    pub(crate) facing_pages: bool,
    pub(crate) page_spacing: u16,
    pub(crate) crop_margins: bool,
}

impl Default for ReadingPreferences {
    fn default() -> Self {
        Self {
            remember_position: true,
            zoom_mode: ZoomMode::FitWidth,
            zoom_percent: 100,
            continuous: true,
            scroll_percent: 100,
            facing_pages: false,
            page_spacing: 32,
            crop_margins: false,
        }
    }
}

impl ReadingPreferences {
    pub(crate) fn scroll_factor(&self) -> f32 {
        f32::from(self.scroll_percent) / 100.
    }

    pub(crate) fn opening_zoom(
        &self,
        saved: Option<&crate::core::services::history::ReadingPosition>,
    ) -> (ZoomMode, f32) {
        let default_zoom = f32::from(self.zoom_percent) / 100.;
        match saved {
            Some(saved) if self.remember_position => (
                ZoomMode::from_history(saved.fit),
                if saved.zoom.is_finite() {
                    saved.zoom.clamp(0.25, 3.)
                } else {
                    default_zoom
                },
            ),
            _ => (self.zoom_mode, default_zoom),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(in crate::app) struct HistoryPreferences {
    pub(in crate::app) recent_enabled: bool,
    pub(in crate::app) recent_limit: usize,
    pub(in crate::app) clear_on_exit: bool,
    pub(in crate::app) private_reading: bool,
}

impl Default for HistoryPreferences {
    fn default() -> Self {
        Self {
            recent_enabled: true,
            recent_limit: MAX_RECENT,
            clear_on_exit: false,
            private_reading: false,
        }
    }
}
