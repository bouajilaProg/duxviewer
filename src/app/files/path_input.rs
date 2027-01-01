use super::view::FOLDER_ICON;
use crate::app::Viewer;
use crate::core::services::folder;
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Icon, Sizable,
    button::{Button, ButtonVariants},
    input::{Input, InputEvent, InputState, SelectAll},
    tooltip::Tooltip,
};
use std::path::{Path, PathBuf};
use std::time::Duration;

actions!(
    files_path,
    [CompletePath, CancelPath, NextSuggestion, PreviousSuggestion]
);

const MAX_PATH_SUGGESTIONS: usize = 6;

pub(in crate::app) fn bind_path_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", CompletePath, Some("FilesPath > Input")),
        KeyBinding::new("escape", CancelPath, Some("FilesPath > Input")),
        KeyBinding::new("down", NextSuggestion, Some("FilesPath > Input")),
        KeyBinding::new("up", PreviousSuggestion, Some("FilesPath > Input")),
    ]);
}

pub(in crate::app) struct FilesPathInput {
    pub(super) input: Entity<InputState>,
    pub(super) error: Option<String>,
    completion: Option<Task<()>>,
    suggestions: Vec<PathSuggestion>,
    selected_suggestion: Option<usize>,
    pub(super) submitted: Option<SharedString>,
}

impl FilesPathInput {
    pub(in crate::app) fn new(window: &mut Window, cx: &mut Context<Viewer>) -> Self {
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

impl Viewer {
    fn clear_files_suggestions(&mut self) {
        self.files_path.completion = None;
        self.files_path.suggestions.clear();
        self.files_path.selected_suggestion = None;
    }

    pub(in crate::app) fn sync_files_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(in crate::app) fn focus_files_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files_sidebar.visible {
            self.files_path.input.focus_handle(cx).focus(window);
            window.dispatch_action(Box::new(SelectAll), cx);
        } else {
            cx.propagate();
        }
    }

    pub(super) fn cancel_files_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn files_path_control(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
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
}

#[cfg(test)]
mod tests {
    use super::{path_completion, resolve_path_input};
    #[test]
    fn completes_home_only_when_home_is_available() {
        let home = tempfile::tempdir().unwrap();
        let completion = path_completion("~", None, Some(home.path())).unwrap();
        assert_eq!(
            completion.completed_path,
            Some(format!("~{}", std::path::MAIN_SEPARATOR))
        );
        assert!(completion.suggestions.is_empty());
        assert!(path_completion("~", None, None).is_none());
    }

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
}
