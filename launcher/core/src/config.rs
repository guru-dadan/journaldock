use std::fs;
use std::path::Path;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};

use crate::paths::Paths;
use crate::{Context, Error, Result, fail, port};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub app: App,
    pub database: Database,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub port: u16,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Database {
    pub port: u16,
    #[serde(default)]
    pub memory: Memory,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Memory {
    #[default]
    Low,
    Normal,
    High,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Secrets {
    pub app_key: String,
    pub database_password: String,
    pub database_root_password: String,
}

impl Config {
    pub fn load(paths: &Paths) -> Result<Self> {
        let file = paths.config().join("journaldock.toml");
        let text = fs::read_to_string(&file).context(format!("{} cannot be read", file.display()))?;

        Self::parse(&text)
    }

    fn parse(text: &str) -> Result<Self> {
        let config: Self = toml::from_str(text)
            .map_err(|error| Error::Message(format!("journaldock.toml has a mistake:\n{error}")))?;

        if config.app.port == config.database.port {
            return fail("The application and database ports in journaldock.toml must be different.");
        }

        Ok(config)
    }

    /// Write the first configuration with ports that are free right now. An existing file is kept.
    pub fn create(paths: &Paths) -> Result<()> {
        let file = paths.config().join("journaldock.toml");
        if file.exists() {
            return Ok(());
        }

        let text = format!(
            "# JournalDock settings. Restart JournalDock after changing this file.\n\n\
             [app]\n\
             port = {}\n\n\
             [database]\n\
             port = {}\n\
             memory = \"low\"  # low, normal, or high\n",
            port::find_free(8080)?,
            port::find_free(33070)?,
        );

        write_new(&file, &text)
    }
}

impl Secrets {
    pub fn load(paths: &Paths) -> Result<Self> {
        let file = paths.config().join("secrets.toml");
        let text = fs::read_to_string(&file).context(format!("{} cannot be read", file.display()))?;

        // The parse error would quote the secret, so leave it out...
        toml::from_str(&text).map_err(|_| Error::Message("secrets.toml has a mistake.".into()))
    }

    pub fn create(paths: &Paths) -> Result<()> {
        let file = paths.config().join("secrets.toml");
        if file.exists() {
            return Ok(());
        }

        let secrets = Self {
            app_key: format!("base64:{}", BASE64_STANDARD.encode(random::<32>()?)),
            database_password: hex(&random::<24>()?),
            database_root_password: hex(&random::<24>()?),
        };
        let text = toml::to_string(&secrets).map_err(|error| Error::Message(error.to_string()))?;

        write_new(&file, &text)
    }
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes)
        .map_err(|error| Error::Message(format!("Random numbers are not available: {error}")))?;

    Ok(bytes)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn token() -> Result<String> {
    Ok(hex(&random::<24>()?))
}

/// Write a file that only the current user may read, where the system supports it.
pub(crate) fn write_new(file: &Path, text: &str) -> Result<()> {
    use std::io::Write;

    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);

    let context = || format!("{} cannot be written", file.display());
    let mut handle = options.open(file).context(context())?;
    handle.write_all(text.as_bytes()).context(context())?;
    handle.sync_all().context(context())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mistakes_name_the_line() {
        let error = Config::parse("[app]\nport = \"eight\"\n").unwrap_err().to_string();

        assert!(error.contains("line 2"), "{error}");
    }

    #[test]
    fn unknown_settings_and_equal_ports_are_rejected() {
        assert!(Config::parse("[app]\nport = 1\nprot = 2\n[database]\nport = 3\n").is_err());
        assert!(Config::parse("[app]\nport = 1\n[database]\nport = 1\n").is_err());
    }

    #[test]
    fn creating_twice_keeps_the_first_files() {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths {
            app: home.path().join("app"),
            home: home.path().into(),
        };
        fs::create_dir_all(paths.config()).unwrap();

        Config::create(&paths).unwrap();
        Secrets::create(&paths).unwrap();
        let first = Secrets::load(&paths).unwrap();
        Secrets::create(&paths).unwrap();

        assert_eq!(first.app_key, Secrets::load(&paths).unwrap().app_key);
        assert_eq!(Config::load(&paths).unwrap().database.memory, Memory::Low);
    }
}
