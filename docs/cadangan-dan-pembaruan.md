# Cadangan dan pembaruan

> Ini rancangan. Belum ada kode aplikasinya.

## Cadangan

- Tersedia di panel dan CLI, dengan hasil yang sama. Cadangan dapat dipulihkan di sistem operasi mana pun yang didukung.
- Satu berkas berisi basis data, berkas jurnal, pengaturan, dan versi aplikasinya.
- Bila berkas jurnal ada di NAS atau cloud, pengguna memilih: ikut dicadangkan, atau hanya daftar berkas dan SHA-256-nya. Panel menyebutkan dengan jelas bila berkas tidak ikut.
- Cadangan memuat kunci rahasia dan identitas penelaah. Panel mengingatkan agar disimpan di tempat aman dan menyediakan pilihan kata sandi.
- Ruang disk diperiksa sebelum mulai. Cadangan baru dianggap berhasil setelah isinya diperiksa.
- Sebelum memulihkan, keadaan sekarang dicadangkan dulu supaya salah pilih masih dapat dibatalkan.
- Cadangan otomatis sebelum pembaruan disimpan terbatas jumlahnya. Cadangan yang dibuat pengguna tidak pernah dihapus otomatis.

## Pembaruan lewat GitHub

Repo sudah publik, jadi GitHub Releases dapat dipakai langsung tanpa server tambahan.

1. Tag versi memicu GitHub Actions, yang membuat paket Windows, macOS, dan Linux. Pengesahan Apple untuk paket macOS menyusul bila akunnya sudah ada.
2. Setiap rilis memuat manifest: versi, SHA-256 tiap berkas, dan versi MySQL yang dibutuhkan. Manifest ditandatangani di komputer pemegang kunci, baru kemudian rilis diterbitkan.
3. Aplikasi membaca manifest rilis terbaru, lalu memberi tahu bila ada versi baru. **Pemasangan selalu menunggu persetujuan pengguna.**
4. Setelah disetujui: unduh, periksa tanda tangan dan SHA-256, hentikan layanan, cadangkan, ganti `app/`, migrasi, lalu uji.
5. Bila ada langkah yang gagal, versi lama dikembalikan otomatis.

### Kembali ke versi sebelumnya

| | Otomatis | Manual |
| --- | --- | --- |
| Kapan | Pembaruan gagal di langkah mana pun | Pembaruan berhasil, tetapi pengguna ingin kembali |
| Cara | Tanpa tindakan pengguna | Tombol di panel atau `--rollback` |
| Data | Tidak ada yang hilang, karena situs belum dibuka kembali | Data yang masuk setelah pembaruan hilang |

- Pembaruan tidak menghapus atau menimpa berkas jurnal, jadi rollback tidak perlu mengembalikannya.
- Migrasi hanya berjalan maju, jadi kembali ke versi lama berarti memulihkan program **dan** basis data dari sebelum pembaruan.
- Rollback manual menampilkan waktu cadangannya dan meminta konfirmasi. Keadaan sekarang dicadangkan dulu.
- Versi sebelumnya tetap disimpan sampai pembaruan berikutnya berhasil.
- Kemajuan pembaruan dicatat di disk. Bila listrik padam di tengah jalan, pembukaan berikutnya menyelesaikan rollback sebelum menjalankan situs.
- Setelah rollback, panel dan CLI menjelaskan penyebabnya dan letak log.
