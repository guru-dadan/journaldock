# Cara merilis JournalDock

Panduan untuk pemilik proyek. Semua perintah disalin ke PowerShell, di folder proyek. Penjelasan teknisnya ada di [docs/development.md](docs/development.md#releasing-a-test-version).

## Ringkasnya

| | Kapan |
| --- | --- |
| [Persiapan](#persiapan-sekali-saja) | Sekali saja |
| [Merilis versi](#merilis-versi) | Setiap versi baru |
| Commit dan push biasa | Tidak perlu apa-apa dari panduan ini |

## Persiapan, sekali saja

### 1. Kunci penandatangan

**Lewati bila `release\journaldock.key` sudah ada.** Kunci hanya dibuat sekali untuk selamanya.

```powershell
mkdir release -Force
```

```powershell
cargo run -p journaldock-sign -- new-key release\journaldock.key
```

Ketik kata sandi minimal 12 karakter, dua kali. Layar tetap kosong saat Anda mengetik. Sesudah itu, commit berkas `launcher/core/update-key.pub` yang ikut berubah.

- **Salin `release\journaldock.key` ke tempat kedua**, misalnya USB. Folder `release` tidak ikut ke GitHub, jadi GitHub tidak menyimpan cadangannya.
- **Simpan kata sandinya** di pengelola kata sandi.
- Jangan pernah mengirim kunci atau kata sandinya ke siapa pun, termasuk ke GitHub dan agen AI.
- Kunci atau kata sandi yang hilang tidak dapat diganti. JournalDock yang sudah terpasang tidak dapat lagi diperbarui.

### 2. GitHub CLI

```powershell
winget install --id GitHub.cli
```

Tutup terminalnya, buka yang baru, lalu masuk ke akun GitHub:

```powershell
gh auth login
```

Pilih **GitHub.com**, **HTTPS**, lalu **Login with a web browser**.

## Merilis versi

### 1. Ganti nomor versi

Lewati untuk `0.0.1`, karena nomornya sudah benar. Untuk versi berikutnya, ganti `0.0.2` dengan nomor yang baru:

```powershell
node packaging/version.mjs --set 0.0.2
```

```powershell
cargo update --workspace
```

```powershell
git commit -am "Version 0.0.2"
```

```powershell
git push
```

### 2. Rilis

Pakai nomor yang sama, diawali huruf `v`:

```powershell
cargo run -p journaldock-sign -- release v0.0.1
```

1. Periksa versi dan commit yang ditampilkan, lalu ketik `yes`.
2. Ketik kata sandi kunci.
3. Tunggu sekitar satu jam. GitHub menguji dan membuat paket, lalu perintah ini menandatangani, mengunggah `manifest.json.minisig`, dan menandai rilisnya sebagai **Latest**.

Selesai bila muncul `Version 0.0.1 is released`. Terminal boleh ditutup saat menunggu; jalankan lagi perintah yang sama untuk melanjutkan.

## Bila ada masalah

| Pesan | Yang dilakukan |
| --- | --- |
| `GitHub CLI is missing` | Kerjakan [persiapan nomor 2](#2-github-cli), lalu buka terminal baru |
| `There are changes that are not committed` | Commit dan push dulu |
| `This is not the same as main on GitHub` | `git push`, atau `git pull` bila GitHub lebih baru |
| `The tag … does not match version …` | Nomor versinya belum diganti, atau salah ketik |
| `This is not the password of the key` | Jalankan lagi, dan ketik kata sandinya, jangan ditempel |
| `GitHub could not finish this version` | Buka alamat yang ditampilkan. Bila GitHub yang bermasalah, klik **Re-run failed jobs**, lalu jalankan lagi perintahnya. Bila kodenya yang salah, perbaiki, lalu rilis dengan nomor versi yang lebih tinggi |

## Jangan

- Membuat kunci baru untuk tiap rilis. Kuncinya tetap; yang baru hanya tanda tangannya, dan itu otomatis.
- Mengunggah `journaldock.key` ke halaman rilis.
- Menjalankan `git clean -fdx`, karena folder `release` ikut terhapus.
