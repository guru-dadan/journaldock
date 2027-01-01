# Pengamanan

> Ini rancangan. Belum ada kode aplikasinya.

| Ancaman | Pengamanan |
| --- | --- |
| Pembaruan palsu, termasuk bila akun GitHub dibobol | Manifest ditandatangani; kunci publik tertanam di aplikasi, kunci privat tidak disimpan di GitHub |
| MySQL yang rusak atau diganti | SHA-256 tetap di dalam rilis; berkas yang tidak cocok ditolak |
| Diturunkan ke versi lama yang bercelah | Versi yang lebih rendah ditolak, kecuali lewat `--rollback` |
| Akun admin web dibobol | Situs hanya menampilkan pemberitahuan versi baru; memasangnya hanya dari panel atau CLI |
| Database bawaan diakses dari luar | Hanya `127.0.0.1`, kata sandi acak tiap pemasangan, akun aplikasi dengan hak terbatas |
| Kunci rahasia terbaca | Hak akses `data/config` dibatasi; rahasia tidak masuk log |
| Percobaan masuk berulang | Pembatasan laju dan 2FA |
| Koneksi ke MySQL di server lain disadap | TLS wajib untuk koneksi ke komputer lain |
| Kunci cloud bocor | Terenkripsi, tidak masuk log, dan hanya berhak atas satu bucket |
| Berkas unggahan berbahaya | Jenis diperiksa dari isi, disimpan di luar folder publik |

Kunci privat penandatangan harus punya cadangan luring. Bila hilang, pemasangan yang sudah ada tidak bisa menerima pembaruan otomatis lagi.
