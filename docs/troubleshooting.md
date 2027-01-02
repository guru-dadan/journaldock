# Troubleshooting

The panel explains what went wrong and what you can do. This page adds the longer answers. Commands are for Linux; on Windows and macOS, use `journaldock-cli` instead of `journaldock`.

## Where to look first

1. Read the whole message. The last sentence usually says what to do.
2. Click **Start** again. An interrupted download, installation, or restore continues or is undone by itself.
3. Click **Open logs**. The newest lines are at the end of each file:

| File in `data/logs` | Holds |
| --- | --- |
| `journaldock.log` | Starting, stopping, and the technical details of messages in the panel |
| `server.log` | The application |
| `worker.log` | Background work |
| `migrate.log` | Preparing the tables of the database |
| `mysql.log`, `mysql-setup.log` | The database |
| `backup.log`, `restore.log` | Saving and filling the database |

On Linux with the service, also run `journalctl -u journaldock`.

Logs can hold names of folders, so read them before you share them. Never share `data/config/secrets.toml` or a backup.

## Messages

### Port … is in use by …

Another program uses the same port, often another web server or a second JournalDock. Close that program, or open **Settings** and fill in the free port from the message. The address of the site changes along with the port of the application.

### Access is denied

Usually a virus scanner, a file explorer, or a sync program such as OneDrive has the file open. Close it and try again. If that doesn't help, check whether JournalDock is in a folder that you may change. `C:\Program Files` isn't one, and `C:\JournalDock` is.

### … cannot be started. It is missing

A file of JournalDock is gone, often because a virus scanner put it in quarantine. Restore it there, or unpack the same version of JournalDock again over the folder. Your data is in `data` and isn't part of the package, but back up that folder first.

### The download stopped

Try again; the download continues where it stopped. If the network blocks the official MySQL server, download the package on another computer, and choose **Use a downloaded MySQL file**. See [Database](database.md#bundled-database).

### … is damaged or not the official file

The MySQL file isn't exactly the one that this version of JournalDock knows. Download it again from the official MySQL server, in the version and type that [Database](database.md#bundled-database) names.

### The version from before is back

An update didn't work, so JournalDock undid it. Your data is as it was before. The message starts with the reason. Try again later, or [report the problem](#it-still-doesnt-work) with the last lines of the log.

### The update is not signed by the makers of JournalDock

Something between GitHub and your computer changed the file, or the release is being replaced at this moment. Try again in an hour, and on another network. Never install a package from elsewhere because of this message.

### An update was interrupted

Open the panel, or run any command such as `journaldock --start`. The old version and its data come back first.

### There is not enough disk space

A backup needs about as much room as the data, a restore about twice the backup, and an update about twice the database. Make room, or move old backups from `data/backups` to another disk.

### The database stopped while starting, or was not ready in time

Start it once more, because a computer that has just been turned on can be too slow. If it happens again, choose **Low** memory in **Settings**, and look at the end of `mysql.log`. Don't delete anything from `data/mysql`, because that is your database.

### The file journaldock.toml has a mistake

Someone changed the file by hand. The message shows the line. Correct it, or put back `journaldock.toml.old`, which is the version before the last change from the panel. Run `journaldock --check-config` to check the result.

### The server … does not answer

This is about [MySQL on another server](database.md#mysql-on-another-server). Check that the server is on and the network works. JournalDock never switches to its own database by itself, because your data isn't there.

### This is not the password of this backup

Check Caps Lock and the keyboard layout. Nothing has changed, and the site still runs. A [forgotten password](backup-and-updates.md#a-password-for-the-backup) can't be recovered.

## It still doesn't work

[Open an issue](https://github.com/guru-dadan/journaldock/issues) with the message, your operating system, the version from **About**, and the last lines of the log. Issues are public, so leave out names, email addresses, and passwords.
