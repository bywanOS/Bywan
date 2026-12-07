# Bywan Agent v4.4.0 — versi ringan Tauri

Pengganti versi Electron 112 MB. App ini memakai WebView2 bawaan
Windows, jadi installer targetnya belasan MB (di bawah 20 MB), bukan
membawa Chromium sendiri.

## Fitur (parity dengan Electron v3.9)

- Satu jendela tanpa header, halaman agent memenuhi jendela.
- Tombol melayang ikon pilihan Mr Wan, kiri atas, bisa diseret dan
  posisinya diingat. Popup daftar agent/Pengaturan melayang di atas
  halaman: halaman tidak bergeser, tidak menyempit, tidak hitam.
- Agent instalasi baru: satu Muse + Crosswalk saja. Layanan lain
  (Claude, ChatGPT, Gemini, WhatsApp, Crosswalk, Perplexity, Grok,
  Custom URL) ditambah sendiri lewat tombol +.
- Pengguna lama tidak berubah: state file yang sudah ada mempertahankan
  roster lamanya persis (Grup, Wanna, ALLFAA, Claude, ChatGPT,
  Crosswalk, Gemini, WhatsApp + custom), termasuk sesi dan nama;
  Grup+Wanna tetap berbagi sesi, agent lain folder data WebView2 sendiri.
- Semua agent bisa diganti namanya (termasuk bawaan; URL bawaan
  terkunci), tersimpan tanpa menyentuh sesi. Tambah/edit/hapus agent
  custom (maksimal 30), tiap custom sesi login terpisah; edit tidak
  mengganti sesi, hapus bisa sekalian menghapus data sesinya.
- Ikon agent adalah tanda merek layanannya dengan warna merek asli
  (Muse biru, Claude terracotta, ChatGPT hitam/putih, Gemini gradasi,
  WhatsApp hijau, Crosswalk zebra biru), vektor lokal tanpa hotlink,
  tidak ditint aksen tema; tile ikon netral supaya warnanya terbaca.
- Avatar custom per agent dari form edit (termasuk Muse bawaan):
  unggah gambar, dikecilkan jadi persegi maks 256px, tersimpan per id
  agent di state (rename/restart aman, sesi tidak disentuh), tampil di
  daftar agent, pop-out notifikasi/unduhan, dan tombol melayang saat
  agent itu aktif. Hapus avatar kembali ke ikon merek.
- Daftar agent dan Pengaturan sejangkar kiri-atas relatif tombol
  melayang: pindah keduanya tidak melompat posisi.
- Popup daftar agent/Pengaturan, pop-out, dan tombol melayang
  transparan dengan sudut terpotong mengikuti gaya tema (Bywan radius
  0 tetap tajam; Rounded/Liquid Glass/Android Modern membulat bersih).
  Tombol melayang hanya tanda ikonnya, tanpa kotak. Navigasi kaki
  popup ikon saja.
- Notifikasi: pop-out di dekat tombol, titik merah sampai agent
  dibuka, notifikasi Windows saat app di latar (klik toast membuka
  agent terakhir selagi toast tampil).
- 10 tema shell, sama dengan APK/Electron. Halaman agent tidak diubah.
- Download dari tab agent masuk folder Downloads, pop-out progres
  (byte terunduh), klik selesai membuka file, klik progres/gagal
  membuka folder.
- Shortcut: Ctrl+1..9 pindah tab, Ctrl+, Pengaturan, Ctrl +/-/0 zoom.
- Update dari Pengaturan lewat manifest yang sama
  (`https://bywan.my.id/bywan-agent/update.json`): unduh installer,
  verifikasi sha256, jalankan silent `/S`, app terbuka lagi sendiri.

## Tidak install manual

Installer v4 menerima kontrak updater Electron sekarang persis:
manifest `installer_url` menunjuk exe NSIS ini, updater lama
menjalankannya dengan `/S`, dan hook `src-tauri/nsis-hooks.nsh`
memastikan:

- folder install sama: `%LOCALAPPDATA%\Programs\Bywan Agent`
  (default Tauri currentUser adalah `%LOCALAPPDATA%\Bywan Agent`,
  jadi `$INSTDIR` dipaksa di hook sebelum file disalin);
- exe sama: `Bywan Agent.exe`, app lama ditutup dulu;
- sisa payload Electron (dll/pak/resources/locales) dibersihkan,
  data app di `%APPDATA%` tidak disentuh;
- shortcut Desktop + Start Menu `Bywan Agent` dan entri uninstall
  Programs tetap, uninstaller lama diganti `uninstall.exe`;
- mode diam `/S` menjalankan app lagi sesudah install.

Workflow `.github/workflows/bywan-agent-tauri-windows.yml` menguji
semua itu di runner Windows: tanam sisa Electron, install `/S`, cek
path/shortcut/registry/app jalan lagi/ukuran < 20 MB, lalu uninstall
`/S` dan pastikan data app tetap ada.

## Login

Login pakai email atau kode di tiap tab, sekali per tab. Tombol
Google ditolak browser tertanam (WebView2), sama seperti Electron.
Karena mesinnya beda, sesi Electron tidak pindah: login sekali lagi
di tiap tab sesudah update ke v4, sesudah itu sesi tersimpan di
`%APPDATA%\id.bywan.agent\profiles\<agent>`.

App ini tidak mengetik otomatis, tidak scraping isi percakapan,
tidak impor cookie, tidak auto-approve, dan halaman agent remote
tidak diberi akses API Tauri.

## Build

Di Windows (atau GitHub Actions `windows-latest`):

```powershell
npm install
npx tauri build --bundles nsis --target x86_64-pc-windows-msvc
cargo test --manifest-path src-tauri/Cargo.toml logic
```

Installer keluar di
`src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/`,
namanya di-rename workflow menjadi `BywanAgent-Setup-4.4.0.exe`
supaya cocok pola manifest. Unsigned: SmartScreen bisa muncul,
More info > Run anyway.

Cross-compile dari Linux mungkin lewat `cargo-xwin` + NSIS + llvm-rc
(`npx tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc`),
tapi jalur resmi yang diuji adalah runner Windows di workflow.
