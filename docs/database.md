# Database

> Database bawaan sudah berjalan di Windows. Panel, tombol, dan MySQL di server lain masih rancangan.

JournalDock memakai MySQL. Ada dua cara menyediakannya.

| | Bawaan | Server lain |
| --- | --- | --- |
| Kapan dipakai | Hampir semua pemakaian | Sudah ada server MySQL di kampus, kantor, atau layanan cloud |
| MySQL diunduh? | Ya, lewat panel atau CLI | Tidak |
| Dijalankan dan dihentikan oleh | JournalDock | Pengelola server tersebut |
| Letak data | `data/mysql/` | Di server tersebut |
| Yang perlu diisi | Tidak ada | Alamat, port, nama database, pengguna, kata sandi |

## Database bawaan

| Sumber MySQL 9.7.4.1 | Ukuran unduhan |
| --- | --- |
| Windows, ZIP resmi | 344 MB |
| macOS, paket resmi | 174 MB (Apple Silicon), 182 MB (Intel, versi 9.7.4) |
| Linux, paket minimal resmi | 88 MB |

Mac Intel memakai 9.7.4, karena Oracle tidak menyediakan tambalan keamanan 9.7.4.1 untuknya.

- Unduhan selalu langsung dari server resmi MySQL. Versi dan SHA-256 yang diterima sudah ditetapkan di dalam rilis JournalDock.
- Unduhan dapat dilanjutkan bila terputus. Setelah diekstrak, berkas debug dibuang.
- Tombol **Pilih berkas** menerima ZIP yang sudah diunduh, untuk komputer tanpa internet.
- Database hanya diunduh sekali. Memperbarui JournalDock tidak mengunduhnya lagi, kecuali versi MySQL-nya naik.
- Data MySQL bawaan selalu di disk lokal, tidak pernah di folder jaringan.

## MySQL di server lain

Diatur lewat panel, `journaldock --database`, atau langsung di [berkas konfigurasi](konfigurasi.md).

Sebelum pengaturan disimpan, tombol **Uji koneksi** memeriksa:

1. Server dapat dihubungi dan kata sandinya benar.
2. Servernya MySQL versi 9.7 ke atas. Versi lebih lama dan MariaDB ditolak dengan penjelasan. Versi yang lebih baru daripada yang sudah diuji diterima dengan pemberitahuan.
3. Pengguna punya hak membuat dan mengubah tabel di database itu.
4. Database kosong, atau memang milik JournalDock. Database aplikasi lain tidak disentuh.
5. Tidak ada JournalDock lain yang sedang memakainya.

Aturan lain:

- Koneksi ke komputer lain wajib memakai TLS. Mematikannya harus dilakukan dengan sengaja dan disertai peringatan.
- Gunakan akun khusus yang hanya berhak atas satu database, bukan `root`.
- Panel tetap menampilkan status koneksi, tetapi tidak punya tombol Jalankan atau Hentikan untuk server ini.
- Bila koneksi putus, situs menampilkan halaman gangguan dan mencoba lagi. JournalDock tidak pernah beralih diam-diam ke database bawaan, karena data akan terpecah.

### Pindah antara bawaan dan server lain

1. Uji server tujuan.
2. Hentikan situs dan cadangkan.
3. Salin data, lalu cocokkan jumlah baris tiap tabel.
4. Beralih. Data di tempat lama tidak dihapus.

### Cadangan dan rollback

Keduanya tetap berlaku untuk server lain: database disalin lewat jaringan sebelum pembaruan, dan dikembalikan bila pembaruan gagal. Untuk database besar, ini lebih lama daripada database bawaan.

Alat cadangan MySQL (`mysqldump`) tidak tersedia bila MySQL tidak diunduh. Cara mencadangkan tanpa alat itu diuji pada Fase 0.
