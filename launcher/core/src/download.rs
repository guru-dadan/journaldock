use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::config::hex;
use crate::{Context, Error, Result, fail};

/// Download `urls` in turn into `target`, continuing a partial file, and accept only `sha256`.
pub fn fetch(urls: &[String], target: &Path, sha256: &str, progress: &mut dyn FnMut(u64, u64)) -> Result<()> {
    if target.exists() && verify(target, sha256).is_ok() {
        return Ok(());
    }

    let partial = target.with_extension("part");
    let mut last = Error::Message("There is no download address.".into());

    for url in urls {
        match transfer(url, &partial, progress) {
            Ok(()) => {
                if let Err(error) = verify(&partial, sha256) {
                    let _ = fs::remove_file(&partial);
                    last = error;
                    continue;
                }

                return fs::rename(&partial, target).context("The download cannot be saved");
            }
            Err(error) => last = error,
        }
    }

    Err(last)
}

fn transfer(url: &str, partial: &Path, progress: &mut dyn FnMut(u64, u64)) -> Result<()> {
    let start = fs::metadata(partial).map(|file| file.len()).unwrap_or(0);
    let mut request = ureq::get(url).header("User-Agent", "JournalDock");
    if start > 0 {
        request = request.header("Range", format!("bytes={start}-"));
    }

    let response = match request.call() {
        Ok(response) => response,
        // The partial file is already complete, so let the checksum decide...
        Err(ureq::Error::StatusCode(416)) => return Ok(()),
        Err(error) => return fail(format!("The download from {url} failed: {error}")),
    };

    let resumed = response.status().as_u16() == 206;
    let length = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok()?.parse().ok());
    let mut done = if resumed { start } else { 0 };
    let total = done + length.unwrap_or(0);

    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .append(resumed)
        .truncate(!resumed)
        .open(partial)
        .context("The download file cannot be created")?;
    let mut body = response.into_body().into_reader();
    let mut buffer = vec![0; 256 * 1024];

    loop {
        let count = body
            .read(&mut buffer)
            .context("The download was interrupted; run the command again to continue")?;
        if count == 0 {
            break;
        }

        file.write_all(&buffer[..count])
            .context("The download cannot be written to disk")?;
        done += count as u64;
        progress(done, total);
    }

    file.sync_all().context("The download cannot be written to disk")
}

pub fn verify(file: &Path, expected: &str) -> Result<()> {
    let mut reader = File::open(file).context(format!("{} cannot be opened", file.display()))?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut reader, &mut hasher).context("The file cannot be read")?;

    if hex(&hasher.finalize()) == expected {
        return Ok(());
    }

    fail(format!(
        "{} is damaged or not the official file (its SHA-256 does not match).",
        file.display()
    ))
}

/// Extract an archive without its top folder, keeping only the paths `wanted` accepts.
pub fn extract(archive: &Path, target: &Path, wanted: fn(&Path) -> bool) -> Result<()> {
    let file = File::open(archive).context(format!("{} cannot be opened", archive.display()))?;
    let name = archive.to_string_lossy();

    if name.ends_with(".zip") {
        return extract_zip(file, target, wanted);
    }

    if name.ends_with(".tar.gz") {
        return extract_tar(flate2::read::GzDecoder::new(file), target, wanted);
    }

    #[cfg(target_os = "linux")]
    if name.ends_with(".tar.xz") {
        return extract_tar(liblzma::read::XzDecoder::new(file), target, wanted);
    }

    fail(format!("The archive type of {name} is not supported."))
}

fn extract_zip(file: File, target: &Path, wanted: fn(&Path) -> bool) -> Result<()> {
    let broken = |error: zip::result::ZipError| Error::Message(format!("The ZIP archive is damaged: {error}"));
    let mut archive = zip::ZipArchive::new(file).map_err(broken)?;

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(broken)?;
        let Some(path) = inner_path(Path::new(entry.name().map_err(broken)?.as_ref()))? else {
            continue;
        };
        if entry.is_dir() || !wanted(&path) {
            continue;
        }

        let output = target.join(path);
        create_parent(&output)?;
        let mut file = File::create(&output).context(format!("{} cannot be created", output.display()))?;
        std::io::copy(&mut entry, &mut file).context(format!("{} cannot be extracted", output.display()))?;
    }

    Ok(())
}

fn extract_tar(reader: impl Read, target: &Path, wanted: fn(&Path) -> bool) -> Result<()> {
    let mut archive = tar::Archive::new(reader);

    for entry in archive.entries().context("The TAR archive is damaged")? {
        let mut entry = entry.context("The TAR archive is damaged")?;
        let path = entry.path().context("The TAR archive is damaged")?.into_owned();
        let Some(path) = inner_path(&path)? else { continue };
        if entry.header().entry_type().is_dir() || !wanted(&path) {
            continue;
        }

        let output = target.join(path);
        create_parent(&output)?;
        entry
            .unpack(&output)
            .context(format!("{} cannot be extracted", output.display()))?;
    }

    Ok(())
}

fn create_parent(output: &Path) -> Result<()> {
    let parent = output.parent().unwrap_or(Path::new("."));

    fs::create_dir_all(parent).context(format!("{} cannot be created", parent.display()))
}

/// Drop the archive's top folder, refusing absolute paths and `..`.
fn inner_path(path: &Path) -> Result<Option<PathBuf>> {
    let mut parts = Vec::new();

    for part in path.components() {
        match part {
            Component::Normal(part) if !part.to_string_lossy().contains([':', '\\']) => parts.push(part),
            Component::CurDir => {}
            _ => return fail(format!("The archive contains a dangerous path: {}", path.display())),
        }
    }

    Ok((parts.len() > 1).then(|| parts[1..].iter().collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dangerous_paths_are_refused() {
        for path in ["../evil", "top/../../evil", "/etc/passwd"] {
            assert!(inner_path(Path::new(path)).is_err(), "{path}");
        }

        assert_eq!(
            inner_path(Path::new("top/bin/mysqld")).unwrap(),
            Some(PathBuf::from("bin/mysqld"))
        );
        assert_eq!(inner_path(Path::new("top")).unwrap(), None);
    }

    #[test]
    fn a_changed_file_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("file");
        fs::write(&file, "abc").unwrap();

        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(verify(&file, abc).is_ok());

        fs::write(&file, "abd").unwrap();
        assert!(verify(&file, abc).is_err());
    }

    #[test]
    fn a_zip_is_extracted_without_its_top_folder() {
        let folder = tempfile::tempdir().unwrap();
        let archive = folder.path().join("a.zip");
        let mut writer = zip::ZipWriter::new(File::create(&archive).unwrap());
        for name in ["top/bin/run", "top/bin/run.pdb"] {
            writer
                .start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"x").unwrap();
        }
        writer.finish().unwrap();

        extract(&archive, &folder.path().join("out"), |path| path.extension().is_none()).unwrap();

        assert!(folder.path().join("out/bin/run").exists());
        assert!(!folder.path().join("out/bin/run.pdb").exists());
    }
}
