# 0001: Menjalankan MySQL 9.7 secara portabel

Tanggal: 1 Januari 2027. Status: diterima untuk Windows; macOS dan Ubuntu menunggu hasil CI.

## Keputusan

| Hal | Keputusan | Alasan |
| --- | --- | --- |
| Versi | 9.7.4.1 untuk Windows, Ubuntu, dan Mac Apple Silicon | Tambalan keamanan kritis, 24 November 2026 |
| Versi untuk Mac Intel | 9.7.4 | Oracle tidak menyediakan 9.7.4.1 untuk Mac Intel |
| Keaslian | SHA-256 ditetapkan di `launcher/core/src/mysql.rs` | Sebelum ditetapkan, tanda tangan paket 9.7.4.1 dicocokkan dengan kunci rilis MySQL |
| Pustaka pendukung | Disertakan di `app/runtime/`, disalin ke folder MySQL | Visual C++ di Windows, `libaio` dan `libnuma` di Ubuntu belum tentu ada |
| Program Rust di Windows | Runtime C ditautkan statis | Tidak membutuhkan Visual C++ |
| Proses pemantau MySQL | Dimatikan (`--no-monitor`) | Peluncur sudah mengawasi, dan pemantau gagal pada folder dengan huruf khusus |
| Kata sandi `root` | Dipasang lewat `--init-file` sebelum MySQL menerima koneksi | `root` tidak pernah terbuka tanpa kata sandi |

## Huruf khusus di Windows

MySQL hanya memahami path dalam kode halaman sistem. Untuk folder seperti `Jurnal 日本`, peluncur memakai nama pendek 8.3 dari Windows. Bila nama pendek dimatikan di drive itu, JournalDock berhenti dan meminta folder dengan huruf A-Z. Keadaan terakhir ini belum diuji.

## Memori MySQL

Diukur di Windows 11 sesaat setelah menyala, tanpa beban.

| Pengaturan | Terpakai |
| --- | --- |
| Bawaan MySQL | 454 MB |
| `low`, buffer 64 MB | 151 MB |
| `low`, buffer 32 MB | 148 MB |

`low` memakai buffer 64 MB, karena 32 MB hampir tidak menghemat. Server, antrean, dan penjadwal bersama-sama memakai sekitar 65 MB.

## Hasil uji di Windows 11

Lolos: unduhan dari server resmi, path dengan spasi dan huruf non-ASCII, folder dipindah ke drive lain, `data/` terpisah dari program, port bentrok, peluncur atau MySQL dimatikan paksa, serta migrasi, antrean, sesi, workflow, dan full-text. Semuanya berjalan berdampingan dengan MySQL lain yang aktif.

Belum diuji: Windows bersih tanpa Visual C++, Windows 10, RAM 2 GB, macOS, dan Ubuntu.
