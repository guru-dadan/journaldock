//! One ZIP file holds everything a journal needs on another computer, on any supported system.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::config::{self, Config, Secrets, hex};
use crate::mysql::Place;
use crate::paths::Paths;
use crate::{Context, Error, Report, Result, Step, disk, download, external, fail, known, mysql, server, step};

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
    entries: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    path: String,
    size: u64,
    sha256: String,
}

/// Where a backup goes when the user doesn't choose: a name that sorts by time.
pub fn default_file(paths: &Paths, prefix: &str) -> PathBuf {
    let time = chrono::Local::now().format("%Y-%m-%d-%H%M%S");

    paths.backups().join(format!("{prefix}-{time}.zip"))
}

/// Write a backup of the running database and check it. `target` only appears once it is complete.
pub(crate) fn create(
    paths: &Paths,
    config: &Config,
    secrets: &Secrets,
    target: &Path,
    report: &mut Report,
) -> Result<()> {
    if target.exists() {
        return known(
            "{} already exists. Choose another name.",
            [target.display().to_string()],
        );
    }

    let folder = target.parent().filter(|folder| !folder.as_os_str().is_empty());
    let folder = folder.unwrap_or(Path::new("."));
    fs::create_dir_all(folder).context(format!("{} cannot be created", folder.display()))?;
    let database = match config.external() {
        Some(_) => external::size(paths, &Place::current(paths, config, secrets))?,
        None => disk::size(&paths.database().join(mysql::DATABASE))?,
    };
    disk::ensure_room(folder, database + disk::size(&paths.files())?)?;

    let mut name = target.as_os_str().to_owned();
    name.push(".part");
    let unfinished = PathBuf::from(name);
    let result = write(paths, config, secrets, &unfinished, report).and_then(|()| {
        check(&unfinished, report)?;
        fs::rename(&unfinished, target).context(format!("{} cannot be written", target.display()))
    });
    if result.is_err() {
        let _ = fs::remove_file(unfinished);
    }

    result
}

fn write(paths: &Paths, config: &Config, secrets: &Secrets, target: &Path, report: &mut Report) -> Result<()> {
    let mut writer = Writer {
        zip: ZipWriter::new(config::create_private(target)?),
        entries: Vec::new(),
    };

    // The database goes first: a file that it mentions is already stored by then...
    step(report, Step::SavingDatabase)?;
    mysql::dump(paths, &Place::current(paths, config, secrets), |output| {
        writer.add(DATABASE, output, &mut |_| step(report, Step::SavingDatabase))
    })?;

    let settings = paths.config().join(SETTINGS);
    let settings = fs::read(&settings).context(format!("{} cannot be read", settings.display()))?;
    writer.add(SETTINGS, &mut settings.as_slice(), &mut |_| Ok(()))?;
    writer.add(APP_KEY, &mut secrets.app_key.as_bytes(), &mut |_| Ok(()))?;

    let total = disk::size(&paths.files())?;
    let mut done = 0;
    for folder in FILE_FOLDERS {
        let mut files = Vec::new();
        list(&paths.files().join(folder), &format!("files/{folder}"), &mut files)?;
        for (name, file) in files {
            let mut input = File::open(&file).context(format!("{} cannot be read", file.display()))?;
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

    for entry in fs::read_dir(folder).context(format!("{} cannot be read", folder.display()))? {
        let entry = entry.context(format!("{} cannot be read", folder.display()))?;
        let path = entry.path();
        let Ok(name) = entry.file_name().into_string() else {
            return fail(format!("The name of {} cannot be saved in a backup.", path.display()));
        };
        let name = format!("{prefix}/{name}");
        let kind = entry
            .file_type()
            .context(format!("{} cannot be read", path.display()))?;

        if kind.is_dir() {
            list(&path, &name, files)?;
        } else if kind.is_file() {
            files.push((name, path));
        } else {
            return fail(format!("{} is a link, which a backup cannot hold.", path.display()));
        }
    }

    Ok(())
}

struct Writer {
    zip: ZipWriter<File>,
    entries: Vec<Entry>,
}

impl Writer {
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

    fn finish(mut self) -> Result<()> {
        let contents = Contents {
            format: FORMAT,
            version: env!("CARGO_PKG_VERSION").into(),
            created: chrono::Local::now().to_rfc3339(),
            entries: self.entries,
        };
        let text = serde_json::to_vec_pretty(&contents).map_err(|error| Error::Message(error.to_string()))?;
        self.zip
            .start_file(CONTENTS, SimpleFileOptions::default())
            .map_err(unwritable)?;
        self.zip.write_all(&text).context("The backup cannot be written")?;

        let file = self.zip.finish().map_err(unwritable)?;
        file.sync_all().context("The backup cannot be written")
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
        let count = input.read(&mut buffer).context("The data cannot be read")?;
        if count == 0 {
            return Ok((size, hex(&hash.finalize())));
        }
        hash.update(&buffer[..count]);
        output
            .write_all(&buffer[..count])
            .context("The data cannot be written")?;
        size += count as u64;
        progress(count as u64)?;
    }
}

/// Read a whole backup and compare it with its own list. Returns the size of its contents.
pub fn check(file: &Path, report: &mut Report) -> Result<u64> {
    let mut archive = open(file)?;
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
    if !complete || archive.len() != names.len() {
        return damaged();
    }

    Ok(total)
}

fn open(file: &Path) -> Result<ZipArchive<File>> {
    let file = File::open(file).context(format!("{} cannot be read", file.display()))?;

    ZipArchive::new(file).or_else(|_| damaged())
}

fn contents(archive: &mut ZipArchive<File>) -> Result<Contents> {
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
    Error::Message(format!("The backup cannot be written: {error}"))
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
pub(crate) fn import(paths: &Paths, file: &Path, place: &Place, now: Step, report: &mut Report) -> Result<()> {
    let mut archive = open(file)?;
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
    before: Option<&Path>,
    report: &mut Report,
) -> Result<()> {
    let result = prepare(paths, config, secrets, file, before, report);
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
    before: Option<&Path>,
    report: &mut Report,
) -> Result<()> {
    let new = new(paths);
    let mut archive = open(file)?;
    let contents = contents(&mut archive)?;
    let total = contents
        .entries
        .iter()
        .filter(|entry| entry.path.starts_with("files/"))
        .map(|entry| entry.size)
        .sum();
    let mut done = 0;

    for folder in FILE_FOLDERS {
        let folder = new.join("files").join(folder);
        fs::create_dir_all(&folder).context(format!("{} cannot be created", folder.display()))?;
    }
    for entry in &contents.entries {
        let Some(path) = destination(&entry.path)? else {
            continue;
        };
        let target = new.join("files").join(path);
        download::create_parent(&target)?;
        let mut output = File::create(&target).context(format!("{} cannot be created", target.display()))?;
        let mut input = archive.by_name(&entry.path).or_else(|_| damaged())?;
        let (_, sha256) = copy(&mut input, &mut output, &mut |count| {
            done += count;
            step(report, Step::RestoringFiles { done, total })
        })?;
        if sha256 != entry.sha256 {
            return damaged();
        }
        output.sync_all().context("The data cannot be written")?;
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
            return fail("The current data has no backup.");
        };
        return replace_database(paths, config, &secrets, file, before, report);
    }

    let database = new.join("mysql");
    mysql::initialize_in(paths, config, &secrets, &database)?;
    let running = mysql::start_in(paths, config, &secrets, &database)?;
    let result = import(
        paths,
        file,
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
    before: &Path,
    report: &mut Report,
) -> Result<()> {
    let place = Place::current(paths, config, secrets);
    let name = before.file_name().unwrap_or_default().to_string_lossy();
    config::write_new(&replacing(paths), &name)?;

    let result = external::clear(paths, &place)
        .and_then(|()| import(paths, file, &place, Step::RestoringDatabase, report))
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
fn put_back(paths: &Paths, place: &Place) -> Result<()> {
    let name = fs::read_to_string(replacing(paths)).context("The interrupted restore cannot be undone")?;
    let before = paths.backups().join(name);
    if !before.exists() {
        return known(
            "An interrupted restore can only be undone with the file {}, which is missing.",
            [before.display().to_string()],
        );
    }
    external::clear(paths, place)?;
    import(paths, &before, place, Step::RestoringDatabase, &mut |_| true)?;

    fs::remove_file(replacing(paths)).context("The interrupted restore cannot be undone")
}

/// Use other settings and passwords from now on. Both change together, even after an interruption.
pub(crate) fn switch(paths: &Paths, config: &Config, secrets: &Secrets) -> Result<()> {
    write_settings(paths, config, secrets)?;
    config::write_new(&new(paths).join("ready"), "")?;

    swap(paths)
}

fn write_settings(paths: &Paths, config: &Config, secrets: &Secrets) -> Result<()> {
    let new = new(paths);
    fs::create_dir_all(&new).context(format!("{} cannot be created", new.display()))?;
    let current = paths.config().join(SETTINGS);
    let text = fs::read_to_string(&current).context(format!("{} cannot be read", current.display()))?;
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
        fs::create_dir_all(&new).context(format!("{} cannot be created", new.display()))?;
        step(report, Step::CopyingDatabase)?;
        let database = new.join("mysql");
        mysql::initialize_in(paths, config, secrets, &database)?;
        let running = mysql::start_in(paths, config, secrets, &database)?;
        let place = Place::bundled(config, secrets);
        let result = import(paths, file, &place, Step::CopyingDatabase, report).and_then(|()| check(&place, report));
        mysql::stop(running, paths, config, secrets);
        result?;

        write_settings(paths, config, secrets)?;
        // The copy from before the data moved away is old, but it isn't ours to delete...
        if paths.database().exists() {
            let time = chrono::Local::now().format("%Y-%m-%d-%H%M%S");
            let aside = paths.data().join(format!("mysql.old-{time}"));
            rename(&paths.database(), &aside).context(format!("{} cannot be moved", paths.database().display()))?;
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
    remove_files(&paths.backups(), &[".zip.part"]);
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
    let unmovable = |path: &Path| format!("{} cannot be moved", path.display());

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
            rename(&to, &aside).context(unmovable(&to))?;
        }
        if to.exists() {
            // Only an empty folder that another program created since the interruption can be here...
            fs::remove_dir(&to).context(unmovable(&to))?;
        }
        download::create_parent(&to)?;
        rename(&from, &to).context(unmovable(&from))?;
    }

    for name in ["secrets.toml", SETTINGS] {
        let from = new.join(name);
        if from.exists() {
            rename(&from, &paths.config().join(name)).context(unmovable(&from))?;
        }
    }

    // The bundled database holds the data again, unless the settings still name another server...
    if Config::load(paths).is_ok_and(|config| config.external().is_none()) {
        let _ = fs::remove_file(moved_file(paths));
    }

    // Without this mark, the next start only cleans up what is left...
    fs::remove_file(new.join("ready")).context("The restore cannot be completed")?;
    let _ = mysql::remove_folder(&new);
    let _ = mysql::remove_folder(&old);

    Ok(())
}

/// Virus scanners on Windows hold new files for a moment, so try for a while.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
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
fn replacing(paths: &Paths) -> PathBuf {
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
        let mut writer = Writer {
            zip: ZipWriter::new(File::create(file).unwrap()),
            entries: Vec::new(),
        };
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
            entries: writer.entries,
        };
        writer.zip.start_file(CONTENTS, SimpleFileOptions::default()).unwrap();
        writer.zip.write_all(&serde_json::to_vec(&contents).unwrap()).unwrap();
        writer.zip.finish().unwrap();
    }

    #[test]
    fn only_complete_and_safe_backups_are_accepted() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("a.zip");
        let good = [DATABASE, SETTINGS, APP_KEY, "files/private/a/b.pdf"];
        let try_with = |version: &str, names: &[&str], spoil: bool| {
            write_backup(&file, version, names, spoil);
            check(&file, &mut |_| true).map_err(|error| error.to_string())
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
        assert!(check(&file, &mut |_| true).is_err());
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
