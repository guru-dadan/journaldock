//! Exchanges the program files of an installation, in steps that can be undone after any interruption.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths::Paths;
use crate::{Context, Result, backup, known, mysql};

/// The folder with everything that an update replaces.
pub(crate) fn base(paths: &Paths) -> PathBuf {
    let inner = bundle(paths).unwrap_or(&paths.app);

    inner.parent().unwrap_or(Path::new(".")).to_path_buf()
}

/// The macOS application, which is replaced as a whole.
pub(crate) fn bundle(paths: &Paths) -> Option<&Path> {
    paths
        .app
        .ancestors()
        .find(|folder| folder.extension().is_some_and(|ending| ending == "app"))
}

/// What is exchanged, and where the parts are meanwhile. The names are relative to the folders.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Exchange {
    /// Every file and folder that gets replaced.
    names: BTreeSet<String>,
    /// Those that did not exist before.
    added: BTreeSet<String>,
    /// Recognizes the old macOS application, because both change places in one step.
    identity: Option<u64>,
}

impl Exchange {
    /// Look at what is in `new`, without changing anything.
    pub fn plan(base: &Path, new: &Path) -> Result<Self> {
        let mut names = BTreeSet::new();
        for entry in fs::read_dir(new).at("{} cannot be read.", new)? {
            let name = entry.at("{} cannot be read.", new)?.file_name();
            let Some(name) = name.to_str().filter(|name| !is_reserved(name)) else {
                return known(
                    "The package contains files that do not belong in it, so it is not used.",
                    [],
                );
            };
            names.insert(name.to_owned());
        }
        let added = names.iter().filter(|name| !base.join(name).exists()).cloned().collect();
        let identity = names.iter().find_map(|name| identity(&base.join(name)));

        Ok(Self { names, added, identity })
    }

    /// Put everything from `new` in `base`, and what was there in `old`.
    pub fn apply(&self, base: &Path, new: &Path, old: &Path) -> Result<()> {
        fs::create_dir_all(old).at("{} cannot be created.", old)?;

        for name in &self.names {
            let (current, new, old) = (base.join(name), new.join(name), old.join(name));
            if self.identity.is_some() && identity(&current) == self.identity {
                trade(&current, &new).at("{} cannot be replaced.", &current)?;
                fs::rename(&new, &old).at("{} cannot be moved.", &new)?;
                continue;
            }
            // With a second name for the old program, there is a program here at every moment...
            if current.is_file() && fs::hard_link(&current, &old).is_ok() && fs::rename(&new, &current).is_ok() {
                continue;
            }
            if current.exists() {
                backup::rename(&current, &old).at("{} cannot be replaced.", &current)?;
            }
            backup::rename(&new, &current).at("{} cannot be replaced.", &current)?;
        }

        Ok(())
    }

    /// Undo `apply`, however far it came. This can be repeated too.
    pub fn undo(&self, base: &Path, new: &Path, old: &Path, trash: &Path) -> Result<()> {
        mysql::remove_folder(trash)?;
        fs::create_dir_all(trash).at("{} cannot be created.", trash)?;

        for name in &self.names {
            let (current, new, old, trash) = (base.join(name), new.join(name), old.join(name), trash.join(name));
            if self.identity.is_some() && name.ends_with(".app") {
                // Only the number says which of them is the old one...
                let place = [&new, &old].into_iter().find(|place| identity(place) == self.identity);
                if let Some(place) = place {
                    trade(&current, place).at("{} cannot be replaced.", &current)?;
                }
            } else if old.exists() {
                if old.is_file() && fs::rename(&old, &current).is_ok() {
                    continue;
                }
                if current.exists() {
                    backup::rename(&current, &trash).at("{} cannot be replaced.", &current)?;
                }
                backup::rename(&old, &current).at("{} cannot be replaced.", &current)?;
            } else if self.added.contains(name) && current.exists() {
                backup::rename(&current, &trash).at("{} cannot be replaced.", &current)?;
            }
        }

        Ok(())
    }
}

/// Names that belong to the user or to the system, which no package may replace.
fn is_reserved(name: &str) -> bool {
    let name = name.to_lowercase();

    ["data", "mysql", "mysql.new", "update"].contains(&name.as_str()) || name.starts_with("unins")
}

/// Write everything to the disk, so that a power failure later cannot leave empty files behind.
pub(crate) fn settle(folder: &Path) -> Result<()> {
    for entry in fs::read_dir(folder).at("{} cannot be read.", folder)? {
        let path = entry.at("{} cannot be read.", folder)?.path();
        let kind = fs::symlink_metadata(&path).at("{} cannot be read.", &path)?;
        if kind.is_dir() {
            settle(&path)?;
        } else if kind.is_file() {
            let mut options = fs::OpenOptions::new();
            // Windows wants to be able to write before it saves, and the others may not allow that...
            options.read(true).write(cfg!(windows));
            let file = options.open(&path).at("{} cannot be opened.", &path)?;
            file.sync_all().at("{} cannot be written.", &path)?;
        }
    }

    Ok(())
}

/// The number that a macOS application keeps when it is renamed.
#[cfg(target_os = "macos")]
fn identity(path: &Path) -> Option<u64> {
    let bundle = path.extension().is_some_and(|ending| ending == "app");

    fs::symlink_metadata(path)
        .ok()
        .filter(|_| bundle)
        .map(|folder| std::os::unix::fs::MetadataExt::ino(&folder))
}

#[cfg(not(target_os = "macos"))]
fn identity(_: &Path) -> Option<u64> {
    None
}

/// Let two applications change places in one step, so that there is one at every moment.
#[cfg(target_os = "macos")]
fn trade(one: &Path, other: &Path) -> std::io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let [one, other] = [one, other].map(|path| CString::new(path.as_os_str().as_bytes()));
    let (one, other) = (one?, other?);
    // SAFETY: both paths end with a zero and live until the call returns.
    match unsafe { libc::renamex_np(one.as_ptr(), other.as_ptr(), libc::RENAME_SWAP) } {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error()),
    }
}

#[cfg(not(target_os = "macos"))]
fn trade(_: &Path, _: &Path) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 3] = ["app", "JournalDock.app", "program"];

    struct Places {
        _folder: tempfile::TempDir,
        base: PathBuf,
        new: PathBuf,
        old: PathBuf,
        trash: PathBuf,
    }

    fn places() -> Places {
        let folder = tempfile::tempdir().unwrap();
        let base = folder.path().join("JournalDock é");
        let work = base.join("update");
        for (place, text) in [(&base, "old"), (&work.join("new"), "new")] {
            fs::create_dir_all(place.join("app")).unwrap();
            fs::create_dir_all(place.join("JournalDock.app/Contents")).unwrap();
            fs::write(place.join("app/server"), text).unwrap();
            fs::write(place.join("JournalDock.app/Contents/x"), text).unwrap();
            fs::write(place.join("program"), text).unwrap();
        }
        fs::write(base.join("app/only-old"), "old").unwrap();
        fs::write(work.join("new/extra"), "new").unwrap();

        Places {
            new: work.join("new"),
            old: work.join("old-1"),
            trash: work.join("trash"),
            base,
            _folder: folder,
        }
    }

    fn contents(base: &Path) -> Vec<String> {
        [
            "app/server",
            "JournalDock.app/Contents/x",
            "program",
            "extra",
            "app/only-old",
        ]
        .map(|name| fs::read_to_string(base.join(name)).unwrap_or_default())
        .to_vec()
    }

    const OLD: [&str; 5] = ["old", "old", "old", "", "old"];

    #[test]
    fn the_programs_change_places_and_back() {
        let places = places();
        let plan = Exchange::plan(&places.base, &places.new).unwrap();

        plan.apply(&places.base, &places.new, &places.old).unwrap();
        assert_eq!(contents(&places.base), ["new", "new", "new", "new", ""]);
        assert_eq!(contents(&places.old), OLD);

        for _ in 0..2 {
            plan.undo(&places.base, &places.new, &places.old, &places.trash)
                .unwrap();
            assert_eq!(contents(&places.base), OLD);
        }
    }

    /// Stop after every single move, in both directions.
    #[test]
    fn an_exchange_can_be_undone_from_every_point() {
        let count = NAMES.len() + 1;
        for stop in 0..=count {
            for half in [false, true] {
                let places = places();
                let plan = Exchange::plan(&places.base, &places.new).unwrap();
                let part = |names: Vec<String>| Exchange {
                    names: names.into_iter().collect(),
                    ..plan.clone()
                };
                let names: Vec<_> = plan.names.iter().cloned().collect();
                let done = part(names[..stop].to_vec());
                done.apply(&places.base, &places.new, &places.old).unwrap();
                if half && let Some(name) = names.get(stop).filter(|name| places.base.join(name).exists()) {
                    let (current, old) = (places.base.join(name), places.old.join(name));
                    if current.is_file() {
                        fs::hard_link(current, old).unwrap();
                    } else if plan.identity.is_some() && name.ends_with(".app") {
                        trade(&current, &places.new.join(name)).unwrap();
                    } else {
                        fs::rename(current, old).unwrap();
                    }
                }

                // The undo can be interrupted as well...
                part(names[..stop / 2].to_vec())
                    .undo(&places.base, &places.new, &places.old, &places.trash)
                    .unwrap();
                plan.undo(&places.base, &places.new, &places.old, &places.trash)
                    .unwrap();
                assert_eq!(contents(&places.base), OLD, "{stop} {half}");
            }
        }
    }

    #[test]
    fn a_package_cannot_touch_the_data() {
        for name in ["data", "MySQL", "update", "unins000.exe"] {
            let places = places();
            fs::write(places.new.join(name), "x").unwrap();
            assert!(Exchange::plan(&places.base, &places.new).is_err(), "{name}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_running_program_can_be_replaced() {
        let places = places();
        let program = places.base.join("program.exe");
        let system = std::env::var("SystemRoot").unwrap();
        fs::copy(Path::new(&system).join("System32/PING.EXE"), &program).unwrap();
        fs::write(places.new.join("program.exe"), "new").unwrap();
        let mut running = crate::process::background(&program)
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();

        let plan = Exchange::plan(&places.base, &places.new).unwrap();
        plan.apply(&places.base, &places.new, &places.old).unwrap();
        assert_eq!(fs::read(&program).unwrap(), b"new");
        plan.undo(&places.base, &places.new, &places.old, &places.trash)
            .unwrap();
        assert!(fs::metadata(&program).unwrap().len() > 1000);
        assert!(running.try_wait().unwrap().is_none());

        running.kill().unwrap();
        running.wait().unwrap();
    }
}
