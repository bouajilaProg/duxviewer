use anyhow::{Context, Result};
use directories::ProjectDirs;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct AppPaths {
    pub config: PathBuf,
    pub state: PathBuf,
    pub cache: PathBuf,
    pub logs: PathBuf,
}

impl AppPaths {
    pub fn discover() -> Result<Self> {
        let project = ProjectDirs::from("dev", "duxviewer", "duxviewer")
            .context("Cannot locate application directories: no home directory")?;
        let state = project
            .state_dir()
            .unwrap_or(project.data_local_dir())
            .to_path_buf();
        Ok(Self {
            config: project.config_dir().to_path_buf(),
            logs: state.join("logs"),
            state,
            cache: project.cache_dir().to_path_buf(),
        })
    }

    pub fn create(&self) -> Result<()> {
        for path in [&self.config, &self.state, &self.cache] {
            std::fs::create_dir_all(path).with_context(|| {
                format!("Cannot create application directory {}", path.display())
            })?;
        }
        // Logging handles its own directory failure and falls back to stderr.
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_use_separate_application_directories() {
        let p = AppPaths::discover().unwrap();
        assert!(p.config.is_absolute());
        assert_ne!(p.config, p.cache);
        assert_eq!(p.logs.parent(), Some(p.state.as_path()));
    }
}
