//! Changing to another version and back.

use std::ffi::OsString;
use std::io::IsTerminal;
use std::process::{Command, ExitCode};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use journaldock_launcher::paths::Paths;
use journaldock_launcher::release::{self, Offer};
use journaldock_launcher::update::{self, Direct, Site, Task};
use journaldock_launcher::{Error, Result, Step};

use crate::{ask, message, progress};

/// What can be asked of the user who owns the programs, when root only controls the service.
const PREPARE: &str = "prepare";
const INSTALL: &str = "install";
const BACK: &str = "back";
const RECOVER: &str = "recover";

/// Who replaces the programs, and how.
enum Way {
    /// This program, with something that runs the site and works on the data.
    Here(Box<dyn Site>),
    /// Another user, while root stops and starts the service.
    #[cfg(target_os = "linux")]
    As(String),
}

fn way(_paths: &Paths) -> Result<Way> {
    #[cfg(target_os = "linux")]
    {
        use journaldock_launcher::service::{self, Keeper, Managed, Service};

        let service = Service::find().filter(|service| service.belongs_to(_paths));
        if service::is_root()
            && let Some(service) = service
        {
            return match service::keeper(_paths, &service.user) {
                Keeper::Root => Ok(Way::Here(Box::new(Managed::new(service.user)))),
                Keeper::User => Ok(Way::As(service.user)),
                Keeper::Other => Err(message(format!(
                    "The programs must belong to root, in folders that only root can change, or to the user {}. Change the owner of the folder first.",
                    service.user
                ))),
            };
        }
    }

    Ok(Way::Here(Box::<Direct>::default()))
}

/// Print the steps, and stop at the next one that allows it after Ctrl+C.
fn steps() -> impl FnMut(Step) -> bool {
    let cancelled = Arc::new(AtomicBool::new(false));
    let signal = Arc::clone(&cancelled);
    update::on_interrupt(move || signal.store(true, Ordering::SeqCst));
    let mut show = progress();

    move |step| show(step) && !cancelled.load(Ordering::SeqCst)
}

fn confirm(question: &str, agreed: bool) -> Result<()> {
    if agreed {
        return Ok(());
    }
    if !std::io::stdin().is_terminal() {
        return Err(message("Add --yes to do this without a question."));
    }

    match ask(question)?.as_str() {
        "y" | "yes" => Ok(()),
        _ => Err(Error::Cancelled),
    }
}

pub fn check() -> Result<()> {
    find().map(drop)
}

fn find() -> Result<Option<Offer>> {
    let offer = release::check()?;
    match &offer {
        Some(offer) => println!(
            "JournalDock {} is available. What is new: {}",
            offer.version,
            release::notes(&offer.version)
        ),
        None => println!("JournalDock {} is the newest version.", env!("CARGO_PKG_VERSION")),
    }

    Ok(offer)
}

pub fn update(agreed: bool) -> Result<()> {
    let paths = Paths::discover()?;
    let way = way(&paths)?;
    let Some(offer) = find()? else {
        return Ok(());
    };
    confirm(
        "The site is not available for a few minutes, and the data is saved first. Update now? [y/N]",
        agreed,
    )?;

    match way {
        Way::Here(mut site) => {
            let mut steps = steps();
            update::prepare(&paths, &offer, &mut steps)?;
            let version = update::install(&paths, &mut *site, &mut steps)?;
            println!("JournalDock is now version {version}.");
            site.start(&paths)
        }
        #[cfg(target_os = "linux")]
        Way::As(user) => {
            as_user(&paths, &user, PREPARE)?;
            while_stopped(&paths, &user, INSTALL)
        }
    }
}

pub fn go_back(agreed: bool) -> Result<()> {
    let paths = Paths::discover()?;
    let way = way(&paths)?;
    let Some(previous) = update::previous(&paths) else {
        return Err(message("There is no earlier version to go back to."));
    };
    println!(
        "This brings back version {} with the data from {}. Later changes are only kept in a backup that is made first.",
        previous.version, previous.time
    );
    confirm("Go back to that version? [y/N]", agreed)?;

    match way {
        Way::Here(mut site) => {
            let version = update::go_back(&paths, &mut *site, &mut steps())?;
            println!("JournalDock is now version {version}.");
            site.start(&paths)
        }
        #[cfg(target_os = "linux")]
        Way::As(user) => while_stopped(&paths, &user, BACK),
    }
}

#[cfg(target_os = "linux")]
fn while_stopped(paths: &Paths, user: &str, action: &str) -> Result<()> {
    use journaldock_launcher::service;

    update::on_interrupt(|| ());
    let active = service::is_active();
    if active {
        service::stop()?;
    }
    let result = as_user(paths, user, action);
    if active {
        service::start(paths)?;
    }

    result
}

/// Let the owner of the programs do something, who explains a failure as well.
#[cfg(target_os = "linux")]
fn as_user(paths: &Paths, user: &str, action: &str) -> Result<()> {
    let status = journaldock_launcher::service::run_as(paths, user, &[update::ARGUMENT, action], None)?;

    match status.success() {
        true => Ok(()),
        false => Err(message("The version has not changed.")),
    }
}

/// The hidden commands with which JournalDock calls itself, or another version.
pub fn internal(words: &[&str]) -> ExitCode {
    let result = Paths::discover().and_then(|paths| match words {
        [PREPARE] => match release::check()? {
            Some(offer) => update::prepare(&paths, &offer, &mut steps()),
            None => Err(message("There is no newer version.")),
        },
        [INSTALL] => update::install(&paths, &mut Direct::default(), &mut steps())
            .map(|version| println!("JournalDock is now version {version}.")),
        [BACK] => update::go_back(&paths, &mut Direct::default(), &mut steps())
            .map(|version| println!("JournalDock is now version {version}.")),
        [RECOVER] => recover(&paths).map(drop),
        _ => match Task::from_words(words) {
            Some(task) => {
                // Half of this helps nobody, so Ctrl+C has to wait...
                update::on_interrupt(|| ());
                task.run(&paths, &mut progress())
            }
            None => Err(message("Unknown command.")),
        },
    });

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // The program that asked for a task explains the failure itself...
            if Task::from_words(words).is_none() {
                eprintln!("{error}");
            }
            ExitCode::FAILURE
        }
    }
}

/// Undo an interrupted change. Returns whether the programs changed.
fn recover(paths: &Paths) -> Result<bool> {
    if !update::is_pending(paths) {
        return Ok(false);
    }
    update::on_interrupt(|| ());

    match way(paths)? {
        Way::Here(mut site) => {
            let notice = update::recover(paths, &mut *site, &mut progress())?;
            if let Some(notice) = &notice {
                println!("{notice}");
            }
            Ok(notice.is_some())
        }
        #[cfg(target_os = "linux")]
        Way::As(user) => as_user(paths, &user, RECOVER).map(|()| true),
    }
}

/// Undo an interrupted change before anything else happens, and then let the version that is
/// installed now handle the command.
pub fn before(arguments: &[OsString]) -> Result<Option<ExitCode>> {
    let paths = Paths::discover()?;
    if !update::is_pending(&paths) || !recover(&paths)? {
        return Ok(None);
    }

    let mut command = Command::new(&paths.command);
    command.args(arguments);
    let failed = |error: std::io::Error| message(format!("{}: {error}", paths.command.display()));
    // systemd keeps an eye on this process, so it must stay the same one...
    #[cfg(unix)]
    return Err(failed(std::os::unix::process::CommandExt::exec(&mut command)));
    // Otherwise the site would hold on to the output of this command, and who reads that waits forever...
    #[cfg(windows)]
    journaldock_launcher::process::keep_output_to_ourselves();
    #[cfg(not(unix))]
    command
        .status()
        .map(|status| {
            Some(if status.success() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        })
        .map_err(failed)
}
