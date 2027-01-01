use std::fs;
use std::io::Read;
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::config::{Config, Memory, Secrets, write_new};
use crate::paths::Paths;
use crate::process::{Process, background};
use crate::{Context, Result, download, fail};

pub const DATABASE: &str = "journaldock";

const START_LIMIT: Duration = Duration::from_secs(120);
const STOP_LIMIT: Duration = Duration::from_secs(120);

/// The official package for this system and its SHA-256.
pub struct Package {
    pub file: &'static str,
    sha256: &'static str,
}

pub fn package() -> Result<Package> {
    let (file, sha256) = if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        (
            "mysql-9.7.4.1-winx64.zip",
            "1989c9a63674c01b0851523f6eaf21f1f4e233e678858423b5b9b6a24420b546",
        )
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        (
            "mysql-9.7.4.1-macos15-arm64.tar.gz",
            "bc0740b4d46f437209ed36d257dd08109e643ca892f01beeb549f5564f94ff26",
        )
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        // Oracle published no Intel build of the 9.7.4.1 security release...
        (
            "mysql-9.7.4-macos15-x86_64.tar.gz",
            "4d5e110fe4e8fc87d6a4c30355096914be2606687cb5818a353190764302c26a",
        )
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        (
            "mysql-9.7.4.1-linux-glibc2.28-x86_64-minimal.tar.xz",
            "ff0efe8e5eb17d9f1b59efcac34bb6037c98244e32d61624d1b4eb20f9ea676c",
        )
    } else {
        return fail("MySQL 9.7 tidak tersedia untuk komputer ini. Gunakan MySQL di server lain.");
    };

    Ok(Package { file, sha256 })
}

pub fn is_installed(paths: &Paths) -> bool {
    program(paths, "mysqld").exists()
}

/// Install MySQL from the official server, or from a package the user already downloaded.
pub fn install(paths: &Paths, package_file: Option<&Path>, progress: &mut dyn FnMut(u64, u64)) -> Result<()> {
    if is_installed(paths) {
        return Ok(());
    }

    let package = package()?;
    let downloads = paths.data().join("downloads");
    fs::create_dir_all(&downloads).context("Folder unduhan tidak dapat dibuat")?;

    let archive = match package_file {
        Some(file) => {
            download::verify(file, package.sha256)?;
            file.to_path_buf()
        }
        None => {
            // MySQL moves a release to the archive once a newer one is out...
            let urls = ["Downloads/MySQL-9.7", "archives/mysql-9.7"]
                .map(|folder| format!("https://cdn.mysql.com/{folder}/{}", package.file));
            let target = downloads.join(package.file);
            download::fetch(&urls, &target, package.sha256, progress)?;
            target
        }
    };

    let unfinished = paths.home.join("mysql.new");
    remove_folder(&unfinished)?;
    download::extract(&archive, &unfinished, is_needed)?;
    #[cfg(any(windows, target_os = "linux"))]
    copy_runtime(paths, &unfinished)?;
    fs::rename(&unfinished, paths.mysql()).context("Folder mysql tidak dapat dibuat")?;

    if package_file.is_none() {
        let _ = fs::remove_file(archive);
    }

    Ok(())
}

/// MySQL needs system libraries that a clean Windows or Ubuntu Server may not have, so the package carries them.
#[cfg(any(windows, target_os = "linux"))]
fn copy_runtime(paths: &Paths, mysql: &Path) -> Result<()> {
    let runtime = paths.app.join("runtime");

    let target = mysql.join(if cfg!(windows) { "bin" } else { "lib/private" });

    for file in fs::read_dir(&runtime).context(format!("{} tidak dapat dibaca", runtime.display()))? {
        let file = file.context("Pustaka pendukung MySQL tidak dapat dibaca")?;
        fs::copy(file.path(), target.join(file.file_name())).context("Pustaka pendukung MySQL tidak dapat disalin")?;
    }

    Ok(())
}

fn is_needed(path: &Path) -> bool {
    let text = path.to_string_lossy().replace('\\', "/");
    let unneeded_folder = [
        "docs/",
        "include/",
        "man/",
        "lib/plugin/debug/",
        "lib/debug/",
        "lib/mecab/",
    ];
    let unneeded_ending = [".pdb", ".lib", ".a", "-debug.dll", "mysqld-debug", "mysqld-debug.exe"];

    !unneeded_folder.iter().any(|folder| text.starts_with(folder))
        && !unneeded_ending.iter().any(|ending| text.ends_with(ending))
}

/// Create the data folder, accounts and empty database. An interrupted attempt leaves nothing behind.
pub fn initialize(paths: &Paths, config: &Config, secrets: &Secrets) -> Result<()> {
    if paths.database().exists() {
        return Ok(());
    }

    let unfinished = paths.data().join("mysql.new");
    remove_folder(&unfinished)?;

    let log = paths.logs().join("mysql-setup.log");
    let mut setup = Process::start(
        "Penyiapan MySQL",
        server_command(paths, config, &unfinished)?.arg("--initialize-insecure"),
        &log,
    )?;
    setup.wait(START_LIMIT);
    if !setup.exited().is_some_and(|status| status.success()) {
        setup.kill();
        return fail(format!("Database tidak dapat disiapkan. Lihat {}.", log.display()));
    }

    // MySQL runs this file before it accepts connections, so root is never reachable without a password...
    let accounts = paths.run().join("accounts.sql");
    write_new(
        &accounts,
        &format!(
            "ALTER USER 'root'@'localhost' IDENTIFIED BY '{root}';\n\
             CREATE DATABASE {DATABASE} CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_ai_ci;\n\
             CREATE USER '{DATABASE}'@'localhost' IDENTIFIED BY '{password}';\n\
             GRANT ALL PRIVILEGES ON {DATABASE}.* TO '{DATABASE}'@'localhost';\n",
            root = secrets.database_root_password,
            password = secrets.database_password,
        ),
    )?;

    let mut option = std::ffi::OsString::from("--init-file=");
    option.push(readable(paths, &accounts)?);
    let started = Process::start("MySQL", server_command(paths, config, &unfinished)?.arg(option), &log);
    let result = started.and_then(|mut server| {
        let ready = wait_until_ready(&mut server, paths, config, secrets);
        stop(server, paths, config, secrets);
        ready
    });
    let _ = fs::remove_file(accounts);
    result?;

    fs::rename(unfinished, paths.database()).context("Folder data MySQL tidak dapat dibuat")
}

pub fn start(paths: &Paths, config: &Config, secrets: &Secrets) -> Result<Process> {
    let mut server = Process::start(
        "MySQL",
        &mut server_command(paths, config, &paths.database())?,
        &paths.logs().join("mysql.log"),
    )?;

    match wait_until_ready(&mut server, paths, config, secrets) {
        Ok(()) => Ok(server),
        Err(error) => {
            stop(server, paths, config, secrets);
            Err(error)
        }
    }
}

/// Shut MySQL down cleanly, and only kill it when it stops responding.
pub fn stop(mut server: Process, paths: &Paths, config: &Config, secrets: &Secrets) {
    if server.exited().is_some() {
        return;
    }

    let _ = admin(paths, config, "root", &secrets.database_root_password, "shutdown");
    if !server.wait(STOP_LIMIT) {
        server.kill();
    }
}

/// Whether something that speaks the MySQL protocol answers on this port.
pub fn answers(port: u16) -> bool {
    let address = (Ipv4Addr::LOCALHOST, port).into();
    let Ok(mut stream) = TcpStream::connect_timeout(&address, Duration::from_secs(1)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut greeting = [0; 5];

    // A greeting has a four-byte header followed by protocol version 10...
    stream.read_exact(&mut greeting).is_ok() && greeting[4] == 10
}

fn wait_until_ready(server: &mut Process, paths: &Paths, config: &Config, secrets: &Secrets) -> Result<()> {
    let end = Instant::now() + START_LIMIT;

    while Instant::now() < end {
        if server.exited().is_some() {
            return fail(format!(
                "MySQL berhenti saat dinyalakan. Lihat folder {}.",
                paths.logs().display()
            ));
        }

        if answers(config.database.port) && admin(paths, config, DATABASE, &secrets.database_password, "ping")? {
            return Ok(());
        }
        sleep(Duration::from_millis(200));
    }

    fail("MySQL tidak siap dalam waktu yang ditentukan.")
}

fn admin(paths: &Paths, config: &Config, user: &str, password: &str, action: &str) -> Result<bool> {
    // A password on the command line would be visible to other programs...
    let options = paths.run().join("admin.cnf");
    write_new(
        &options,
        &format!(
            "[client]\nhost=127.0.0.1\nprotocol=tcp\nport={}\nuser={user}\npassword={password}\n",
            config.database.port
        ),
    )?;

    let mut argument = std::ffi::OsString::from("--defaults-file=");
    argument.push(readable(paths, &options)?);
    let output = background(readable(paths, &program(paths, "mysqladmin"))?)
        .arg(argument)
        .args(["--connect-timeout=5", action])
        .output();
    let _ = fs::remove_file(options);
    let output = output.context("mysqladmin tidak dapat dijalankan")?;

    // `ping` succeeds even when the login is refused, and says so on stderr...
    Ok(output.status.success() && !String::from_utf8_lossy(&output.stderr).contains("Access denied"))
}

fn server_command(paths: &Paths, config: &Config, data: &Path) -> Result<Command> {
    let (buffer, connections) = match config.database.memory {
        Memory::Low => ("64M", 40),
        Memory::Normal => ("256M", 100),
        Memory::High => ("1G", 200),
    };

    let mut command = background(readable(paths, &program(paths, "mysqld"))?);
    command.current_dir(readable(paths, &paths.home)?).arg("--no-defaults");
    for (option, folder) in [("--basedir=", paths.mysql().as_path()), ("--datadir=", data)] {
        let mut argument = std::ffi::OsString::from(option);
        argument.push(readable(paths, folder)?);
        command.arg(argument);
    }

    command
        .arg(format!("--port={}", config.database.port))
        .arg(format!("--innodb-buffer-pool-size={buffer}"))
        .arg(format!("--max-connections={connections}"))
        .args([
            "--bind-address=127.0.0.1",
            "--mysqlx=OFF",
            "--performance-schema=OFF",
            "--disable-log-bin",
            "--character-set-server=utf8mb4",
        ]);
    if config.database.memory == Memory::Low {
        command.args([
            "--table-open-cache=256",
            "--table-definition-cache=400",
            "--innodb-log-buffer-size=8M",
            "--key-buffer-size=1M",
        ]);
    }
    #[cfg(unix)]
    command.arg("--socket=mysql.sock");
    // The launcher watches MySQL itself, so the second process MySQL starts for that isn't needed...
    #[cfg(windows)]
    command.arg("--no-monitor");

    Ok(command)
}

/// The same location written so that MySQL can open it.
#[cfg(unix)]
fn readable(_: &Paths, path: &Path) -> Result<PathBuf> {
    Ok(path.to_path_buf())
}

/// The same location written so that MySQL can open it. On Windows, MySQL only understands the system's
/// old character set, so a folder with other letters goes by the short name Windows keeps for it.
#[cfg(windows)]
fn readable(paths: &Paths, path: &Path) -> Result<PathBuf> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;

    let is_ascii = |path: &Path| path.as_os_str().encode_wide().all(|unit| unit < 128);
    if is_ascii(path) {
        return Ok(path.to_path_buf());
    }

    let long: Vec<u16> = paths.home.as_os_str().encode_wide().chain([0]).collect();
    let mut buffer = [0_u16; 1024];
    // SAFETY: the name ends in zero, and the length given is the buffer's own.
    let length = unsafe { GetShortPathNameW(long.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    let short = PathBuf::from(std::ffi::OsString::from_wide(buffer.get(..length).unwrap_or_default()));

    if length == 0 || !is_ascii(&short) {
        return fail(format!(
            "MySQL tidak dapat membaca huruf khusus pada {}. Pindahkan JournalDock ke folder yang namanya \
             hanya memakai huruf A-Z dan angka, misalnya D:\\JournalDock.",
            paths.home.display()
        ));
    }

    Ok(short.join(path.strip_prefix(&paths.home).unwrap_or(path)))
}

fn program(paths: &Paths, name: &str) -> PathBuf {
    paths
        .mysql()
        .join("bin")
        .join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
}

fn remove_folder(folder: &Path) -> Result<()> {
    if folder.exists() {
        fs::remove_dir_all(folder).context(format!("{} tidak dapat dibersihkan", folder.display()))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_files_are_left_out() {
        for path in [
            "bin/mysqld.exe",
            "bin/mysqladmin",
            "share/english/errmsg.sys",
            "lib/plugin/x.dll",
        ] {
            assert!(is_needed(Path::new(path)), "{path}");
        }
        for path in [
            "bin/mysqld.pdb",
            "lib/mysqlclient.lib",
            "include/mysql.h",
            "lib/plugin/debug/x.dll",
        ] {
            assert!(!is_needed(Path::new(path)), "{path}");
        }
    }
}
