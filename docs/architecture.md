# Architecture

> The server, the launcher core, the panel, and a small CLI exist. Updates are still a design.

## Package contents

```text
JournalDock/
├── JournalDock.exe      Panel and tray icon; see the names on other systems below
├── journaldock-cli.exe  Command for the terminal
├── app/                 JournalDock server, templates, assets, translations
├── docs/                Documentation, readable offline
├── licenses/            Component licenses
├── mysql/               Not in the ZIP; appears once the bundled database is downloaded
└── data/                Created on first use; never overwritten
    ├── mysql/           Database
    ├── files/           Default location for journal files
    │   ├── private/     Manuscripts and review files; never public
    │   └── published/   Published PDF and HTML
    ├── config/          All settings; see configuration.md
    ├── backups/
    └── logs/
```

### Program names

| System | Panel | Command |
| --- | --- | --- |
| Windows | `JournalDock.exe` | `journaldock-cli.exe` |
| macOS | `JournalDock.app` | `journaldock-cli`, inside the `.app` |
| Ubuntu Desktop | `journaldock-gui` (*planned*) | `journaldock` |
| Ubuntu Server | None | `journaldock` |

- On Windows and macOS, people look for "JournalDock" and click it, so the panel has that name. Those systems usually treat `journaldock` and `JournalDock` as the same file, so the command needs another name.
- Ubuntu tells them apart, and the command came first there, so the panel gets the longer name.
- Ubuntu Desktop and Server will use the same package. A server simply doesn't use `journaldock-gui`.

### Differences between systems

| | Windows | macOS | Ubuntu Server |
| --- | --- | --- | --- |
| Package | Installer, or a ZIP with the same contents | `.dmg` with `JournalDock.app`, one per processor type | `tar.gz` |
| Interface | Panel and tray icon | Panel and menu bar icon | CLI |
| Location of `data/` and `mysql/` | Inside the JournalDock folder | `~/Library/Application Support/JournalDock/` | Inside the JournalDock folder |
| Start with the computer | *Planned:* option in the panel | *Planned:* option in the panel | systemd, after `sudo ./journaldock --install` |

On macOS, data is kept outside the application. Changing the contents of an `.app` breaks its signature, and macOS may run a downloaded application from a temporary, read-only location. Moving a journal on macOS therefore means moving the data folder or using a backup.

## Technology

| Part | Choice | Reason |
| --- | --- | --- |
| Framework | `laravel-rust` 0.7 | Compiles to a single program without a separate runtime |
| Database | **MySQL 9.7 LTS, downloaded through the panel or CLI, or on another server** | Officially available without an installer; keeps the main package small |
| Panel and CLI | Rust programs with a shared core | Manage processes, ports, downloads, and updates |
| Dashboard | Inertia, React, TypeScript, Tailwind 4 | Built in advance; users don't need Node |
| Public pages | The framework's server templates | Inertia SSR needs a running Node.js process |
| Queue, cache, sessions | Stored in MySQL | No Redis needed |
| Search | MySQL full-text | No Meilisearch needed |
| Files | `data/files/`, or another folder, NAS, S3, R2, or GCS | Easy to start with, can grow later |
| Operating systems | 64-bit Windows, macOS (Apple Silicon and Intel), and 64-bit Ubuntu Server | Panel on Windows and macOS, CLI on all; a panel for Ubuntu Desktop is *planned* |

MySQL runs as a separate program and talks to JournalDock over the local network. Only developers need Rust, Node, and the build tools.

### Design decisions

1. **One installation, many journals.** All data that belongs to a journal carries a `journal_id`. Public addresses use `/j/{journal}`.
2. **Roles belong to a user and a journal together.**
3. **A submission's status is an explicit state machine in the database.** Workflows only handle reminders and deadlines.
4. **Every editorial decision is recorded** in an append-only log.
5. **Published articles are never overwritten.** A correction creates a new version.
6. **No absolute paths are stored**, except a file location the user chose. The folder must keep working after it moves to another drive.
7. **Updates and service control never happen from the website**, only from the panel or CLI.

### What the server does now

| Address | Purpose | Made with |
| --- | --- | --- |
| `/`, `/j/{journal}` | Public pages | Server templates, readable without JavaScript |
| `/setup` | First administrator; `404` once one exists | Inertia |
| `/login`, `/password` | Signing in, and choosing a new password through a link | Inertia |
| `/dashboard` | The journals of the signed-in user | Inertia |

- A site administrator sees all journals and may create them. Everyone else only sees journals in which they have a role; any other journal is `404`.
- Whoever creates a journal becomes its manager. Roles can't be managed yet.
- The language of a page is that of the user, then the choice made during the setup, then the browser, then the site. Texts are written in English in the code and translated in `lang/id.json`, for templates, React, the panel, and the CLI alike.

### Three ways to use it

| Mode | Access | Use |
| --- | --- | --- |
| Local (default) | This computer only | Trying it out, training, personal use |
| Network | Other computers on the LAN | An editorial office or a school |
| Public | The internet, with a domain and HTTPS | Journals that really publish |

Indexers and DOIs need **public mode**: a computer or server that is always on, at a fixed address. Portable packaging makes that easier to install but doesn't replace it.
