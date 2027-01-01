use crate::core::services::folder::Contents;
use gpui::{Pixels, Task, UniformListScrollHandle, px};
use std::path::{Path, PathBuf};
mod navigation;
mod path_input;
mod view;

pub(super) use path_input::{FilesPathInput, bind_path_keys};
use view::{DIVIDER_WIDTH, ScrollTarget, constrained_files_width};

pub(super) const RAIL_WIDTH: Pixels = px(48.);
pub(super) struct FilesSidebar {
    visible: bool,
    openness: f32,
    visibility_task: Option<Task<()>>,
    preferred_width: Option<Pixels>,
    contents: Contents,
    pub(super) revision: u64,
    history: Vec<PathBuf>,
    history_index: usize,
    browse_task: Option<Task<()>>,
    path_needs_sync: bool,
    scroll: UniformListScrollHandle,
    scroll_target: Option<ScrollTarget>,
    scroll_task: Option<Task<()>>,
    highlight_revision: u64,
}

impl Default for FilesSidebar {
    fn default() -> Self {
        Self {
            visible: true,
            openness: 1.,
            visibility_task: None,
            preferred_width: None,
            contents: Contents::default(),
            revision: 0,
            history: Vec::new(),
            history_index: 0,
            browse_task: None,
            path_needs_sync: false,
            scroll: UniformListScrollHandle::new(),
            scroll_target: None,
            scroll_task: None,
            highlight_revision: 0,
        }
    }
}

impl FilesSidebar {
    fn width(&self, viewport: Pixels) -> Pixels {
        let preferred = self
            .preferred_width
            .unwrap_or_else(|| (viewport * 0.29).min(px(360.)));
        constrained_files_width(preferred, viewport)
    }

    fn occupied_width(&self, viewport: Pixels) -> Pixels {
        (self.width(viewport) + DIVIDER_WIDTH) * self.openness
    }

    pub(super) fn refresh_document_highlight(&mut self) {
        self.highlight_revision += 1;
    }

    pub(super) fn directory(&self) -> Option<&Path> {
        self.history.get(self.history_index).map(PathBuf::as_path)
    }

    fn update_location(&mut self, directory: PathBuf, contents: Contents, index: Option<usize>) {
        if self.directory() != Some(&directory) {
            if let Some(index) = index {
                self.history[index] = directory;
                self.history_index = index;
            } else {
                self.history.truncate(self.history_index + 1);
                self.history_index = self.history.len();
                self.history.push(directory);
            }
            self.scroll = UniformListScrollHandle::new();
            self.reset_centering();
        }
        self.contents = contents;
        self.revision += 1;
        self.path_needs_sync = true;
    }

    pub(super) fn document_opened(
        &mut self,
        path: &Path,
        listing: Option<Contents>,
        start_revision: u64,
    ) {
        self.highlight_revision += 1;
        if self.revision == start_revision
            && self.browse_task.is_none()
            && let Some(directory) = path.parent()
        {
            self.update_location(directory.to_path_buf(), listing.unwrap_or_default(), None);
        }
    }

    fn row_count(&self) -> usize {
        self.contents.directories.len()
            + self.contents.files.len()
            + usize::from(self.directory().and_then(Path::parent).is_some())
    }

    fn active_row(&self, current: Option<&Path>) -> Option<usize> {
        let current = current?;
        self.contents
            .files
            .iter()
            .position(|file| file == current)
            .map(|index| {
                let parent_row = usize::from(self.directory().and_then(Path::parent).is_some());
                parent_row + self.contents.directories.len() + index
            })
    }

    fn reset_centering(&mut self) {
        self.scroll_target = None;
        self.scroll_task = None;
    }
}
