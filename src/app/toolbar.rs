use super::{Viewer, settings::ZoomMode};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Disableable, Icon, Selectable, Sizable,
    button::{Button, ButtonVariants},
    input::Input,
    menu::{DropdownMenu, PopupMenuItem},
};

pub(super) const TIGHT_DOCUMENT_TOOLBAR_WIDTH: Pixels = px(700.);
pub(super) fn toolbar_icon_button(
    id: &'static str,
    icon: &'static str,
    tooltip: impl Into<SharedString>,
) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .size(px(28.))
        .p_0()
        .tooltip(tooltip)
        .child(Icon::empty().path(icon).size(px(21.)))
}

impl Viewer {
    fn page_and_zoom_controls(
        &mut self,
        toolbar_width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.page_input_page != Some(self.reader.page) {
            self.page_input.update(cx, |input, cx| {
                input.set_value((self.reader.page + 1).to_string(), window, cx);
            });
            self.page_input_page = Some(self.reader.page);
        }
        let viewer = cx.entity().downgrade();
        let zoom_focus = self.focus.clone();
        let zoom_label = match self.reader.fit {
            ZoomMode::FitWidth => "Fit width".to_owned(),
            ZoomMode::FitPage => "Fit page".to_owned(),
            ZoomMode::ActualSize => "Actual size".to_owned(),
            ZoomMode::Custom => format!("{:.0}%", self.reader.zoom * 100.),
        };
        let compact = toolbar_width < px(900.);
        let tight = toolbar_width < TIGHT_DOCUMENT_TOOLBAR_WIDTH;
        let icon_size = px(if tight { 24. } else { 28. });

        div()
            .flex()
            .items_center()
            .flex_none()
            .gap(px(if tight {
                2.
            } else if compact {
                3.
            } else {
                6.
            }))
            .child(
                toolbar_icon_button("previous-page", "icons/arrow-left.svg", "Previous page")
                    .size(icon_size)
                    .disabled(self.reader.page == 0)
                    .on_click(cx.listener(|this, _, _, cx| this.move_page(-1, cx))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(28.))
                    .pr_2()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().secondary)
                    .child(
                        div().w(px(if compact { 40. } else { 48. })).child(
                            Input::new(&self.page_input)
                                .small()
                                .bg(cx.theme().secondary),
                        ),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .child(format!("/ {}", self.reader.pages.len())),
                    ),
            )
            .child(
                toolbar_icon_button("next-page", "icons/arrow-right.svg", "Next page")
                    .size(icon_size)
                    .disabled(self.reader.page + 1 >= self.reader.pages.len())
                    .on_click(cx.listener(|this, _, _, cx| this.move_page(1, cx))),
            )
            .child(div().w(px(1.)).h(px(18.)).bg(cx.theme().border))
            .child(
                Button::new("zoom-out")
                    .ghost()
                    .small()
                    .w(icon_size)
                    .px_0()
                    .label("−")
                    .tooltip("Zoom out")
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_by(1. / 1.25, cx))),
            )
            .child(
                Button::new("zoom-level")
                    .small()
                    .compact()
                    .w(px(if self.reader.fit == ZoomMode::ActualSize {
                        96.
                    } else if compact {
                        76.
                    } else {
                        84.
                    }))
                    .label(format!("{zoom_label} ▾"))
                    .tooltip("Zoom level")
                    .dropdown_menu(move |menu, _, _| {
                        let actual_size_viewer = viewer.clone();
                        let mut menu = menu
                            .action_context(zoom_focus.clone())
                            .item(PopupMenuItem::new("Actual size").on_click(
                                move |_, window, cx| {
                                    let _ = actual_size_viewer.update(cx, |this, cx| {
                                        this.focus.focus(window);
                                        this.set_fit(ZoomMode::ActualSize, cx);
                                    });
                                },
                            ))
                            .separator();
                        for percent in [25, 50, 75, 100, 125, 150, 200, 300] {
                            let viewer = viewer.clone();
                            menu = menu.item(PopupMenuItem::new(format!("{percent}%")).on_click(
                                move |_, window, cx| {
                                    let _ = viewer.update(cx, |this, cx| {
                                        this.focus.focus(window);
                                        this.set_zoom(percent as f32 / 100., cx);
                                    });
                                },
                            ));
                        }
                        menu
                    }),
            )
            .child(
                Button::new("zoom-in")
                    .ghost()
                    .small()
                    .w(icon_size)
                    .px_0()
                    .label("+")
                    .tooltip("Zoom in")
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_by(1.25, cx))),
            )
            .child(
                toolbar_icon_button("fit-width", "icons/fit-width.svg", "Fit width")
                    .size(icon_size)
                    .selected(self.reader.fit == ZoomMode::FitWidth)
                    .on_click(cx.listener(|this, _, _, cx| this.set_fit(ZoomMode::FitWidth, cx))),
            )
            .child(
                toolbar_icon_button("fit-page", "icons/fit-page.svg", "Fit page")
                    .size(icon_size)
                    .selected(self.reader.fit == ZoomMode::FitPage)
                    .on_click(cx.listener(|this, _, _, cx| this.set_fit(ZoomMode::FitPage, cx))),
            )
            .into_any_element()
    }
    pub(super) fn toolbar(
        &mut self,
        width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let previous_file = self.file_neighbor(-1).is_some();
        let next_file = self.file_neighbor(1).is_some();
        let filename = self
            .reader
            .current
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "DuxViewer".into());
        let has_pages = !self.reader.pages.is_empty();
        let show_search = self.has_searchable_document();
        let tight = width < TIGHT_DOCUMENT_TOOLBAR_WIDTH;

        div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(41.))
            .gap(px(if tight { 4. } else { 8. }))
            .px(px(if tight { 8. } else { 16. }))
            .bg(cx.theme().background)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(show_search, |files| {
                        files.min_w(px(if tight { 110. } else { 132. }))
                    })
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .min_w_0()
                            .max_w(px(280.))
                            .flex()
                            .items_center()
                            .child(
                                toolbar_icon_button(
                                    "previous-file",
                                    "icons/arrow-left.svg",
                                    "Previous file",
                                )
                                .disabled(!previous_file)
                                .on_click(cx.listener(|this, _, _, cx| this.neighbor(-1, cx))),
                            )
                            .child(
                                div()
                                    .id("toolbar-filename")
                                    .min_w_0()
                                    .truncate()
                                    .px_1()
                                    .text_size(px(13.))
                                    .tooltip({
                                        let filename = filename.clone();
                                        move |window, cx| {
                                            gpui_component::tooltip::Tooltip::new(filename.clone())
                                                .build(window, cx)
                                        }
                                    })
                                    .child(filename),
                            )
                            .child(
                                toolbar_icon_button(
                                    "next-file",
                                    "icons/arrow-right.svg",
                                    "Next file",
                                )
                                .disabled(!next_file)
                                .on_click(cx.listener(|this, _, _, cx| this.neighbor(1, cx))),
                            ),
                    ),
            )
            .when(has_pages, |toolbar| {
                toolbar.child(self.page_and_zoom_controls(width, window, cx))
            })
            .when(show_search, |toolbar| {
                let (search_width, search) = self.search_controls(width, cx);
                toolbar.child(
                    div()
                        .flex_1()
                        .min_w(search_width)
                        .flex()
                        .justify_end()
                        .child(search),
                )
            })
            .into_any_element()
    }
}
