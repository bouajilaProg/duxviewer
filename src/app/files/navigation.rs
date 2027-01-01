use crate::app::Viewer;
use crate::core::services::folder::{self, Contents};
use gpui::{Context, PathPromptOptions, SharedString};
use std::path::{Path, PathBuf};

enum FilesDestination {
    Folder(PathBuf, Contents),
    Document(PathBuf),
}

impl Viewer {
    pub(in crate::app) fn neighbor(&mut self, direction: isize, cx: &mut Context<Self>) {
        if let Some(path) = self.file_neighbor(direction) {
            self.open_path(path.to_path_buf(), cx);
        }
    }

    pub(in crate::app) fn file_neighbor(&self, direction: isize) -> Option<&Path> {
        if self.loading || self.files_sidebar.browse_task.is_some() {
            return None;
        }
        self.files_sidebar
            .contents
            .neighbor(self.reader.current.as_deref(), direction)
    }

    pub(in crate::app) fn watch_folder(&mut self, cx: &mut Context<Self>) {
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

    pub(in crate::app) fn browse_folder(
        &mut self,
        path: PathBuf,
        index: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        self.browse_folder_with_input(path, index, None, cx);
    }

    pub(super) fn browse_folder_with_input(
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

    pub(super) fn folder_history(&mut self, direction: isize, cx: &mut Context<Self>) {
        if let Some(index) = self
            .files_sidebar
            .history_index
            .checked_add_signed(direction)
            && let Some(directory) = self.files_sidebar.history.get(index).cloned()
        {
            self.browse_folder(directory, Some(index), cx);
        }
    }

    pub(super) fn choose_folder(&mut self, cx: &mut Context<Self>) {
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
}

#[cfg(test)]
mod tests {
    use super::{Contents, PathBuf};
    use crate::app::files::FilesSidebar;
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
