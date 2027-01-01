# Backup and updates

> Backup and restore work. Updates are still a design, and so are the parts marked *planned*.

## Backup

Click **Back up** in the panel, or run `journaldock --backup` (`journaldock-cli` on Windows and macOS). The site keeps running meanwhile. The file goes to `data/backups/`; the command can also take another location.

- One ZIP file holds the database, the journal files, the settings, the key that protects saved secrets, and the application version. It can be restored on any supported operating system.
- **Keep it somewhere safe and private.** It contains secret keys and the identities of reviewers, so anyone who gets the file can read those, unless it [has a password](#a-password-for-the-backup). Database passwords aren't included.
- Copy it to another disk or computer. A backup in the same folder is lost when the disk breaks.
- Free disk space is checked first. A backup only counts as successful after the whole file has been read back and its SHA-256 values match.
- Backups made by the user are never deleted automatically.

*Planned:* a choice to leave out journal files that are on a NAS or in the cloud.

### A password for the backup

Choose **Protect the backup with a password** in the panel, or run `journaldock --backup --password`. Do this for copies on a USB drive, in the cloud, or on someone else's computer.

- **Nobody can open the backup when the password is lost**, including the makers of JournalDock. Write the password down, and don't keep it next to the file.
- The password has at least 8 characters. Longer is better: a few unrelated words are easy to type and hard to guess.
- JournalDock asks for the password when you restore the file. It doesn't store the password and never writes it to a log.
- The whole file is encrypted, including the names of the files in it. Its name ends with `.zip.age`, because it is an ordinary ZIP file in the open [age](https://age-encryption.org) format. The `age` program can open it without JournalDock: `age --decrypt -o backup.zip backup.zip.age`.
- Making and opening such a file takes about 130 MB of memory for a moment, which makes guessing passwords slow.

The backups that JournalDock makes by itself before a restore or a move have no password, because nobody is there to type it when an interrupted restore is undone. They stay in the `data` folder, which holds the same data anyway.

## Restore

Click **Restore a backup** in the panel, or run `journaldock --restore FILE`. This replaces **all** current data.

1. The backup is checked while the site still runs. A wrong password, a damaged file, or a backup from a newer JournalDock is refused, and nothing changes.
2. The site stops, and the current data is saved as `data/backups/before-restore-….zip`, so that a wrong choice can be undone.
3. The restored data is prepared in a separate folder and tried with this version.
4. Only then do the folders change places. If anything fails before that, the current data stays as it was. If the computer stops halfway, the next start finishes or undoes the restore.

The ports and database passwords of the computer stay the same. To move to another computer, install JournalDock there and restore the backup.

## Updates through GitHub

The repository is public, so GitHub Releases can be used without an extra server.

1. A version tag triggers GitHub Actions, which builds the Windows, macOS, and Linux packages. Apple notarization of the macOS package follows once there is a developer account.
2. Every release has a manifest: the version, the SHA-256 of each file, and the MySQL version it needs. The manifest is signed on the key holder's computer before the release is published.
3. The application reads the latest manifest and tells the user about a new version. **Installing always waits for the user's approval.**
4. Once approved: download, check the signature and SHA-256, stop the services, back up, replace `app/`, migrate, then test.
5. If any step fails, the old version is restored automatically.

### Going back to the previous version

| | Automatic | Manual |
| --- | --- | --- |
| When | The update fails at any step | The update succeeded, but the user wants to go back |
| How | No user action | A button in the panel, or `--rollback` |
| Data | Nothing is lost, because the site hasn't reopened yet | Data entered after the update is lost |

- Updates don't delete or overwrite journal files, so a rollback doesn't need to restore them.
- Migrations only go forward, so going back means restoring both the program **and** the database from before the update.
- A manual rollback shows when its backup was made and asks for confirmation. The current state is backed up first.
- The previous version is kept until the next update succeeds.
- Update progress is recorded on disk. If the power fails halfway, the next start completes the rollback before running the site.
- After a rollback, the panel and CLI explain the cause and where the logs are.
