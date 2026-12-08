use super::Viewer;
use crate::core::document::{Cell, SearchRect};
use gpui::{prelude::*, *};
use gpui_component::ActiveTheme;
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
    input::{Input, InputState},
};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

// Preserve original UTF-8 byte boundaries even when case folding expands a
// character (for example, capital dotted I).
fn match_ranges(text: &str, query: &str) -> Vec<std::ops::Range<usize>> {
    if query.is_empty() {
        return Vec::new();
    }
    let mut folded = String::new();
    let mut boundaries = Vec::new();
    for (start, character) in text.char_indices() {
        let lower = character.to_lowercase().to_string();
        boundaries.extend(std::iter::repeat_n(
            (start, start + character.len_utf8()),
            lower.len(),
        ));
        folded.push_str(&lower);
    }
    let query = query.to_lowercase();
    let mut ranges: Vec<_> = folded
        .match_indices(&query)
        .map(|(start, _)| boundaries[start].0..boundaries[start + query.len() - 1].1)
        .collect();
    ranges.dedup();
    ranges
}

fn match_preview(text: &str, query: &str) -> String {
    let Some(found) = match_ranges(text, query).into_iter().next() else {
        return text.chars().take(160).collect();
    };
    let start = text[..found.start]
        .char_indices()
        .rev()
        .nth(40)
        .map_or(0, |(i, _)| i);
    let end = text[found.end..]
        .char_indices()
        .nth(80)
        .map_or(text.len(), |(i, _)| found.end + i);
    format!(
        "{}{}{}",
        if start > 0 { "…" } else { "" },
        text[start..end].replace(['\n', '\r'], " "),
        if end < text.len() { "…" } else { "" }
    )
}

#[cfg(test)]
mod tests {
    use super::{match_preview, match_ranges};
    #[test]
    fn highlights_preserve_unicode_byte_boundaries() {
        let text = "İ duck DUCK 🦆";
        let ranges = match_ranges(text, "duck");
        assert_eq!(
            ranges.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(),
            vec!["duck", "DUCK"]
        );
        assert_eq!(&text[match_ranges(text, "i")[0].clone()], "İ");
        assert!(match_ranges(text, "").is_empty());
    }
    #[test]
    fn preview_includes_matches_beyond_the_start_of_a_page() {
        let text = format!(
            "{} needle {}",
            "context ".repeat(100),
            "suffix ".repeat(100)
        );
        let preview = match_preview(&text, "NEEDLE");
        assert!(preview.contains("needle"));
        assert!(preview.chars().count() < 160);
    }
}

#[derive(Clone)]
pub struct SearchHit {
    pub page: Option<usize>,
    pub cell: Option<Cell>,
    pub preview: String,
    pub rectangles: Vec<SearchRect>,
}

pub struct SearchUi {
    pub query: Entity<InputState>,
    pub hits: Vec<SearchHit>,
    pub cursor: usize,
    pub busy: bool,
    pub epoch: Arc<AtomicU64>,
    pub page_text: Option<String>,
    pub term: String,
    pub completed: bool,
}
impl SearchUi {
    pub fn new(window: &mut Window, cx: &mut Context<Viewer>) -> Self {
        Self {
            query: cx.new(|cx| InputState::new(window, cx).placeholder("Find text")),
            hits: Vec::new(),
            cursor: 0,
            busy: false,
            epoch: Arc::new(AtomicU64::new(0)),
            page_text: None,
            term: String::new(),
            completed: false,
        }
    }
    pub fn cancel(&mut self) {
        self.epoch.fetch_add(1, Ordering::Relaxed);
        self.busy = false;
        self.hits.clear();
        self.page_text = None;
        self.term.clear();
        self.completed = false;
    }
}
impl Viewer {
    pub fn search_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .px(px(16.))
            .py(px(8.))
            .flex_none()
            .bg(cx.theme().muted)
            .border_b_1()
            .border_color(cx.theme().border)
            .child("Find text")
            .child(
                div()
                    .flex_1()
                    .min_w(px(100.))
                    .max_w(px(220.))
                    .child(Input::new(&self.search.query)),
            )
            .child(
                Button::new("find")
                    .label(if self.search.busy {
                        "Searching…"
                    } else {
                        "Find"
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.start_search(cx))),
            )
            .child(
                Button::new("previous-result")
                    .ghost()
                    .label("‹")
                    .tooltip("Previous result")
                    .disabled(self.search.hits.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| this.search_result(-1, cx))),
            )
            .child(
                Button::new("next-result")
                    .ghost()
                    .label("›")
                    .tooltip("Next result")
                    .disabled(self.search.hits.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| this.search_result(1, cx))),
            )
            .when(!self.pages.is_empty(), |d| {
                d.child(
                    Button::new("page-text")
                        .label("Page text")
                        .on_click(cx.listener(|this, _, _, cx| this.show_page_text(cx))),
                )
            })
            .child(if self.search.completed && self.search.hits.is_empty() {
                "No matches".into()
            } else if self.search.hits.is_empty() {
                String::new()
            } else {
                format!(
                    "{} / {} matching {} (limit 1000)",
                    self.search.cursor + 1,
                    self.search.hits.len(),
                    if self.pages.is_empty() {
                        "cells"
                    } else {
                        "pages"
                    }
                )
            })
            .when_some(self.search.hits.get(self.search.cursor), |bar, hit| {
                let highlights = match_ranges(&hit.preview, &self.search.term)
                    .into_iter()
                    .map(|range| {
                        (
                            range,
                            HighlightStyle {
                                background_color: Some(cx.theme().warning),
                                color: Some(cx.theme().warning_foreground),
                                ..Default::default()
                            },
                        )
                    });
                bar.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .text_size(px(13.))
                        .child(StyledText::new(hit.preview.clone()).with_highlights(highlights)),
                )
            })
            .into_any_element()
    }
    pub fn start_search(&mut self, cx: &mut Context<Self>) {
        let query = self.search.query.read(cx).value().to_lowercase();
        if query.trim().is_empty() {
            self.status = "Enter text to find.".into();
            cx.notify();
            return;
        }
        let Some(document) = self.document.clone() else {
            return;
        };
        self.search.cancel();
        self.search.term = query.clone();
        self.search.busy = true;
        let epoch = self.search.epoch.clone();
        let ticket = epoch.load(Ordering::Relaxed);
        let pages = self.pages.len();
        let sheet = self.sheets.get(self.active_sheet).cloned();
        let worker = cx.background_executor().spawn(async move {
            let mut hits = Vec::new();
            for page in 0..pages {
                if epoch.load(Ordering::Relaxed) != ticket {
                    break;
                }
                let text = document
                    .lock()
                    .map_err(|_| anyhow::anyhow!("Document worker failed"))?
                    .text(page)?;
                let rectangles = document
                    .lock()
                    .map_err(|_| anyhow::anyhow!("Document worker failed"))?
                    .search_rects(page, &query)?;
                if !rectangles.is_empty() || !match_ranges(&text, &query).is_empty() {
                    hits.push(SearchHit {
                        page: Some(page),
                        cell: None,
                        preview: match_preview(&text, &query),
                        rectangles,
                    });
                }
                if hits.len() >= 1000 {
                    break;
                }
            }
            if let Some(sheet) = sheet {
                'scan: for row in (0..sheet.rows).step_by(128) {
                    for column in (0..sheet.columns).step_by(64) {
                        if epoch.load(Ordering::Relaxed) != ticket {
                            break 'scan;
                        }
                        let rows = document
                            .lock()
                            .map_err(|_| anyhow::anyhow!("Document worker failed"))?
                            .rows(
                                row..(row + 128).min(sheet.rows),
                                column..(column + 64).min(sheet.columns),
                            )?;
                        for (r, values) in rows.into_iter().enumerate() {
                            for (c, value) in values.into_iter().enumerate() {
                                if value.to_lowercase().contains(&query) {
                                    hits.push(SearchHit {
                                        page: None,
                                        cell: Some(Cell {
                                            row: row + r,
                                            column: column + c,
                                        }),
                                        preview: match_preview(&value, &query),
                                        rectangles: Vec::new(),
                                    });
                                }
                                if hits.len() >= 1000 {
                                    break 'scan;
                                }
                            }
                        }
                    }
                }
            }
            anyhow::Ok(hits)
        });
        cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.search.epoch.load(Ordering::Relaxed) != ticket { return; }
                this.search.busy = false;
                this.search.completed = result.is_ok();
                match result { Ok(hits) => { this.search.hits = hits; this.search.cursor = 0; if this.search.hits.is_empty() { this.status = "No matching text. Scanned PDFs require OCR, which is not included.".into(); } else { this.search_result(0, cx); } }, Err(error) => this.status = format!("Search failed: {error:#}") }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }
    pub fn search_result(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.search.hits.len();
        if count == 0 {
            return;
        }
        self.search.cursor =
            (self.search.cursor as isize + delta).rem_euclid(count as isize) as usize;
        let hit = self.search.hits[self.search.cursor].clone();
        if let Some(page) = hit.page {
            self.page = page;
            self.search.page_text = None;
            self.page_list.scroll_to(ListOffset {
                item_ix: page,
                offset_in_item: px(hit
                    .rectangles
                    .first()
                    .and_then(|rect| {
                        self.pages.get(page).map(|size| {
                            (rect.y * self.page_width as f32 / size.width - 48.).max(0.)
                        })
                    })
                    .unwrap_or(0.)),
            });
        }
        if let Some(cell) = hit.cell {
            self.column = cell.column;
            self.row = cell.row;
            self.grid_scroll
                .scroll_to_item(cell.row, ScrollStrategy::Center);
            self.select_cell(cell, false);
        }
        self.status = hit.preview.clone();
        cx.notify();
    }
    pub fn show_page_text(&mut self, cx: &mut Context<Self>) {
        if self.search.page_text.take().is_some() {
            cx.notify();
            return;
        }
        let Some(document) = self.document.clone() else {
            return;
        };
        let generation = self.generation;
        let page = self.page;
        self.status = "Extracting page text…".into();
        let worker = cx.background_executor().spawn(async move {
            document
                .lock()
                .map_err(|_| anyhow::anyhow!("Document worker failed"))?
                .text(page)
        });
        cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation || this.page != page { return; }
                match result { Ok(text) => { this.search.page_text = Some(text); this.status = "Select page text below, or toggle Page text to return to the rendered document.".into(); }, Err(error) => this.status = format!("Text extraction failed: {error:#}") } cx.notify();
            });
        }).detach();
        cx.notify();
    }
}
