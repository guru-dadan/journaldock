# Konfigurasi

> Yang sudah berlaku: `port` di `[app]`, serta `port` dan `memory` di `[database]`. Pengaturan lain masih rancangan dan ditolak bila ditulis.

Semua pengaturan pemasangan ada di `data/config/`. Folder ini berada di `data/`, jadi tidak tertimpa saat pembaruan dan ikut dicadangkan.

| Berkas | Isi | Boleh diedit sendiri? |
| --- | --- | --- |
| `journaldock.toml` | Port, mode, database, penyimpanan | Ya |
| `secrets.toml` | Kata sandi dan kunci | Sebaiknya lewat panel atau CLI |

Panel, CLI, dan penyunting teks mengubah berkas yang sama. Tidak ada pengaturan yang hanya bisa diubah dari salah satunya.

## Contoh `journaldock.toml`

```toml
[app]
mode = "local"              # local, network, atau public
port = 8080
url = "http://localhost:8080"

[database]
source = "bundled"          # bundled (bawaan) atau external (server lain)
port = 33070                # untuk bundled
memory = "low"              # low, normal, atau high; untuk bundled

# Dipakai bila source = "external"
# host = "db.kampus.example"
# port = 3306
# name = "journaldock"
# user = "journaldock"
# tls = true

[storage]
driver = "local"            # local atau s3 (S3, R2, MinIO, GCS)
path = "data/files"         # untuk local; boleh folder lain atau NAS

# Dipakai bila driver = "s3"
# bucket = "jurnal-saya"
# region = "auto"
# endpoint = "https://ACCOUNT_ID.r2.cloudflarestorage.com"

[updates]
check = true                # hanya memeriksa; pemasangan selalu menunggu persetujuan
```

Kata sandi database dan kunci cloud ada di `secrets.toml`, sehingga `journaldock.toml` aman dibagikan saat meminta bantuan.

## Saat konfigurasi diubah

- Perubahan berlaku setelah layanan dijalankan ulang. Panel menawarkannya secara langsung.
- `journaldock --check-config` memeriksa berkas tanpa menjalankan apa pun.
- Kesalahan disebutkan beserta nomor baris dan cara memperbaikinya. JournalDock tidak berjalan dengan konfigurasi yang salah, dan tidak menebak nilainya.
- Sebelum panel atau CLI menulis, salinan berkas lama disimpan. Komentar buatan pengguna dipertahankan.
- Mengganti `source` atau `driver` langsung di berkas **tidak memindahkan data**. Bila tujuannya kosong sementara tempat lama berisi data, JournalDock berhenti dan mengarahkan ke fitur pemindahan.

## Pengaturan yang tidak ada di sini

Pengaturan jurnal (nama, ISSN, kebijakan, peran, SMTP) diatur dari browser dan disimpan di database.
