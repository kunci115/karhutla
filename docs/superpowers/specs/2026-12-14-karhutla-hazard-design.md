# karhutla fase B (v0.2): hazard empiris mingguan

Tanggal: 14 Desember 2026. Pengguna meminta ketiga tahap dikerjakan berurutan
tanpa menunggu persetujuan per tahap; dokumen ini mencatat keputusan yang
dipakai.

## Pertanyaan yang dijawab

Untuk tiap sel 0,1° (sekitar 11 km) di Indonesia: berapa peluang ada minimal
satu deteksi hotspot vegetasi pada minggu depan? Peluang ini tentang
**deteksi satelit**, bukan luas terbakar.

## Tahapan

| Tahap | Tambahan fitur | Data | Akun |
| --- | --- | --- | --- |
| 1 | riwayat hotspot, gambut | FIRMS S-NPP 2012–2025, Peat-ML | tidak |
| 2 | anomali curah hujan | curah hujan terbuka (CHIRPS v2.0 lewat IRI Data Library; server CHC v3.0 terlalu lambat) | tidak |
| 3 | suhu, kelembapan, angin | ERA5 di bucket publik ARCO-ERA5 | tidak |

Tiap tahap dibandingkan dengan tahap sebelumnya dan dengan klimatologi.

## Keputusan

- **Sensor:** S-NPP saja. NOAA-20 baru ada sejak 2018; mencampurnya membuat
  angka deteksi antar tahun tidak sebanding.
- **Penyaringan:** sama dengan fase A (buang sumber statis dan keyakinan rendah).
- **Minggu:** hari ke-1..7 sebuah tahun adalah minggu 0, dan seterusnya; sisa
  hari digabung ke minggu 51.
- **Domain:** sel dengan minimal satu deteksi pada 2012–2018. Deteksi uji di
  luar domain dilaporkan jumlahnya.
- **Waktu:** prediksi minggu t hanya memakai data sampai akhir minggu t−1.
  Klimatologi tahun Y hanya memakai tahun sebelum Y.
- **Pembagian:** latih 2015–2018 untuk memilih pengaturan, validasi 2019–2021,
  lalu latih ulang 2015–2021 dan uji 2022–2025.
- **Pembanding:** klimatologi per sel per minggu dengan jendela minggu dan
  penyusutan. Parameternya juga dipilih pada validasi, supaya pembandingnya
  tidak lemah.
- **Model:** regresi logistik (Newton/IRLS, ridge kecil) dalam Rust murni, tanpa
  dependensi aljabar linear.
- **Ukuran:** Brier score, Brier skill score terhadap klimatologi, log loss,
  tabel reliabilitas, per tahun uji. Selang 95% dari bootstrap blok 4 minggu
  dengan seed eksplisit.
- **Determinisme:** keluaran identik byte pada jumlah thread berapa pun.

## Pendekatan yang dipertimbangkan

| Pendekatan | Untung | Rugi |
| --- | --- | --- |
| Regresi logistik (dipilih) | kecil, deterministik, mudah diperiksa | hubungan antar fitur sederhana |
| Gradient boosting | biasanya lebih akurat | perlu pustaka besar atau implementasi sendiri |
| Klimatologi yang diperhalus saja | paling sederhana | tidak bisa bereaksi pada tahun kering |

## Bentuk kode

- Crate baru `karhutla-hazard`: panel sel × minggu, klimatologi, fitur,
  regresi logistik, metrik. Tanpa I/O berkas.
- CLI: `karhutla hazard backtest` (report.json, report.md) dan
  `karhutla hazard predict --date YYYY-MM-DD` (hazard.csv).

## Kriteria selesai

Brier skill score tiap tahap dilaporkan pada 2022–2025, termasuk bila hasilnya
tidak mengalahkan klimatologi. Tahun uji dipakai ulang oleh tiap tahap, jadi
selisih kecil antar tahap tidak dibaca sebagai perbaikan yang pasti.

## Batasan

- Berkas FIRMS standar terbit terlambat beberapa bulan; pemakaian operasional
  perlu data NRT, yang belum diuji.
- Awan dan asap membuat deteksi terlewat, jadi "tidak ada hotspot" bukan
  bukti tidak ada api.

## Perubahan setelah peninjauan (2026-12-14)

- Deret >= 4 hari tanpa deteksi sama sekali dianggap data hilang (S-NPP mati
  26 Juli - 11 Agustus 2022). Minggu yang sebagian besar hilang tidak dipakai
  untuk fit, skor, maupun klimatologi.
- Backtest menolak data dengan celah > 20 hari; predict menolak data yang tidak
  mencakup minggu sebelumnya, atau filter/sel/riwayat/berkas bulanan yang beda.
- Sel tanpa data hujan/cuaca memakai rata-rata sel lain.
