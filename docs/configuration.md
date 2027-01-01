# Configuration

> What works now: `port` in `[app]`, and everything in `[database]`. The other settings are still a design and are rejected if you add them.

All installation settings are in `data/config/`. The folder is part of `data/`, so updates don't overwrite it and backups include it.

| File | Contents | Edit it yourself? |
| --- | --- | --- |
| `journaldock.toml` | Ports, mode, database, storage | Yes |
| `secrets.toml` | Passwords and keys | Preferably through the panel or CLI |

The panel, the CLI, and a text editor all change the same files. No setting can be changed in only one of them.

What belongs to the site rather than to this computer, such as the language and the journals, is set in the browser and stored in the database.

## Example `journaldock.toml`

```toml
[app]
mode = "local"              # local, network, or public
port = 8080
url = "http://localhost:8080"

[database]
source = "bundled"          # bundled or external (another server)
port = 33070                # for bundled
memory = "low"              # low, normal, or high; for bundled

# Used when source = "external"
[database.server]
host = "db.campus.example"
port = 3306
name = "journaldock"
user = "journaldock"
tls = true

[storage]
driver = "local"            # local or s3 (S3, R2, MinIO, GCS)
path = "data/files"         # for local; may be another folder or a NAS

# Used when driver = "s3"
# bucket = "my-journal"
# region = "auto"
# endpoint = "https://ACCOUNT_ID.r2.cloudflarestorage.com"

[updates]
check = true                # only checks; installing always waits for approval
```

Database passwords and cloud keys are in `secrets.toml`, so `journaldock.toml` is safe to share when you ask for help.

## When the configuration changes

- Changes apply after the services restart. The panel offers to do that.
- `journaldock --check-config` checks the files without running anything.
- Mistakes are reported with the line number and how to fix them. JournalDock doesn't run with a wrong configuration and doesn't guess values.
- Before the panel or CLI writes, the old file is kept as `journaldock.toml.old`. Your comments are preserved.
- Changing `source` in the file **doesn't move any data**. JournalDock refuses to start with a place that the data was never moved to, and says how to [move it](database.md#moving-the-data).

## Settings that aren't here

Journal settings (name, ISSN, policies, roles, SMTP) are managed in the browser and stored in the database.
