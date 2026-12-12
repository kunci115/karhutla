# Desain: library Rust untuk analisis kebakaran hutan dan lahan

Tanggal: 2026-12-12. Status: draf, menunggu persetujuan. Nama kerja: `karhutla` (usulan; nama ini belum terpakai di crates.io saat dicek).

Tanda **[usulan]** berarti keputusan saya yang belum Anda bahas. Silakan koreksi.

## 1. Tujuan

Library open-source, pure Rust, untuk peneliti dan modeler. Ia mengisi kemampuan yang sudah ada di Python tetapi belum ada di Rust, dan diuji dengan data terbuka untuk kebakaran hutan dan lahan Indonesia.

Sudah Anda putuskan:

- Hasil identik di CPU. Mesin kerja: Apple M5 (10 core CPU, 10 core GPU, RAM 16 GB).
- Mengisi celah Python ke Rust.
- Diuji dengan data open-source untuk Indonesia.
- Ketiga fase dikerjakan: A, B, C.

### Sukses v0.1

Seorang peneliti dapat menjalankan satu perintah atau beberapa baris Rust: CSV hotspot FIRMS masuk, katalog kejadian api keluar, beserta laporan kecocokan dengan data pembanding. Menjalankan ulang dengan input dan konfigurasi yang sama menghasilkan file yang sama byte demi byte.

### Bukan tujuan v0.1

- Simulasi penyebaran api (fase C).
- Peta hazard atau prediksi (fase B).
- Loss engine (ELT, YLT, OEP/AEP): belum masuk A, B, atau C; dibahas lagi setelah C.
- GPU, binding Python, antarmuka grafis, pemantauan near-real-time.

### Anti-tujuan

- Menyebut luas jejak hotspot sebagai "luas terbakar".
- Parameter yang disetel pada data yang sama dengan data uji.
- Menyalin kode berlisensi GPL ke library permisif.

## 2. Urutan fase

| Fase | Isi | Selesai bila |
| --- | --- | --- |
| A (v0.1) | Pelacakan kejadian api dari hotspot | Katalog dan laporan validasi Indonesia dapat direproduksi |
| B (v0.2) | Hazard empiris: peluang kejadian per sel per minggu | Mengalahkan baseline klimatologi pada tahun uji (Brier score) |
| C (v0.3) | Penyebaran fisik: Rothermel dan minimum travel time | Persamaan cocok dengan tabel acuan; keterbatasan gambut terdokumentasi |

Tiap fase punya dokumen desain dan rencana sendiri. Dokumen ini merinci A. B dan C hanya garis besar.

## 3. Pendekatan untuk fase A

| Pendekatan | Cara kerja | Untung | Rugi |
| --- | --- | --- | --- |
| 1. Komponen terhubung ruang-waktu | Dua deteksi terhubung bila jaraknya ≤ r dan selisih waktunya ≤ τ; kejadian = komponen terhubung | Sederhana, tidak bergantung urutan, mudah dibuat deterministik, dua parameter | Di musim asap, rantai deteksi bisa menyatukan kebakaran yang berbeda |
| 2. ST-DBSCAN | Sama, ditambah syarat kepadatan | Membuang deteksi terpencil | Titik tepi bergantung urutan kecuali diberi aturan; parameter lebih banyak |
| 3. Perimeter tumbuh bertahap (gaya FEDS) | Perimeter tiap kejadian diperbarui per lintasan satelit | Informasi bentuk dan pertumbuhan lebih kaya | Jauh lebih rumit; sulit divalidasi tanpa perimeter harian |

**[usulan]** Pakai pendekatan 1, di balik trait `Linker` supaya 2 bisa ditambahkan bila penyatuan berantai terbukti parah. Laporan validasi wajib mengukur penyatuan berantai itu (ukuran kejadian terbesar, kepekaan terhadap r dan τ).

## 4. Susunan workspace

Satu Cargo workspace. Crate dibuat saat fasenya tiba, tidak ada crate kosong.

| Crate | Isi | Bergantung pada |
| --- | --- | --- |
| `karhutla-core` | Tipe deteksi dan kejadian, waktu UTC, geometri, utilitas determinisme. Tanpa I/O file | tidak ada crate internal |
| `karhutla-io` | Baca CSV FIRMS dan GeoTIFF; tulis CSV dan GeoJSON | core |
| `karhutla-events` | Penyaringan, penautan, pelacakan, metrik kejadian | core |
| `karhutla-validate` | Rasterisasi jejak dan metrik pembanding | core, io, events |
| `karhutla-cli` | Perintah `events` dan `validate` | semua di atas |

Fase B menambah `karhutla-hazard`, fase C menambah `karhutla-spread`.

Lisensi **[usulan]**: MIT OR Apache-2.0. Tiap dependensi dicek lisensinya sebelum dipakai; `cffdrs` (GPL-2.0) tidak dipakai.

## 5. Perilaku fase A

### Masukan

CSV FIRMS VIIRS 375 m (S-NPP, NOAA-20, NOAA-21): `latitude, longitude, scan, track, acq_date, acq_time, satellite, confidence, frp, daynight`, dan `type` bila ada (data arsip). MODIS **[usulan]** menyusul, bukan v0.1.

**[usulan]** Kalibrasi dan uji memakai satelit yang sama, S-NPP dan NOAA-20, data standar (bukan near-real-time). NOAA-21 tidak dipakai karena arsipnya diduga baru mulai 2024. Ketersediaan NOAA-20 untuk 2019 dicek lewat `data_availability` FIRMS; bila tidak lengkap, kedua tahun memakai S-NPP saja.

Unduhan FIRMS dan MAP_KEY diurus pengguna; library membaca file lokal. Data tidak disimpan di repo.

Baris rusak menghasilkan error dengan nomor baris. Kolom wajib yang hilang menghentikan proses.

### Penyaringan **[usulan]**

- Kolom `type` hanya ada pada data arsip berkualitas standar, dan mungkin tidak ada untuk semua satelit. Penyaringan dilakukan per baris: ambil `type = 0` bila ada.
- Untuk baris tanpa `type`, pakai masker sumber statis yang dibentuk dari lokasi S-NPP ber-`type` 1–3 (radius 500 m). Manifest mencatat cara yang dipakai per satelit.
- Periksa file asli dulu sebelum mengunci aturan ini.
- Buang `confidence = l`, bisa diubah lewat konfigurasi.
- Jumlah baris yang dibuang per alasan dicatat di manifest.

### Penautan

- Jarak: jarak lurus 3D antara posisi pada bola, fungsi trigonometri dari `libm`.
- Default awal r = 1 km dan τ = 5 hari. Ini titik mulai untuk kalibrasi, bukan nilai yang sudah terbukti.
- Pencarian tetangga memakai indeks grid; tepi dihitung paralel (`rayon`), penggabungan memakai union-find.

### Keluaran

Per kejadian: ID, waktu pertama dan terakhir, jumlah deteksi, centroid, bounding box, luas jejak deteksi (gabungan jejak piksel dari `scan` × `track` pada grid 375 m sama-luas), FRP total dan maksimum, pergeseran centroid harian (arah gerak semu), dan persen jejak di atas gambut serta per kelas tutupan lahan bila rasternya diberikan.

File: `events.csv`, `detections.csv` (deteksi beserta ID kejadian), `events.geojson`, `manifest.json` (versi, konfigurasi, hash input, jumlah yang dibuang).

### Determinisme

- Deteksi diurutkan dengan urutan total (waktu, lintang, bujur, satelit, kolom sisanya) sebelum diproses.
- ID kejadian diturunkan dari deteksi pertamanya.
- Penjumlahan float berurutan tetap; tidak ada iterasi `HashMap` yang memengaruhi keluaran.
- Diuji: 1 thread dan banyak thread, serta urutan baris input diacak, menghasilkan byte yang sama.
- Target wajib: macOS aarch64. **[usulan]** Linux x86_64 juga diuji di CI dan diharapkan sama.
- Fase A tidak memerlukan bilangan acak. Bila fase B memerlukannya, RNG diturunkan dari seed eksplisit.

### API

Fungsi murni: data dan konfigurasi masuk, hasil keluar. Error memakai enum `thiserror` per crate, tanpa panic untuk data pengguna.

```rust
let detections = io::read_firms(path)?;
let (kept, report) = events::filter(detections, &cfg.filter);
let catalog = events::track(&kept, &SpaceTimeLinker::new(cfg.link));
```

## 6. Validasi

Ada satu jebakan: luas jejak gabungan tidak berubah oleh cara pengelompokan. Jadi perbandingan luas menguji data dan penyaringan, bukan pelacaknya. Karena itu ada tiga lapis.

| Lapis | Menguji | Pembanding | Metrik |
| --- | --- | --- | --- |
| 1. Sintetis | Kebenaran pelacak | Skenario buatan dengan jawaban pasti | Harus tepat |
| 2. Segmentasi | Pengelompokan kejadian | Kejadian yang diturunkan dari tanggal bakar MCD64A1 (dengan `firedpy` sebagai referensi metode) | Rasio pecah dan gabung, kecocokan berpasangan, selisih tanggal mulai |
| 3. Spasial | Jejak deteksi terhadap bekas terbakar | Peta tahunan Sentinel-2 2019–2024 (Zenodo 19104282); titik acuan Gaveau 2019 (Zenodo 4551243) | Omisi, komisi, Dice, bias luas; dipisah gambut dan non-gambut serta per kelas ukuran |

Catatan jujur:

- MCD64A1 sebagian memakai deteksi api aktif MODIS, jadi tidak sepenuhnya independen. Ia juga bukan kebenaran mutlak.
- Peta Sentinel-2 bersifat tahunan, jadi tidak menguji waktu.
- SiPongi berasal dari satelit yang sama, jadi hanya untuk cek silang.

### Rincian pembanding **[usulan]**

- **Kejadian referensi:** `firedpy` dengan parameter bawaannya atas MCD64A1; kepekaannya terhadap parameter ikut dilaporkan. MCD64A1 diambil dalam bentuk GeoTIFF (distribusi University of Maryland atau ekspor Earth Engine), bukan HDF4.
- **Pencocokan:** deteksi cocok dengan piksel terbakar bila berjarak ≤ 1 km dan selisih tanggalnya ≤ 3 hari. Deteksi yang tidak cocok tidak masuk metrik segmentasi, tetapi jumlahnya dilaporkan.
- **Tujuan kalibrasi:** maksimalkan F1 berpasangan (apakah dua deteksi berada dalam kejadian yang sama) pada 2019. Rasio pecah dan gabung dilaporkan terpisah. ST-DBSCAN ditambahkan bila rasio gabung tetap buruk di seluruh rentang r dan τ.
- **Titik Gaveau:** hanya cek silang titik pada 2019, tahun kalibrasi. Bukan estimasi luas atau akurasi berbasis desain sampel.
- **Gambut:** Peat-ML, dikonversi sekali ke GeoTIFF dengan langkah yang terdokumentasi. Resolusinya kasar (sekitar 10 km), jadi pemisahan gambut hanya perkiraan. Peta nasional yang lebih halus dipakai bila lisensinya jelas.
- **Tutupan lahan:** ESA WorldCover 2020.

**[usulan]** Wilayah studi: Kalimantan Tengah dan Sumatra Selatan. Kalibrasi r dan τ pada 2019, uji pada 2023 tanpa menyetel ulang.

v0.1 tidak menjanjikan angka akurasi. Ia menjanjikan angka yang dilaporkan jujur dan dapat diulang. Baseline pembanding: tiap deteksi sebagai kejadian sendiri, dan pengelompokan per hari tanpa memandang tanggal lain.

## 7. Pengujian dan performa

- Unit test dan property test (invarian urutan input, jumlah deteksi kekal, ID stabil).
- Fixture kecil di repo berupa data sintetis.
- Benchmark `criterion` untuk penautan: deteksi per detik dan skala terhadap jumlah thread. Catat baseline dulu, baru optimasi; tidak ada target angka sebelum diukur.
- CI: `fmt`, `clippy`, test di macOS dan Linux.

## 8. Garis besar fase B dan C

**B.** Katalog A ditambah ERA5-Land, indeks cuaca api (memakai crate yang sudah ada bila lisensi dan akurasinya lolos), peta gambut (Peat-ML) dan tutupan lahan. Keluaran: peluang kejadian per sel per minggu. Model pertama sederhana (regresi logistik), dibandingkan dengan klimatologi.

**C.** Rothermel untuk api permukaan dan minimum travel time, dengan ensemble ber-seed. Untuk Indonesia hanya berlaku di lahan non-gambut; api gambut membara tidak dimodelkan. Perimeter sub-harian Indonesia belum ditemukan, jadi validasi utamanya terhadap persamaan acuan (Andrews 2018). Proyek `firespread` dievaluasi ulang saat itu: berkontribusi atau membuat sendiri.

## 9. Risiko

- Awan dan asap membuat deteksi terlewat; api gambut membara bisa tidak terdeteksi.
- Penyatuan berantai pada musim asap berat.
- Akses dan format data pembanding belum diperiksa isinya; rencana harus memeriksanya lebih dulu.
- Toolchain Rust belum terpasang di mesin kerja; folder proyek belum menjadi repository git. Keduanya disiapkan di awal rencana.

## 10. Akses data

FIRMS memerlukan MAP_KEY atau permintaan unduhan arsip, dan MCD64A1 memerlukan akun Earthdata atau Earth Engine. Akun dibuat dan dipegang pengguna; kunci disimpan di variabel lingkungan, tidak di repo. Peta Zenodo bisa diunduh tanpa akun.

## 11. Diserahkan ke pembangun

Struktur modul di dalam crate, pilihan crate untuk CSV, GeoTIFF, GeoJSON, dan CLI, bentuk indeks spasial, serta skema kolom persisnya.

## Sumber

- FIRMS: https://firms.modaps.eosdis.nasa.gov/api/map_key/
- Peta bekas terbakar Indonesia: https://zenodo.org/records/19104282
- Gaveau 2019: https://zenodo.org/records/4551243
- MCD64A1: https://developers.google.com/earth-engine/datasets/catalog/MODIS_061_MCD64A1
- Peat-ML: https://zenodo.org/records/5794336
- firedpy: https://github.com/earthlab/firedpy
- FEDS: https://github.com/Earth-Information-System/fireatlas
