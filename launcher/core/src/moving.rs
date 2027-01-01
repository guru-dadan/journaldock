//! Moves the data between the bundled MySQL and a server that someone else runs.

use std::path::{Path, PathBuf};

use crate::config::{self, Config, Secrets, Server};
use crate::external::{self, Found};
use crate::mysql::{self, Place};
use crate::paths::Paths;
use crate::{Report, Result, Step, backup, disk, known, port, server, step, supervisor};

/// Find out whether JournalDock can use a server, without changing anything. An empty password means
/// the saved one, when this server is in use already.
pub fn test_server(paths: &Paths, server: &Server, password: &str, report: &mut Report) -> Result<Found> {
    let (config, secrets) = prepare(paths, report)?;
    let place = external::place(paths, server, &password_for(&config, &secrets, server, password))?;

    if is_current(&config, server) {
        external::ensure_ours(paths, &secrets, &place)?;
        return external::version(&place);
    }

    external::test(paths, &secrets, &place)
}

/// Move the data to a server and use it from now on. Returns the backup that was made first, if there
/// was any data. For the server in use, this only changes how to log in.
pub fn use_server(paths: &Paths, server: &Server, password: &str, report: &mut Report) -> Result<Option<PathBuf>> {
    supervisor::create_folders(paths)?;
    let _only = supervisor::only_one(paths)?;
    // Find out about a problem while the site still runs...
    test_server(paths, server, password, report)?;

    while_stopped(paths, |paths| move_out(paths, server, password, report))
}

/// Move the data to the bundled MySQL and use it from now on. Returns the backup that was made first.
pub fn use_bundled(paths: &Paths, report: &mut Report) -> Result<PathBuf> {
    supervisor::create_folders(paths)?;
    let _only = supervisor::only_one(paths)?;
    let (config, secrets) = prepare(paths, report)?;
    if config.external().is_none() {
        supervisor::ensure_not_moved(paths, &config)?;
        return known("JournalDock already uses its own database.", []);
    }
    external::ensure_ours(paths, &secrets, &Place::current(paths, &config, &secrets))?;
    port::ensure_free(config.database.port)?;

    while_stopped(paths, |paths| move_home(paths, report))
}

fn prepare(paths: &Paths, report: &mut Report) -> Result<(Config, Secrets)> {
    supervisor::create_folders(paths)?;
    // Its programs do the work, even when the bundled server itself isn't used...
    mysql::install(paths, None, report)?;
    step(report, Step::TestingServer)?;
    Config::create(paths)?;
    Secrets::create(paths)?;
    let (config, mut secrets) = (Config::load(paths)?, Secrets::load(paths)?);
    if secrets.installation.is_none() {
        secrets.installation = Some(config::token()?);
        secrets.save(paths)?;
    }

    Ok((config, secrets))
}

fn is_current(config: &Config, server: &Server) -> bool {
    config.external().is_some_and(|current| {
        (&current.host, current.port, &current.name) == (&server.host, server.port, &server.name)
    })
}

fn password_for(config: &Config, secrets: &Secrets, server: &Server, password: &str) -> String {
    match &secrets.server_password {
        Some(saved) if password.is_empty() && is_current(config, server) => saved.clone(),
        _ => password.to_owned(),
    }
}

/// Stop JournalDock for some work, and start it again even when that fails.
fn while_stopped<T>(paths: &Paths, work: impl FnOnce(&Paths) -> Result<T>) -> Result<T> {
    let running = supervisor::stop(paths)?;
    let result = (|| {
        let _lock = supervisor::lock(paths)?;
        backup::recover(paths)?;
        let result = work(paths);
        mysql::release(paths);
        result
    })();
    if running {
        let started = supervisor::start_in_background(paths);
        return result.and_then(|value| started.map(|_| value));
    }

    result
}

fn move_out(paths: &Paths, server: &Server, password: &str, report: &mut Report) -> Result<Option<PathBuf>> {
    let (config, secrets) = (Config::load(paths)?, Secrets::load(paths)?);
    let password = password_for(&config, &secrets, server, password);
    let place = external::place(paths, server, &password)?;
    let new_config = config.with_server(server);
    let new_secrets = Secrets {
        server_password: Some(password),
        ..secrets.clone()
    };
    if is_current(&config, server) {
        server::migrate(paths, &new_config, &new_secrets)?;
        backup::switch(paths, &new_config, &new_secrets)?;
        return Ok(None);
    }

    let mut saved = None;
    if supervisor::is_installed(paths) {
        supervisor::ensure_not_moved(paths, &config)?;
        saved = Some(save(paths, &config, &secrets, report)?);
    }

    // Someone else may have started to use the database in the meantime...
    external::test(paths, &secrets, &place)?;
    let result = (|| {
        external::claim(paths, &secrets, &place)?;
        if let Some((file, rows)) = &saved {
            step(report, Step::CopyingDatabase)?;
            backup::import(paths, file, None, &place, Step::CopyingDatabase, report)?;
            compare(paths, rows, &place, report)?;
        }
        // The application logs in by itself, and it's better to find out now when that fails...
        server::migrate(paths, &new_config, &new_secrets)?;
        external::mark(paths, &place, "active")
    })();
    if result.is_err() {
        let _ = external::abandon(paths, &place);
    }
    result?;

    let old = config.external().map(|_| Place::current(paths, &config, &secrets));
    backup::switch(paths, &new_config, &new_secrets)?;
    if let Some(old) = old {
        let _ = external::mark(paths, &old, "left");
    }

    Ok(saved.map(|(file, _)| file))
}

fn move_home(paths: &Paths, report: &mut Report) -> Result<PathBuf> {
    let (config, secrets) = (Config::load(paths)?, Secrets::load(paths)?);
    let server = Place::current(paths, &config, &secrets);
    // The new database needs about as much again as its SQL...
    disk::ensure_room(&paths.data(), external::size(paths, &server)? * 2)?;
    let (file, rows) = save(paths, &config, &secrets, report)?;

    backup::move_home(
        paths,
        &config.with_bundled(),
        &Secrets {
            server_password: None,
            ..secrets
        },
        &file,
        |place, report| compare(paths, &rows, place, report),
        || external::mark(paths, &server, "left"),
        report,
    )?;

    Ok(file)
}

type Rows = Vec<Vec<String>>;

/// Back up everything, and count the rows that a copy must have too.
fn save(paths: &Paths, config: &Config, secrets: &Secrets, report: &mut Report) -> Result<(PathBuf, Rows)> {
    let file = backup::default_file(paths, "before-move", false);
    let rows = supervisor::with_database(paths, config, secrets, || {
        backup::create(paths, config, secrets, Path::new(&file), None, report)?;
        external::count_rows(paths, &Place::current(paths, config, secrets))
    })?;

    Ok((file, rows))
}

fn compare(paths: &Paths, rows: &Rows, place: &Place, report: &mut Report) -> Result<()> {
    step(report, Step::Comparing)?;
    if external::count_rows(paths, place)? != *rows {
        return known("The copy is not complete, so the data stays where it was.", []);
    }

    Ok(())
}
