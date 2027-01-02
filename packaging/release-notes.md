**This is a test version. Don't use it for real manuscripts.** You can set it up and create journals with a public page, but it can't handle submissions, reviews, or issues yet.

| System | File |
| --- | --- |
| Windows 10 or later | `windows-x64-setup.exe`, or `windows-x64.zip` without an installer |
| Linux (tested on Ubuntu 22.04) | `linux-x64.tar.gz` |
| Mac with Apple Silicon | `macos-arm64.dmg` |
| Mac with Intel | `macos-x64.dmg` |

**Windows:** run the installer, or unpack the ZIP and open `JournalDock` in the new folder. **Mac:** open the file and drag JournalDock to Applications, then open it there. Click **Start**. The first time, this downloads MySQL 9.7 from the official MySQL server. Your browser then opens the setup. To stop everything, choose **Quit** in the menu of the JournalDock icon near the clock.

**Linux:** unpack the file and run this in the `JournalDock` folder:

```sh
sudo ./journaldock --install
```

Open the link that it shows. JournalDock then also starts with the server. Stop it with `sudo ./journaldock --stop`.

## Good to know

- The files aren't signed by Microsoft or Apple yet, so Windows and macOS may warn about them or block them. On a Mac, check the file as described below, then run `xattr -dr com.apple.quarantine /Applications/JournalDock.app`.
- To change to a newer version later, click **Update** in the panel, or use `--update`. Your data is saved first, and comes back with the old version if the new one doesn't work.
- It has not been tried on a Mac outside GitHub's test machines.

## Check your download

Compare its SHA-256 with `SHA256SUMS`. With the [GitHub CLI](https://cli.github.com), you can also confirm that it was built from this repository:

```sh
gh attestation verify FILE --repo guru-dadan/journaldock
```

[System requirements](https://github.com/guru-dadan/journaldock/blob/main/docs/system-requirements.md) · [Report a problem](https://github.com/guru-dadan/journaldock/issues)
