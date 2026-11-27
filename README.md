# ResitRapih

Aplikasi desktop Windows 64-bit (`ResitRapih.exe`) yang ringan dan mandiri untuk mendeteksi teks dari file tagihan, invoice, dan struk (**PDF**, **JPG**, **JPEG**, **PNG**), lalu merapikan nama filenya secara otomatis berdasarkan template yang dapat disesuaikan.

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
- **Aman untuk Rename Massal**:
  - Preview live sebelum eksekusi + inspektor samping dengan pratinjau gambar dan editor manual.
  - Sanitasi karakter ilegal Windows (`<>:"/\|?*`) dan nama terlarang (`CON`, `NUL`, `COM1`).
  - Penanganan tabrakan nama otomatis (`_2`, `_3`) dan melewati file yang namanya sudah sesuai.
  - **Undo Persisten (`Ctrl+Z`)** yang tersimpan di `%APPDATA%\ResitRapih\undo_history.json`.
- **Auto-Watch Folder**:
  - Memantau folder secara real-time saat file baru masuk (menunggu proses unduh/scan selesai), dengan opsi langsung rename otomatis untuk file yang datanya sudah lengkap.
- **Tema Terang & Gelap**:
  - Tema **Kertas Struk (Terang)** dan **Meja Malam (Gelap)** yang kontras dan nyaman dibaca.

## Cara Menjalankan di Windows

1. Salin file tunggal `ResitRapih.exe` ke folder mana saja di Windows 10 atau Windows 11 (64-bit). Tidak perlu instalasi dan tidak membutuhkan DLL tambahan.
2. Klik dua kali `ResitRapih.exe`.
3. Pilih folder (`Ctrl+O`), klik **Tambah File**, atau langsung **Seret & Lepas (Drag & Drop)** file/folder ke jendela aplikasi.
4. Periksa preview nama baru pada tabel. Klik baris mana saja untuk membuka **Inspektor Dokumen** jika ingin mengedit tanggal, vendor, atau nominal secara manual.
5. Klik **Rename Terpilih (`Ctrl+R`)** untuk mengeksekusi, atau **Undo Terakhir (`Ctrl+Z`)** untuk mengembalikan batch terakhir.

## Token Template Nama File

Default template: `{date}_{vendor}_{amount}`

| Token | Contoh Hasil | Keterangan |
| --- | --- | --- |
| `{date}` | `2026-11-27` | Tanggal format ISO (`YYYY-MM-DD`) |
| `{year}` | `2026` | Tahun 4 digit |
| `{month}` | `11` | Bulan 2 digit |
| `{day}` | `27` | Hari 2 digit |
| `{vendor}` | `Indomaret` | Nama toko / penyedia layanan |
| `{amount}` | `Rp125000` | Mata uang + nominal total akhir |
| `{invoice}` | `INV-20261101` | Nomor invoice / struk / resit |
| `{category}` | `Belanja` | Kategori otomatis (`Listrik`, `Internet`, `Belanja`, dll.) |
| `{orig}` | `IMG_2041` | Nama file asli tanpa ekstensi |

## Pengaturan AI Vision (Opsional)

Buka tombol **Pengaturan OCR/AI** di pojok kanan atas:
- Pilih mode **Hibrida** (pakai OCR offline dulu, panggil AI hanya jika vendor/total belum ketemu) atau **Selalu AI Vision**.
- Pilih **Google Gemini** (default endpoint `https://generativelanguage.googleapis.com`, model `gemini-2.5-flash`) atau **OpenAI Compatible** (default `https://api.openai.com/v1/chat/completions`, model `gpt-4o-mini`).
- Tempel API Key dan klik **Simpan & Tutup**. Konfigurasi disimpan lokal di `%APPDATA%\ResitRapih\config.json`.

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
