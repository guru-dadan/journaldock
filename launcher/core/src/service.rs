//! The systemd service that starts JournalDock together with a Linux server.
//!
//! Only root can control systemd, while JournalDock itself must never run as root. So the command
//! that is started with sudo talks to systemd, and does everything else as the service's user.

use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread::sleep;
use std::time::Duration;

use crate::paths::Paths;
use crate::{Context, Error, Result, known, supervisor};

const NAME: &str = "journaldock.service";
const UNIT: &str = "/etc/systemd/system/journaldock.service";
/// The system user for installations that root made without sudo.
const SYSTEM_USER: &str = "journaldock";
const HOME_MARK: &str = "# Folder: ";

/// Set for commands that root runs as the service's user while the service is stopped.
const INTERNAL: &str = "JOURNALDOCK_INTERNAL";

/// The registered service, which may belong to another JournalDock folder.
#[derive(Debug, PartialEq, Eq)]
pub struct Service {
    pub user: String,
    pub home: PathBuf,
}

impl Service {
    pub fn find() -> Option<Self> {
        Self::parse(&fs::read_to_string(UNIT).ok()?)
    }

    fn parse(unit: &str) -> Option<Self> {
        let value = |name| unit.lines().find_map(|line| line.strip_prefix(name));

        Some(Self {
            user: value("User=")?.to_owned(),
            home: value(HOME_MARK)?.into(),
        })
    }

    pub fn belongs_to(&self, paths: &Paths) -> bool {
        self.home == paths.home
    }
}

pub fn is_root() -> bool {
    // SAFETY: this only reads a number and cannot fail.
    unsafe { libc::geteuid() == 0 }
}

/// Whether root runs this command on behalf of the service, and takes care of systemd itself.
pub fn is_internal() -> bool {
    std::env::var_os(INTERNAL).is_some()
}

/// Choose the user for the service, and make sure that this user can read the program and write the data.
pub fn prepare(paths: &Paths) -> Result<String> {
    if !Path::new("/run/systemd/system").exists() {
        return known(
            "This system does not use systemd, so JournalDock cannot be registered as a service.",
            [],
        );
    }
    if paths.home.to_string_lossy().contains(['\n', '\r']) {
        return known("The name of the JournalDock folder cannot contain a line break.", []);
    }

    let service = Service::find();
    if let Some(service) = &service
        && !service.belongs_to(paths)
        && service.home.join("data").exists()
    {
        return known(
            "Another JournalDock is already registered as a service, in {}. Remove that one first with --remove-service.",
            [service.home.display().to_string()],
        );
    }

    let registered = service
        .filter(|service| service.belongs_to(paths))
        .map(|service| service.user);
    let owner = fs::metadata(paths.data()).ok().map(|data| data.uid());
    let user = choose_user(
        registered,
        owner.filter(|owner| *owner != 0).and_then(user_name),
        std::env::var("SUDO_USER").ok(),
    );
    if user == SYSTEM_USER && !succeeds(Command::new("id").arg(&user)) {
        execute(Command::new("useradd").args([
            "--system",
            "--user-group",
            "--no-create-home",
            "--home-dir",
            "/",
            "--shell",
            "/usr/sbin/nologin",
            SYSTEM_USER,
        ]))?;
    }

    let server = crate::server::program(paths);
    if !succeeds(as_user(&user, "test").arg("-x").arg(&server)) {
        return known(
            "The user {} cannot read the folder {}. Move it to a place such as /opt and try again.",
            [user, paths.home.display().to_string()],
        );
    }

    // Everything else stays as it is, so that the service cannot change its own program...
    for folder in [paths.data(), paths.mysql()] {
        fs::create_dir_all(&folder).at("{} cannot be created.", &folder)?;
        execute(
            Command::new("chown")
                .args(["--recursive", "--no-dereference", "--from=0", &format!("{user}:"), "--"])
                .arg(&folder),
        )?;
    }

    Ok(user)
}

/// The current user of the service, the owner of the data, the person who typed sudo, or a user of its own.
fn choose_user(registered: Option<String>, owner: Option<String>, sudo: Option<String>) -> String {
    [registered, owner, sudo]
        .into_iter()
        .flatten()
        .find(|user| !user.is_empty() && user != "root")
        .unwrap_or_else(|| SYSTEM_USER.into())
}

fn user_name(id: u32) -> Option<String> {
    let output = Command::new("id").args(["-nu", "--", &id.to_string()]).output().ok()?;

    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Write the service, and let it start with the computer from now on.
pub fn register(paths: &Paths, user: &str) -> Result<()> {
    fs::write(UNIT, unit(&paths.command, &paths.home, user)).at("{} cannot be written.", UNIT)?;
    systemctl(&["daemon-reload"])?;
    systemctl(&["enable", NAME])
}

/// Stop the service and forget about it. The program and its data stay.
pub fn remove() -> Result<()> {
    systemctl(&["disable", "--now", NAME])?;
    fs::remove_file(UNIT).at("{} cannot be deleted.", UNIT)?;

    systemctl(&["daemon-reload"])
}

fn unit(program: &Path, home: &Path, user: &str) -> String {
    format!(
        "# Written by JournalDock. Remove it with: journaldock --remove-service\n\
         {HOME_MARK}{}\n\
         [Unit]\n\
         Description=JournalDock\n\
         After=network.target\n\n\
         [Service]\n\
         User={user}\n\
         Environment={}\n\
         ExecStart={} --run\n\
         Restart=on-failure\n\
         RestartSec=10\n\
         # Only JournalDock itself is asked to stop, because it stops the database last.\n\
         KillMode=mixed\n\
         TimeoutStopSec=180\n\
         NoNewPrivileges=yes\n\
         ProtectSystem=full\n\n\
         [Install]\n\
         WantedBy=multi-user.target\n",
        home.display(),
        quote(&format!("JOURNALDOCK_HOME={}", home.display())),
        quote(&program.display().to_string()),
    )
}

/// Quote one word for a unit file. systemd doesn't replace `$` in the name of a program or in `Environment`.
fn quote(text: &str) -> String {
    let escaped = text.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%");

    format!("\"{escaped}\"")
}

pub fn is_active() -> bool {
    succeeds(Command::new("systemctl").args(["is-active", "--quiet", NAME]))
}

/// Start the service, and wait until the application answers.
pub fn start(paths: &Paths) -> Result<()> {
    supervisor::forget_failure(paths);
    // Forget earlier crashes, after which systemd may refuse to start it...
    let _ = systemctl(&["reset-failed", NAME]);
    systemctl(&["start", NAME])?;

    loop {
        if supervisor::status(paths)?.application {
            supervisor::wait_for_workers(paths);
            return Ok(());
        }
        if let Some(notice) = supervisor::last_failure(paths) {
            // It would only fail again every few seconds...
            stop()?;
            return Err(Error::Known(notice));
        }
        if succeeds(Command::new("systemctl").args(["is-failed", "--quiet", NAME])) {
            return known(
                "JournalDock did not start. Run this to see why: journalctl -u {}",
                [NAME.into()],
            );
        }
        sleep(Duration::from_millis(200));
    }
}

pub fn stop() -> Result<()> {
    systemctl(&["stop", NAME])
}

/// Run this program again as the service's user. `input` takes the place of the standard input.
pub fn run_as(paths: &Paths, user: &str, arguments: &[impl AsRef<OsStr>], input: Option<&str>) -> Result<ExitStatus> {
    let context = "JournalDock cannot be started as another user.";
    let mut child = as_user(user, &paths.command)
        .args(arguments)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::inherit()
        })
        .env("JOURNALDOCK_HOME", &paths.home)
        .env(INTERNAL, "1")
        .spawn()
        .context(context)?;
    if let (Some(input), Some(mut pipe)) = (input, child.stdin.take()) {
        // When it stopped already, its exit status says so...
        let _ = writeln!(pipe, "{input}");
    }

    child.wait().context(context)
}

fn as_user(user: &str, program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new("runuser");
    command.args(["-u", user, "--"]).arg(program);

    command
}

fn systemctl(arguments: &[&str]) -> Result<()> {
    execute(Command::new("systemctl").arg("--quiet").args(arguments))
}

fn execute(command: &mut Command) -> Result<()> {
    let name = command.get_program().to_string_lossy().into_owned();
    let output = command.output().at("{} cannot be started.", &name)?;
    if output.status.success() {
        return Ok(());
    }

    known(
        "{} failed: {}",
        [name, String::from_utf8_lossy(&output.stderr).trim().to_owned()],
    )
}

fn succeeds(command: &mut Command) -> bool {
    command
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unit_survives_unusual_folder_names() {
        let home = Path::new(r#"/opt/Jurnal 100% "é" $HOME \日本"#);
        let unit = unit(&home.join("journaldock"), home, "siti");

        assert!(
            unit.contains("ExecStart=\"/opt/Jurnal 100%% \\\"é\\\" $HOME \\\\日本/journaldock\" --run\n"),
            "{unit}"
        );
        assert!(unit.contains("Environment=\"JOURNALDOCK_HOME=/opt/Jurnal 100%% "));
        assert_eq!(
            Service::parse(&unit),
            Some(Service {
                user: "siti".into(),
                home: home.into(),
            })
        );
    }

    #[test]
    fn the_service_never_runs_as_root() {
        let name = |name: &str| Some(name.to_owned());

        assert_eq!(choose_user(None, None, name("siti")), "siti");
        assert_eq!(choose_user(None, name("budi"), name("siti")), "budi");
        assert_eq!(choose_user(name("ani"), name("budi"), name("siti")), "ani");
        assert_eq!(choose_user(None, None, None), SYSTEM_USER);
        assert_eq!(choose_user(None, name("root"), name("root")), SYSTEM_USER);
        assert_eq!(choose_user(None, None, name("")), SYSTEM_USER);
    }
}
