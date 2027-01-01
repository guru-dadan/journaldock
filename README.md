![JournalDock: scholarly journals, all in one folder](assets/banner.svg)

# JournalDock

A scholarly journal management system like Open Journal Systems, packaged to be portable like XAMPP: the application, its database, settings, and data live together in one folder and start together. For Windows, macOS, and Ubuntu Server.

**Status: early development.** You can install it, set it up in the browser, and create journals with a public page. Submissions, reviews, and publishing don't exist yet, and there is no download. You can build it from source and help us test it.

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

- **Windows and macOS:** open `JournalDock` and click **Start**. Your browser opens the setup. **Back up** saves everything in one file. Closing the window leaves it running; **Quit** in the menu of its tray or menu bar icon stops everything.
- **Ubuntu:** run `sudo ./journaldock --install`, and open the link that it shows. JournalDock then also starts with the computer. Stop it with `sudo ./journaldock --stop`. To try it without a service, leave out `sudo` and run `./journaldock --start` afterwards.

The first start downloads MySQL 9.7 from the official MySQL server (88 to 344 MB) and checks it before use. [Getting started](docs/getting-started.md) explains the setup.

Everything stays inside that folder, apart from Rust's and Node's own build files. To remove JournalDock, stop it and delete the folder. On Ubuntu, run `sudo ./journaldock --remove-service` first, because the service is one file outside the folder.

Found a problem? [Open an issue](https://github.com/guru-dadan/journaldock/issues) with your operating system, what you ran, and the files in `data/logs/`. Never attach `data/config/secrets.toml`.

## Read more

- [Documentation](docs/README.md)
- [Roadmap](ROADMAP.md) (in Indonesian)

License: [Apache 2.0](LICENSE)
