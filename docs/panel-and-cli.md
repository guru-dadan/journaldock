# Panel and CLI

> **What works now:** the panel with one-click start, stop, changing ports, changing a password, backup, and restore, and the commands `--install`, `--start`, `--stop`, `--quit`, `--status`, `--set-port`, `--set-db-port`, `--reset-password`, `--backup`, and `--restore`. Everything marked *planned* below is still a design, and so are the other commands.

## Windows and macOS panel

The panel opens from the tray icon on Windows or the menu bar icon on macOS. Its contents are the same on both. Closing the window doesn't stop JournalDock; **Quit** in the icon's menu stops everything. Opening the panel again shows the window that is already open.

The panel only gives orders. The services run in a separate program, so the site stays up if the panel crashes, and services started from the command line show up in the panel too.

### First use

One click is enough, like in Laragon. **Start** does everything that is still missing, in this order:

1. Download MySQL from the official server and check it. Progress is shown, and the download can be cancelled and continued later.
2. Prepare the database with its own random passwords.
3. Start the database, the application, and the background workers.
4. Open the browser, at the [setup](getting-started.md) if that hasn't been done yet.

Later, **Start** only does steps 3 and 4. Someone without internet can choose a MySQL file that was already downloaded.

On Windows, JournalDock comes as an installer or as a ZIP with the same contents. Neither includes MySQL.

- The installer needs no administrator rights. It asks for a folder (`C:\JournalDock` unless you change it), puts everything there, adds shortcuts, and lets only you and administrators open the folder.
- It refuses to install over an existing JournalDock. Back up, uninstall, and install the new version instead, until updates work.
- The uninstaller stops JournalDock and asks whether to delete the data as well. If you don't choose that, the `data` folder stays, and installing into the same folder uses it again.

On macOS, drag JournalDock from the `.dmg` to Applications. Its data is in `~/Library/Application Support/JournalDock/`, and stays there when the application is deleted.

### Contents

The panel shows whether the database and the application run, and on which port. Its buttons are **Start** or **Stop**, **Open in browser**, **Back up**, **Restore a backup**, **Change ports**, **Change a password**, **Open logs**, and **About**.

*Planned:*

| Row | Shows | Buttons |
| --- | --- | --- |
| Database | Version | Use another server |
| Background workers | Queue and scheduler | Restart |
| Storage | Active location, free space when known, and the last test result | Change location, Test connection |
| Backup | Time and size of the last backup | Open folder |
| Updates | Current version, latest version, and the last update's result | Check, Update, Go back to the previous version |

Status comes from a real check: the panel connects to MySQL and opens the application's `/up` address. A process that exists doesn't necessarily work.

## CLI commands

On Windows and macOS the program is called `journaldock-cli`, because those systems would treat `journaldock` as the same file as the panel, `JournalDock`. On Ubuntu it is `journaldock`.

| Command | Purpose |
| --- | --- |
| `journaldock --install` | Download the database, prepare the data, and register a systemd service |
| `journaldock --update` | Check, back up, update, and test |
| `journaldock --status` | Status of the database, application, workers, and ports |
| `journaldock --start`, `--stop`, `--restart` | Control the services |
| `journaldock --set-port 8080` | Change the application's port |
| `journaldock --set-db-port 33070` | Change the database port |
| `journaldock --database` | Show, test, change, and move the database |
| `journaldock --check-config` | Check the configuration files |
| `journaldock --storage` | Show, test, change, and move the file location |
| `journaldock --backup [file]`, `--restore <file>` | [Back up and restore](backup-and-updates.md). `--restore` asks first; `--yes` skips the question |
| `journaldock --reset-password EMAIL` | Show a link that lets this user choose a new password, once, within 30 minutes |
| `journaldock --quit` | Stop everything and close the panel |
| `journaldock --rollback` | Go back to the version before the update |

`--install` doesn't register a systemd service yet, and `--status` doesn't show the workers yet. In a terminal, `--start` offers to install the database when it is missing. Until the [setup](getting-started.md) is done, `--start` also shows the link that opens it, even when JournalDock is already running.

The panel and CLI use the same core, so they must behave the same. On Ubuntu, `--install` will need `sudo` to register the service, but the service runs as its own user, not as root.

## Ports

- On first use, a free port is chosen and then **saved**, so that the address doesn't keep changing.
- If another program uses the saved port, JournalDock names that program when the system allows it, and suggests a free port. It never switches silently.
- A new port is checked before it is saved. The application's address follows, and the affected parts restart.
- The bundled database's port is always for `127.0.0.1` only, in every mode.
