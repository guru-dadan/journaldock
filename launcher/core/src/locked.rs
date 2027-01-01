//! Files protected with a password, in the open `age` format, so that other programs can open them too.

use std::fs::File;
use std::io::{BufReader, Read, Seek, Write};
use std::path::Path;

use age::secrecy::SecretString;
use age::stream::{StreamReader, StreamWriter};
use age::{DecryptError, Decryptor, Encryptor, scrypt};

use crate::{Context, Result, known};

/// What the name of a protected file ends with.
pub const ENDING: &str = ".age";
const START: &[u8] = b"age-encryption.org/";
const SHORTEST_PASSWORD: usize = 8;

/// Guessing a password takes 128 MB of memory per try, and so does opening a file. The library would
/// measure this computer and use more on a fast one, and then an old computer couldn't open the file.
const WORK: u8 = 17;
/// Files that other programs made may need up to 256 MB.
const MOST_WORK: u8 = 18;

/// Whether a file needs a password. The name doesn't matter, because people change it.
pub fn is_locked(file: &Path) -> Result<bool> {
    let mut start = Vec::new();
    File::open(file)
        .and_then(|file| file.take(START.len() as u64).read_to_end(&mut start))
        .at("{} cannot be read.", file)?;

    Ok(start == START)
}

/// Check a new password that was typed twice, because nobody can correct it later.
pub fn check_new(password: &str, repeated: &str) -> Result<()> {
    check_password(password)?;
    if password != repeated {
        return known("The two passwords are not the same.", []);
    }

    Ok(())
}

pub(crate) fn check_password(password: &str) -> Result<()> {
    if password.chars().count() < SHORTEST_PASSWORD {
        return known("Choose a password of at least 8 characters.", []);
    }

    Ok(())
}

/// Everything that is written to the result ends up encrypted in `output`.
/// Without `finish` at the end, the file can't be opened.
pub(crate) fn writer(output: File, password: &str) -> Result<StreamWriter<File>> {
    let mut recipient = scrypt::Recipient::new(SecretString::from(password.to_owned()));
    recipient.set_work_factor(WORK);

    Encryptor::with_recipients(std::iter::once(&recipient as _))
        .map_err(std::io::Error::other)
        .and_then(|encryptor| encryptor.wrap_output(output))
        .context("The backup cannot be written.")
}

/// Read a protected file as if it had no password. `None` means that it is damaged.
pub(crate) fn reader(file: File, password: &str) -> Result<Option<StreamReader<impl Read + Seek + use<>>>> {
    let mut identity = scrypt::Identity::new(SecretString::from(password.to_owned()));
    identity.set_max_work_factor(MOST_WORK);

    let Ok(decryptor) = Decryptor::new_buffered(BufReader::new(file)) else {
        return Ok(None);
    };
    match decryptor.decrypt(std::iter::once(&identity as _)) {
        Ok(reader) => Ok(Some(reader)),
        Err(DecryptError::DecryptionFailed | DecryptError::KeyDecryptionFailed) => {
            known("This is not the password of this backup.", [])
        }
        Err(_) => Ok(None),
    }
}

/// Finish a protected file and make sure that it is on the disk.
pub(crate) fn finish(writer: StreamWriter<File>) -> std::io::Result<File> {
    writer.finish().and_then(|mut file| file.flush().map(|()| file))
}
