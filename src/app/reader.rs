use super::*;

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
        (self.reader.id == id).then_some(&mut self.reader)
    }

    pub(super) fn reset_reader(&mut self, cx: &mut Context<Self>) {
        self.save_position();
        self.generation += 1;
        self.reader = Reader {
            id: self.generation,
            ..Reader::default()
        };
        self.loading = false;
        self.load_task = None;
        self.page_input_page = None;
        self.search.cancel();
        self.hovered_page_link = None;
        #[cfg(feature = "flag")]
        {
            self.linked_page_preview = None;
        }
        self.pending.clear();
        self.render_errors.clear();
        self.text_pending.clear();
        self.text_errors.clear();
        self.page_text.clear();
        for image in self.images.clear() {
            cx.drop_image(image.image, None);
        }
    }
}
