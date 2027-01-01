# JournalDock

A scholarly journal management system like Open Journal Systems, packaged to be portable like XAMPP: the application, its database, settings, and data live together in one folder and start together. For Windows, macOS, and Ubuntu Server.

**Status: technical proof (Phase 0).** The portable package installs and runs, but there are no journal features yet, and there is no download. You can build it from source and help us test it.

## Try it

You need [Rust](https://rustup.rs) 1.99 or later and Node.js `^22.18`, `^24.11`, or `>=26`. [Setting up for development](docs/development.md) lists what else each system needs.

```sh
git clone https://github.com/guru-dadan/journaldock.git
cd journaldock
npm ci
npm run build
cargo build --release --workspace
node packaging/package.mjs
```

The result is in `dist/JournalDock`:

- **Windows and macOS:** open `JournalDock` and click **Start**. **Back up** saves everything in one file. Closing the window leaves it running; **Quit** in the menu of its tray or menu bar icon stops everything.
- **Ubuntu:** run `./journaldock --install`, then `./journaldock --start`. Stop it with `./journaldock --stop`.

The first start downloads MySQL 9.7 from the official MySQL server (88 to 344 MB) and checks it before use. The site shows the framework's welcome page for now.

Everything stays inside that folder, apart from Rust's and Node's own build files. To remove JournalDock, stop it and delete the folder.

Found a problem? [Open an issue](https://github.com/guru-dadan/journaldock/issues) with your operating system, what you ran, and the files in `data/logs/`. Never attach `data/config/secrets.toml`.

## Read more

- [Documentation](docs/README.md)
- [Roadmap](ROADMAP.md) (in Indonesian)

License: [Apache 2.0](LICENSE)
