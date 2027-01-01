//! Process, port, download and setup logic shared by the JournalDock panel and CLI.

pub mod config;
pub mod control;
pub mod download;
pub mod language;
pub mod mysql;
pub mod paths;
pub mod port;
pub mod process;
pub mod server;
pub mod supervisor;

use language::{Language, fill};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Message(String),
    /// An error that people meet often enough to translate.
    #[error("{0}")]
    Known(Notice),
    #[error("{context}: {source}")]
    Io { context: String, source: std::io::Error },
    #[error("Cancelled.")]
    Cancelled,
}

impl Error {
    pub fn notice(&self) -> Notice {
        match self {
            Self::Known(notice) => notice.clone(),
            other => Notice {
                text: other.to_string(),
                values: Vec::new(),
            },
        }
    }
}

/// An English message whose `{}` are filled in after translating it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notice {
    text: String,
    values: Vec<String>,
}

impl Notice {
    pub fn translated(&self, language: Language) -> String {
        let values: Vec<_> = self.values.iter().map(|value| language.translate(value)).collect();

        fill(&language.translate(&self.text), &values)
    }
}

impl std::fmt::Display for Notice {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str(&fill(&self.text, &self.values))
    }
}

/// What an installation is doing now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Downloading { done: u64, total: u64 },
    Checking,
    Extracting,
    Preparing,
}

/// Receives each step, and returns whether to continue.
pub type Report<'a> = dyn FnMut(Step) -> bool + 'a;

pub(crate) fn step(report: &mut Report, step: Step) -> Result<()> {
    if report(step) { Ok(()) } else { Err(Error::Cancelled) }
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Message(message.into()))
}

pub(crate) fn known<T>(text: &str, values: impl IntoIterator<Item = String>) -> Result<T> {
    Err(Error::Known(Notice {
        text: text.into(),
        values: values.into_iter().collect(),
    }))
}

pub(crate) trait Context<T> {
    fn context(self, context: impl Into<String>) -> Result<T>;
}

impl<T> Context<T> for std::io::Result<T> {
    fn context(self, context: impl Into<String>) -> Result<T> {
        self.map_err(|source| Error::Io {
            context: context.into(),
            source,
        })
    }
}
