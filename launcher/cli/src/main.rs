use std::env;
use std::fs::{self, File};
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread::sleep;
use std::time::Duration;

use journaldock_launcher::config::Config;
use journaldock_launcher::paths::Paths;
use journaldock_launcher::process::{INTERRUPT_ARGUMENT, background};
use journaldock_launcher::{Error, Result, server, supervisor};

const HELP: &str = "JournalDock

  --install [--mysql-file BERKAS]   Pasang database dan siapkan data
  --start                           Jalankan di latar belakang
  --stop                            Hentikan
  --status                          Lihat status
  --run                             Jalankan sampai Ctrl+C ditekan
  --version                         Lihat versi";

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
        ("--version", 1) => {
            println!("JournalDock {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ("" | "--help", _) => {
            println!("{HELP}");
            Ok(())
        }
        _ => Err(Error::Message(format!("Perintah tidak dikenal.\n\n{HELP}"))),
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
    println!("Menyiapkan JournalDock...");
    let visible = std::io::stdout().is_terminal();
    let mut shown = 0;

    supervisor::install(&Paths::discover()?, package.as_deref(), &mut |done, total| {
        let percent = (done * 100).checked_div(total).unwrap_or(0);
        if visible && percent != shown {
            shown = percent;
            print!("\rMengunduh MySQL: {percent}%");
            let _ = std::io::stdout().flush();
        }
    })?;

    println!(
        "{}Selesai. Jalankan `journaldock --start`.",
        if shown > 0 { "\n" } else { "" }
    );
    Ok(())
}

fn run() -> Result<()> {
    supervisor::run(&Paths::discover()?, |config| {
        println!("JournalDock berjalan di {}", server::url(config))
    })
}

fn start() -> Result<()> {
    let paths = Paths::discover()?;
    if supervisor::status(&paths)?.supervisor {
        println!("JournalDock sudah berjalan di {}", server::url(&Config::load(&paths)?));
        return Ok(());
    }

    let io = |error: std::io::Error| Error::Message(format!("JournalDock tidak dapat dijalankan: {error}"));
    fs::create_dir_all(paths.logs()).map_err(io)?;
    let log = paths.logs().join("journaldock.log");
    let output = File::create(&log).map_err(io)?;
    let mut child = background(env::current_exe().map_err(io)?)
        .arg("--run")
        .stdout(output.try_clone().map_err(io)?)
        .stderr(output)
        .spawn()
        .map_err(io)?;

    loop {
        if child.try_wait().map_err(io)?.is_some() {
            return Err(Error::Message(
                fs::read_to_string(&log).unwrap_or_default().trim_end().to_string(),
            ));
        }
        if supervisor::status(&paths)?.application {
            println!("JournalDock berjalan di {}", server::url(&Config::load(&paths)?));
            return Ok(());
        }
        sleep(Duration::from_millis(200));
    }
}

fn stop() -> Result<()> {
    let stopped = supervisor::stop(&Paths::discover()?)?;
    println!(
        "{}",
        if stopped {
            "JournalDock dihentikan."
        } else {
            "JournalDock tidak berjalan."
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
    let word = |running| if running { "menyala" } else { "berhenti" };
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
        "belum dipasang"
    };
    println!(
        "Database  : {database}{}",
        port(config.as_ref().map(|config| config.database.port))
    );
    println!(
        "Aplikasi  : {}{}",
        word(status.application),
        port(config.as_ref().map(|config| config.app.port))
    );

    if status.database && status.application {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
