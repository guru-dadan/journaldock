use std::path::PathBuf;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::config::{Config, Secrets};
use crate::mysql::Place;
use crate::paths::Paths;
use crate::process::{Process, background};
use crate::{Context, Result, known, logged, port, supervisor};

const START_LIMIT: Duration = Duration::from_secs(60);
/// The exit status of `password:link` when nobody has the email address.
const NO_SUCH_USER: i32 = 3;
const STOP_LIMIT: Duration = Duration::from_secs(30);

pub fn migrate(paths: &Paths, config: &Config, secrets: &Secrets) -> Result<()> {
    let log = paths.logs().join("migrate.log");
    let output = command(paths, config, secrets)
        .args(["migrate", "--force"])
        .output()
        .at("{} cannot be started.", program(paths))?;
    std::fs::write(&log, [output.stdout, output.stderr].concat()).at("{} cannot be written.", &log)?;

    if output.status.success() {
        return Ok(());
    }

    logged(
        "The tables of the database cannot be prepared. Look in {} for the reason.",
        &log,
    )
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
    logged(
        "The application did not start. Start it once more, or look in {} for the reason.",
        &log,
    )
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

/// Run the application for a moment on a port that nobody knows, and look at its pages.
pub(crate) fn try_out(paths: &Paths, config: &Config, secrets: &Secrets) -> Result<()> {
    let config = config.with(Some(port::any()?), None, None)?;
    let server = start(paths, &config, secrets)?;
    let result = look_around(&config);
    stop(vec![server]);

    result.or_else(|reason| {
        supervisor::log(paths, &format!("The pages do not work: {reason}"));
        logged(
            "The pages of the website do not work. Look in the folder {} for the reason.",
            &paths.logs(),
        )
    })
}

fn look_around(config: &Config) -> std::result::Result<(), String> {
    let get = |path: &str| -> std::result::Result<String, String> {
        ureq::get(format!("http://127.0.0.1:{}{path}", config.app.port))
            .header("Host", format!("localhost:{}", config.app.port))
            .config()
            .timeout_global(Some(Duration::from_secs(30)))
            .build()
            .call()
            .and_then(|mut response| response.body_mut().read_to_string())
            .map_err(|error| format!("{path}: {error}"))
    };

    get("/")?;
    let page = get("/login")?;
    // Without these files the page stays empty, although the server says that all is well...
    let files: Vec<_> = page
        .split('"')
        .filter_map(|text| text.find("/build/").map(|start| &text[start..]))
        .filter(|file| file.ends_with(".js") || file.ends_with(".css"))
        .collect();
    if files.is_empty() {
        return Err("/login has no scripts".into());
    }
    for file in files {
        if get(file)?.is_empty() {
            return Err(format!("{file} is empty"));
        }
    }

    Ok(())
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
        .at("{} cannot be started.", program(paths))?;
    if !output.status.success() {
        return without_link(paths, &output.stderr);
    }

    let link = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    Ok(if link.is_empty() { url(config) } else { link })
}

fn without_link(paths: &Paths, reason: &[u8]) -> Result<String> {
    supervisor::log(paths, String::from_utf8_lossy(reason).trim());

    logged(
        "The link cannot be made. Try again, or look in {} for the reason.",
        &supervisor::log_file(paths),
    )
}

/// A link that lets the user with this email address choose a new password.
pub fn password_link(paths: &Paths, config: &Config, email: &str) -> Result<String> {
    let email = email.trim();
    let output = command(paths, config, &Secrets::load(paths)?)
        .args(["password:link", "--", email])
        .output()
        .at("{} cannot be started.", program(paths))?;

    match output.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned()),
        Some(NO_SUCH_USER) => known("No user has the email address {}.", [email.to_owned()]),
        _ => without_link(paths, &output.stderr),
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
        .env("DATABASE_URL", Place::current(paths, config, secrets).url())
        .env("SESSION_DRIVER", "database")
        .env("CACHE_STORE", "database")
        .env("QUEUE_CONNECTION", "database")
        .env("FILESYSTEM_DISK", "private")
        .env("JOURNALDOCK_FILES", paths.files())
        .env("INERTIA_SSR", "false");

    command
}
