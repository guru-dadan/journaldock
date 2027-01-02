//! Changes to another version and back. Until the other version has proven that it works, every
//! failure and every interruption ends with the version and the data from before.
//!
//! Two versions of JournalDock work together here, so the record, the tasks, and the folders must
//! keep their meaning in later versions.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::thread::sleep;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::config::{self, Config, Secrets};
use crate::mysql::{self, Place, remove_folder};
use crate::paths::Paths;
use crate::process::{Process, background};
use crate::programs::{self, Exchange};
use crate::release::Offer;
use crate::{
    Context, Error, Notice, Report, Result, Step, backup, disk, download, external, known, logged, release, server,
    step, supervisor,
};

/// Hidden CLI argument for the tasks below.
pub const ARGUMENT: &str = "--internal-update";
/// Tells a new panel that it takes the place of the one before the update.
pub const AFTER_ARGUMENT: &str = "--internal-after-update";
const FORMAT: u32 = 1;
const SETTINGS: [&str; 2] = ["journaldock.toml", "secrets.toml"];

/// How far a change came. It is undone unless it is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Stage {
    Started,
    Replacing,
    Done,
}

/// The record of a change, which outlives a power failure.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Change {
    format: u32,
    stage: Stage,
    from: String,
    to: String,
    /// Whether this goes back to the version from before an update.
    back: bool,
    /// Folders in the update folder: where the other version comes from, and where the current one goes.
    source: String,
    aside: String,
    /// The backup of the current data, which is in the folder with backups.
    backup: String,
    time: String,
    exchange: Exchange,
}

/// The version from before the last update, which the user can go back to.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Previous {
    pub version: String,
    /// When the update was, and so how old the data of that version is.
    pub time: String,
    folder: String,
    backup: String,
}

/// A downloaded version that waits to be used.
#[derive(Serialize, Deserialize)]
struct Ready {
    version: String,
}

/// Work on the data, which a service does as another user than the one that replaces the programs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Task {
    /// Save the data before a change, in a backup with this name and in a copy.
    Save(String),
    /// Let this version use the data and try it, after putting this backup back if there is one.
    Try(String, Option<String>),
    /// Put the data from before the change back.
    Undo,
    /// Remove what is only needed for that, and this backup from before an earlier update.
    Forget(Option<String>),
}

impl Task {
    pub fn arguments(&self) -> Vec<String> {
        let words: Vec<&str> = match self {
            Self::Save(name) => vec!["save", name],
            Self::Try(version, None) => vec!["try", version],
            Self::Try(version, Some(name)) => vec!["try", version, name],
            Self::Undo => vec!["undo"],
            Self::Forget(None) => vec!["forget"],
            Self::Forget(Some(name)) => vec!["forget", name],
        };

        [ARGUMENT].into_iter().chain(words).map(Into::into).collect()
    }

    pub fn from_words(words: &[&str]) -> Option<Self> {
        Some(match words {
            ["save", name] => Self::Save((*name).into()),
            ["try", version] => Self::Try((*version).into(), None),
            ["try", version, name] => Self::Try((*version).into(), Some((*name).into())),
            ["undo"] => Self::Undo,
            ["forget"] => Self::Forget(None),
            ["forget", name] => Self::Forget(Some((*name).into())),
            _ => return None,
        })
    }

    /// Do it, and leave the reason of a failure for the program that asked for this.
    pub fn run(&self, paths: &Paths, report: &mut Report) -> Result<()> {
        supervisor::create_folders(paths)?;
        let result = match self {
            Self::Save(name) => save(paths, name, report),
            Self::Try(version, backup) => try_out(paths, version, backup.as_deref(), report),
            Self::Undo => undo_data(paths),
            Self::Forget(name) => forget(paths, name.as_deref()),
        };
        if let Err(error) = &result {
            if matches!(error, Error::Io { .. }) {
                supervisor::log(paths, &error.to_string());
            }
            if let Ok(text) = serde_json::to_string(&error.notice()) {
                let _ = config::write_new(&reason_file(paths), &text);
            }
        }

        result
    }
}

/// Runs JournalDock and works on its data. What does that depends on who started JournalDock.
pub trait Site {
    fn stop(&mut self, paths: &Paths) -> Result<()>;
    /// Start it again if it ran before.
    fn start(&mut self, paths: &Paths) -> Result<()>;
    fn perform(&mut self, paths: &Paths, task: &Task, report: &mut Report) -> Result<()>;
}

/// JournalDock without a service: everything belongs to the current user.
#[derive(Default)]
pub struct Direct {
    running: bool,
    panel: bool,
    /// Whether the panel itself does this, so that it must not be closed from here.
    from_panel: bool,
}

impl Direct {
    pub fn from_panel() -> Self {
        Self {
            from_panel: true,
            ..Self::default()
        }
    }
}

impl Site for Direct {
    fn stop(&mut self, paths: &Paths) -> Result<()> {
        self.running = supervisor::status(paths)?.supervisor;
        self.panel = !self.from_panel && supervisor::lock_file(&supervisor::panel_lock_file(paths))?.is_none();
        if self.panel {
            return supervisor::quit(paths);
        }

        supervisor::stop(paths).map(drop)
    }

    fn start(&mut self, paths: &Paths) -> Result<()> {
        let result = match self.running {
            true => supervisor::start_in_background(paths).map(drop),
            false => Ok(()),
        };
        if self.panel {
            let _ = open_panel(paths);
        }

        result
    }

    fn perform(&mut self, paths: &Paths, task: &Task, report: &mut Report) -> Result<()> {
        if !matches!(task, Task::Try(..)) {
            return task.run(paths, report);
        }

        // Only the other version itself knows what it needs...
        forget_reason(paths);
        let log = supervisor::log_file(paths);
        let mut program = Process::start(
            "JournalDock",
            background(&paths.command)
                .args(task.arguments())
                .env("JOURNALDOCK_HOME", &paths.home),
            &log,
        )?;
        loop {
            match program.exited() {
                Some(status) if status.success() => return Ok(()),
                Some(_) => return Err(reason(paths)),
                None => sleep(Duration::from_millis(100)),
            }
        }
    }
}

/// Open the panel of the version that is installed now.
pub fn open_panel(paths: &Paths) -> Result<()> {
    let program = paths
        .command
        .with_file_name(format!("JournalDock{}", std::env::consts::EXE_SUFFIX));

    background(&program)
        .arg(AFTER_ARGUMENT)
        // It stays open, so it must not hold on to the output of this command...
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
        .at("{} cannot be started.", &program)
}

/// Download a version and unpack it next to the current one. The site keeps running meanwhile.
pub fn prepare(paths: &Paths, offer: &Offer, report: &mut Report) -> Result<()> {
    let _lock = begin(paths)?;
    let work = work(paths);
    remove_leftovers(paths);
    disk::ensure_room(&work, offer.package.size * 5)?;

    let archive = work.join(offer.file());
    let mut report = |step| {
        report(match step {
            Step::Downloading { done, total } => Step::DownloadingUpdate { done, total },
            Step::Checking => Step::CheckingUpdate,
            Step::Extracting => Step::UnpackingUpdate,
            step => step,
        })
    };
    download::fetch(&[offer.url()], &archive, &offer.package.sha256, &mut report)?;
    let new = work.join("new");
    download::extract(&archive, &new, |_| true, &mut report)?;
    let _ = fs::remove_file(archive);

    // The user may have given the application another name...
    if let Some(name) = programs::bundle(paths).and_then(Path::file_name)
        && !new.join(name).exists()
    {
        fs::rename(new.join("JournalDock.app"), new.join(name)).at("{} cannot be moved.", &new)?;
    }
    ensure_complete(paths, &new)?;
    programs::settle(&new)?;

    write(
        &work.join("ready.json"),
        &Ready {
            version: offer.version.clone(),
        },
    )
}

/// Change to the version from `prepare`. The caller starts the site afterwards, but after a failure
/// it already runs again. Returns the version.
pub fn install(paths: &Paths, site: &mut dyn Site, report: &mut Report) -> Result<String> {
    let _lock = begin(paths)?;
    let Some(ready) = read::<Ready>(&work(paths).join("ready.json")) else {
        return known("The new version is not complete. Start the update again.", []);
    };

    change(paths, site, &ready.version, None, "new", report)?;
    Ok(ready.version)
}

/// Go back to the version and the data from before the last update.
pub fn go_back(paths: &Paths, site: &mut dyn Site, report: &mut Report) -> Result<String> {
    let _lock = begin(paths)?;
    let Some(previous) = previous(paths) else {
        return known("There is no earlier version to go back to.", []);
    };
    ensure_complete(paths, &work(paths).join(&previous.folder))?;

    let backup = Some(previous.backup.clone());
    change(paths, site, &previous.version, backup, &previous.folder, report)?;
    Ok(previous.version)
}

/// The version that `go_back` goes to, if there is one.
pub fn previous(paths: &Paths) -> Option<Previous> {
    let previous: Previous = read(&previous_file(paths))?;
    let complete = is_plain(&previous.folder) && work(paths).join(&previous.folder).exists();

    (complete && paths.backups().join(plain(&previous.backup)?).exists()).then_some(previous)
}

fn change(
    paths: &Paths,
    site: &mut dyn Site,
    version: &str,
    restored: Option<String>,
    source: &str,
    report: &mut Report,
) -> Result<()> {
    let (base, work) = (programs::base(paths), work(paths));
    let time = chrono::Local::now();
    let stamp = time.format("%Y-%m-%d-%H%M%S-%3f");
    let back = restored.is_some();
    let mut change = Change {
        format: FORMAT,
        stage: Stage::Started,
        from: env!("CARGO_PKG_VERSION").into(),
        to: version.into(),
        back,
        source: source.into(),
        aside: format!("old-{stamp}"),
        backup: format!("before-{}-{stamp}.zip", if back { "rollback" } else { "update" }),
        time: time.format("%Y-%m-%d %H:%M").to_string(),
        exchange: Exchange::plan(&base, &work.join(source))?,
    };
    let record = record_file(paths);
    step(report, Step::Stopping)?;
    write(&record, &change)?;

    let result = (|| {
        site.stop(paths)?;
        site.perform(paths, &Task::Save(change.backup.clone()), report)?;
        // From here on, it is either completed or undone...
        step(report, Step::Replacing)?;
        change.stage = Stage::Replacing;
        write(&record, &change)?;
        change
            .exchange
            .apply(&base, &work.join(source), &work.join(&change.aside))?;
        report(Step::Trying);
        site.perform(paths, &Task::Try(version.into(), restored), report)?;
        change.stage = Stage::Done;
        write(&record, &change)
    })();

    let Err(error) = result else {
        return finish(paths, site, &change, report);
    };
    supervisor::log(paths, &format!("Changing to version {version} failed: {error}"));
    report(Step::GoingBack);
    if let Err(problem) = undo(paths, site, &change, report) {
        supervisor::log(paths, &format!("This could not be undone: {problem}"));
        let notice = problem
            .notice()
            .ending_with("The update is not undone yet. Open JournalDock again to continue with that.");
        return Err(Error::Known(notice));
    }
    let started = site.start(paths);

    match error {
        Error::Cancelled => started.and(Err(Error::Cancelled)),
        error => {
            started?;
            let ending = "The version from before is back, with all data.";
            Err(Error::Known(error.notice().ending_with(ending)))
        }
    }
}

/// Do something else than stopping at once when Ctrl+C is pressed. Only the first call counts.
pub fn on_interrupt(action: impl FnMut() + Send + 'static) {
    let _ = ctrlc::set_handler(action);
}

/// Whether a change is running or was interrupted.
pub fn is_pending(paths: &Paths) -> bool {
    record_file(paths).exists()
}

/// Complete or undo a change that was interrupted. Returns what to say about it when the programs
/// changed, and then the current program must make way for the one that is installed now.
pub fn recover(paths: &Paths, site: &mut dyn Site, report: &mut Report) -> Result<Option<Notice>> {
    if !is_pending(paths) {
        return Ok(None);
    }
    let Some(_lock) = supervisor::lock_file(&work(paths).join("lock"))? else {
        return known("JournalDock is being updated. Wait until that is done.", []);
    };
    // It may have ended just now...
    let Some(change) = read::<Change>(&record_file(paths)) else {
        if is_pending(paths) {
            return known(
                "The record of the update cannot be read. Ask for help before you continue.",
                [],
            );
        }
        return Ok(None);
    };
    if change.stage == Stage::Done {
        finish(paths, site, &change, report)?;
        return Ok(None);
    }

    report(Step::GoingBack);
    // It may still run, or be busy stopping...
    if change.stage == Stage::Started {
        site.stop(paths)?;
    }
    undo(paths, site, &change, report)?;
    supervisor::log(
        paths,
        &format!("Changing to version {} was interrupted and undone.", change.to),
    );
    if change.stage == Stage::Started {
        return site.start(paths).map(|()| None);
    }

    Ok(Some(Notice::new(
        "The update to version {} was interrupted. Version {} is back, with all data.",
        [change.to, change.from],
    )))
}

fn undo(paths: &Paths, site: &mut dyn Site, change: &Change, report: &mut Report) -> Result<()> {
    let work = work(paths);
    let (source, aside) = (place(&work, &change.source)?, place(&work, &change.aside)?);
    change
        .exchange
        .undo(&programs::base(paths), &source, &aside, &work.join("trash"))?;
    site.perform(paths, &Task::Undo, report)?;

    remove_record(paths)?;
    remove_leftovers(paths);
    Ok(())
}

/// Tidy up after a change that worked. Repeating this after an interruption does no harm.
fn finish(paths: &Paths, site: &mut dyn Site, change: &Change, report: &mut Report) -> Result<()> {
    let before = read::<Previous>(&previous_file(paths)).filter(|before| before.folder != change.aside);
    let old = before.filter(|_| !change.back).map(|before| before.backup);
    site.perform(paths, &Task::Forget(old), report)?;

    let file = previous_file(paths);
    if change.back {
        // The data of the newer version is in a backup, and its program can be downloaded again...
        if file.exists() {
            fs::remove_file(&file).at("{} cannot be deleted.", &file)?;
        }
    } else {
        write(
            &file,
            &Previous {
                version: change.from.clone(),
                time: change.time.clone(),
                folder: change.aside.clone(),
                backup: change.backup.clone(),
            },
        )?;
    }

    remove_record(paths)?;
    remove_leftovers(paths);
    Ok(())
}

fn remove_record(paths: &Paths) -> Result<()> {
    let record = record_file(paths);

    fs::remove_file(&record).at("{} cannot be deleted.", &record)
}

/// Remove what no version needs any more. On Windows, a program that still runs stays until the next time.
fn remove_leftovers(paths: &Paths) {
    let keep = read::<Previous>(&previous_file(paths)).map(|previous| previous.folder);
    let _ = fs::remove_file(work(paths).join("ready.json"));

    for entry in fs::read_dir(work(paths)).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let ours = name.starts_with("old-") || name == "new" || name == "trash";
        if ours && Some(&name) != keep.as_ref() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Make sure that this installation can be changed, and that nothing else changes it.
fn begin(paths: &Paths) -> Result<fs::File> {
    let base = programs::base(paths);
    // macOS runs a downloaded application from a temporary place until the user moves it...
    let temporary =
        base.components().any(|part| part.as_os_str() == "AppTranslocation") || base.starts_with("/Volumes");
    if cfg!(target_os = "macos") && temporary {
        return known(
            "JournalDock cannot be changed from here. Close it, move it to the Applications folder, and open it there.",
            [],
        );
    }
    ensure_complete(paths, &base)?;

    let work = work(paths);
    fs::create_dir_all(&work).at("{} cannot be created.", &work)?;
    let Some(lock) = supervisor::lock_file(&work.join("lock"))? else {
        return known("JournalDock is being updated. Wait until that is done.", []);
    };
    if is_pending(paths) {
        return known(
            "An earlier update was interrupted. Open JournalDock again to undo it first.",
            [],
        );
    }

    Ok(lock)
}

/// Whether `folder` has the programs of an installation.
fn ensure_complete(paths: &Paths, folder: &Path) -> Result<()> {
    let base = programs::base(paths);
    for program in [&paths.command, &server::program(paths)] {
        let program = program.strip_prefix(&base).unwrap_or(program);
        if !folder.join(program).is_file() {
            return known(
                "The folder {} has no complete JournalDock, so it cannot be used for an update.",
                [folder.display().to_string()],
            );
        }
    }

    Ok(())
}

/// The folder for updates. It is next to the programs, because only root may write there on a server.
fn work(paths: &Paths) -> PathBuf {
    let name = match programs::bundle(paths) {
        Some(_) => ".JournalDock-update",
        None => "update",
    };

    programs::base(paths).join(name)
}

fn record_file(paths: &Paths) -> PathBuf {
    work(paths).join("update.json")
}

fn previous_file(paths: &Paths) -> PathBuf {
    work(paths).join("previous.json")
}

fn place(folder: &Path, name: &str) -> Result<PathBuf> {
    match plain(name) {
        Some(name) => Ok(folder.join(name)),
        None => known(
            "The record of the update cannot be read. Ask for help before you continue.",
            [],
        ),
    }
}

/// A name without a folder in it.
fn plain(name: &str) -> Option<&str> {
    is_plain(name).then_some(name)
}

fn is_plain(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\\', ':']) && name != "." && name != ".."
}

fn read<T: DeserializeOwned>(file: &Path) -> Option<T> {
    serde_json::from_str(&fs::read_to_string(file).ok()?).ok()
}

/// Write a file in one step. Everyone may read it, because root writes it for the user of a service.
fn write(file: &Path, content: &impl Serialize) -> Result<()> {
    let text = serde_json::to_string_pretty(content)
        .map_err(std::io::Error::from)
        .at("{} cannot be written.", file)?;
    let unfinished = file.with_extension("tmp");
    let mut output = fs::File::create(&unfinished).at("{} cannot be written.", file)?;
    output.write_all(text.as_bytes()).at("{} cannot be written.", file)?;
    output.sync_all().at("{} cannot be written.", file)?;
    drop(output);

    backup::rename(&unfinished, file).at("{} cannot be written.", file)
}

/// Where a task leaves the reason of its failure.
fn reason_file(paths: &Paths) -> PathBuf {
    paths.run().join("update-failure.json")
}

pub fn forget_reason(paths: &Paths) {
    let _ = fs::remove_file(reason_file(paths));
}

/// Why a task that ran in another program failed.
pub fn reason(paths: &Paths) -> Error {
    let notice = read(&reason_file(paths)).map(Error::Known);

    notice.unwrap_or_else(|| {
        logged::<()>(
            "The other version stopped unexpectedly. Look in the folder {} for the reason.",
            &paths.logs(),
        )
        .unwrap_err()
    })
}

/// The data from before a change, until the change is done.
fn kept(paths: &Paths) -> PathBuf {
    paths.data().join("update.undo")
}

fn save(paths: &Paths, name: &str, report: &mut Report) -> Result<()> {
    let _only = supervisor::only_one(paths)?;
    let _lock = supervisor::lock(paths)?;
    backup::recover(paths)?;
    let kept = kept(paths);
    remove_folder(&kept)?;
    fs::create_dir_all(&kept).at("{} cannot be created.", &kept)?;
    if !supervisor::is_installed(paths) {
        return config::write_new(&kept.join("ready"), "");
    }

    let (config, secrets) = (Config::load(paths)?, Secrets::load(paths)?);
    supervisor::ensure_not_moved(paths, &config)?;
    let bundled = config.external().is_none();
    if bundled {
        // The backup, the copy, and what the other version adds...
        disk::ensure_room(&paths.data(), disk::size(&paths.database())? * 2)?;
    }
    let target = paths.backups().join(place(Path::new(""), name)?);
    supervisor::with_database(paths, &config, &secrets, || {
        backup::create_without_files(paths, &config, &secrets, &target, report)
    })?;

    for name in SETTINGS {
        let text = paths.config().join(name);
        let text = fs::read_to_string(&text).at("{} cannot be read.", &text)?;
        config::write_new(&kept.join(name), &text)?;
    }
    if bundled {
        copy_folder(&paths.database(), &kept.join("mysql"), &mut || {
            step(report, Step::CopyingDatabase)
        })?;
    }

    config::write_new(&kept.join("ready"), name)
}

fn copy_folder(from: &Path, to: &Path, progress: &mut dyn FnMut() -> Result<()>) -> Result<()> {
    fs::create_dir_all(to).at("{} cannot be created.", to)?;
    for entry in fs::read_dir(from).at("{} cannot be read.", from)? {
        let entry = entry.at("{} cannot be read.", from)?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type().at("{} cannot be read.", &source)?;
        if kind.is_dir() {
            copy_folder(&source, &target, progress)?;
        } else if kind.is_file() {
            let mut input = fs::File::open(&source).at("{} cannot be read.", &source)?;
            let mut output = config::create_private(&target)?;
            let mut buffer = vec![0; 1024 * 1024];
            loop {
                progress()?;
                let count = std::io::Read::read(&mut input, &mut buffer).at("{} cannot be read.", &source)?;
                if count == 0 {
                    break;
                }
                output
                    .write_all(&buffer[..count])
                    .at("{} cannot be written.", &target)?;
            }
            output.sync_all().at("{} cannot be written.", &target)?;
        }
        // MySQL leaves a link to its socket behind when it was killed, which it makes again...
    }

    Ok(())
}

/// Let this version use the data for the first time. No visitor can reach it yet.
fn try_out(paths: &Paths, version: &str, restored: Option<&str>, report: &mut Report) -> Result<()> {
    if version != env!("CARGO_PKG_VERSION") {
        return known(
            "The package holds version {} instead of {}, so it is not used.",
            [env!("CARGO_PKG_VERSION").into(), version.into()],
        );
    }
    let _lock = supervisor::lock(paths)?;
    let ready = kept(paths).join("ready");
    let Ok(saved) = fs::read_to_string(&ready) else {
        return known("The data was not saved first, so the version is not tried.", []);
    };
    if saved.is_empty() {
        return Ok(());
    }

    config::write_new(&kept(paths).join("touched"), "")?;
    if let Some(name) = restored {
        let (config, secrets) = (Config::load(paths)?, Secrets::load(paths)?);
        let file = paths.backups().join(place(Path::new(""), name)?);
        let before = paths.backups().join(place(Path::new(""), &saved)?);
        backup::check(&file, None, report)?;
        let result = backup::restore(paths, &config, &secrets, &file, None, Some(&before), report);
        mysql::release(paths);
        result?;
    }

    let (config, secrets) = (Config::load(paths)?, Secrets::load(paths)?);
    if config.external().is_some() {
        external::ensure_ours(paths, &secrets, &Place::current(paths, &config, &secrets))?;
    }
    supervisor::with_database(paths, &config, &secrets, || {
        server::migrate(paths, &config, &secrets)?;
        server::try_out(paths, &config, &secrets)
    })
}

/// Put the data from before the change back. Every step can be repeated after an interruption.
fn undo_data(paths: &Paths) -> Result<()> {
    let kept = kept(paths);
    if !kept.exists() {
        return Ok(());
    }
    let _lock = wait_for_lock(paths)?;
    let saved = fs::read_to_string(kept.join("ready")).unwrap_or_default();
    if saved.is_empty() || !kept.join("touched").exists() {
        return remove_kept(paths);
    }

    for name in SETTINGS {
        let text = fs::read_to_string(kept.join(name)).at("{} cannot be read.", kept.join(name))?;
        let file = paths.config().join(name);
        let unfinished = file.with_extension("toml.new");
        config::write_new(&unfinished, &text)?;
        backup::rename(&unfinished, &file).at("{} cannot be written.", &file)?;
    }
    backup::forget(paths)?;

    let (config, secrets) = (Config::load(paths)?, Secrets::load(paths)?);
    if config.external().is_some() {
        config::write_new(&backup::replacing(paths), &saved)?;
        backup::put_back(paths, &Place::current(paths, &config, &secrets))?;
    } else {
        stop_orphan(paths, &config, &secrets);
        let copy = kept.join("mysql");
        // Without the copy, it was already moved back before an interruption...
        if copy.exists() {
            remove_folder(&paths.database())?;
            backup::rename(&copy, &paths.database()).at("{} cannot be moved.", &copy)?;
        }
        let _ = fs::remove_file(backup::replacing(paths));
    }

    remove_kept(paths)
}

/// A version that was tried when it was killed may have left its database running.
fn stop_orphan(paths: &Paths, config: &Config, secrets: &Secrets) {
    if mysql::answers(config.database.port) {
        let _ = mysql::shut_down(paths, config, secrets);
        for _ in 0..600 {
            if !mysql::answers(config.database.port) {
                // It answers no longer some time before it closes its files...
                sleep(Duration::from_secs(5));
                break;
            }
            sleep(Duration::from_millis(100));
        }
    }
}

/// The version that was tried may still be busy when the program that started it was killed.
fn wait_for_lock(paths: &Paths) -> Result<fs::File> {
    for _ in 0..1800 {
        if let Ok(lock) = supervisor::lock(paths) {
            return Ok(lock);
        }
        sleep(Duration::from_millis(100));
    }

    supervisor::lock(paths)
}

/// Without the mark, what is left of the folder means nothing.
fn remove_kept(paths: &Paths) -> Result<()> {
    let ready = kept(paths).join("ready");
    if ready.exists() {
        fs::remove_file(&ready).at("{} cannot be deleted.", &ready)?;
    }

    remove_folder(&kept(paths))
}

fn forget(paths: &Paths, old: Option<&str>) -> Result<()> {
    // Only a backup that an update made by itself, never one of the user...
    if let Some(old) = old.and_then(plain).filter(|old| old.starts_with("before-update-")) {
        let _ = fs::remove_file(paths.backups().join(old));
    }

    remove_kept(paths)
}

/// Look for a new version, and say nothing when that fails.
pub fn look_quietly() -> Option<Offer> {
    release::check().ok().flatten()
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use super::*;

    /// What the fake site does when it is asked for something.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Trouble {
        None,
        Failure,
        /// The computer is switched off at this moment.
        Crash,
    }

    struct Fake {
        calls: Vec<String>,
        trouble: (&'static str, Trouble),
    }

    impl Fake {
        fn new(call: &'static str, trouble: Trouble) -> Self {
            Self {
                calls: Vec::new(),
                trouble: (call, trouble),
            }
        }

        fn call(&mut self, name: &str) -> Result<()> {
            self.calls.push(name.into());
            match self.trouble {
                (call, Trouble::Failure) if call == name => known("Broken.", []),
                (call, Trouble::Crash) if call == name => panic!("switched off"),
                _ => Ok(()),
            }
        }
    }

    impl Site for Fake {
        fn stop(&mut self, _: &Paths) -> Result<()> {
            self.call("stop")
        }

        fn start(&mut self, _: &Paths) -> Result<()> {
            self.call("start")
        }

        fn perform(&mut self, paths: &Paths, task: &Task, _: &mut Report) -> Result<()> {
            if let Task::Save(name) = task {
                fs::write(paths.backups().join(name), "backup").unwrap();
            }
            self.call(&task.arguments()[1])
        }
    }

    fn fill(folder: &Path, paths: &Paths, base: &Path, text: &str) {
        for program in [&paths.command, &server::program(paths)] {
            let program = folder.join(program.strip_prefix(base).unwrap());
            fs::create_dir_all(program.parent().unwrap()).unwrap();
            fs::write(program, text).unwrap();
        }
    }

    /// An installation of version "old", with "new" ready to be used.
    fn installation() -> (tempfile::TempDir, Paths) {
        let folder = tempfile::tempdir().unwrap();
        let base = folder.path().join("Jurnal é");
        let paths = Paths {
            app: base.join("app"),
            command: base.join("journaldock-cli"),
            home: base.clone(),
        };
        fill(&base, &paths, &base, "old");
        supervisor::create_folders(&paths).unwrap();
        fs::create_dir_all(paths.backups()).unwrap();
        make_ready(&paths);

        (folder, paths)
    }

    fn make_ready(paths: &Paths) {
        let new = work(paths).join("new");
        fill(&new, paths, &paths.home, "new");
        let version = "9.0.0".into();
        write(&work(paths).join("ready.json"), &Ready { version }).unwrap();
    }

    fn installed(paths: &Paths) -> [String; 2] {
        [&paths.command, &server::program(paths)].map(|program| fs::read_to_string(program).unwrap())
    }

    #[test]
    fn an_update_and_the_way_back() {
        let (_folder, paths) = installation();
        let mut site = Fake::new("", Trouble::None);

        assert_eq!(install(&paths, &mut site, &mut |_| true).unwrap(), "9.0.0");
        assert_eq!(site.calls, ["stop", "save", "try", "forget"]);
        assert_eq!(installed(&paths), ["new", "new"]);
        assert!(!is_pending(&paths));
        let before = previous(&paths).unwrap();
        assert_eq!(before.version, env!("CARGO_PKG_VERSION"));
        assert!(before.backup.starts_with("before-update-"));
        assert!(!work(&paths).join("new").exists());

        go_back(&paths, &mut site, &mut |_| true).unwrap();
        assert_eq!(installed(&paths), ["old", "old"]);
        assert!(previous(&paths).is_none());
        assert!(go_back(&paths, &mut site, &mut |_| true).is_err());
    }

    #[test]
    fn every_failure_brings_the_old_version_back() {
        for call in ["stop", "save", "try"] {
            let (_folder, paths) = installation();
            let mut site = Fake::new(call, Trouble::Failure);

            let error = install(&paths, &mut site, &mut |_| true).unwrap_err().to_string();
            assert!(error.contains("Broken.") && error.contains("is back"), "{error}");
            assert_eq!(installed(&paths), ["old", "old"], "{call}");
            assert_eq!(site.calls.last().unwrap(), "start", "{call}");
            assert!(!is_pending(&paths) && previous(&paths).is_none(), "{call}");
        }
    }

    #[test]
    fn every_interruption_ends_with_a_complete_version() {
        // Crash during the change, then once more while that is undone or completed...
        for call in ["stop", "save", "try", "undo", "forget"] {
            for again in ["", "undo", "forget"] {
                let (_folder, paths) = installation();
                let crash = |call, work: &mut dyn FnMut(&mut Fake)| {
                    let mut site = Fake::new(call, Trouble::Crash);
                    let _ = catch_unwind(AssertUnwindSafe(|| work(&mut site)));
                };
                crash(call, &mut |site| drop(install(&paths, site, &mut |_| true)));
                crash(again, &mut |site| drop(recover(&paths, site, &mut |_| true)));

                let mut site = Fake::new("", Trouble::None);
                recover(&paths, &mut site, &mut |_| true).unwrap();
                let complete = ["undo", "forget"].contains(&call);
                let expected = if complete { "new" } else { "old" };
                assert_eq!(installed(&paths), [expected, expected], "{call} {again}");
                assert!(!is_pending(&paths));
                assert_eq!(previous(&paths).is_some(), complete, "{call} {again}");
            }
        }
    }

    #[test]
    fn cancelling_is_possible_until_the_programs_change() {
        let (_folder, paths) = installation();
        let mut site = Fake::new("", Trouble::None);
        let result = install(&paths, &mut site, &mut |step| step != Step::Replacing);
        assert!(matches!(result, Err(Error::Cancelled)));
        assert_eq!(installed(&paths), ["old", "old"]);

        make_ready(&paths);
        let mut late = |step| !matches!(step, Step::Trying);
        install(&paths, &mut site, &mut late).unwrap();
        assert_eq!(installed(&paths), ["new", "new"]);
    }

    #[test]
    fn only_one_change_runs_at_a_time() {
        let (_folder, paths) = installation();
        let mut site = Fake::new("", Trouble::None);
        let lock = supervisor::lock_file(&work(&paths).join("lock")).unwrap();
        assert!(install(&paths, &mut site, &mut |_| true).is_err());
        assert!(site.calls.is_empty());
        drop(lock);
        install(&paths, &mut site, &mut |_| true).unwrap();
    }

    #[test]
    fn a_second_update_forgets_the_first_version() {
        let (_folder, paths) = installation();
        let mut site = Fake::new("", Trouble::None);
        install(&paths, &mut site, &mut |_| true).unwrap();
        let first = previous(&paths).unwrap();
        make_ready(&paths);
        install(&paths, &mut site, &mut |_| true).unwrap();

        let second = previous(&paths).unwrap();
        assert_ne!(first.folder, second.folder);
        assert!(!work(&paths).join(first.folder).exists());
    }

    #[test]
    fn tasks_survive_the_command_line() {
        for task in [
            Task::Save("a.zip".into()),
            Task::Try("1.0.0".into(), None),
            Task::Try("1.0.0".into(), Some("a.zip".into())),
            Task::Undo,
            Task::Forget(None),
            Task::Forget(Some("a.zip".into())),
        ] {
            let words = task.arguments();
            let words: Vec<_> = words[1..].iter().map(String::as_str).collect();
            assert_eq!(Task::from_words(&words), Some(task));
        }
    }

    #[test]
    fn data_that_was_not_tried_is_left_alone() {
        let (_folder, paths) = installation();
        fs::create_dir_all(paths.database()).unwrap();
        fs::write(paths.database().join("current"), "x").unwrap();
        fs::create_dir_all(kept(&paths).join("mysql")).unwrap();

        undo_data(&paths).unwrap();
        assert!(paths.database().join("current").exists());
        assert!(!kept(&paths).exists());
    }

    #[test]
    fn only_automatic_backups_are_removed() {
        let (_folder, paths) = installation();
        for name in ["before-update-1.zip", "mine.zip"] {
            fs::write(paths.backups().join(name), "x").unwrap();
            forget(&paths, Some(name)).unwrap();
        }
        assert!(!paths.backups().join("before-update-1.zip").exists());
        assert!(paths.backups().join("mine.zip").exists());
    }
}
