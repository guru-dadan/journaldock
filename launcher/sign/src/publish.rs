//! Leads a whole release: the tag, the wait for GitHub, the signature, and the announcement.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use journaldock_launcher::release;
use serde_json::Value;

use minisign::PublicKey;

use crate::{OTHER_KEY, Result, fetch, line, sign_package, unlock};

const WORKFLOW: &str = "release.yml";
const PAUSE: Duration = Duration::from_secs(30);
/// Connections that may fail in a row before the waiting stops...
const PATIENCE: u32 = 20;

/// The folder of the key and the repository, wherever in it this command was started.
pub fn root() -> Result<PathBuf> {
    Ok(PathBuf::from(run("git", &["rev-parse", "--show-toplevel"])?))
}

pub fn publish(tag: &str, key: &Path) -> Result<()> {
    let version = tag
        .strip_prefix('v')
        .ok_or("The version starts with a v, like v0.1.0.")?;
    run("gh", &["auth", "status"])?;

    let found = find(tag)?;
    if found.as_ref().is_some_and(|found| found["isPrerelease"] == false) {
        confirm(tag, version)?;
        println!("Version {version} was already released.");
        return Ok(());
    }

    let is_tagged = !run("git", &["ls-remote", "--tags", "origin", &format!("refs/tags/{tag}")])?.is_empty();
    if !is_tagged {
        check_source(tag)?;
        println!("This will be version {version}:");
        println!("  {}", run("git", &["log", "-1", "--format=%h %s (%ci)"])?);
        println!("A published version can't be changed later, only followed by a newer one.");
        print!("Type yes to publish it: ");
        std::io::stdout().flush()?;
        if line()? != "yes" {
            return Err("Nothing was published.".into());
        }
    }

    // Asked for now, so that nobody has to come back when GitHub is done...
    let secret = unlock(key)?;
    if PublicKey::from_secret_key(&secret)?.to_base64() != release::key() {
        return Err(OTHER_KEY.into());
    }

    if !is_tagged {
        if run("git", &["tag", "--list", tag])?.is_empty() {
            run("git", &["tag", "-a", tag, "-m", &format!("JournalDock {version}")])?;
        }
        run("git", &["push", "origin", &format!("refs/tags/{tag}")])?;
        println!("GitHub got the tag {tag}.");
    }
    if found.is_none() {
        wait(tag)?;
    }

    let folder = tempfile::tempdir()?;
    let signature = sign_package(tag, &secret, folder.path())?;
    let signature = signature.to_str().ok_or("The temporary folder has an unusual name.")?;
    run("gh", &["release", "upload", tag, signature, "--clobber"])?;
    run("gh", &["release", "edit", tag, "--prerelease=false", "--latest"])?;
    confirm(tag, version)?;

    println!("Version {version} is released: {}", release::notes(version));
    Ok(())
}

/// Only what is on GitHub and has the right version can become a release.
fn check_source(tag: &str) -> Result<()> {
    if !run("git", &["status", "--porcelain"])?.is_empty() {
        return Err("There are changes that are not committed. Commit and push them first.".into());
    }
    run("git", &["fetch", "--quiet", "origin", "main"])?;
    let here = run("git", &["rev-parse", "HEAD"])?;
    if here != run("git", &["rev-parse", "FETCH_HEAD"])? {
        return Err("This is not the same as main on GitHub. Switch to main, then push or pull first.".into());
    }
    let script = root()?.join("packaging").join("version.mjs");
    run("node", &[&script.to_string_lossy(), tag])?;
    let commit = format!("{tag}^{{commit}}");
    if !run("git", &["tag", "--list", tag])?.is_empty() && run("git", &["rev-parse", &commit])? != here {
        return Err(format!("The tag {tag} on this computer belongs to another commit.").into());
    }
    Ok(())
}

fn find(tag: &str) -> Result<Option<Value>> {
    let found = run(
        "gh",
        &[
            "release",
            "list",
            "--limit",
            "100",
            "--json",
            "tagName,isPrerelease,isLatest",
        ],
    )?;
    let found: Vec<Value> = serde_json::from_str(&found)?;

    Ok(found.into_iter().find(|release| release["tagName"] == tag))
}

/// Wait until GitHub has built and tested every package.
fn wait(tag: &str) -> Result<()> {
    println!("GitHub now builds and tests the packages. That takes about an hour.");
    println!("You can also close this window, and give the same command again later.");

    let (mut failures, mut shown) = (0, String::new());
    loop {
        let list = [
            "run",
            "list",
            "--workflow",
            WORKFLOW,
            "--branch",
            tag,
            "--event",
            "push",
            "--limit",
            "1",
            "--json",
            "status,conclusion,url",
        ];
        let run = match run("gh", &list) {
            Ok(text) => {
                failures = 0;
                serde_json::from_str::<Vec<Value>>(&text)?.into_iter().next()
            }
            Err(error) if failures == PATIENCE => return Err(error),
            Err(_) => {
                failures += 1;
                None
            }
        };
        if let Some(run) = run {
            let text = |name: &str| run[name].as_str().unwrap_or_default().to_owned();
            let (status, url) = (text("status"), text("url"));
            if status == "completed" && text("conclusion") == "success" {
                println!("Every package was built and tested.");
                return Ok(());
            }
            if status == "completed" {
                return Err(format!(
                    "GitHub could not finish this version, so it was not released:\n{url}\nWhen GitHub itself had a problem, choose \"Re-run failed jobs\" there and give this command again. Otherwise fix the cause and release a higher version."
                )
                .into());
            }
            if shown != status {
                println!("  {status}: {url}");
                shown = status;
            }
        }
        sleep(PAUSE);
    }
}

/// Look at the release like an installation does.
fn confirm(tag: &str, version: &str) -> Result<()> {
    let folder = tempfile::tempdir()?;
    let (manifest, signature) = (
        folder.path().join(release::MANIFEST),
        folder.path().join(release::SIGNATURE),
    );
    fetch(version, release::MANIFEST, &manifest)?;
    fetch(version, release::SIGNATURE, &signature)?;
    release::verified(
        &fs::read_to_string(manifest)?,
        &fs::read_to_string(signature)?,
        release::key(),
    )?;
    if find(tag)?.is_none_or(|found| found["isLatest"] != true) {
        return Err(format!("Version {version} is signed, but GitHub does not show it as the latest release.").into());
    }
    Ok(())
}

fn run(program: &str, arguments: &[&str]) -> Result<String> {
    let output = Command::new(program)
        .args(arguments)
        .env("GH_PROMPT_DISABLED", "1")
        .output()
        .map_err(|error| match program {
            "gh" => "GitHub CLI is missing. Install it with \"winget install --id GitHub.cli\", open a new terminal, and sign in with \"gh auth login\".".to_owned(),
            _ => format!("{program}: {error}"),
        })?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(format!("{program} {}: {reason}", arguments.join(" ")).into());
    }

    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}
