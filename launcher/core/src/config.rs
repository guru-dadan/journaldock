use std::fs;
use std::path::Path;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};

use crate::paths::Paths;
use crate::{Context, Error, Result, known, port};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub app: App,
    pub database: Database,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Database {
    pub port: u16,
    #[serde(default)]
    pub memory: Memory,
    #[serde(default)]
    pub source: Source,
    /// The MySQL server that `source = "external"` uses.
    pub server: Option<Server>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// MySQL that JournalDock downloads and runs itself.
    #[default]
    Bundled,
    /// A server that someone else runs, and that JournalDock never starts or stops.
    External,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Server {
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_name")]
    pub name: String,
    #[serde(default = "default_name")]
    pub user: String,
    #[serde(default = "default_tls")]
    pub tls: bool,
}

fn default_port() -> u16 {
    3306
}

fn default_name() -> String {
    "journaldock".into()
}

fn default_tls() -> bool {
    true
}

impl Server {
    pub fn checked(self) -> Result<Self> {
        // These end up in addresses, option files, and SQL...
        let plain = |text: &str, others: &str| {
            !text.is_empty()
                && text.len() <= 255
                && text
                    .chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || others.contains(letter))
        };
        if !plain(&self.host, ".-:") {
            return known(
                "Fill in the address of the server, such as db.example.org, without the port.",
                [],
            );
        }
        if self.port == 0 {
            return known("A port is a number from 1 to 65535.", []);
        }
        if !plain(&self.name, "_-") || !plain(&self.user, "_-.@") {
            return known(
                "The names of the database and its user can only contain the letters A-Z, numbers, and a few signs.",
                [],
            );
        }

        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Memory {
    #[default]
    Low,
    Normal,
    High,
}

impl Memory {
    pub const ALL: [Self; 3] = [Self::Low, Self::Normal, Self::High];

    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Normal => "normal",
            Self::High => "high",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|memory| memory.name() == name)
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Secrets {
    pub app_key: String,
    pub database_password: String,
    pub database_root_password: String,
    /// The password for MySQL on another server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_password: Option<String>,
    /// Tells this installation apart from others that could use the same server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installation: Option<String>,
}

impl Config {
    pub fn load(paths: &Paths) -> Result<Self> {
        let file = paths.config().join("journaldock.toml");
        let text = fs::read_to_string(&file).at("{} cannot be read.", &file)?;

        Self::parse(&text)
    }

    fn parse(text: &str) -> Result<Self> {
        let config: Self = toml::from_str(text).map_err(mistake)?;

        config.checked()
    }

    /// The server in use, unless that is the bundled one.
    pub fn external(&self) -> Option<&Server> {
        self.database
            .server
            .as_ref()
            .filter(|_| self.database.source == Source::External)
    }

    fn checked(mut self) -> Result<Self> {
        self.database.server = self.database.server.map(Server::checked).transpose()?;
        if self.database.source == Source::External && self.database.server.is_none() {
            return known(
                "The file journaldock.toml has a mistake: source = \"external\" needs the settings in [database.server].",
                [],
            );
        }
        if self.app.port == 0 || self.database.port == 0 {
            return known("A port is a number from 1 to 65535.", []);
        }
        if self.app.port == self.database.port {
            return known("The application and the database need different ports.", []);
        }

        Ok(self)
    }

    /// Change what is given, and keep the rest.
    pub fn with(&self, app: Option<u16>, database: Option<u16>, memory: Option<Memory>) -> Result<Self> {
        let mut config = self.clone();
        config.database.memory = memory.unwrap_or(config.database.memory);
        config.app.port = app.unwrap_or(config.app.port);
        config.database.port = database.unwrap_or(config.database.port);

        config.checked()
    }

    /// Use MySQL on another server from now on.
    pub(crate) fn with_server(&self, server: &Server) -> Self {
        let mut config = self.clone();
        config.database.source = Source::External;
        config.database.server = Some(server.clone());

        config
    }

    /// Use the bundled MySQL from now on. The settings of the other server stay, for a later move.
    pub(crate) fn with_bundled(&self) -> Self {
        let mut config = self.clone();
        config.database.source = Source::Bundled;

        config
    }

    /// Write these settings, keeping the comments and everything else in the file.
    pub(crate) fn save(&self, paths: &Paths) -> Result<()> {
        let file = paths.config().join("journaldock.toml");
        let text = fs::read_to_string(&file).at("{} cannot be read.", &file)?;
        let changed = self.put_in(&text)?;
        Self::parse(&changed)?;

        let old = file.with_extension("toml.old");
        write_new(&old, &text)?;

        // Replacing the file in one step keeps the old settings when the computer stops halfway...
        let unfinished = file.with_extension("toml.new");
        write_new(&unfinished, &changed)?;
        fs::rename(unfinished, &file).at("{} cannot be written.", &file)
    }

    /// Settings from another installation, with the ports and the database of this one.
    pub(crate) fn for_this_computer(&self, text: &str) -> Result<String> {
        let changed = self.put_in(text)?;
        Self::parse(&changed)?;

        Ok(changed)
    }

    fn put_in(&self, text: &str) -> Result<String> {
        let mut document: toml_edit::DocumentMut = text.parse().map_err(mistake)?;

        let database = &self.database;
        put(&mut document, &["app"], "port", i64::from(self.app.port));
        put(&mut document, &["database"], "port", i64::from(database.port));
        put(&mut document, &["database"], "memory", database.memory.name());
        let named = document
            .get("database")
            .is_some_and(|table| table.get("source").is_some());
        if named || database.source == Source::External {
            let source = match database.source {
                Source::Bundled => "bundled",
                Source::External => "external",
            };
            put(&mut document, &["database"], "source", source);
        }
        if let Some(server) = &database.server {
            let table = &["database", "server"];
            put(&mut document, table, "host", server.host.as_str());
            put(&mut document, table, "port", i64::from(server.port));
            put(&mut document, table, "name", server.name.as_str());
            put(&mut document, table, "user", server.user.as_str());
            put(&mut document, table, "tls", server.tls);
        } else if let Some(table) = document.get_mut("database").and_then(|table| table.as_table_like_mut()) {
            table.remove("server");
        }

        Ok(document.to_string())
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

/// Set one value, leaving its comment and the rest of the file alone.
fn put(document: &mut toml_edit::DocumentMut, tables: &[&str], name: &str, value: impl Into<toml_edit::Value>) {
    let mut item = document.as_item_mut();
    for table in tables {
        item = &mut item[table];
        if item.is_none() {
            *item = toml_edit::table();
        }
    }

    let mut value = value.into();
    if let Some(old) = item.get(name).and_then(|old| old.as_value()) {
        *value.decor_mut() = old.decor().clone();
    }
    item[name] = toml_edit::Item::Value(value);
}

fn mistake(error: impl std::fmt::Display) -> Error {
    Error::known(
        "The file journaldock.toml has a mistake. Correct it with a text editor, then try again.\n{}",
        [error.to_string()],
    )
}

impl Secrets {
    pub fn load(paths: &Paths) -> Result<Self> {
        let file = paths.config().join("secrets.toml");
        let text = fs::read_to_string(&file).at("{} cannot be read.", &file)?;

        // The parse error would quote the secret, so leave it out...
        toml::from_str(&text).or_else(|_| {
            known(
                "The file secrets.toml has a mistake. Restore a backup to get a correct one.",
                [],
            )
        })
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
            server_password: None,
            installation: None,
        };
        write_new(&file, &secrets.to_text()?)
    }

    /// Replace the file in one step, so that a power failure cannot lose the secrets.
    pub(crate) fn save(&self, paths: &Paths) -> Result<()> {
        let file = paths.config().join("secrets.toml");
        let unfinished = file.with_extension("toml.new");
        write_new(&unfinished, &self.to_text()?)?;

        fs::rename(unfinished, &file).at("{} cannot be written.", &file)
    }

    pub(crate) fn to_text(&self) -> Result<String> {
        toml::to_string(self)
            .map_err(std::io::Error::other)
            .context("The passwords of the database cannot be saved.")
    }
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes)
        .map_err(|error| std::io::Error::other(error.to_string()))
        .context("The system gives no random numbers, which passwords need.")?;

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

    let mut handle = create_private(file)?;
    handle.write_all(text.as_bytes()).at("{} cannot be written.", file)?;
    handle.sync_all().at("{} cannot be written.", file)
}

/// Create a file that only the current user may read, where the system supports it.
pub(crate) fn create_private(file: &Path) -> Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);

    options.open(file).at("{} cannot be written.", file)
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
            command: home.path().join("journaldock"),
            home: home.path().into(),
        };
        fs::create_dir_all(paths.config()).unwrap();

        Config::create(&paths).unwrap();
        Secrets::create(&paths).unwrap();
        let first = Secrets::load(&paths).unwrap();
        Secrets::create(&paths).unwrap();

        assert_eq!(first.app_key, Secrets::load(&paths).unwrap().app_key);
        assert_eq!(Config::load(&paths).unwrap().database.memory, Memory::Low);

        let file = paths.config().join("journaldock.toml");
        fs::write(
            &file,
            "# mine\n[app]\nport = 1 # web\n\n[database]\nport = 2\nmemory = \"high\"\n",
        )
        .unwrap();
        let config = Config::load(&paths).unwrap();
        config.with(Some(8), None, None).unwrap().save(&paths).unwrap();
        assert_eq!(
            fs::read_to_string(file).unwrap(),
            "# mine\n[app]\nport = 8 # web\n\n[database]\nport = 2\nmemory = \"high\"\n"
        );
        assert!(paths.config().join("journaldock.toml.old").exists());
        assert!(config.with(Some(2), None, None).is_err());
        assert!(config.with(Some(0), None, None).is_err());

        let server = Server {
            host: "db.example.org".into(),
            port: 3306,
            name: "journal".into(),
            user: "editor".into(),
            tls: true,
        };
        config.with_server(&server).save(&paths).unwrap();
        let moved = Config::load(&paths).unwrap();
        assert_eq!(moved.external(), Some(&server));
        moved.with_bundled().save(&paths).unwrap();
        let back = Config::load(&paths).unwrap();
        assert_eq!(back.external(), None);
        assert_eq!(back.database.server, Some(server));
        // A backup from elsewhere must not bring its server along...
        let other =
            "[app]\nport = 5\n\n[database]\nport = 6\nsource = \"external\"\n\n[database.server]\nhost = \"x\"\n";
        let mine = Config::parse(&config.for_this_computer(other).unwrap()).unwrap();
        assert_eq!(
            (mine.app.port, mine.external(), mine.database.server.as_ref()),
            (1, None, None)
        );
    }

    #[test]
    fn addresses_cannot_carry_anything_else() {
        let server = |host: &str| {
            Config::parse(&format!(
                "[app]\nport = 1\n[database]\nport = 2\nsource = \"external\"\n[database.server]\nhost = \"{host}\"\n"
            ))
        };

        assert!(server("10.0.0.5").unwrap().external().unwrap().tls);
        for host in ["", "a b", "user@host", "host/name", "a\\nuser=root"] {
            assert!(server(host).is_err(), "{host}");
        }
        assert!(Config::parse("[app]\nport = 1\n[database]\nport = 2\nsource = \"external\"\n").is_err());
    }
}
