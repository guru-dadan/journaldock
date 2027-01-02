# Frequently asked questions

## Does JournalDock include MySQL?

No. On first use, JournalDock downloads MySQL 9.7 from the official MySQL server, checks it, and sets it up. You don't visit the MySQL website or install anything yourself. The download is 88 to 344 MB, depending on your system, and is only needed once. After that, JournalDock works without internet.

## Is it a modified MySQL?

No, it is the official one. JournalDock leaves out the debug files and runs it with its own settings: its own port, low memory use, and only reachable from the same computer. It doesn't touch any other MySQL on that computer.

## The computer has no internet. Can I still install it?

Yes. Download the MySQL package on another computer, and choose that file in the panel, or use `--install --mysql-file FILE`. See [Database](database.md#bundled-database).

## Do I need PHP, Apache, nginx, or Node.js?

Not to run it. JournalDock is a finished program with its own web server. Only people who [build it from source](development.md) need Rust and Node.js.

## Where is my data?

In the `data` folder inside the JournalDock folder. On macOS, it is in `~/Library/Application Support/JournalDock/`. If you use [MySQL on another server](database.md#mysql-on-another-server), the database is there instead. **Back up** in the panel saves everything in one file.

## I forgot the password of a backup. Can it be recovered?

No, and nobody else can do it either. That is what protects the file when it is stolen. If the site still runs, make a new backup. See [A password for the backup](backup-and-updates.md#a-password-for-the-backup).

## Can I look inside the database?

There is no phpMyAdmin, because it would need PHP and another web server. While JournalDock runs, a desktop program such as HeidiSQL or DBeaver can connect to the bundled database from the same computer:

| Field | Value |
| --- | --- |
| Address | `127.0.0.1` |
| Port | The database port shown in the panel |
| User and database | `journaldock` |
| Password | `database_password` in `data/config/secrets.toml` |

Only look. Changing data directly bypasses the checks of the application and can damage it. Back up first if you must.

## Can other people open my journal?

Not yet. For now, the address only opens on the computer that runs JournalDock. Opening it to a network or the internet is planned.

## Can JournalDock send email?

Not yet. Sending through an SMTP service of your choice is planned. Until then, a [link from the panel or CLI](getting-started.md#when-you-forget-a-password) replaces a forgotten password.

## Can it receive submissions and publish articles?

Not yet. You can create journals with a public page. Submissions, peer review, and publishing come next, in the order of the [roadmap](../ROADMAP.md) (in Indonesian).

## Something doesn't work. What now?

The message says what happened and what you can do. [Troubleshooting](troubleshooting.md) explains the common ones, and where to find the details.

## How do I update, and is that safe for my data?

Click **Update** in the panel when it says that there is a new version, or run `journaldock --update`. The data is saved first, and the new version is tried before visitors can use it. If something doesn't work, the old version and all data come back by themselves. See [Updates](backup-and-updates.md#updates).

## How do I remove it?

- **Windows, with the installer:** uninstall it like any other program. It asks whether to delete your data too.
- **Windows, from the ZIP:** choose **Quit** in the menu of the tray icon, and delete the folder.
- **macOS:** choose **Quit** in the menu of the menu bar icon, and delete the application. Your data stays in `~/Library/Application Support/JournalDock/` until you delete that too.
- **Linux:** run `sudo ./journaldock --stop` and `sudo ./journaldock --remove-service`, and delete the folder.

Deleting the data can't be undone, so back up first if you may need it again.
