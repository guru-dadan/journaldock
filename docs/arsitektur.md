# Arsitektur

> Server, inti peluncur, dan CLI minimal sudah ada. Panel dan pembaruan masih rancangan.

## Isi paket

```text
JournalDock/
├── JournalDock.exe      Panel dan ikon tray (Windows)
├── journaldock          Perintah CLI (.exe di Windows)
├── app/                 Server JournalDock, template, aset, terjemahan
├── docs/                Dokumentasi, dapat dibaca tanpa internet
├── licenses/            Lisensi komponen
├── mysql/               Tidak ada di ZIP; muncul setelah database bawaan diunduh
└── data/                Dibuat saat pertama dipakai; tidak pernah ditimpa
    ├── mysql/           Basis data
    ├── files/           Lokasi bawaan berkas jurnal
    │   ├── private/     Naskah dan berkas telaah; tidak pernah publik
    │   └── published/   PDF dan HTML yang sudah terbit
    ├── config/          Semua pengaturan; lihat konfigurasi.md
    ├── backups/
    └── logs/
```

### Perbedaan tiap sistem

| | Windows | macOS | Ubuntu Server |
| --- | --- | --- | --- |
| Paket | ZIP | ZIP berisi `JournalDock.app`, satu untuk tiap prosesor | `tar.gz` |
| Antarmuka | Panel dan ikon tray | Panel dan ikon menu bar | CLI |
| Letak `data/` dan `mysql/` | Di dalam folder JournalDock | `~/Library/Application Support/JournalDock/` | Ditentukan saat `--install` |
| Berjalan saat komputer menyala | Pilihan di panel | Pilihan di panel | systemd |

Di macOS data tidak diletakkan di dalam aplikasi. Mengubah isi `.app` merusak tanda tangannya, dan macOS dapat menjalankan aplikasi unduhan dari lokasi sementara yang hanya bisa dibaca. Karena itu memindahkan jurnal di macOS berarti memindahkan folder data, atau memakai cadangan.

## Dasar teknis

| Bagian | Pilihan | Alasan |
| --- | --- | --- |
| Kerangka | `laravel-rust` 0.7 | Menjadi satu berkas `.exe` tanpa runtime terpisah |
| Basis data | **MySQL 9.7 LTS, diunduh lewat panel atau CLI, atau di server lain** | Tersedia resmi tanpa installer; paket utama tetap kecil |
| Panel dan CLI | Program Rust dengan inti bersama | Mengurus proses, port, unduhan, dan pembaruan |
| Dasbor | Inertia, React, TypeScript, Tailwind 4 | Dibangun lebih dulu; pengguna tidak butuh Node |
| Halaman publik | Template server bawaan kerangka | SSR Inertia membutuhkan Node.js yang terus berjalan |
| Antrean, cache, sesi | Disimpan di MySQL | Tidak perlu Redis |
| Pencarian | Full-text MySQL | Tidak perlu Meilisearch |
| Berkas | `data/files/`, dapat diganti ke folder lain, NAS, S3, R2, atau GCS | Mudah di awal, dapat tumbuh kemudian |
| Sistem operasi | Windows 64-bit, macOS (Apple Silicon dan Intel), dan Ubuntu Server 64-bit | Panel di Windows dan macOS, CLI di semuanya |

MySQL berkomunikasi dengan JournalDock sebagai program terpisah lewat jaringan lokal. Rust, Node, dan alat build hanya dibutuhkan pengembang.

### Keputusan arsitektur

1. **Satu paket, banyak jurnal.** Semua data milik jurnal membawa `journal_id`. Alamat publik memakai `/j/{journal}`.
2. **Peran melekat pada pasangan pengguna dan jurnal.**
3. **Status naskah adalah state machine eksplisit di basis data.** Workflow hanya mengurus pengingat dan tenggat.
4. **Setiap keputusan editorial tercatat** di log yang hanya bisa ditambah.
5. **Artikel terbit tidak ditimpa.** Koreksi membuat versi baru.
6. **Tidak ada path absolut yang disimpan.** Folder harus tetap berjalan setelah dipindah ke drive lain.
7. **Pembaruan dan pengendalian layanan tidak pernah dilakukan dari situs web**, hanya dari panel atau CLI.

### Tiga cara pakai

| Mode | Akses | Kegunaan |
| --- | --- | --- |
| Lokal (bawaan) | Komputer itu saja | Mencoba, pelatihan, pengelolaan pribadi |
| Jaringan | Komputer lain di LAN | Kantor redaksi atau sekolah |
| Publik | Internet, dengan domain dan HTTPS | Jurnal yang benar-benar terbit |

Pengindeks dan DOI membutuhkan **mode publik**: komputer atau server yang selalu menyala dengan alamat tetap. Kemasan portabel memudahkan pemasangannya, tetapi tidak menggantikan kebutuhan itu.
