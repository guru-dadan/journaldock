# Database

JournalDock uses MySQL. There are two ways to provide it.

| | Bundled | Another server |
| --- | --- | --- |
| When to use | Almost always | When a campus, office, or cloud service already has a MySQL server |
| Is MySQL downloaded? | Yes, through the panel or CLI | Yes, but only its tools are used, for testing, moving, and backups |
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
- For a computer without internet, `--install --mysql-file FILE` accepts a package you already downloaded. The panel has a button for this too.
- The database is downloaded once. Updating JournalDock doesn't download it again, unless its MySQL version changes.
- The bundled MySQL's data is always on a local disk, never in a network folder.

## MySQL on another server

Open **Database** in the panel, or use the [command line](panel-and-cli.md):

```sh
journaldock --database test --host db.example.org --name journal --user editor
journaldock --database use-server --host db.example.org --name journal --user editor
```

Ask the server's administrator for an empty database and for an account with all rights on that database only, not `root`. In MySQL:

```sql
CREATE DATABASE journal CHARACTER SET utf8mb4;
CREATE USER 'editor'@'%' IDENTIFIED BY 'a long password' REQUIRE SSL;
GRANT ALL PRIVILEGES ON journal.* TO 'editor'@'%';
```

**Test the connection** checks the following, and so does every move:

1. The server can be reached and the password is right.
2. The server is MySQL 9.7 or later. Older versions and MariaDB are refused. Versions newer than the tested ones are accepted with a notice.
3. The user may create, change, and remove tables. Two small test tables are made and removed again.
4. The database is empty. Tables of another program are never touched.
5. No other JournalDock uses it.

Other rules:

- The connection uses TLS, unless you turn that off. Then others on the network may be able to read the data. See [Security](security.md) for checking the server's certificate.
- JournalDock never starts, stops, or configures this server.
- When the server doesn't answer, visitors see an outage page that tries again every 30 seconds. JournalDock never switches to the bundled database by itself, because that would split the data.
- The table `journaldock_installation` in the database says which installation uses it. Don't change it. A copy of the whole JournalDock folder counts as the same installation, so never run both at once with the same server.
- To change only the password, the user, or TLS, fill in the same server again and choose **Use this server**.

### Moving the data

The data can move to a server, from one server to another, and back to the bundled database. Each move goes like this:

1. Test the new place while the site still runs.
2. Stop the site and [back up](backup-and-updates.md) everything.
3. Copy the database, compare the number of rows in every table, and let the application itself log in there.
4. Use the new place, and start the site again if it was running.

Until step 4, every problem leaves JournalDock with the old place. Nothing is deleted there:

- A server that JournalDock left still has its copy. To move there again, empty that database first.
- The bundled database that JournalDock left stays in `data/mysql`. After a move back, that older copy is renamed to `data/mysql.old-…`. Delete it when you no longer need it.

### Backup and restore

**Back up** works the same with another server. **Restore** has no room to prepare the new data next to the old, so it replaces the contents of the database directly, after an automatic backup. If it fails or is interrupted, JournalDock puts that backup back, at the next start if necessary.

### When the server is gone for good

Set `source = "bundled"` in [`journaldock.toml`](configuration.md), and restore your last backup. The data then lives in the bundled database again.
