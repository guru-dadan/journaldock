# Panel and CLI

> The `--install`, `--start`, `--stop`, and `--status` commands work. The panel and the other commands are still a design.

## Windows and macOS panel

The panel opens from the tray icon on Windows or the menu bar icon on macOS. Its contents are the same on both. Closing the window doesn't stop JournalDock; **Quit** in the icon's menu stops everything.

### First use

One click is enough, like in Laragon. **Start** does everything that is still missing, in this order:

1. Download MySQL from the official server and check it. Progress is shown, and the download can be cancelled and continued later.
2. Prepare the database with its own random passwords.
3. Start the database, the application, and the background workers.
4. Open the browser.

Later, **Start** only does steps 3 and 4. Someone without internet can choose a MySQL file that was already downloaded.

On Windows, JournalDock comes as an installer or as a ZIP with the same contents. Neither includes MySQL. The installer asks for a folder, adds shortcuts, and puts everything in that one folder. The uninstaller asks before it touches any data.

### Contents

| Row | Shows | Buttons |
| --- | --- | --- |
| Database | Not downloaded, stopped, running, or error; version and port | Download, Start, Stop, Use another server |
| Application | Stopped, running, or error; version and port | Start, Stop, Open in browser |
| Background workers | Queue and scheduler | Restart |
| Storage | Active location, free space when known, and the last test result | Change location, Test connection |
| Ports | Free or in conflict, with the name of the program using them | Change port |
| Backup | Time and size of the last backup | Back up now, Restore, Open folder |
| Updates | Current version, latest version, and the last update's result | Check, Update, Go back to the previous version |

Status comes from a real check: the panel connects to MySQL and opens the application's `/up` address. A process that exists doesn't necessarily work.

## CLI commands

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
| `journaldock --backup`, `--restore <file>` | Back up and restore |
| `journaldock --rollback` | Go back to the version before the update |

`--install` doesn't register a systemd service yet, and `--status` doesn't show the workers yet.

The panel and CLI use the same core, so they must behave the same. On Ubuntu, `--install` will need `sudo` to register the service, but the service runs as its own user, not as root.

## Ports

- On first use, a free port is chosen and then **saved**, so that the address doesn't keep changing.
- If another program uses the saved port, JournalDock shows that program's name and offers a free port. It never switches silently.
- A new port is checked before it is saved. The application's address follows, and the affected parts restart.
- The bundled database's port is always for `127.0.0.1` only, in every mode.
