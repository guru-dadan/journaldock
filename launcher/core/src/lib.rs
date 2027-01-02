//! Process, port, download and setup logic shared by the JournalDock panel and CLI.

pub mod backup;
pub mod config;
pub mod control;
pub mod disk;
pub mod download;
pub mod external;
pub mod language;
pub mod locked;
pub mod moving;
pub mod mysql;
pub mod paths;
pub mod port;
pub mod process;
mod programs;
pub mod release;
pub mod server;
#[cfg(target_os = "linux")]
pub mod service;
pub mod supervisor;
pub mod update;
mod worker;

use std::path::Path;

use language::{Language, fill};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Known(Notice),
    /// Something the system refused. Only the log and the command line show the system's own words.
    #[error("{} ({source})", because(.notice, .source))]
    Io { notice: Notice, source: std::io::Error },
    #[error("Cancelled.")]
    Cancelled,
}

impl Error {
    pub fn known(text: &str, values: impl IntoIterator<Item = String>) -> Self {
        Self::Known(Notice::new(text, values))
    }

    /// What to tell people who may not be technical.
    pub fn notice(&self) -> Notice {
        match self {
            Self::Known(notice) => notice.clone(),
            Self::Io { notice, source } => because(notice, source),
            Self::Cancelled => Notice::new("Cancelled.", []),
        }
    }
}

/// Add why the system refused something, and what helps against it.
fn because(notice: &Notice, source: &std::io::Error) -> Notice {
    use std::io::ErrorKind::{
        BrokenPipe, ConnectionAborted, ConnectionRefused, ConnectionReset, NotADirectory, NotFound, PermissionDenied,
        QuotaExceeded, ReadOnlyFilesystem, StorageFull, TimedOut,
    };

    // Windows has its own numbers for a file that is open or locked elsewhere...
    let in_use = cfg!(windows) && matches!(source.raw_os_error(), Some(32 | 33));
    let cause = match source.kind() {
        _ if in_use => "Another program is using it. Close that program, then try again.",
        PermissionDenied => {
            "Access is denied. Close programs that may be using it, and check whether you may change this folder."
        }
        NotFound | NotADirectory => "It is missing. Check whether it was moved or deleted.",
        StorageFull | QuotaExceeded => "The disk is full. Make some room, then try again.",
        ReadOnlyFilesystem => "The disk cannot be written. Move JournalDock to another disk.",
        BrokenPipe | ConnectionAborted | ConnectionRefused | ConnectionReset | TimedOut => {
            "The connection was lost. Try again."
        }
        _ => "The log has the details. Try again, and restart the computer if that does not help.",
    };

    Notice {
        cause: Some(cause.into()),
        log: notice.log || cause.starts_with("The log"),
        ..notice.clone()
    }
}

/// An English message whose `{}` are filled in after translating it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notice {
    text: String,
    values: Vec<String>,
    /// A sentence after the text, when the system refused something.
    #[serde(default)]
    cause: Option<String>,
    /// A last sentence, about what happened to the data.
    #[serde(default)]
    ending: Option<String>,
    /// Whether the logs explain more.
    #[serde(default)]
    pub log: bool,
}

impl Notice {
    fn new(text: &str, values: impl IntoIterator<Item = String>) -> Self {
        Self {
            text: text.into(),
            values: values.into_iter().collect(),
            cause: None,
            ending: None,
            log: false,
        }
    }

    pub(crate) fn ending_with(mut self, text: &str) -> Self {
        self.ending = Some(text.into());
        self
    }

    pub fn translated(&self, language: Language) -> String {
        let values: Vec<_> = self.values.iter().map(|value| language.translate(value)).collect();
        let mut text = fill(&language.translate(&self.text), &values);
        for sentence in self.cause.iter().chain(&self.ending) {
            text.push(' ');
            text.push_str(&language.translate(sentence));
        }

        text
    }
}

impl std::fmt::Display for Notice {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str(&self.translated(Language::English))
    }
}

/// What an installation, backup, restore, or move is doing now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Downloading { done: u64, total: u64 },
    Checking,
    Extracting,
    Preparing,
    SavingDatabase,
    SavingFiles { done: u64, total: u64 },
    CheckingBackup { done: u64, total: u64 },
    RestoringDatabase,
    RestoringFiles { done: u64, total: u64 },
    TestingServer,
    CopyingDatabase,
    Comparing,
    DownloadingUpdate { done: u64, total: u64 },
    CheckingUpdate,
    UnpackingUpdate,
    Stopping,
    Replacing,
    Trying,
    GoingBack,
}

impl Step {
    /// Whether the user can still stop here, without leaving something half done.
    pub fn is_cancellable(self) -> bool {
        !matches!(
            self,
            Self::Preparing | Self::Stopping | Self::Replacing | Self::Trying | Self::GoingBack
        )
    }

    /// How far this step is, when that can be measured.
    pub fn percent(self) -> Option<u64> {
        match self {
            Self::Downloading { done, total }
            | Self::DownloadingUpdate { done, total }
            | Self::SavingFiles { done, total }
            | Self::CheckingBackup { done, total }
            | Self::RestoringFiles { done, total } => (done * 100).checked_div(total).map(|percent| percent.min(100)),
            _ => None,
        }
    }
}

impl std::fmt::Display for Step {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Downloading { total: 0, .. } => "Connecting to the MySQL server...",
            Self::Downloading { .. } => "Downloading MySQL...",
            Self::Checking => "Checking the MySQL file...",
            Self::Extracting => "Unpacking MySQL...",
            Self::Preparing => "Preparing the database...",
            Self::SavingDatabase => "Saving the database...",
            Self::SavingFiles { .. } => "Saving the files...",
            Self::CheckingBackup { .. } => "Checking the backup...",
            Self::RestoringDatabase => "Restoring the database...",
            Self::RestoringFiles { .. } => "Restoring the files...",
            Self::TestingServer => "Testing the server...",
            Self::CopyingDatabase => "Copying the database...",
            Self::Comparing => "Comparing both databases...",
            Self::DownloadingUpdate { .. } => "Downloading the new version...",
            Self::CheckingUpdate => "Checking the new version...",
            Self::UnpackingUpdate => "Unpacking the new version...",
            Self::Stopping => "Stopping...",
            Self::Replacing => "Replacing the program...",
            Self::Trying => "Trying whether everything works...",
            Self::GoingBack => "Putting everything back as it was...",
        })
    }
}

/// Receives each step, and returns whether to continue.
pub type Report<'a> = dyn FnMut(Step) -> bool + 'a;

pub(crate) fn step(report: &mut Report, step: Step) -> Result<()> {
    if report(step) { Ok(()) } else { Err(Error::Cancelled) }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Every text needs a translation in `lang/id.json`. Say what happened, and what people can do about it.
pub fn known<T>(text: &str, values: impl IntoIterator<Item = String>) -> Result<T> {
    Err(Error::known(text, values))
}

/// An error that only the log at `file` explains. The text has one `{}` for it.
pub(crate) fn logged<T>(text: &str, file: &Path) -> Result<T> {
    let mut notice = Notice::new(text, [file.display().to_string()]);
    notice.log = true;

    Err(Error::Known(notice))
}

pub trait Context<T> {
    fn context(self, text: &str) -> Result<T>;
    /// The same for a text with one `{}`, which is a file, a folder, or a program.
    fn at(self, text: &str, place: impl AsRef<Path>) -> Result<T>;
}

impl<T> Context<T> for std::io::Result<T> {
    fn context(self, text: &str) -> Result<T> {
        self.map_err(|source| Error::Io {
            notice: Notice::new(text, []),
            source,
        })
    }

    fn at(self, text: &str, place: impl AsRef<Path>) -> Result<T> {
        self.map_err(|source| Error::Io {
            notice: Notice::new(text, [place.as_ref().display().to_string()]),
            source,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Error as IoError, ErrorKind};

    use super::*;

    #[test]
    fn a_refusal_of_the_system_is_explained() {
        let error = |source| Err::<(), _>(source).at("{} cannot be read.", "a.txt").unwrap_err();

        let full = error(IoError::from(ErrorKind::StorageFull));
        let text = full.notice().translated(Language::Indonesian);
        assert!(text.contains("a.txt") && text.contains("penuh"), "{text}");
        assert!(!full.notice().log);

        // The system's own words are only for the log and the command line...
        let strange = error(IoError::other("odd reason"));
        assert!(!strange.notice().to_string().contains("odd reason"));
        assert!(strange.to_string().contains("odd reason"));
        assert!(strange.notice().log);

        #[cfg(windows)]
        assert!(
            error(IoError::from_raw_os_error(32))
                .to_string()
                .contains("Another program")
        );
    }
}
