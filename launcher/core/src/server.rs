use std::path::PathBuf;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::config::{Config, Secrets};
use crate::mysql::DATABASE;
use crate::paths::Paths;
use crate::process::{Process, background};
use crate::{Context, Result, fail, known};

const START_LIMIT: Duration = Duration::from_secs(60);
/// The exit status of `password:link` when nobody has the email address.
const NO_SUCH_USER: i32 = 3;
const STOP_LIMIT: Duration = Duration::from_secs(30);

pub fn migrate(paths: &Paths, config: &Config, secrets: &Secrets) -> Result<()> {
    let log = paths.logs().join("migrate.log");
    let output = command(paths, config, secrets)
        .args(["migrate", "--force"])
        .output()
        .context("The JournalDock server cannot be started")?;
    std::fs::write(&log, [output.stdout, output.stderr].concat()).context("The migration log cannot be written")?;

    if output.status.success() {
        return Ok(());
    }

    fail(format!(
        "The database tables cannot be prepared. See {}.",
        log.display()
    ))
}

pub fn start(paths: &Paths, config: &Config, secrets: &Secrets) -> Result<Process> {
    let log = paths.logs().join("server.log");
    let mut server = Process::start("The application", &mut command(paths, config, secrets), &log)?;
    let end = Instant::now() + START_LIMIT;

    while Instant::now() < end && server.exited().is_none() {
        if answers(config.app.port) {
            return Ok(server);
        }
        sleep(Duration::from_millis(100));
    }

    server.kill();
    fail(format!("The application did not start. See {}.", log.display()))
}

pub fn start_worker(
    paths: &Paths,
    config: &Config,
    secrets: &Secrets,
    name: &'static str,
    task: &str,
) -> Result<Process> {
    Process::start(
        name,
        command(paths, config, secrets).arg(task),
        &paths.logs().join("worker.log"),
    )
}

/// Ask every program to finish its work, and only kill those that stop responding.
pub fn stop(mut programs: Vec<Process>) {
    programs.retain_mut(|program| program.exited().is_none());
    programs.iter().for_each(Process::interrupt);

    let end = Instant::now() + STOP_LIMIT;
    for program in &mut programs {
        if !program.wait(end.saturating_duration_since(Instant::now())) {
            eprintln!("{} did not respond and was killed.", program.name);
            program.kill();
        }
    }
}

/// Whether the application itself reports that it is running.
pub fn answers(port: u16) -> bool {
    ureq::get(format!("http://127.0.0.1:{port}/up"))
        .header("Host", format!("localhost:{port}"))
        .config()
        .timeout_global(Some(Duration::from_secs(3)))
        .build()
        .call()
        .is_ok()
}

pub fn url(config: &Config) -> String {
    format!("http://localhost:{}", config.app.port)
}

/// The address to open in the browser: the setup until it is done, and the site after that.
pub fn address_to_open(paths: &Paths, config: &Config) -> Result<String> {
    let output = command(paths, config, &Secrets::load(paths)?)
        .arg("setup:link")
        .output()
        .context("The JournalDock server cannot be started")?;
    if !output.status.success() {
        return fail(format!(
            "The setup link cannot be made. {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let link = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    Ok(if link.is_empty() { url(config) } else { link })
}

/// A link that lets the user with this email address choose a new password.
pub fn password_link(paths: &Paths, config: &Config, email: &str) -> Result<String> {
    let email = email.trim();
    let output = command(paths, config, &Secrets::load(paths)?)
        .args(["password:link", "--", email])
        .output()
        .context("The JournalDock server cannot be started")?;

    match output.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned()),
        Some(NO_SUCH_USER) => known("No user has the email address {}.", [email.to_owned()]),
        _ => fail(format!(
            "The link cannot be made. {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )),
    }
}

pub fn program(paths: &Paths) -> PathBuf {
    paths
        .app
        .join(format!("journaldock-server{}", std::env::consts::EXE_SUFFIX))
}

fn command(paths: &Paths, config: &Config, secrets: &Secrets) -> Command {
    let mut command = background(program(paths));
    command
        .current_dir(&paths.app)
        .env("APP_BASE_PATH", &paths.app)
        .env("APP_ENV", "production")
        .env("APP_DEBUG", "false")
        .env("APP_KEY", &secrets.app_key)
        .env("APP_NAME", "JournalDock")
        .env("APP_URL", url(config))
        .env("SERVER_HOST", "127.0.0.1")
        .env("SERVER_PORT", config.app.port.to_string())
        .env("LOG_CHANNEL", "stderr")
        .env("DB_CONNECTION", "mysql")
        .env(
            "DATABASE_URL",
            format!(
                "mysql://{DATABASE}:{}@127.0.0.1:{}/{DATABASE}",
                secrets.database_password, config.database.port
            ),
        )
        .env("SESSION_DRIVER", "database")
        .env("CACHE_STORE", "database")
        .env("QUEUE_CONNECTION", "database")
        .env("FILESYSTEM_DISK", "private")
        .env("JOURNALDOCK_FILES", paths.files())
        .env("INERTIA_SSR", "false");

    command
}
