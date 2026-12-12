use super::Viewer;
use gpui::{prelude::*, *};
use gpui_component::{ActiveTheme, switch::Switch};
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
    pub(super) fn settings_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p_6()
            .child(div().text_size(px(20.)).child("Settings"))
            .child(
                Switch::new("arrow-page-navigation")
                    .label("Use Left and Right arrow keys to turn pages")
                    .checked(self.arrow_page_navigation)
                    .on_click(cx.listener(|this, enabled: &bool, _, cx| {
                        this.arrow_page_navigation = *enabled;
                        if let Err(error) = save_arrow_page_navigation(&this.paths.config, *enabled) {
                            tracing::warn!(%error, "Cannot save page navigation preference");
                            this.status = "Page navigation changed for this session. The preference could not be saved.".into();
                        }
                        cx.notify();
                    })),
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
