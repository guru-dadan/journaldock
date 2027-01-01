# System requirements

> Partly still a design. Entries marked "to be tested" are confirmed during Phase 0.

JournalDock aims to run on computers as old as possible. Two things set the limit: Rust for the application, and MySQL 9.7 for the database. **MySQL is the stricter one.**

| | Application only, MySQL on another server | With the bundled MySQL |
| --- | --- | --- |
| Windows | 10 or Server 2016 | 10 (to be tested), or Server 2019 |
| macOS Apple Silicon | 11 | 15 (older versions to be tested) |
| macOS Intel | 10.12 | 15 (older versions to be tested) |
| Linux | Ubuntu 16.04 (to be tested) | Ubuntu 22.04; 20.04 (to be tested) |
| Processor | 64-bit | 64-bit |

The first column is Rust's own limit. The panel library and the framework may raise it. It can't be reached yet: JournalDock also uses MySQL's own tools to work with another server, and those need the second column.

The Linux package is built and tested on Ubuntu 22.04. Other distributions of the same age or newer may work, but nobody has tested them yet. The service needs systemd.

## Older computers

- **Readers and editors don't install anything.** When JournalDock runs on one computer or server, other computers only need a browser.
- **A computer with little memory** can use [MySQL on another server](database.md). Its system must still be able to run the MySQL tools.
- **Windows 7, Windows 8, and 32-bit systems can't run JournalDock.** Standard Rust needs Windows 10, MySQL 9.7 is 64-bit only, and those systems no longer get security fixes.

## Browsers

- Public pages must stay readable in old browsers and without JavaScript.
- The dashboard needs a newer browser, because Tailwind 4 targets Chrome 111, Firefox 128, and Safari 16.4 and later.

## Memory and disk

Targets to be tested in Phase 0:

- Runs on a computer with 2 GB of RAM; 4 GB is recommended.
- The bundled MySQL uses low-memory settings, which can be raised in the [configuration](configuration.md).
- Measured on Windows without load: about 220 MB of memory for all processes, and about 530 MB of disk space once installed.
- On Windows, a folder name with letters outside A-Z works on local drives. While JournalDock runs from such a folder, it keeps a small link in `C:\ProgramData\JournalDock`; no data is stored there.
