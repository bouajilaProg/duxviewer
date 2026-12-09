use crate::app::Viewer;
use gpui::{prelude::*, *};
use gpui_component::ActiveTheme;
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants};
use std::path::Path;

fn file_badge(path: &Path) -> impl IntoElement {
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_uppercase();
    let (background, foreground) = match extension.as_str() {
        "PDF" => (0xffeded, 0xa82c38),
        "XLS" | "XLSX" | "CSV" => (0xe8f4ed, 0x25633e),
        _ => (0xeeeafa, 0x65449a),
    };
    div()
        .flex_none()
        .w(px(42.))
        .h(px(36.))
        .rounded_md()
        .bg(rgb(background))
        .text_color(rgb(foreground))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .flex()
        .items_center()
        .justify_center()
        .child(extension)
}

impl Viewer {
    fn recent_files(&self, content_width: f32, cx: &mut Context<Self>) -> Div {
        let mut recent_files = div()
            .w(px(content_width))
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mb_1()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Recent"))
                    .child(
                        Button::new("clear-history")
                            .ghost()
                            .label("Clear history")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Err(error) = this.history.clear() {
                                    this.status = format!("{error:#}");
                                }
                                this.recent_files_visible = false;
                                cx.notify();
                            })),
                    ),
            );
        for (index, recent) in self
            .history
            .entries
            .iter()
            .take(crate::core::services::history::MAX_RECENT)
            .enumerate()
        {
            let path = recent.path.clone();
            let remove = path.clone();
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned();
            let detail = if path.is_file() {
                path.parent()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default()
            } else {
                "File missing · choose another document or remove this entry".into()
            };
            recent_files = recent_files.child(
                div()
                    .id(("recent-row", index))
                    .w(px(content_width))
                    .min_w_0()
                    .overflow_hidden()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded_lg()
                    .hover(|row| row.bg(cx.theme().accent).border_color(cx.theme().ring))
                    .p(px(8.))
                    .child(file_badge(&path))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .child(
                                Button::new(("recent", index))
                                    .custom(ButtonCustomVariant::new(cx))
                                    .cursor_pointer()
                                    .w_full()
                                    .justify_start()
                                    .px(px(0.))
                                    .overflow_hidden()
                                    .label(name)
                                    .tooltip(path.to_string_lossy().into_owned())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_path(path.clone(), cx)
                                    })),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(detail),
                            ),
                    )
                    .child(
                        Button::new(("remove", index))
                            .ghost()
                            .w(px(80.))
                            .flex_none()
                            .label("Remove")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Err(error) = this.history.remove(&remove) {
                                    this.status = format!("{error:#}");
                                }
                                cx.notify();
                            })),
                    ),
            );
        }
        recent_files
    }

    pub fn welcome(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let content_width = (f32::from(window.viewport_size().width) - 48.).clamp(200., 560.);
        div()
            .id("welcome")
            .size_full()
            .min_w_0()
            .overflow_y_scroll()
            .px_6()
            .py_8()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .w(px(content_width))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .mt_4()
                            .mb_2()
                            .w(px(64.))
                            .h(px(78.))
                            .rounded_lg()
                            .border_1()
                            .border_color(cx.theme().border)
                            .bg(cx.theme().accent)
                            .flex()
                            .flex_col()
                            .justify_center()
                            .px_4()
                            .gap_2()
                            .children([32., 32., 22.].into_iter().map(|width| {
                                div()
                                    .w(px(width))
                                    .h(px(3.))
                                    .rounded_sm()
                                    .bg(cx.theme().primary)
                            })),
                    )
                    .child(
                        div()
                            .text_size(px(30.))
                            .font_weight(FontWeight::BOLD)
                            .child("DuxViewer"),
                    )
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .child("A minimal document viewer."),
                    )
                    .child(
                        Button::new("welcome-open")
                            .primary()
                            .mt_2()
                            .label("Open document")
                            .on_click(cx.listener(|this, _, _, cx| this.open_dialog(cx))),
                    )
                    .when(!self.history.entries.is_empty(), |view| {
                        view.child(
                            Button::new("toggle-recent-files")
                                .ghost()
                                .label(if self.recent_files_visible {
                                    "Hide recent files"
                                } else {
                                    "Show recent files"
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.recent_files_visible = !this.recent_files_visible;
                                    cx.notify();
                                })),
                        )
                        .when(self.recent_files_visible, |view| {
                            view.child(
                                div()
                                    .mt_3()
                                    .w_full()
                                    .child(self.recent_files(content_width, cx)),
                            )
                        })
                    }),
            )
            .into_any_element()
    }
}
