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

Inside the package folder:

```sh
./journaldock --install     # download MySQL and prepare the data
./journaldock --start
./journaldock --status
./journaldock --stop
```

- `--install --mysql-file FILE` uses a MySQL package you already downloaded.
- The `JOURNALDOCK_HOME` environment variable puts `data/` and `mysql/` in another folder.
- Logs are in `data/logs/`, and MySQL's own log is in `data/mysql/*.err`.

## Tests

- `cargo test -p journaldock-launcher` doesn't need a database.
- `cargo test` needs MySQL 9.7 and a `DATABASE_URL` that points to an existing database used only for tests. Its user must be allowed to create databases.
