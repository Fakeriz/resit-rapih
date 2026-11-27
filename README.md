# ResitRapih

Aplikasi desktop Windows 64-bit (`ResitRapih.exe`) yang ringan dan mandiri untuk mendeteksi teks dari file tagihan, invoice, struk belanja, hingga **resit yuran siswa** (**PDF**, **JPG**, **JPEG**, **PNG**), merapikan nama filenya secara otomatis, lalu menawarkan pengiriman langsung ke **Guru via WAHA (WhatsApp HTTP API)**.

> **Unduh Langsung (Windows 10/11 64-bit)**: Ambil file tunggal [`ResitRapih.exe`](https://github.com/Fakeriz/resit-rapih/releases/latest) pada halaman **Releases** (tanpa instalasi dan tanpa DLL tambahan).

![Tampilan Utama ResitRapih - Tema Kertas Struk](docs/resit-rapih-light.png)

## Tangkapan Layar Antarmuka

| Kirim Resit Yuran ke Guru via WAHA | Pengaturan WAHA & Daftar Guru |
| --- | --- |
| ![Kirim Resit via WAHA](docs/resit-rapih-waha-send.png) | ![Pengaturan WAHA dan Guru](docs/resit-rapih-waha-settings.png) |

| Tema Gelap (Meja Malam) | Pengaturan Folder & Arsip |
| --- | --- |
| ![Tema Gelap Meja Malam](docs/resit-rapih-dark.png) | ![Pengaturan Folder dan Arsip](docs/resit-rapih-folders.png) |

| Pengaturan OCR & AI Vision | Halaman Awal Dropzone |
| --- | --- |
| ![Pengaturan OCR dan AI Vision](docs/resit-rapih-settings.png) | ![Halaman Dropzone](docs/resit-rapih-empty.png) |

## Fitur Utama

- **Deteksi Otomatis Multi-Format**:
  - **PDF Digital**: Mengekstrak teks langsung dari PDF.
  - **PDF Hasil Scan**: Jika PDF hanya berisi gambar, ResitRapih mengekstrak gambar tertanam (`DCTDecode` JPEG maupun `FlateDecode` RGB/Grayscale) lalu membacanya dengan OCR.
  - **Gambar (JPG, JPEG, PNG)**: Pra-pemrosesan otomatis (upscaling 2x untuk struk kecil) agar teks struk thermal terbaca tajam.
- **OCR Offline Bawaan Windows + Opsional AI Vision**:
  - **Offline Saja (Default)**: Menggunakan **Windows 10/11 Native WinRT OCR (`Windows.Media.Ocr`)** tanpa perlu memasang Tesseract, Python, atau DLL tambahan. Disertai rekonstruksi baris fisik agar label kiri (`TOTAL`) dan nominal kanan (`Rp 125.000`) tetap terbaca dalam satu baris.
  - **Mode Hibrida & AI Vision**: Mendukung **Google Gemini** (`gemini-2.5-flash`) dan endpoint **OpenAI-Compatible** (`gpt-4o-mini`, dll.) untuk struk yang sangat buram atau tulisan tangan.
- **Parser Struk & Tagihan Multibahasa**:
  - Mendukung format Indonesia, Malaysia, Turki, dan Inggris (`Rp`, `RM`, `TL`, `USD`, `EUR`, `GBP`, `SGD`).
  - Membedakan total akhir (`TOTAL BAYAR`, `GRAND TOTAL`, `GENEL TOPLAM`, `AMOUNT DUE`) dari angka jebakan (`TUNAI`, `KEMBALI`, `SUBTOTAL`, `DISKON`, `PPN`, `KDV`).
  - Dilengkapi kamus alias vendor bawaan (Alfamart, Indomaret, PLN, IndiHome, Telkomsel, Tokopedia, Shopee, Gojek, Grab, Pertamina, BCA, Mandiri, TNB, Petronas, BIM, Migros, Stripe, dll.) serta **Alias Vendor Kustom**.
- **Folder Utama & Pengelompokan Subfolder Otomatis (Aktif Secara Default)**:
  - Secara default (`Kelompokkan Folder: Aktif`), setiap file hasil rename otomatis disusun ke dalam subfolder rapi berdasarkan pola `{category}/{year}-{month}` (contoh: `Yuran Siswa/2026-11/2026-11-27_MadrasahAlHikmah_RM150.pdf`, `Listrik/2026-11/2026-11-25_PLN_Rp485000.pdf`).
  - Mendukung pemilihan **Folder Utama Tujuan** terpisah (misalnya `D:\Arsip_Resit`) agar file dari `Downloads`, `Desktop`, atau `WhatsApp` langsung dirapikan ke satu arsip terpusat, atau membiarkannya pada mode **Folder Sumber** agar subfolder dibuat langsung di folder aktif.
  - Pola subfolder dapat disesuaikan dengan preset instan (`Kategori / Tahun-Bulan`, `Tahun-Bulan / Kategori`, `Kategori Saja`, `Tahun / Bulan`, `Kategori / Nama Siswa`, `Vendor / Tahun`) serta chip token cepat (`+{category}`, `+{year}-{month}`, `+{year}`, `+{month}`, `+{vendor}`, `+{student}`).
  - Dapat dimatikan kapan saja dengan 1 klik (`Kelompokkan Folder: Nonaktif`) untuk me-rename file di tempat tanpa membuat subfolder.
  - Pemindahan lintas drive (misalnya `C:` ke `D:`) didukung otomatis, dan **Undo Terakhir (`Ctrl+Z`)** mengembalikan file ke lokasi asal sekaligus membersihkan subfolder kosong yang dibuat otomatis.
- **Aman untuk Rename Massal**:
  - Preview live lokasi tujuan dan nama baru sebelum eksekusi + inspektor samping dengan pratinjau gambar dan editor manual.
  - Sanitasi karakter ilegal Windows (`<>:"/\|?*`) dan nama terlarang (`CON`, `NUL`, `COM1`), baik untuk nama file maupun nama subfolder.
  - Penanganan tabrakan nama otomatis per folder tujuan (`_2`, `_3`) dan melewati file yang nama serta lokasinya sudah sesuai.
  - **Undo Persisten (`Ctrl+Z`)** yang tersimpan di `%APPDATA%\ResitRapih\undo_history.json`.
- **Auto-Watch Folder**:
  - Memantau folder secara real-time saat file baru masuk (menunggu proses unduh/scan selesai), dengan opsi langsung rename otomatis untuk file yang datanya sudah lengkap.
- **Deteksi Resit Yuran Siswa & Kirim ke Guru via WAHA (WhatsApp HTTP API)**:
  - Mengenali otomatis resit yuran sekolah/madrasah/SPP/talebe (Indonesia, Malaysia, Turki, Inggris) beserta **Nama Siswa** dan kategori `Yuran Siswa`.
  - Setelah proses rename selesai, otomatis menampilkan dialog **Kirim Resit Yuran ke Guru via WAHA** dengan pencocokan Guru berdasarkan kata kunci siswa/kelas, pratinjau pesan WhatsApp yang dapat diedit, serta opsi kirim manual kapan saja dari **Inspektor Dokumen**.
  - Mendukung pengiriman PDF sebagai dokumen (`/api/sendFile`), gambar JPG/PNG (`/api/sendImage` atau dokumen), simulasi mengetik alami (`startTyping`/`stopTyping`), dan tes koneksi sesi WAHA langsung dari aplikasi.
- **Tema Terang & Gelap**:
  - Tema **Kertas Struk (Terang)** dan **Meja Malam (Gelap)** yang kontras dan nyaman dibaca.

## Cara Menjalankan di Windows

1. Salin file tunggal `ResitRapih.exe` ke folder mana saja di Windows 10 atau Windows 11 (64-bit). Tidak perlu instalasi dan tidak membutuhkan DLL tambahan.
2. Klik dua kali `ResitRapih.exe`.
3. Pilih folder (`Ctrl+O`), klik **Tambah File**, atau langsung **Seret & Lepas (Drag & Drop)** file/folder ke jendela aplikasi.
4. Periksa preview nama baru pada tabel. Klik baris mana saja untuk membuka **Inspektor Dokumen** jika ingin mengedit tanggal, vendor, atau nominal secara manual.
5. Klik **Rename Terpilih (`Ctrl+R`)** untuk mengeksekusi, atau **Undo Terakhir (`Ctrl+Z`)** untuk mengembalikan batch terakhir.

## Token Template Nama File & Pola Subfolder

Default template nama file: `{date}_{vendor}_{amount}`
Default pola subfolder: `{category}/{year}-{month}` (aktif secara default, dapat dimatikan atau diubah dari baris **Kelompokkan Folder** maupun tab **Pengaturan -> Folder & Arsip**)

| Token | Contoh Hasil | Keterangan |
| --- | --- | --- |
| `{date}` | `2026-11-27` | Tanggal format ISO (`YYYY-MM-DD`) |
| `{year}` | `2026` | Tahun 4 digit |
| `{month}` | `11` | Bulan 2 digit |
| `{day}` | `27` | Hari 2 digit |
| `{vendor}` | `Indomaret` | Nama toko / sekolah / penyedia layanan |
| `{student}` | `AhmadFauzi` | Nama siswa/murid (khusus resit yuran siswa) |
| `{amount}` | `Rp125000` | Mata uang + nominal total akhir |
| `{invoice}` | `INV-20261101` | Nomor invoice / struk / resit |
| `{category}` | `Yuran_Siswa` | Kategori otomatis (`Yuran Siswa`, `Listrik`, `Internet`, `Belanja`, dll.) |
| `{orig}` | `IMG_2041` | Nama file asli tanpa ekstensi |

## Pengaturan AI Vision (Opsional)

Buka tombol **Pengaturan** di pojok kanan atas (Tab **OCR & AI Vision**):
- Pilih mode **Hibrida** (pakai OCR offline dulu, panggil AI hanya jika vendor/total belum ketemu) atau **Selalu AI Vision**.
- Pilih **Google Gemini** (default endpoint `https://generativelanguage.googleapis.com`, model `gemini-2.5-flash`) atau **OpenAI Compatible** (default `https://api.openai.com/v1/chat/completions`, model `gpt-4o-mini`).
- Tempel API Key dan klik **Simpan & Tutup**. Konfigurasi disimpan lokal di `%APPDATA%\ResitRapih\config.json`.

## Pengaturan WAHA & Daftar Guru (Kirim Resit Yuran Siswa)

Buka tombol **WAHA & Guru** di pojok kanan atas (atau Tab **WAHA & Daftar Guru** di jendela Pengaturan):
1. Masukkan **URL Server WAHA** (contoh: `http://localhost:3000` atau `https://waha.domain.com`), **Nama Sesi** (default `default`), dan **API Key WAHA** (`X-Api-Key`, opsional jika server WAHA memakai autentikasi).
2. Klik **Tes Koneksi WAHA** untuk memastikan sesi WhatsApp berstatus `WORKING`.
3. Tambahkan kontak pada bagian **Daftar Guru** (Nama Guru, Nomor WA lokal seperti `0812...` / `012...` / `05...` atau internasional `+62...` / `+60...` / ID grup `@g.us`, serta **Kata Kunci Siswa/Kelas** opsional seperti `Ahmad Fauzi, Kelas 4A`).
4. Sesuaikan **Template Pesan WAHA** jika diperlukan (variabel tersedia: `{guru}`, `{student}`, `{date}`, `{amount}`, `{vendor}`, `{invoice}`, `{category}`, `{filename}`).
5. Saat Anda me-rename resit yang terdeteksi sebagai **Yuran Siswa**, dialog **Kirim Resit Yuran ke Guru via WAHA** akan muncul otomatis sehingga Anda dapat langsung memverifikasi Guru penerima, mengedit pesan, dan mengirim file resit yang baru di-rename. Untuk resit lain, tombol **Kirim via WAHA** juga tersedia di **Inspektor Dokumen**.

## Membangun Ulang dari Source

```bash
# Menjalankan unit & integration test (Linux / Windows)
cargo test

# Memeriksa kualitas kode
cargo clippy --all-targets
cargo fmt --check

# Cross-compile Windows 64-bit .exe dari Linux (butuh gcc-mingw-w64-x86-64)
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

File hasil build berada di `target/x86_64-pc-windows-gnu/release/resit-rapih.exe`.
