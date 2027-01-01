# Kebutuhan sistem

> Ini rancangan. Angka yang belum diuji ditandai, dan dipastikan pada Fase 0.

Target JournalDock adalah berjalan di komputer setua mungkin. Batasnya ditentukan dua hal: Rust untuk aplikasinya, dan MySQL 9.7 untuk databasenya. **MySQL yang paling membatasi.**

| | Aplikasi saja, MySQL di server lain | Dengan MySQL bawaan |
| --- | --- | --- |
| Windows | 10 atau Server 2016 | 10 (diuji), atau Server 2019 |
| macOS Apple Silicon | 11 | 15 (diuji yang lebih lama) |
| macOS Intel | 10.12 | 15 (diuji yang lebih lama) |
| Ubuntu Server | 16.04 (diuji) | 22.04; 20.04 (diuji) |
| Prosesor | 64-bit | 64-bit |

Kolom pertama adalah batas dari Rust. Pustaka panel dan kerangka dapat menaikkannya.

## Komputer lama

- **Komputer pengguna tidak perlu memasang apa pun.** Bila JournalDock berjalan di satu komputer atau server, komputer lain cukup memakai browser.
- **Komputer yang tidak kuat menjalankan MySQL** dapat memakai [MySQL di server lain](database.md).
- **Windows 7, 8, dan sistem 32-bit tidak didukung** untuk menjalankan JournalDock. Rust versi biasa membutuhkan Windows 10, MySQL 9.7 hanya 64-bit, dan sistem itu tidak lagi menerima perbaikan keamanan.

## Browser

- Halaman publik harus tetap terbaca di browser lama dan tanpa JavaScript.
- Dasbor membutuhkan browser yang lebih baru, karena Tailwind 4 menargetkan Chrome 111, Firefox 128, dan Safari 16.4 ke atas.

## Memori dan disk

Target yang diuji pada Fase 0:

- Berjalan di komputer dengan RAM 2 GB, disarankan 4 GB.
- MySQL bawaan memakai pengaturan hemat memori, dan dapat dinaikkan di [konfigurasi](konfigurasi.md).
- Di Windows, hasil ukur tanpa beban: memori sekitar 220 MB untuk semua proses, dan disk sekitar 530 MB setelah terpasang.
- Di Windows, folder dengan huruf di luar A-Z dapat ditolak pada sebagian drive. Bila terjadi, JournalDock menjelaskan cara mengatasinya.
