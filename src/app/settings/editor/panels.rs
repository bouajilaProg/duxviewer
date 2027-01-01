use super::SettingsEditor;
use crate::app::settings::{OpenDestination, ReadingPreferences, ZoomMode};
use crate::core::services::history::RECENT_LIMIT;
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Disableable, Selectable, Sizable, StyledExt, button::Button, checkbox::Checkbox,
    scroll::ScrollableElement,
};

impl SettingsEditor {
    pub(super) fn startup_panel(&self, cx: &mut Context<Self>) -> AnyElement {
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

    pub(super) fn reading_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let reading = &self.draft.reading;
        let danger = cx.theme().danger;
        div()
            .id("reading-settings")
            .flex_1()
            .min_w_0()
            .px_6()
            .py_4()
            .flex()
            .flex_col()
            .gap_3()
            .overflow_y_scrollbar()
            .child(div().text_size(px(20.)).font_semibold().child("Reading"))
            .child(
                Checkbox::new("remember-position")
                    .label("Remember each document’s page and zoom")
                    .checked(reading.remember_position)
                    .on_click(cx.listener(|editor, checked: &bool, _, cx| {
                        editor.draft.reading.remember_position = *checked;
                        cx.notify();
                    })),
            )
            .child(Self::reading_options(
                "Default zoom mode",
                [
                    ("Custom", ZoomMode::Custom),
                    ("Fit width", ZoomMode::FitWidth),
                    ("Fit page", ZoomMode::FitPage),
                    ("Actual size", ZoomMode::ActualSize),
                ],
                reading.zoom_mode,
                |reading, mode| reading.zoom_mode = mode,
                cx,
            ))
            .child(Self::reading_step(
                "Default zoom",
                "%",
                25..=300,
                5,
                (reading.zoom_percent, reading.zoom_mode == ZoomMode::Custom),
                |reading| &mut reading.zoom_percent,
                cx,
            ))
            .child(Self::reading_options(
                "Scrolling",
                [("Continuous", true), ("Single page", false)],
                reading.continuous,
                |reading, value| reading.continuous = value,
                cx,
            ))
            .child(Self::reading_step(
                "Scroll speed",
                "%",
                25..=300,
                25,
                (reading.scroll_percent, true),
                |reading| &mut reading.scroll_percent,
                cx,
            ))
            .child(Self::reading_options(
                "Page layout",
                [("One column", false), ("Facing pages", true)],
                reading.facing_pages,
                |reading, value| reading.facing_pages = value,
                cx,
            ))
            .child(Self::reading_step(
                "Page spacing",
                " px",
                0..=96,
                4,
                (reading.page_spacing, true),
                |reading| &mut reading.page_spacing,
                cx,
            ))
            .child(
                Checkbox::new("crop-margins")
                    .label("Automatically crop empty page margins")
                    .checked(reading.crop_margins)
                    .on_click(cx.listener(|editor, checked: &bool, _, cx| {
                        editor.draft.reading.crop_margins = *checked;
                        cx.notify();
                    })),
            )
            .child(
                Checkbox::new("show-link-destinations")
                    .label("Show PDF link destinations on hover")
                    .checked(self.draft.show_link_destinations)
                    .on_click(cx.listener(|editor, checked: &bool, _, cx| {
                        editor.draft.show_link_destinations = *checked;
                        cx.notify();
                    })),
            )
            .when_some(self.error.clone(), |panel, error| {
                panel.child(div().text_sm().text_color(danger).child(error))
            })
            .into_any_element()
    }

    fn reading_options<T: Copy + PartialEq + 'static>(
        label: &'static str,
        options: impl IntoIterator<Item = (&'static str, T)>,
        selected: T,
        set: fn(&mut ReadingPreferences, T),
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_sm().child(label))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(options.into_iter().map(|(name, value)| {
                        Button::new(name)
                            .small()
                            .outline()
                            .selected(selected == value)
                            .label(name)
                            .on_click(cx.listener(move |editor, _, _, cx| {
                                set(&mut editor.draft.reading, value);
                                cx.notify();
                            }))
                    })),
            )
    }

    fn reading_step(
        label: &'static str,
        unit: &'static str,
        range: std::ops::RangeInclusive<u16>,
        step: u16,
        (value, enabled): (u16, bool),
        field: fn(&mut ReadingPreferences) -> &mut u16,
        cx: &mut Context<Self>,
    ) -> Div {
        let (min, max) = range.into_inner();
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().text_sm().min_w(px(104.)).child(label))
            .child(
                Button::new((label, 0usize))
                    .small()
                    .label("−")
                    .disabled(!enabled || value == min)
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        let value = field(&mut editor.draft.reading);
                        *value = value.saturating_sub(step).max(min);
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .min_w(px(50.))
                    .text_sm()
                    .text_center()
                    .child(format!("{value}{unit}")),
            )
            .child(
                Button::new((label, 1usize))
                    .small()
                    .label("+")
                    .disabled(!enabled || value == max)
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        let value = field(&mut editor.draft.reading);
                        *value = value.saturating_add(step).min(max);
                        cx.notify();
                    })),
            )
    }

    pub(super) fn history_panel(&self, cx: &mut Context<Self>) -> AnyElement {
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
}
