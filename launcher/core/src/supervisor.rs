use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::config::{self, Config, Memory, Secrets};
use crate::mysql::Place;
use crate::paths::Paths;
use crate::process::{Process, background};
use crate::worker::Worker;
use crate::{
    Context, Error, Notice, Report, Result, Step, backup, control, disk, external, fail, known, mysql, port, server,
    step,
};

const SERVER_LIMIT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub supervisor: bool,
    pub database_installed: bool,
    pub database: bool,
    pub application: bool,
    /// Whether the queue worker and the scheduler both run.
    pub workers: bool,
}

impl Status {
    pub fn all_running(&self) -> bool {
        self.database && self.application && self.workers
    }
}

pub fn is_installed(paths: &Paths) -> bool {
    let external = || Config::load(paths).is_ok_and(|config| config.external().is_some());

    mysql::is_installed(paths) && (paths.database().exists() || external())
}

/// Refuse to use the bundled database while the data is on another server.
pub(crate) fn ensure_not_moved(paths: &Paths, config: &Config) -> Result<()> {
    if config.external().is_none() && backup::moved_file(paths).exists() {
        return known(
            "The data was moved to another server. Set source to \"external\" in journaldock.toml again, and move the data back from the panel or with --database use-bundled.",
            [],
        );
    }

    Ok(())
}

/// Do something with the database while JournalDock is stopped.
pub(crate) fn with_database<T>(
    paths: &Paths,
    config: &Config,
    secrets: &Secrets,
    work: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let result = if config.external().is_some() {
        work()
    } else {
        port::ensure_free(config.database.port)?;
        mysql::start(paths, config, secrets).and_then(|database| {
            let result = work();
            mysql::stop(database, paths, config, secrets);
            result
        })
    };
    mysql::release(paths);

    result
}

/// Download MySQL and prepare the data folder. Running it again completes whatever is missing.
pub fn install(paths: &Paths, package: Option<&Path>, report: &mut Report) -> Result<()> {
    create_folders(paths)?;
    let _lock = lock(paths)?;
    // Otherwise an interrupted restore would look like a missing database...
    backup::recover(paths)?;

    mysql::install(paths, package, report)?;
    step(report, Step::Preparing)?;
    Config::create(paths)?;
    Secrets::create(paths)?;
    let (config, secrets) = (Config::load(paths)?, Secrets::load(paths)?);
    if config.external().is_some() {
        return Ok(());
    }
    ensure_not_moved(paths, &config)?;

    if !paths.database().exists() {
        port::ensure_free(config.database.port)?;
    }

    let result = mysql::initialize(paths, &config, &secrets);
    mysql::release(paths);

    result
}

/// Run everything until another program, Ctrl+C or the system asks it to stop.
pub fn run(paths: &Paths, ready: impl FnOnce(&Config)) -> Result<()> {
    let result = supervise(paths, ready);

    // The program that started this one in the background shows the reason...
    if let Err(error) = &result
        && let Ok(text) = serde_json::to_string(&error.notice())
    {
        let _ = config::write_new(&failure_file(paths), &text);
    }

    result
}

fn supervise(paths: &Paths, ready: impl FnOnce(&Config)) -> Result<()> {
    create_folders(paths)?;
    let _lock = lock(paths)?;
    backup::recover(paths)?;
    if !is_installed(paths) {
        return fail("The database is not installed yet.");
    }

    forget_failure(paths);
    let (config, secrets) = (Config::load(paths)?, Secrets::load(paths)?);
    ensure_not_moved(paths, &config)?;
    if config.external().is_none() {
        port::ensure_free(config.database.port)?;
    }
    port::ensure_free(config.app.port)?;

    #[cfg(windows)]
    crate::process::accept_ctrl_c();
    let stopping = Arc::new(AtomicBool::new(false));
    let signal = Arc::clone(&stopping);
    ctrlc::set_handler(move || signal.store(true, Ordering::SeqCst))
        .map_err(|error| Error::Message(format!("The stop signal cannot be handled: {error}")))?;
    let asked = Arc::clone(&stopping);
    let workers = Arc::new(AtomicBool::new(false));
    let working = Arc::clone(&workers);
    let reachable = Arc::new(AtomicBool::new(false));
    let reached = Arc::clone(&reachable);
    control::listen(&control_file(paths), move |request| match request {
        "stop" => {
            asked.store(true, Ordering::SeqCst);
            true
        }
        "status" => true,
        "workers" => working.load(Ordering::SeqCst),
        "database" => reached.load(Ordering::SeqCst),
        _ => false,
    })?;

    let database = match config.external() {
        Some(_) => {
            let place = Place::current(paths, &config, &secrets);
            wait_for_server(paths, &secrets, &place, &stopping).map(|()| {
                // From here on, the bundled database is out of date...
                let _ = config::write_new(&backup::moved_file(paths), "");
                reachable.store(true, Ordering::SeqCst);
                watch(paths.clone(), place, Arc::clone(&stopping), reachable);
                None
            })
        }
        None => mysql::start(paths, &config, &secrets).map(Some),
    };
    let result =
        database.and_then(|database| run_application(paths, &config, &secrets, &stopping, &workers, ready, database));
    mysql::release(paths);
    let _ = fs::remove_file(control_file(paths));

    result
}

/// Check the other server before using it. After a power failure, the network may need a moment.
fn wait_for_server(paths: &Paths, secrets: &Secrets, place: &Place, stopping: &AtomicBool) -> Result<()> {
    let end = Instant::now() + SERVER_LIMIT;
    while Instant::now() < end && !stopping.load(Ordering::SeqCst) {
        if external::is_reachable(paths, place)? {
            break;
        }
        sleep(Duration::from_secs(1));
    }

    external::ensure_ours(paths, secrets, place)
}

/// Keep asking the other server whether it still answers. This logs in every time, because servers
/// block a computer that only knocks.
fn watch(paths: Paths, place: Place, stopping: Arc<AtomicBool>, reachable: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        while !stopping.load(Ordering::SeqCst) {
            for _ in 0..40 {
                sleep(Duration::from_millis(250));
                if stopping.load(Ordering::SeqCst) {
                    return;
                }
            }
            reachable.store(mysql::admin(&paths, &place, "ping").unwrap_or(false), Ordering::SeqCst);
        }
    });
}

fn run_application(
    paths: &Paths,
    config: &Config,
    secrets: &Secrets,
    stopping: &AtomicBool,
    working: &AtomicBool,
    ready: impl FnOnce(&Config),
    mut database: Option<Process>,
) -> Result<()> {
    let mut application = None;
    let mut workers = [
        Worker::new("The queue worker", "queue:work"),
        Worker::new("The scheduler", "schedule:work"),
    ];

    let result = (|| {
        server::migrate(paths, config, secrets)?;
        application = Some(server::start(paths, config, secrets)?);
        let mut ready = Some(ready);

        while !stopping.load(Ordering::SeqCst) {
            // The site works without them for a while, so they are only started again...
            let running = workers
                .iter_mut()
                .filter_map(|worker| worker.check(paths, config, secrets).then_some(()))
                .count();
            working.store(running == workers.len(), Ordering::SeqCst);
            if let Some(ready) = ready.take() {
                ready(config);
            }

            for program in database.iter_mut().chain(&mut application) {
                if program.exited().is_some() {
                    return known(
                        "{} stopped unexpectedly. See the folder {}.",
                        [program.name.to_string(), paths.logs().display().to_string()],
                    );
                }
            }
            sleep(Duration::from_millis(250));
        }

        Ok(())
    })();

    // The database goes last, because the others still need it to finish their work...
    let workers = workers.into_iter().filter_map(Worker::into_process);
    server::stop(application.into_iter().chain(workers).collect());
    if let Some(database) = database {
        mysql::stop(database, paths, config, secrets);
    }

    result
}

/// Start everything in a separate program that outlives this one, and wait until the application answers.
pub fn start_in_background(paths: &Paths) -> Result<Config> {
    create_folders(paths)?;
    let mut child = None;

    if !status(paths)?.supervisor {
        forget_failure(paths);
        let log = paths.logs().join("journaldock.log");
        let output = File::create(&log).context(format!("{} cannot be written", log.display()))?;
        let errors = output.try_clone().context("The log file cannot be opened")?;
        child = Some(
            background(&paths.command)
                .arg("--run")
                .stdout(output)
                .stderr(errors)
                .spawn()
                .context("JournalDock cannot be started")?,
        );
    }

    loop {
        let ended = match &mut child {
            Some(child) => child.try_wait().context("JournalDock cannot be started")?.is_some(),
            None => !status(paths)?.supervisor,
        };
        if ended {
            return Err(last_failure(paths).map_or_else(
                || Error::Message("JournalDock stopped while starting.".into()),
                Error::Known,
            ));
        }
        if status(paths)?.application {
            wait_for_workers(paths);
            return Config::load(paths);
        }
        sleep(Duration::from_millis(200));
    }
}

/// Give the workers a moment to start after the application. The site works without them, so this never fails.
pub(crate) fn wait_for_workers(paths: &Paths) {
    for _ in 0..50 {
        if control::ask(&control_file(paths), "workers").is_ok() {
            return;
        }
        sleep(Duration::from_millis(100));
    }
}

/// Hold off other backups, restores, and moves until the returned handle is dropped.
pub(crate) fn only_one(paths: &Paths) -> Result<File> {
    let Some(only) = lock_file(&paths.run().join("backup.lock"))? else {
        return known("Another backup or restore is still running.", []);
    };
    backup::remove_unfinished(paths);

    Ok(only)
}

/// Save everything in one file, and return where it is. The site keeps running meanwhile.
pub fn back_up(paths: &Paths, target: Option<&Path>, report: &mut Report) -> Result<PathBuf> {
    create_folders(paths)?;
    let _only = only_one(paths)?;

    let target = target.map_or_else(|| backup::default_file(paths, "journaldock"), Path::to_path_buf);
    if status(paths)?.supervisor {
        let (config, secrets) = (Config::load(paths)?, Secrets::load(paths)?);
        backup::create(paths, &config, &secrets, &target, report)?;
    } else {
        let _lock = lock(paths)?;
        backup::recover(paths)?;
        if let Ok(config) = Config::load(paths) {
            ensure_not_moved(paths, &config)?;
        }
        back_up_stopped(paths, &target, report)?;
    }

    Ok(target)
}

fn back_up_stopped(paths: &Paths, target: &Path, report: &mut Report) -> Result<()> {
    if !is_installed(paths) {
        return known("There is no data to back up yet.", []);
    }

    let (config, secrets) = (Config::load(paths)?, Secrets::load(paths)?);
    with_database(paths, &config, &secrets, || {
        backup::create(paths, &config, &secrets, target, report)
    })
}

/// Replace all data with a backup. Returns where the data from before is, if there was any.
pub fn restore(paths: &Paths, file: &Path, report: &mut Report) -> Result<Option<PathBuf>> {
    create_folders(paths)?;
    let _only = only_one(paths)?;
    // Find out about a bad file while the site still runs...
    let size = backup::check(file, report)?;
    // A new database needs about as much again as its SQL, and the files are copied once...
    disk::ensure_room(&paths.data(), size * 2)?;

    let running = stop(paths)?;
    let result = restore_stopped(paths, file, report);
    if running {
        let started = start_in_background(paths);
        return result.and_then(|before| started.map(|_| before));
    }

    result
}

fn restore_stopped(paths: &Paths, file: &Path, report: &mut Report) -> Result<Option<PathBuf>> {
    let _lock = lock(paths)?;
    backup::recover(paths)?;
    mysql::install(paths, None, report)?;
    Config::create(paths)?;
    Secrets::create(paths)?;

    let before = match is_installed(paths) {
        true => {
            let target = backup::default_file(paths, "before-restore");
            back_up_stopped(paths, &target, report)?;
            Some(target)
        }
        false => None,
    };

    let (config, secrets) = (Config::load(paths)?, Secrets::load(paths)?);
    if config.external().is_some() {
        external::ensure_ours(paths, &secrets, &Place::current(paths, &config, &secrets))?;
    } else {
        port::ensure_free(config.database.port)?;
    }
    let result = backup::restore(paths, &config, &secrets, file, before.as_deref(), report);
    mysql::release(paths);

    result.map(|()| before)
}

/// Why JournalDock last stopped by itself, until it is started again.
pub fn last_failure(paths: &Paths) -> Option<Notice> {
    serde_json::from_str(&fs::read_to_string(failure_file(paths)).ok()?).ok()
}

pub(crate) fn forget_failure(paths: &Paths) {
    let _ = fs::remove_file(failure_file(paths));
}

/// Change the given settings, and restart when JournalDock is running.
pub fn change_settings(
    paths: &Paths,
    app: Option<u16>,
    database: Option<u16>,
    memory: Option<Memory>,
) -> Result<Config> {
    create_folders(paths)?;
    Config::create(paths)?;
    let old = Config::load(paths)?;
    let new = old.with(app, database, memory)?;
    if new == old {
        return Ok(new);
    }

    for (old, new) in [(old.app.port, new.app.port), (old.database.port, new.database.port)] {
        if old != new {
            port::ensure_free(new)?;
        }
    }

    let running = stop(paths)?;
    new.save(paths)?;
    if running {
        start_in_background(paths)?;
    }

    Ok(new)
}

pub fn status(paths: &Paths) -> Result<Status> {
    let config = Config::load(paths).ok();
    let running = control::ask(&control_file(paths), "status").is_ok();

    Ok(Status {
        supervisor: running,
        database_installed: is_installed(paths),
        database: running
            && config.as_ref().is_some_and(|config| match config.external() {
                // Only the supervisor knows, because it logs in now and then...
                Some(_) => control::ask(&control_file(paths), "database").is_ok(),
                None => mysql::answers(config.database.port),
            }),
        application: running && config.as_ref().is_some_and(|config| server::answers(config.app.port)),
        workers: running && control::ask(&control_file(paths), "workers").is_ok(),
    })
}

/// Close the panel and stop everything, so that the program files can be removed.
pub fn quit(paths: &Paths) -> Result<()> {
    if control::ask(&panel_control_file(paths), "quit").is_ok() {
        let closed = (0..1800).any(|_| {
            sleep(Duration::from_millis(100));
            lock_file(&panel_lock_file(paths)).is_ok_and(|lock| lock.is_some())
        });
        if !closed {
            return fail("The panel has not closed after three minutes.");
        }
    }

    stop(paths).map(drop)
}

/// A link for choosing a new password, for users who forgot theirs.
pub fn password_link(paths: &Paths, email: &str) -> Result<String> {
    if !status(paths)?.application {
        return known("Start JournalDock first.", []);
    }

    server::password_link(paths, &Config::load(paths)?, email)
}

/// Stop everything if it runs, and start it with the current settings.
pub fn restart(paths: &Paths) -> Result<Config> {
    // Find a mistake in the settings while the site still runs...
    Config::load(paths)?;
    Secrets::load(paths)?;
    stop(paths)?;

    start_in_background(paths)
}

/// Ask the running supervisor to stop, and wait until it has.
pub fn stop(paths: &Paths) -> Result<bool> {
    if control::ask(&control_file(paths), "stop").is_err() {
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

pub fn create_folders(paths: &Paths) -> Result<()> {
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
pub(crate) fn lock(paths: &Paths) -> Result<File> {
    lock_file(&paths.run().join("lock"))?.map_or_else(|| fail("JournalDock is already running from this folder."), Ok)
}

/// Lock a file until the returned handle is dropped, unless another program holds it.
pub fn lock_file(file: &Path) -> Result<Option<File>> {
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(file)
        .context("The data folder cannot be written")?;

    Ok(file.try_lock().is_ok().then_some(file))
}

pub fn panel_control_file(paths: &Paths) -> PathBuf {
    paths.run().join("panel.json")
}

pub fn panel_lock_file(paths: &Paths) -> PathBuf {
    paths.run().join("panel.lock")
}

fn control_file(paths: &Paths) -> PathBuf {
    paths.run().join("control.json")
}

fn failure_file(paths: &Paths) -> PathBuf {
    paths.run().join("failure.json")
}
