use std::env;
use std::path::{Path, PathBuf};

use crate::{Context, Result};

/// Where every part of an installation lives. Nothing else may assemble these paths.
#[derive(Debug, Clone)]
pub struct Paths {
    /// Program files that an update replaces.
    pub app: PathBuf,
    /// Holds `mysql/` and `data/`, which belong to the user.
    pub home: PathBuf,
}

impl Paths {
    /// Find the installation of the running program. `JOURNALDOCK_HOME` overrides where data is kept.
    pub fn discover() -> Result<Self> {
        let executable = env::current_exe().context("The program's location cannot be read")?;
        let folder = executable.parent().unwrap_or(Path::new(".")).to_path_buf();
        let home = match env::var_os("JOURNALDOCK_HOME") {
            Some(home) => PathBuf::from(home),
            None => default_home(&folder),
        };

        Ok(Self {
            app: folder.join("app"),
            home,
        })
    }

    pub fn mysql(&self) -> PathBuf {
        self.home.join("mysql")
    }

    pub fn data(&self) -> PathBuf {
        self.home.join("data")
    }

    pub fn database(&self) -> PathBuf {
        self.data().join("mysql")
    }

    pub fn files(&self) -> PathBuf {
        self.data().join("files")
    }

    pub fn config(&self) -> PathBuf {
        self.data().join("config")
    }

    pub fn logs(&self) -> PathBuf {
        self.data().join("logs")
    }

    pub fn run(&self) -> PathBuf {
        self.data().join("run")
    }
}

// Writing inside a macOS bundle breaks its signature, so data lives outside it...
#[cfg(target_os = "macos")]
fn default_home(folder: &Path) -> PathBuf {
    let in_bundle = folder
        .components()
        .any(|part| part.as_os_str().to_string_lossy().ends_with(".app"));

    match env::var_os("HOME") {
        Some(home) if in_bundle => PathBuf::from(home).join("Library/Application Support/JournalDock"),
        _ => folder.to_path_buf(),
    }
}

#[cfg(not(target_os = "macos"))]
fn default_home(folder: &Path) -> PathBuf {
    folder.to_path_buf()
}
