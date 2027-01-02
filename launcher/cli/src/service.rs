//! Commands on a system with systemd, where JournalDock may be registered as a service.

use std::ffi::OsString;
use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;

use journaldock_launcher::paths::Paths;
use journaldock_launcher::service::{self, Service};
use journaldock_launcher::{Error, Result, supervisor, update};

use crate::message;

/// Prints where the site is, and the setup link. Root lets the service's user do this.
pub const SHOW_ADDRESS: &str = "--internal-show-address";

/// Commands that stop or start JournalDock on the way.
const STOPPING: [&str; 9] = [
    "--start",
    "--stop",
    "--quit",
    "--restart",
    "--set-port",
    "--set-db-port",
    "--set-memory",
    "--restore",
    "--rollback",
];

fn stops(command: &str, arguments: &[OsString]) -> bool {
    let moves = arguments
        .get(1)
        .is_some_and(|action| action == "use-server" || action == "use-bundled");

    let updates = command == "--update" && !arguments.iter().any(|argument| argument == "--check");

    STOPPING.contains(&command) || command == "--database" && moves || updates
}

/// Ask for sudo when a command or an interrupted update needs it.
pub fn ensure_allowed(command: &str, arguments: &[OsString]) -> Result<()> {
    if service::is_root() || service::is_internal() || command == "--run" {
        return Ok(());
    }

    let paths = Paths::discover()?;
    let registered = Service::find().is_some_and(|service| service.belongs_to(&paths));
    if command == "--remove-service" || registered && (stops(command, arguments) || update::is_pending(&paths)) {
        return Err(needs_sudo(&paths, arguments));
    }

    Ok(())
}

/// Handle a command that concerns the service. Returns nothing when it should run as usual.
pub fn handle(command: &str, arguments: &[OsString]) -> Result<Option<ExitCode>> {
    if !service::is_root() || service::is_internal() || matches!(command, "" | "--help" | "--version" | "--run") {
        return Ok(None);
    }

    let paths = Paths::discover()?;
    let service = Service::find().filter(|service| service.belongs_to(&paths));

    match (command, service) {
        ("--install", _) => install(&paths, arguments).map(Some),
        ("--remove-service", Some(_)) => {
            service::remove()?;
            println!("The service has been removed. The program and its data are still here.");
            Ok(Some(ExitCode::SUCCESS))
        }
        ("--remove-service", None) => Err(message("JournalDock is not registered as a service.")),
        (_, None) => Err(message(
            "JournalDock does not run as root. Register it as a service with --install, or use this command without sudo.",
        )),
        // These only work on the data as the service's user...
        ("--update" | "--rollback", Some(_)) => Ok(None),
        ("--start", Some(service)) => start(&paths, &service.user).map(Some),
        ("--stop" | "--quit", Some(_)) => {
            service::stop()?;
            println!("JournalDock stopped.");
            Ok(Some(ExitCode::SUCCESS))
        }
        ("--restart", Some(service)) => {
            // Find a mistake in the settings while the site still runs...
            if run_as(&paths, &service.user, &["--check-config".into()])? != ExitCode::SUCCESS {
                return Ok(Some(ExitCode::FAILURE));
            }
            service::stop()?;
            start(&paths, &service.user).map(Some)
        }
        (command, Some(service)) if stops(command, arguments) => {
            while_stopped(&paths, &service.user, command, arguments).map(Some)
        }
        (_, Some(service)) => run_as(&paths, &service.user, arguments).map(Some),
    }
}

fn install(paths: &Paths, arguments: &[OsString]) -> Result<ExitCode> {
    let user = service::prepare(paths)?;
    if service::is_active() {
        service::stop()?;
    } else if supervisor::status(paths)?.supervisor {
        // It was started by hand, and the service takes over from here...
        supervisor::stop(paths)?;
    }

    if run_as(paths, &user, arguments)? != ExitCode::SUCCESS {
        return Ok(ExitCode::FAILURE);
    }
    service::register(paths, &user)?;
    println!("JournalDock is registered as a service of the user {user}, and starts with the computer.");

    start(paths, &user)
}

fn start(paths: &Paths, user: &str) -> Result<ExitCode> {
    service::start(paths)?;

    run_as(paths, user, &[SHOW_ADDRESS.into()])
}

/// Do something that needs JournalDock to be stopped, and start it again even when that fails.
fn while_stopped(paths: &Paths, user: &str, command: &str, arguments: &[OsString]) -> Result<ExitCode> {
    let mut arguments = arguments.to_vec();
    let mut password = None;
    if command == "--restore" {
        let agreed = arguments.iter().any(|argument| argument == "--yes");
        crate::confirm_restore(agreed)?;
        if !agreed {
            arguments.push("--yes".into());
        }
        // A wrong password is no reason to stop the site...
        password = crate::unlock(Path::new(&arguments[1]))?;
    }

    let active = service::is_active();
    if active {
        service::stop()?;
    }
    let result = run_with(paths, user, &arguments, password.as_deref());
    if active {
        service::start(paths)?;
    }

    result
}

fn run_as(paths: &Paths, user: &str, arguments: &[OsString]) -> Result<ExitCode> {
    run_with(paths, user, arguments, None)
}

fn run_with(paths: &Paths, user: &str, arguments: &[OsString], input: Option<&str>) -> Result<ExitCode> {
    let status = service::run_as(paths, user, arguments, input)?;

    Ok(if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn needs_sudo(paths: &Paths, arguments: &[OsString]) -> Error {
    let arguments: Vec<_> = arguments.iter().map(|argument| argument.to_string_lossy()).collect();

    message(format!(
        "JournalDock runs as a service, so this needs sudo:\nsudo '{}' {}",
        paths.command.display(),
        arguments.join(" ")
    ))
}

/// Tell how to register the service, after an installation without sudo.
pub fn show_hint() {
    if !service::is_internal() && Service::find().is_none() && std::io::stdout().is_terminal() {
        println!("To let JournalDock start with the computer, run this command again with sudo.");
    }
}
