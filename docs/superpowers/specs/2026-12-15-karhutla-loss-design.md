# Rancangan v0.4: mesin kerugian (ELT, YLT, OEP/AEP)

Tanggal: 2026-12-15. Status: menunggu persetujuan. Lanjutan dari
[rancangan perpustakaan](2026-12-12-karhutla-library-design.md), fase setelah
events, hazard, dan spread.

## Tujuan dan alasan

Mengisi celah: di Python sudah ada OasisLMF dan CLIMADA, di Rust belum ada
crate yang mengubah **kejadian bencana + nilai aset + kurva kerusakan** menjadi
**tabel kejadian (ELT), tabel kerugian tahunan (YLT), kurva OEP/AEP dan rata-rata
kerugian tahunan (AAL)**. Crate `prospicio-aggregate` ada, tetapi aktuaria umum:
tidak mengenal kejadian dengan lokasi. Hasil harus sama di semua thread dan di
M5 (aturan proyek).

Pilihan pengguna: **A**, mesin umum yang bisa diuji secara matematis; demonya
memakai kejadian api Indonesia dan nilai aset contoh yang diberi label karangan.

### Bukan tujuan

- Perkiraan kerugian rupiah yang sebenarnya untuk Indonesia (tidak ada data nilai
  aset atau kerusakan yang diperiksa).
- Reasuransi berlapis, kebijakan, deduktibel, dan penggandaan pasca-kejadian.
- Kerugian dari asap, kesehatan, atau karbon.

### Anti-tujuan (dianggap gagal walau lulus tes)

- Angka periode ulang di atas panjang rekor dicetak seolah-olah didukung data.
- Hasil bergantung pada jumlah thread.
- Demo dibaca sebagai kerugian nyata.

## Pendekatan

| | Cara | Catatan |
|---|---|---|
| 1 | Ulang musim sejarah (`resample`) | dasar; kejadian satu musim tetap bersama |
| 2 | Model frekuensi dan keparahan (`parametric`) | pilihan; satu-satunya yang bisa melewati rekor |
| 3 | Dari peluang mingguan v0.2 | ditolak: petak berdiri sendiri, kerugian serentak hilang |

Dipilih: **1 sebagai dasar, 2 sebagai pilihan**.

**Batas yang harus jujur:** `S` musim sejarah (14 pada data kita) hanya memberi
`S` hasil tahunan berbeda. Kurva cara 1 adalah tangga `S` anak; ia mulus hanya
karena ketidakpastian kerusakan per kejadian ditarik acak. Maka:

- Periode ulang `R ≤ S`: nilai dari data.
- `R > S`: setiap baris `curves.csv` membawa kolom `di_luar_rekor = true`. Cara 1
  tetap mencetak nilainya (yang tidak bisa melewati musim terburuk, ditandai),
  tanpa rentang. Cara 2 mencetak nilai dan rentang ketidakpastian.
- Tidak ada baris tanpa kolom itu; tes memeriksanya.

## Skala: kejadian kecil dipadatkan

Katalog api punya sekitar **140 ribu kejadian per musim**, kebanyakan satu
hotspot. Memilih tiap kejadian untuk tiap tahun simulasi tidak layak
(`Y·λ ≈ 10¹⁰`). Maka kejadian dibagi oleh ambang `τ` pada `mean_loss`:

- **Besar** (`mean_loss ≥ τ`): disimulasikan satu per satu. `τ` dipilih sebagai
  nilai terkecil yang membuat rata-rata kejadian besar per musim paling banyak
  `M` (bawaan 200).
- **Kecil**: per musim hanya disimpan jumlah rata-rata dan jumlah ragam
  (`Σ mean`, `Σ var`). Kerugian kecil satu tahun ditarik dari Normal (dipotong di
  nol) dengan parameter musim itu. Kejadian kecil tidak ikut OEP; kesalahan
  OEP paling besar `τ`.
- `τ` dan `M` ditulis di laporan. Tes membandingkan hasil dengan simulasi penuh
  tanpa pemadatan pada data sintetis menengah; selisih AAL dan AEP harus di bawah
  toleransi yang ditetapkan di tes.

## Alur dan antarmuka

```
footprints (event, sel, intensitas) ─┐
exposure   (lat, lon, kelas, nilai) ─┼─> ELT ─> YLT ─> OEP, AEP, AAL
vulnerability (kelas, intensitas → rasio, cv) ┘
```

Crate baru `karhutla-loss`. Tipe inti tidak bergantung pada api.

- `Exposure`: baris `(lat, lon, class, value)`, dipetakan ke `core::geo::Cell`
  (fungsi `cell_y` dan `cell_x`) yang sama dengan jejak kejadian. Dibaca
  sebagai aliran; hanya sel yang ada di gabungan jejak yang disimpan, sehingga
  memori `O(min(A, sel jejak))`, bukan `O(A)`.
- `Vulnerability`: per kelas, titik-titik `(intensitas, rasio rata-rata, cv)`;
  interpolasi linear; tetap di luar ujung.
- `Footprint`: `(event, cell, intensity)`. Adaptor api memakai
  `Event::footprint` dengan intensitas 1.
- Tahun sebuah kejadian: tahun kalender (UTC) dari `first`. Kejadian yang
  melewati 31 Desember masuk tahun awalnya.
- `Elt`: per kejadian `(id, year, rate, mean_loss, sd, max_loss)`; `rate = 1/S`
  (kejadian itu terjadi sekali dalam `S` musim); `max_loss` = nilai terpapar di
  jejaknya.
- Ketidakpastian sekunder per kejadian: satu tarikan Beta dengan rata-rata
  `mean_loss` dan simpangan `sd` pada rentang `[0, max_loss]`. Simpangan
  gabungan: `sd² = (1−ρ)·Σ var_sel + ρ·(Σ sd_sel)²`, `ρ` = `--damage-correlation`
  (bawaan 1: kerusakan dalam satu jejak api berkorelasi kuat). Kejadian
  berbeda saling bebas.
- `Ylt`: per tahun simulasi `(year_index, n_large, max_event_loss, total_loss)`.
  Baris per kejadian hanya jika diminta (`--event-rows`).
- Posisi plot: peluang terlampaui peringkat ke-`k` terbesar = `k/(Y+1)`;
  nilai pada periode ulang `R` diinterpolasi linear antara dua statistik
  terurut di posisi `(Y+1)/R`. OEP memakai kerugian kejadian terbesar per tahun,
  AEP total per tahun.
- CLI: `karhutla loss run --input firms.csv ... --exposure exposure.csv
  --vulnerability vulnerability.csv --out out/ [--years 100000] [--seed 1]
  [--model resample|parametric] [--damage-correlation 1]`; menulis `elt.csv`,
  `ylt.csv`, `curves.csv`, `report.json`, `report.md` dengan hash masukan.
  `karhutla loss demo-exposure --peat peat.tif --value-peat X --value-other Y
  --out exposure.csv` membuat exposure contoh (per hektare) hanya di sel
  yang ada jejak kejadian.

Nilai tertanggung hanyalah angka dalam satuan pengguna; library tidak mengenal
mata uang.

## Model cara 2 (`parametric`)

- Frekuensi kejadian besar per musim: binomial negatif dengan metode momen
  (Poisson bila ragam sampel ≤ rata-rata). Menangkap musim El Niño lewat
  overdispersi, bukan lewat pasangan musimnya.
- Keparahan kejadian besar: badan empiris (sampler alias), ekor di atas `u` =
  persentil ke-75 dengan Pareto Umum (GPD) dari momen berbobot peluang (rumus
  tertutup, tanpa iterasi). Ekor hanya dipasang bila ada ≥ 30 kejadian di atas
  `u`; kalau tidak, ekor memakai data apa adanya dan laporan menulis
  "ekor tidak dipasang".
- Kerugian kecil per tahun: musim ditarik seragam dari `S`, dengan Normal seperti
  di atas.
- Rentang ketidakpastian: bootstrap persentil 95% atas `S` musim; tiap ulangan
  memasang ulang model dan mengevaluasi kurva dengan `Y_b` tahun (bawaan 5.000),
  `B` ulangan (bawaan 200). Cara 1 tidak punya rentang bootstrap untuk `R > S`;
  untuk `R ≤ S` rentang dari bootstrap `B = 1000` atas `S` musim dengan total
  musim (tanpa ketidakpastian sekunder).

## Kompleksitas (Big-O)

Notasi: `A` baris exposure, `K` titik kurva, `E` kejadian, `F` sel jejak seluruh
kejadian, `q` kelas per sel (kecil), `Y` tahun simulasi, `M` kejadian besar per
musim (≤ 200), `R` periode ulang, `P` thread, `S` musim, `B` ulangan bootstrap.

| Tahap | Waktu | Memori | Cara |
|---|---|---|---|
| Baca exposure dan simpan yang relevan | O(A + F) | O(sel jejak) | aliran; tabel hash hanya untuk pencarian, jumlah mengikuti urutan jejak yang terurut |
| Kerugian satu kejadian | O(F_e · (1 + q·log K)) | O(1) | satu lintasan atas sel jejak terurut |
| ELT seluruhnya | O(F · q · log K) | O(E) | tiap jejak dibuang setelah dipakai; tidak ada gabungan E×A |
| Pilih `τ`, padatkan kejadian kecil | O(E) | O(E) | pemilihan kuantil |
| Sampler (parametric) | O(M·S) | O(M·S) | alias atas kejadian besar |
| Satu tahun simulasi | O(1 + M) | O(1) | musim ditarik atau `N~NB` kejadian besar |
| YLT seluruhnya | O(Y·M / P) | O(Y) | hanya ringkasan per tahun disimpan |
| Kurva OEP dan AEP | O(Y log Y + R) | O(Y) | urut sekali (urutan paralel, `total_cmp`) |
| AAL | O(Y) | O(1) | jumlah per potongan tetap |
| Bootstrap cara 1 | O(B · S log S) | O(S) | |
| Bootstrap cara 2 | O(B · (S log S + Y_b·M / P)) | O(Y_b) | memasang ulang dan menyimulasikan lagi |

Aturan: tidak ada tahap yang kuadratik dalam `E`, `A`, atau `Y`; tidak ada
penyimpanan baris per kejadian per tahun kecuali diminta.

## Determinisme

- Tahun dibagi ke potongan tetap (ukuran konstan, tidak bergantung pada
  thread); tiap potongan punya aliran acak `SplitMix64` dari
  `(seed, nomor potongan)`. Hasil tiap tahun ditulis ke indeksnya sendiri.
- Jumlah (AAL) dijumlahkan per potongan lalu berurutan; urutan memakai
  `total_cmp`. Fungsi transendental lewat `libm`, seperti fase sebelumnya.
- Tes: laporan identik byte pada 1 dan 10 thread dan pada urutan masukan terbalik.

## Pengujian

Kebenaran matematis (jawaban diketahui):

- Satu kejadian, laju `r`, kerugian tetap `L` (cara 2): AAL = `r·L`;
  peluang terlampaui `L` pada OEP = `1−e^{−r}`, dalam pita toleransi galat Monte
  Carlo (4 simpangan baku binomial).
- Poisson majemuk dengan keparahan eksponensial: AAL dan OEP dibandingkan
  rumus tertutup; AEP dengan hasil Panjer yang ditulis ringkas di tes.
- Kurva kerusakan: rasio 0 pada intensitas 0, nilai kurva di titik simpul,
  interpolasi di antara, tetap di luar ujung.
- Exposure kosong atau tidak bertemu jejak: AAL nol, bukan galat.
- Setiap baris `curves.csv` punya kolom `di_luar_rekor`; benar tepat saat `R > S`.
- Pemadatan kejadian kecil dibandingkan simulasi penuh (di atas).
- Perbandingan silang dengan perhitungan Python lokal (numpy) pada contoh kecil;
  skrip Python tidak masuk repo.
- Benchmark skala: waktu dengan `Y` 10× lipat kira-kira 10× lipat (bukan
  100×); benchmark terpisah, bukan tes yang gagal bila mesin lambat.

Data nyata: kejadian api 2012–2025 dari berkas FIRMS S-NPP; exposure contoh dari
peta gambut dengan nilai karangan per hektare; hasil ditulis di
`docs/validation-v0.4.md` apa adanya, dengan label "nilai contoh, bukan kerugian
nyata".

## Yang diserahkan ke pembangun

- Bentuk tepat CSV exposure dan vulnerability, selama kolomnya seperti di atas.
- Pilihan generator Beta dan Normal selama deterministik dan lewat `libm`.
- Periode ulang bawaan (usul: 2, 5, 10, 14, 20, 50, 100, 200, 250).
- Toleransi tes pemadatan, ditetapkan dari data sintetis.

## Keputusan saya sendiri (koreksi bila perlu)

- Intensitas api biner (1 di jejak hotspot), karena katalog tidak menyimpan
  intensitas per sel; kurva kerusakan demo jadi satu nilai per kelas.
- Kelas demo: gambut dan bukan gambut.
- `M = 200`, `ρ = 1`, `Y = 100.000`, bootstrap 95%: bawaan yang bisa diubah.
- Pemadatan kejadian kecil dengan Normal adalah pendekatan; kesalahannya diukur di
  tes dan ditulis di laporan, tidak diabaikan.
