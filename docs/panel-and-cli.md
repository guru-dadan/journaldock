# Panel and CLI

> **What works now:** the panel with one-click start, stop, settings, moving the database, changing a password, backup, restore, and updates, and the commands `--install`, `--start`, `--stop`, `--restart`, `--quit`, `--status`, `--check-config`, `--set-port`, `--set-db-port`, `--set-memory`, `--database`, `--reset-password`, `--backup`, `--restore`, `--update`, and `--rollback`. On Linux, the systemd service and `--remove-service` work too. Everything marked *planned* below is still a design, and so are the other commands.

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
- It refuses to install over an existing JournalDock. Use **Update** in the panel instead.
- The uninstaller stops JournalDock and asks whether to delete the data as well. If you don't choose that, the `data` folder stays, and installing into the same folder uses it again.

On macOS, drag JournalDock from the `.dmg` to Applications. Its data is in `~/Library/Application Support/JournalDock/`, and stays there when the application is deleted.

### Contents

The panel shows whether the database, the application, and the background workers run, and on which ports. Its buttons are **Start** or **Stop**, **Open in browser**, **Back up**, **Restore a backup**, **Settings** (ports and memory), **Database** ([another server](database.md)), **Change a password**, **Open logs**, and **About**. When there is a new version, **Update** appears at the top. After an update, **Settings** has a button to [go back](backup-and-updates.md#going-back-later).

*Planned:*

| Row | Shows | Buttons |
| --- | --- | --- |
| Storage | Active location, free space when known, and the last test result | Change location, Test connection |
| Backup | Time and size of the last backup | Open folder |

When something fails, the panel says what happened and what you can do, in the language of the system. **Open logs** appears under the message when the logs explain more. See [Troubleshooting](troubleshooting.md).

Status comes from a real check: the panel connects to MySQL and opens the application's `/up` address. A process that exists doesn't necessarily work.

## Linux desktop panel

*Planned:* `journaldock-gui`, the same panel as on Windows and macOS, in the same package as the command. Some Linux desktops don't show tray icons, so everything must also work from the window, including quitting.

## CLI commands

On Windows and macOS the program is called `journaldock-cli`, because those systems would treat `journaldock` as the same file as the panel, `JournalDock`. On Linux it is `journaldock`. The architecture page lists [all program names](architecture.md#program-names).

| Command | Purpose |
| --- | --- |
| `journaldock --install` | Download the database, and prepare the data. With `sudo` on Linux, also [start with the computer](#starting-with-a-linux-server) |
| `journaldock --remove-service` | Undo that on Linux. The program and its data stay |
| `journaldock --update [--check] [--yes]` | [Update](backup-and-updates.md#updates) to the newest version, or only look for it with `--check` |
| `journaldock --status` | Status of the database, application, workers, and ports |
| `journaldock --start`, `--stop`, `--restart` | Control the services |
| `journaldock --set-port 8080` | Change the application's port |
| `journaldock --set-db-port 33070` | Change the database port |
| `journaldock --set-memory low` | Change how much memory the bundled database uses: `low`, `normal`, or `high` |
| `journaldock --database` | Show where the data is |
| `journaldock --database test`, `use-server`, `use-bundled` | Test a server, [move the data](database.md) there, or move it back. The password is asked for |
| `journaldock --check-config` | Check the configuration files |
| `journaldock --storage` | Show, test, change, and move the file location |
| `journaldock --backup [--password] [file]`, `--restore <file>` | [Back up and restore](backup-and-updates.md). `--password` asks for a password that protects the file, and `--restore` asks for it again. `--restore` also asks whether to replace the data; `--yes` skips that question |
| `journaldock --reset-password EMAIL` | Show a link that lets this user choose a new password, once, within 30 minutes |
| `journaldock --quit` | Stop everything and close the panel |
| `journaldock --rollback [--yes]` | Go back to the version and the data from before the last update |

Passwords are typed without being shown. A script can send one through the standard input, but not as an argument, because other programs could see it there.

In a terminal, `--start` offers to install the database when it is missing. Until the [setup](getting-started.md) is done, `--start` also shows the link that opens it, even when JournalDock is already running.

The panel and CLI use the same core, so they must behave the same.

## Background workers

The queue worker and the scheduler do work that visitors don't wait for. When one of them stops, it is started again after 1 second, then 5, 15, and 60 seconds if it keeps stopping. The site stays up meanwhile. When the database or the application stops, JournalDock stops as a whole and tells why.

## Starting with a Linux server

`sudo ./journaldock --install` registers a systemd service, so that JournalDock starts with the server and again after a crash. Without `sudo`, `--install` doesn't register anything.

- **The service never runs as root.** It runs as the person who typed `sudo`. If you are signed in as root, it gets its own user, `journaldock`. That user can't read `/root`, so put the folder somewhere else, such as `/opt`.
- Only `data/` and `mysql/` are given to that user. The only file outside the folder is `/etc/systemd/system/journaldock.service`.
- From then on, commands that stop or start JournalDock need `sudo`: `--start`, `--stop`, `--restart`, `--set-port`, `--set-db-port`, `--restore`, `--update`, and `--rollback`. Without it they do nothing, and show the right command.
- One server can have one JournalDock service. It can hold many journals.
- After moving the folder, run `sudo ./journaldock --install` again.
- Before deleting the folder, run `sudo ./journaldock --remove-service`.
- To see what the service reported, run `journalctl -u journaldock`.

## Ports

- On first use, a free port is chosen and then **saved**, so that the address doesn't keep changing.
- If another program uses the saved port, JournalDock names that program when the system allows it, and suggests a free port. It never switches silently.
- A new port is checked before it is saved. The application's address follows, and the affected parts restart.
- The bundled database's port is always for `127.0.0.1` only, in every mode.
