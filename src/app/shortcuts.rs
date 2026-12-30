use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Overrides = BTreeMap<String, Option<String>>;

pub(super) struct Shortcut {
    pub id: &'static str,
    pub label: &'static str,
    pub defaults: &'static [&'static str],
    action: fn() -> Box<dyn Action>,
    pages_only: bool,
}

macro_rules! shortcut {
    ($id:literal, $label:literal, $action:ident, $pages:expr, [$($key:literal),*]) => {
        Shortcut {
            id: $id,
            label: $label,
            defaults: &[$($key),*],
            action: || Box::new($action),
            pages_only: $pages,
        }
    };
}

pub(super) static SHORTCUT_GROUPS: &[(&str, &[Shortcut])] = &[
    (
        "Pages",
        &[
            shortcut!(
                "previous_page",
                "Previous page",
                PreviousPage,
                true,
                ["left"]
            ),
            shortcut!("next_page", "Next page", NextPage, true, ["right"]),
            shortcut!("scroll_up", "Scroll up", ScrollUp, true, ["up"]),
            shortcut!("scroll_down", "Scroll down", ScrollDown, true, ["down"]),
            shortcut!(
                "previous_page_alternate",
                "Previous page (alternate)",
                PreviousPage,
                true,
                ["pageup"]
            ),
            shortcut!(
                "next_page_alternate",
                "Next page (alternate)",
                NextPage,
                true,
                ["pagedown"]
            ),
        ],
    ),
    (
        "Files",
        &[
            shortcut!("open", "Open", Open, false, ["ctrl-o"]),
            shortcut!(
                "toggle_files_sidebar",
                "Toggle Files sidebar",
                ToggleFilesSidebar,
                false,
                ["ctrl-b"]
            ),
            shortcut!(
                "focus_files_path",
                "Focus folder path",
                FocusFilesPath,
                false,
                ["ctrl-l"]
            ),
            shortcut!(
                "previous_file",
                "Previous file",
                PreviousFile,
                false,
                ["ctrl-left"]
            ),
            shortcut!("next_file", "Next file", NextFile, false, ["ctrl-right"]),
        ],
    ),
    (
        "Zoom and fit",
        &[
            shortcut!(
                "zoom_in",
                "Zoom in",
                ZoomIn,
                false,
                [
                    "ctrl-+",
                    "ctrl-=",
                    "ctrl-shift-=",
                    "ctrl-shift-+",
                    "ctrl-add"
                ]
            ),
            shortcut!(
                "zoom_out",
                "Zoom out",
                ZoomOut,
                false,
                ["ctrl--", "ctrl-subtract"]
            ),
            shortcut!("fit_width", "Fit width", FitWidth, true, []),
            shortcut!("fit_page", "Fit page", FitPage, true, []),
        ],
    ),
    (
        "Find",
        &[
            shortcut!("find", "Find", Find, false, ["ctrl-f"]),
            shortcut!(
                "next_result",
                "Next search result",
                NextResult,
                false,
                ["f3"]
            ),
            shortcut!(
                "previous_result",
                "Previous search result",
                PreviousResult,
                false,
                ["shift-f3"]
            ),
        ],
    ),
    (
        "Selection",
        &[
            shortcut!("copy", "Copy selection", CopySelection, false, ["ctrl-c"]),
            shortcut!(
                "select_all",
                "Select document text",
                SelectDocumentText,
                false,
                ["ctrl-a"]
            ),
        ],
    ),
    (
        "Application",
        &[
            shortcut!("home", "Home", Home, false, ["ctrl-h"]),
            shortcut!(
                "toggle_fullscreen",
                "Toggle fullscreen",
                ToggleFullscreen,
                false,
                ["f11"]
            ),
            shortcut!("quit", "Quit", Quit, false, ["ctrl-q"]),
        ],
    ),
];

pub(super) fn all() -> impl Iterator<Item = &'static Shortcut> {
    SHORTCUT_GROUPS
        .iter()
        .flat_map(|(_, shortcuts)| shortcuts.iter())
}

pub(super) fn conflicts(overrides: &Overrides) -> BTreeSet<&'static str> {
    let mut owners = BTreeMap::new();
    let mut conflicts = BTreeSet::new();
    for shortcut in all() {
        for key in shortcut.keys(overrides) {
            if let Some(other) = owners.insert(key, shortcut.id)
                && other != shortcut.id
            {
                conflicts.insert(other);
                conflicts.insert(shortcut.id);
            }
        }
    }
    conflicts
}

impl Shortcut {
    pub fn keys<'a>(&'a self, overrides: &'a Overrides) -> Vec<&'a str> {
        match overrides.get(self.id) {
            Some(key) => key.as_deref().into_iter().collect(),
            None => self.defaults.to_vec(),
        }
    }

    pub fn validate(&self, key: Option<&str>) -> Result<(), String> {
        if let Some(key) = key {
            let parsed =
                Keystroke::parse(key).map_err(|_| "This key cannot be assigned.".to_owned())?;
            if key.split_whitespace().count() != 1
                || matches!(parsed.key.as_str(), "escape" | "enter" | "tab")
            {
                return Err("This key is reserved for keyboard navigation.".into());
            }
            if !self.pages_only
                && matches!(
                    key,
                    "left"
                        | "right"
                        | "up"
                        | "down"
                        | "shift-left"
                        | "shift-right"
                        | "shift-up"
                        | "shift-down"
                )
            {
                return Err("This shortcut is used for spreadsheet navigation.".into());
            }
        }
        Ok(())
    }

    pub fn set(&self, overrides: &mut Overrides, key: Option<String>) -> Result<(), String> {
        self.validate(key.as_deref())?;
        if key.as_deref() == self.defaults.first().copied() {
            overrides.remove(self.id);
        } else {
            overrides.insert(self.id.to_owned(), key);
        }
        Ok(())
    }
}

pub(super) fn install(overrides: &Overrides, cx: &mut App) {
    let action_names: Vec<_> = all().map(|shortcut| (shortcut.action)().name()).collect();
    let fixed: Vec<_> = cx
        .key_bindings()
        .borrow()
        .bindings()
        .filter(|binding| !action_names.contains(&binding.action().name()))
        .cloned()
        .collect();
    let mut bindings = fixed;
    for shortcut in all() {
        for key in shortcut.keys(overrides) {
            let context = if matches!(shortcut.id, "scroll_up" | "scroll_down") {
                "DuxViewer && ScrollableDocument && !Input"
            } else if matches!(shortcut.id, "zoom_in" | "zoom_out") {
                "DuxViewer && ZoomableDocument && !Input"
            } else if shortcut.pages_only {
                "DuxViewer && PaginatedDocument && !Input"
            } else if matches!(shortcut.id, "focus_files_path" | "toggle_fullscreen")
                || (shortcut.defaults.contains(&key)
                    && matches!(
                        shortcut.id,
                        "open"
                            | "toggle_files_sidebar"
                            | "find"
                            | "next_result"
                            | "previous_result"
                            | "quit"
                    ))
                || (matches!(shortcut.id, "find" | "next_result" | "previous_result")
                    && Keystroke::parse(key).is_ok_and(|stroke| {
                        stroke
                            .key
                            .strip_prefix('f')
                            .is_some_and(|number| number.parse::<u8>().is_ok())
                    }))
            {
                "DuxViewer"
            } else {
                "DuxViewer && !Input"
            };
            let context = KeyBindingContextPredicate::parse(context).expect("shortcut context");
            if let Ok(binding) = KeyBinding::load(
                key,
                (shortcut.action)(),
                Some(context.into()),
                false,
                None,
                &DummyKeyboardMapper,
            ) {
                bindings.push(binding);
            }
        }
    }
    cx.clear_key_bindings();
    cx.bind_keys(bindings);
}

pub(super) fn label_for(overrides: &Overrides, id: &str) -> Option<String> {
    let shortcut = all().find(|shortcut| shortcut.id == id)?;
    shortcut.keys(overrides).first().map(|key| key_label(key))
}

pub(super) fn key_label(key: &str) -> String {
    let Ok(key) = Keystroke::parse(key) else {
        return key.to_owned();
    };
    let label = match key.key.as_str() {
        "left" => "Left".into(),
        "right" => "Right".into(),
        "up" => "Up".into(),
        "down" => "Down".into(),
        "pageup" => "Page Up".into(),
        "pagedown" => "Page Down".into(),
        "space" => "Space".into(),
        "+" => "Plus".into(),
        "-" => "Minus".into(),
        key => key.to_uppercase(),
    };
    let mut parts = Vec::new();
    for (pressed, name) in [
        (key.modifiers.control, "Ctrl"),
        (key.modifiers.alt, "Alt"),
        (key.modifiers.shift, "Shift"),
        (
            key.modifiers.platform,
            if cfg!(target_os = "macos") {
                "Cmd"
            } else {
                "Super"
            },
        ),
        (key.modifiers.function, "Fn"),
    ] {
        if pressed {
            parts.push(name);
        }
    }
    parts.push(&label);
    parts.join(" + ")
}
