#[cfg(target_os = "linux")]
mod service;

use std::env;
use std::ffi::OsString;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use journaldock_launcher::config::{Config, Secrets};
use journaldock_launcher::paths::Paths;
use journaldock_launcher::process::INTERRUPT_ARGUMENT;
use journaldock_launcher::{Error, Result, Step, server, supervisor};

const HELP: &str = "JournalDock

  --install [--mysql-file FILE]     Install the database and prepare the data
  --start                           Start in the background
  --stop                            Stop
  --restart                         Stop and start again, for example after changing the settings
  --quit                            Stop, and close the panel too
  --status                          Show the status
  --check-config                    Check the configuration files
  --set-port PORT                   Change the port of the application
  --set-db-port PORT                Change the port of the database
  --backup [FILE]                   Save the database, files, and settings in one ZIP file
  --restore FILE [--yes]            Replace all data with a backup
  --reset-password EMAIL            Show a link for choosing a new password
  --run                             Run until Ctrl+C is pressed
  --version                         Show the version";

#[cfg(target_os = "linux")]
const SERVICE_HELP: &str = "
  sudo journaldock --install        Also start JournalDock with the computer
  sudo journaldock --remove-service Undo that, and keep the program and its data";

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let first = arguments
        .first()
        .map(|argument| argument.to_string_lossy().into_owned())
        .unwrap_or_default();

    #[cfg(windows)]
    if first == INTERRUPT_ARGUMENT {
        let process = arguments.get(1).and_then(|process| process.to_str()?.parse().ok());
        let sent = process.is_some_and(journaldock_launcher::process::send_ctrl_c);
        return if sent { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    }
    #[cfg(not(windows))]
    let _ = INTERRUPT_ARGUMENT;

    #[cfg(target_os = "linux")]
    match service::handle(&first, &arguments) {
        Ok(None) => {}
        Ok(Some(code)) => return code,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    }

    let result = match (first.as_str(), arguments.len()) {
        ("--install", 1) => install(None),
        ("--install", 3) if arguments[1] == "--mysql-file" => install(Some(PathBuf::from(&arguments[2]))),
        ("--start", 1) => start(),
        ("--stop", 1) => stop(),
        ("--restart", 1) => restart(),
        ("--check-config", 1) => check_config(),
        #[cfg(target_os = "linux")]
        (service::SHOW_ADDRESS, 1) => Paths::discover().and_then(|paths| {
            let config = Config::load(&paths)?;
            println!("JournalDock is running at {}", server::url(&config));
            show_setup(&paths, &config)
        }),
        ("--quit", 1) => Paths::discover().and_then(|paths| supervisor::quit(&paths)),
        ("--status", 1) => return status(),
        ("--run", 1) => run(),
        ("--set-port", 2) => port(&arguments[1]).and_then(|port| set_ports(Some(port), None)),
        ("--set-db-port", 2) => port(&arguments[1]).and_then(|port| set_ports(None, Some(port))),
        ("--backup", 1) => back_up(None),
        ("--backup", 2) => back_up(Some(Path::new(&arguments[1]))),
        ("--restore", 2) => restore(Path::new(&arguments[1]), false),
        ("--restore", 3) if arguments[2] == "--yes" => restore(Path::new(&arguments[1]), true),
        ("--reset-password", 2) => reset_password(&arguments[1]),
        ("--version", 1) => {
            println!("JournalDock {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ("" | "--help", _) => {
            println!("{HELP}");
            #[cfg(target_os = "linux")]
            println!("{SERVICE_HELP}");
            Ok(())
        }
        _ => Err(Error::Message(format!("Unknown command.\n\n{HELP}"))),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn install(package: Option<PathBuf>) -> Result<()> {
    println!("Preparing JournalDock...");
    supervisor::install(&Paths::discover()?, package.as_deref(), &mut progress())?;

    println!("The database is ready.");
    #[cfg(target_os = "linux")]
    service::show_hint();
    Ok(())
}

/// Print each step once, with a percentage when someone is watching.
fn progress() -> impl FnMut(Step) -> bool {
    let visible = std::io::stdout().is_terminal();
    let mut shown = (String::new(), 0);

    move |step| {
        let text = step.to_string();
        let percent = step.percent().unwrap_or(0);
        if text != shown.0 {
            println!("{text}");
        }
        if visible && percent > 0 && percent < 100 && (text != shown.0 || percent != shown.1) {
            print!("\r{percent}%\r");
            let _ = std::io::stdout().flush();
        }
        shown = (text, percent);

        true
    }
}

fn back_up(target: Option<&Path>) -> Result<()> {
    let file = supervisor::back_up(&Paths::discover()?, target, &mut progress())?;
    println!("The backup is {}", file.display());
    println!("It holds secret keys and the identities of reviewers, so keep it somewhere safe.");
    Ok(())
}

/// Ask before all data is replaced, unless the user agreed already.
fn confirm_restore(agreed: bool) -> Result<()> {
    if !agreed {
        if !std::io::stdin().is_terminal() {
            return Err(Error::Message("Add --yes to replace all current data.".into()));
        }
        if !matches!(
            ask("This replaces all current data, which is backed up first. Continue? [y/N]")?.as_str(),
            "y" | "yes"
        ) {
            return Err(Error::Cancelled);
        }
    }

    Ok(())
}

fn restore(file: &Path, agreed: bool) -> Result<()> {
    confirm_restore(agreed)?;

    let before = supervisor::restore(&Paths::discover()?, file, &mut progress())?;
    println!("The backup has been restored.");
    if let Some(before) = before {
        println!("The data from before is in {}", before.display());
    }
    Ok(())
}

fn ask(question: &str) -> Result<String> {
    print!("{question} ");
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    std::io::stdin()
        .read_line(&mut answer)
        .map_err(|error| Error::Message(error.to_string()))?;

    Ok(answer.trim().to_lowercase())
}

fn run() -> Result<()> {
    supervisor::run(&Paths::discover()?, |config| {
        println!("JournalDock is running at {}", server::url(config))
    })
}

fn start() -> Result<()> {
    let paths = Paths::discover()?;
    if supervisor::status(&paths)?.supervisor {
        let config = Config::load(&paths)?;
        println!("JournalDock is already running at {}", server::url(&config));
        return show_setup(&paths, &config);
    }

    if !supervisor::is_installed(&paths) {
        if !std::io::stdin().is_terminal() {
            return Err(Error::Message(
                "The database is not installed yet. Use --install first.".into(),
            ));
        }
        if !matches!(
            ask("The database is not installed yet. Download MySQL from its official server now? [Y/n]")?.as_str(),
            "" | "y" | "yes"
        ) {
            return Err(Error::Cancelled);
        }
        install(None)?;
    }

    let config = supervisor::start_in_background(&paths)?;
    println!("JournalDock is running at {}", server::url(&config));
    show_setup(&paths, &config)
}

fn restart() -> Result<()> {
    let paths = Paths::discover()?;
    let config = supervisor::restart(&paths)?;
    println!("JournalDock is running at {}", server::url(&config));
    show_setup(&paths, &config)
}

fn check_config() -> Result<()> {
    let paths = Paths::discover()?;
    Config::load(&paths)?;
    Secrets::load(&paths)?;
    println!("The configuration is correct.");
    Ok(())
}

fn show_setup(paths: &Paths, config: &Config) -> Result<()> {
    let address = server::address_to_open(paths, config)?;
    if address != server::url(config) {
        println!("To set it up, open this link within 30 minutes:\n{address}");
    }
    Ok(())
}

fn reset_password(email: &OsString) -> Result<()> {
    let link = supervisor::password_link(&Paths::discover()?, &email.to_string_lossy())?;
    println!("This link changes the password once, within 30 minutes. Only give it to that user:\n{link}");
    Ok(())
}

fn port(text: &OsString) -> Result<u16> {
    text.to_str()
        .and_then(|text| text.parse().ok())
        .ok_or_else(|| Error::Message("A port is a number from 1 to 65535.".into()))
}

fn set_ports(app: Option<u16>, database: Option<u16>) -> Result<()> {
    let config = supervisor::set_ports(&Paths::discover()?, app, database)?;
    println!(
        "The application uses port {} and the database port {}.",
        config.app.port, config.database.port
    );
    Ok(())
}

fn stop() -> Result<()> {
    let stopped = supervisor::stop(&Paths::discover()?)?;
    println!(
        "{}",
        if stopped {
            "JournalDock stopped."
        } else {
            "JournalDock is not running."
        }
    );

    Ok(())
}

fn status() -> ExitCode {
    let paths = match Paths::discover() {
        Ok(paths) => paths,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let Ok(status) = supervisor::status(&paths) else {
        return ExitCode::FAILURE;
    };
    let word = |running| if running { "running" } else { "stopped" };
    let port = |port: Option<u16>| port.map(|port| format!(" (port {port})")).unwrap_or_default();
    let config = Config::load(&paths);
    if let Err(error) = &config
        && status.database_installed
    {
        eprintln!("{error}");
    }
    let config = config.ok();

    let database = if status.database_installed {
        word(status.database)
    } else {
        "not installed"
    };
    println!(
        "Database    : {database}{}",
        port(config.as_ref().map(|config| config.database.port))
    );
    println!(
        "Application : {}{}",
        word(status.application),
        port(config.as_ref().map(|config| config.app.port))
    );
    println!("Workers     : {}", word(status.workers));

    if status.all_running() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
