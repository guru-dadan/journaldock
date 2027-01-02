//! Finds new versions. Only a manifest with the signature of the key holder is believed.

use std::collections::BTreeMap;
use std::env::consts::{ARCH, OS};
use std::time::Duration;

use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};

use crate::{Error, Result, known};

pub const MANIFEST: &str = "manifest.json";
pub const SIGNATURE: &str = "manifest.json.minisig";
/// Every system that a release has a package for, with the ending of its file.
pub const SYSTEMS: [(&str, &str); 4] = [
    ("windows-x64", "zip"),
    ("linux-x64", "tar.gz"),
    ("macos-arm64", "tar.gz"),
    ("macos-x64", "tar.gz"),
];

const FORMAT: u32 = 1;
const RELEASES: &str = "https://github.com/guru-dadan/journaldock/releases";
/// The public half of the signing key. Without it, this version never offers an update.
const KEY: &str = include_str!("../update-key.pub");
/// A key and an address for trying out updates, chosen when the program is built. Releases have none.
const TEST: Option<&str> = option_env!("JOURNALDOCK_TEST_UPDATES");

/// What a release offers. Its signature covers every letter of it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub version: String,
    /// The oldest version that can go to this one directly.
    pub minimum: String,
    pub packages: BTreeMap<String, Package>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Package {
    pub size: u64,
    pub sha256: String,
}

/// A newer version that this installation can use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub version: String,
    pub package: Package,
}

impl Offer {
    pub(crate) fn file(&self) -> String {
        file_name(&self.version, system(), ending(system()))
    }

    pub(crate) fn url(&self) -> String {
        file_url(&self.version, &self.file())
    }
}

/// Whether this version can be updated, which needs the key that updates are signed with.
pub fn is_available() -> bool {
    !key().is_empty() && !ending(system()).is_empty()
}

/// The page that says what is new in a version.
pub fn notes(version: &str) -> String {
    format!("{}/tag/v{version}", address())
}

/// The newest version, or nothing when this one is the newest.
pub fn check() -> Result<Option<Offer>> {
    if !is_available() {
        return known("This version of JournalDock cannot be updated by itself.", []);
    }

    let latest = format!("{}/latest/download", address());
    // A release without a signature isn't for everyone yet...
    let Some(signature) = text(&format!("{latest}/{SIGNATURE}"))? else {
        return Ok(None);
    };
    let Some(manifest) = text(&format!("{latest}/{MANIFEST}"))? else {
        return Ok(None);
    };

    offer(
        &verified(&manifest, &signature, key())?,
        env!("CARGO_PKG_VERSION"),
        system(),
    )
}

fn offer(manifest: &Manifest, current: &str, system: &str) -> Result<Option<Offer>> {
    if numbers(&manifest.version)? <= numbers(current)? {
        return Ok(None);
    }
    if numbers(&manifest.minimum)? > numbers(current)? {
        return known(
            "JournalDock {} is available, but this version is too old to update to it directly. Install version {} first.",
            [manifest.version.clone(), manifest.minimum.clone()],
        );
    }

    // A later release may leave out a system that is no longer supported...
    Ok(manifest.packages.get(system).map(|package| Offer {
        version: manifest.version.clone(),
        package: package.clone(),
    }))
}

/// Read a manifest, after making sure that the key holder signed it.
pub fn verified(manifest: &str, signature: &str, key: &str) -> Result<Manifest> {
    let signed = PublicKey::from_base64(key)
        .and_then(|key| key.verify(manifest.as_bytes(), &Signature::decode(signature)?, false));
    if signed.is_err() {
        return known(
            "The update is not signed by the makers of JournalDock, so it is not used. Try again later.",
            [],
        );
    }

    // Look at the format first, because a newer manifest may have another shape...
    let value: serde_json::Value = serde_json::from_str(manifest).map_err(|_| unreadable())?;
    if value["format"].as_u64() != Some(FORMAT.into()) {
        return known(
            "This version of JournalDock is too old to update by itself. Install the newest one from the website.",
            [],
        );
    }
    let manifest: Manifest = serde_json::from_value(value).map_err(|_| unreadable())?;
    numbers(&manifest.version)?;
    numbers(&manifest.minimum)?;

    Ok(manifest)
}

fn unreadable() -> Error {
    Error::known("The information about the update cannot be read. Try again later.", [])
}

/// A version as numbers. Only three plain numbers are allowed, because versions also become file names.
fn numbers(version: &str) -> Result<[u32; 3]> {
    let parts: Vec<_> = version
        .split('.')
        .map(|part| part.parse().ok().filter(|number: &u32| number.to_string() == part))
        .collect();

    match parts[..] {
        [Some(major), Some(minor), Some(patch)] => Ok([major, minor, patch]),
        _ => Err(unreadable()),
    }
}

/// Download a small text, or nothing when it doesn't exist.
fn text(url: &str) -> Result<Option<String>> {
    let response = ureq::get(url)
        .header("User-Agent", "JournalDock")
        .config()
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .call();

    let text = match response {
        Ok(mut response) => response.body_mut().with_config().limit(64 * 1024).read_to_string(),
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(error) => Err(error),
    };
    text.map(Some).or_else(|error| {
        known(
            "New versions cannot be looked up. Check the internet connection, then try again. ({})",
            [error.to_string()],
        )
    })
}

pub fn file_name(version: &str, system: &str, ending: &str) -> String {
    format!("JournalDock-{version}-{system}.{ending}")
}

pub fn file_url(version: &str, file: &str) -> String {
    format!("{}/download/v{version}/{file}", address())
}

fn address() -> &'static str {
    TEST.and_then(|test| test.split_once(' '))
        .map_or(RELEASES, |(_, address)| address)
}

/// The public key, without the comment above it.
pub fn key() -> &'static str {
    match TEST.and_then(|test| test.split_once(' ')) {
        Some((key, _)) => key,
        None => KEY.lines().map(str::trim).rfind(|line| !line.is_empty()).unwrap_or(""),
    }
}

fn system() -> &'static str {
    match (OS, ARCH) {
        ("windows", "x86_64") => "windows-x64",
        ("linux", "x86_64") => "linux-x64",
        ("macos", "aarch64") => "macos-arm64",
        ("macos", "x86_64") => "macos-x64",
        _ => "",
    }
}

fn ending(system: &str) -> &'static str {
    SYSTEMS
        .iter()
        .find(|(name, _)| *name == system)
        .map_or("", |(_, ending)| ending)
}

#[cfg(test)]
mod tests {
    use minisign::{KeyAlgorithm, KeyPair};

    use super::*;

    const TEXT: &str = r#"{"format":1,"version":"0.2.0","minimum":"0.1.0",
        "packages":{"linux-x64":{"size":5,"sha256":"abc"}}}"#;

    fn signed(text: &str, pair: &KeyPair) -> String {
        minisign::sign(None, &pair.sk, text.as_bytes(), None, None)
            .unwrap()
            .into_string()
    }

    fn pair() -> KeyPair {
        KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap()
    }

    #[test]
    fn only_the_signed_manifest_is_read() {
        let (ours, other) = (pair(), pair());
        let key = ours.pk.to_base64();
        let signature = signed(TEXT, &ours);

        assert_eq!(verified(TEXT, &signature, &key).unwrap().version, "0.2.0");
        let changed = TEXT.replace("abc", "abd");
        for (text, signature, key) in [
            (changed.as_str(), signature.as_str(), key.as_str()),
            (TEXT, &signed(TEXT, &other), &key),
            (TEXT, &signature, &other.pk.to_base64()),
            (TEXT, "", &key),
            (TEXT, &signature, ""),
            (TEXT, &signature.replace("timestamp", "timestomp"), &key),
        ] {
            let error = verified(text, signature, key).unwrap_err().to_string();
            assert!(error.contains("not signed"), "{error}");
        }
    }

    #[test]
    fn a_signed_manifest_can_still_be_unusable() {
        let pair = pair();
        let read = |text: &str| verified(text, &signed(text, &pair), &pair.pk.to_base64());

        let newer = TEXT.replace("\"format\":1", "\"format\":2");
        assert!(read(&newer).unwrap_err().to_string().contains("too old"));
        for version in ["../0.2.0", "0.2", "0.2.0-rc1", "0.02.0", "+1.0.0", ""] {
            assert!(read(&TEXT.replace("0.2.0", version)).is_err(), "{version}");
        }
        assert!(read("no json").is_err());
    }

    #[test]
    fn only_newer_versions_are_offered() {
        let manifest: Manifest = serde_json::from_str(TEXT).unwrap();
        let version = |current, system| offer(&manifest, current, system).map(|offer| offer.map(|offer| offer.version));

        assert_eq!(version("0.1.0", "linux-x64").unwrap().as_deref(), Some("0.2.0"));
        assert_eq!(version("0.1.99", "linux-x64").unwrap().as_deref(), Some("0.2.0"));
        for current in ["0.2.0", "0.2.1", "0.10.0", "1.0.0"] {
            assert_eq!(version(current, "linux-x64").unwrap(), None, "{current}");
        }
        assert_eq!(version("0.1.0", "windows-x64").unwrap(), None);
        assert!(version("0.0.9", "linux-x64").unwrap_err().to_string().contains("0.1.0"));
    }

    #[test]
    fn a_missing_key_offers_nothing() {
        // The file is either empty or holds a real key, never something in between...
        assert!(key().is_empty() || PublicKey::from_base64(key()).is_ok());
    }
}
