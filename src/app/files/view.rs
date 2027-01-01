use super::RAIL_WIDTH;
use crate::app::{Viewer, shortcuts, toolbar_icon_button};
use crate::core::backends::text::TextFormat;
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Disableable, Icon, Selectable, Sizable,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    scroll::{Scrollbar, ScrollbarShow},
    tooltip::Tooltip,
};
use std::{
    path::Path,
    time::{Duration, Instant},
};

pub(super) const FOLDER_ICON: &str = "icons/folder.svg";
const ROW_HEIGHT: Pixels = px(30.);
pub(super) const DIVIDER_WIDTH: Pixels = px(6.);
const MIN_FILES_WIDTH: Pixels = px(200.);
const MAX_FILES_WIDTH: Pixels = px(560.);
const MIN_READER_WIDTH: Pixels = px(360.);

struct ResizeFilesSidebar;

pub(super) fn constrained_files_width(width: Pixels, viewport: Pixels) -> Pixels {
    let limit = (viewport - RAIL_WIDTH - DIVIDER_WIDTH - MIN_READER_WIDTH)
        .clamp(MIN_FILES_WIDTH, MAX_FILES_WIDTH);
    width.clamp(MIN_FILES_WIDTH, limit)
}

const SCROLL_DURATION: Duration = Duration::from_millis(380);
const ANIMATION_TICK: Duration = Duration::from_millis(16);
const SIDEBAR_DURATION: Duration = Duration::from_millis(260);

#[derive(PartialEq)]
pub(super) struct ScrollTarget {
    row: usize,
    offset: Pixels,
}

fn centered_offset(row: usize, rows: usize, viewport: Pixels) -> Pixels {
    let row_center = ROW_HEIGHT * row + ROW_HEIGHT / 2.;
    let scroll_range = (ROW_HEIGHT * rows - viewport).max(px(0.));
    (viewport / 2. - row_center).clamp(-scroll_range, px(0.))
}

impl Viewer {
    pub(super) fn center_active_file(&mut self, cx: &mut Context<Self>) {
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

    pub(in crate::app) fn toggle_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(in crate::app) fn files_drawer(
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

    pub(in crate::app) fn files_divider(&self, cx: &mut Context<Self>) -> impl IntoElement {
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

    pub(in crate::app) fn files_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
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

    pub(in crate::app) fn files_panel(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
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
    use super::{ROW_HEIGHT, centered_offset, constrained_files_width};
    use crate::app::files::FilesSidebar;
    use gpui::px;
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
}
