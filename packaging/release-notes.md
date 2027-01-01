**This is a test version. Don't use it for real manuscripts.** It installs and runs, but has no journal features yet and shows the framework's welcome page.

| System | File |
| --- | --- |
| Windows 10 or later | `windows-x64.zip` |
| Ubuntu Server | `linux-x64.tar.gz` |
| Mac with Apple Silicon | `macos-arm64.tar.gz` |
| Mac with Intel | `macos-x64.tar.gz` |

**Windows and Mac:** unpack the file, open `JournalDock` in the new folder, and click **Start**. The first time, this downloads MySQL 9.7 from the official MySQL server. To stop everything, choose **Quit** in the menu of the JournalDock icon near the clock.

**Ubuntu Server:** unpack the file and run this in the `JournalDock` folder:

```sh
./journaldock --install
./journaldock --start
```

Stop it with `./journaldock --stop`.

## Good to know

- The files aren't signed by Microsoft or Apple yet, so Windows and macOS may warn about them or block them. On a Mac, check the file as described below, then run `xattr -dr com.apple.quarantine JournalDock` in the folder that contains it.
- It can't update itself, and a later version may not be able to read its data.
- It has not been tried on a Mac outside GitHub's test machines.

## Check your download

Compare its SHA-256 with `SHA256SUMS`. With the [GitHub CLI](https://cli.github.com), you can also confirm that it was built from this repository:

```sh
gh attestation verify FILE --repo guru-dadan/journaldock
```

[System requirements](https://github.com/guru-dadan/journaldock/blob/main/docs/system-requirements.md) · [Report a problem](https://github.com/guru-dadan/journaldock/issues)
