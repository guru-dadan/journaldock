//! Signs releases. Runs on the computer of the person who holds the key, and never on GitHub.

mod publish;

use std::error::Error;
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use journaldock_launcher::{Step, download, release};
use minisign::{KeyAlgorithm, KeyPair, PublicKey, SecretKey, SecretKeyBox};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const HELP: &str = "Signs JournalDock releases.

  new-key FILE [--public FILE]   Make the signing key, protected with a password. The public half goes
                                 into launcher/core/update-key.pub
  release vVERSION [--key FILE]  Release a version: make the tag, wait for GitHub, sign, and announce it.
                                 The key is release/journaldock.key unless you name another file
  sign vVERSION --key FILE       Download a release, check its files, and sign its manifest
  sign-file FILE --key FILE      Sign a manifest that is already here
  check                          Show what JournalDock finds when it looks for a new version

The password is asked for, or read from the standard input.";

const PUBLIC_KEY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../core/update-key.pub");
const LEAST: usize = 12;
const OTHER_KEY: &str =
    "This is another key than the one in launcher/core/update-key.pub, so JournalDock would refuse the update.";

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();

    let result = match arguments[..] {
        ["new-key", file] => new_key(Path::new(file), Path::new(PUBLIC_KEY)),
        ["new-key", file, "--public", public] => new_key(Path::new(file), Path::new(public)),
        ["release", version] => {
            publish::root().and_then(|root| publish::publish(version, &root.join("release").join("journaldock.key")))
        }
        ["release", version, "--key", key] => publish::publish(version, Path::new(key)),
        ["sign", version, "--key", key] => sign_release(version, Path::new(key)),
        ["sign-file", file, "--key", key] => {
            unlock(Path::new(key)).and_then(|secret| sign(Path::new(file), &secret).map(|_| ()))
        }
        ["check"] => check(),
        _ => {
            println!("{HELP}");
            return ExitCode::from(u8::from(!matches!(arguments[..], [] | ["--help"])));
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn new_key(file: &Path, public: &Path) -> Result<()> {
    if file.exists() {
        return Err(format!(
            "{} already exists. A lost key cannot be made again, so it is kept.",
            file.display()
        )
        .into());
    }
    if fs::read_to_string(public).is_ok_and(|text| !text.trim().is_empty()) {
        return Err(format!(
            "{} already has a key. Programs that were built with it only accept updates signed with that key.",
            public.display()
        )
        .into());
    }
    let folder = file.parent().filter(|folder| !folder.as_os_str().is_empty());
    if is_in_repository(folder.unwrap_or(Path::new(".")))? && !is_ignored(file) {
        return Err("This folder belongs to a Git repository, where the key could be published by mistake. Use the folder release, which Git ignores, or one outside of it.".into());
    }

    let password = new_password()?;

    println!("Making the key...");
    let pair = KeyPair::generate_encrypted_keypair(KeyAlgorithm::Ed25519, Some(password))?;
    write_private(file, &pair.sk.to_box(Some("JournalDock signing key"))?.into_string())?;
    fs::write(public, pair.pk.to_box()?.into_string())?;

    println!("The private key is {}", file.display());
    println!("Copy it to a second place that only you can reach. Never send it or its password to anyone.");
    println!("When it is lost, existing installations can no longer update themselves.");
    println!("The public key is {}, and everyone may see that one.", public.display());
    Ok(())
}

/// Someone who types can try again, and is told what arrived, because nothing of it is visible.
fn new_password() -> Result<String> {
    let typed = std::io::stdin().is_terminal();
    if typed {
        println!("Choose a password of at least {LEAST} characters. Nothing appears while you type it.");
    }
    loop {
        let first = password("Password for the key: ")?;
        let length = first.chars().count();
        let problem = if length < LEAST {
            format!(
                "Only {length} characters arrived, and at least {LEAST} are needed. Type them, because pasting does not work in every terminal."
            )
        } else if typed && password("The same password again: ")? != first {
            "The passwords are not the same.".to_owned()
        } else {
            return Ok(first);
        };
        if !typed {
            return Err(problem.into());
        }
        println!("{problem} Try again, or press Ctrl+C to stop.\n");
    }
}

fn write_private(file: &Path, text: &str) -> Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut output = options.open(file)?;
    std::io::Write::write_all(&mut output, text.as_bytes())?;

    Ok(output.sync_all()?)
}

fn is_in_repository(folder: &Path) -> Result<bool> {
    let folder = fs::canonicalize(folder).map_err(|error| format!("{}: {error}", folder.display()))?;

    Ok(folder.ancestors().any(|folder| folder.join(".git").exists()))
}

fn is_ignored(file: &Path) -> bool {
    Command::new("git")
        .args(["check-ignore", "--quiet"])
        .arg(file)
        .status()
        .is_ok_and(|status| status.success())
}

fn sign_release(tag: &str, key: &Path) -> Result<()> {
    let folder = tempfile::tempdir()?;
    println!("{}", commit(tag));
    println!("Only sign this when you made this tag yourself and the Full Test succeeded.\n");
    let signature = sign_package(tag, &unlock(key)?, folder.path())?;

    let target = std::env::current_dir()?.join(release::SIGNATURE);
    fs::copy(signature, &target)?;
    println!("Upload this file to the release:\n{}", target.display());
    println!("Then turn off \"Set as a pre-release\" and turn on \"Set as the latest release\":");
    println!(
        "{}",
        release::notes(tag.trim_start_matches('v')).replace("/tag/", "/edit/")
    );
    Ok(())
}

/// Sign what GitHub has built, after looking at every file that the signature will vouch for.
fn sign_package(tag: &str, secret: &SecretKey, folder: &Path) -> Result<PathBuf> {
    let version = tag
        .strip_prefix('v')
        .ok_or("The version starts with a v, like v0.1.0.")?;
    let manifest = folder.join(release::MANIFEST);
    println!("Downloading version {version}...");
    fetch(version, release::MANIFEST, &manifest)?;

    let text = fs::read_to_string(&manifest)?;
    let content: release::Manifest = serde_json::from_str(&text)?;
    if content.version != version {
        return Err(format!("This manifest is for version {}, not {version}.", content.version).into());
    }
    for (system, ending) in release::SYSTEMS {
        let package = content.packages.get(system);
        let package = package.ok_or_else(|| format!("The manifest has no package for {system}."))?;
        let name = release::file_name(version, system, ending);
        let file = folder.join(&name);
        fetch(version, &name, &file)?;
        download::verify(&file, &package.sha256)?;
        if fs::metadata(&file)?.len() != package.size {
            return Err(format!("{name} has another size than the manifest says.").into());
        }
        println!("  {name}  {}", package.sha256);
    }

    println!(
        "\nVersion {version}, for installations from version {} and newer.",
        content.minimum
    );

    let signature = sign(&manifest, secret)?;
    if release::verified(&text, &fs::read_to_string(&signature)?, release::key()).is_err() {
        return Err(OTHER_KEY.into());
    }
    Ok(signature)
}

fn commit(tag: &str) -> String {
    let output = Command::new("git")
        .args(["log", "-1", "--format=%h %s (%ci)", tag, "--"])
        .output();

    match output {
        Ok(output) if output.status.success() => {
            format!(
                "The tag {tag} here is {}",
                String::from_utf8_lossy(&output.stdout).trim()
            )
        }
        _ => format!("The tag {tag} does not exist on this computer. Run git fetch --tags to compare it."),
    }
}

fn fetch(version: &str, name: &str, target: &Path) -> Result<()> {
    let mut last = 0;
    download::get(&release::file_url(version, name), target, &mut |step| {
        if let (Step::Downloading { .. }, Some(percent)) = (step, step.percent())
            && percent / 25 != last
        {
            last = percent / 25;
            println!("  {name}: {percent}%");
        }
        true
    })?;

    Ok(())
}

/// Open the key with its password.
fn unlock(key: &Path) -> Result<SecretKey> {
    let secret = fs::read_to_string(key).map_err(|error| format!("{}: {error}", key.display()))?;
    let secret = SecretKeyBox::from_string(&secret)?;

    SecretKey::from_box(secret, Some(password("Password of the key: ")?))
        .map_err(|_| "This is not the password of the key, or the key is damaged.".into())
}

/// Sign a file, and make sure that JournalDock accepts the result. Returns where the signature is.
fn sign(file: &Path, secret: &SecretKey) -> Result<PathBuf> {
    let text = fs::read_to_string(file)?;
    let version = serde_json::from_str::<release::Manifest>(&text)?.version;
    let public = PublicKey::from_secret_key(secret)?;

    let comment = format!("JournalDock {version}");
    let signature = minisign::sign(Some(&public), secret, text.as_bytes(), Some(&comment), Some(&comment))?;
    let signature = signature.into_string();
    release::verified(&text, &signature, &public.to_base64())?;

    let target = file.with_file_name(release::SIGNATURE);
    fs::write(&target, signature)?;
    Ok(target)
}

fn check() -> Result<()> {
    match release::check()? {
        Some(offer) => println!("JournalDock {} is offered as an update.", offer.version),
        None => println!("There is no signed version newer than {}.", env!("CARGO_PKG_VERSION")),
    }
    Ok(())
}

fn password(question: &str) -> Result<String> {
    if std::io::stdin().is_terminal() {
        return Ok(rpassword::prompt_password(question)?);
    }
    line()
}

fn line() -> Result<String> {
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;

    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}
