use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::sync_channel;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::config::hex;
use crate::{Context, Error, Notice, Report, Result, Step, known, step};

/// Give up when a connection stays open but sends nothing for this long.
const SILENCE_LIMIT: Duration = Duration::from_secs(60);
const UNPACKABLE: &str = "The package cannot be unpacked. Download it again.";

/// Download `urls` in turn into `target`, continuing a partial file, and accept only `sha256`.
pub fn fetch(urls: &[String], target: &Path, sha256: &str, report: &mut Report) -> Result<()> {
    if target.exists() && verify(target, sha256).is_ok() {
        return Ok(());
    }

    let partial = target.with_extension("part");
    let mut last = Error::known("There is no address to download from.", []);

    for url in urls {
        match transfer(url, &partial, report) {
            Ok(()) => {
                step(report, Step::Checking)?;
                if let Err(error) = verify(&partial, sha256) {
                    let _ = fs::remove_file(&partial);
                    last = error;
                    continue;
                }

                return fs::rename(&partial, target).at("{} cannot be written.", target);
            }
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(error) => last = error,
        }
    }

    Err(last)
}

/// Download a file that something else checks.
pub fn get(url: &str, target: &Path, report: &mut Report) -> Result<()> {
    transfer(url, target, report)
}

fn transfer(url: &str, partial: &Path, report: &mut Report) -> Result<()> {
    let start = fs::metadata(partial).map(|file| file.len()).unwrap_or(0);
    step(report, Step::Downloading { done: start, total: 0 })?;
    let mut request = ureq::get(url).header("User-Agent", "JournalDock");
    if start > 0 {
        request = request.header("Range", format!("bytes={start}-"));
    }

    let response = request
        .config()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .build()
        .call();
    let response = match response {
        Ok(response) => response,
        // The partial file is already complete, so let the checksum decide...
        Err(ureq::Error::StatusCode(416)) => return Ok(()),
        Err(error) => return interrupted(error),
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
        .at("{} cannot be written.", partial)?;

    // Reading can block for a long time, so it happens elsewhere while this thread notices a cancellation...
    let (sender, receiver) = sync_channel(16);
    let mut body = response.into_body().into_reader();
    std::thread::spawn(move || {
        loop {
            let mut buffer = vec![0; 256 * 1024];
            let part = body.read(&mut buffer).map(|count| {
                buffer.truncate(count);
                buffer
            });
            let last = part.as_ref().map_or(true, Vec::is_empty);
            if sender.send(part).is_err() || last {
                break;
            }
        }
    });

    let mut heard = Instant::now();
    loop {
        match receiver.recv_timeout(Duration::from_millis(300)) {
            Ok(Ok(part)) if part.is_empty() => break,
            Ok(Ok(part)) => {
                file.write_all(&part).at("{} cannot be written.", partial)?;
                done += part.len() as u64;
                heard = Instant::now();
            }
            Ok(Err(error)) => return interrupted(error),
            Err(_) if heard.elapsed() > SILENCE_LIMIT => return interrupted("the server stopped responding"),
            Err(_) => {}
        }
        step(report, Step::Downloading { done, total })?;
    }

    file.sync_all().at("{} cannot be written.", partial)
}

fn interrupted<T>(reason: impl ToString) -> Result<T> {
    known(
        "The download stopped. Check the internet connection, then try again to continue. ({})",
        [reason.to_string()],
    )
}

pub fn verify(file: &Path, expected: &str) -> Result<()> {
    let input = File::open(file).at("{} cannot be opened.", file)?;
    let mut reader = BufReader::with_capacity(256 * 1024, input);
    let mut hasher = Sha256::new();
    loop {
        let part = reader.fill_buf().at("{} cannot be read.", file)?;
        if part.is_empty() {
            break;
        }
        hasher.update(part);
        let count = part.len();
        reader.consume(count);
    }

    if hex(&hasher.finalize()) == expected {
        return Ok(());
    }

    known(
        "{} is damaged or not the official file (its SHA-256 does not match).",
        [file.display().to_string()],
    )
}

/// Extract an archive without its top folder, keeping only the paths `wanted` accepts.
pub fn extract(archive: &Path, target: &Path, wanted: fn(&Path) -> bool, report: &mut Report) -> Result<()> {
    let file = File::open(archive).at("{} cannot be opened.", archive)?;
    let name = archive.to_string_lossy();

    if name.ends_with(".zip") {
        return extract_zip(file, target, wanted, report);
    }

    if name.ends_with(".tar.gz") {
        return extract_tar(flate2::read::GzDecoder::new(file), target, wanted, report);
    }

    #[cfg(target_os = "linux")]
    if name.ends_with(".tar.xz") {
        return extract_tar(liblzma::read::XzDecoder::new(file), target, wanted, report);
    }

    known("{} is not a package that JournalDock can unpack.", [name.into_owned()])
}

fn extract_zip(file: File, target: &Path, wanted: fn(&Path) -> bool, report: &mut Report) -> Result<()> {
    let broken = |error: zip::result::ZipError| Error::Io {
        notice: Notice::new(UNPACKABLE, []),
        source: error.into(),
    };
    let mut archive = zip::ZipArchive::new(file).map_err(broken)?;

    for index in 0..archive.len() {
        step(report, Step::Extracting)?;
        let mut entry = archive.by_index(index).map_err(broken)?;
        let Some(path) = inner_path(Path::new(entry.name().map_err(broken)?.as_ref()))? else {
            continue;
        };
        if entry.is_dir() || !wanted(&path) {
            continue;
        }

        let output = target.join(path);
        create_parent(&output)?;
        let mut file = File::create(&output).at("{} cannot be created.", &output)?;
        std::io::copy(&mut entry, &mut file).at("{} cannot be written.", &output)?;
    }

    Ok(())
}

fn extract_tar(reader: impl Read, target: &Path, wanted: fn(&Path) -> bool, report: &mut Report) -> Result<()> {
    let mut archive = tar::Archive::new(reader);

    for entry in archive.entries().context(UNPACKABLE)? {
        step(report, Step::Extracting)?;
        let mut entry = entry.context(UNPACKABLE)?;
        let path = entry.path().context(UNPACKABLE)?.into_owned();
        let Some(path) = inner_path(&path)? else { continue };
        if entry.header().entry_type().is_dir() || !wanted(&path) {
            continue;
        }

        let output = target.join(path);
        create_parent(&output)?;
        entry.unpack(&output).at("{} cannot be written.", &output)?;
    }

    Ok(())
}

pub(crate) fn create_parent(output: &Path) -> Result<()> {
    let parent = output.parent().unwrap_or(Path::new("."));

    fs::create_dir_all(parent).at("{} cannot be created.", parent)
}

/// Drop the archive's top folder, refusing absolute paths and `..`.
pub(crate) fn inner_path(path: &Path) -> Result<Option<PathBuf>> {
    let mut parts = Vec::new();

    for part in path.components() {
        match part {
            Component::Normal(part) if !part.to_string_lossy().contains([':', '\\']) => parts.push(part),
            Component::CurDir => {}
            _ => {
                return known(
                    "The package contains a dangerous path, so it is not used: {}",
                    [path.display().to_string()],
                );
            }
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

        extract(
            &archive,
            &folder.path().join("out"),
            |path| path.extension().is_none(),
            &mut |_| true,
        )
        .unwrap();

        assert!(folder.path().join("out/bin/run").exists());
        assert!(!folder.path().join("out/bin/run.pdb").exists());
    }

    #[test]
    fn a_cancelled_download_continues_where_it_stopped() {
        const SIZE: usize = 3_000_000;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut request = vec![0; 2000];
                let length = stream.read(&mut request).unwrap();
                let request = String::from_utf8_lossy(&request[..length]).to_lowercase();
                let start = request
                    .split_once("bytes=")
                    .and_then(|(_, rest)| rest.split('-').next()?.parse().ok());
                let (status, start) = match start {
                    Some(start) => ("206 Partial Content", start),
                    None => ("200 OK", 0),
                };
                let length = SIZE - start;
                let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {length}\r\n\r\n");
                let _ = stream.write_all(&vec![b'a'; length]);
            }
        });

        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("a.zip");
        let sha256 = hex(&Sha256::digest(vec![b'a'; SIZE]));
        let urls = [url];

        let cancelled = fetch(
            &urls,
            &target,
            &sha256,
            &mut |step| !matches!(step, Step::Downloading { done, .. } if done > 500_000),
        );
        assert!(matches!(cancelled, Err(Error::Cancelled)));
        let kept = fs::metadata(target.with_extension("part")).unwrap().len();
        assert!(kept > 500_000);

        let mut first = None;
        fetch(&urls, &target, &sha256, &mut |step| {
            if let Step::Downloading { done, .. } = step {
                first.get_or_insert(done);
            }
            true
        })
        .unwrap();
        assert_eq!(first, Some(kept));
        assert!(verify(&target, &sha256).is_ok());
    }
}
