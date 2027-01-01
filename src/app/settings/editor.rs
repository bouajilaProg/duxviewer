use super::Preferences;
use crate::app::{
    Viewer,
    shortcuts::{self, Shortcut},
};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Disableable, Sizable, StyledExt, WindowExt,
    button::{Button, ButtonCustomVariant, ButtonVariant, ButtonVariants},
};

mod panels;
mod shortcuts_panel;

const SETTINGS_HEADER_HEIGHT: Pixels = px(54.);
const SETTINGS_FOOTER_HEIGHT: Pixels = px(55.);

fn settings_body_height(viewport_height: Pixels) -> Pixels {
    (viewport_height - SETTINGS_HEADER_HEIGHT - SETTINGS_FOOTER_HEIGHT - px(50.))
        .min(px(399.))
        .max(px(180.))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsPanel {
    Startup,
    Shortcuts,
    Reading,
    History,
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
    fn can_apply(&self) -> bool {
        self.recording.is_none() && shortcuts::conflicts(&self.draft.shortcuts).is_empty()
    }
}

impl Render for SettingsEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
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
                    .children(
                        [
                            (SettingsPanel::Startup, "Startup & opening"),
                            (SettingsPanel::Shortcuts, "Shortcuts"),
                            (SettingsPanel::Reading, "Reading"),
                            (SettingsPanel::History, "History & privacy"),
                        ]
                        .map(|(panel, label)| {
                            Button::new(label)
                                .ghost()
                                .w_full()
                                .justify_start()
                                .when(self.panel == panel, |button| button.bg(theme.accent))
                                .label(label)
                                .on_click(cx.listener(move |editor, _, _, cx| {
                                    editor.panel = panel;
                                    editor.recording = None;
                                    editor.error = None;
                                    cx.notify();
                                }))
                        }),
                    ),
            )
            .child(match self.panel {
                SettingsPanel::Startup => self.startup_panel(cx),
                SettingsPanel::History => self.history_panel(cx),
                SettingsPanel::Reading => self.reading_panel(cx),
                SettingsPanel::Shortcuts => self.shortcuts_panel(cx),
            })
    }
}

impl Viewer {
    pub(crate) fn show_link_destinations(&self) -> bool {
        self.preferences.show_link_destinations
    }

    pub(in crate::app) fn open_settings(&self, window: &mut Window, cx: &mut Context<Self>) {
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
                let startup_unchanged = draft.startup == editor.original.startup;
                let history_unchanged = draft.history == editor.original.history;
                let shortcuts_unchanged = draft.shortcuts == editor.original.shortcuts;
                let result = viewer.update(cx, |viewer, cx| {
                    let current = cx.global::<Preferences>();
                    if startup_unchanged {
                        draft.startup = current.startup.clone();
                    }
                    if history_unchanged {
                        draft.history = current.history.clone();
                    }
                    if shortcuts_unchanged {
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
