use std::env;
use std::path::{Path, PathBuf};

use crate::{Context, Result};

/// Where every part of an installation lives. Nothing else may assemble these paths.
#[derive(Debug, Clone)]
pub struct Paths {
    /// Program files that an update replaces.
    pub app: PathBuf,
    /// The command line program, which also runs everything in the background.
    pub command: PathBuf,
    /// Holds `mysql/` and `data/`, which belong to the user.
    pub home: PathBuf,
}

impl Paths {
    /// Find the installation of the running program. `JOURNALDOCK_HOME` overrides where data is kept.
    pub fn discover() -> Result<Self> {
        let executable = env::current_exe().context("The location of the program cannot be read.")?;
        let folder = executable.parent().unwrap_or(Path::new(".")).to_path_buf();
        let home = match env::var_os("JOURNALDOCK_HOME") {
            Some(home) => PathBuf::from(home),
            None => default_home(&folder),
        };

        // In a macOS bundle, only programs may be next to the executable...
        let app = if folder.ends_with("Contents/MacOS") {
            folder.with_file_name("Resources").join("app")
        } else {
            folder.join("app")
        };
        // The panel has the command line program next to it...
        let command = folder.join(format!("journaldock-cli{}", env::consts::EXE_SUFFIX));

        Ok(Self {
            app,
            command: if command.exists() { command } else { executable },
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

    pub fn backups(&self) -> PathBuf {
        self.data().join("backups")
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
