# Panduan pengembang

Dibutuhkan Rust 1.99 ke atas dan Node `^22.18`, `^24.11`, atau `>=26`. Di Windows, pasang juga Visual Studio Build Tools. Di Ubuntu: `libaio1` dan `libnuma1`.

## Membuat paket

```sh
npm ci
npm run build
cargo build --release --workspace
node packaging/package.mjs
```

Hasilnya ada di `dist/JournalDock/`. Folder tujuan lain dapat ditulis di belakang perintah terakhir.

## Menjalankan

```sh
journaldock --install     # unduh MySQL, lalu siapkan data
journaldock --start
journaldock --status
journaldock --stop
```

- `--install --mysql-file BERKAS` memakai paket MySQL yang sudah diunduh.
- Variabel `JOURNALDOCK_HOME` menaruh `data/` dan `mysql/` di folder lain.
- Log ada di `data/logs/`, dan log MySQL di `data/mysql/*.err`.

## Tes

- `cargo test -p journaldock-launcher` tidak membutuhkan database.
- `cargo test` membutuhkan MySQL 9.7 dan `DATABASE_URL` ke database khusus tes yang sudah dibuat. Penggunanya harus boleh membuat database.
