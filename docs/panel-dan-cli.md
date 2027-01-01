# Panel dan CLI

> Ini rancangan. Belum ada kode aplikasinya.

## Panel Windows dan macOS

Panel dibuka dari ikon tray di Windows atau ikon menu bar di macOS. Isinya sama di kedua sistem. Menutup jendela tidak menghentikan JournalDock; **Keluar** di menu ikon menghentikan semuanya.

| Baris | Yang ditampilkan | Tombol |
| --- | --- | --- |
| Database | Belum diunduh, berhenti, menyala, atau galat; versi dan port | Unduh, Jalankan, Hentikan, Pakai server lain |
| Aplikasi | Berhenti, menyala, atau galat; versi dan port | Jalankan, Hentikan, Buka di browser |
| Pekerja latar | Antrean dan penjadwal | Jalankan ulang |
| Penyimpanan | Lokasi aktif, ruang tersisa bila diketahui, dan hasil uji terakhir | Ganti lokasi, Uji koneksi |
| Port | Bebas atau bentrok, beserta nama program yang memakainya | Ganti port |
| Cadangan | Waktu dan ukuran cadangan terakhir | Cadangkan sekarang, Pulihkan, Buka folder |
| Pembaruan | Versi sekarang, versi terbaru, dan hasil pembaruan terakhir | Periksa, Perbarui, Kembalikan versi sebelumnya |

Status berasal dari pemeriksaan nyata: MySQL dicoba dihubungi dan alamat `/up` milik aplikasi dicoba dibuka. Proses yang ada belum tentu berfungsi.

## Perintah CLI

| Perintah | Fungsi |
| --- | --- |
| `journaldock --install` | Unduh database, siapkan data, daftarkan layanan systemd |
| `journaldock --update` | Periksa, cadangkan, perbarui, dan uji |
| `journaldock --status` | Status database, aplikasi, pekerja, dan port |
| `journaldock --start`, `--stop`, `--restart` | Kendalikan layanan |
| `journaldock --set-port 8080` | Ganti port aplikasi |
| `journaldock --set-db-port 33070` | Ganti port database |
| `journaldock --database` | Lihat, uji, ganti, dan pindahkan database |
| `journaldock --check-config` | Periksa berkas konfigurasi |
| `journaldock --storage` | Lihat, uji, ganti, dan pindahkan lokasi berkas |
| `journaldock --backup`, `--restore <berkas>` | Cadangkan dan pulihkan |
| `journaldock --rollback` | Kembali ke versi sebelum pembaruan |

Panel dan CLI memakai inti yang sama, jadi perilakunya tidak boleh berbeda. `--install` di Ubuntu memerlukan `sudo`, tetapi layanannya berjalan sebagai pengguna khusus, bukan root.

## Port

- Pada pemakaian pertama dipilih port yang kosong, lalu **disimpan** supaya alamat tidak berubah-ubah.
- Bila port tersimpan ternyata dipakai program lain, tampilkan nama programnya dan tawarkan port kosong. Jangan mengganti diam-diam.
- Port baru diperiksa sebelum disimpan. Alamat aplikasi ikut disesuaikan, lalu bagian yang terdampak dijalankan ulang.
- Port database bawaan selalu hanya untuk `127.0.0.1`, di semua mode.
