# Getting started

This guide takes you from a new JournalDock to the public page of your first journal.

## 1. Start JournalDock

- **Windows and macOS:** open JournalDock and click **Start**. The first time, it downloads MySQL and prepares everything. Your browser opens when it is ready.
- **Ubuntu Server:** run `sudo ./journaldock --install`. Open the link that it shows within 30 minutes. JournalDock now starts with the server.

If you closed the browser, click **Open in browser** in the panel, or run `sudo ./journaldock --start` again for a new link. Typing the address yourself doesn't open the setup. This keeps a stranger from becoming the administrator of your site.

## 2. Follow the three steps

1. **Language.** Choose English or Indonesian.
2. **Your account.** Fill in your name, your email address, and a password of at least 8 characters. This account manages JournalDock and all of its journals.
3. **Your first journal.**
    - **Name:** the full name of the journal.
    - **Address:** the last part of the journal's web address, such as `education` in `/j/education`. Choose it with care, because you can't change it later.
    - **Main language of the journal.**
    - **ISSN:** leave it empty if the journal has none yet.

You can stop after step 2. Sign in later, and click **New journal**.

## 3. Look at your journal

The page that appears shows the address of the journal's public page. For now, that page shows the name and ISSN. Submissions, reviews, and issues are still being built.

The address starts with `http://localhost`, so it only opens on this computer.

## When you forget a password

- **Windows and macOS:** start JournalDock, click **Change a password** in the panel, and enter the email address of the account. The browser opens a page where you choose a new password.
- **Ubuntu Server:** run `./journaldock --reset-password name@example.com`, and open the link that it shows.

The link works once, for 30 minutes. Anyone who has it can change the password, so only give it to the owner of the account. A new password signs that account out everywhere else.

## Next

- Click **Back up** in the panel now and then. Read [Backup and updates](backup-and-updates.md) first, because the file holds secrets.
- [Panel and CLI](panel-and-cli.md) explains the other buttons and commands.
