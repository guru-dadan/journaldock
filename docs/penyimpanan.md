# Penyimpanan berkas jurnal

> Ini rancangan. Belum ada kode aplikasinya.

| Lokasi | Cocok untuk | Dukungan |
| --- | --- | --- |
| `data/files/` (bawaan) | Hampir semua pemakaian awal | 1.0 |
| Folder atau drive lain | Disk utama sempit | 1.0 |
| Folder jaringan atau NAS (SMB, NFS) | Kantor atau kampus yang punya server berkas | 1.0, sebagai folder biasa |
| Amazon S3 | Jurnal publik | 1.0, bawaan kerangka |
| Cloudflare R2 | Jurnal publik | 1.0, bawaan kerangka |
| MinIO dan layanan S3-compatible lain | Cloud milik sendiri | 1.0, bawaan kerangka |
| Google Cloud Storage | Jurnal publik | 1.0 bila lolos uji lewat mode kompatibel S3 |
| WebDAV (misalnya Nextcloud) | Yang sudah memakainya | Sesudah 1.0; kerangka belum menyediakannya |

- Berkas tidak disimpan di folder `www` atau `public`, karena naskah yang sedang ditelaah akan dapat dibuka siapa saja. Berkas terbit dibagikan lewat alamat JournalDock.
- Halaman ini hanya tentang berkas jurnal. Jangan menaruh folder data MySQL di NAS; untuk memakai [MySQL di server lain](database.md), hubungkan ke servernya.
- Basis data hanya menyimpan path relatif, jadi berpindah lokasi tidak mengubah alamat artikel.
- Bucket harus privat. Penyiapan memeriksanya dan menolak bucket yang dapat dibaca publik.
- Kunci akses disimpan terenkripsi, tidak ditampilkan lagi, dan disarankan hanya berhak atas satu bucket.
- Penyimpanan berlaku untuk seluruh pemasangan, bukan per jurnal.

## Mengganti lokasi

1. Uji lokasi baru dengan menulis, membaca, dan menghapus berkas percobaan.
2. Salin semua berkas sementara situs tetap berjalan. Penyalinan dapat dilanjutkan bila terputus.
3. Cocokkan jumlah, ukuran, dan SHA-256.
4. Beralih ke lokasi baru setelah semuanya cocok.
5. Berkas lama dipertahankan sampai pengguna sendiri menghapusnya.

Bila lokasi tidak dapat dihubungi, situs dan metadata tetap berjalan. Unggahan ditolak dengan pesan jelas, dan panel menampilkan peringatan. Berkas tidak dialihkan diam-diam ke lokasi lain.
