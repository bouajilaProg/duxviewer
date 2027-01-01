use super::{
    ClearReadingPositions, ClearRecentFiles, ClearSessionHistory, CloseTab, CopyFilePath,
    CopyLogPath, Find, FitPage, FitWidth, Home, Open, OpenLogs, Quit, ToggleFullscreen, Viewer,
    ZoomIn, ZoomOut, branding,
    theme::{BUNDLED_THEMES, BundledTheme},
};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Sizable,
    button::{Button, ButtonVariants},
    menu::{DropdownMenu, PopupMenuItem},
};

impl Viewer {
    pub(super) fn open_logs(&mut self, cx: &mut Context<Self>) {
        let path = self.paths.logs.clone();
        let worker = cx.background_executor().spawn(async move {
            std::fs::create_dir_all(&path)?;
            open::that(path)
        });
        cx.spawn(async move |this, cx| {
            if let Err(error) = worker.await {
                let _ = this.update(cx, |this, cx| {
                    this.show_notice(
                        format!("Cannot open logs folder: {error}. Use Copy log path instead."),
                        cx,
                    );
                });
            }
        })
        .detach();
    }

    pub(super) fn menu_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let viewer = cx.entity().downgrade();
        let recent_files = self.recent_files().to_vec();
        let session_files = self.history.session().to_vec();
        let recent_enabled = self.preferences.history.recent_enabled;
        let private = self.preferences.history.private_reading;
        let has_recents = !self.history.recent().is_empty();
        let has_positions = self.history.has_positions();
        let has_session = !session_files.is_empty();
        let file_focus = self.focus.clone();
        let recent_focus = self.focus.clone();
        let view_focus = self.focus.clone();
        let theme_viewer = cx.entity().downgrade();
        let help_focus = self.focus.clone();
        let has_file = self.reader.current.is_some();
        let has_search = self.has_searchable_document();
        let has_pages = !self.reader.pages.is_empty();
        let bar = div()
            .w_full()
            .h(px(41.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.))
            .px_4()
            .bg(cx.theme().muted)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(branding::duck(20.))
                    .child(div().text_size(px(14.)).child("DuxViewer")),
            )
            .child(
                div()
                    .flex_none()
                    .mx_2()
                    .w(px(1.))
                    .h(px(20.))
                    .bg(cx.theme().border),
            )
            .child(
                Button::new("file-menu")
                    .ghost()
                    .small()
                    .compact()
                    .label("File")
                    .dropdown_menu(move |menu, _, _| {
                        let menu = menu.action_context(file_focus.clone())
                            .menu("Open…", Box::new(Open))
                            .menu_with_disabled("Close tab", Box::new(CloseTab), !has_file)
                            .menu("Home", Box::new(Home));
                        let menu = if has_file {
                            menu.menu("Copy file path", Box::new(CopyFilePath))
                        } else {
                            menu.label("Copy file path")
                        };
                        menu.separator().menu("Quit", Box::new(Quit))
                    }),
            )
            .child(
                Button::new("recent-menu")
                    .ghost()
                    .small()
                    .compact()
                    .label("Recent")
                    .dropdown_menu(move |menu, window, cx| {
                        let mut menu = menu.action_context(recent_focus.clone());
                        if recent_files.is_empty() {
                            menu = menu.label(if recent_enabled { "No recent files yet" } else { "Recent files are disabled" });
                        }
                        for path in &recent_files {
                            let name = path
                                .file_name()
                                .unwrap_or(path.as_os_str())
                                .to_string_lossy()
                                .into_owned();
                            let path = path.clone();
                            let viewer = viewer.clone();
                            menu = menu.item(PopupMenuItem::new(name).on_click(move |_, _, cx| {
                                let _ =
                                    viewer.update(cx, |this, cx| this.open_path(path.clone(), cx));
                            }));
                        }
                        let viewer = viewer.clone();
                        let session_files = session_files.clone();
                        menu.separator()
                            .submenu("Session files", window, cx, move |mut menu, _, _| {
                                if session_files.is_empty() {
                                    return menu.label("No session files yet");
                                }
                                for path in &session_files {
                                    let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
                                    let path = path.clone();
                                    let viewer = viewer.clone();
                                    menu = menu.item(PopupMenuItem::new(name).on_click(move |_, _, cx| {
                                        let _ = viewer.update(cx, |this, cx| this.open_path(path.clone(), cx));
                                    }));
                                }
                                menu
                            })
                            .separator()
                            .menu_with_disabled("Clear recent files", Box::new(ClearRecentFiles), !has_recents)
                            .menu_with_disabled("Clear saved reading positions", Box::new(ClearReadingPositions), !has_positions && !has_file)
                            .menu_with_disabled("Clear session history", Box::new(ClearSessionHistory), !has_session)
                    }),
            )
            .child(self.bookmarks_menu(cx))
            .child(
                Button::new("view-menu")
                    .ghost()
                    .small()
                    .compact()
                    .label("View")
                    .dropdown_menu(move |menu, window, cx| {
                        let viewer = theme_viewer.clone();
                        let fullscreen_label = if window.is_fullscreen() {
                            "Exit Fullscreen"
                        } else {
                            "Fullscreen"
                        };
                        menu.action_context(view_focus.clone())
                            .menu_with_disabled("Find text…", Box::new(Find), !has_search)
                            .separator()
                            .menu_with_disabled("Zoom in", Box::new(ZoomIn), !has_pages)
                            .menu_with_disabled("Zoom out", Box::new(ZoomOut), !has_pages)
                            .menu_with_disabled("Fit width", Box::new(FitWidth), !has_pages)
                            .menu_with_disabled("Fit page", Box::new(FitPage), !has_pages)
                            .separator()
                            .menu(fullscreen_label, Box::new(ToggleFullscreen))
                            .separator()
                            .submenu("Theme ›", window, cx, move |mut menu, _, cx| {
                                for choice in BUNDLED_THEMES {
                                    let config = choice.config();
                                    let current = cx.theme().theme_name() == &config.name;
                                    let label = if current {
                                        format!("{} (current)", config.name).into()
                                    } else {
                                        config.name.clone()
                                    };
                                    let viewer = viewer.clone();
                                    menu = menu.item(PopupMenuItem::new(label).on_click(
                                        move |_, window, cx| {
                                            let _ = viewer.update(cx, |this, cx| {
                                                BundledTheme::apply(&config, Some(window), cx);
                                                if let Err(error) = choice.save(&this.paths.config) {
                                                    tracing::warn!(%error, "Cannot save theme preference");
                                                    this.show_notice("Theme changed for this session. The preference could not be saved.", cx);
                                                }
                                                cx.notify();
                                            });
                                        },
                                    ));
                                }
                                menu
                            })
                    }),
            )
            .child(
                Button::new("settings-menu")
                    .ghost()
                    .small()
                    .compact()
                    .label("Settings")
                    .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx))),
            )
            .child(
                Button::new("help-menu")
                    .ghost()
                    .small()
                    .compact()
                    .label("Help")
                    .dropdown_menu(move |menu, _, _| {
                        menu.action_context(help_focus.clone())
                            .menu("Open logs folder", Box::new(OpenLogs))
                            .menu("Copy log path", Box::new(CopyLogPath))
                    }),
            );
        let bar = bar.when(private, |bar| {
            bar.child(
                div()
                    .px_2()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("Private reading"),
            )
        });
        #[cfg(feature = "dev-build")]
        let bar = {
            let branch = option_env!("DUXVIEWER_DEV_BRANCH").unwrap_or("local");
            let feature = option_env!("DUXVIEWER_DEV_FEATURE")
                .map(str::trim)
                .filter(|feature| !feature.is_empty());
            bar.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_end()
                    .pl_3()
                    .child(
                        Button::new("dev-banner")
                            .ghost()
                            .compact()
                            .small()
                            .max_w_full()
                            .cursor_pointer()
                            .tooltip("About this development build")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let message = match feature {
                                    Some(feature) => feature.to_owned(),
                                    None => format!("Development build for {branch}"),
                                };
                                this.show_notice(message, cx);
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex_none()
                                            .px_2()
                                            .rounded(px(4.))
                                            .text_size(px(13.))
                                            .bg(cx.theme().warning)
                                            .text_color(cx.theme().warning_foreground)
                                            .child("DEV"),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(11.))
                                            .text_color(cx.theme().muted_foreground)
                                            .child(branch),
                                    ),
                            ),
                    ),
            )
        };
        bar.into_any_element()
    }
}
