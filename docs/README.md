# Dokumentasi JournalDock

Folder ini memuat dokumentasi seluruh aplikasi. Urutan pengerjaannya ada di [ROADMAP.md](../ROADMAP.md).

## Rancangan sistem

Sebagian besar masih rancangan. Catatan di awal tiap halaman menyebutkan bagian yang sudah berjalan.

- [Kebutuhan sistem](kebutuhan-sistem.md): Windows, macOS, Ubuntu, dan komputer lama
- [Arsitektur](arsitektur.md): isi paket, teknologi, keputusan utama
- [Panel dan CLI](panel-dan-cli.md): tombol, perintah, dan port
- [Konfigurasi](konfigurasi.md): folder `data/config/`
- [Database](database.md): MySQL bawaan atau di server lain
- [Penyimpanan](penyimpanan.md): folder, NAS, S3, R2, GCS
- [Cadangan dan pembaruan](cadangan-dan-pembaruan.md): termasuk rollback
- [Keamanan](keamanan.md)

## Panduan pengguna

Ditulis bersama fiturnya, supaya isinya sesuai aplikasi yang sebenarnya.

| Panduan | Fase |
| --- | --- |
| Memasang di Windows, macOS, dan Ubuntu | 1 |
| Mengatasi masalah | 1 |
| Memperbarui dan kembali ke versi lama | 2 |
| Admin dan manajer jurnal | 3 |
| Penulis | 4 |
| Editor dan penelaah | 5 |
| Menerbitkan artikel | 6 |
| Memasang di server publik | 7 |
| Pindah dari OJS | 9 |

## Panduan pengembang

- [Menyiapkan lingkungan, membuat paket, dan tes](pengembangan.md)
- [Keputusan 0001: MySQL portabel](adr/0001-mysql-portabel.md)

Panduan membuat rilis ditulis pada Fase 2.
