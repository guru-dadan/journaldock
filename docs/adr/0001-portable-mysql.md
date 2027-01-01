# 0001: Running MySQL 9.7 as a portable program

Date: 1 January 2027. Status: accepted. The Windows run in CI is still open.

## Decision

| Topic | Decision | Reason |
| --- | --- | --- |
| Version | 9.7.4.1 for Windows, Ubuntu, and Apple Silicon Macs | Critical security release, 24 November 2026 |
| Version for Intel Macs | 9.7.4 | Oracle doesn't provide 9.7.4.1 for Intel Macs |
| Authenticity | SHA-256 fixed in `launcher/core/src/mysql.rs` | The 9.7.4.1 packages' signatures were checked against MySQL's release key before the values were fixed |
| Support libraries | Shipped in `app/runtime/` and copied into the MySQL folder | Visual C++ on Windows, and `libaio` and `libnuma` on Ubuntu, may be missing |
| Rust programs on Windows | The C runtime is linked statically | They don't need Visual C++ |
| MySQL's monitor process | Turned off (`--no-monitor`) | The launcher already watches MySQL, and the monitor fails in folders with special letters |
| `root` password | Set through `--init-file` before MySQL accepts connections | `root` is never reachable without a password |

## Special letters on Windows

MySQL only understands paths in the system's code page. For a folder such as `Jurnal 日本`, the launcher reaches it through a junction, a folder link that needs no administrator rights, in `C:\ProgramData\JournalDock`. The link holds no data and is removed when JournalDock stops. The launcher follows the link and compares it with the real folder before using it, because other users of the computer can write there too.

Short 8.3 names were tried first, but Windows can turn them off per drive. If the link can't be created, such as for a network folder, JournalDock stops and asks for a folder on a local drive that uses the letters A-Z.

## MySQL memory

Measured on Windows 11 just after starting, without load.

| Settings | Memory |
| --- | --- |
| MySQL defaults | 454 MB |
| `low`, 64 MB buffer | 151 MB |
| `low`, 32 MB buffer | 148 MB |

`low` uses a 64 MB buffer, because 32 MB saves almost nothing. The server, queue worker, and scheduler use about 65 MB together.

## Test results

| System | Result |
| --- | --- |
| Windows 11 | Passed |
| Ubuntu 22.04, GitHub Actions | Passed: install, start, application tests, and clean stop |
| macOS 15 Apple Silicon, GitHub Actions | Passed: install, start, application tests, and clean stop |
| macOS 15 Intel, GitHub Actions | Passed: install, start, application tests, and clean stop |
| Windows Server 2022, GitHub Actions | Failed while installing or starting, with short 8.3 names. Not run again yet with the link |

On Windows 11 this covers: downloading from the official server, paths with spaces and non-ASCII letters, moving the folder to another drive, `data/` apart from the program, port conflicts, killing the launcher or MySQL, and migrations, queues, sessions, workflows, and full-text search. It all ran next to another active MySQL.

Not tested yet: a clean Windows without Visual C++, Windows 10, 2 GB of RAM, Ubuntu with systemd, and a real Mac.
