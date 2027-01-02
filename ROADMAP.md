# Roadmap JournalDock

JournalDock adalah sistem pengelolaan jurnal ilmiah seperti Open Journal Systems (OJS), tetapi dikemas portabel seperti XAMPP atau Laragon: **seluruh ekosistemnya (aplikasi, database, pengaturan, dan data) terpusat di satu folder dan sekali jalan.** Portabel di sini bukan berarti tanpa instalasi; installer boleh ada. Basis data diunduh dengan satu klik dari panel. Di server Linux cukup satu perintah.

Status: **perencanaan, belum ada kode aplikasi.** Terakhir diperbarui 1 Januari 2027.

Fase diurutkan berdasarkan ketergantungan, bukan tanggal. Sebuah fase selesai bila semua kriteria selesainya terpenuhi.

## Tujuan produk

1. **Windows:** seperti Laragon. Pasang lewat installer (atau ekstrak ZIP), buka `JournalDock.exe`, lalu klik **Jalankan** sekali. MySQL diunduh, database disiapkan, aplikasi dinyalakan, dan browser dibuka secara otomatis.
2. **macOS:** buka `JournalDock.app`, lalu langkahnya sama. Tersedia untuk Apple Silicon dan Intel.
3. **Linux:** `journaldock --install` untuk memasang dan `journaldock --update` untuk memperbarui.
4. Tidak perlu memasang PHP, Node, Composer, atau web server. Di Windows dan macOS tidak perlu hak administrator.
5. Internet hanya diperlukan untuk mengunduh database dan pembaruan. Keduanya juga dapat dipasang dari berkas yang sudah diunduh.
6. Secara bawaan seluruh data ada di satu folder. Memindahkan folder itu berarti memindahkan seluruh jurnal. Berkas jurnal dapat dipindah ke folder lain, NAS, atau cloud, dan database dapat memakai MySQL di server lain.
7. Semua pengaturan dapat diubah dari panel, CLI, atau berkas di folder `config`. Port dapat diganti, dan bentrokan port dijelaskan, bukan hanya gagal.
8. Pembaruan diperiksa keasliannya, mencadangkan data lebih dulu, dan dapat dikembalikan.

Fitur yang bertentangan dengan tujuan ini dibahas dulu dengan pemilik proyek.

## Rancangan

Rinciannya ada di [docs/](docs/README.md): [kebutuhan sistem](docs/system-requirements.md), [arsitektur](docs/architecture.md), [panel dan CLI](docs/panel-and-cli.md), [konfigurasi](docs/configuration.md), [database](docs/database.md), [penyimpanan](docs/storage.md), [cadangan dan pembaruan](docs/backup-and-updates.md), serta [keamanan](docs/security.md).

## Risiko utama

| Risiko | Penanganan |
| --- | --- |
| Kerangka masih beta; enam rilis minor sudah terbit sejak Oktober 2026 | Kunci versi lewat `Cargo.lock`, naikkan satu rilis minor per perubahan |
| MySQL di Windows membutuhkan Microsoft Visual C++ Redistributable, yang belum tentu ada | Sertakan DLL yang diperlukan di paket JournalDock; uji di Windows bersih pada Fase 0 |
| Unduhan MySQL Windows 340 MB gagal di internet lambat | Unduhan dapat dilanjutkan, atau memakai berkas yang sudah diunduh |
| Alamat unduhan MySQL berubah saat versi baru keluar | Simpan lebih dari satu alamat; SHA-256 tetap menjadi penentu |
| Pembaruan gagal di tengah jalan | Cadangan, uji setelah pembaruan, dan pengembalian otomatis |
| MySQL di Ubuntu membutuhkan pustaka sistem yang mungkin belum ada | `--install` memeriksa dan menjelaskannya; uji di tiap versi Ubuntu yang didukung |
| NAS atau cloud terputus | Batas waktu, pesan jelas, dan tugas latar yang diulang |
| Data rusak saat komputer mati atau USB dicabut mendadak | InnoDB, penghentian yang benar, cadangan otomatis, uji matikan paksa |
| macOS memblokir aplikasi yang tidak disahkan Apple, dan akun Apple Developer belum ada | Rilis awal tanpa pengesahan, dengan panduan membukanya lewat Pengaturan Sistem; akun dibuat bila pengguna Mac sudah ada |
| MySQL 9.7 tidak berjalan di sistem lama yang masih didukung Rust | Untuk sementara tidak didukung: MySQL di server lain pun memakai alat resmi MySQL 9.7. Ganti alat itu dengan pustaka Rust bila banyak yang membutuhkan; lihat [kebutuhan sistem](docs/system-requirements.md) |
| Belum ada Mac maupun penguji Mac | Tes otomatis dan tangkapan layar panel di GitHub Actions; paket macOS diberi label beta sampai dicoba orang di Mac sungguhan |
| Tiga sistem dan dua jenis prosesor Mac memperbanyak pengujian | Satu inti bersama, tes otomatis di ketiga sistem sejak Fase 0 |
| Oracle tidak lagi menyediakan tambalan keamanan MySQL terbaru untuk Mac Intel (terakhir 9.7.4) | Pakai 9.7.4 sementara, atau MySQL di server lain; tinjau dukungan Mac Intel sebelum 1.0 |
| Mesin Mac Intel di GitHub Actions dihentikan sekitar akhir 2027 | Paket Intel tetap dibangun dari mesin Apple Silicon; pengujiannya pindah ke Mac Intel sungguhan atau sewaan. Siapkan sebelum mesin itu dihentikan |
| Windows SmartScreen atau antivirus memblokir `.exe` tanpa tanda tangan | Tanda tangan kode sebelum rilis umum; terbitkan checksum |
| Lisensi: MySQL Community memakai GPLv2, JournalDock memakai Apache 2.0 | MySQL diunduh pengguna dari server resmi dan berjalan sebagai program terpisah; kita tidak membagikan ulang |
| Identitas penelaah atau penulis bocor | Uji otomatis khusus anonimitas |

## Fase 0: Pembuktian portabel

Belum ada fitur jurnal. Tujuannya membuktikan tujuan produk dapat dicapai.

- [x] Buat kerangka Laravel Rust dengan fitur `database-mysql`, menggantikan PostgreSQL bawaannya
- [x] Ganti `.gitignore` Visual Studio dengan versi kerangka; pertahankan pengecualian `AGENTS.md`, `CLAUDE.md`, `.agents/`, dan `.claude/`
- [ ] Siapkan Node versi yang didukung untuk build (`^22.18`, `^24.11`, atau `>=26`)
- [x] Tetapkan rilis MySQL 9.7 terbaru beserta SHA-256 untuk Windows, macOS, dan Linux
- [ ] Inti bersama: unduh dan periksa MySQL, siapkan database, jalankan dan hentikan semua proses
- [x] CLI minimal di atas inti itu: `--install`, `--start`, `--stop`, `--status`
- [x] Skrip yang menghasilkan paket Windows, macOS, dan Linux
- [ ] CI mengompilasi dan menjalankan tes di ketiga sistem
- [ ] Pilih pustaka panel yang berjalan di Windows dan macOS, termasuk ikon tray dan menu bar
- [x] Ukur pemakaian memori dan tetapkan pengaturan MySQL hemat memori
- [ ] Uji teknis:
  - [x] Kerangka berjalan penuh di MySQL 9.7: migrasi, antrean, sesi, workflow, full-text
  - [ ] macOS di mesin GitHub Actions, Apple Silicon dan Intel: pasang, jalankan, hentikan, dan pindahkan data
  - [ ] Ubuntu Server LTS bersih, berjalan sebagai layanan systemd
  - [ ] Windows bersih tanpa Visual C++ Redistributable dan tanpa hak administrator
  - [ ] Windows 10, dan komputer virtual dengan RAM 2 GB
  - [ ] Ubuntu 20.04 dan 22.04
  - [x] Path dengan spasi dan huruf non-ASCII
  - [x] Folder dipindah ke drive lain, lalu dibuka lagi
  - [ ] Berjalan bersamaan dengan XAMPP atau Laragon
  - [x] Proses dimatikan paksa, lalu dibuka lagi tanpa kehilangan data
  - [ ] Terhubung ke MySQL di komputer lain lewat TLS
  - [ ] Cadangkan dan pulihkan database tanpa `mysqldump`
  - [x] Folder `data/` terpisah dari `app/`
  - [ ] Tulis, baca, dan unduh berkas di folder jaringan, MinIO, R2, dan Google Cloud Storage

**Selesai bila** di Windows, Linux, dan macOS yang bersih, halaman JournalDock muncul tanpa memasang apa pun secara manual.

**Titik putusan:** bila gagal, tinjau ulang kerangka atau basis data sebelum fitur dibangun.

## Fase 1: Panel, CLI, dan penyiapan

- [ ] Panel status di Windows dan macOS, dengan ikon tray atau menu bar, sesuai [rancangan](docs/panel-and-cli.md)
- [x] Sekali klik **Jalankan** seperti Laragon: unduh MySQL bila belum ada, siapkan database, nyalakan semuanya, lalu buka browser. Kemajuan terlihat, dapat dibatalkan dan dilanjutkan, dan berkas MySQL dapat dipilih sendiri
- [x] Installer Windows: pilih folder, pintasan, dan uninstaller yang bertanya sebelum menyentuh data. Isinya sama dengan ZIP, tanpa MySQL
- [x] Folder konfigurasi yang dapat diubah dari panel, CLI, dan penyunting teks
- [x] Pakai MySQL di server lain: uji koneksi dan pemindahan data, pergi dan kembali
- [x] Periksa bentrokan port dan ganti port dari panel maupun CLI
- [x] Pekerja antrean dan penjadwal dihidupkan ulang bila berhenti
- [x] Layanan systemd di Linux lewat `sudo ./journaldock --install`
- [x] Perintah `--restart` dan `--check-config`
- [x] Perintah `--database` dan `--set-memory`
- [ ] Perintah `--storage`, bersama fiturnya di Fase 4
- [ ] Panel untuk Linux desktop dengan nama `journaldock-gui`, sesudah layanan systemd: paket yang sama dengan server, entri di menu aplikasi, ikon tray bila desktopnya mendukung, dan uji tampilan di CI. Distro lain menyusul setelah ada pengujinya
- [x] Panduan penyiapan di browser: bahasa, akun admin, jurnal pertama
- [x] Tombol **Cadangkan** dan **Pulihkan** di panel, beserta perintah CLI-nya, termasuk antarsistem operasi
- [x] Cadangan dengan kata sandi
- [x] Tangkapan layar panel macOS dari GitHub Actions di setiap perubahan
- [x] Pesan galat yang dapat dipahami orang awam, dengan halaman pemecahan masalah

**Selesai bila** orang nonteknis dapat memasang, mengganti port, mencadangkan, dan memindahkan JournalDock tanpa bantuan, serta data berhasil dipindah dari MySQL bawaan ke server lain dan kembali lagi.

## Fase 2: Pembaruan dan rilis otomatis

- [x] CI: format, Clippy, tes dengan MySQL 9.7, pemeriksaan frontend
- [ ] Workflow rilis percobaan lewat tag (pra-rilis, tanpa manifest): paket keempat sistem, SHA-256, dan bukti asal build. Sudah ditulis di `release.yml`; centang setelah rilis pertama berhasil
- [ ] Rilis penuh lewat tag, dengan manifest bertanda tangan
- [ ] Paket macOS dengan tanda tangan ad-hoc; pengesahan Apple menyusul bila akunnya ada
- [x] Penandatanganan manifest (`journaldock-sign`) dan prosedur penyimpanan kunci. Kuncinya sendiri dibuat pemilik proyek sebelum rilis pertama
- [ ] Bukti asal build lewat GitHub artifact attestations (gratis untuk repo publik), sebagai lapisan tambahan
- [ ] Tombol **Perbarui** di panel dan `--update`, yang mengambil rilis dari GitHub. Sudah berjalan di Windows dengan server uji; centang setelah Full Test lolos dan satu rilis sungguhan diperbarui
- [ ] Cadangan otomatis, uji setelah pembaruan, dan rollback otomatis. Sudah berjalan di Windows; menunggu Full Test
- [ ] Rollback manual lewat tombol dan `--rollback`. Sudah berjalan di Windows; menunggu Full Test
- [ ] Panel dapat memperbarui dirinya sendiri di Windows dan macOS. Windows sudah; macOS belum dicoba di Mac sungguhan
- [x] Perbaiki `dependabot.yml` dan `SECURITY.md` yang masih templat
- [ ] Tes penolakan: manifest palsu, berkas rusak, versi lebih rendah, unduhan terputus, migrasi gagal, disk penuh, aplikasi baru tidak menyala, dan proses dimatikan di tiap langkah

**Selesai bila** versi lama diperbarui ke versi baru di Windows, Linux, dan macOS, dan setiap skenario tes penolakan berakhir dengan versi lama tetap berjalan dan data utuh.

Mulai fase ini, **setiap fase harus menghasilkan rilis yang dapat diperbarui dari rilis sebelumnya**, beserta panduan penggunanya.

## Fase 3: Pengguna, jurnal, dan peran

- [x] Login, logout, dan pembatasan percobaan
- [x] Ganti kata sandi yang lupa lewat tautan dari panel dan CLI
- [ ] Registrasi, reset kata sandi lewat email, 2FA
- [x] Membuat jurnal: nama, slug, bahasa utama, ISSN, dan halaman publiknya
- [ ] Mengubah jurnal, kebijakan, dan rubrik
- [x] Jurnal hanya terlihat oleh admin situs dan pengguna yang punya peran di sana
- [ ] Mengelola peran: admin, manajer jurnal, editor, editor bagian, penelaah, penyunting, penulis
- [ ] Undangan peran
- [ ] Pengiriman email lewat SMTP, diatur dari browser, dengan tombol kirim email percobaan; tanpa SMTP, pesan dan tautan tetap tersedia di aplikasi
- [ ] Isian siap pakai untuk Mailjet, Cloudflare Email Service, dan Gmail, di samping SMTP umum
- [ ] Antarmuka Indonesia dan Inggris. Sudah berlaku untuk semua halaman yang ada dan dijaga tes; centang di akhir fase

**Selesai bila** dua jurnal hidup berdampingan dan tes membuktikan pengguna jurnal A tidak dapat melihat data jurnal B.

## Fase 4: Kiriman naskah

- [ ] Formulir bertahap dengan draf
- [ ] Judul, abstrak, dan kata kunci multibahasa
- [ ] Penulis bersama: urutan, afiliasi, ORCID, korespondensi
- [ ] Unggah berkas dengan riwayat versi
- [ ] Pilih lokasi penyimpanan: folder lain, NAS, S3, R2, S3-compatible, dan GCS
- [ ] Uji koneksi dan pemindahan lokasi dari panel maupun CLI
- [ ] Pernyataan etika, hak cipta, dan lisensi
- [ ] Dasbor penulis dan antrean editor

**Selesai bila** penulis dapat mengirim naskah lengkap, pengguna tanpa izin tidak dapat mengunduh berkasnya, dan semua berkas berhasil dipindah dari folder bawaan ke S3-compatible lalu kembali lagi tanpa ada yang hilang.

## Fase 5: Telaah sejawat

- [ ] Penugasan editor dan penolakan awal
- [ ] Undangan penelaah dan tenggat
- [ ] Mode tertutup ganda, tertutup tunggal, dan terbuka
- [ ] Formulir telaah per jurnal
- [ ] Keputusan dan putaran revisi
- [ ] Pengingat otomatis; yang terlewat saat aplikasi mati disusulkan ketika dibuka
- [ ] Log aktivitas naskah

**Selesai bila** satu naskah melewati dua putaran revisi sampai diterima, dan tes membuktikan identitas tidak bocor lewat halaman, email, atau nama berkas.

## Fase 6: Penerbitan

- [ ] Penyuntingan, tata letak, dan persetujuan proof
- [ ] Galley PDF dan HTML
- [ ] Volume, nomor, daftar isi, jadwal terbit
- [ ] Situs publik: beranda, terbitan, artikel, arsip, dewan redaksi
- [ ] Pencarian artikel
- [ ] Format sitasi APA, BibTeX, RIS
- [ ] Koreksi, versi artikel, dan penarikan

**Selesai bila** satu terbitan lengkap tayang dari paket portabel.

**Batas MVP:** setelah fase ini, jurnal nyata sudah dapat mulai memakai JournalDock.

## Fase 7: Mode jaringan dan publik

- [ ] Ganti mode dari panel dan CLI, dengan penjelasan risikonya
- [ ] Mode jaringan: alamat LAN dan izin firewall
- [ ] Mode publik: domain, HTTPS, layanan systemd di Linux atau layanan Windows
- [ ] Cloudflare Tunnel dari panel dan CLI, tanpa IP publik dan tanpa membuka port: klik, masuk ke Cloudflare di browser, pilih domain, lalu tunnel dan DNS dibuat otomatis
- [ ] Alamat percobaan sementara lewat Cloudflare tanpa akun dan domain, hanya untuk demo
- [ ] `cloudflared` diunduh hanya saat fitur ini dipakai, diperiksa SHA-256-nya, dan dijalankan serta dihentikan bersama JournalDock
- [ ] Pembatasan laju, batas unggahan, audit keamanan
- [ ] Cadangan terjadwal ke folder lain
- [ ] Pindahkan jurnal dari Windows atau macOS ke Linux lewat cadangan

**Selesai bila** jurnal dari laptop Windows dipindahkan ke server Linux dan dapat dibuka lewat HTTPS.

## Fase 8: Pengindeksan

- [ ] Metadata Google Scholar, JSON-LD, sitemap
- [ ] OAI-PMH 2.0
- [ ] Pendaftaran DOI Crossref, opsional per jurnal, dengan akun milik jurnal itu sendiri
- [ ] Ekspor JATS dan DOAJ
- [ ] Persiapan Garuda dan SINTA; periksa persyaratan yang berlaku saat itu
- [ ] Statistik kunjungan dan unduhan

**Selesai bila** endpoint lolos validator OAI-PMH XML DOI lolos skema resmi Crossref, dan pengirimannya lolos tes dengan server tiruan. Jurnal tanpa DOI tetap berfungsi penuh.

## Fase 9: Pindah dari OJS dan rilis

- [ ] Uji impor memakai [data contoh resmi PKP](https://github.com/pkp/datasets)
- [ ] Impor OJS 3.x: pengguna, terbitan, artikel, berkas
- [ ] Pengalihan alamat OJS lama
- [ ] Tanda tangan kode Windows; ajukan program gratis [SignPath Foundation](https://signpath.org/terms.html) setelah ada rilis publik pertama. Ini terpisah dari kunci pembaruan, dan tidak menahan rilis
  - Semua komponen harus berlisensi open source, sedangkan panel memakai Slint dengan lisensi *royalty-free*. Putuskan dulu: tanyakan ke SignPath, atau pakai Slint dengan GPLv3 sehingga paket berisi panel dibagikan dengan syarat GPLv3
  - Tanyakan apakah MySQL yang hanya diunduh, tidak dibundel, menjadi masalah
  - Siapkan 2FA di GitHub, bagian "Code signing policy" di README dan halaman unduhan, serta persetujuan manual tiap rilis
  - Penerbit yang tampil di Windows adalah "SignPath Foundation". Reputasi proyek dinilai, jadi pengajuan dapat ditolak
- [ ] Pemenuhan lisensi semua komponen bawaan
- [ ] Ekspor dan penghapusan data pribadi sesuai UU PDP
- [ ] Lengkapi semua panduan di `docs/` dengan gambar

**Rilis 1.0 bila** data contoh resmi OJS berhasil diimpor, satu terbitan penuh berhasil dijalankan dari kiriman sampai terbit, dan paket lolos tes di ketiga sistem. Paket macOS boleh rilis dengan label beta bila belum dicoba di Mac sungguhan.

## Sesudah 1.0

Penyimpanan WebDAV, panel untuk Linux desktop, pembayaran APC, plugin, tema per jurnal, pemeriksaan kemiripan, konversi DOCX ke JATS, dan fitur AI.

### Jenis terbitan lain

Tetap satu aplikasi. Tiap jenis dapat diaktifkan sendiri, dan yang tidak aktif tidak tampil di menu.

1. **Pracetak**, acuan alurnya Open Preprint Systems (OPS). Moderasi tanpa telaah, tanpa volume dan nomor. Pracetak dapat diajukan ke jurnal tanpa mengunggah ulang.
2. **Buku**, acuan alurnya Open Monograph Press (OMP). Bab, seri, katalog, ISBN, dan metadata ONIX. Isi lengkapnya dapat dikhususkan untuk anggota. Dikerjakan bila sudah ada penerbit yang membutuhkannya.

Sampai 1.0 selesai, tidak ada tabel atau pengaturan untuk keduanya, termasuk keanggotaan di bawah. Yang dijaga hanya ini: akun, berkas, dan kontributor tidak bergantung pada volume dan nomor jurnal.

### Keanggotaan pembaca

Anggota login untuk membaca terbitan tertentu secara online. Dikerjakan sebelum atau bersama modul buku, dan berlaku juga untuk jurnal.

- Akses diatur per terbitan: terbuka (bawaan), anggota, jaringan lembaga, atau terbuka otomatis pada tanggal tertentu.
- Halaman utama, katalog, judul, dan abstrak selalu terbuka tanpa login.
- Satu akun untuk semua peran, tetapi keanggotaan disimpan terpisah dari peran redaksi. Menjadi anggota tidak pernah memberi akses ke naskah atau telaah.
- Izin diperiksa di server setiap kali isi dibuka.
- Anggota disetujui satu per satu atau dimasukkan dari daftar, dengan masa berlaku.

Tidak termasuk: peminjaman buku fisik, denda, dan DRM.

## Acuan

**Open Journal Systems (OJS)** menjadi acuan fitur dan istilah. [Janeway](https://github.com/openlibhums/janeway) menjadi pembanding, terutama untuk alur editorial dan tampilan.

Yang ditiru adalah alur kerjanya, bukan kodenya. OJS berlisensi GPL-3.0 dan Janeway AGPL-3.0, sedangkan JournalDock Apache 2.0, jadi kode dan template mereka tidak boleh disalin.

## Yang sudah diputuskan

| Hal | Keputusan |
| --- | --- |
| Arti portabel | Seluruh ekosistem di satu folder dan sekali jalan, seperti XAMPP atau Laragon; bukan berarti tanpa instalasi |
| Paket Windows | Installer sebagai pilihan utama, ZIP sebagai pilihan lain; MySQL diunduh pengguna saat pertama dijalankan |
| Nomor versi | Mulai dari 0.0.1, tanpa akhiran seperti alpha atau beta |
| Sumber MySQL | Server resmi MySQL |
| MySQL di server lain | Hanya 9.7 ke atas |
| Sistem operasi minimum | Serendah yang dimungkinkan Rust dan MySQL |
| Mac | Apple Silicon dan Intel, masuk 1.0 |
| Penguji Mac dan akun Apple Developer | Belum ada; tidak menghalangi rilis |
| Jenis terbitan | 1.0 khusus jurnal; pracetak lalu buku sesudahnya, dalam aplikasi yang sama |
| Akses baca | Terbuka sebagai bawaan; login anggota diatur per terbitan, sesudah 1.0 |
| Jurnal acuan | OJS, dengan data contoh resminya |
| Keanggotaan Crossref dan DOI | Urusan tiap jurnal, bukan JournalDock |
| Kunci penandatangan pembaruan | Dipegang pemilik proyek, dengan dua salinan di luar GitHub; dibuat pada Fase 2 |
