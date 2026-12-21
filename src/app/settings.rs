use super::{
    Viewer,
    shortcuts::{self, Overrides, SHORTCUT_GROUPS, Shortcut, key_label},
};
use crate::core::services::history::{MAX_RECENT, RECENT_LIMIT};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Disableable, Selectable, Sizable, StyledExt, WindowExt,
    button::{Button, ButtonCustomVariant, ButtonVariant, ButtonVariants},
    checkbox::Checkbox,
    scroll::ScrollableElement,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

const SHORTCUTS_FILE: &str = "shortcuts.json";
const ARROW_PAGE_NAVIGATION_FILE: &str = "arrow-page-navigation";
const SETTINGS_HEADER_HEIGHT: Pixels = px(54.);
const SETTINGS_FOOTER_HEIGHT: Pixels = px(55.);

fn settings_body_height(viewport_height: Pixels) -> Pixels {
    (viewport_height - SETTINGS_HEADER_HEIGHT - SETTINGS_FOOTER_HEIGHT - px(50.))
        .min(px(399.))
        .max(px(180.))
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Preferences {
    pub(super) shortcuts: Overrides,
    pub(super) history: HistoryPreferences,
    pub(super) startup: StartupPreferences,
}

impl Global for Preferences {}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct StartupPreferences {
    pub(super) restore_session: bool,
    pub(super) show_welcome: bool,
    pub(super) remember_window: bool,
    pub(super) open_in: OpenDestination,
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
pub(super) enum OpenDestination {
    #[default]
    CurrentTab,
    NewTab,
    NewWindow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsPanel {
    Startup,
    Shortcuts,
    History,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct HistoryPreferences {
    pub(super) recent_enabled: bool,
    pub(super) recent_limit: usize,
    pub(super) clear_on_exit: bool,
    pub(super) private_reading: bool,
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

#[derive(Deserialize)]
#[serde(untagged)]
enum StoredPreferences {
    Current(Preferences),
    Legacy(Overrides),
}

impl Preferences {
    pub(super) fn load(directory: &Path) -> Self {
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
        let overrides = &mut preferences.shortcuts;
        let conflicts = shortcuts::conflicts(overrides);
        // A newly introduced default must not erase an existing custom binding.
        for id in ["scroll_up", "scroll_down", "focus_files_path"] {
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

    fn save(&self, directory: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(directory)?;
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.persist(directory.join(SHORTCUTS_FILE))?;
        Ok(())
    }
}

struct SettingsEditor {
    original: Preferences,
    draft: Preferences,
    panel: SettingsPanel,
    recording: Option<&'static Shortcut>,
    error: Option<String>,
    focus_guard: Option<Subscription>,
    keystrokes: Option<Subscription>,
}

impl SettingsEditor {
    fn startup_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let startup = &self.draft.startup;
        div()
            .id("startup-settings")
            .flex_1()
            .min_w_0()
            .px_6()
            .py_4()
            .flex()
            .flex_col()
            .gap_3()
            .overflow_y_scroll()
            .child(
                div()
                    .text_size(px(20.))
                    .font_semibold()
                    .child("Startup & opening"),
            )
            .child(
                Checkbox::new("restore-session")
                    .label("Restore previously opened documents")
                    .checked(startup.restore_session)
                    .on_click(cx.listener(|editor, checked: &bool, _, cx| {
                        editor.draft.startup.restore_session = *checked;
                        cx.notify();
                    })),
            )
            .child(
                Checkbox::new("show-welcome")
                    .label("Show the welcome screen on startup")
                    .checked(startup.show_welcome)
                    .on_click(cx.listener(|editor, checked: &bool, _, cx| {
                        editor.draft.startup.show_welcome = *checked;
                        cx.notify();
                    })),
            )
            .child(
                Checkbox::new("remember-window")
                    .label("Remember window size and position")
                    .checked(startup.remember_window)
                    .on_click(cx.listener(|editor, checked: &bool, _, cx| {
                        editor.draft.startup.remember_window = *checked;
                        cx.notify();
                    })),
            )
            .child(div().text_sm().child("Open documents in"))
            .child(
                div().flex().flex_wrap().gap_2().children(
                    [
                        (OpenDestination::CurrentTab, "Current tab"),
                        (OpenDestination::NewTab, "New tab"),
                        (OpenDestination::NewWindow, "New window"),
                    ]
                    .map(|(destination, label)| {
                        Button::new(label)
                            .small()
                            .outline()
                            .selected(startup.open_in == destination)
                            .label(label)
                            .on_click(cx.listener(move |editor, _, _, cx| {
                                editor.draft.startup.open_in = destination;
                                cx.notify();
                            }))
                    }),
                ),
            )
            .when_some(self.error.clone(), |panel, error| {
                panel.child(div().text_sm().text_color(cx.theme().danger).child(error))
            })
            .into_any_element()
    }

    fn history_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let history = &self.draft.history;
        let theme = cx.theme();
        div()
            .id("history-settings")
            .flex_1()
            .min_w_0()
            .px_6()
            .py_4()
            .flex()
            .flex_col()
            .gap_3()
            .overflow_y_scroll()
            .child(div().text_size(px(20.)).font_semibold().child("History & privacy"))
            .child(
                Checkbox::new("record-recent")
                    .label("Remember recent files")
                    .checked(history.recent_enabled)
                    .on_click(cx.listener(|editor, checked: &bool, _, cx| {
                        editor.draft.history.recent_enabled = *checked;
                        cx.notify();
                    })),
            )
            .child(
                div().flex().items_center().gap_2()
                    .child(div().text_sm().child("Maximum recent files"))
                    .child(
                        Button::new("fewer-recent").small().label("−")
                            .disabled(!history.recent_enabled || history.recent_limit == 1)
                            .on_click(cx.listener(|editor, _, _, cx| {
                                editor.draft.history.recent_limit -= 1;
                                cx.notify();
                            })),
                    )
                    .child(div().min_w(px(22.)).text_sm().child(history.recent_limit.to_string()))
                    .child(
                        Button::new("more-recent").small().label("+")
                            .disabled(!history.recent_enabled || history.recent_limit == RECENT_LIMIT)
                            .on_click(cx.listener(|editor, _, _, cx| {
                                editor.draft.history.recent_limit += 1;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                Checkbox::new("clear-history-on-exit")
                    .label("Clear all document history on exit")
                    .checked(history.clear_on_exit)
                    .on_click(cx.listener(|editor, checked: &bool, _, cx| {
                        editor.draft.history.clear_on_exit = *checked;
                        cx.notify();
                    })),
            )
            .child(
                Checkbox::new("private-reading")
                    .label("Private reading")
                    .checked(history.private_reading)
                    .on_click(cx.listener(|editor, checked: &bool, _, cx| {
                        editor.draft.history.private_reading = *checked;
                        cx.notify();
                    })),
            )
            .child(div().text_sm().text_color(theme.muted_foreground).child(
                "Private reading skips recent files, reading positions and session history for documents opened in this mode.",
            ))
            .child(div().text_sm().text_color(theme.muted_foreground).child(
                "Use the Recent menu to clear each type of history separately.",
            ))
            .when_some(self.error.clone(), |panel, error| {
                panel.child(div().text_sm().text_color(theme.danger).child(error))
            })
            .into_any_element()
    }

    fn record(&mut self, shortcut: &'static Shortcut, key: &Keystroke, cx: &mut Context<Self>) {
        let modifiers_only = matches!(
            key.key.as_str(),
            "" | "shift" | "control" | "ctrl" | "alt" | "super" | "meta" | "platform" | "fn"
        );
        if modifiers_only {
            return;
        }
        if key.key == "escape" {
            self.recording = None;
            self.error = None;
        } else {
            let value =
                (!matches!(key.unparse().as_str(), "backspace" | "delete")).then(|| key.unparse());
            match shortcut.set(&mut self.draft.shortcuts, value) {
                Ok(()) => {
                    self.recording = None;
                    self.error = None;
                }
                Err(error) => self.error = Some(error),
            }
        }
        cx.notify();
    }

    fn can_apply(&self) -> bool {
        self.recording.is_none() && shortcuts::conflicts(&self.draft.shortcuts).is_empty()
    }

    fn shortcut_row(
        &self,
        shortcut: &'static Shortcut,
        conflicting: bool,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let keys = shortcut.keys(&self.draft.shortcuts);
        let recording = self
            .recording
            .is_some_and(|record| record.id == shortcut.id);
        let label = if recording {
            "Press a shortcut…".to_owned()
        } else {
            keys.first()
                .map_or_else(|| "Unassigned".into(), |key| key_label(key))
        };
        let aliases = (keys.len() > 1).then(|| {
            keys.iter()
                .skip(1)
                .map(|key| key_label(key))
                .collect::<Vec<_>>()
                .join(", ")
        });

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .min_h(px(44.))
            .py_1()
            .pr_3()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_sm()
                    .when(conflicting, |label| label.text_color(theme.danger))
                    .child(shortcut.label),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new(shortcut.id)
                            .small()
                            .min_w(px(132.))
                            .when(recording, |button| button.primary())
                            .when(conflicting, |button| button.danger().outline())
                            .label(label)
                            .when_some(aliases, |button, aliases| {
                                button.tooltip(format!("Also: {aliases}"))
                            })
                            .on_click(cx.listener(move |editor, _, window, cx| {
                                editor.recording = Some(shortcut);
                                editor.error = None;
                                cx.notify();
                                window.refresh();
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("clear-{}", shortcut.id)))
                            .small()
                            .ghost()
                            .label("Clear")
                            .tooltip(format!("Clear {}", shortcut.label))
                            .disabled(keys.is_empty() && !recording)
                            .on_click(cx.listener(move |editor, _, window, cx| {
                                let _ = shortcut.set(&mut editor.draft.shortcuts, None);
                                editor.recording = None;
                                editor.error = None;
                                cx.notify();
                                window.refresh();
                            })),
                    ),
            )
    }
}

impl Render for SettingsEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let conflicts = shortcuts::conflicts(&self.draft.shortcuts);
        div()
            .flex()
            .h(settings_body_height(window.viewport_size().height))
            .child(
                div()
                    .w(px(168.))
                    .flex_none()
                    .px_2()
                    .py_3()
                    .bg(theme.muted)
                    .border_r_1()
                    .border_color(theme.border)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children([(SettingsPanel::Startup, "Startup & opening"), (SettingsPanel::Shortcuts, "Shortcuts"), (SettingsPanel::History, "History & privacy")].map(|(panel, label)| {
                        Button::new(label).ghost().w_full().justify_start()
                            .when(self.panel == panel, |button| button.bg(theme.accent))
                            .label(label)
                            .on_click(cx.listener(move |editor, _, _, cx| {
                                editor.panel = panel;
                                editor.recording = None;
                                editor.error = None;
                                cx.notify();
                            }))
                    })),
            )
            .child(match self.panel {
                SettingsPanel::Startup => self.startup_panel(cx),
                SettingsPanel::History => self.history_panel(cx),
                SettingsPanel::Shortcuts => {
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .px_6()
                    .pt(px(22.))
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .pb_3()
                            .border_b_1()
                            .border_color(theme.border)
                            .child(div().text_size(px(20.)).line_height(px(24.)).font_semibold().child("Shortcuts"))
                            .child(
                                div()
                                    .text_xs()
                                    .line_height(px(16.))
                                    .text_color(theme.muted_foreground)
                                    .child("Click a shortcut to change it. Use Clear to leave it unassigned."),
                            )
                            .when(!conflicts.is_empty(), |header| {
                                header.child(div().text_sm().text_color(theme.danger)
                                    .child("Resolve the highlighted conflicts before applying."))
                            })
                            .when_some(self.error.clone(), |header, error| {
                                header.child(div().text_sm().text_color(theme.danger).child(error))
                            }),
                    )
                    .child(
                        div()
                            .id("shortcut-list")
                            .flex_1()
                            .min_h_0()
                            .children(SHORTCUT_GROUPS.iter().map(|(title, shortcuts)| {
                                div()
                                    .pt_3()
                                    .child(div().text_xs().font_semibold()
                                        .text_color(theme.muted_foreground).child(*title))
                                    .children(shortcuts.iter().map(|shortcut| {
                                        self.shortcut_row(shortcut, conflicts.contains(shortcut.id), cx)
                                    }))
                            }))
                            .child(
                                div().py_3().text_xs().text_color(theme.muted_foreground)
                                    .child("Tab / Shift + Tab moves focus. Esc dismisses. In spreadsheets, arrows move cells and Shift + arrows extend the selection."),
                            )
                            .overflow_y_scrollbar(),
                    )
                    .into_any_element()
                }
            })
    }
}

impl Viewer {
    pub(super) fn open_settings(&self, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }

        let viewer = cx.entity().downgrade();
        let editor = cx.new(|_| SettingsEditor {
            original: self.preferences.clone(),
            draft: self.preferences.clone(),
            panel: SettingsPanel::Startup,
            recording: None,
            error: None,
            keystrokes: None,
            focus_guard: None,
        });
        let active_editor = editor.clone();

        window.open_dialog(cx, move |dialog, window, cx| {
            let apply_editor = editor.clone();
            let reset_editor = editor.clone();
            let viewer = viewer.clone();
            let apply = move |cx: &mut App| {
                if !apply_editor.read(cx).can_apply() {
                    return false;
                }
                let editor = apply_editor.read(cx);
                let mut draft = editor.draft.clone();
                let original = editor.original.clone();
                let result = viewer.update(cx, |viewer, cx| {
                    let current = cx.global::<Preferences>();
                    if draft.startup == original.startup {
                        draft.startup = current.startup.clone();
                    }
                    if draft.history == original.history {
                        draft.history = current.history.clone();
                    }
                    if draft.shortcuts == original.shortcuts {
                        draft.shortcuts = current.shortcuts.clone();
                    }
                    if *current != draft {
                        draft.save(&viewer.paths.config)?;
                        if current.shortcuts != draft.shortcuts {
                            shortcuts::install(&draft.shortcuts, cx);
                        }
                        cx.set_global(draft);
                    }
                    anyhow::Ok(())
                });

                match result {
                    Ok(Ok(())) | Err(_) => true,
                    Ok(Err(error)) => {
                        tracing::warn!(%error, "Cannot save application preferences");
                        apply_editor.update(cx, |editor, cx| {
                            editor.error =
                                Some("Could not save preferences. Try Apply again.".into());
                            cx.notify();
                        });
                        false
                    }
                }
            };
            let apply_on_enter = apply.clone();
            let theme = cx.theme();
            let viewport = window.viewport_size();
            let dialog_height = SETTINGS_HEADER_HEIGHT
                + settings_body_height(viewport.height)
                + SETTINGS_FOOTER_HEIGHT;
            dialog
                .width((viewport.width - px(40.)).min(px(780.)))
                // The dialog component settles 30 px below its initial top margin.
                .margin_top(((viewport.height - dialog_height) / 2. - px(30.)).max(px(0.)))
                .p_0()
                .overflow_hidden()
                .close_button(false)
                .overlay(false)
                .title(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .h(SETTINGS_HEADER_HEIGHT)
                        .pl_5()
                        .pr_4()
                        .bg(theme.muted)
                        .border_b_1()
                        .border_color(theme.border)
                        .child(div().text_size(px(18.)).font_semibold().child("Settings"))
                        .child(
                            Button::new("close-settings")
                                .small()
                                .ghost()
                                .label("Close")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        ),
                )
                .child(editor.clone())
                .on_ok(move |_, _, cx| apply_on_enter(cx))
                .footer(move |_, _, _, cx| {
                    let editor = reset_editor.clone();
                    let can_apply = editor.read(cx).can_apply();
                    let apply = apply.clone();
                    let theme = cx.theme();
                    vec![
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap_2()
                            .h(SETTINGS_FOOTER_HEIGHT)
                            .pl_5()
                            .pr_4()
                            .bg(theme.muted)
                            .border_t_1()
                            .border_color(theme.border)
                            .child(
                                Button::new("reset-preferences")
                                    .small()
                                    .ghost()
                                    .px_0()
                                    .text_color(theme.muted_foreground)
                                    .label("Reset to defaults")
                                    .on_click(move |_, window, cx| {
                                        editor.update(cx, |editor, cx| {
                                            editor.draft = Preferences::default();
                                            editor.recording = None;
                                            editor.error = None;
                                            cx.notify();
                                        });
                                        window.refresh();
                                    }),
                            )
                            .child(div().flex_1())
                            .child(
                                Button::new("cancel-settings")
                                    .with_variant(ButtonVariant::Custom(
                                        ButtonCustomVariant::new(cx)
                                            .foreground(theme.secondary_foreground)
                                            .color(theme.accent)
                                            .hover(
                                                theme.accent.blend(theme.foreground.opacity(0.08)),
                                            )
                                            .active(
                                                theme.accent.blend(theme.foreground.opacity(0.14)),
                                            ),
                                    ))
                                    .w(px(72.))
                                    .h(px(30.))
                                    .px_0()
                                    .child(div().text_size(px(13.)).child("Cancel"))
                                    .on_click(|_, window, cx| window.close_dialog(cx)),
                            )
                            .child(
                                Button::new("apply-settings")
                                    .primary()
                                    .disabled(!can_apply)
                                    .w(px(72.))
                                    .h(px(30.))
                                    .px_0()
                                    .child(div().text_size(px(13.)).child("Apply"))
                                    .on_click(move |_, window, cx| {
                                        if apply(cx) {
                                            window.close_dialog(cx);
                                        }
                                    }),
                            )
                            .into_any_element(),
                    ]
                })
        });

        let editor = active_editor.downgrade();
        let dialog_window = window.window_handle();
        let keystrokes = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != dialog_window || !window.has_active_dialog(cx) {
                return;
            }
            let recording = editor
                .upgrade()
                .and_then(|editor| editor.read(cx).recording);
            if let Some(shortcut) = recording {
                cx.stop_propagation();
                let _ = editor.update(cx, |editor, cx| {
                    editor.record(shortcut, &event.keystroke, cx)
                });
                window.refresh();
            }
        });
        active_editor.update(cx, |editor, _| editor.keystrokes = Some(keystrokes));

        if let Some(focus) = window.focused(cx) {
            active_editor.update(cx, |editor, cx| {
                let modal_focus = focus.clone();
                editor.focus_guard =
                    Some(cx.on_focus_out(&focus, window, move |_, _, window, cx| {
                        if window.has_active_dialog(cx) {
                            modal_focus.focus(window);
                        }
                    }));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ARROW_PAGE_NAVIGATION_FILE, OpenDestination, Preferences, SHORTCUTS_FILE,
        StartupPreferences, shortcuts,
    };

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
        assert!(preferences.startup.open_in == OpenDestination::CurrentTab);
        assert_eq!(preferences.history.recent_limit, 4);

        preferences.startup = StartupPreferences {
            restore_session: true,
            show_welcome: false,
            remember_window: true,
            open_in: OpenDestination::NewWindow,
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
        preferences.history.private_reading = true;
        preferences.history.recent_enabled = false;
        preferences.history.clear_on_exit = true;
        preferences.history.recent_limit = 11;
        preferences.save(path).unwrap();
        assert!(Preferences::load(path) == preferences);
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
