# Security policy

JournalDock is in an early test phase and has no release yet. Don't use it for real manuscripts. Only the latest code on `main` gets security fixes.

## Reporting a vulnerability

Please don't open a public issue. Use [private vulnerability reporting](https://github.com/guru-dadan/journaldock/security/advisories/new) on GitHub, and include:

- what an attacker could do
- the steps to reproduce it
- your operating system and the commit you tested

Leave out passwords, `data/config/secrets.toml`, and real manuscripts.

A problem in MySQL or in the Laravel for Rust framework itself is best reported to that project. Tell us too if JournalDock makes it worse.

The planned protections are in [docs/security.md](docs/security.md).
