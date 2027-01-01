# JournalDock documentation

This folder documents the whole application. The order of work is in [ROADMAP.md](../ROADMAP.md), in Indonesian.

## System design

Most of this is still a design. The note at the top of each page says which parts already work.

- [System requirements](system-requirements.md): Windows, Linux, macOS, and older computers
- [Architecture](architecture.md): package contents, technology, main decisions
- [Panel and CLI](panel-and-cli.md): buttons, commands, and ports
- [Configuration](configuration.md): the `data/config/` folder
- [Database](database.md): bundled MySQL or another server
- [Storage](storage.md): folders, NAS, S3, R2, GCS
- [Backup and updates](backup-and-updates.md): including rollback
- [Security](security.md)

## User guides

Each guide is written together with its feature, so that it matches the real application.

- [Getting started](getting-started.md): the setup, your first journal, and forgotten passwords
- [Troubleshooting](troubleshooting.md): what the messages mean, and where the logs are
- [Frequently asked questions](faq.md)

Still to be written:

| Guide | Phase |
| --- | --- |
| Installing on Windows, Linux, and macOS | 1 |
| Updating and going back to an older version | 2 |
| Site administrators and journal managers | 3 |
| Authors | 4 |
| Editors and reviewers | 5 |
| Publishing articles | 6 |
| Installing on a public server | 7 |
| Moving from OJS | 9 |

## Developer guides

- [Setup, packaging, and tests](development.md)
- [Decision 0001: portable MySQL](adr/0001-portable-mysql.md)

The release guide will be written in Phase 2.
