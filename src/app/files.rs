use super::{Viewer, shortcuts, toolbar_icon_button};
use crate::core::backends::text::TextFormat;
use crate::core::services::folder::{self, Contents};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Disableable, Icon, Selectable, Sizable,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    input::{Input, InputEvent, InputState, SelectAll},
    scroll::{Scrollbar, ScrollbarShow},
    tooltip::Tooltip,
};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const FOLDER_ICON: &str = "icons/folder.svg";
const ROW_HEIGHT: Pixels = px(30.);
pub(super) const RAIL_WIDTH: Pixels = px(48.);
const DIVIDER_WIDTH: Pixels = px(6.);
const MIN_FILES_WIDTH: Pixels = px(200.);
const MAX_FILES_WIDTH: Pixels = px(560.);
const MIN_READER_WIDTH: Pixels = px(360.);

struct ResizeFilesSidebar;

actions!(
    files_path,
    [CompletePath, CancelPath, NextSuggestion, PreviousSuggestion]
);

const MAX_PATH_SUGGESTIONS: usize = 6;

pub(super) fn bind_path_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", CompletePath, Some("FilesPath > Input")),
        KeyBinding::new("escape", CancelPath, Some("FilesPath > Input")),
        KeyBinding::new("down", NextSuggestion, Some("FilesPath > Input")),
        KeyBinding::new("up", PreviousSuggestion, Some("FilesPath > Input")),
    ]);
}

pub(super) struct FilesPathInput {
    input: Entity<InputState>,
    error: Option<String>,
    completion: Option<Task<()>>,
    suggestions: Vec<PathSuggestion>,
    selected_suggestion: Option<usize>,
    submitted: Option<SharedString>,
}

impl FilesPathInput {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Viewer>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Choose folder"));
        cx.subscribe_in(
            &input,
            window,
            |viewer, input, event, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    if let Some(index) = viewer.files_path.selected_suggestion {
                        viewer.choose_files_suggestion(index, window, cx);
                    } else {
                        viewer.submit_files_path(cx);
                    }
                }
                InputEvent::Change => {
                    viewer.files_path.error = None;
                    if viewer
                        .files_path
                        .submitted
                        .as_ref()
                        .is_some_and(|value| *value != input.read(cx).value())
                    {
                        viewer.files_path.submitted = None;
                        viewer.files_sidebar.browse_task = None;
                    }
                    viewer.clear_files_suggestions();
                    let value = input.read(cx).value();
                    if viewer.files_path.submitted.is_none()
                        && input.focus_handle(cx).is_focused(window)
                        && !value.is_empty()
                        && !viewer.files_sidebar.directory().is_some_and(|directory| {
                            value.as_ref() == directory.to_string_lossy().as_ref()
                        })
                    {
                        viewer.request_files_completion(false, window, cx);
                    }
                    cx.notify();
                }
                InputEvent::Blur => {
                    if viewer.files_path.submitted.is_none() {
                        viewer.restore_files_path(window, cx);
                    }
                    cx.notify();
                }
                InputEvent::Focus => cx.notify(),
            },
        )
        .detach();
        Self {
            input,
            error: None,
            completion: None,
            suggestions: Vec::new(),
            selected_suggestion: None,
            submitted: None,
        }
    }
}

fn resolve_path_input(
    value: &str,
    directory: Option<&Path>,
    home: Option<&Path>,
) -> anyhow::Result<PathBuf> {
    anyhow::ensure!(!value.is_empty(), "Enter a folder or file path");
    if value == "~"
        || value
            .strip_prefix('~')
            .is_some_and(|tail| tail.starts_with(std::path::is_separator))
    {
        let home = home.ok_or_else(|| anyhow::anyhow!("Home folder is unavailable"))?;
        return Ok(home.join(value[1..].trim_start_matches(std::path::is_separator)));
    }
    let path = Path::new(value);
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    Ok(match directory {
        Some(directory) => directory.join(path),
        None => std::env::current_dir()?.join(path),
    })
}

#[derive(Default)]
struct PathCompletion {
    completed_path: Option<String>,
    suggestions: Vec<PathSuggestion>,
}

struct PathSuggestion {
    name: String,
    value: String,
    directory: bool,
}

fn path_completion(
    value: &str,
    directory: Option<&Path>,
    home: Option<&Path>,
) -> Option<PathCompletion> {
    let separator = std::path::MAIN_SEPARATOR;
    if value == "~" {
        return home.map(|_| PathCompletion {
            completed_path: Some(format!("~{separator}")),
            suggestions: Vec::new(),
        });
    }
    let (parent, prefix) = value
        .rfind(std::path::is_separator)
        .map_or(("", value), |index| value.split_at(index + 1));
    if matches!(prefix, "." | "..") {
        return resolve_path_input(value, directory, home)
            .ok()
            .filter(|path| path.is_dir())
            .map(|_| PathCompletion {
                completed_path: Some(format!("{value}{separator}")),
                suggestions: Vec::new(),
            });
    }
    let folder = resolve_path_input(
        if parent.is_empty() { "." } else { parent },
        directory,
        home,
    )
    .ok()?;
    let mut matches: Vec<_> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !name.starts_with(prefix) {
                return None;
            }
            let path = entry.path();
            let kind = path.metadata().ok()?.file_type();
            let directory = kind.is_dir();
            if !(directory || kind.is_file() && folder::supported(&path)) {
                return None;
            }
            let suffix = if directory {
                std::path::MAIN_SEPARATOR_STR
            } else {
                ""
            };
            Some(PathSuggestion {
                value: format!("{parent}{name}{suffix}"),
                name,
                directory,
            })
        })
        .collect();
    matches.sort_by(|a, b| natord::compare(&a.name, &b.name).then_with(|| a.name.cmp(&b.name)));
    let first = matches.first()?;
    let mut common = first.name.as_str();
    for entry in &matches[1..] {
        let length = common
            .chars()
            .zip(entry.name.chars())
            .take_while(|(a, b)| a == b)
            .map(|(ch, _)| ch.len_utf8())
            .sum();
        common = &common[..length];
    }
    let completed_path = if matches.len() == 1 {
        Some(first.value.clone())
    } else if let Some(exact) = matches.iter().find(|entry| entry.name == prefix) {
        Some(exact.value.clone())
    } else if common.len() > prefix.len() {
        Some(format!("{parent}{common}"))
    } else {
        None
    };
    matches.truncate(MAX_PATH_SUGGESTIONS);
    Some(PathCompletion {
        completed_path,
        suggestions: matches,
    })
}

enum FilesDestination {
    Folder(PathBuf, Contents),
    Document(PathBuf),
}

fn constrained_files_width(width: Pixels, viewport: Pixels) -> Pixels {
    let limit = (viewport - RAIL_WIDTH - DIVIDER_WIDTH - MIN_READER_WIDTH)
        .clamp(MIN_FILES_WIDTH, MAX_FILES_WIDTH);
    width.clamp(MIN_FILES_WIDTH, limit)
}

const SCROLL_DURATION: Duration = Duration::from_millis(380);
const ANIMATION_TICK: Duration = Duration::from_millis(16);
const SIDEBAR_DURATION: Duration = Duration::from_millis(260);

#[derive(PartialEq)]
struct ScrollTarget {
    row: usize,
    offset: Pixels,
}

fn centered_offset(row: usize, rows: usize, viewport: Pixels) -> Pixels {
    let row_center = ROW_HEIGHT * row + ROW_HEIGHT / 2.;
    let scroll_range = (ROW_HEIGHT * rows - viewport).max(px(0.));
    (viewport / 2. - row_center).clamp(-scroll_range, px(0.))
}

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

impl Viewer {
    fn clear_files_suggestions(&mut self) {
        self.files_path.completion = None;
        self.files_path.suggestions.clear();
        self.files_path.selected_suggestion = None;
    }

    pub(super) fn sync_files_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.files_sidebar.path_needs_sync) {
            self.restore_files_path(window, cx);
        }
    }

    fn restore_files_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.files_path.error = None;
        self.clear_files_suggestions();
        let directory = self
            .files_sidebar
            .directory()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_default();
        if self.files_path.input.read(cx).value().as_ref() != directory {
            self.files_path
                .input
                .update(cx, |input, cx| input.set_value(directory, window, cx));
        }
    }

    pub(super) fn focus_files_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files_sidebar.visible {
            self.files_path.input.focus_handle(cx).focus(window);
            window.dispatch_action(Box::new(SelectAll), cx);
        } else {
            cx.propagate();
        }
    }

    fn cancel_files_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files_path.submitted.take().is_some() {
            self.files_sidebar.browse_task = None;
        }
        self.restore_files_path(window, cx);
        self.focus.focus(window);
        cx.notify();
    }

    fn submit_files_path(&mut self, cx: &mut Context<Self>) {
        self.clear_files_suggestions();
        let value = self.files_path.input.read(cx).value();
        let home = directories::BaseDirs::new();
        match resolve_path_input(
            &value,
            self.files_sidebar.directory(),
            home.as_ref().map(directories::BaseDirs::home_dir),
        ) {
            Ok(path) => self.browse_folder_with_input(path, None, Some(value), cx),
            Err(error) => {
                self.files_path.error = Some(error.to_string());
                cx.notify();
            }
        }
    }

    fn apply_files_suggestion(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(suggestion) = self.files_path.suggestions.get(index) else {
            return false;
        };
        let value = suggestion.value.clone();
        self.clear_files_suggestions();
        self.files_path
            .input
            .update(cx, |input, cx| input.set_value(value, window, cx));
        true
    }

    fn choose_files_suggestion(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.apply_files_suggestion(index, window, cx) {
            self.submit_files_path(cx);
        }
    }

    fn move_files_suggestion(&mut self, direction: isize, cx: &mut Context<Self>) {
        let count = self.files_path.suggestions.len();
        if count == 0 {
            cx.propagate();
            return;
        }
        self.files_path.selected_suggestion = Some(match self.files_path.selected_suggestion {
            Some(index) => (index as isize + direction).rem_euclid(count as isize) as usize,
            None if direction < 0 => count - 1,
            None => 0,
        });
        cx.notify();
    }

    fn complete_files_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.files_path.selected_suggestion {
            self.apply_files_suggestion(index, window, cx);
        } else {
            self.request_files_completion(true, window, cx);
        }
    }

    fn request_files_completion(&mut self, apply: bool, window: &Window, cx: &mut Context<Self>) {
        let value = self.files_path.input.read(cx).value();
        let directory = self.files_sidebar.directory().map(Path::to_path_buf);
        let executor = cx.background_executor().clone();
        self.files_path.completion = Some(cx.spawn_in(window, async move |this, cx| {
            if !apply {
                executor.timer(Duration::from_millis(120)).await;
            }
            let query = value.clone();
            let completion = executor
                .spawn(async move {
                    let home = directories::BaseDirs::new();
                    path_completion(
                        &query,
                        directory.as_deref(),
                        home.as_ref().map(directories::BaseDirs::home_dir),
                    )
                    .unwrap_or_default()
                })
                .await;
            let _ = cx.update(|window, cx| {
                let _ = this.update(cx, |this, cx| {
                    if this.files_path.input.focus_handle(cx).is_focused(window)
                        && this.files_path.input.read(cx).value() == value
                    {
                        if let Some(completed) = completion.completed_path.filter(|_| apply) {
                            this.files_path
                                .input
                                .update(cx, |input, cx| input.set_value(completed, window, cx));
                        } else {
                            this.files_path.suggestions = completion.suggestions;
                            this.files_path.selected_suggestion = None;
                            cx.notify();
                        }
                    }
                });
            });
        }));
    }

    fn center_active_file(&mut self, cx: &mut Context<Self>) {
        let sidebar = &mut self.files_sidebar;
        let Some(row) = sidebar.active_row(self.reader.current.as_deref()) else {
            sidebar.reset_centering();
            return;
        };
        let (viewport, handle) = {
            let scroll = sidebar.scroll.0.borrow();
            let Some(size) = scroll.last_item_size else {
                return;
            };
            (size.item.height, scroll.base_handle.clone())
        };
        if viewport <= px(0.) {
            return;
        }

        let to = centered_offset(row, sidebar.row_count(), viewport);
        let target = ScrollTarget { row, offset: to };
        if sidebar.scroll_target.as_ref() == Some(&target) {
            return;
        }
        sidebar.scroll_target = Some(target);
        sidebar.scroll_task = None;

        let from = handle.offset().y;
        if (from - to).abs() <= px(0.5) {
            handle.set_offset(point(px(0.), to));
            return;
        }

        sidebar.scroll_task = Some(cx.spawn(async move |this, cx| {
            let started = Instant::now();
            loop {
                cx.background_executor().timer(ANIMATION_TICK).await;
                let progress =
                    (started.elapsed().as_secs_f32() / SCROLL_DURATION.as_secs_f32()).min(1.);
                let offset = from + (to - from) * ease_in_out(progress);
                if this
                    .update(cx, |_, cx| {
                        handle.set_offset(point(px(0.), offset));
                        cx.notify();
                    })
                    .is_err()
                    || progress >= 1.
                {
                    break;
                }
            }
        }));
    }

    pub(super) fn neighbor(&mut self, direction: isize, cx: &mut Context<Self>) {
        if let Some(path) = self.file_neighbor(direction) {
            self.open_path(path.to_path_buf(), cx);
        }
    }

    pub(super) fn file_neighbor(&self, direction: isize) -> Option<&Path> {
        if self.loading || self.files_sidebar.browse_task.is_some() {
            return None;
        }
        self.files_sidebar
            .contents
            .neighbor(self.reader.current.as_deref(), direction)
    }

    pub(super) fn watch_folder(&mut self, cx: &mut Context<Self>) {
        self.folder_watch = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(2))
                    .await;
                let Ok(scan) = this.update(cx, |this, _| {
                    this.files_sidebar.directory().map(|path| {
                        (
                            path.to_path_buf(),
                            this.reader.current.clone(),
                            this.files_sidebar.revision,
                        )
                    })
                }) else {
                    break;
                };
                let Some((directory, current, revision)) = scan else {
                    continue;
                };
                let scanned_current = current.clone();
                let worker = cx
                    .background_executor()
                    .spawn(async move { folder::scan(&directory, scanned_current.as_deref()) });
                let Ok(contents) = worker.await else { continue };
                if this
                    .update(cx, |this, cx| {
                        if this.files_sidebar.revision == revision
                            && this.reader.current == current
                            && this.files_sidebar.contents != contents
                        {
                            this.files_sidebar.contents = contents;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    pub(super) fn browse_folder(
        &mut self,
        path: PathBuf,
        index: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        self.browse_folder_with_input(path, index, None, cx);
    }

    fn browse_folder_with_input(
        &mut self,
        path: PathBuf,
        index: Option<usize>,
        entered: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.files_path.error = None;
        let allow_document = entered.is_some();
        self.files_path.submitted = entered;
        self.files_sidebar.revision += 1;
        let current = self.reader.current.clone();
        let worker = cx.background_executor().spawn(async move {
            let path = path.canonicalize()?;
            if allow_document && path.is_file() {
                return Ok(FilesDestination::Document(path));
            }
            let contents = folder::scan(&path, current.as_deref())?;
            anyhow::Ok(FilesDestination::Folder(path, contents))
        });
        self.files_sidebar.browse_task = Some(cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                this.files_sidebar.browse_task = None;
                let entered = this.files_path.submitted.take().is_some();
                match result {
                    Ok(FilesDestination::Folder(directory, contents)) => {
                        this.files_sidebar
                            .update_location(directory, contents, index);
                    }
                    Ok(FilesDestination::Document(path)) => this.open_path(path, cx),
                    Err(error) if entered => {
                        this.files_path.error = Some(format!("Cannot open path: {error:#}"));
                    }
                    Err(error) => this.show_notice(format!("Cannot open folder: {error:#}"), cx),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn folder_history(&mut self, direction: isize, cx: &mut Context<Self>) {
        if let Some(index) = self
            .files_sidebar
            .history_index
            .checked_add_signed(direction)
            && let Some(directory) = self.files_sidebar.history.get(index).cloned()
        {
            self.browse_folder(directory, Some(index), cx);
        }
    }

    fn choose_folder(&mut self, cx: &mut Context<Self>) {
        let task = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose folder".into()),
        });
        cx.spawn(async move |this, cx| match task.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| this.browse_folder(path, None, cx));
                }
            }
            Ok(Err(error)) => {
                let _ = this.update(cx, |this, cx| {
                    this.show_notice(format!("Cannot open folder picker: {error}"), cx);
                });
            }
            _ => {}
        })
        .detach();
    }

    pub(super) fn toggle_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files_sidebar.visible
            && (self.files_path.input.focus_handle(cx).is_focused(window)
                || self.files_path.submitted.is_some())
        {
            self.cancel_files_path(window, cx);
        }
        let sidebar = &mut self.files_sidebar;
        sidebar.visible = !sidebar.visible;
        sidebar.reset_centering();
        let from = sidebar.openness;
        let to = if sidebar.visible { 1. } else { 0. };
        let duration = SIDEBAR_DURATION.mul_f32((to - from).abs());
        if duration.is_zero() {
            sidebar.visibility_task = None;
        } else {
            sidebar.visibility_task = Some(cx.spawn(async move |this, cx| {
                let started = Instant::now();
                loop {
                    cx.background_executor().timer(ANIMATION_TICK).await;
                    let progress =
                        (started.elapsed().as_secs_f32() / duration.as_secs_f32()).min(1.);
                    let openness = from + (to - from) * ease_in_out(progress);
                    if this
                        .update(cx, |this, cx| {
                            this.files_sidebar.openness = openness;
                            cx.notify();
                        })
                        .is_err()
                        || progress >= 1.
                    {
                        break;
                    }
                }
            }));
        }
        cx.notify();
    }

    pub(crate) fn reader_pane_width(&self, window: &Window) -> Pixels {
        let viewport = window.viewport_size().width;
        viewport - RAIL_WIDTH - self.files_sidebar.occupied_width(viewport)
    }

    pub(super) fn files_drawer(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let viewport = window.viewport_size().width;
        let sidebar = &self.files_sidebar;
        let width = sidebar.occupied_width(viewport);
        if width <= px(0.) {
            return None;
        }

        Some(
            div()
                .relative()
                .w(width)
                .h_full()
                .flex_none()
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .right_0()
                        .top_0()
                        .w(sidebar.width(viewport) + DIVIDER_WIDTH)
                        .h_full()
                        .flex()
                        .child(self.files_panel(window, cx))
                        .child(self.files_divider(cx)),
                ),
        )
    }

    pub(super) fn files_divider(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().sidebar_border;
        let accent = cx.theme().primary;
        div()
            .id("resize-files")
            .w(DIVIDER_WIDTH)
            .h_full()
            .flex_none()
            .cursor_col_resize()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(border)
            .hover(|style| style.bg(accent.opacity(0.35)).border_color(accent))
            .drag_over::<ResizeFilesSidebar>(move |style, _, _, _| {
                style.bg(accent.opacity(0.5)).border_color(accent)
            })
            .on_drag(ResizeFilesSidebar, |_, _, _, cx| cx.new(|_| Empty))
            .on_drag_move(cx.listener(
                |this, event: &DragMoveEvent<ResizeFilesSidebar>, window, cx| {
                    if this.files_sidebar.openness < 1. {
                        return;
                    }
                    let viewport = window.viewport_size().width;
                    let width = constrained_files_width(
                        event.event.position.x - RAIL_WIDTH - DIVIDER_WIDTH / 2.,
                        viewport,
                    );
                    if width != this.files_sidebar.width(viewport) {
                        this.files_sidebar.preferred_width = Some(width);
                        cx.notify();
                    }
                },
            ))
    }

    pub(super) fn files_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_none()
            .w(RAIL_WIDTH)
            .h_full()
            .pt_2()
            .flex()
            .flex_col()
            .items_center()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().sidebar_border)
            .child(
                toolbar_icon_button("toggle-files", FOLDER_ICON, "Toggle Files sidebar")
                    .size(px(36.))
                    .selected(self.files_sidebar.visible)
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_files(window, cx))),
            )
    }

    fn files_path_control(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let directory_label: SharedString = self
            .files_sidebar
            .directory()
            .map(|path| path.to_string_lossy().into_owned().into())
            .unwrap_or_else(|| "Choose folder".into());
        let path_focused = self.files_path.input.focus_handle(cx).is_focused(window);
        let path_border = if self.files_path.error.is_some() {
            cx.theme().danger.opacity(0.75)
        } else if path_focused {
            cx.theme().ring
        } else {
            cx.theme().sidebar_border
        };
        let path_tooltip = self
            .files_path
            .error
            .clone()
            .unwrap_or_else(|| directory_label.to_string());

        div()
            .id("files-path-control")
            .key_context("FilesPath")
            .relative()
            .on_action(cx.listener(|this, _: &CompletePath, window, cx| {
                this.complete_files_path(window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &CancelPath, window, cx| this.cancel_files_path(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &NextSuggestion, _, cx| this.move_files_suggestion(1, cx)),
            )
            .on_action(
                cx.listener(|this, _: &PreviousSuggestion, _, cx| {
                    this.move_files_suggestion(-1, cx)
                }),
            )
            .h_6()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap_1()
            .pr_1()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(path_border)
            .bg(cx.theme().background)
            .tooltip(move |window, cx| Tooltip::new(path_tooltip.clone()).build(window, cx))
            .child(
                Button::new("choose-folder")
                    .ghost()
                    .small()
                    .size(px(22.))
                    .p_0()
                    .child(Icon::empty().path(FOLDER_ICON).size(px(16.)))
                    .tooltip("Choose folder")
                    .on_click(cx.listener(|this, _, _, cx| this.choose_folder(cx))),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .text_sm()
                    .child(
                        Input::new(&self.files_path.input)
                            .small()
                            .appearance(false)
                            .px_0(),
                    )
                    .when(!path_focused, |field| {
                        field.child(
                            div()
                                .id("displayed-folder-path")
                                .absolute()
                                .inset_0()
                                .bg(cx.theme().background)
                                .cursor_text()
                                .flex()
                                .items_center()
                                .justify_end()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, window, cx| {
                                        this.files_path.input.focus_handle(cx).focus(window);
                                        cx.stop_propagation();
                                    }),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .min_w_full()
                                        .whitespace_nowrap()
                                        .child(directory_label),
                                ),
                        )
                    }),
            )
            .when(
                path_focused && !self.files_path.suggestions.is_empty(),
                |field| field.child(deferred(self.files_path_suggestions(cx))),
            )
    }

    fn files_path_suggestions(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let highlight = cx.theme().sidebar_foreground.opacity(0.09);
        let background = cx.theme().popover;
        div()
            .id("files-path-suggestions")
            .absolute()
            .top_full()
            .right_0()
            .w_full()
            .min_w(px(156.))
            .mt_1()
            .p_1()
            .bg(background)
            .border_1()
            .border_color(cx.theme().sidebar_border)
            .rounded(cx.theme().radius)
            .shadow_md()
            .occlude()
            .children(
                self.files_path
                    .suggestions
                    .iter()
                    .enumerate()
                    .map(|(index, suggestion)| {
                        div()
                            .id(("path-suggestion", index))
                            .flex()
                            .items_center()
                            .gap_2()
                            .h_6()
                            .px_2()
                            .rounded(cx.theme().radius)
                            .text_sm()
                            .cursor_pointer()
                            .when(self.files_path.selected_suggestion == Some(index), |row| {
                                row.bg(background.blend(highlight))
                            })
                            .hover(|row| row.bg(background.blend(highlight)))
                            .child(
                                Icon::empty()
                                    .path(if suggestion.directory {
                                        FOLDER_ICON
                                    } else {
                                        "icons/file.svg"
                                    })
                                    .size(px(14.))
                                    .flex_none(),
                            )
                            .child(div().min_w_0().truncate().child(suggestion.name.clone()))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.choose_files_suggestion(index, window, cx);
                                }),
                            )
                    }),
            )
    }

    pub(super) fn files_panel(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sidebar = &self.files_sidebar;
        let parent = sidebar
            .directory()
            .and_then(Path::parent)
            .map(Path::to_path_buf);
        let rows = sidebar.row_count();
        if rows > 0 {
            let viewer = cx.weak_entity();
            window.on_next_frame(move |_, cx| {
                let _ = viewer.update(cx, |this, cx| {
                    if this.files_sidebar.visible {
                        this.center_active_file(cx);
                    }
                });
            });
        }
        let empty = sidebar.contents.directories.is_empty() && sidebar.contents.files.is_empty();
        let browsing = sidebar.browse_task.is_some();
        let border = cx.theme().sidebar_border;
        let open_tooltip = shortcuts::label_for(&self.preferences.shortcuts, "open")
            .map(|key| format!("Open file ({})", key.replace(" + ", "+")))
            .unwrap_or_else(|| "Open file".into());
        let neutral_button = ButtonCustomVariant::new(cx)
            .color(cx.theme().muted)
            .hover(
                cx.theme()
                    .muted
                    .blend(cx.theme().sidebar_foreground.opacity(0.07)),
            )
            .active(
                cx.theme()
                    .muted
                    .blend(cx.theme().sidebar_foreground.opacity(0.13)),
            );
        let secondary = cx
            .theme()
            .muted_foreground
            .blend(cx.theme().foreground.opacity(0.36));
        let width = sidebar.width(window.viewport_size().width);

        div()
            .w(width)
            .h_full()
            .flex_none()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(cx.theme().sidebar)
            .text_color(cx.theme().sidebar_foreground)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .pt_2()
                    .pb_1()
                    .child(
                        div()
                            .text_size(px(19.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Files"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("open-file-from-sidebar")
                                    .custom(neutral_button)
                                    .small()
                                    .compact()
                                    .child(
                                        Icon::empty().path("icons/folder-open.svg").size(px(14.)),
                                    )
                                    .child("Open")
                                    .tooltip(open_tooltip)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_dialog(window, cx)
                                    })),
                            )
                            .child(
                                toolbar_icon_button(
                                    "close-files",
                                    "icons/close.svg",
                                    "Close Files sidebar",
                                )
                                .on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.toggle_files(window, cx)
                                    }),
                                ),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_3()
                    .pb_2()
                    .child(
                        toolbar_icon_button(
                            "folder-back",
                            "icons/folder-back.svg",
                            "Previous folder",
                        )
                        .size(px(30.))
                        .disabled(sidebar.history_index == 0 || browsing)
                        .on_click(cx.listener(|this, _, _, cx| this.folder_history(-1, cx))),
                    )
                    .child(
                        toolbar_icon_button(
                            "folder-forward",
                            "icons/folder-forward.svg",
                            "Next folder",
                        )
                        .size(px(30.))
                        .disabled(sidebar.history_index + 1 >= sidebar.history.len() || browsing)
                        .on_click(cx.listener(|this, _, _, cx| this.folder_history(1, cx))),
                    )
                    .child(
                        toolbar_icon_button("folder-up", "icons/arrow-up.svg", "Parent folder")
                            .size(px(30.))
                            .disabled(parent.is_none() || browsing)
                            .on_click(cx.listener({
                                let parent = parent.clone();
                                move |this, _, _, cx| {
                                    if let Some(path) = &parent {
                                        this.browse_folder(path.clone(), None, cx);
                                    }
                                }
                            })),
                    )
                    .child(self.files_path_control(window, cx)),
            )
            .child(
                div()
                    .mx_2()
                    .px_2()
                    .py_1()
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(border)
                    .text_color(secondary)
                    .text_size(px(12.))
                    .child("Name ↑")
                    .child(div().w(px(52.)).text_center().child("Type")),
            )
            .when(rows > 0, |panel| {
                panel.child(
                    div()
                        .relative()
                        .min_h_0()
                        .flex_1()
                        .child(
                            uniform_list(
                                "folder-entries",
                                rows,
                                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                    let sidebar = &this.files_sidebar;
                                    let offset = usize::from(parent.is_some());
                                    range
                                        .map(|row| {
                                            let (path, is_directory, is_parent) = match row
                                                .checked_sub(offset)
                                            {
                                                None => (parent.as_deref().unwrap(), true, true),
                                                Some(index)
                                                    if index
                                                        < sidebar.contents.directories.len() =>
                                                {
                                                    (
                                                        sidebar.contents.directories[index]
                                                            .as_path(),
                                                        true,
                                                        false,
                                                    )
                                                }
                                                Some(index) => (
                                                    sidebar.contents.files[index
                                                        - sidebar.contents.directories.len()]
                                                    .as_path(),
                                                    false,
                                                    false,
                                                ),
                                            };
                                            this.file_row(row, path, is_directory, is_parent, cx)
                                        })
                                        .collect()
                                }),
                            )
                            .track_scroll(sidebar.scroll.clone())
                            .size_full(),
                        )
                        .child(
                            div().absolute().inset_0().child(
                                Scrollbar::vertical(&sidebar.scroll)
                                    .scrollbar_show(ScrollbarShow::Always),
                            ),
                        ),
                )
            })
            .when(empty, |panel| {
                panel.child(div().p_4().text_color(secondary).text_size(px(13.)).child(
                    if browsing {
                        "Reading folder…"
                    } else if sidebar.directory().is_some() {
                        "No viewable files in this folder."
                    } else {
                        "Open a file or choose a folder to browse."
                    },
                ))
            })
    }

    fn file_row(
        &self,
        row: usize,
        path: &Path,
        directory: bool,
        parent: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let name: SharedString = if parent {
            "..".into()
        } else {
            path.file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned()
                .into()
        };
        let kind = if parent {
            String::new()
        } else if directory {
            "Folder".to_owned()
        } else if TextFormat::from_path(path) == Some(TextFormat::Markdown) {
            "MD".to_owned()
        } else {
            path.extension()
                .and_then(|ext| ext.to_str())
                .filter(|ext| ext.len() <= 8)
                .map(str::to_ascii_uppercase)
                .unwrap_or_else(|| "File".to_owned())
        };
        let selected = !directory && self.reader.current.as_deref() == Some(path);
        let tone = match kind.as_str() {
            "Folder" => cx.theme().yellow,
            "PDF" => cx.theme().red,
            "DOC" | "DOCX" => cx.theme().blue,
            "XLS" | "XLSX" | "CSV" => cx.theme().green,
            _ => cx.theme().muted_foreground,
        };
        let accent = cx.theme().primary;
        let foreground = cx.theme().foreground;
        let secondary = cx.theme().muted_foreground.blend(foreground.opacity(0.36));
        let path = path.to_path_buf();
        let tooltip: SharedString = path.to_string_lossy().into_owned().into();
        div().h(ROW_HEIGHT).px_2().child(
            div()
                .id(("folder-row", row))
                .h_full()
                .flex()
                .items_center()
                .gap_2()
                .relative()
                .overflow_hidden()
                .rounded_sm()
                .pl(px(10.))
                .pr_2()
                .cursor_pointer()
                .when(!selected, |row| {
                    row.hover(|style| style.bg(cx.theme().sidebar_accent))
                })
                .when(selected, |style| {
                    style
                        .child(div().absolute().inset_0().rounded_md().with_animation(
                            (
                                "active-file-highlight",
                                self.files_sidebar.highlight_revision,
                            ),
                            Animation::new(SCROLL_DURATION).with_easing(ease_in_out),
                            move |highlight, progress| {
                                highlight.bg(foreground.opacity(0.04 + progress * 0.08))
                            },
                        ))
                        .child(
                            div()
                                .absolute()
                                .top(px(7.))
                                .bottom(px(7.))
                                .left(px(3.))
                                .w(px(2.))
                                .rounded_full()
                                .bg(accent),
                        )
                })
                .child(
                    Icon::empty()
                        .path(if directory {
                            FOLDER_ICON
                        } else {
                            "icons/file.svg"
                        })
                        .size(px(16.))
                        .text_color(tone)
                        .flex_none(),
                )
                .child(div().flex_1().min_w_0().truncate().child(name))
                .child(
                    div()
                        .flex_none()
                        .w(px(52.))
                        .flex()
                        .justify_center()
                        .text_color(secondary)
                        .text_size(px(11.))
                        .child(
                            div()
                                .px_1p5()
                                .rounded_md()
                                .when(!directory, |badge| {
                                    badge.bg(cx.theme().muted).text_color(tone)
                                })
                                .child(kind),
                        ),
                )
                .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus.focus(window);
                    if directory {
                        this.browse_folder(path.clone(), None, cx);
                    } else if this.reader.current.as_ref() != Some(&path) || this.loading {
                        this.open_path(path.clone(), cx);
                    } else {
                        this.files_sidebar.reset_centering();
                        this.files_sidebar.highlight_revision += 1;
                        cx.notify();
                    }
                })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Contents, FilesSidebar, ROW_HEIGHT, centered_offset, constrained_files_width,
        path_completion, resolve_path_input,
    };
    use gpui::px;
    use std::path::PathBuf;

    #[test]
    fn address_bar_resolves_paths_relative_to_the_viewed_directory() {
        let root = tempfile::tempdir().unwrap();
        let viewed = root.path().join("Viewed");
        let home = root.path().join("Home");
        let absolute = root.path().join("Other folder");
        let resolve = |input| resolve_path_input(input, Some(&viewed), Some(&home));

        assert_eq!(
            resolve("../Other folder").unwrap(),
            viewed.join("../Other folder")
        );
        assert_eq!(resolve(absolute.to_str().unwrap()).unwrap(), absolute);
        assert_eq!(resolve("~/Notes").unwrap(), home.join("Notes"));
        assert_eq!(resolve("~").unwrap(), home);
        assert!(resolve("").is_err());
    }

    #[test]
    fn address_bar_completes_folders_and_viewable_files() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("Work Folder/Éléments")).unwrap();
        std::fs::create_dir(root.path().join("Work Files")).unwrap();
        std::fs::write(root.path().join("Work.txt"), "").unwrap();
        std::fs::write(root.path().join("Work.bin"), "").unwrap();
        let complete = |input| {
            path_completion(input, Some(root.path()), Some(root.path()))
                .and_then(|result| result.completed_path)
        };
        let separator = std::path::MAIN_SEPARATOR;

        assert_eq!(complete("Work "), Some("Work F".into()));
        assert_eq!(complete("Work Fo"), Some(format!("Work Folder{separator}")));
        assert_eq!(
            complete("~/Work Folder/É"),
            Some(format!("~/Work Folder/Éléments{separator}"))
        );
        assert_eq!(complete("Work.t"), Some("Work.txt".into()));
        assert_eq!(complete("Work.bin"), None);

        let live = path_completion("Work", Some(root.path()), Some(root.path())).unwrap();
        let mut suggestions: Vec<_> = live
            .suggestions
            .iter()
            .map(|item| (item.name.as_str(), item.directory))
            .collect();
        suggestions.sort_unstable();
        assert_eq!(
            suggestions,
            [
                ("Work Files", true),
                ("Work Folder", true),
                ("Work.txt", false)
            ]
        );
    }

    #[test]
    fn sidebar_takes_up_only_its_visible_width_during_transition() {
        let viewport = px(1200.);
        let mut sidebar = FilesSidebar {
            preferred_width: Some(px(300.)),
            openness: 0.,
            ..FilesSidebar::default()
        };
        assert_eq!(sidebar.occupied_width(viewport), px(0.));
        sidebar.openness = 0.5;
        assert_eq!(sidebar.occupied_width(viewport), px(153.));
        sidebar.openness = 1.;
        assert_eq!(sidebar.occupied_width(viewport), px(306.));
    }

    #[test]
    fn sidebar_width_preserves_reader_space() {
        assert_eq!(constrained_files_width(px(100.), px(680.)), px(200.));
        assert_eq!(constrained_files_width(px(500.), px(680.)), px(266.));
        assert_eq!(constrained_files_width(px(300.), px(1200.)), px(300.));
        assert_eq!(constrained_files_width(px(700.), px(1200.)), px(560.));
    }

    #[test]
    fn center_scroll_stops_at_content_edges() {
        let viewport = px(350.);
        assert_eq!(centered_offset(0, 40, viewport), px(0.));
        assert_eq!(
            centered_offset(10, 40, viewport) + ROW_HEIGHT * 10 + ROW_HEIGHT / 2.,
            viewport / 2.
        );
        assert_eq!(
            centered_offset(39, 40, viewport),
            viewport - ROW_HEIGHT * 40
        );
        assert_eq!(centered_offset(2, 4, viewport), px(0.));
    }

    #[test]
    fn browsing_from_an_earlier_folder_discards_forward_history() {
        let mut sidebar = FilesSidebar::default();
        let first = PathBuf::from("first");
        let second = PathBuf::from("second");
        let third = PathBuf::from("third");

        sidebar.update_location(first.clone(), Contents::default(), None);
        sidebar.update_location(second, Contents::default(), None);
        sidebar.update_location(first.clone(), Contents::default(), Some(0));
        assert_eq!(sidebar.directory(), Some(first.as_path()));

        sidebar.update_location(third.clone(), Contents::default(), None);
        assert_eq!(sidebar.directory(), Some(third.as_path()));
        assert_eq!(sidebar.history, [first, third]);
    }

    #[test]
    fn opened_document_updates_the_folder_and_highlight() {
        let mut sidebar = FilesSidebar::default();
        sidebar.update_location(PathBuf::from("first"), Contents::default(), None);
        let file = PathBuf::from("second/report.pdf");
        let listing = Contents {
            files: vec![file.clone()],
            ..Contents::default()
        };

        sidebar.document_opened(&file, Some(listing), sidebar.revision);

        assert_eq!(sidebar.directory(), file.parent());
        assert_eq!(
            sidebar.history,
            [PathBuf::from("first"), PathBuf::from("second")]
        );
        assert!(sidebar.active_row(Some(&file)).is_some());
    }
}
