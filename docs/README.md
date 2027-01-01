# Dokumentasi JournalDock

Folder ini memuat dokumentasi seluruh aplikasi. Urutan pengerjaannya ada di [ROADMAP.md](../ROADMAP.md).

## Rancangan sistem

Sudah ditulis, tetapi aplikasinya belum dibuat. Setiap halaman diperbarui bersama kodenya.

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

Menyiapkan lingkungan, membangun paket, dan membuat rilis ditulis pada Fase 0 sampai 2. Keputusan teknis dicatat di `docs/adr/`.
