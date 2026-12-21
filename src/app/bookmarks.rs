use super::{ToggleBookmark, Viewer};
use crate::core::{
    document::opened::OpenMode,
    services::history::{Bookmark, ReadingPosition},
};
use gpui::{prelude::*, *};
use gpui_component::{
    Disableable, Sizable,
    button::{Button, ButtonVariants},
    menu::{DropdownMenu, PopupMenuItem},
};
use std::path::Path;

impl Viewer {
    fn bookmark_page(&self) -> Option<(&Path, usize, u32, ListOffset)> {
        if self.preferences.history.private_reading || self.reader.document_private || self.loading
        {
            return None;
        }
        let (width, top) = self.current_bookmark_layout()?;
        Some((
            self.reader.current.as_deref()?,
            self.reader.page,
            width,
            top,
        ))
    }

    pub(super) fn toggle_bookmark(&mut self, cx: &mut Context<Self>) {
        self.sync_document_scroll();
        let Some((path, page, width, top)) = self.bookmark_page() else {
            return;
        };
        let path = path.to_path_buf();
        let result = if self.history.has_bookmark(&path, page) {
            self.history.remove_bookmark(&path, page)
        } else {
            self.history.add_bookmark(Bookmark {
                path,
                position: ReadingPosition {
                    page,
                    fit: self.reader.fit.history_value(),
                    zoom: self.reader.zoom,
                    ..ReadingPosition::default()
                },
                scroll: self.reader.document_scroll.bookmark_scroll(width, top),
            })
        };
        if let Err(error) = result {
            self.show_notice(format!("Cannot update bookmark: {error:#}"), cx);
        }
        cx.notify();
    }

    pub(super) fn bookmarks_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let private = self.preferences.history.private_reading;
        let bookmarks = if private {
            &[]
        } else {
            self.history.bookmarks()
        }
        .to_vec();
        let current_page = self.bookmark_page();
        let label = if current_page
            .as_ref()
            .is_some_and(|(path, page, _, _)| self.history.has_bookmark(path, *page))
        {
            "Remove bookmark for this page"
        } else {
            "Bookmark this page"
        };
        let can_bookmark = current_page.is_some();
        let focus = self.focus.clone();
        let viewer = cx.entity().downgrade();
        Button::new("bookmarks-menu")
            .ghost()
            .small()
            .compact()
            .label("Bookmarks")
            .disabled(private)
            .dropdown_menu(move |menu, _, _| {
                let mut menu = menu
                    .action_context(focus.clone())
                    .menu_with_disabled(label, Box::new(ToggleBookmark), !can_bookmark)
                    .separator();
                if bookmarks.is_empty() {
                    return menu.label("No bookmarks yet");
                }
                for bookmark in &bookmarks {
                    let name = bookmark
                        .path
                        .file_name()
                        .unwrap_or(bookmark.path.as_os_str())
                        .to_string_lossy();
                    let page = bookmark.position.page.saturating_add(1);
                    let bookmark = bookmark.clone();
                    let viewer = viewer.clone();
                    menu = menu.item(
                        PopupMenuItem::new(format!("{name} · Page {page}")).on_click(
                            move |_, _, cx| {
                                let _ = viewer.update(cx, |this, cx| {
                                    if !this.preferences.history.private_reading {
                                        this.cancel_session_restore();
                                        this.load_document(
                                            bookmark.path.clone(),
                                            None,
                                            OpenMode::Auto,
                                            false,
                                            Some(bookmark.clone()),
                                            cx,
                                        );
                                    }
                                });
                            },
                        ),
                    );
                }
                menu
            })
            .into_any_element()
    }
}
