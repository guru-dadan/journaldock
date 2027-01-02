# Security

> Partly a design. Signed updates, the MySQL download check, the local-only database, TLS to MySQL on another server, the random passwords, the protected setup, the limit on sign-in attempts, and backups with a password already work.

| Threat | Protection |
| --- | --- |
| A fake update, even if the GitHub account is taken over | Updates are [signed](#signed-updates); the public key is built into the application, and the private key isn't stored on GitHub |
| A damaged or replaced MySQL download | Its SHA-256 is fixed in the release; a file that doesn't match is refused |
| A downgrade to an old, vulnerable version | Lower versions are refused, except through `--rollback` |
| A compromised web administrator account | The site only shows that a new version exists; installing it is only possible from the panel or CLI |
| Outside access to the bundled database | It listens on `127.0.0.1` only, with random passwords per installation and an application account with limited rights |
| An update that breaks something | The data is saved first, and the new version is tried before visitors can reach it. Any failure brings the old version and data back |
| A break-in through the website on Linux | The service never runs as root, and can't gain more rights. Installed by root, it can't change its own program either |
| Secret keys being read | Access to `data/config` is restricted; secrets never go into logs |
| A stranger who finishes the setup first and becomes administrator | The setup only opens through a signed link from the panel or CLI, valid for 30 minutes. It closes for good once there is an administrator |
| A leaked password link | It works once, for 30 minutes, and can only be made on the computer that runs JournalDock |
| Repeated sign-in attempts | Rate limiting, and *planned* two-factor authentication |
| Eavesdropping on a connection to MySQL on another server | TLS is required unless you turn it off. To also make sure that it is the right server, put the certificate of its authority in `data/config/database-ca.pem`. The server's certificate must then carry its address as a subject alternative name, which the ones that MySQL makes by itself don't. Without that file, the connection is encrypted but the server's identity isn't checked |
| A lost or stolen backup | A backup can have a password. It is then encrypted as a whole in the [age](https://age-encryption.org) format, with scrypt (N = 2^17, r = 8) against guessing. The password is never stored, logged, or given as a command argument. Without a password, the file is readable for anyone who has it |
| Leaked cloud keys | Encrypted, never logged, and limited to one bucket |
| Dangerous uploads | The type is checked from the contents, and files are stored outside the public folder |

## Signed updates

Every release has a `manifest.json` with the version, and the size and SHA-256 of each package. The key holder signs it on their own computer, in the open [minisign](https://jedisct1.github.io/minisign/) format (Ed25519). GitHub only builds the packages and never has the key.

- JournalDock checks the signature before it reads the manifest, and the SHA-256 before it unpacks the package. There is no option to skip this.
- The address of a download is made from the version, and isn't taken from the manifest.
- Anyone can check a release with `minisign -Vm manifest.json -P KEY`. The key is the last line of [update-key.pub](../launcher/core/update-key.pub).
- **The limit:** the signature protects against changes after signing. If GitHub had already been broken into while it built the packages, only the build attestation and a look at the source code could show that.

The private key must have two copies outside GitHub. If it is lost, existing installations can no longer update themselves.
