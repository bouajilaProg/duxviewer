use super::{Viewer, shortcuts, toolbar_icon_button};
use crate::core::document::{Cell, Format, SearchRect};
use gpui::{prelude::*, *};
use gpui_component::ActiveTheme;
use gpui_component::{
    Icon, Sizable,
    button::{Button, ButtonVariants},
    input::{Input, InputState},
    tooltip::Tooltip,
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

#[derive(Clone, Copy)]
enum EmptySearchResult {
    NoMatches,
    NoSearchableText,
}

impl EmptySearchResult {
    fn message(self) -> (&'static str, &'static str) {
        match self {
            Self::NoMatches => ("No matches", "No matching text found."),
            Self::NoSearchableText => {
                ("No text layer", "No searchable text was found in this PDF.")
            }
        }
    }
}

pub struct SearchUi {
    pub query: Entity<InputState>,
    pub hits: Vec<SearchHit>,
    pub cursor: usize,
    pub busy: bool,
    pub epoch: Arc<AtomicU64>,
    empty: Option<EmptySearchResult>,
}
impl SearchUi {
    pub fn new(window: &mut Window, cx: &mut Context<Viewer>) -> Self {
        Self {
            query: cx.new(|cx| InputState::new(window, cx).placeholder("Find…")),
            hits: Vec::new(),
            cursor: 0,
            busy: false,
            epoch: Arc::new(AtomicU64::new(0)),
            empty: None,
        }
    }
    pub fn cancel(&mut self) {
        self.epoch.fetch_add(1, Ordering::Relaxed);
        self.busy = false;
        self.hits.clear();
        self.empty = None;
    }
}
impl Viewer {
    pub(super) fn has_searchable_document(&self) -> bool {
        !self.reader.pages.is_empty()
            || !self.reader.sheets.is_empty()
            || self.reader.text_reader.is_some()
    }

    pub(super) fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_searchable_document() {
            return;
        }
        self.search
            .query
            .update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub(super) fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.cancel();
        if !self.search.query.read(cx).value().is_empty() {
            self.search
                .query
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.focus.focus(window);
        cx.notify();
    }

    pub(super) fn search_controls(
        &self,
        toolbar_width: Pixels,
        cx: &mut Context<Self>,
    ) -> (Pixels, AnyElement) {
        let count = self.search.hits.len();
        let has_query = !self.search.query.read(cx).value().is_empty();
        let compact = toolbar_width < px(900.);
        let tight = toolbar_width < super::TIGHT_DOCUMENT_TOOLBAR_WIDTH;
        let match_tooltip = |id, action: &str| {
            shortcuts::label_for(&self.preferences.shortcuts, id)
                .map_or_else(|| action.to_owned(), |key| format!("{action} ({key})"))
        };
        let badge = if self.search.busy {
            Some(("Searching…".to_owned(), None))
        } else if count > 0 {
            Some((
                format!("{}/{}", self.search.cursor + 1, count),
                self.search
                    .hits
                    .get(self.search.cursor)
                    .map(|hit| hit.preview.clone()),
            ))
        } else if let Some(empty) = self.search.empty {
            let (label, message) = empty.message();
            Some((label.to_owned(), Some(message.to_owned())))
        } else {
            shortcuts::label_for(&self.preferences.shortcuts, "find")
                .map(|label| (label.clone(), Some(format!("Focus Find ({label})"))))
        };
        let theme = cx.theme();
        let suffix = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .when_some(badge, |suffix, (label, explanation)| {
                suffix.child(
                    div()
                        .id("find-status")
                        .flex_none()
                        .max_w(px(if tight {
                            56.
                        } else if compact {
                            72.
                        } else {
                            88.
                        }))
                        .truncate()
                        .px_1()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .when_some(explanation, |badge, explanation| {
                            badge.tooltip(move |window, cx| {
                                Tooltip::new(explanation.clone()).build(window, cx)
                            })
                        })
                        .child(label),
                )
            })
            .when(count > 0, |suffix| {
                suffix
                    .child(
                        toolbar_icon_button(
                            "previous-result",
                            "icons/arrow-left.svg",
                            match_tooltip("previous_result", "Previous match"),
                        )
                        .size(px(20.))
                        .on_click(cx.listener(|this, _, _, cx| this.search_result(-1, cx))),
                    )
                    .child(
                        toolbar_icon_button(
                            "next-result",
                            "icons/arrow-right.svg",
                            match_tooltip("next_result", "Next match"),
                        )
                        .size(px(20.))
                        .on_click(cx.listener(|this, _, _, cx| this.search_result(1, cx))),
                    )
            })
            .when(has_query, |suffix| {
                suffix.child(
                    Button::new("clear-find")
                        .ghost()
                        .small()
                        .size(px(18.))
                        .p_0()
                        .label("×")
                        .tooltip("Clear search (Esc)")
                        .on_click(cx.listener(|this, _, window, cx| this.clear_search(window, cx))),
                )
            });
        let width = px(match (compact, has_query) {
            (_, true) if tight => 156.,
            (true, true) => 174.,
            (true, false) => 136.,
            (false, true) => 212.,
            (false, false) => 176.,
        });
        let input = Input::new(&self.search.query)
            .small()
            .w(width)
            .h(px(28.))
            .prefix(
                Icon::empty()
                    .path("icons/search.svg")
                    .size(px(14.))
                    .text_color(theme.muted_foreground),
            )
            .suffix(suffix)
            .into_any_element();
        (width, input)
    }
    pub fn start_search(&mut self, cx: &mut Context<Self>) {
        let query = self.search.query.read(cx).value().to_lowercase();
        if query.trim().is_empty() {
            self.show_notice("Enter text to find.", cx);
            return;
        }
        let Some(document) = self.reader.document.clone() else {
            return;
        };
        self.search.cancel();
        self.search.busy = true;
        let epoch = self.search.epoch.clone();
        let ticket = epoch.load(Ordering::Relaxed);
        let pages = self.reader.pages.len();
        let is_pdf = self.reader.format == Some(Format::Pdf);
        let sheet = self.reader.sheets.get(self.reader.active_sheet).cloned();
        let worker = cx.background_executor().spawn(async move {
            let mut hits = Vec::new();
            if pages == 0 && sheet.is_none() {
                let count = document
                    .lock()
                    .map_err(|_| anyhow::anyhow!("Document worker failed"))?
                    .text_document()
                    .map_or(0, |text| text.page_count());
                'pages: for page in 0..count {
                    if epoch.load(Ordering::Relaxed) != ticket {
                        break;
                    }
                    let source = document
                        .lock()
                        .map_err(|_| anyhow::anyhow!("Document worker failed"))?
                        .text_document_mut()
                        .ok_or_else(|| anyhow::anyhow!("No text document"))?
                        .read_page(page)?;
                    for line in source.lines() {
                        if epoch.load(Ordering::Relaxed) != ticket || hits.len() == 1000 {
                            break 'pages;
                        }
                        if line.to_lowercase().contains(&query) {
                            hits.push(SearchHit {
                                page: Some(page),
                                cell: None,
                                preview: match_preview(line, &query),
                                rectangles: Vec::new(),
                            });
                        }
                    }
                }
                return Ok((hits, EmptySearchResult::NoMatches));
            }
            let mut has_page_text = false;
            for page in 0..pages {
                if epoch.load(Ordering::Relaxed) != ticket {
                    break;
                }
                let text = document
                    .lock()
                    .map_err(|_| anyhow::anyhow!("Document worker failed"))?
                    .text(page)?;
                has_page_text |= !text.trim().is_empty();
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
            let empty = if is_pdf && !has_page_text {
                EmptySearchResult::NoSearchableText
            } else {
                EmptySearchResult::NoMatches
            };
            anyhow::Ok((hits, empty))
        });
        cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.search.epoch.load(Ordering::Relaxed) != ticket {
                    return;
                }
                this.search.busy = false;
                match result {
                    Ok((hits, empty)) => {
                        this.search.hits = hits;
                        this.search.cursor = 0;
                        if this.search.hits.is_empty() {
                            this.search.empty = Some(empty);
                        } else {
                            this.search_result(0, cx);
                        }
                    }
                    Err(error) => this.show_notice(format!("Search failed: {error:#}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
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
            if self.reader.text_reader.is_some() {
                self.go_to_text_page(page, cx);
                cx.notify();
                return;
            }
            self.reader.page = page;
            self.reader.page_list.scroll_to(ListOffset {
                item_ix: page,
                offset_in_item: px(hit
                    .rectangles
                    .first()
                    .and_then(|rect| {
                        self.reader.pages.get(page).map(|size| {
                            (rect.y * self.reader.page_width as f32 / size.width - 48.).max(0.)
                        })
                    })
                    .unwrap_or(0.)),
            });
        }
        if let Some(cell) = hit.cell {
            self.reader.spreadsheet_scroll.jump_to_column(cell.column);
            self.reader.row = cell.row;
            self.reader
                .grid_scroll
                .scroll_to_item(cell.row, ScrollStrategy::Center);
            self.select_cell(cell, false);
        }
        cx.notify();
    }
}
