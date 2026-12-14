# karhutla-spread (v0.3): penyebaran hotspot harian dari data

Status: rancangan, menunggu persetujuan.

## Tujuan

Menjawab: "dari hotspot hari ini, petak baru mana di sekitarnya yang akan
punya hotspot besok?" Dipelajari dari data Indonesia, termasuk gambut.

Bukan tujuan: fisika garis depan api, api baru yang muncul jauh dari api lama,
perkiraan per jam, dan sistem peringatan resmi.

## Pendekatan yang dipertimbangkan

| Pendekatan | Untung | Rugi |
|---|---|---|
| A. Statistik dari hotspot (**dipilih**) | bisa diuji di Indonesia, berlaku di gambut | bukan model fisika |
| B. Rothermel + waktu tempuh tercepat | rencana awal, bisa jalan tanpa data latih | tidak untuk gambut, tidak bisa diuji di sini, Rothermel sudah ada di Rust |
| C. Lewati ke mesin kerugian | langsung ke risiko | belum ada data kerugian yang diperiksa |

## Batas yang sudah diukur

Pada musim Juli-November 2019, 2023, dan 2025, hotspot baru yang berada dalam
3 km dari hotspot hari sebelumnya hanya **22-34%** dari semua hotspot baru
(5 km: 31-45%). Model ini hanya bicara soal bagian itu. Peluang dasarnya
0,6-0,95% per petak calon.

## Definisi

- Petak 0,01 derajat (sekitar 1,1 km).
- Hari lokal = UTC+7.
- Calon pada hari d: petak yang berjarak paling jauh 3 km dari petak berapi
  hari d, dan tidak punya hotspot pada d-4 sampai d.
- Hasil: petak calon punya hotspot pada hari d+1.
- Hari yang dipakai: 1 Juli sampai 30 November. Hari saat satelit mati
  dilewati (termasuk bila jatuh di d-4 sampai d+1).
- Data: VIIRS S-NPP, confidence rendah dibuang, hanya vegetasi.

## Masukan (semuanya diketahui pada akhir hari d)

1. Jarak ke petak berapi terdekat.
2. Banyaknya petak berapi dalam 3 km, dan total FRP-nya.
3. Keramaian api dalam sekitar 25 km selama 5 hari terakhir.
4. Riwayat: berapa sering petak dan tetangganya berapi pada tahun-tahun
   sebelumnya saja.
5. Gambut pada petak calon.
6. Angin ERA5 10 m jam 05 UTC (12 siang WIB) hari d: kecepatan, dan searah
   atau tidaknya dengan arah dari api ke petak calon.

## Model dan pembanding

- Regresi logistik (memakai kode v0.2).
- Pembanding: regresi yang hanya memakai jarak, setara "api melebar sama rata".
- Laporan bertingkat: jarak; lalu +api sekitar; +riwayat; +gambut; +angin,
  supaya terlihat apa yang benar-benar menambah.
- Latih: 2015-2018. Pilih pengaturan: 2019-2021. Uji: 2022-2025.
- Untuk latih, semua petak yang menyala dipakai, ditambah sampel ber-seed 10%
  petak yang tidak, dengan koreksi intercept. Penilaian memakai semua petak.

## Ukuran

- Skill Brier terhadap pembanding, dan log loss.
- Dari hotspot baru dalam jangkauan, berapa persen tertangkap oleh 5% petak
  calon dengan peluang tertinggi.
- Rentang 95% dari bootstrap blok 4 minggu, dan keandalan per kelompok peluang.

## Bentuk

- Crate `karhutla-spread` tanpa I/O.
- CLI: `spread backtest` (report.json, report.md) dan
  `spread predict --date` (CSV: lat, lon, peluang per petak calon).
- `scripts/fetch_wind.sh`: angin harian Juli-November 2015-2025 dari
  ARCO-ERA5, unduhan sekitar 8 GB, tersimpan kecil.
- Hasil identik pada jumlah thread dan urutan baris berapa pun.
- Seperti v0.2: data terpotong atau beda dari backtest ditolak.

## Selesai bila

Tes lulus, hasil pada data asli tertulis di `docs/validation-v0.3.md` apa
adanya, termasuk bila tidak menang atas pembanding.

## Keputusan saya (bisa diubah)

Ukuran petak 1 km, jangkauan 3 km, hanya Juli-November, angin hari d (bukan
ramalan besok), tanpa peta tutupan lahan (peta 2020 akan membocorkan bekas
kebakaran ke tahun-tahun sebelumnya).
