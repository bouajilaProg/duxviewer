use super::SettingsEditor;
use crate::app::shortcuts::{self, SHORTCUT_GROUPS, Shortcut, key_label};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Disableable, Sizable, StyledExt,
    button::{Button, ButtonVariants},
    scroll::ScrollableElement,
};

impl SettingsEditor {
    pub(super) fn record(
        &mut self,
        shortcut: &'static Shortcut,
        key: &Keystroke,
        cx: &mut Context<Self>,
    ) {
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
            let binding = key.unparse();
            let value = (!matches!(binding.as_str(), "backspace" | "delete")).then_some(binding);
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

    pub(super) fn shortcuts_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let conflicts = shortcuts::conflicts(&self.draft.shortcuts);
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
}
