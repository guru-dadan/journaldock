# Journal file storage

> This is a design. For now, only the default folder is created.

| Location | Good for | Support |
| --- | --- | --- |
| `data/files/` (default) | Almost everyone at first | 1.0 |
| Another folder or drive | A small main disk | 1.0 |
| Network folder or NAS (SMB, NFS) | An office or campus with a file server | 1.0, as a normal folder |
| Amazon S3 | Public journals | 1.0, built into the framework |
| Cloudflare R2 | Public journals | 1.0, built into the framework |
| MinIO and other S3-compatible services | Your own cloud | 1.0, built into the framework |
| Google Cloud Storage | Public journals | 1.0 if it passes testing in its S3-compatible mode |
| WebDAV (such as Nextcloud) | People who already use it | After 1.0; the framework doesn't provide it yet |

- Files are not kept in a `www` or `public` folder, because anyone could then open a manuscript under review. Published files are served through JournalDock's own address.
- This page is only about journal files. Don't put MySQL's data folder on a NAS; to use [MySQL on another server](database.md), connect to that server.
- The database only stores relative paths, so changing the location doesn't change any article's address.
- The bucket must be private. Setup checks this and refuses a bucket that the public can read.
- Access keys are stored encrypted, never shown again, and should only have rights to one bucket.
- Storage applies to the whole installation, not to each journal.

## Changing the location

1. Test the new location by writing, reading, and deleting a test file.
2. Copy all files while the site keeps running. An interrupted copy can continue.
3. Compare the count, sizes, and SHA-256.
4. Switch to the new location once everything matches.
5. Keep the old files until the user deletes them.

If the location can't be reached, the site and metadata keep working. Uploads are refused with a clear message, and the panel shows a warning. Files are never silently sent to another location.
