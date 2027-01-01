# Developer guide

You need Rust 1.99 or later and Node `^22.18`, `^24.11`, or `>=26`, plus:

- **Windows:** Visual Studio Build Tools with the C++ tools
- **Ubuntu:** `build-essential`, `libaio1`, and `libnuma1`. Packages are built on Ubuntu 22.04; later releases name `libaio1` differently, and the package script doesn't support that yet.
- **macOS:** the Xcode command line tools

## Building a package

```sh
npm ci
npm run build
cargo build --release --workspace
node packaging/package.mjs
```

The result is in `dist/JournalDock/`. To use another folder, add it to the last command.

## Running it

On Windows and macOS, open `JournalDock` in the package folder. Without the panel, use the command line program there:

```sh
./journaldock-cli --install     # download MySQL and prepare the data
./journaldock-cli --start
./journaldock-cli --status
./journaldock-cli --stop
```

On Ubuntu, the same program is called `journaldock`. Windows and macOS would treat that name as the same file as the panel, `JournalDock`.

- `--install --mysql-file FILE` uses a MySQL package you already downloaded.
- The `JOURNALDOCK_HOME` environment variable puts `data/` and `mysql/` in another folder.
- The panel uses Indonesian or English, depending on the system's language. Its texts are in `launcher/panel/ui/panel.slint` and `src/panel.rs`, with translations in `lang/id.json`.
- Logs are in `data/logs/`, and MySQL's own log is in `data/mysql/*.err`.

## Tests

- `cargo test -p journaldock-launcher` doesn't need a database.
- `cargo test` needs MySQL 9.7 and a `DATABASE_URL` that points to an existing database used only for tests. Its user must be allowed to create databases.

## Releasing a test version

Releases are built by [release.yml](../.github/workflows/release.yml), which reuses the CI jobs. The archives that get published are the ones that were unpacked, started, and tested on all four systems.

1. Set the same version in `Cargo.toml` and in the `Cargo.toml` of `launcher/core`, `launcher/cli`, and `launcher/panel`, run `cargo check` so that `Cargo.lock` follows, and merge it into `main`.
2. To try the packages first, run the **Release** workflow by hand from the Actions tab. It keeps the archives with that run and publishes nothing.
3. Push a tag with the same version:

    ```sh
    git tag v0.0.1
    git push origin v0.0.1
    ```

If every system passes, the workflow publishes a GitHub pre-release with the archives, `SHA256SUMS`, and a build attestation. Its text comes from [release-notes.md](../packaging/release-notes.md). Never reuse a tag that has been published; raise the version instead.

Signed manifests and updates are planned in [Backup and updates](backup-and-updates.md).

To make the same archive on your own computer, run `node packaging/archive.mjs` after building a package. It refuses a folder that has already been installed, because that holds passwords.
