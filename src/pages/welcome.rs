use crate::app::Viewer;
use gpui::{prelude::*, *};
use gpui_component::button::{Button, ButtonVariants};

impl Viewer {
    pub fn welcome(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut page = div()
            .id("welcome")
            .size_full()
            .overflow_y_scroll()
            .p_8()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(crate::app::branding::duck(48.))
                    .child(div().text_3xl().child("DuxViewer")),
            )
            .child("A quiet place for your documents.")
            .child(
                div().flex().child(
                    Button::new("welcome-open")
                        .primary()
                        .label("Open document")
                        .on_click(cx.listener(|this, _, _, cx| this.open_dialog(cx))),
                ),
            )
            .child(div().mt_6().text_lg().child("Recent files"));
        if self.history.entries.is_empty() {
            page =
                page.child("No recent files yet. Open a PDF, Word document, spreadsheet or CSV.");
        } else {
            page = page.child(
                Button::new("clear-history")
                    .label("Clear history")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Err(error) = this.history.clear() {
                            this.status = format!("{error:#}");
                        }
                        cx.notify();
                    })),
            );
            for (index, recent) in self.history.entries.iter().enumerate() {
                let path = recent.path.clone();
                let remove = path.clone();
                let full_path = path.to_string_lossy().into_owned();
                let filename = path
                    .file_name()
                    .unwrap_or(path.as_os_str())
                    .to_string_lossy();
                let short_name = if filename.chars().count() > 56 {
                    format!("{}…", filename.chars().take(55).collect::<String>())
                } else {
                    filename.into_owned()
                };
                let label = format!(
                    "{}{}",
                    short_name,
                    if path.is_file() { "" } else { " (missing)" }
                );
                page = page.child(
                    div()
                        .flex()
                        .gap_2()
                        .items_center()
                        .child(
                            Button::new(("recent", index))
                                .label(label)
                                .tooltip(full_path)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_path(path.clone(), cx)
                                })),
                        )
                        .child(Button::new(("remove", index)).label("Remove").on_click(
                            cx.listener(move |this, _, _, cx| {
                                if let Err(error) = this.history.remove(&remove) {
                                    this.status = format!("{error:#}");
                                }
                                cx.notify();
                            }),
                        )),
                );
            }
        }
        page.into_any_element()
    }
}
