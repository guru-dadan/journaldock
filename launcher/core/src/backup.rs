//! One ZIP file holds everything a journal needs on another computer, on any supported system.
//! With a password, the whole file is encrypted, including the list of its contents.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::config::{self, Config, Secrets, hex};
use crate::mysql::Place;
use crate::paths::Paths;
use crate::{
    Context, Error, Notice, Report, Result, Step, disk, download, external, known, locked, mysql, server, step,
};

const FORMAT: u32 = 1;
const CONTENTS: &str = "backup.json";
const DATABASE: &str = "database.sql";
const SETTINGS: &str = "journaldock.toml";
const APP_KEY: &str = "app_key";
const FILE_FOLDERS: [&str; 2] = ["private", "published"];

/// The list of contents, written last.
#[derive(Serialize, Deserialize)]
struct Contents {
    format: u32,
    version: String,
    created: String,
    /// Whether the journal files are included. Restoring a backup without them keeps the current ones.
    #[serde(default = "with_files")]
    files: bool,
    entries: Vec<Entry>,
}

fn with_files() -> bool {
    true
}

#[derive(Serialize, Deserialize)]
struct Entry {
    path: String,
    size: u64,
    sha256: String,
}

/// Where a backup goes when the user doesn't choose: a name that sorts by time.
pub fn default_file(paths: &Paths, prefix: &str, locked: bool) -> PathBuf {
    let time = chrono::Local::now().format("%Y-%m-%d-%H%M%S");

    let ending = if locked { locked::ENDING } else { "" };

    paths.backups().join(format!("{prefix}-{time}.zip{ending}"))
}

/// Write a backup of the running database and check it. `target` only appears once it is complete.
pub(crate) fn create(
    paths: &Paths,
    config: &Config,
    secrets: &Secrets,
    target: &Path,
    password: Option<&str>,
    report: &mut Report,
) -> Result<()> {
    save(paths, config, secrets, target, password, true, report)
}

/// The same without the journal files, for an update, which never touches those.
pub(crate) fn create_without_files(
    paths: &Paths,
    config: &Config,
    secrets: &Secrets,
    target: &Path,
    report: &mut Report,
) -> Result<()> {
    save(paths, config, secrets, target, None, false, report)
}

fn save(
    paths: &Paths,
    config: &Config,
    secrets: &Secrets,
    target: &Path,
    password: Option<&str>,
    files: bool,
    report: &mut Report,
) -> Result<()> {
    password.map_or(Ok(()), locked::check_password)?;
    if target.exists() {
        return known(
            "{} already exists. Choose another name.",
            [target.display().to_string()],
        );
    }

    let folder = target.parent().filter(|folder| !folder.as_os_str().is_empty());
    let folder = folder.unwrap_or(Path::new("."));
    fs::create_dir_all(folder).at("{} cannot be created.", folder)?;
    let database = match config.external() {
        Some(_) => external::size(paths, &Place::current(paths, config, secrets))?,
        None => disk::size(&paths.database().join(mysql::DATABASE))?,
    };
    let size = if files { disk::size(&paths.files())? } else { 0 };
    disk::ensure_room(folder, database + size)?;

    let mut name = target.as_os_str().to_owned();
    name.push(".part");
    let unfinished = PathBuf::from(name);
    let result = write(paths, config, secrets, &unfinished, password, files, report).and_then(|()| {
        check(&unfinished, password, report)?;
        fs::rename(&unfinished, target).at("{} cannot be written.", target)
    });
    if result.is_err() {
        let _ = fs::remove_file(unfinished);
    }

    result
}

fn write(
    paths: &Paths,
    config: &Config,
    secrets: &Secrets,
    target: &Path,
    password: Option<&str>,
    files: bool,
    report: &mut Report,
) -> Result<()> {
    let file = config::create_private(target)?;
    let file = match password {
        // Nothing reaches the disk unencrypted, not even for a moment...
        Some(password) => {
            let zip = ZipWriter::new_stream(locked::writer(file, password)?);
            let output = fill(paths, config, secrets, Writer::new(zip, files), report)?;
            locked::finish(output.into_inner()).context("The backup cannot be written.")?
        }
        None => fill(paths, config, secrets, Writer::new(ZipWriter::new(file), files), report)?,
    };

    file.sync_all().context("The backup cannot be written.")
}

fn fill<W: Write + Seek>(
    paths: &Paths,
    config: &Config,
    secrets: &Secrets,
    mut writer: Writer<W>,
    report: &mut Report,
) -> Result<W> {
    // The database goes first: a file that it mentions is already stored by then...
    step(report, Step::SavingDatabase)?;
    mysql::dump(paths, &Place::current(paths, config, secrets), |output| {
        writer.add(DATABASE, output, &mut |_| step(report, Step::SavingDatabase))
    })?;

    let settings = paths.config().join(SETTINGS);
    let settings = fs::read(&settings).at("{} cannot be read.", &settings)?;
    writer.add(SETTINGS, &mut settings.as_slice(), &mut |_| Ok(()))?;
    writer.add(APP_KEY, &mut secrets.app_key.as_bytes(), &mut |_| Ok(()))?;

    if !writer.files {
        return writer.finish();
    }
    let total = disk::size(&paths.files())?;
    let mut done = 0;
    for folder in FILE_FOLDERS {
        let mut files = Vec::new();
        list(&paths.files().join(folder), &format!("files/{folder}"), &mut files)?;
        for (name, file) in files {
            let mut input = File::open(&file).at("{} cannot be read.", &file)?;
            writer.add(&name, &mut input, &mut |count| {
                done += count;
                step(report, Step::SavingFiles { done, total })
            })?;
        }
    }

    writer.finish()
}

/// List files with their names in the archive, which use `/` on every system.
fn list(folder: &Path, prefix: &str, files: &mut Vec<(String, PathBuf)>) -> Result<()> {
    if !folder.exists() {
        return Ok(());
    }

    for entry in fs::read_dir(folder).at("{} cannot be read.", folder)? {
        let entry = entry.at("{} cannot be read.", folder)?;
        let path = entry.path();
        let Ok(name) = entry.file_name().into_string() else {
            return known(
                "The name of {} has letters that a backup cannot hold. Rename it, then try again.",
                [path.display().to_string()],
            );
        };
        let name = format!("{prefix}/{name}");
        let kind = entry.file_type().at("{} cannot be read.", &path)?;

        if kind.is_dir() {
            list(&path, &name, files)?;
        } else if kind.is_file() {
            files.push((name, path));
        } else {
            return known(
                "{} is a link, which a backup cannot hold. Replace it with the real file or folder, then try again.",
                [path.display().to_string()],
            );
        }
    }

    Ok(())
}

struct Writer<W: Write + Seek> {
    zip: ZipWriter<W>,
    files: bool,
    entries: Vec<Entry>,
}

impl<W: Write + Seek> Writer<W> {
    fn new(zip: ZipWriter<W>, files: bool) -> Self {
        Self {
            zip,
            files,
            entries: Vec::new(),
        }
    }

    fn add(&mut self, name: &str, input: &mut dyn Read, progress: &mut dyn FnMut(u64) -> Result<()>) -> Result<()> {
        // Sizes aren't known in advance, so leave room for more than 4 GB...
        let options = SimpleFileOptions::default().large_file(true);
        self.zip.start_file(name, options).map_err(unwritable)?;
        let (size, sha256) = copy(input, &mut self.zip, progress)?;
        self.entries.push(Entry {
            path: name.into(),
            size,
            sha256,
        });

        Ok(())
    }

    fn finish(mut self) -> Result<W> {
        let contents = Contents {
            format: FORMAT,
            version: env!("CARGO_PKG_VERSION").into(),
            created: chrono::Local::now().to_rfc3339(),
            files: self.files,
            entries: self.entries,
        };
        let text = serde_json::to_vec_pretty(&contents)
            .map_err(std::io::Error::from)
            .context("The backup cannot be written.")?;
        self.zip
            .start_file(CONTENTS, SimpleFileOptions::default())
            .map_err(unwritable)?;
        self.zip.write_all(&text).context("The backup cannot be written.")?;

        self.zip.finish().map_err(unwritable)
    }
}

/// Copy everything, returning its size and SHA-256.
fn copy(
    input: &mut dyn Read,
    output: &mut dyn Write,
    progress: &mut dyn FnMut(u64) -> Result<()>,
) -> Result<(u64, String)> {
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 256 * 1024];
    let mut size = 0;

    loop {
        let count = input.read(&mut buffer).context("The data cannot be read.")?;
        if count == 0 {
            return Ok((size, hex(&hash.finalize())));
        }
        hash.update(&buffer[..count]);
        output
            .write_all(&buffer[..count])
            .context("The data cannot be written.")?;
        size += count as u64;
        progress(count as u64)?;
    }
}

/// Read a whole backup and compare it with its own list. Returns the size of its contents.
pub fn check(file: &Path, password: Option<&str>, report: &mut Report) -> Result<u64> {
    let mut archive = open(file, password)?;
    let contents = contents(&mut archive)?;
    let total = contents.entries.iter().map(|entry| entry.size).sum();
    let mut done = 0;
    let mut names = HashSet::from([CONTENTS]);

    for entry in &contents.entries {
        if !names.insert(&entry.path) {
            return damaged();
        }
        destination(&entry.path)?;
        let mut input = archive.by_name(&entry.path).or_else(|_| damaged())?;
        let (size, sha256) = copy(&mut input, &mut std::io::sink(), &mut |count| {
            done += count;
            step(report, Step::CheckingBackup { done, total })
        })
        .or_else(|error| match error {
            Error::Cancelled => Err(error),
            _ => damaged(),
        })?;
        if size != entry.size || sha256 != entry.sha256 {
            return damaged();
        }
    }

    let complete = [DATABASE, SETTINGS, APP_KEY].iter().all(|name| names.contains(name));
    let unexpected = !contents.files && names.iter().any(|name| name.starts_with("files/"));
    if !complete || unexpected || archive.len() != names.len() {
        return damaged();
    }

    Ok(total)
}

/// Find out quickly whether this is the password of a protected backup.
pub fn unlock(file: &Path, password: &str) -> Result<()> {
    open(file, Some(password)).map(drop)
}

trait Input: Read + Seek {}

impl<T: Read + Seek> Input for T {}

type Archive = ZipArchive<Box<dyn Input>>;

fn open(path: &Path, password: Option<&str>) -> Result<Archive> {
    let file = File::open(path).at("{} cannot be read.", path)?;
    let input: Box<dyn Input> = match (locked::is_locked(path)?, password) {
        (false, _) => Box::new(file),
        (true, None) => return known("This backup is protected. Fill in its password.", []),
        (true, Some(password)) => match locked::reader(file, password)? {
            Some(reader) => Box::new(reader),
            None => return damaged(),
        },
    };

    ZipArchive::new(input).or_else(|_| damaged())
}

fn contents(archive: &mut Archive) -> Result<Contents> {
    let Ok(entry) = archive.by_name(CONTENTS) else {
        return damaged();
    };
    // Look at the version first, because a newer list may have another shape...
    let value: serde_json::Value = serde_json::from_reader(entry).or_else(|_| damaged())?;
    let version = value["version"].as_str().unwrap_or_default();
    if value["format"].as_u64() > Some(FORMAT.into()) || is_newer(version, env!("CARGO_PKG_VERSION")) {
        return known(
            "This backup comes from JournalDock {}, which is newer than this one. Update JournalDock first.",
            [version.to_string()],
        );
    }

    serde_json::from_value(value).or_else(|_| damaged())
}

fn is_newer(version: &str, than: &str) -> bool {
    let numbers = |version: &str| -> Vec<u64> { version.split('.').map(|part| part.parse().unwrap_or(0)).collect() };

    numbers(version) > numbers(than)
}

fn damaged<T>() -> Result<T> {
    known("This file is damaged or is not a JournalDock backup.", [])
}

fn unwritable(error: zip::result::ZipError) -> Error {
    Error::Io {
        notice: Notice::new("The backup cannot be written.", []),
        source: error.into(),
    }
}

/// Where an entry goes below the files folder, or `None` for the three that are not journal files.
fn destination(name: &str) -> Result<Option<PathBuf>> {
    if [DATABASE, SETTINGS, APP_KEY].contains(&name) {
        return Ok(None);
    }

    let inner = download::inner_path(Path::new(name))?;
    match inner {
        Some(path) if name.starts_with("files/") && FILE_FOLDERS.iter().any(|folder| path.starts_with(folder)) => {
            Ok(Some(path))
        }
        _ => damaged(),
    }
}

/// Copy the database of a checked backup to another place.
pub(crate) fn import(
    paths: &Paths,
    file: &Path,
    password: Option<&str>,
    place: &Place,
    now: Step,
    report: &mut Report,
) -> Result<()> {
    let mut archive = open(file, password)?;
    let mut dump = archive.by_name(DATABASE).or_else(|_| damaged())?;

    mysql::import(paths, place, |input| {
        copy(&mut dump, input, &mut |_| step(report, now)).map(drop)
    })
}

/// Prepare a checked backup next to the current data, then swap them. MySQL must have stopped.
/// Until the swap, a failure leaves the current data as it was. On another server the database has no
/// room next to it, so there the backup `before` is put back.
pub(crate) fn restore(
    paths: &Paths,
    config: &Config,
    secrets: &Secrets,
    file: &Path,
    password: Option<&str>,
    before: Option<&Path>,
    report: &mut Report,
) -> Result<()> {
    let result = prepare(paths, config, secrets, file, password, before, report);
    if result.is_err() {
        let _ = mysql::remove_folder(&new(paths));
    }
    result?;

    swap(paths)
}

fn prepare(
    paths: &Paths,
    config: &Config,
    secrets: &Secrets,
    file: &Path,
    password: Option<&str>,
    before: Option<&Path>,
    report: &mut Report,
) -> Result<()> {
    let new = new(paths);
    let mut archive = open(file, password)?;
    let contents = contents(&mut archive)?;
    let total = contents
        .entries
        .iter()
        .filter(|entry| entry.path.starts_with("files/"))
        .map(|entry| entry.size)
        .sum();
    let mut done = 0;

    fs::create_dir_all(&new).at("{} cannot be created.", &new)?;
    // Without these folders, the current files stay where they are...
    for folder in FILE_FOLDERS.iter().filter(|_| contents.files) {
        let folder = new.join("files").join(folder);
        fs::create_dir_all(&folder).at("{} cannot be created.", &folder)?;
    }
    for entry in &contents.entries {
        let Some(path) = destination(&entry.path)? else {
            continue;
        };
        let target = new.join("files").join(path);
        download::create_parent(&target)?;
        let mut output = File::create(&target).at("{} cannot be created.", &target)?;
        let mut input = archive.by_name(&entry.path).or_else(|_| damaged())?;
        let (_, sha256) = copy(&mut input, &mut output, &mut |count| {
            done += count;
            step(report, Step::RestoringFiles { done, total })
        })?;
        if sha256 != entry.sha256 {
            return damaged();
        }
        output.sync_all().context("The data cannot be written.")?;
    }

    // The passwords stay those of this installation, so a backup doesn't contain any...
    let mut text = |name: &str| -> Result<String> {
        let mut text = String::new();
        let mut entry = archive.by_name(name).or_else(|_| damaged())?;
        entry.read_to_string(&mut text).or_else(|_| damaged())?;
        Ok(text)
    };
    let secrets = Secrets {
        app_key: text(APP_KEY)?,
        ..secrets.clone()
    };
    config::write_new(&new.join("secrets.toml"), &secrets.to_text()?)?;
    // Ports and the place of the database belong to this computer, everything else to the journal...
    config::write_new(&new.join(SETTINGS), &config.for_this_computer(&text(SETTINGS)?)?)?;

    step(report, Step::RestoringDatabase)?;
    if config.external().is_some() {
        let Some(before) = before else {
            return known("The current data has no backup, so it cannot be replaced.", []);
        };
        return replace_database(paths, config, &secrets, file, password, before, report);
    }

    let database = new.join("mysql");
    mysql::initialize_in(paths, config, &secrets, &database)?;
    let running = mysql::start_in(paths, config, &secrets, &database)?;
    let result = import(
        paths,
        file,
        password,
        &Place::bundled(config, &secrets),
        Step::RestoringDatabase,
        report,
    )
    // An older backup must also work with this version, and it's better to find out now...
    .and_then(|()| server::migrate(paths, config, &secrets));
    mysql::stop(running, paths, config, &secrets);
    result?;
    step(report, Step::RestoringDatabase)?;

    config::write_new(&new.join("ready"), "")
}

/// Replace what is in the database on another server, or put the data from before back.
fn replace_database(
    paths: &Paths,
    config: &Config,
    secrets: &Secrets,
    file: &Path,
    password: Option<&str>,
    before: &Path,
    report: &mut Report,
) -> Result<()> {
    let place = Place::current(paths, config, secrets);
    let name = before.file_name().unwrap_or_default().to_string_lossy();
    config::write_new(&replacing(paths), &name)?;

    let result = external::clear(paths, &place)
        .and_then(|()| import(paths, file, password, &place, Step::RestoringDatabase, report))
        .and_then(|()| server::migrate(paths, config, secrets));
    if result.is_err() {
        // When this fails too, the next start tries again...
        let _ = put_back(paths, &place);
        return result;
    }

    config::write_new(&new(paths).join("ready"), "")?;
    let _ = fs::remove_file(replacing(paths));
    Ok(())
}

/// Put back the database from before a restore that failed or was interrupted.
pub(crate) fn put_back(paths: &Paths, place: &Place) -> Result<()> {
    let name = fs::read_to_string(replacing(paths)).context("The interrupted restore cannot be undone.")?;
    let before = paths.backups().join(name);
    if !before.exists() {
        return known(
            "An interrupted restore can only be undone with the file {}, which is missing.",
            [before.display().to_string()],
        );
    }
    external::clear(paths, place)?;
    import(paths, &before, None, place, Step::RestoringDatabase, &mut |_| true)?;

    fs::remove_file(replacing(paths)).context("The interrupted restore cannot be undone.")
}

/// Use other settings and passwords from now on. Both change together, even after an interruption.
pub(crate) fn switch(paths: &Paths, config: &Config, secrets: &Secrets) -> Result<()> {
    write_settings(paths, config, secrets)?;
    config::write_new(&new(paths).join("ready"), "")?;

    swap(paths)
}

fn write_settings(paths: &Paths, config: &Config, secrets: &Secrets) -> Result<()> {
    let new = new(paths);
    fs::create_dir_all(&new).at("{} cannot be created.", &new)?;
    let current = paths.config().join(SETTINGS);
    let text = fs::read_to_string(&current).at("{} cannot be read.", &current)?;
    config::write_new(&new.join("secrets.toml"), &secrets.to_text()?)?;

    config::write_new(&new.join(SETTINGS), &config.for_this_computer(&text)?)
}

/// Fill a new bundled database from `file`, and use it from now on when `check` agrees.
pub(crate) fn move_home(
    paths: &Paths,
    config: &Config,
    secrets: &Secrets,
    file: &Path,
    check: impl FnOnce(&Place, &mut Report) -> Result<()>,
    leave: impl FnOnce() -> Result<()>,
    report: &mut Report,
) -> Result<()> {
    let new = new(paths);
    let result = (|| {
        fs::create_dir_all(&new).at("{} cannot be created.", &new)?;
        step(report, Step::CopyingDatabase)?;
        let database = new.join("mysql");
        mysql::initialize_in(paths, config, secrets, &database)?;
        let running = mysql::start_in(paths, config, secrets, &database)?;
        let place = Place::bundled(config, secrets);
        let result =
            import(paths, file, None, &place, Step::CopyingDatabase, report).and_then(|()| check(&place, report));
        mysql::stop(running, paths, config, secrets);
        result?;

        write_settings(paths, config, secrets)?;
        // The copy from before the data moved away is old, but it isn't ours to delete...
        if paths.database().exists() {
            let time = chrono::Local::now().format("%Y-%m-%d-%H%M%S");
            let aside = paths.data().join(format!("mysql.old-{time}"));
            rename(&paths.database(), &aside).at("{} cannot be moved.", paths.database())?;
        }
        config::write_new(&new.join("ready"), "")
    })();
    if result.is_err() {
        let _ = mysql::remove_folder(&new);
    }
    result?;
    // From here on an interruption is completed, and nothing may go back to the old data...
    let _ = leave();

    swap(paths)
}

/// Drop a restore, whether it is complete or not. The caller puts the data from before back.
pub(crate) fn forget(paths: &Paths) -> Result<()> {
    let ready = new(paths).join("ready");
    if ready.exists() {
        fs::remove_file(&ready).at("{} cannot be deleted.", &ready)?;
    }
    mysql::remove_folder(&new(paths))?;

    mysql::remove_folder(&old(paths))
}

/// Finish or undo a restore that was interrupted, for example by a power failure.
pub(crate) fn recover(paths: &Paths) -> Result<()> {
    // These hold passwords, and only stay behind when a program was killed...
    remove_files(&paths.run(), &[".sql", ".cnf"]);

    if new(paths).join("ready").exists() {
        let _ = fs::remove_file(replacing(paths));
        return swap(paths);
    }
    if replacing(paths).exists() {
        let (config, secrets) = (Config::load(paths)?, Secrets::load(paths)?);
        put_back(paths, &Place::current(paths, &config, &secrets))?;
    }

    mysql::remove_folder(&new(paths))?;
    mysql::remove_folder(&old(paths))
}

/// Remove backups that were never completed. No other backup may be running.
pub(crate) fn remove_unfinished(paths: &Paths) {
    remove_files(&paths.backups(), &[".zip.part", ".zip.age.part"]);
}

fn remove_files(folder: &Path, endings: &[&str]) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name();
        if endings.iter().any(|ending| name.to_string_lossy().ends_with(ending)) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Put the prepared data in place. Every step can be repeated after an interruption.
fn swap(paths: &Paths) -> Result<()> {
    let (new, old) = (new(paths), old(paths));
    let data = paths.data();

    for name in [
        Path::new("mysql").to_path_buf(),
        Path::new("files").join("private"),
        Path::new("files").join("published"),
    ] {
        let (from, to, aside) = (new.join(&name), data.join(&name), old.join(&name));
        if !from.exists() {
            continue;
        }
        if to.exists() && !aside.exists() {
            download::create_parent(&aside)?;
            rename(&to, &aside).at("{} cannot be moved.", &to)?;
        }
        if to.exists() {
            // Only an empty folder that another program created since the interruption can be here...
            fs::remove_dir(&to).at("{} cannot be moved.", &to)?;
        }
        download::create_parent(&to)?;
        rename(&from, &to).at("{} cannot be moved.", &from)?;
    }

    for name in ["secrets.toml", SETTINGS] {
        let from = new.join(name);
        if from.exists() {
            rename(&from, &paths.config().join(name)).at("{} cannot be moved.", &from)?;
        }
    }

    // The bundled database holds the data again, unless the settings still name another server...
    if Config::load(paths).is_ok_and(|config| config.external().is_none()) {
        let _ = fs::remove_file(moved_file(paths));
    }

    // Without this mark, the next start only cleans up what is left...
    fs::remove_file(new.join("ready")).context("The restore cannot be completed.")?;
    let _ = mysql::remove_folder(&new);
    let _ = mysql::remove_folder(&old);

    Ok(())
}

/// Virus scanners on Windows hold new files for a moment, so try for a while.
pub(crate) fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut attempts = 50;

    loop {
        match fs::rename(from, to) {
            Err(error) if cfg!(windows) && attempts > 0 && error.kind() == std::io::ErrorKind::PermissionDenied => {
                attempts -= 1;
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            result => return result,
        }
    }
}

fn new(paths: &Paths) -> PathBuf {
    paths.data().join("restore.new")
}

/// Names the backup that undoes a restore on another server, as long as that restore is not complete.
pub(crate) fn replacing(paths: &Paths) -> PathBuf {
    paths.data().join("restore.undo")
}

/// Exists while the data is on another server, so that an old bundled database is never used by mistake.
pub(crate) fn moved_file(paths: &Paths) -> PathBuf {
    paths.config().join("moved-to-server")
}

fn old(paths: &Paths) -> PathBuf {
    paths.data().join("restore.old")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_backup(file: &Path, version: &str, names: &[&str], spoil: bool) {
        write_to(ZipWriter::new(File::create(file).unwrap()), version, names, spoil);
    }

    fn write_to<W: Write + Seek>(zip: ZipWriter<W>, version: &str, names: &[&str], spoil: bool) -> W {
        let mut writer = Writer::new(zip, true);
        for name in names {
            writer.add(name, &mut "x".as_bytes(), &mut |_| Ok(())).unwrap();
        }
        if spoil {
            writer.entries[0].sha256 = "0".repeat(64);
        }
        let contents = Contents {
            format: FORMAT,
            version: version.into(),
            created: String::new(),
            files: true,
            entries: writer.entries,
        };
        writer.zip.start_file(CONTENTS, SimpleFileOptions::default()).unwrap();
        writer.zip.write_all(&serde_json::to_vec(&contents).unwrap()).unwrap();
        writer.zip.finish().unwrap()
    }

    #[test]
    fn only_complete_and_safe_backups_are_accepted() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("a.zip");
        let good = [DATABASE, SETTINGS, APP_KEY, "files/private/a/b.pdf"];
        let try_with = |version: &str, names: &[&str], spoil: bool| {
            write_backup(&file, version, names, spoil);
            check(&file, None, &mut |_| true).map_err(|error| error.to_string())
        };

        assert_eq!(try_with("0.0.1", &good, false), Ok(4));
        assert!(try_with("0.0.1", &good, true).is_err());
        assert!(try_with("0.0.1", &good[1..], false).is_err());
        assert!(try_with("999.0.0", &good, false).unwrap_err().contains("999.0.0"));
        for path in [
            "files/../../evil",
            "files/private/../../evil",
            "/files/private/a",
            "files/other/a",
            "files/private/C:evil",
            "evil",
        ] {
            let names = [DATABASE, SETTINGS, APP_KEY, path];
            assert!(try_with("0.0.1", &names, false).is_err(), "{path}");
        }

        fs::write(&file, "not a zip").unwrap();
        assert!(check(&file, None, &mut |_| true).is_err());
    }

    #[test]
    fn a_protected_backup_needs_its_password() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("a.zip");
        let names = [DATABASE, SETTINGS, APP_KEY, "files/private/very-secret.pdf"];
        let password = "pässword 日本";
        let output = locked::writer(File::create(&file).unwrap(), password).unwrap();
        let output = write_to(ZipWriter::new_stream(output), "0.0.1", &names, false);
        locked::finish(output.into_inner()).unwrap();
        let try_with = |password| check(&file, password, &mut |_| true).map_err(|error| error.to_string());

        assert!(locked::is_locked(&file).unwrap());
        assert_eq!(try_with(Some(password)), Ok(4));
        assert!(try_with(None).unwrap_err().contains("protected"));
        assert!(try_with(Some("another one")).unwrap_err().contains("not the password"));

        // Not even the names of the files can be seen...
        let bytes = fs::read(&file).unwrap();
        assert!(!bytes.windows(6).any(|part| part == b"secret"));

        let mut changed = bytes.clone();
        let middle = bytes.len() - 100;
        changed[middle] ^= 1;
        for damaged in [&changed[..], &bytes[..bytes.len() - 1], &bytes[..60]] {
            fs::write(&file, damaged).unwrap();
            assert!(try_with(Some(password)).unwrap_err().contains("damaged"));
        }
    }

    #[test]
    fn a_short_password_is_refused() {
        assert!(locked::check_password("sevense").is_err());
        assert!(locked::check_password("日本日本日本日本").is_ok());
    }

    #[test]
    fn an_interrupted_swap_is_finished_and_an_unfinished_one_is_undone() {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths {
            app: home.path().join("app"),
            command: home.path().join("journaldock"),
            home: home.path().into(),
        };
        let put = |path: PathBuf, text: &str| {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let data = paths.data();
        let read = |path: &str| fs::read_to_string(data.join(path)).unwrap_or_default();

        // Not ready yet, so the current data stays...
        put(data.join("mysql/db"), "current");
        put(data.join("restore.new/mysql/db"), "restored");
        put(data.join("run/accounts.sql"), "password");
        put(data.join("run/control.json"), "kept");
        recover(&paths).unwrap();
        assert_eq!(read("mysql/db"), "current");
        assert_eq!(read("run/accounts.sql"), "");
        assert_eq!(read("run/control.json"), "kept");
        assert!(!data.join("restore.new").exists());

        // Interrupted after the current database was set aside...
        put(data.join("restore.old/mysql/db"), "current");
        fs::remove_dir_all(data.join("mysql")).unwrap();
        put(data.join("files/private/a"), "current");
        fs::create_dir_all(data.join("files/published")).unwrap();
        put(data.join("config/secrets.toml"), "current");
        for file in [
            "mysql/db",
            "files/private/b",
            "files/published/c",
            "secrets.toml",
            SETTINGS,
            "ready",
        ] {
            put(data.join("restore.new").join(file), "restored");
        }
        recover(&paths).unwrap();
        for file in [
            "mysql/db",
            "files/private/b",
            "files/published/c",
            "config/secrets.toml",
        ] {
            assert_eq!(read(file), "restored", "{file}");
        }
        assert!(!data.join("files/private/a").exists());
        assert!(!data.join("restore.new").exists());
        assert!(!data.join("restore.old").exists());
    }
}
