use super::{
    CellDown, CellLeft, CellRight, CellUp, Dismiss, ExtendDown, ExtendLeft, ExtendRight, ExtendUp,
    NextFocus, PreviousFocus, Viewer, files, settings::Preferences, shortcuts, theme::BundledTheme,
    window_state,
};
use crate::core::{
    document::opened::OpenMode,
    services::{history::History, paths::AppPaths},
};
use gpui::{prelude::*, *};
use gpui_component::Root;
use std::{borrow::Cow, path::PathBuf};

struct Assets;
const APP_ASSETS: &[(&str, &[u8])] = &[
    ("duck.svg", include_bytes!("../../assets/duck.svg")),
    (
        "icons/folder-back.svg",
        include_bytes!("../../assets/icons/folder-back.svg"),
    ),
    (
        "icons/folder-forward.svg",
        include_bytes!("../../assets/icons/folder-forward.svg"),
    ),
    (
        "icons/close.svg",
        include_bytes!("../../assets/icons/close.svg"),
    ),
    (
        "icons/arrow-up.svg",
        include_bytes!("../../assets/icons/arrow-up.svg"),
    ),
    (
        "icons/file.svg",
        include_bytes!("../../assets/icons/file.svg"),
    ),
    (
        "icons/folder.svg",
        include_bytes!("../../assets/icons/folder.svg"),
    ),
    (
        "icons/folder-open.svg",
        include_bytes!("../../assets/icons/folder-open.svg"),
    ),
    (
        "icons/arrow-left.svg",
        include_bytes!("../../assets/icons/arrow-left.svg"),
    ),
    (
        "icons/arrow-right.svg",
        include_bytes!("../../assets/icons/arrow-right.svg"),
    ),
    (
        "icons/check.svg",
        include_bytes!("../../assets/icons/check.svg"),
    ),
    (
        "icons/fit-width.svg",
        include_bytes!("../../assets/icons/fit-width.svg"),
    ),
    (
        "icons/fit-page.svg",
        include_bytes!("../../assets/icons/fit-page.svg"),
    ),
    (
        "icons/search.svg",
        include_bytes!("../../assets/icons/search.svg"),
    ),
];

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(APP_ASSETS
            .iter()
            .find_map(|&(name, bytes)| (name == path).then_some(Cow::Borrowed(bytes))))
    }
    fn list(&self, prefix: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(APP_ASSETS
            .iter()
            .filter(|(name, _)| name.starts_with(prefix))
            .map(|&(name, _)| name.into())
            .collect())
    }
}

pub enum LaunchTarget {
    Document(PathBuf, OpenMode),
    Folder(PathBuf),
}

pub(super) fn open_viewer_window(
    paths: AppPaths,
    target: Option<LaunchTarget>,
    startup: bool,
    cx: &mut App,
) -> anyhow::Result<()> {
    let preferences = cx.global::<Preferences>().clone();
    let bounds = (startup && preferences.startup.remember_window)
        .then(|| window_state::restore(&paths.state, cx))
        .flatten()
        .unwrap_or_else(|| Bounds::centered(None, size(px(1100.), px(800.)), cx));
    cx.open_window(
        WindowOptions {
            app_id: Some("dev.duxviewer.DuxViewer".into()),
            window_min_size: Some(size(window_state::MIN_WIDTH, window_state::MIN_HEIGHT)),
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("DuxViewer".into()),
                ..Default::default()
            }),
            ..Default::default()
        },
        move |window, cx| {
            window.set_window_title("DuxViewer");
            let viewer = cx.new(|cx| {
                let mut viewer = Viewer::new(paths, preferences, window, cx);
                cx.observe_global_in::<Preferences>(window, |viewer, window, cx| {
                    let preferences = cx.global::<Preferences>().clone();
                    let enable_window_restore = preferences.startup.remember_window
                        && !viewer.preferences.startup.remember_window;
                    viewer.apply_history_preferences(&preferences.history, cx);
                    viewer.preferences = preferences;
                    if enable_window_restore && window.is_window_active() {
                        viewer.remember_window(window);
                    }
                    cx.notify();
                })
                .detach();
                cx.observe_window_bounds(window, |viewer, window, _| {
                    if window.is_window_active() {
                        viewer.remember_window(window);
                    }
                })
                .detach();
                cx.observe_window_activation(window, |viewer, window, cx| {
                    if window.is_window_active() {
                        viewer.history = History::load(&viewer.paths.state);
                        viewer.remember_window(window);
                        cx.notify();
                    }
                })
                .detach();
                cx.on_app_quit(|viewer: &mut Viewer, _| {
                    viewer.finish_history();
                    std::future::ready(())
                })
                .detach();
                viewer.show_welcome |= !startup;
                match target {
                    Some(LaunchTarget::Document(path, mode)) => {
                        viewer.load_path_as(path, None, mode, cx);
                    }
                    Some(LaunchTarget::Folder(path)) => {
                        viewer.browse_folder(path, None, cx);
                    }
                    None if startup
                        && viewer.preferences.startup.restore_session
                        && !viewer.preferences.history.private_reading
                        && !viewer.preferences.history.clear_on_exit =>
                    {
                        if let Some(path) = viewer
                            .history
                            .restorable_document()
                            .map(std::path::Path::to_owned)
                        {
                            viewer.restoring_session = true;
                            viewer.load_path_as(path, None, OpenMode::Auto, cx);
                        }
                    }
                    None => {}
                }
                viewer
            });
            viewer.update(cx, |viewer, cx| {
                viewer.focus.focus(window);
                viewer.watch_folder(cx);
            });
            cx.new(|cx| Root::new(viewer, window, cx))
        },
    )?;
    Ok(())
}

pub fn run(target: Option<LaunchTarget>) {
    let paths = match AppPaths::discover() {
        Ok(paths) => paths,
        Err(error) => {
            tracing::error!(%error, "Application directories unavailable");
            return;
        }
    };
    Application::new()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            files::bind_path_keys(cx);
            cx.bind_keys([
                KeyBinding::new("tab", NextFocus, Some("DuxViewer")),
                KeyBinding::new("shift-tab", PreviousFocus, Some("DuxViewer")),
                KeyBinding::new("escape", Dismiss, Some("DuxViewer")),
            ]);
            let grid = Some("Spreadsheet && !Input");
            cx.bind_keys([
                KeyBinding::new("up", CellUp, grid),
                KeyBinding::new("down", CellDown, grid),
                KeyBinding::new("left", CellLeft, grid),
                KeyBinding::new("right", CellRight, grid),
                KeyBinding::new("shift-up", ExtendUp, grid),
                KeyBinding::new("shift-down", ExtendDown, grid),
                KeyBinding::new("shift-left", ExtendLeft, grid),
                KeyBinding::new("shift-right", ExtendRight, grid),
            ]);
            let preferences = Preferences::load(&paths.config);
            shortcuts::install(&preferences.shortcuts, cx);
            cx.set_global(preferences);
            let appearance = BundledTheme::load(&paths.config).config();
            BundledTheme::apply(&appearance, None, cx);
            let state = paths.state.clone();
            cx.on_window_closed(move |cx| {
                let open_windows: Vec<_> = cx
                    .windows()
                    .into_iter()
                    .map(|window| window.window_id().as_u64())
                    .collect();
                if open_windows.is_empty() {
                    cx.quit();
                } else if let Err(error) = History::load(&state).retain_session_windows(&open_windows)
                {
                    tracing::warn!(%error, "Closed window could not be removed from session history");
                }
            })
            .detach();
            let state = paths.state.clone();
            cx.on_app_quit(move |cx| {
                if cx.global::<Preferences>().history.clear_on_exit
                    && let Err(error) = History::load(&state).clear_all()
                {
                    tracing::warn!(%error, "Document history could not be cleared on exit");
                }
                std::future::ready(())
            })
            .detach();
            if let Err(error) = open_viewer_window(paths, target, true, cx) {
                tracing::error!(%error, "Cannot open application window");
                cx.quit();
            }
            if let Ok(milliseconds) = std::env::var("DUXVIEWER_SMOKE_MS")
                .unwrap_or_default()
                .parse::<u64>()
            {
                cx.spawn(async move |cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(milliseconds))
                        .await;
                    let _ = cx.update(|cx| cx.quit());
                })
                .detach();
            }
            cx.activate(true);
        });
}
