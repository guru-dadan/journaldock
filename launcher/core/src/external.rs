//! MySQL on another server, which JournalDock uses but never starts, stops, or configures.

use std::io::{BufRead, BufReader, Read};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::config::{Secrets, Server};
use crate::mysql::{self, OWNER, Place};
use crate::paths::Paths;
use crate::{Context, Result, known};

/// The oldest version that JournalDock works with, which is also the newest one it was tested with.
const TESTED: (u32, u32) = (9, 7);

/// Error numbers of MySQL.
const UNKNOWN_TABLE: u32 = 1146;
const UNREACHABLE: [u32; 4] = [2002, 2003, 2005, 2013];

/// A server that JournalDock can use.
#[derive(Debug)]
pub struct Found {
    pub version: String,
    /// Whether it is newer than every version that JournalDock was tested with.
    pub untested: bool,
}

/// What a database holds, as far as JournalDock is concerned.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Contents {
    Empty,
    /// This installation uses it.
    Active,
    /// A copy by this installation that was never completed.
    Unfinished,
    /// This installation used it once, and its data lives elsewhere now.
    Left,
    /// Another JournalDock uses it.
    Taken,
    /// Tables that have nothing to do with JournalDock.
    Foreign,
}

/// Find out whether data can move to this server. Nothing stays behind there.
pub(crate) fn test(paths: &Paths, secrets: &Secrets, place: &Place) -> Result<Found> {
    let found = version(place)?;
    match contents(paths, secrets, place)? {
        Contents::Empty | Contents::Unfinished => try_rights(paths, place)?,
        Contents::Active | Contents::Left => {
            return known(
                "The database {} still holds the data from an earlier move. Empty it first, or choose another one.",
                [place.name.clone()],
            );
        }
        Contents::Taken => {
            return known(
                "The database {} is used by another JournalDock. Choose another one.",
                [place.name.clone()],
            );
        }
        Contents::Foreign => {
            return known(
                "The database {} already has tables of another program. Choose an empty one.",
                [place.name.clone()],
            );
        }
    }

    Ok(found)
}

/// Check the version, without logging in.
pub(crate) fn version(place: &Place) -> Result<Found> {
    look_at_version(&greeting(&place.host, place.port)?)
}

/// Read the version that a server gives before anyone logs in, because old servers and MariaDB may
/// not even understand the login.
fn greeting(host: &str, port: u16) -> Result<String> {
    let unreachable = || {
        known(
            "The server {} does not answer on port {}. Check the address, the port, and the firewall.",
            [host.to_owned(), port.to_string()],
        )
    };
    let Ok(addresses) = (host, port).to_socket_addrs() else {
        return unreachable();
    };
    let connected = addresses
        .into_iter()
        .find_map(|address| TcpStream::connect_timeout(&address, Duration::from_secs(5)).ok());
    let Some(stream) = connected else {
        return unreachable();
    };
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .context("The server cannot be read")?;

    // A packet has a four-byte header. Then follow protocol version 10 and a text that ends with zero...
    let mut stream = BufReader::new(stream).take(200);
    let mut header = [0; 5];
    if stream.read_exact(&mut header).is_err() {
        return unreachable();
    }
    if header[4] == 255 {
        return known(
            "The server {} refuses connections from this computer.",
            [host.to_owned()],
        );
    }
    let mut version = Vec::new();
    if header[4] == 10 && stream.read_until(0, &mut version).is_ok() && version.pop() == Some(0) {
        return Ok(String::from_utf8_lossy(&version).into_owned());
    }

    known(
        "The program on port {} of {} is not MySQL.",
        [port.to_string(), host.to_owned()],
    )
}

fn look_at_version(version: &str) -> Result<Found> {
    let mut numbers = version
        .split(|letter: char| !letter.is_ascii_digit())
        .map(|number| number.parse().unwrap_or(0));
    let series = (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0));

    if version.to_lowercase().contains("mariadb") {
        return known("The server uses MariaDB. JournalDock needs MySQL 9.7 or newer.", []);
    }
    if series < TESTED {
        return known(
            "The server uses MySQL {}. JournalDock needs MySQL 9.7 or newer.",
            [version.to_owned()],
        );
    }

    Ok(Found {
        version: version.to_owned(),
        untested: series > TESTED,
    })
}

/// Ask something, and explain the errors that people can do something about.
pub(crate) fn ask(paths: &Paths, place: &Place, sql: &str) -> Result<Vec<Vec<String>>> {
    mysql::query(paths, place, sql)?.or_else(|(number, text)| explain(place, number, &text))
}

fn explain<T>(place: &Place, number: u32, text: &str) -> Result<T> {
    let (host, name) = (place.host.clone(), place.name.clone());

    match number {
        1045 => known("The server {} refuses this user name or password.", [host]),
        1044 | 1049 => known(
            "The database {} does not exist on the server, or this user may not open it.",
            [name],
        ),
        1142 | 1227 | 1370 => known("This user needs all rights on the database {}.", [name]),
        2026 => known(
            "No encrypted connection (TLS) to {} is possible. Ask its administrator about the certificate.",
            [host],
        ),
        number if UNREACHABLE.contains(&number) => known(
            "The server {} does not answer on port {}. Check the address, the port, and the firewall.",
            [host, place.port.to_string()],
        ),
        _ => known("The server {} reports a problem: {}", [host, text.to_owned()]),
    }
}

fn tables(paths: &Paths, place: &Place) -> Result<Vec<String>> {
    let rows = ask(
        paths,
        place,
        "SELECT table_name FROM information_schema.tables WHERE table_schema = DATABASE() ORDER BY table_name",
    )?;

    Ok(rows.into_iter().flatten().collect())
}

pub(crate) fn contents(paths: &Paths, secrets: &Secrets, place: &Place) -> Result<Contents> {
    let rows = match mysql::query(paths, place, &format!("SELECT id, state FROM {OWNER}"))? {
        Ok(rows) => rows,
        Err((UNKNOWN_TABLE, _)) if tables(paths, place)?.is_empty() => return Ok(Contents::Empty),
        Err((UNKNOWN_TABLE, _)) => return Ok(Contents::Foreign),
        Err((number, text)) => return explain(place, number, &text),
    };

    let (id, state) = match rows.first().map(Vec::as_slice) {
        Some([id, state]) => (Some(id), state.as_str()),
        _ => (None, ""),
    };
    Ok(match state {
        _ if id.is_none() || id != secrets.installation.as_ref() => Contents::Taken,
        "active" => Contents::Active,
        "copying" => Contents::Unfinished,
        _ => Contents::Left,
    })
}

/// Do once what migrations and the application do all the time.
fn try_rights(paths: &Paths, place: &Place) -> Result<()> {
    let clean = "DROP TABLE IF EXISTS journaldock_test_b, journaldock_test_a;";
    let result = ask(
        paths,
        place,
        &format!(
            "{clean}
             CREATE TABLE journaldock_test_a (id INT PRIMARY KEY, words TEXT);
             CREATE TABLE journaldock_test_b (id INT PRIMARY KEY, a INT, FOREIGN KEY (a) REFERENCES journaldock_test_a (id));
             ALTER TABLE journaldock_test_a ADD COLUMN more INT;
             CREATE INDEX journaldock_test ON journaldock_test_a (more);
             INSERT INTO journaldock_test_a (id) VALUES (1);
             UPDATE journaldock_test_a SET more = 2;
             DELETE FROM journaldock_test_a;
             {clean}"
        ),
    );
    if result.is_err() {
        let _ = mysql::query(paths, place, clean);
    }

    result.map(drop)
}

/// Mark an empty or unfinished database as this installation's, before anything is copied there.
pub(crate) fn claim(paths: &Paths, secrets: &Secrets, place: &Place) -> Result<()> {
    clear(paths, place)?;
    let id = secrets.installation.as_deref().unwrap_or_default();
    ask(
        paths,
        place,
        &format!(
            "ALTER DATABASE `{}` CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_ai_ci;
             DROP TABLE IF EXISTS {OWNER};
             CREATE TABLE {OWNER} (id VARCHAR(64) PRIMARY KEY, state VARCHAR(20) NOT NULL);
             INSERT INTO {OWNER} VALUES ('{id}', 'copying');",
            place.name
        ),
    )
    .map(drop)
}

/// Undo `claim` after a failure, so that the database is as empty as before.
pub(crate) fn abandon(paths: &Paths, place: &Place) -> Result<()> {
    clear(paths, place)?;

    ask(paths, place, &format!("DROP TABLE IF EXISTS {OWNER}")).map(drop)
}

pub(crate) fn mark(paths: &Paths, place: &Place, state: &str) -> Result<()> {
    ask(paths, place, &format!("UPDATE {OWNER} SET state = '{state}'")).map(drop)
}

/// Remove every table except the mark of the owner. Only for a database that is this installation's.
pub(crate) fn clear(paths: &Paths, place: &Place) -> Result<()> {
    let tables: Vec<_> = tables(paths, place)?
        .iter()
        .filter(|table| *table != OWNER)
        .map(|table| quoted(table))
        .collect();
    if tables.is_empty() {
        return Ok(());
    }

    let sql = format!("SET FOREIGN_KEY_CHECKS = 0; DROP TABLE {}", tables.join(", "));
    ask(paths, place, &sql).map(drop)
}

/// Every table with its number of rows, to compare two databases.
pub(crate) fn count_rows(paths: &Paths, place: &Place) -> Result<Vec<Vec<String>>> {
    let counts: Vec<_> = tables(paths, place)?
        .iter()
        .filter(|table| *table != OWNER)
        .map(|table| {
            format!(
                "SELECT '{}', COUNT(*) FROM {}",
                table.replace('\'', "''"),
                quoted(table)
            )
        })
        .collect();
    if counts.is_empty() {
        return Ok(Vec::new());
    }

    let mut rows = ask(paths, place, &counts.join(" UNION ALL "))?;
    rows.sort();
    Ok(rows)
}

/// About how many bytes the database holds.
pub(crate) fn size(paths: &Paths, place: &Place) -> Result<u64> {
    let rows = ask(
        paths,
        place,
        "SELECT CAST(COALESCE(SUM(data_length + index_length), 0) AS UNSIGNED) \
         FROM information_schema.tables WHERE table_schema = DATABASE()",
    )?;

    Ok(rows
        .into_iter()
        .flatten()
        .next()
        .and_then(|size| size.parse().ok())
        .unwrap_or(0))
}

fn quoted(name: &str) -> String {
    format!("`{}`", name.replace('`', "``"))
}

/// Refuse to start with a database that the data was never moved to, so that nobody's data gets mixed.
pub(crate) fn ensure_ours(paths: &Paths, secrets: &Secrets, place: &Place) -> Result<()> {
    match contents(paths, secrets, place)? {
        Contents::Active => Ok(()),
        _ => known(
            "The data of this JournalDock is not in the database {} on {}. Undo the last change in journaldock.toml, and move the data from the panel or with --database.",
            [place.name.clone(), place.host.clone()],
        ),
    }
}

/// Whether the server may answer when asked again a little later.
pub(crate) fn is_reachable(paths: &Paths, place: &Place) -> Result<bool> {
    Ok(!matches!(mysql::query(paths, place, "SELECT 1")?, Err((number, _)) if UNREACHABLE.contains(&number)))
}

/// The place that settings describe, for a test before they are saved.
pub(crate) fn place(paths: &Paths, server: &Server, password: &str) -> Result<Place> {
    if password.chars().any(char::is_control) {
        return known("The password has a sign that cannot be typed.", []);
    }

    Ok(Place::external(paths, server, password))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_mysql_9_7_and_newer_is_accepted() {
        assert!(!look_at_version("9.7.4").unwrap().untested);
        assert!(!look_at_version("9.7.4-cloud").unwrap().untested);
        assert!(look_at_version("10.1.0").unwrap().untested);
        for version in ["8.4.6", "9.6.0", "5.5.5-10.11.6-MariaDB", "11.8.2-MariaDB", ""] {
            assert!(look_at_version(version).is_err(), "{version}");
        }
    }
}
