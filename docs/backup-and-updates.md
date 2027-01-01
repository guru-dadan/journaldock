# Backup and updates

> This is a design. It has no code yet.

## Backup

- Available in the panel and the CLI, with the same result. A backup can be restored on any supported operating system.
- One file holds the database, journal files, settings, and the application version.
- When journal files are on a NAS or in the cloud, the user chooses whether to include them or only a list of files with their SHA-256. The panel says clearly when files aren't included.
- A backup contains secret keys and reviewer identities. The panel reminds the user to keep it somewhere safe and offers a password.
- Free disk space is checked first. A backup only counts as successful after its contents have been checked.
- Before a restore, the current state is backed up, so that a wrong choice can be undone.
- Only a limited number of automatic pre-update backups is kept. Backups made by the user are never deleted automatically.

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
