# Backup and updates

> Backup, restore, and updates work. The parts marked *planned* are still a design.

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

## Updates

JournalDock looks for a new version on GitHub when the panel opens, and once a day after that. It only downloads two small files for this, and sends nothing about your journals. Without internet it stays silent. **A new version is never installed without your approval.**

| | Panel | Command |
| --- | --- | --- |
| Look for a new version | By itself | `journaldock --update --check` |
| Update | **Update**, and confirm | `journaldock --update` |
| Go back to the version before | **Settings**, then **Go back to version …** | `journaldock --rollback` |

The command is `journaldock-cli` on Windows and macOS. When JournalDock [runs as a service](panel-and-cli.md#starting-with-a-linux-server), put `sudo` before it. `--yes` skips the question.

### What happens

1. The new version is downloaded and checked while the site still runs. It must be [signed by the makers of JournalDock](security.md#signed-updates).
2. The site stops. The database and the settings are saved as `data/backups/before-update-….zip`, and the bundled database is also copied as it is.
3. The program files are replaced.
4. The new version updates the database, and its pages are tried on an address that no visitor knows. No email is sent meanwhile.
5. Only when all of that works does the site open again.

**If any step fails, the old version and all data come back by themselves**, and JournalDock tells why. Nothing is lost, because nobody could use the site meanwhile. If the computer stops halfway, the same happens the next time JournalDock starts.

Journal files aren't part of this. An update never changes them, so they aren't copied either. For your own safety copy, [make a backup](#backup).

An update needs free disk space for about twice the database. This is checked first.

### Going back later

You can also go back when the update worked but you don't like the new version.

- The database returns to the moment of the update. **Everything that was changed in it since then is lost**, except in `data/backups/before-rollback-….zip`, which is made first. That backup belongs to the newer version, so you can only restore it after updating again.
- Journal files that were added since then stay.
- You can go back one version, until the next update succeeds. The older version and its `before-update` backup are removed then. Backups that you made yourself are never removed.

### When updating isn't possible

- **On a Mac**, move JournalDock to the Applications folder first. It can't update itself from the `.dmg`. macOS may also refuse to let an application replace itself. In that case the old version comes back; download the new one from GitHub and replace JournalDock in Applications. This has only been tried on GitHub's test machines.
- **On Linux**, the programs must belong either to root, in a folder that only root can change, or to the user of the service.
- The list of installed apps in Windows keeps showing the version that was first installed. **About** in the panel shows the real one.
- An update doesn't replace MySQL yet.
