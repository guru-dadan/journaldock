use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::config::{Config, Memory, Secrets, Server, write_new};
use crate::paths::Paths;
use crate::process::{Process, background};
use crate::{Context, Error, Report, Result, Step, download, known, logged, step};

pub const DATABASE: &str = "journaldock";
/// Says which installation uses a database on another server.
pub(crate) const OWNER: &str = "journaldock_installation";

const START_LIMIT: Duration = Duration::from_secs(120);
const STOP_LIMIT: Duration = Duration::from_secs(120);

/// A database, and how to log in to it.
pub(crate) struct Place {
    pub host: String,
    pub port: u16,
    pub name: String,
    user: String,
    password: String,
    /// Whether an unencrypted connection is refused. Nothing is said about the bundled one.
    tls: Option<bool>,
    /// A certificate that the server's own must be signed with. Its name is checked then too.
    authority: Option<PathBuf>,
}

impl Place {
    pub fn bundled(config: &Config, secrets: &Secrets) -> Self {
        Self {
            host: "127.0.0.1".into(),
            port: config.database.port,
            name: DATABASE.into(),
            user: DATABASE.into(),
            password: secrets.database_password.clone(),
            tls: None,
            authority: None,
        }
    }

    pub fn external(paths: &Paths, server: &Server, password: &str) -> Self {
        let authority = paths.config().join("database-ca.pem");

        Self {
            host: server.host.clone(),
            port: server.port,
            name: server.name.clone(),
            user: server.user.clone(),
            password: password.into(),
            tls: Some(server.tls),
            authority: (server.tls && authority.exists()).then_some(authority),
        }
    }

    /// The database that the settings name.
    pub fn current(paths: &Paths, config: &Config, secrets: &Secrets) -> Self {
        match config.external() {
            Some(server) => Self::external(paths, server, secrets.server_password.as_deref().unwrap_or_default()),
            None => Self::bundled(config, secrets),
        }
    }

    pub fn url(&self) -> String {
        let host = match self.host.contains(':') {
            true => format!("[{}]", self.host),
            false => self.host.clone(),
        };
        let mut url = format!(
            "mysql://{}:{}@{host}:{}/{}",
            encoded(&self.user),
            encoded(&self.password),
            self.port,
            self.name
        );
        match (&self.authority, self.tls) {
            (Some(file), _) => {
                url.push_str("?ssl-mode=verify_identity&ssl-ca=");
                url.push_str(&encoded(&file.to_string_lossy()));
            }
            (None, Some(true)) => url.push_str("?ssl-mode=required"),
            (None, _) => {}
        }

        url
    }

    fn options(&self, paths: &Paths) -> Result<String> {
        let mut text = format!(
            "[client]\nhost={}\nprotocol=tcp\nport={}\nuser={}\npassword={}\n",
            quoted(&self.host),
            self.port,
            quoted(&self.user),
            quoted(&self.password)
        );
        match (&self.authority, self.tls) {
            (Some(file), _) => {
                let file = readable(paths, file)?;
                text.push_str(&format!(
                    "ssl-mode=VERIFY_IDENTITY\nssl-ca={}\n",
                    quoted(&file.to_string_lossy())
                ));
            }
            (None, Some(true)) => text.push_str("ssl-mode=REQUIRED\n"),
            (None, _) => {}
        }

        Ok(text)
    }
}

/// Text for a URL, where only letters and digits mean themselves.
fn encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte.is_ascii_alphanumeric() {
            true => char::from(byte).to_string(),
            false => format!("%{byte:02X}"),
        })
        .collect()
}

/// A value for MySQL's option files, where `#` and `\` mean something.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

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
        return known("MySQL 9.7 is not available for this computer.", []);
    };

    Ok(Package { file, sha256 })
}

pub fn is_installed(paths: &Paths) -> bool {
    program(paths, "mysqld").exists()
}

/// Install MySQL from the official server, or from a package the user already downloaded.
pub fn install(paths: &Paths, package_file: Option<&Path>, report: &mut Report) -> Result<()> {
    if is_installed(paths) {
        return Ok(());
    }

    let package = package()?;
    let downloads = paths.data().join("downloads");
    fs::create_dir_all(&downloads).at("{} cannot be created.", &downloads)?;

    let archive = match package_file {
        Some(file) => {
            step(report, Step::Checking)?;
            download::verify(file, package.sha256)?;
            file.to_path_buf()
        }
        None => {
            // MySQL moves a release to the archive once a newer one is out...
            let urls = ["Downloads/MySQL-9.7", "archives/mysql-9.7"]
                .map(|folder| format!("https://cdn.mysql.com/{folder}/{}", package.file));
            let target = downloads.join(package.file);
            download::fetch(&urls, &target, package.sha256, report)?;
            target
        }
    };

    // The user of a service may only write inside the folder that root made for MySQL...
    let target = paths.mysql();
    let prepared = target.exists();
    let unfinished = if prepared {
        target.join("new")
    } else {
        paths.home.join("mysql.new")
    };
    remove_folder(&unfinished)?;
    download::extract(&archive, &unfinished, is_needed, report)?;
    #[cfg(any(windows, target_os = "linux"))]
    copy_runtime(paths, &unfinished)?;
    if prepared {
        move_contents(&unfinished, &target)?;
    } else {
        fs::rename(&unfinished, &target).at("{} cannot be created.", &target)?;
    }

    if package_file.is_none() {
        let _ = fs::remove_file(archive);
    }

    Ok(())
}

/// Move everything one folder up. `bin` goes last, because MySQL counts as installed once it is there.
fn move_contents(from: &Path, to: &Path) -> Result<()> {
    let context = "{} cannot be written.";
    let mut names = Vec::new();
    for entry in fs::read_dir(from).at(context, to)? {
        names.push(entry.at(context, to)?.file_name());
    }
    names.sort_by_key(|name| name == "bin");

    for name in names {
        let target = to.join(&name);
        // An earlier attempt may have stopped halfway...
        if target.is_dir() {
            remove_folder(&target)?;
        }
        fs::rename(from.join(&name), target).at(context, to)?;
    }

    fs::remove_dir(from).at(context, to)
}

/// MySQL needs system libraries that a clean Windows or Linux may not have, so the package carries them.
#[cfg(any(windows, target_os = "linux"))]
fn copy_runtime(paths: &Paths, mysql: &Path) -> Result<()> {
    let runtime = paths.app.join("runtime");

    let target = mysql.join(if cfg!(windows) { "bin" } else { "lib/private" });

    for file in fs::read_dir(&runtime).at("{} cannot be read.", &runtime)? {
        let file = file.at("{} cannot be read.", &runtime)?;
        fs::copy(file.path(), target.join(file.file_name())).at("{} cannot be written.", &target)?;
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
    initialize_in(paths, config, secrets, &unfinished)?;

    fs::rename(unfinished, paths.database()).at("{} cannot be created.", paths.database())
}

pub(crate) fn initialize_in(paths: &Paths, config: &Config, secrets: &Secrets, data: &Path) -> Result<()> {
    let log = paths.logs().join("mysql-setup.log");
    let mut setup = Process::start(
        "MySQL setup",
        server_command(paths, config, data)?.arg("--initialize-insecure"),
        &log,
    )?;
    setup.wait(START_LIMIT);
    if !setup.exited().is_some_and(|status| status.success()) {
        setup.kill();
        return logged(
            "The database cannot be prepared. Try again, or look in {} for the reason.",
            &log,
        );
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
    let started = Process::start("MySQL", server_command(paths, config, data)?.arg(option), &log);
    let result = started.and_then(|mut server| {
        let ready = wait_until_ready(&mut server, paths, config, secrets);
        stop(server, paths, config, secrets);
        ready
    });
    let _ = fs::remove_file(accounts);

    result
}

pub fn start(paths: &Paths, config: &Config, secrets: &Secrets) -> Result<Process> {
    start_in(paths, config, secrets, &paths.database())
}

pub(crate) fn start_in(paths: &Paths, config: &Config, secrets: &Secrets, data: &Path) -> Result<Process> {
    let mut server = Process::start(
        "MySQL",
        &mut server_command(paths, config, data)?,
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

    let _ = shut_down(paths, config, secrets);
    if !server.wait(STOP_LIMIT) {
        server.kill();
    }
}

/// Ask the bundled server to stop. Only the one of this installation knows the password.
pub(crate) fn shut_down(paths: &Paths, config: &Config, secrets: &Secrets) -> Result<bool> {
    let root = Place {
        user: "root".into(),
        password: secrets.database_root_password.clone(),
        ..Place::bundled(config, secrets)
    };

    admin(paths, &root, "shutdown")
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
            return logged(
                "The database stopped while starting. Start it once more, or look in the folder {} for the reason.",
                &paths.logs(),
            );
        }

        if answers(config.database.port) && admin(paths, &Place::bundled(config, secrets), "ping")? {
            return Ok(());
        }
        sleep(Duration::from_millis(200));
    }

    logged(
        "The database was not ready in time. The computer may be busy. Start it once more, or look in the folder {} for the reason.",
        &paths.logs(),
    )
}

pub(crate) fn admin(paths: &Paths, place: &Place, action: &str) -> Result<bool> {
    let (mut command, _login) = client(paths, place, "mysqladmin")?;
    let output = command
        .args(["--connect-timeout=5", action])
        .output()
        .at("{} cannot be started.", program(paths, "mysqladmin"))?;

    // `ping` succeeds even when the login is refused, and says so on stderr...
    Ok(output.status.success() && !String::from_utf8_lossy(&output.stderr).contains("Access denied"))
}

/// A file with a password that exists only as long as the program that reads it.
struct Login(PathBuf);

impl Drop for Login {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn client(paths: &Paths, place: &Place, name: &str) -> Result<(Command, Login)> {
    static COUNT: AtomicU32 = AtomicU32::new(0);

    // A password on the command line would be visible to other programs...
    let number = COUNT.fetch_add(1, Ordering::Relaxed);
    let login = Login(paths.run().join(format!("{name}-{}-{number}.cnf", std::process::id())));
    write_new(&login.0, &place.options(paths)?)?;

    let mut argument = std::ffi::OsString::from("--defaults-file=");
    argument.push(readable(paths, &login.0)?);
    let mut command = background(readable(paths, &program(paths, name))?);
    command.arg(argument);

    Ok((command, login))
}

/// Pass the whole database as SQL to `read`, as it was at one moment, while the site keeps running.
pub(crate) fn dump(paths: &Paths, place: &Place, read: impl FnOnce(&mut dyn Read) -> Result<()>) -> Result<()> {
    let (mut command, _login) = client(paths, place, "mysqldump")?;
    // Who uses a server says nothing about the journal...
    command.arg(format!("--ignore-table={}.{OWNER}", place.name)).args([
        "--single-transaction",
        "--quick",
        "--routines",
        "--triggers",
        "--hex-blob",
        "--no-tablespaces",
        "--set-gtid-purged=OFF",
        "--default-character-set=utf8mb4",
        &place.name,
    ]);

    exchange(
        paths,
        command,
        "backup.log",
        "The database cannot be saved. Look in {} for the reason.",
        |_, output| output.map_or(Ok(()), |output| read(output)),
    )
}

/// Run the SQL that `write` produces, with the rights of the application only.
pub(crate) fn import(paths: &Paths, place: &Place, write: impl FnOnce(&mut dyn Write) -> Result<()>) -> Result<()> {
    let (mut command, _login) = client(paths, place, "mysql")?;
    // A backup must not be able to run programs through the client...
    command.stdin(Stdio::piped()).args([
        "--binary-mode",
        "--skip-system-command",
        "--default-character-set=utf8mb4",
        &place.name,
    ]);

    exchange(
        paths,
        command,
        "restore.log",
        "The database cannot be filled. Look in {} for the reason.",
        |input, _| input.map_or(Ok(()), |mut input| write(&mut input)),
    )
}

/// What MySQL answers, or its error number and message.
pub(crate) type Answer = std::result::Result<Vec<Vec<String>>, (u32, String)>;

/// Run SQL that returns a few plain values.
pub(crate) fn query(paths: &Paths, place: &Place, sql: &str) -> Result<Answer> {
    let (mut command, _login) = client(paths, place, "mysql")?;
    let output = command
        .args(["--connect-timeout=10", "--batch", "--skip-column-names"])
        .args(["--default-character-set=utf8mb4", "--execute", sql, &place.name])
        .stdin(Stdio::null())
        .output()
        .at("{} cannot be started.", program(paths, "mysql"))?;
    if output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout);
        return Ok(Ok(text
            .lines()
            .map(|line| line.split('\t').map(str::to_owned).collect())
            .collect()));
    }

    // An error looks like "ERROR 1045 (28000): Access denied for user..."
    let text = String::from_utf8_lossy(&output.stderr);
    let text = text
        .lines()
        .find(|line| line.starts_with("ERROR"))
        .unwrap_or(text.trim());
    let number = text.split_whitespace().nth(1).and_then(|number| number.parse().ok());

    Ok(Err((number.unwrap_or(0), text.to_owned())))
}

fn exchange(
    paths: &Paths,
    mut command: Command,
    log: &str,
    problem: &str,
    work: impl FnOnce(Option<std::process::ChildStdin>, Option<&mut std::process::ChildStdout>) -> Result<()>,
) -> Result<()> {
    let log = paths.logs().join(log);
    let errors = fs::File::create(&log).at("{} cannot be written.", &log)?;
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(errors)
        .spawn()
        .at(problem, &log)?;

    let result = work(child.stdin.take(), child.stdout.as_mut());
    if matches!(result, Err(Error::Cancelled)) {
        let _ = child.kill();
    }
    drop(child.stdout.take());
    let status = child.wait().at(problem, &log)?;

    // When the program gave up, its log explains more than the broken connection to it...
    match result {
        Err(Error::Cancelled) => Err(Error::Cancelled),
        _ if !status.success() => logged(problem, &log),
        result => result,
    }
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
/// old character set, so a folder with other letters is reached through a link with a plain name.
#[cfg(windows)]
fn readable(paths: &Paths, path: &Path) -> Result<PathBuf> {
    if path.to_str().is_some_and(str::is_ascii) {
        return Ok(path.to_path_buf());
    }

    Ok(windows::link(&paths.home)?.join(path.strip_prefix(&paths.home).unwrap_or(path)))
}

/// Remove what `readable` left outside the installation. MySQL must have stopped.
pub fn release(paths: &Paths) {
    #[cfg(windows)]
    windows::unlink(&paths.home);
    #[cfg(not(windows))]
    let _ = paths;
}

#[cfg(windows)]
mod windows {
    use std::fs;
    use std::path::{Path, PathBuf};

    use sha2::{Digest, Sha256};

    use crate::config::hex;
    use crate::{Result, known};

    /// A folder link that needs no administrator rights. It only points to `home` and holds no data.
    pub fn link(home: &Path) -> Result<PathBuf> {
        let link = location(home)?;
        if leads_to(&link, home) {
            return Ok(link);
        }

        if !connect(&link, home) {
            return known(
                "MySQL cannot read the special letters in {}. Move JournalDock to a folder on a local drive \
                 whose name only uses the letters A-Z, such as D:\\JournalDock.",
                [home.display().to_string()],
            );
        }

        Ok(link)
    }

    fn connect(link: &Path, home: &Path) -> bool {
        // Another installation that stops now can remove the shared parent folder in between, so try again...
        (0..20).any(|attempt| {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            // This removes an outdated link, never the folder it points to, and fails on a folder with contents...
            let _ = fs::remove_dir(link);
            let _ = link.parent().map(fs::create_dir_all);

            // Other users of this computer can write here too, so trust the link only after following it...
            junction::create(home, link).is_ok() && leads_to(link, home)
        })
    }

    pub fn unlink(home: &Path) {
        if let Ok(link) = location(home)
            && leads_to(&link, home)
        {
            let _ = fs::remove_dir(&link);
            // Only succeeds once no other installation has a link here...
            let _ = link.parent().map(fs::remove_dir);
        }
    }

    fn location(home: &Path) -> Result<PathBuf> {
        let Some(shared) = std::env::var_os("ProgramData") else {
            return known(
                "Windows did not say where its ProgramData folder is. Restart the computer, then try again.",
                [],
            );
        };
        let name = hex(&Sha256::digest(home.as_os_str().as_encoded_bytes())[..8]);

        Ok(PathBuf::from(shared).join("JournalDock").join(name))
    }

    fn leads_to(link: &Path, home: &Path) -> bool {
        matches!((fs::canonicalize(link), fs::canonicalize(home)), (Ok(link), Ok(home)) if link == home)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_folder_with_special_letters_gets_a_plain_link() {
            let folder = tempfile::tempdir().unwrap();
            let home = folder.path().join("Jurnal é 日本");
            fs::create_dir(&home).unwrap();
            fs::write(home.join("file"), "x").unwrap();

            let path = link(&home).unwrap();
            assert!(path.to_str().unwrap().is_ascii());
            assert_eq!(fs::read_to_string(path.join("file")).unwrap(), "x");
            assert_eq!(link(&home).unwrap(), path);

            unlink(&home);
            assert!(!path.exists());
            assert!(home.join("file").exists());
        }

        #[test]
        fn a_link_to_another_folder_is_replaced() {
            let folder = tempfile::tempdir().unwrap();
            let (home, other) = (folder.path().join("é"), folder.path().join("other"));
            fs::create_dir(&home).unwrap();
            fs::create_dir(&other).unwrap();
            let path = location(&home).unwrap();
            assert!(connect(&path, &other));

            assert!(leads_to(&link(&home).unwrap(), &home));
            assert!(other.exists());
            unlink(&home);
        }
    }
}

fn program(paths: &Paths, name: &str) -> PathBuf {
    paths
        .mysql()
        .join("bin")
        .join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
}

pub(crate) fn remove_folder(folder: &Path) -> Result<()> {
    if folder.exists() {
        fs::remove_dir_all(folder).at("{} cannot be cleared.", folder)?;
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

    #[test]
    fn any_password_reaches_the_server_unchanged() {
        let place = Place {
            host: "2001:db8::1".into(),
            port: 3306,
            name: "journal".into(),
            user: "me@db".into(),
            password: "a#b\\n\"c' %/é".into(),
            tls: Some(true),
            authority: None,
        };

        assert_eq!(
            place.url(),
            "mysql://me%40db:a%23b%5Cn%22c%27%20%25%2F%C3%A9@[2001:db8::1]:3306/journal?ssl-mode=required"
        );
        assert_eq!(quoted(&place.password), "\"a#b\\\\n\\\"c' %/é\"");
    }
}
