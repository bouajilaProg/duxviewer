use crate::{app::Viewer, core::backends::text::TextDocument};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Disableable, Sizable,
    button::{Button, ButtonVariants},
    highlighter::HighlightTheme,
    input::{Input, InputState},
    text::{PreparedMarkdown, TextView},
};

enum TextContent {
    Markdown(PreparedMarkdown),
    Source(SharedString),
}

pub struct TextReader {
    content: TextContent,
    page: usize,
    pub(crate) count: usize,
    pending_page: Option<usize>,
}

impl TextReader {
    pub(crate) fn is_markdown(&self) -> bool {
        matches!(self.content, TextContent::Markdown(_))
    }

    pub fn open(
        document: &mut TextDocument,
        page: usize,
        highlight_theme: &HighlightTheme,
    ) -> anyhow::Result<Self> {
        let count = document.page_count();
        let page = page.min(count.saturating_sub(1));
        let content = match document.preview.take() {
            Some(preview) if document.byte_len > 0 => TextContent::Markdown(
                PreparedMarkdown::with_local_images(preview.tree, preview.images, highlight_theme),
            ),
            _ => TextContent::Source(document.read_page(page)?.into()),
        };
        Ok(Self {
            content,
            page,
            count,
            pending_page: None,
        })
    }

    pub(crate) fn page(&self) -> usize {
        self.page
    }
}

impl Viewer {
    pub fn text_reader(
        &self,
        reader: &TextReader,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = SharedString::from(format!("text-reader-{}-{}", self.reader.id, reader.page));
        let content = match &reader.content {
            TextContent::Markdown(markdown) => div()
                .size_full()
                .p_6()
                .child(
                    TextView::prepared_markdown(key, markdown, window, cx)
                        .font_scale(self.reader.zoom)
                        .selectable(true)
                        .scrollable(true),
                )
                .into_any_element(),
            TextContent::Source(text) if text.is_empty() => {
                div().p_6().child("This file is empty.").into_any_element()
            }
            TextContent::Source(text) => {
                let state = window.use_keyed_state(key, cx, |window, cx| {
                    InputState::new(window, cx)
                        .multi_line(true)
                        .default_value(text.clone())
                });
                div()
                    .size_full()
                    .p_4()
                    .font_family("monospace")
                    .child(Input::new(&state).h_full().appearance(false).disabled(true))
                    .into_any_element()
            }
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .when(reader.count > 1, |this| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_4()
                        .py_1()
                        .child(
                            Button::new("previous-text-page")
                                .small()
                                .ghost()
                                .label("Previous page")
                                .disabled(reader.pending_page.is_some() || reader.page == 0)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.move_text_page(-1, cx)),
                                ),
                        )
                        .child(format!("Page {} of {}", reader.page + 1, reader.count))
                        .child(
                            Button::new("next-text-page")
                                .small()
                                .ghost()
                                .label("Next page")
                                .disabled(
                                    reader.pending_page.is_some()
                                        || reader.page + 1 == reader.count,
                                )
                                .on_click(cx.listener(|this, _, _, cx| this.move_text_page(1, cx))),
                        ),
                )
            })
            .child(div().flex_1().min_h_0().overflow_hidden().child(content))
            .into_any_element()
    }

    pub fn move_text_page(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Some(page) = self.reader.text_reader.as_ref().and_then(|reader| {
            reader
                .pending_page
                .unwrap_or(reader.page)
                .checked_add_signed(delta)
        }) {
            self.go_to_text_page(page, cx);
        }
    }

    pub fn go_to_text_page(&mut self, page: usize, cx: &mut Context<Self>) {
        let Some(reader) = &mut self.reader.text_reader else {
            return;
        };
        if page >= reader.count || page == reader.pending_page.unwrap_or(reader.page) {
            return;
        }
        let Some(document) = self.reader.document.clone() else {
            return;
        };
        if reader.pending_page.replace(page).is_some() {
            return;
        }

        cx.notify();
        let id = self.reader.id;
        cx.spawn(async move |this, cx| {
            let mut page = page;
            loop {
                let document = document.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        document
                            .lock()
                            .map_err(|_| anyhow::anyhow!("Document worker failed"))?
                            .text_document_mut()
                            .ok_or_else(|| anyhow::anyhow!("No text document"))?
                            .read_page(page)
                    })
                    .await;
                let Ok(Some(next)) = this.update(cx, |this, cx| {
                    let reader = this.reader_by_id(id)?.text_reader.as_mut()?;
                    let latest = reader.pending_page.take()?;
                    if latest != page && latest != reader.page {
                        reader.pending_page = Some(latest);
                        return Some(latest);
                    }
                    if latest == page {
                        match result {
                            Ok(content) => {
                                reader.page = page;
                                reader.content = TextContent::Source(content.into());
                            }
                            Err(error) => {
                                this.show_notice(format!("Cannot load text page: {error:#}"), cx);
                            }
                        }
                    }
                    cx.notify();
                    None
                }) else {
                    break;
                };
                page = next;
            }
        })
        .detach();
    }
}
