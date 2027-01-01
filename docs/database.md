# Database

> The bundled database works. The panel, its buttons, and MySQL on another server are still a design.

JournalDock uses MySQL. There are two ways to provide it.

| | Bundled | Another server |
| --- | --- | --- |
| When to use | Almost always | When a campus, office, or cloud service already has a MySQL server |
| Is MySQL downloaded? | Yes, through the panel or CLI | No |
| Started and stopped by | JournalDock | That server's administrator |
| Data location | `data/mysql/` | On that server |
| What to fill in | Nothing | Address, port, database name, user, password |

## Bundled database

| MySQL 9.7.4.1 package | Download size |
| --- | --- |
| Windows, official ZIP | 344 MB |
| macOS, official package | 174 MB (Apple Silicon), 182 MB (Intel, version 9.7.4) |
| Linux, official minimal package | 88 MB |

Intel Macs use 9.7.4, because Oracle doesn't provide the 9.7.4.1 security release for them.

- The download always comes directly from the official MySQL server. Each JournalDock release fixes the version and SHA-256 it accepts.
- An interrupted download can continue. Debug files are left out when it is extracted.
- For a computer without internet, `--install --mysql-file FILE` accepts a package you already downloaded. The panel will have a **Choose file** button for this.
- The database is downloaded once. Updating JournalDock doesn't download it again, unless its MySQL version changes.
- The bundled MySQL's data is always on a local disk, never in a network folder.

## MySQL on another server

Set it up through the panel, `journaldock --database`, or directly in the [configuration file](configuration.md).

Before the settings are saved, **Test connection** checks that:

1. The server can be reached and the password is right.
2. The server is MySQL 9.7 or later. Older versions and MariaDB are refused with an explanation. Versions newer than the tested ones are accepted with a notice.
3. The user may create and change tables in that database.
4. The database is empty or already belongs to JournalDock. Another application's database is never touched.
5. No other JournalDock is using it.

Other rules:

- A connection to another computer must use TLS. Turning it off has to be deliberate and comes with a warning.
- Use an account with rights to one database only, not `root`.
- The panel still shows the connection's status but has no Start or Stop button for this server.
- If the connection drops, the site shows an outage page and retries. JournalDock never switches silently to the bundled database, because that would split the data.

### Moving between the bundled database and another server

1. Test the target server.
2. Stop the site and back up.
3. Copy the data, then compare each table's row count.
4. Switch. The data in the old place isn't deleted.

### Backup and rollback

Both also work with another server: the database is copied over the network before an update and put back if the update fails. For a large database, this takes longer than with the bundled one.

MySQL's backup tool (`mysqldump`) isn't available when MySQL wasn't downloaded. Backing up without it is tested in Phase 0.
