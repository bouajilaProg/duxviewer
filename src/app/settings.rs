use super::Viewer;
use gpui::{prelude::*, *};
use gpui_component::{ActiveTheme, WindowExt, dialog::DialogButtonProps, switch::Switch};
use std::{io::Write, path::Path};

const ARROW_PAGE_NAVIGATION_FILE: &str = "arrow-page-navigation";

pub(super) fn load_arrow_page_navigation(directory: &Path) -> bool {
    match std::fs::read_to_string(directory.join(ARROW_PAGE_NAVIGATION_FILE)) {
        Ok(value) => value.trim() != "false",
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(%error, "Cannot read page navigation preference");
            }
            true
        }
    }
}

fn save_arrow_page_navigation(directory: &Path, enabled: bool) -> anyhow::Result<()> {
    std::fs::create_dir_all(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    writeln!(file, "{enabled}")?;
    file.persist(directory.join(ARROW_PAGE_NAVIGATION_FILE))?;
    Ok(())
}

impl Viewer {
    pub(super) fn open_settings(window: &mut Window, cx: &mut Context<Self>) {
        let viewer = cx.entity().downgrade();
        // Let the View menu dismiss and restore focus before the dialog takes it.
        window.defer(cx, move |window, cx| {
            window.open_dialog(cx, move |dialog, _, cx| {
                let Some(viewer) = viewer.upgrade() else {
                    return dialog;
                };
                let enabled = viewer.read(cx).arrow_page_navigation;
                dialog
                    .title("Settings")
                    .close_button(false)
                    .button_props(DialogButtonProps::default().ok_text("Done"))
                    .footer(|done, _, window, cx| vec![done(window, cx)])
                    .child(Self::settings_panel(viewer, enabled, cx))
            });
        });
    }

    fn settings_panel(viewer: Entity<Self>, enabled: bool, cx: &App) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                Switch::new("arrow-page-navigation")
                    .label("Use Left and Right arrow keys to turn pages")
                    .checked(enabled)
                    .on_click(move |enabled, window, cx| {
                        viewer.update(cx, |this, cx| {
                            this.arrow_page_navigation = *enabled;
                            if let Err(error) = save_arrow_page_navigation(&this.paths.config, *enabled) {
                                tracing::warn!(%error, "Cannot save page navigation preference");
                                this.status = "Page navigation changed for this session. The preference could not be saved.".into();
                            }
                            cx.notify();
                        });
                        window.refresh();
                    }),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(cx.theme().muted_foreground)
                    .child("Page Up and Page Down stay available."),
            )
            .into_any_element()
    }
}
