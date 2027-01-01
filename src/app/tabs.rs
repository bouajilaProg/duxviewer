use super::*;

#[derive(Default)]
pub(super) struct DocumentTabs {
    // Active document state lives in Viewer::reader.
    entries: Vec<Tab>,
}

struct Tab {
    path: PathBuf,
    reader: Option<Reader>,
}

pub(crate) struct Reader {
    pub(crate) document_private: bool,
    pub(crate) position_revision: Option<u64>,
    pub(crate) current: Option<PathBuf>,
    pub(crate) document: Option<Arc<Mutex<OpenedDocument>>>,
    pub(crate) pages: Vec<PageSize>,
    pub(crate) sheets: Vec<Sheet>,
    pub(crate) format: Option<Format>,
    pub(crate) text_preview: Option<SharedString>,
    pub(crate) text_scroll: ScrollHandle,
    pub(crate) page: usize,
    pub(crate) zoom: f32,
    pub(crate) page_list: ListState,
    pub(crate) document_scroll: DocumentScroll,
    pub(crate) fit: ZoomMode,
    pub(crate) active_sheet: usize,
    pub(crate) row: usize,
    pub(crate) spreadsheet_scroll: SpreadsheetScroll,
    pub(crate) grid_rows: Vec<crate::core::document::Row>,
    pub(crate) grid_start: usize,
    pub(crate) visible_columns: std::ops::Range<usize>,
    pub(crate) loaded_columns: std::ops::Range<usize>,
    pub(crate) grid_pending: bool,
    pub(crate) grid_error: Option<String>,
    pub(crate) grid_scroll: UniformListScrollHandle,
    pub(crate) selection: Option<(crate::core::document::Cell, crate::core::document::Cell)>,
    pub(crate) selected_text: String,
    pub(crate) document_selection: Option<crate::core::document::text::TextSelection>,
    pub(crate) selecting_text: bool,
    pub(crate) text_reader: Option<crate::pages::text::TextReader>,
    pub(crate) sheet_options_visible: bool,
    pub(crate) sheet_loading: bool,
    pub(crate) id: u64,
}

impl Default for Reader {
    fn default() -> Self {
        Self {
            document_private: false,
            position_revision: None,
            current: None,
            document: None,
            pages: Vec::new(),
            sheets: Vec::new(),
            format: None,
            text_preview: None,
            text_scroll: ScrollHandle::new(),
            page: 0,
            zoom: 1.0,
            page_list: ListState::new(0, ListAlignment::Top, px(300.)),
            document_scroll: DocumentScroll::default(),
            fit: ZoomMode::FitWidth,
            active_sheet: 0,
            row: 0,
            spreadsheet_scroll: SpreadsheetScroll::default(),
            grid_rows: Vec::new(),
            grid_start: 0,
            visible_columns: 0..0,
            loaded_columns: 0..0,
            grid_pending: false,
            grid_error: None,
            grid_scroll: UniformListScrollHandle::new(),
            selection: None,
            selected_text: String::new(),
            document_selection: None,
            selecting_text: false,
            text_reader: None,
            sheet_options_visible: false,
            sheet_loading: false,
            id: 0,
        }
    }
}

impl Viewer {
    pub(crate) fn reader_by_id(&mut self, id: u64) -> Option<&mut Reader> {
        if self.reader.id == id {
            return Some(&mut self.reader);
        }
        self.tabs
            .entries
            .iter_mut()
            .filter_map(|tab| tab.reader.as_mut())
            .find(|reader| reader.id == id)
    }

    pub(super) fn park_reader(&mut self) {
        self.save_position();
        let reader = std::mem::take(&mut self.reader);
        if let Some(path) = &reader.current
            && let Some(tab) = self.tabs.entries.iter_mut().find(|tab| &tab.path == path)
        {
            tab.reader = Some(reader);
        }
    }

    pub(super) fn reset_reader_tasks(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        self.loading = false;
        self.load_task = None;
        self.page_input_page = None;
        self.search.cancel();
        self.reader.grid_pending = false;
        self.reader.selecting_text = false;
        self.pending.clear();
        self.render_errors.clear();
        self.text_pending.clear();
        self.text_errors.clear();
        self.page_text.clear();
        for image in self.images.clear() {
            cx.drop_image(image.image, None);
        }
    }

    pub(super) fn activate_tab(&mut self, path: &std::path::Path, cx: &mut Context<Self>) -> bool {
        let Some(index) = self.tabs.entries.iter().position(|tab| tab.path == path) else {
            return false;
        };
        if let Some(reader) = self.tabs.entries[index].reader.take() {
            self.park_reader();
            self.reader = reader;
            self.reset_reader_tasks(cx);
            self.files_sidebar.refresh_document_highlight();
        } else if self.loading {
            self.load_task = None;
            self.loading = false;
        }
        cx.notify();
        true
    }

    pub(super) fn start_reader(
        &mut self,
        path: &std::path::Path,
        replace_tab: bool,
        cx: &mut Context<Self>,
    ) -> Option<PathBuf> {
        let current = self
            .reader
            .current
            .as_ref()
            .and_then(|path| self.tabs.entries.iter().position(|tab| &tab.path == path));
        let existing = self.tabs.entries.iter().position(|tab| tab.path == path);

        let mut replaced = None;
        let index = match (replace_tab, current, existing) {
            (_, _, Some(index)) => {
                replaced = Some(path.to_owned());
                if current == Some(index) {
                    self.reader = Reader::default();
                } else {
                    self.park_reader();
                }
                index
            }
            (true, Some(index), None) => {
                replaced = self.reader.current.clone();
                self.save_position();
                self.reader = Reader::default();
                index
            }
            _ => {
                self.park_reader();
                self.tabs.entries.len()
            }
        };
        let entry = Tab {
            path: path.to_owned(),
            reader: None,
        };
        if index == self.tabs.entries.len() {
            self.tabs.entries.push(entry);
        } else {
            self.tabs.entries[index] = entry;
        }
        self.reset_reader_tasks(cx);
        self.reader.id = self.generation;
        replaced
    }

    pub(super) fn close_current_tab(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.reader.current.clone() else {
            return;
        };
        self.close_tab(&path, cx);
    }

    fn close_tab(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        self.cancel_session_restore();
        let Some(index) = self.tabs.entries.iter().position(|tab| tab.path == path) else {
            return;
        };
        let active = self.reader.current.as_deref() == Some(path);
        if active {
            self.save_position();
        }
        self.tabs.entries.remove(index);
        if let Err(error) =
            self.history
                .record_tab(self.window.window_id().as_u64(), None, Some(path), None)
        {
            tracing::warn!(%error, "Session history could not be saved");
        }
        if active {
            self.reader = Reader::default();
            let next = index.min(self.tabs.entries.len().saturating_sub(1));
            if let Some(tab) = self.tabs.entries.get_mut(next)
                && let Some(reader) = tab.reader.take()
            {
                self.reader = reader;
            }
            self.reset_reader_tasks(cx);
            self.files_sidebar.refresh_document_highlight();
        }
        cx.notify();
    }

    pub(super) fn document_tabs(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.tabs.entries.is_empty() {
            return None;
        }
        let render_tab = |(index, tab): (usize, &Tab)| {
            let path = tab.path.clone();
            let close_path = path.clone();
            let active = self.reader.current.as_ref() == Some(&path);
            div()
                .flex()
                .flex_none()
                .items_center()
                .rounded_md()
                .when(active, |tab| tab.bg(cx.theme().secondary))
                .child(
                    Button::new(("document-tab", index))
                        .small()
                        .ghost()
                        .selected(active)
                        .child(div().max_w(px(160.)).truncate().child(file_name(&path)))
                        .tooltip(path.to_string_lossy().into_owned())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.cancel_session_restore();
                            this.activate_tab(&path, cx);
                            this.focus.focus(window);
                        })),
                )
                .child(
                    Button::new(("close-document-tab", index))
                        .small()
                        .ghost()
                        .compact()
                        .tooltip("Close tab")
                        .child(Icon::empty().path("icons/close.svg").size(px(14.)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.close_tab(&close_path, cx);
                            this.focus.focus(window);
                        })),
                )
        };
        Some(
            div()
                .id("document-tabs")
                .flex()
                .flex_none()
                .items_center()
                .min_w_0()
                .h(px(38.))
                .gap_1()
                .px_2()
                .overflow_x_scroll()
                .border_b_1()
                .border_color(cx.theme().border)
                .children(self.tabs.entries.iter().enumerate().map(render_tab))
                .into_any_element(),
        )
    }

    pub(super) fn disable_tab_history(&mut self, private: bool) {
        for reader in std::iter::once(&mut self.reader).chain(
            self.tabs
                .entries
                .iter_mut()
                .filter_map(|tab| tab.reader.as_mut()),
        ) {
            reader.position_revision = None;
            reader.document_private |= private;
        }
    }
}

pub(super) fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}
