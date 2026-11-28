# ResitRapih (v1.5.0)

Aplikasi desktop Windows 64-bit (`ResitRapih.exe`) yang ringan dan mandiri untuk mendeteksi teks dari file tagihan, invoice, struk belanja, hingga **resit yuran siswa** (**PDF**, **JPG**, **JPEG**, **PNG**), merapikan nama file & folder arsipnya secara otomatis, mengekspor rekap Excel (`.xlsx`) & CSV, terhubung 2 arah dengan aplikasi pembukuan **Mali (`https://mali.makeapp.biz.id`)**, mengirim konfirmasi ke **Guru via WAHA (WhatsApp HTTP API)** dengan **Mesin Proteksi Anti-Ban 7 Lapis**, serta mendukung **Tema Kaca Transparan Blur (Windows 10/11 Native Acrylic/Mica)**.

> **Unduh Langsung (Windows 10/11 64-bit)**: Ambil file tunggal [`ResitRapih.exe`](https://github.com/Fakeriz/resit-rapih/releases/latest) pada halaman **Releases** (tanpa instalasi dan tanpa DLL tambahan).

![Tampilan Utama ResitRapih - Tema Kertas Struk](docs/resit-rapih-light.png)

## Tangkapan Layar Antarmuka

| Tema Kaca Transparan Blur (Kaca Malam) | Tema Gelap (Meja Malam) |
| --- | --- |
| ![Tema Kaca Transparan Blur](docs/resit-rapih-glass-blur.png) | ![Tema Gelap Meja Malam](docs/resit-rapih-dark.png) |

| Integrasi Pembukuan Mali (Sinkron 2 Arah) | Kirim Resit Yuran ke Guru via WAHA (Anti-Ban Aktif) |
| --- | --- |
| ![Integrasi Pembukuan Mali](docs/resit-rapih-mali-sync.png) | ![Kirim Resit via WAHA](docs/resit-rapih-waha-send.png) |

| Pengaturan WAHA, Anti-Ban 7 Lapis & Pemetaan Wali | Riwayat WAHA & Kesehatan Anti-Ban |
| --- | --- |
| ![Pengaturan WAHA dan Anti-Ban](docs/resit-rapih-waha-settings.png) | ![Riwayat WAHA dan Anti-Ban](docs/resit-rapih-waha-history.png) |

| Pengaturan Tema Kaca Blur, Folder & Explorer | Pengaturan OCR & AI Vision |
| --- | --- |
| ![Pengaturan Folder dan Tema Kaca Blur](docs/resit-rapih-folders.png) | ![Pengaturan OCR dan AI Vision](docs/resit-rapih-settings.png) |

| Halaman Awal Dropzone & Tempel Clipboard |
| --- |
| ![Halaman Dropzone](docs/resit-rapih-empty.png) |

## Fitur Utama (v1.5.0)

- **Antarmuka Tenang & Tata Letak Rapi (`tasteskill 2.5.1`)**:
  - **Baris Aturan Arsip 1 Baris & Editor Pola Terlipat**: Menampilkan sakelar `Kelompokkan Folder`, pemilih `Folder Utama`, dan pratinjau contoh jalur rapi dalam satu baris ringkas; klik **`Sesuaikan Pola`** untuk membuka editor pola nama file & subfolder dengan chip token yang membungkus otomatis tanpa terpotong di tepi kanan.
  - **Tabel Antrean Dua Baris & Pemotongan Tengah (`middle_truncate`)**: Kolom `Tujuan / Nama Baru` menampilkan nama file baru di baris pertama dan subfolder arsip di baris kedua, serta mempertahankan awal tanggal dan akhiran nominal/ekstensi pada lebar layar sempit.
  - **Disiplin Aksen Tenang & Hierarki Radius**: Warna aksen Forest Jade / Emerald dipusatkan pada identitas aplikasi, baris aktif yang sedang diperiksa, indikator koneksi, dan tombol aksi utama, sedangkan kotak centang, sakelar, radio, dan status `Siap` memakai tinta netral ber-kontras tinggi.
  - **Struktur Modal Pengaturan 2 Tingkat**: Seluruh tab pengaturan (termasuk **Integrasi Mali** dan **WAHA & Guru**) dipisahkan dengan garis rambut tipis langsung pada permukaan modal tanpa kotak bersarang tiga lapis.

- **Tema Kaca Transparan Blur (Kaca Es & Kaca Malam) dengan Native Windows 10/11 Acrylic/Mica**:
  - **4 Pilihan Tema**: `Kertas Struk (Terang)`, `Meja Malam (Gelap)`, **`Kaca Es (Terang Blur)`**, dan **`Kaca Malam (Gelap Blur)`**.
  - **Toggle 1 Klik di Top Bar**: Aktifkan atau matikan efek kaca transparan langsung lewat ikon kaca di samping sakelar Terang/Gelap (mengganti Terang/Gelap tetap mempertahankan mode Solid atau Blur).
  - **Native Windows 10/11 DWM Blur**: Otomatis memakai **Windows 11 Acrylic / Mica (`DwmSetWindowAttribute`)** dan **Windows 10 Acrylic (`SetWindowCompositionAttribute`)** serta dark titlebar tanpa DLL tambahan, lengkap dengan latar kedalaman ambient otomatis di lingkungan non-DWM.
  - **Kontrol Kepekatan Kaca & Aksesibilitas**: Atur tingkat kepekatan kaca (`72%..94%` dengan preset cepat `Bening 74%`, `Seimbang 82%`, `Pekat 90%`) di tab **Pengaturan -> Folder & Ekspor**. Kontras teks tetap lolos WCAG AA/AAA di atas wallpaper gelap maupun terang, dan otomatis kembali solid bila **Reduced Motion** diaktifkan.

- **Integrasi Akuntansi Mali 2 Arah (`https://mali.makeapp.biz.id`)**:
  - **Tarik Data Master (`Sinkron Data dari Mali`)**: Menarik daftar **murid aktif**, **guru**, **alias pengirim/wali**, dan **akun kas/bank leaf** (`102.01.01 - MAYBANK`, `100.01 - KASA RM`, dll.) secara non-destruktif tanpa menghapus daftar guru lokal. Cache murid juga otomatis meningkatkan akurasi deteksi nama siswa saat pemindaian OCR offline.
  - **Kirim Resit Yuran Siswa (`RM`/`MYR`)**: Otomatis atau 1 klik (`Kirim ke Mali` / `Kirim RM ke Mali`) mengunggah file + metadata ke Mali untuk membuat **Fiş seimbang** (`Fiş Mali #512`) atau **Draft Fiş** (`Draft Mali #18`), mengarsipkan ke Mali & Google Drive, serta mencatat statusnya pada lencana tabel dan Inspektor Dokumen.
  - **Kirim Tagihan Umum (`RM`/`MYR`) sebagai Draft Fiş**: Tagihan utilitas & operasional (`Listrik`, `Internet`, `Air`, `BBM`, `Belanja`, dll.) bermata uang RM dikirim sebagai **Draft Fiş** seimbang di Mali untuk tinjauan bendahara. Dokumen non-RM (`Rp`, `USD`, dll.) dilewati secara aman agar tidak mencampuri buku RM.
  - **Anti Kirim Ganda WhatsApp (`wa_already_sent`)**: Pilih mode *Antrean Anti-Ban Server Mali (Rekomendasi)* agar resit yuran RM diteruskan otomatis oleh server Mali tanpa memunculkan popup WAHA desktop ganda.
  - **Cara Membuat Token API (`mali_rr_...`)**: Masuk ke web Mali -> buka halaman **Profil & Keamanan** -> buat **Token API Scoped** baru (`resit:sync`, `resit:push`, `bill:push`) -> salin dan tempel ke tab **Pengaturan -> Integrasi Mali** di ResitRapih, lalu klik **Tes Koneksi** dan **Sinkron Data dari Mali**.

- **Deteksi Otomatis Multi-Format & Tempel Clipboard (`Ctrl+V`)**:
  - **PDF Digital & PDF Hasil Scan**: Mengekstrak teks PDF langsung atau mengekstrak gambar tertanam (`DCTDecode` / `FlateDecode`) lalu membacanya dengan OCR.
  - **Gambar (JPG, JPEG, PNG)**: Pra-pemrosesan otomatis agar teks struk thermal terbaca tajam.
  - **Tempel Langsung dari Clipboard (`Ctrl+V` / Tombol `Tempel`)**: Tempel screenshot bukti transfer dari WhatsApp Web, Snipping Tool, atau salinan file langsung ke ResitRapih tanpa harus menyimpan manual terlebih dahulu.
- **Ekspor Rekap Otomatis ke Excel (`.xlsx`) & CSV UTF-8**:
  - Menghasilkan file Microsoft Excel asli (`.xlsx` OpenXML) lengkap dengan header Forest Jade, kolom **Nominal numerik** yang langsung kompatibel dengan `SUM()` / `SUMIF()`, ringkasan total per mata uang di bagian bawah, serta tautan klik **`Buka File`** (`HYPERLINK`).
  - **Rekap Otomatis (`auto_export_recap`)**: Aktif secara default; setiap selesai rename atau kirim WAHA, otomatis memperbarui `Rekap_ResitRapih.xlsx` dan `Rekap_ResitRapih.csv` (UTF-8 BOM) di **Folder Utama**, menggabungkan entri lama dan baru secara rapi.
  - Tersedia juga tombol **`Ekspor Excel / CSV`** di bilah aksi bawah untuk menyimpan rekap manual kapan saja.
- **Deteksi Resit Ganda / Duplikat Otomatis**:
  - Memeriksa duplikat berdasarkan **hash SHA-256 identik**, **transaksi serupa** (tanggal, nominal, serta nomor resit/nama siswa/vendor sama), dan **file identik yang sudah ada di folder tujuan**.
  - Resit terindikasi duplikat otomatis tidak dicentang (`uncheck`) dan diberi lencana peringatan **`Duplikat`** agar tidak ter-rename atau terkirim dua kali ke Guru.
- **Ringkasan Total Nominal Live per Mata Uang**:
  - Menampilkan total nominal langsung pada bilah filter (`Total: Rp 2.255.000 · RM 150`) sesuai filter dan pencarian aktif, dengan rincian **Yuran Siswa** vs **Tagihan & Belanja** saat kursor diarahkan.
- **Integrasi Menu Klik Kanan Windows Explorer & Argumen CLI**:
  - Pasang pintasan **`Rapikan Struk dgn ResitRapih`** di menu klik kanan folder maupun file PDF/JPG/PNG pada Windows Explorer langsung dari tab **Pengaturan -> Folder & Ekspor** (disimpan di `HKCU\Software\Classes`, tanpa hak Administrator).
  - Mendukung peluncuran langsung melalui argumen CLI (`ResitRapih.exe "D:\FolderStruk"` atau file tertentu).
- **Pemetaan Nama Wali / Pemilik Rekening ke Siswa**:
  - Transfer bank dari orang tua sering kali hanya mencantumkan nama pemilik rekening tanpa nama siswa. Daftarkan kata kunci nama wali di tab **WAHA & Anti-Ban** agar ResitRapih otomatis menandainya sebagai `Yuran Siswa`, mengisi **Nama Siswa**, dan mencocokkan **Guru kelasnya**.
- **Folder Utama & Pengelompokan Subfolder Otomatis (Aktif Secara Default)**:
  - Secara default (`Kelompokkan Folder: Aktif`), setiap file hasil rename otomatis disusun ke dalam subfolder rapi berdasarkan pola `{category}/{year}-{month}` di Folder Sumber atau **Folder Utama Tujuan** terpisah.
  - Mendukung pemindahan lintas drive serta **Undo Persisten (`Ctrl+Z`)** yang mengembalikan file ke lokasi asal sekaligus membersihkan subfolder kosong yang dibuat otomatis.
- **OCR Offline Bawaan Windows + Opsional AI Vision**:
  - **Offline Saja (Default)**: Menggunakan **Windows 10/11 Native WinRT OCR (`Windows.Media.Ocr`)** tanpa Tesseract, Python, atau DLL tambahan.
  - **Mode Hibrida & AI Vision**: Mendukung **Google Gemini** (`gemini-2.5-flash`) dan endpoint **OpenAI-Compatible** (`gpt-4o-mini`, dll.).
- **Kirim Resit Yuran ke Guru via WAHA + Mesin Proteksi Anti-Ban 7 Lapis**:
  - **Lapis 1 (Cek Nomor Terdaftar)**: Memeriksa `GET /api/contacts/check-exists` sebelum pengiriman pertama ke nomor `@c.us` (hasil valid disimpan di cache) dan memblokir nomor yang tidak terdaftar di WhatsApp.
  - **Lapis 2 (Simulasi Baca & Ketik Alami)**: Mengirim `sendSeen` -> jeda baca alami (`0.8-1.5 dtk`) -> `startTyping` proporsional terhadap panjang pesan (`1.6-4.2 dtk`) -> `stopTyping` sebelum mengirim dokumen/gambar.
  - **Lapis 3 (Jeda Acak Anti-Burst)**: Jeda acak otomatis antar resit (`4-8 dtk` untuk chat sama, `12-24 dtk` saat berpindah Guru) dengan hitung mundur transparan di antarmuka.
  - **Lapis 4 (Batas Aman Sliding-Window)**: Membatasi laju kirim per menit, per jam, dan per hari (`Standar Aman`: `6/mnt · 35/jam · 150/hari`, `Ekstra Ketat`: `3/mnt · 18/jam · 70/hari`, atau `Kustom`). Jika batas tercapai, sisa resit otomatis ditunda ke **Riwayat WAHA** tanpa risiko ban.
  - **Lapis 5 (Variasi Salam & Anti-Spam)**: Memvariasikan salam pembuka (`Assalamualaikum` / `Assalamualaikum wr. wb.` / `Bismillah, Assalamualaikum`) dan penutup (`Terima kasih.` / `Jazakumullahu khairan.` / `Terima kasih atas maklumannya.`) secara alami, serta menyaring tautan `http://` berisiko spam.
  - **Lapis 6 (Cegah Kirim Ganda 10 Menit)**: Menjaga hash SHA-256 pengiriman selama 10 menit agar resit identik tidak terkirim dua kali ke Guru yang sama (dapat dilewati secara sadar lewat centang *Izinkan kirim ulang*).
  - **Lapis 7 (Circuit Breaker 3x Gagal + Riwayat & Kirim Ulang Persisten)**: Jika terjadi 3 kegagalan server/jaringan beruntun, pengiriman otomatis dihentikan sementara (`120 dtk`) dan sisa antrean disimpan ke `waha_ledger.json` agar dapat dikirim ulang 1 klik di tab **Riwayat WAHA**.

## Cara Menjalankan di Windows

1. Salin file tunggal `ResitRapih.exe` ke folder mana saja di Windows 10 atau Windows 11 (64-bit). Tidak perlu instalasi dan tidak membutuhkan DLL tambahan.
2. Klik dua kali `ResitRapih.exe` (atau pasang menu klik kanan Windows Explorer dari tab **Pengaturan -> Folder & Ekspor**).
3. Pilih folder (`Ctrl+O`), klik **Tambah File**, **Tempel (`Ctrl+V`)** screenshot/file dari clipboard, atau **Seret & Lepas** langsung ke jendela aplikasi.
4. Periksa preview nama baru, ringkasan total nominal, serta lencana `Duplikat` bila ada. Klik baris mana saja untuk membuka **Inspektor Dokumen**.
5. Klik **Rename Terpilih (`Ctrl+R`)** untuk mengeksekusi (rekap `.xlsx` & `.csv` otomatis diperbarui), **Ekspor Excel / CSV** untuk ekspor manual, atau **Undo Terakhir (`Ctrl+Z`)** untuk membatalkan batch terakhir.

## Token Template Nama File & Pola Subfolder

Default template nama file: `{date}_{vendor}_{amount}`
Default pola subfolder: `{category}/{year}-{month}`

| Token | Contoh Hasil | Keterangan |
| --- | --- | --- |
| `{date}` | `2026-11-27` | Tanggal format ISO (`YYYY-MM-DD`) |
| `{year}` | `2026` | Tahun 4 digit |
| `{month}` | `11` | Bulan 2 digit |
| `{day}` | `27` | Hari 2 digit |
| `{vendor}` | `Indomaret` | Nama toko / sekolah / penyedia layanan |
| `{student}` | `AhmadFauzi` | Nama siswa/murid (termasuk hasil Pemetaan Wali) |
| `{amount}` | `Rp125000` | Mata uang + nominal total akhir |
| `{invoice}` | `INV-20261101` | Nomor invoice / struk / resit |
| `{category}` | `Yuran_Siswa` | Kategori otomatis (`Yuran Siswa`, `Listrik`, `Internet`, `Belanja`, dll.) |
| `{orig}` | `IMG_2041` | Nama file asli tanpa ekstensi |

## Membangun Ulang dari Source

```bash
# Menjalankan unit & integration test (Linux / Windows)
cargo test

# Memeriksa kualitas kode (Linux & Windows target)
cargo clippy --all-targets -- -D warnings
cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings
cargo fmt --check

# Cross-compile Windows 64-bit .exe dari Linux (butuh gcc-mingw-w64-x86-64)
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

File hasil build berada di `target/x86_64-pc-windows-gnu/release/resit-rapih.exe`.
