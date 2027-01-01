use super::{Viewer, settings::ZoomMode, startup::open_viewer_window};
use crate::core::{
    document::{
        Format,
        opened::{OpenMode, OpenedDocument},
    },
    services::{
        folder,
        history::{Bookmark, History, ReadingPosition},
    },
};
use gpui::{prelude::*, *};
use gpui_component::ActiveTheme;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

fn can_restore_position(document: &mut OpenedDocument, position: &ReadingPosition) -> bool {
    if document.format() != Format::Excel || position.sheet == document.active_sheet() {
        return true;
    }
    if let Err(error) = document.switch_sheet(position.sheet) {
        tracing::warn!(%error, "Cannot restore the saved worksheet");
        return false;
    }
    true
}

impl Viewer {
    pub fn open_dialog(&mut self, window: &Window, cx: &mut Context<Self>) {
        // GPUI's picker cannot specify a starting directory. Keep its default
        // behavior until there is a folder to pass to the native dialog.
        if let Some(directory) = self.files_sidebar.directory() {
            let picker = rfd::AsyncFileDialog::new()
                .set_parent(window)
                .set_title("Open File")
                .set_directory(directory)
                .pick_file();
            cx.spawn(async move |this, cx| {
                if let Some(file) = picker.await {
                    let _ = this.update(cx, |this, cx| this.open_path(file.path().into(), cx));
                }
            })
            .detach();
            return;
        }
        let task = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn(async move |this, cx| match task.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| this.open_path(path, cx));
                }
            }
            Ok(Err(error)) => {
                let _ = this.update(cx, |this, cx| {
                    this.show_notice(format!("Cannot open file picker: {error}"), cx);
                });
            }
            _ => {}
        })
        .detach();
    }
    pub fn open_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.cancel_session_restore();
        self.load_path_as(path, None, OpenMode::Auto, cx);
    }

    pub(super) fn open_new_window(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = open_viewer_window(self.paths.clone(), None, false, cx) {
            self.show_notice(format!("Cannot open a new window: {error:#}"), cx);
        }
    }

    pub(crate) fn reload_with_delimiter(
        &mut self,
        path: PathBuf,
        delimiter: u8,
        cx: &mut Context<Self>,
    ) {
        self.cancel_session_restore();
        self.load_path_as(path, Some(delimiter), OpenMode::Auto, cx);
    }

    pub(super) fn cancel_session_restore(&mut self) {
        if std::mem::take(&mut self.restoring_session) {
            self.load_task = None;
            self.loading = false;
        }
    }

    pub(super) fn load_path_as(
        &mut self,
        path: PathBuf,
        delimiter: Option<u8>,
        mode: OpenMode,
        cx: &mut Context<Self>,
    ) {
        self.load_document(path, delimiter, mode, None, cx);
    }

    pub(super) fn load_document(
        &mut self,
        path: PathBuf,
        delimiter: Option<u8>,
        mode: OpenMode,
        bookmark: Option<Bookmark>,
        cx: &mut Context<Self>,
    ) {
        self.save_position();
        let private = self.preferences.history.private_reading
            || (delimiter.is_some() && self.reader.document_private);
        let reading = self.preferences.reading.clone();
        let remember_position = reading.remember_position;
        let bookmark = bookmark.filter(|_| !private);
        let bookmark_scroll = bookmark.as_ref().map(|bookmark| bookmark.scroll);
        let state = self.paths.state.clone();
        let generation = self.generation;
        let folder_revision = self.files_sidebar.revision;
        self.loading = true;
        let highlight_theme = cx.theme().highlight_theme.clone();
        let filename = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned();
        let worker = cx.background_executor().spawn(async move {
            let started = std::time::Instant::now();
            let path = path.canonicalize()?;
            let mut document = OpenedDocument::open_as(&path, delimiter, mode)?;
            if let Some(bookmark) = &bookmark {
                anyhow::ensure!(
                    bookmark.position.page < document.pages().len(),
                    "The bookmarked page no longer exists"
                );
            }
            let history = (!private).then(|| History::load(&state));
            let saved = bookmark
                .map(|bookmark| bookmark.position)
                .or_else(|| history.as_ref().filter(|_| remember_position).and_then(|history| history.position(&path).cloned()))
                .filter(|saved| can_restore_position(&mut document, saved));
            let revision = history.as_ref().map(History::position_revision);
            let files = path.parent().and_then(|directory| {
                match folder::scan(directory, Some(&path)) {
                    Ok(contents) => Some(contents),
                    Err(error) => {
                        if !private {
                            tracing::warn!(%error, "Folder navigation unavailable");
                        }
                        None
                    }
                }
            });
            let text_reader = document
                .text_document_mut()
                .map(|text| crate::pages::text::TextReader::open(
                    text, saved.as_ref().map_or(0, |position| position.page), &highlight_theme,
                ))
                .transpose()?;
            tracing::info!(elapsed_ms = started.elapsed().as_millis() as u64, format = ?document.format(), "Document opened");
            anyhow::Ok((document, path, files, saved, revision, text_reader))
        });
        self.load_task = Some(cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.loading = false;
                match result {
                    Ok((document, path, files, saved, revision, text_reader)) => {
                        let had_document = this.reader.current.is_some();
                        this.reset_reader(cx);
                        if let Some(scroll) = bookmark_scroll {
                            this.reader.document_scroll.restore_bookmark(scroll);
                        }
                        this.reader.text_preview = document.plain_text().map(|text| {
                            if text.contents.is_empty() {
                                return "This file is empty.".into();
                            }
                            let fence = "~".repeat(
                                1 + text
                                    .contents
                                    .split(|ch| ch != '~')
                                    .map(str::len)
                                    .max()
                                    .unwrap_or(0)
                                    .max(2),
                            );
                            let header = match (document.format(), text.truncated) {
                                (Format::Binary, true) => "Binary preview · first 4 KiB\n\n",
                                (Format::Binary, false) => "Binary preview\n\n",
                                (_, true) => "Plain-text preview · first 256 KiB\n\n",
                                _ => "",
                            };
                            format!("{header}{fence}\n{}\n{fence}", text.contents).into()
                        });
                        this.files_sidebar.document_opened(&path, files, folder_revision);
                        this.reader.pages = document.pages().to_vec();
                        this.reader.sheets = document.sheets().to_vec();
                        this.reader.format = Some(document.format());
                        this.reader.text_reader = text_reader;
                        this.reader.active_sheet = document.active_sheet();
                        let is_markdown = this.reader.text_reader.as_ref().is_some_and(|reader| reader.is_markdown());
                        (this.reader.fit, this.reader.zoom) = match (is_markdown, bookmark_scroll, saved.as_ref()) {
                            (true, _, _) => (ZoomMode::Custom, 1.0),
                            (_, Some(_), Some(saved)) => (ZoomMode::from_history(saved.fit), saved.zoom.clamp(0.25, 3.)),
                            _ => reading.opening_zoom(saved.as_ref()),
                        };
                        if let Some(saved) = saved {
                            this.reader.page = saved.page.min(this.reader.pages.len().saturating_sub(1));
                            if let Some(sheet) = this.reader.sheets.get(this.reader.active_sheet) {
                                this.reader.row = saved.row.min(sheet.rows.saturating_sub(1));
                                this.reader.spreadsheet_scroll
                                    .jump_to_column(saved.column.min(sheet.columns.saturating_sub(1)));
                                this.reader.grid_scroll
                                    .scroll_to_item(this.reader.row, ScrollStrategy::Top);
                            }
                        }
                        this.reader.page_list.reset(0);
                        this.reader.document_private = private;
                        this.reader.position_revision = revision;
                        let preferences = &this.preferences.history;
                        let limit = preferences.recent_enabled.then_some(preferences.recent_limit);
                        let opened = (!private).then_some(path.as_path());
                        if (opened.is_some() || had_document)
                            && let Err(error) = this.history.record_document(
                                this.window.window_id().as_u64(),
                                opened,
                                limit,
                            )
                        {
                            tracing::warn!(%error, "History could not be saved");
                        }
                        this.reader.current = Some(path);
                        this.reader.document = Some(Arc::new(Mutex::new(document)));
                    }
                    Err(error) if !this.restoring_session => {
                        this.show_document_error(format!("Cannot open {filename}: {error}."), cx);
                        if !private {
                            tracing::warn!(error = %format_args!("{error:#}"), "Cannot open document");
                        }
                    }
                    Err(_) => {}
                }
                this.restoring_session = false;
                cx.notify();
            });
        }));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{OpenedDocument, ReadingPosition, can_restore_position};
    use std::path::Path;

    #[test]
    fn excel_position_is_restored_only_if_the_saved_sheet_loads() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.xlsx");
        let mut document = OpenedDocument::open(&fixture, None).unwrap();
        let mut position = ReadingPosition {
            sheet: document.sheets().len(),
            row: 1,
            ..ReadingPosition::default()
        };

        assert!(!can_restore_position(&mut document, &position));
        assert_eq!(document.active_sheet(), 0);
        assert_eq!(document.rows(1..2, 1..2).unwrap(), [["42"]]);

        position.sheet = 1;
        assert!(can_restore_position(&mut document, &position));
        assert_eq!(document.active_sheet(), 1);
    }
}
