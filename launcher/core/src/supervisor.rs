use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::{self, Config, Secrets};
use crate::paths::Paths;
use crate::process::Process;
use crate::{Context, Error, Result, fail, mysql, port, server};

/// How another JournalDock program reaches the running supervisor.
#[derive(Serialize, Deserialize)]
struct Control {
    port: u16,
    token: String,
}

#[derive(Debug)]
pub struct Status {
    pub supervisor: bool,
    pub database_installed: bool,
    pub database: bool,
    pub application: bool,
}

/// Download MySQL and prepare the data folder. Running it again completes whatever is missing.
pub fn install(paths: &Paths, package: Option<&Path>, progress: &mut dyn FnMut(u64, u64)) -> Result<()> {
    create_folders(paths)?;
    let _lock = lock(paths)?;

    mysql::install(paths, package, progress)?;
    Config::create(paths)?;
    Secrets::create(paths)?;
    let (config, secrets) = (Config::load(paths)?, Secrets::load(paths)?);

    if !paths.database().exists() {
        port::ensure_free(config.database.port, "database")?;
    }

    let result = mysql::initialize(paths, &config, &secrets);
    mysql::release(paths);

    result
}

/// Run everything until another program, Ctrl+C or the system asks it to stop.
pub fn run(paths: &Paths, ready: impl FnOnce(&Config)) -> Result<()> {
    if !mysql::is_installed(paths) || !paths.database().exists() {
        return fail("The database is not installed. Run `journaldock --install` first.");
    }

    create_folders(paths)?;
    let _lock = lock(paths)?;
    let (config, secrets) = (Config::load(paths)?, Secrets::load(paths)?);
    port::ensure_free(config.database.port, "database")?;
    port::ensure_free(config.app.port, "application")?;

    #[cfg(windows)]
    crate::process::accept_ctrl_c();
    let stopping = Arc::new(AtomicBool::new(false));
    let signal = Arc::clone(&stopping);
    ctrlc::set_handler(move || signal.store(true, Ordering::SeqCst))
        .map_err(|error| Error::Message(format!("The stop signal cannot be handled: {error}")))?;
    listen(paths, Arc::clone(&stopping))?;

    let result = mysql::start(paths, &config, &secrets)
        .and_then(|database| run_application(paths, &config, &secrets, &stopping, ready, database));
    mysql::release(paths);
    let _ = fs::remove_file(control_file(paths));

    result
}

fn run_application(
    paths: &Paths,
    config: &Config,
    secrets: &Secrets,
    stopping: &AtomicBool,
    ready: impl FnOnce(&Config),
    mut database: Process,
) -> Result<()> {
    let mut programs = Vec::new();

    let result = (|| {
        server::migrate(paths, config, secrets)?;
        programs.push(server::start(paths, config, secrets)?);
        programs.push(server::start_worker(
            paths,
            config,
            secrets,
            "The queue worker",
            "queue:work",
        )?);
        programs.push(server::start_worker(
            paths,
            config,
            secrets,
            "The scheduler",
            "schedule:work",
        )?);
        ready(config);

        while !stopping.load(Ordering::SeqCst) {
            for program in std::iter::once(&mut database).chain(&mut programs) {
                if program.exited().is_some() {
                    return fail(format!(
                        "{} stopped unexpectedly. See the folder {}.",
                        program.name,
                        paths.logs().display()
                    ));
                }
            }
            sleep(Duration::from_millis(250));
        }

        Ok(())
    })();

    // The database goes last, because the others still need it to finish their work...
    server::stop(programs);
    mysql::stop(database, paths, config, secrets);

    result
}

pub fn status(paths: &Paths) -> Result<Status> {
    let config = Config::load(paths).ok();
    let running = ask(paths, "status").is_ok();

    Ok(Status {
        supervisor: running,
        database_installed: mysql::is_installed(paths),
        database: running
            && config
                .as_ref()
                .is_some_and(|config| mysql::answers(config.database.port)),
        application: running && config.as_ref().is_some_and(|config| server::answers(config.app.port)),
    })
}

/// Ask the running supervisor to stop, and wait until it has.
pub fn stop(paths: &Paths) -> Result<bool> {
    if ask(paths, "stop").is_err() {
        return Ok(false);
    }

    for _ in 0..1800 {
        if lock(paths).is_ok() {
            return Ok(true);
        }
        sleep(Duration::from_millis(100));
    }

    fail("JournalDock has not stopped after three minutes.")
}

fn create_folders(paths: &Paths) -> Result<()> {
    let files = paths.files();

    for folder in [
        paths.config(),
        paths.logs(),
        paths.run(),
        files.join("private"),
        files.join("published"),
    ] {
        fs::create_dir_all(&folder).context(format!("{} cannot be created", folder.display()))?;
    }

    Ok(())
}

// The system releases this lock even when the program is killed...
fn lock(paths: &Paths) -> Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(paths.run().join("lock"))
        .context("The data folder cannot be written")?;

    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(_) => fail("JournalDock is already running from this folder."),
    }
}

fn control_file(paths: &Paths) -> std::path::PathBuf {
    paths.run().join("control.json")
}

fn listen(paths: &Paths, stopping: Arc<AtomicBool>) -> Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).context("The control channel cannot be opened")?;
    let control = Control {
        port: listener
            .local_addr()
            .context("The control channel cannot be opened")?
            .port(),
        token: config::token()?,
    };
    let text = serde_json::to_string(&control).map_err(|error| Error::Message(error.to_string()))?;
    config::write_new(&control_file(paths), &text)?;

    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = answer(stream, &control.token, &stopping);
        }
    });

    Ok(())
}

fn answer(mut stream: TcpStream, token: &str, stopping: &AtomicBool) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut line = String::new();
    BufReader::new(std::io::Read::take(&stream, 200)).read_line(&mut line)?;

    match line.trim_end().split_once(' ') {
        Some((given, "stop")) if given == token => stopping.store(true, Ordering::SeqCst),
        Some((given, "status")) if given == token => {}
        _ => return Ok(()),
    }

    stream.write_all(b"ok\n")
}

fn ask(paths: &Paths, request: &str) -> Result<()> {
    let text = fs::read_to_string(control_file(paths)).context("JournalDock is not running")?;
    let control: Control = serde_json::from_str(&text).map_err(|error| Error::Message(error.to_string()))?;
    let mut stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, control.port).into(), Duration::from_secs(2))
        .context("JournalDock is not running")?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));

    writeln!(stream, "{} {request}", control.token).context("JournalDock did not respond")?;
    let mut reply = String::new();
    BufReader::new(stream)
        .read_line(&mut reply)
        .context("JournalDock did not respond")?;

    if reply == "ok\n" {
        Ok(())
    } else {
        fail("JournalDock did not respond.")
    }
}
