use std::env;
use std::ffi::OsString;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use journaldock_launcher::config::Config;
use journaldock_launcher::paths::Paths;
use journaldock_launcher::process::INTERRUPT_ARGUMENT;
use journaldock_launcher::{Error, Result, Step, server, supervisor};

const HELP: &str = "JournalDock

  --install [--mysql-file FILE]     Install the database and prepare the data
  --start                           Start in the background
  --stop                            Stop
  --status                          Show the status
  --set-port PORT                   Change the port of the application
  --set-db-port PORT                Change the port of the database
  --run                             Run until Ctrl+C is pressed
  --version                         Show the version";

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

    let result = match (first.as_str(), arguments.len()) {
        ("--install", 1) => install(None),
        ("--install", 3) if arguments[1] == "--mysql-file" => install(Some(PathBuf::from(&arguments[2]))),
        ("--start", 1) => start(),
        ("--stop", 1) => stop(),
        ("--status", 1) => return status(),
        ("--run", 1) => run(),
        ("--set-port", 2) => port(&arguments[1]).and_then(|port| set_ports(Some(port), None)),
        ("--set-db-port", 2) => port(&arguments[1]).and_then(|port| set_ports(None, Some(port))),
        ("--version", 1) => {
            println!("JournalDock {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ("" | "--help", _) => {
            println!("{HELP}");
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
    let visible = std::io::stdout().is_terminal();
    let mut shown = 0;

    supervisor::install(&Paths::discover()?, package.as_deref(), &mut |step| {
        if let Step::Downloading { done, total } = step {
            let percent = (done * 100).checked_div(total).unwrap_or(0);
            if visible && percent != shown {
                shown = percent;
                print!("\rDownloading MySQL: {percent}%");
                let _ = std::io::stdout().flush();
            }
        }
        true
    })?;

    println!("{}The database is ready.", if shown > 0 { "\n" } else { "" });
    Ok(())
}

fn run() -> Result<()> {
    supervisor::run(&Paths::discover()?, |config| {
        println!("JournalDock is running at {}", server::url(config))
    })
}

fn start() -> Result<()> {
    let paths = Paths::discover()?;
    if supervisor::status(&paths)?.supervisor {
        println!(
            "JournalDock is already running at {}",
            server::url(&Config::load(&paths)?)
        );
        return Ok(());
    }

    if !supervisor::is_installed(&paths) {
        if !std::io::stdin().is_terminal() {
            return Err(Error::Message(
                "The database is not installed yet. Use --install first.".into(),
            ));
        }
        print!("The database is not installed yet. Download MySQL from its official server now? [Y/n] ");
        let _ = std::io::stdout().flush();
        let mut answer = String::new();
        let _ = std::io::stdin().read_line(&mut answer);
        if !matches!(answer.trim().to_lowercase().as_str(), "" | "y" | "yes") {
            return Err(Error::Cancelled);
        }
        install(None)?;
    }

    let config = supervisor::start_in_background(&paths)?;
    println!("JournalDock is running at {}", server::url(&config));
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

    if status.database && status.application {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
