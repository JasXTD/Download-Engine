//! Logs page actions share the native folder picker and keep export I/O off the UI.
use super::*;
use download_engine::diagnostics;

#[derive(Default)]
pub(super) struct State {
    pending: Option<background_io::Task<PathBuf>>,
    #[cfg(test)]
    pub opened: Option<PathBuf>,
}
impl State {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
}

impl Desktop {
    fn reveal_diagnostic_folder(&mut self, folder: PathBuf) -> anyhow::Result<()> {
        #[cfg(test)]
        {
            self.diagnostics.opened = Some(folder);
        }
        #[cfg(not(test))]
        {
            download_engine::paths::open_folder(&folder)?;
        }
        Ok(())
    }
    pub(super) fn open_diagnostic_logs(&mut self) {
        let folder = diagnostics::directory(&self.store.paths);
        let result = std::fs::create_dir_all(&folder)
            .map_err(anyhow::Error::from)
            .and_then(|()| self.reveal_diagnostic_folder(folder));
        if let Err(error) = result {
            self.notice = Some(Notice::error(tf!(
                "Cannot open logs: {error}",
                error = error
            )));
        }
    }
    pub(super) fn export_diagnostics(&mut self) {
        if self.diagnostics.busy() {
            return;
        }
        match self.folder_picker.choose_titled(
            "",
            &self.store.paths.downloads,
            tr("Choose where to save diagnostics"),
        ) {
            Ok(Some(folder)) => {
                let paths = self.store.paths.clone();
                match background_io::Task::spawn_named(
                    "diagnostic-export",
                    self.background_io.context.clone(),
                    move || diagnostics::export(&paths, &PathBuf::from(folder)),
                ) {
                    Ok(task) => {
                        self.diagnostics.pending = Some(task);
                        self.notice = Some(Notice::info(tr("Exporting diagnostics…").into()));
                    }
                    Err(error) => {
                        self.notice = Some(Notice::error(tf!(
                            "Cannot start diagnostics export: {error}",
                            error = error
                        )))
                    }
                }
            }
            Ok(None) => {}
            Err(error) => {
                self.notice = Some(Notice::error(tf!(
                    "Cannot choose export folder: {error}",
                    error = error
                )))
            }
        }
    }
    pub(super) fn poll_diagnostic_export(&mut self) {
        let Some(result) = background_io::Task::poll_pending(&mut self.diagnostics.pending, || {
            tr("The diagnostics export stopped unexpectedly")
        }) else {
            return;
        };
        match result {
            Ok(path) => {
                self.notice = Some(Notice::success(tf!(
                    "Diagnostics saved to {}",
                    path.display()
                )));
            }
            Err(error) => {
                self.notice = Some(Notice::error(tf!(
                    "Cannot export diagnostics: {error}",
                    error = error
                )))
            }
        }
    }
}
