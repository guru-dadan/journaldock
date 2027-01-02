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

The result is in `dist/JournalDock/`; on macOS that folder holds `JournalDock.app`. To use another folder, add it to the last command.

## Running it

On Windows and macOS, open `JournalDock` in the package folder. Without the panel, use the command line program there (on macOS, in `JournalDock.app/Contents/MacOS/`):

```sh
./journaldock-cli --install     # download MySQL and prepare the data
./journaldock-cli --start
./journaldock-cli --status
./journaldock-cli --stop
```

On Linux, the same program is called `journaldock`. Windows and macOS would treat that name as the same file as the panel, `JournalDock`.

- `--install --mysql-file FILE` uses a MySQL package you already downloaded.
- The `JOURNALDOCK_HOME` environment variable puts `data/` and `mysql/` in another folder.
- The panel uses Indonesian or English, depending on the system's language. Its texts are in `launcher/panel/ui/panel.slint` and `src/panel.rs`, with translations in `lang/id.json`.
- `--start` shows the link that opens the [setup](getting-started.md). Without the launcher, `cargo run -- setup:link` prints it, and `cargo run -- password:link EMAIL` makes a link for changing a password.
- Logs are in `data/logs/`, and MySQL's own log is in `data/mysql/*.err`.

## Tests

- `cargo test -p journaldock-launcher` doesn't need a database.
- `cargo test` needs MySQL 9.7 and a `DATABASE_URL` that points to an existing database used only for tests. Its user must be allowed to create databases.
- `.github/scripts/service.sh` tries the systemd service on Ubuntu in CI. It uses `sudo`, adds a user, and writes to `/opt`, so don't run it on a computer you care about. CI can't restart its computer, so that still has to be tried by hand.
- `.github/scripts/update.sh` builds two versions with a test key and updates from one to the other, with a changed package, a version that doesn't work, a kill halfway, and the way back. `build` changes the versions in `Cargo.toml` for a moment, so run it in a copy of the repository.
- `.github/scripts/server.sh` moves the data of a package to MySQL 9.7 in a container and back, and checks that MySQL 8.4 and MariaDB are refused. It needs Docker.
- `tests/translations.rs` fails when a text has no Indonesian translation in `lang/id.json`.

## Checks on GitHub

| When | What runs |
| --- | --- |
| A push to `main` or a pull request | [ci.yml](../.github/workflows/ci.yml): format, lint, all tests with MySQL 9.7, and the frontend, on Linux only |
| A change of only Markdown files, the banner, or the logos | Nothing |
| A release, or the **Run workflow** button of **Full Test** | [full-test.yml](../.github/workflows/full-test.yml): builds the packages and tries them on Windows, Linux, and both kinds of Mac. About half an hour |

The quick check doesn't notice mistakes that only happen on Windows or macOS. Run **Full Test** by hand after changing the launcher, the packages, or the installer. A newer push stops a quick check that still runs, but never the full one.

## Releasing a test version

Releases are built by [release.yml](../.github/workflows/release.yml), which reuses full-test.yml. The archives that get published are the ones that were unpacked, started, and tested on all four systems.

1. Set the same version in `Cargo.toml` and in the `Cargo.toml` of `launcher/core`, `launcher/cli`, and `launcher/panel`, run `cargo check` so that `Cargo.lock` follows, and merge it into `main`.
2. To try the packages first, run the **Full Test** workflow by hand from the Actions tab. It publishes nothing. GitHub keeps its packages for a week, as `package-…` at the bottom of the run's page.
3. Push a tag with the same version:

    ```sh
    git tag v0.0.1
    git push origin v0.0.1
    ```

4. If every system passes, the workflow publishes a GitHub pre-release with the archives, `SHA256SUMS`, `manifest.json`, and a build attestation. No installation offers it yet.
5. Get the tag and sign the release on your own computer. This downloads every package and compares it with the manifest, shows a summary, and asks for the password of the key:

    ```sh
    git fetch --tags
    cargo run --release -p journaldock-sign -- sign v0.0.1 --key FILE
    ```

6. On GitHub, edit the release: add the `manifest.json.minisig` that was made, turn off **Set as a pre-release**, and turn on **Set as the latest release**. From then on, older versions offer the update. `cargo run --release -p journaldock-sign -- check` shows what they see.

The text of the release comes from [release-notes.md](../packaging/release-notes.md). Never reuse a tag that has been published; raise the version instead.

Raise `minimum` in [manifest.mjs](../packaging/manifest.mjs) only when a version can't use the data of an older one directly.

### The signing key

Do this once, before the first release. Without a public key the release workflow stops, and the update button stays hidden.

```sh
cargo run --release -p journaldock-sign -- new-key FILE
```

- `FILE` must be outside the repository, for example on a USB drive. The tool refuses a folder inside one. It asks for a password of at least 12 characters.
- Commit the changed `launcher/core/update-key.pub`. That half is public.
- Keep two copies of `FILE` in different places, and the password somewhere else. Never put them on GitHub, in a log, or in a chat with an AI agent.
- **A lost key can't be replaced.** Installations only accept updates signed with the key they were built with.

### How updates work inside

- `launcher/core/src/release.rs` reads the signed manifest, `programs.rs` exchanges the files, and `update.rs` leads the whole change. Its record is in `update/` next to the programs (`.JournalDock-update` on macOS).
- The rule after an interruption is simple: a change that isn't marked as done is undone.
- The new version tries itself: the old one starts it with `--internal-update`. **Two versions work together here, so keep the record and these arguments compatible.**
- For trying updates, `JOURNALDOCK_TEST_UPDATES="KEY ADDRESS"` at build time replaces the key and the address. Releases are built without it, and CI checks that.

To make the same files on your own computer, run `node packaging/archive.mjs` after building a package. On Windows this also builds the installer when [Inno Setup 6](https://jrsoftware.org/isinfo.php) is installed. It refuses a folder that has already been installed, because that holds passwords.

## Updating the wiki

The [GitHub wiki](https://github.com/guru-dadan/journaldock/wiki) is made from the user pages in this folder. Change the pages here, and then run:

```sh
git clone https://github.com/guru-dadan/journaldock.wiki.git ../journaldock.wiki
node packaging/wiki.mjs ../journaldock.wiki
```

Commit and push the changes in `../journaldock.wiki`. Edits made on GitHub to these pages are replaced. A new page must be added to the list in [wiki.mjs](../packaging/wiki.mjs).
