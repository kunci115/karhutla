import init, { AreaReportBuilder } from "./pkg/karhutla_wasm.js";

/* global L */

// West, south, east, north. Example boxes in fire-prone parts of Indonesia.
const PLACES = [
  { en: "Central Kalimantan, peat south of Palangka Raya", id: "Kalimantan Tengah, gambut selatan Palangka Raya", box: [113.9, -2.7, 114.4, -2.2] },
  { en: "Riau, Rokan Hilir and Dumai", id: "Riau, Rokan Hilir dan Dumai", box: [100.9, 1.4, 101.5, 2.0] },
  { en: "South Sumatra, Ogan Komering Ilir", id: "Sumatera Selatan, Ogan Komering Ilir", box: [105.2, -3.6, 105.9, -3.0] },
  { en: "Jambi, Muaro Jambi", id: "Jambi, Muaro Jambi", box: [103.7, -1.7, 104.3, -1.2] },
  { en: "West Kalimantan, Ketapang", id: "Kalimantan Barat, Ketapang", box: [110.0, -2.0, 110.6, -1.4] },
  { en: "Papua, Merauke", id: "Papua, Merauke", box: [139.8, -8.4, 140.5, -7.8] },
];

const TEXT = {
  en: {
    other: "Bahasa Indonesia", source: "Source", title: "Where have fire hotspots been detected?",
    lead: "Pick a place. You get its record of satellite fire hotspots, {years}.",
    cellsMany: (n) => `This place has ${n} squares with hotspots, too many to draw. The numbers below cover all of them; pick a smaller place to see the squares.`,
    "m-name": "Name", "m-point": "Point", "m-box": "Box", "m-file": "File",
    search: "Type a village, district or municipality",
    "search-help": "Indonesia (villages, districts, regencies) and Brazil (municipalities). The list of names is part of this page, so what you type is sent nowhere. After a pick, click any outline on the map to move to a neighbour.",
    searchLoading: "Loading the list of names…", searchNone: "No place with that name in the list. Try fewer letters, or use Point or Box.",
    searchFail: "The list of names is not available here. Use Point, Box or File.",
    loadingPlace: "Loading the outline of the place…", errPlace: "The outline of that place could not be loaded.",
    levels: { idn: { 2: "Regency or city", 3: "District", 4: "Village" }, bra: { 2: "Municipality" } }, countries: { idn: "Indonesia", bra: "Brazil" },
    examples: "Or start from an example", "file-help": "A farm, a concession, a park: any outline you have. It is read in this browser and not sent anywhere.",
    "sat-old": "Older satellite", "sat-old-d": "S-NPP, 2012 to Nov 2026", "sat-new": "Newer satellite", "sat-new-d": "NOAA-20, 2018 to now",
    "foot-places": "Place outlines: Indonesia from Badan Pusat Statistik (BPS) through OCHA on HDX, CC BY-IGO; Brazil from IBGE through geoBoundaries, CC BY 3.0 IGO. Simplified to about 50 m; they can differ from official boundaries.",
    satellite: "Satellite", satSnpp: "Older satellite (S-NPP), 2012 to Nov 2026, ended", satN20: "Newer satellite (NOAA-20), 2018 to Dec 2026",
    point: "Latitude, longitude", pointgo: "Use this point", "point-help": "Paste it from a map app. The place becomes a square around the point, with this radius.",
    errPoint: "I could not read that. Type two numbers, latitude then longitude, for example -2.2, 113.9.",
    share: "Copy a short summary", shared: "Summary copied",
    shareText: (headline, url) => `${headline} Source: NASA satellite hotspots (VIIRS), read with karhutla. Hotspots are not the same as burned land. ${url}`,
    place: "Pick a place", custom: "The box I drew", draw: "Draw a box on the map", drawing: "Drag on the map to draw the box",
    run: "Show fire history", idle: "Nothing is uploaded. Only the data around the place is downloaded.",
    advanced: "More options", west: "West", south: "South", east: "East", north: "North",
    burnedfiles: "Have a map of burned land? Add it to compare (optional)",
    "burned-privacy": "The file stays in this browser. It is not sent anywhere.",
    "burned-lead": "One map for each year. Burned ground must be marked 1, everything else 0. The year is read from the file name (for example peta_2019.tif); you can correct it in the list.",
    "burned-need": "What kind of file is this?", "hotspot-def": "A hotspot is a heat signal that a satellite saw on the ground. It usually means fire, but not always, and a fire can go unseen under cloud or smoke.", "burned-need-d": "A GeoTIFF (.tif) map in latitude and longitude (EPSG:4326). Several files for one year, such as its months, are combined. Not sure? Ask whoever made the map, or skip this step: the report works without it.",
    remove: "Remove", nomap: "no map",
    burnedSome: (name, n) => `${name}: ${n} pixels in your place have a value above 1. Only 1 counts as burned, so they were left out. If your map counts months, as the Sentinel-2 maps do, turn it into 0 and 1 first (see the guide).`,
    "burned-how": "Where to find such a map", "th-burned": "Burned, your map (ha)", "burned-year": "year",
    errBurnedYear: (name) => `Not run yet: ${name} needs a year. Type it in the box next to the file (for example 2019), then press the button again. Nothing was sent.`,
    burnedHint: (years, fp, burned, ratio, of) => `Compared over ${years}${of}: ${fp} ha under hotspots against ${burned} ha burned on your map, a ratio of ${ratio}. These are two different ways of measuring, so this is not a score of right or wrong; it changes with place and vegetation (about 2 to 3 in the Indonesia check, about 0.5 in central Brazil).${years.includes(",") ? "" : " Only one year, so treat it as a rough comparison."}`,
    burnedOther: (name, n) => `${name}: nothing in your place is marked 1, so no burned land was counted. This map may use other codes (${n} pixels have a higher value). Only 1 counts as burned.`,
    burnedNone: (name) => `${name}: nothing in your place is marked 1, so no burned land was counted. Either nothing burned here that year, or the map uses other codes.`,
    areafile: "A file with the outline of the place (GeoJSON or KML)", ownfiles: "Use my own NASA hotspot files (CSV) instead of the online data",
    margin: "Extra distance around the place (degrees; 0.25 is about 28 km)", legend: "Years each square was hit (a square is 375 m)", "legend-note": "Squares are counted one by one, so the most-hit square can have fewer years than the whole place. Click a square to read its count.", "f-years-hint": "A year counts if even one hotspot touched the place.",
    "square-hit": (a, b) => `This square was hit in ${a} of ${b} years`,
    "f-area": "Size of the place", "f-years": "Years with any hotspot in the place", "f-mean": "Area covered by hotspots, yearly average", "f-worst": "Worst year",
    chart: "Area under hotspots, year by year", "chart-hint": "Hectares covered by satellite hotspot detections. This is not the same as burned area.",
    "by-year": "Year by year", "th-year": "Year", "th-det": "Hotspots", "th-ev": "Groups of nearby hotspots", "th-ha": "Under hotspots (ha)", "th-share": "Share of the place", "th-gap": "Days without data",
    "how-often": "How large were the worst years?", "th-once": "Seen about once in", "th-atleast": "A year with at least (ha under hotspots)",
    "often-hint": (n) => `Read from the ${n} years of record only. It is not a forecast.`,
    burned: "Hectares under hotspots are not burned area. Checked against mapped burned area in Indonesia they were 2 to 3 times larger, and still missed about a quarter of what burned. A check in central Brazil found about half instead, so the ratio depends on the place.",
    "gap-hint": "* The satellite data is missing on some days of this year, so it reads lower than it was.",
    partial: (year, date) => `The data for ${year} end on ${date}, so ${year} is incomplete and its numbers read low. The yearly files are published after a year is over.`,
    csv: "Download table (CSV)", link: "Copy link to this place", copied: "Link copied", print: "Print",
    largest: "Largest groups of nearby hotspots", "th-first": "First seen", "th-last": "Last seen", "th-inside": "Inside the place (ha)",
    "largest-hint": "A group is hotspots close in space and time. It can be one fire or several that ran together.",
    caveats: "Before you use these numbers", contact: "Contact the author:", download: "Download report",
    more: "More than this demo", "more-cli": "Command line", "more-cli-d": "The same report for many places at once, plus fire events, a weekly hazard model and loss curves. Binaries for macOS, Linux and Windows, or cargo install karhutla-cli.",
    "more-mcp": "For AI agents", "more-mcp-d": "An MCP server that lets an agent ask for the hotspot history of a polygon.",
    "more-wasm": "In your own page or Node", "more-wasm-d": "The engine of this page as WebAssembly. Nothing is uploaded.",
    "more-trust": "How far to trust it", "more-trust-d": "Checks against burned-area maps, a forward test on 2026, and a trigger test for insurance, and a second country (Brazil), with their limits.",
    foot: "Hotspot data: NASA FIRMS, VIIRS 375 m (S-NPP or NOAA-20, your choice). Map: OpenStreetMap contributors. A research tool, not a warning system.",
    years: (n) => `${n} years`, of: (a, b) => `${a} of ${b}`, none: "none", beyond: "",
    downloading: (i, n, mb) => `Downloading data ${i} of ${n} (${mb} MB in all)`, reading: (name, i, n) => `Reading ${name} (${i} of ${n})`,
    linking: "Grouping hotspots", done: (rows) => `Done. ${rows} hotspot rows were read.`,
    failed: "That did not work. See the message below.",
    headline: (r, ha, pct) => r.summary.years_with_fire === 0
      ? `No hotspot was detected here in ${r.record.seasons} years of satellite record.`
      : `Satellites saw at least one hotspot here in ${r.summary.years_with_fire} of ${r.record.seasons} years. The worst year was ${r.summary.worst_year}, when hotspots covered ${ha(r.summary.worst_year_footprint_ha)} ha (${pct} of the place).`,
    pick: "Pick an example place…", "no-box": "No place yet.", errNoBox: "Pick a place first: type a name, give a point, draw a box or choose a file.",
    errBox: "The box needs west smaller than east and south smaller than north.",
    errNone: "The online data has nothing around this place. It covers Indonesia (both satellites) and central and northern Brazil (older satellite only). For another country, use your own NASA files under More options.",
    errLarge: (n, max) => `This place is too large for the page (${n} data squares, the limit is ${max}). Pick a smaller place.`,
    errData: "The online data is not available here. Use your own files under More options.",
    errTile: (name, code) => `Could not download the data square ${name} (${code}).`,
    errKml: "No polygon was found in this KML file.",
    caveatList: (r, gapDays) => [
      "Clouds, smoke and smouldering peat fires can hide a fire from the satellite. A year without hotspots is not proof of no fire.",
      `The record is ${r.record.seasons} years. That is too short to say how often a very bad year comes.`,
      "Hotspot groups are counted in the year they started (UTC). The place is cut into 375 m cells, so the size of a small place can be off by a row of cells.",
      ...(r.area.cells < 20 ? [`This place has only ${r.area.cells} cells of 375 m. One hotspot covers two or more cells, so shares are coarse, and no hotspot inside does not mean no fire next to it.`] : []),
      ...(gapDays > 0 ? [`The satellite data is missing on ${gapDays} days of the record. Fire on those days is not counted.`] : []),
    ],
  },
  id: {
    other: "English", source: "Kode sumber", title: "Di mana titik panas pernah terdeteksi?",
    lead: "Pilih satu tempat. Anda mendapat catatan titik panas satelit di sana, {years}.",
    cellsMany: (n) => `Tempat ini punya ${n} kotak bertitik panas, terlalu banyak untuk digambar. Angka di bawah mencakup semuanya; pilih tempat yang lebih kecil untuk melihat kotaknya.`,
    "m-name": "Nama", "m-point": "Titik", "m-box": "Kotak", "m-file": "File",
    search: "Ketik nama desa, kecamatan, atau kabupaten",
    "search-help": "Indonesia (desa, kecamatan, kabupaten) dan Brasil (munisipalitas). Daftar nama ikut di halaman ini, jadi yang Anda ketik tidak dikirim ke mana pun. Setelah memilih, klik garis batas di peta untuk pindah ke tetangganya.",
    searchLoading: "Memuat daftar nama…", searchNone: "Tidak ada tempat dengan nama itu di daftar. Coba lebih sedikit huruf, atau pakai Titik atau Kotak.",
    searchFail: "Daftar nama tidak tersedia di sini. Pakai Titik, Kotak, atau File.",
    loadingPlace: "Memuat batas tempat…", errPlace: "Batas tempat itu tidak bisa dimuat.",
    levels: { idn: { 2: "Kabupaten/kota", 3: "Kecamatan", 4: "Desa/kelurahan" }, bra: { 2: "Munisipalitas" } }, countries: { idn: "Indonesia", bra: "Brasil" },
    examples: "Atau mulai dari contoh", "file-help": "Kebun, konsesi, taman nasional: batas apa pun yang Anda punya. File dibaca di browser ini dan tidak dikirim ke mana pun.",
    "sat-old": "Satelit lama", "sat-old-d": "S-NPP, 2012 sampai Nov 2026", "sat-new": "Satelit baru", "sat-new-d": "NOAA-20, 2018 sampai kini",
    "foot-places": "Batas tempat: Indonesia dari Badan Pusat Statistik (BPS) lewat OCHA di HDX, CC BY-IGO; Brasil dari IBGE lewat geoBoundaries, CC BY 3.0 IGO. Disederhanakan sampai sekitar 50 m; bisa berbeda dari batas resmi.",
    satellite: "Satelit", satSnpp: "Satelit lama (S-NPP), 2012 sampai Nov 2026, sudah berhenti", satN20: "Satelit baru (NOAA-20), 2018 sampai Des 2026",
    point: "Lintang, bujur", pointgo: "Pakai titik ini", "point-help": "Tempel dari aplikasi peta. Tempatnya menjadi persegi di sekitar titik itu, sejauh radius ini.",
    errPoint: "Saya tidak bisa membacanya. Ketik dua angka, lintang lalu bujur, misalnya -2.2, 113.9.",
    share: "Salin ringkasan singkat", shared: "Ringkasan disalin",
    shareText: (headline, url) => `${headline} Sumber: titik panas satelit NASA (VIIRS), dibaca dengan karhutla. Titik panas tidak sama dengan lahan terbakar. ${url}`,
    place: "Pilih tempat", custom: "Kotak yang saya gambar", draw: "Gambar kotak di peta", drawing: "Seret di peta untuk menggambar kotak",
    run: "Tampilkan riwayat kebakaran", idle: "Tidak ada yang diunggah. Hanya data di sekitar tempat itu yang diunduh.",
    advanced: "Pilihan lain", west: "Barat", south: "Selatan", east: "Timur", north: "Utara",
    burnedfiles: "Punya peta lahan terbakar? Tambahkan untuk membandingkan (opsional)",
    "burned-privacy": "File tetap di peramban ini dan tidak dikirim ke mana pun.",
    "burned-lead": "Satu peta per tahun. Lahan terbakar bertanda 1, selain itu 0. Tahun dibaca dari nama file (misalnya peta_2019.tif); bisa diperbaiki di daftar.",
    "burned-need": "File jenis apa ini?", "hotspot-def": "Titik panas adalah sinyal panas di permukaan yang terlihat satelit. Biasanya berarti kebakaran, tetapi tidak selalu, dan kebakaran bisa tidak terlihat di bawah awan atau asap.", "burned-need-d": "Peta GeoTIFF (.tif) dalam lintang dan bujur (EPSG:4326). Beberapa file untuk satu tahun, seperti bulan-bulannya, digabung. Tidak yakin? Tanyakan ke pembuat peta, atau lewati langkah ini: laporan tetap jalan tanpanya.",
    remove: "Hapus", nomap: "tanpa peta",
    burnedSome: (name, n) => `${name}: ${n} piksel di tempat Anda bernilai di atas 1. Hanya 1 yang dihitung terbakar, jadi piksel itu tidak ikut. Kalau peta Anda menghitung bulan, seperti peta Sentinel-2, ubah dulu menjadi 0 dan 1 (lihat panduan).`,
    "burned-how": "Di mana mencari peta seperti ini", "th-burned": "Terbakar, peta Anda (ha)", "burned-year": "tahun",
    errBurnedYear: (name) => `Belum dijalankan: ${name} perlu tahun. Ketik di kotak di sebelah file (misalnya 2019), lalu tekan tombolnya lagi. Tidak ada yang terkirim.`,
    burnedHint: (years, fp, burned, ratio, of) => `Dibandingkan pada ${years}${of}: ${fp} ha tercakup titik panas, dibanding ${burned} ha terbakar menurut peta Anda, rasio ${ratio}. Ini dua cara mengukur yang berbeda, bukan nilai benar atau salah; angkanya berubah menurut tempat dan vegetasi (sekitar 2 sampai 3 pada uji Indonesia, sekitar 0,5 di Brasil tengah).${years.includes(",") ? "" : " Hanya satu tahun, jadi anggap sebagai perbandingan kasar."}`,
    burnedOther: (name, n) => `${name}: tidak ada yang bertanda 1 di tempat Anda, jadi tidak ada lahan terbakar yang dihitung. Peta ini mungkin memakai kode lain (${n} piksel bernilai lebih tinggi). Hanya 1 yang dihitung terbakar.`,
    burnedNone: (name) => `${name}: tidak ada yang bertanda 1 di tempat Anda, jadi tidak ada lahan terbakar yang dihitung. Entah tidak ada yang terbakar di sini pada tahun itu, atau peta memakai kode lain.`,
    areafile: "File batas wilayah (GeoJSON atau KML)", ownfiles: "Pakai file titik panas NASA saya (CSV), bukan data online",
    margin: "Jarak tambahan di sekitar tempat (derajat; 0,25 sekitar 28 km)", legend: "Berapa tahun tiap petak terkena (1 petak = 375 m)", "legend-note": "Tiap petak dihitung sendiri, jadi petak terparah bisa lebih sedikit tahunnya daripada seluruh wilayah. Klik petak untuk melihat angkanya.", "f-years-hint": "Satu tahun dihitung jika ada satu titik panas saja di wilayah ini.",
    "square-hit": (a, b) => `Petak ini terkena titik panas pada ${a} dari ${b} tahun`,
    "f-area": "Luas wilayah", "f-years": "Tahun ada titik panas di wilayah ini", "f-mean": "Rata-rata luas terkena titik panas per tahun", "f-worst": "Tahun terburuk",
    chart: "Luas yang tercakup titik panas, tahun demi tahun", "chart-hint": "Hektare yang tercakup deteksi titik panas satelit. Ini tidak sama dengan luas terbakar.",
    "by-year": "Tahun demi tahun", "th-year": "Tahun", "th-det": "Titik panas", "th-ev": "Titik panas yang berdekatan (kelompok)", "th-ha": "Tercakup titik panas (ha)", "th-share": "Persentase luas wilayah", "th-gap": "Hari tanpa data",
    "how-often": "Seberapa besar tahun-tahun terburuk?", "th-once": "Terlihat kira-kira sekali dalam", "th-atleast": "Luas tercakup titik panas setahun, minimal (ha)",
    "often-hint": (n) => `Dibaca hanya dari ${n} tahun catatan data. Ini bukan prakiraan.`,
    burned: "Hektare yang tercakup titik panas bukan luas terbakar. Dibandingkan dengan peta luas terbakar di Indonesia, angkanya 2 sampai 3 kali lebih besar, dan tetap melewatkan sekitar seperempat dari yang terbakar. Uji di Brasil tengah menemukan sekitar separuhnya, jadi rasionya bergantung tempat.",
    "gap-hint": "* Data satelit hilang pada beberapa hari di tahun ini, jadi angkanya lebih rendah dari yang sebenarnya.",
    partial: (year, date) => `Data ${year} berakhir pada ${date}, jadi ${year} belum lengkap dan angkanya terbaca rendah. File tahunan terbit setelah tahunnya selesai.`,
    csv: "Unduh tabel (CSV)", link: "Salin tautan tempat ini", copied: "Tautan disalin", print: "Cetak",
    largest: "Kelompok titik panas berdekatan terbesar", "th-first": "Pertama terlihat", "th-last": "Terakhir terlihat", "th-inside": "Di dalam wilayah (ha)",
    "largest-hint": "Satu kelompok adalah titik-titik panas yang berdekatan dalam jarak dan waktu. Bisa satu kebakaran, bisa beberapa yang menyatu.",
    caveats: "Sebelum memakai angka ini", contact: "Hubungi pembuat:", download: "Unduh laporan",
    more: "Lebih dari demo ini", "more-cli": "Baris perintah", "more-cli-d": "Laporan yang sama untuk banyak tempat sekaligus, ditambah peristiwa kebakaran, model bahaya mingguan, dan kurva kerugian. Binary untuk macOS, Linux dan Windows, atau cargo install karhutla-cli.",
    "more-mcp": "Untuk agen AI", "more-mcp-d": "Server MCP agar agen AI bisa menanyakan riwayat titik panas sebuah poligon.",
    "more-wasm": "Di halaman Anda sendiri atau Node", "more-wasm-d": "Mesin halaman ini sebagai WebAssembly. Tidak ada yang diunggah.",
    "more-trust": "Seberapa jauh bisa dipercaya", "more-trust-d": "Pengecekan terhadap peta luas terbakar, uji maju 2026, uji pemicu untuk asuransi, dan negara kedua (Brasil), lengkap dengan batasannya.",
    foot: "Data titik panas: NASA FIRMS, VIIRS 375 m (S-NPP atau NOAA-20, pilihanmu). Peta: kontributor OpenStreetMap. Alat riset, bukan sistem peringatan.",
    years: (n) => `${n} tahun`, of: (a, b) => `${a} dari ${b}`, none: "tidak ada", beyond: "",
    downloading: (i, n, mb) => `Mengunduh data ${i} dari ${n} (total ${mb} MB)`, reading: (name, i, n) => `Membaca ${name} (${i} dari ${n})`,
    linking: "Mengelompokkan titik panas", done: (rows) => `Selesai. ${rows} baris titik panas dibaca.`,
    failed: "Tidak berhasil. Lihat pesan di bawah.",
    headline: (r, ha, pct) => r.summary.years_with_fire === 0
      ? `Tidak ada titik panas yang terdeteksi di sini selama ${r.record.seasons} tahun catatan satelit.`
      : `Satelit melihat setidaknya satu titik panas di sini pada ${r.summary.years_with_fire} dari ${r.record.seasons} tahun. Tahun terburuk adalah ${r.summary.worst_year}: titik panas mencakup ${ha(r.summary.worst_year_footprint_ha)} ha (${pct} dari wilayah ini).`,
    pick: "Pilih tempat contoh…", "no-box": "Belum ada tempat.", errNoBox: "Pilih tempat dulu: ketik nama, beri titik, gambar kotak, atau pilih file.",
    errBox: "Kotak harus punya barat lebih kecil dari timur dan selatan lebih kecil dari utara.",
    errNone: "Data online tidak punya apa-apa di sekitar tempat ini. Cakupannya Indonesia (dua satelit) dan Brasil tengah dan utara (satelit lama saja). Untuk negara lain, pakai file NASA sendiri di Pilihan lain.",
    errLarge: (n, max) => `Tempat ini terlalu besar untuk halaman ini (${n} petak data, batasnya ${max}). Pilih tempat yang lebih kecil.`,
    errData: "Data online tidak tersedia di sini. Pakai file sendiri di Pilihan lain.",
    errTile: (name, code) => `Petak data ${name} gagal diunduh (${code}).`,
    errKml: "Tidak ada poligon di file KML ini.",
    caveatList: (r, gapDays) => [
      "Awan, asap, dan api gambut yang membara bisa menyembunyikan kebakaran dari satelit. Tahun tanpa titik panas bukan bukti tidak ada api.",
      `Catatan data hanya ${r.record.seasons} tahun. Itu terlalu pendek untuk mengatakan seberapa sering tahun yang sangat buruk datang.`,
      "Kelompok titik panas dihitung pada tahun mulainya (UTC). Wilayah dipotong menjadi petak 375 m, jadi luas wilayah kecil bisa meleset sampai satu baris petak.",
      ...(r.area.cells < 20 ? [`Wilayah ini hanya ${r.area.cells} petak 375 m. Satu titik panas mencakup dua petak atau lebih, jadi persentasenya kasar, dan tidak adanya titik panas di dalam bukan berarti tidak ada api di sebelahnya.`] : []),
      ...(gapDays > 0 ? [`Data satelit hilang pada ${gapDays} hari dalam catatan. Api pada hari-hari itu tidak terhitung.`] : []),
    ],
  },
};

const $ = (id) => document.getElementById(id);
const form = $("form");
const status = $("status");
const errorBox = $("error");
const result = $("result");
const ready = init();
const MAX_TILES = 60;
const MAX_SQUARES = 60000;
let lang = (navigator.language || "en").toLowerCase().startsWith("id") ? "id" : "en";
let lastJson = null;
let lastReport = null;
let lastCells = null;
let lastBurnedNotes = [];
let record = "2012 to 2026";
// Each satellite has its own record and tiles; a report uses one of them.
const SATELLITES = {
  snpp: { index: "data/index.json", tiles: "data/tiles/" },
  noaa20: { index: "data/noaa20/index.json", tiles: "data/noaa20/tiles/" },
};
// Other regions, tried when the main tiles hold nothing around the place.
const EXTRA = { snpp: [{ index: "data/bra/index.json", tiles: "data/bra/tiles/" }] };
const extraIndexes = {};
const loadIndex = (url) => (extraIndexes[url] ||= fetch(url).then((r) => (r.ok ? r.json() : null)).catch(() => null));
let satellite = "snpp";
let partialNote = null;
let idle = true;
const t = () => TEXT[lang];

const ha = (x) => x.toLocaleString(lang, { maximumFractionDigits: x < 100 ? 1 : 0 });
const pct = (x) => (x > 0 && x < 0.0005 ? `<${(0.1).toLocaleString(lang)}%` : (100 * x).toLocaleString(lang, { maximumFractionDigits: 1 }) + "%");

// ---------- language ----------
function applyLanguage() {
  document.documentElement.lang = lang;
  for (const el of document.querySelectorAll("[data-t]")) {
    const key = el.dataset.t;
    if (key === "idle" && !idle) continue;
    const value = t()[key];
    if (typeof value === "string") el.textContent = value.replace("{years}", record);
  }
  $("lang").textContent = t().other;
  fillPlaces();
  fillSatellites();
  listBurned();
  if ($("west").value === "") $("box-text").textContent = t()["no-box"];
  if ($("draw").getAttribute("aria-pressed") === "true") $("draw").textContent = t().drawing;
  if (lastReport) render(lastReport, lastCells);
}
$("lang").addEventListener("click", () => {
  lang = lang === "en" ? "id" : "en";
  applyLanguage();
  remember();
});

// ---------- map and the box ----------
const map = L.map("map", { preferCanvas: true, zoomSnap: 0.5, attributionControl: true }).setView([-2, 118], 5);
L.tileLayer("https://tile.openstreetmap.org/{z}/{x}/{y}.png", {
  maxZoom: 14,
  attribution: '&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a>',
}).addTo(map);
const css = getComputedStyle(document.documentElement);
const token = (name) => css.getPropertyValue(name).trim();
const boxLayer = L.rectangle([[0, 0], [0, 0]], { color: token("--color-accent"), weight: 2, fill: false, interactive: false }).addTo(map);
const cellLayer = L.layerGroup().addTo(map);
const placeLayer = L.layerGroup().addTo(map);
let fileArea = null;
let picked = null;
/** Forget a place picked by name or from a file. */
function dropPlace() {
  fileArea = null; picked = null;
  $("area").value = "";
  placeLayer.clearLayers();
}

function getBox() {
  // An empty box is not 0: it would make a sliver reaching the equator.
  return ["west", "south", "east", "north"].map((id) => ($(id).value.trim() === "" ? NaN : Number($(id).value)));
}
function setBox([w, s, e, n], fly = true) {
  const r = (x) => Math.round(x * 1000) / 1000;
  $("west").value = r(w); $("south").value = r(s); $("east").value = r(e); $("north").value = r(n);
  boxLayer.setBounds([[s, w], [n, e]]);
  boxLayer.setStyle({ opacity: 1 });
  errorBox.hidden = true;
  $("box-text").textContent = `${r(w)}, ${r(s)}, ${r(e)}, ${r(n)}`;
  remember();
  if (fly) map.fitBounds([[s, w], [n, e]], { padding: [40, 40], maxZoom: 11 });
}
/** No box at the start: the person draws one or picks an example. */
function clearBox() {
  for (const id of ["west", "south", "east", "north"]) $(id).value = "";
  boxLayer.setBounds([[0, 0], [0, 0]]);
  boxLayer.setStyle({ opacity: 0 });
  $("box-text").textContent = t()["no-box"];
  $("place").value = "";
}
/** After a drag that made no box: keep the one there was, or none. */
function keepBox() {
  const [w, s, e, n] = getBox();
  if (w < e && s < n) setBox([w, s, e, n], false); else clearBox();
}
/** The place and language in the address, so a link opens the same view. */
function remember() {
  const b = getBox();
  const ok = b.every(Number.isFinite) && b[0] < b[2] && b[1] < b[3];
  const sat = (satellite === "snpp" ? "" : `&sat=${satellite}`) + (picked ? `&place=${picked.cc}:${picked.group}:${encodeURIComponent(picked.id)}` : "");
  history.replaceState(null, "", (ok ? `#box=${b.join(",")}&lang=${lang}` : `#lang=${lang}`) + sat);
}
let linkedPlace = null;
function recall() {
  const q = new URLSearchParams(location.hash.slice(1));
  if (TEXT[q.get("lang")]) lang = q.get("lang");
  if (q.get("sat") in SATELLITES) satellite = q.get("sat");
  const place = (q.get("place") || "").split(":");
  if (place.length === 3 && PLACE_SETS.includes(place[0]) && /^[\w.+-]+$/.test(place[1])) linkedPlace = { cc: place[0], group: place[1], id: place[2] };
  const b = (q.get("box") || "").split(",").map(Number);
  const ok = b.length === 4 && b.every(Number.isFinite) && b[0] < b[2] && b[1] < b[3] && b[0] >= -180 && b[2] <= 180 && b[1] >= -90 && b[3] <= 90;
  return ok ? b : null;
}
function fillSatellites() {
  const select = $("satellite");
  select.replaceChildren(new Option(t().satSnpp, "snpp"), new Option(t().satN20, "noaa20"));
  select.value = satellite;
  for (const b of $("sats").children) b.setAttribute("aria-pressed", String(b.dataset.sat === satellite));
}
$("sats").addEventListener("click", (e) => {
  const b = e.target.closest("[data-sat]");
  if (!b || b.dataset.sat === satellite) return;
  $("satellite").value = b.dataset.sat;
  $("satellite").dispatchEvent(new Event("change"));
  fillSatellites();
});
$("satellite").addEventListener("change", () => {
  satellite = $("satellite").value;
  setRecord();
  remember();
});
function fillPlaces() {
  const select = $("place");
  const current = select.value;
  select.replaceChildren(
    new Option(t().pick, ""),
    ...PLACES.map((p, i) => new Option(p[lang], String(i))),
    new Option(t().custom, "custom"),
  );
  select.value = current;
}
$("place").addEventListener("change", () => {
  const i = $("place").value;
  if (i === "") return;
  if (i !== "custom") { dropPlace(); setBox(PLACES[Number(i)].box); }
});
for (const id of ["west", "south", "east", "north"]) {
  $(id).addEventListener("change", () => {
    const b = getBox();
    if (b.every(Number.isFinite) && b[0] < b[2] && b[1] < b[3]) { $("place").value = "custom"; setBox(b); }
  });
}

// ---------- ways to give a place ----------
function setMode(mode) {
  for (const b of $("modes").children) {
    const on = b.dataset.mode === mode;
    b.setAttribute("aria-pressed", String(on));
    $(`mode-${b.dataset.mode}`).hidden = !on;
  }
}
$("modes").addEventListener("click", (e) => { const b = e.target.closest("[data-mode]"); if (b) setMode(b.dataset.mode); });
$("views").addEventListener("click", (e) => {
  const b = e.target.closest("[data-view]");
  if (!b) return;
  for (const x of $("views").children) {
    x.setAttribute("aria-pressed", String(x === b));
    $(`view-${x.dataset.view}`).hidden = x !== b;
  }
});

// A place by its name. The names and outlines are files of this site: no search service is asked.
const PLACE_SETS = ["idn", "bra"];
let placeNames = null;
const placeGroups = {};
const fold = (text) => text.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
function loadNames() {
  placeNames ||= Promise.all(PLACE_SETS.map(async (cc) => {
    try {
      const r = await fetch(`data/places/${cc}/names.json.gz`);
      if (!r.ok) return [];
      // name, parent, level, group, id, west, south, east, north
      return JSON.parse(await gunzip(r)).map((row) => ({ cc, row, key: fold(row[0]), all: fold(`${row[0]} ${row[1]}`) }));
    } catch { return []; }
  })).then((lists) => lists.flat());
  return placeNames;
}
const placeKind = (cc, level, parent) => [t().levels[cc][level], parent, t().countries[cc]].filter(Boolean).join(", ");
/** Up to `limit` places for what was typed: the whole name first, then its start, then any word. */
function findPlaces(list, text, limit = 8) {
  const words = fold(text).split(/[\s,]+/).filter(Boolean);
  if (words.length === 0 || words.join("").length < 2) return [];
  const whole = words.join(" ");
  const hits = [];
  for (const p of list) {
    if (!words.every((w) => p.all.includes(w))) continue;
    const rank = p.key === whole ? 0 : p.key.startsWith(whole) ? 1 : p.key.includes(words[0]) ? 2 : 3;
    hits.push([rank, p]);
  }
  hits.sort((a, b) => a[0] - b[0] || a[1].row[2] - b[1].row[2] || a[1].key.localeCompare(b[1].key));
  return hits.slice(0, limit).map((h) => h[1]);
}
let searchTimer = 0;
async function showFound() {
  const text = $("search").value;
  const found = $("found");
  if (text.trim().length < 2) { found.replaceChildren(); return; }
  if (!placeNames) { const li = document.createElement("li"); li.className = "hint"; li.textContent = t().searchLoading; found.replaceChildren(li); }
  const list = await loadNames();
  if (text !== $("search").value) return;
  const hits = findPlaces(list, text);
  const note = (message) => { const li = document.createElement("li"); li.className = "hint"; li.textContent = message; return li; };
  if (list.length === 0) { found.replaceChildren(note(t().searchFail)); return; }
  if (hits.length === 0) { found.replaceChildren(note(t().searchNone)); return; }
  found.replaceChildren(...hits.map((p) => {
    const li = document.createElement("li");
    const b = document.createElement("button");
    b.type = "button";
    const name = document.createElement("b"); name.textContent = p.row[0];
    const kind = document.createElement("span"); kind.textContent = placeKind(p.cc, p.row[2], p.row[1]);
    b.append(name, kind);
    b.addEventListener("click", () => pickPlace(p.cc, p.row[3], p.row[4]));
    li.append(b);
    return li;
  }));
}
$("search").addEventListener("input", () => { clearTimeout(searchTimer); searchTimer = setTimeout(showFound, 120); });
$("search").addEventListener("focus", () => { loadNames(); });
$("search").addEventListener("keydown", (e) => {
  if (e.key !== "Enter") return;
  e.preventDefault();
  $("found").querySelector("button")?.click();
});
function groupFor(cc, group) {
  const key = `${cc}/${group}`;
  placeGroups[key] ||= fetch(`data/places/${cc}/geom/${group}.json.gz`).then(async (r) => {
    if (!r.ok) throw new Error(t().errPlace);
    return JSON.parse(await gunzip(r));
  });
  placeGroups[key].catch(() => { delete placeGroups[key]; });
  return placeGroups[key];
}
async function pickPlace(cc, group, id) {
  errorBox.hidden = true;
  say(t().loadingPlace, true);
  try {
    const collection = await groupFor(cc, group);
    const feature = collection.features.find((f) => f.properties.id === id);
    if (!feature) throw new Error(t().errPlace);
    showPlace(cc, group, collection, feature);
    idle = true; status.dataset.busy = "false"; status.textContent = t().idle;
  } catch (e) {
    fail(e instanceof Error ? e.message : String(e));
  }
}
/** The picked place in the accent colour, its neighbours of the same kind as thin outlines to click. */
function showPlace(cc, group, collection, feature) {
  const props = feature.properties;
  const label = `${props.name} (${placeKind(cc, props.level, props.parent)})`;
  dropPlace();
  fileArea = JSON.stringify({ type: "Feature", properties: { name: label }, geometry: feature.geometry });
  picked = { cc, group, id: props.id };
  $("place").value = "custom";
  setBox(bounds(feature.geometry));
  boxLayer.setStyle({ opacity: 0 });
  $("box-text").textContent = label;
  $("search").value = props.name;
  $("found").replaceChildren();
  L.geoJSON(collection.features.filter((f) => f !== feature && f.properties.level === props.level), {
    style: { color: token("--color-muted"), weight: 1, fillOpacity: 0 },
    onEachFeature: (f, layer) => {
      layer.bindTooltip(f.properties.name, { sticky: true });
      layer.on("click", () => { if (!drawing) showPlace(cc, group, collection, f); });
    },
  }).addTo(placeLayer);
  L.geoJSON(feature, { style: { color: token("--color-accent"), weight: 2.5, fillOpacity: 0.06 }, interactive: false }).addTo(placeLayer);
}

// A point and a radius: no map app needed, and nothing leaves the page.
function readPoint(text) {
  const m = text.replace(/\u2212/g, "-").match(/(-?\d+(?:[.,]\d+)?)\D+?(-?\d+(?:[.,]\d+)?)/);
  if (!m) return null;
  const lat = Number(m[1].replace(",", ".")), lon = Number(m[2].replace(",", "."));
  return Math.abs(lat) <= 90 && Math.abs(lon) <= 180 ? [lat, lon] : null;
}
function usePoint() {
  const p = readPoint($("point").value);
  if (!p) { fail(t().errPoint); return; }
  const km = Number($("radius").value);
  const dLat = km / 111.32;
  const dLon = km / (111.32 * Math.max(0.05, Math.cos((p[0] * Math.PI) / 180)));
  dropPlace();
  $("place").value = "custom";
  setBox([p[1] - dLon, p[0] - dLat, p[1] + dLon, p[0] + dLat]);
}
$("point-go").addEventListener("click", usePoint);
$("point").addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); usePoint(); } });

// Drawing: press, drag, release.
let drawing = false;
let corner = null;
function setDrawing(on) {
  drawing = on;
  $("draw").setAttribute("aria-pressed", String(on));
  $("draw").textContent = on ? t().drawing : t().draw;
  $("map").classList.toggle("drawing", on);
  if (on) map.dragging.disable(); else map.dragging.enable();
}
$("draw").addEventListener("click", () => setDrawing(!drawing));
// Pointer events, so a finger or a pen draws as a mouse does.
const mapEl = $("map");
mapEl.addEventListener("pointerdown", (e) => {
  if (!drawing) return;
  e.preventDefault();
  try { mapEl.setPointerCapture(e.pointerId); } catch { /* the drag still works inside the map */ }
  corner = map.mouseEventToLatLng(e);
  boxLayer.setStyle({ opacity: 1 });
});
mapEl.addEventListener("pointermove", (e) => {
  if (drawing && corner) boxLayer.setBounds(L.latLngBounds(corner, map.mouseEventToLatLng(e)));
});
mapEl.addEventListener("pointercancel", () => {
  if (!drawing) return;
  corner = null;
  setDrawing(false);
  keepBox();
});
mapEl.addEventListener("pointerup", (e) => {
  if (!drawing || !corner) return;
  const b = L.latLngBounds(corner, map.mouseEventToLatLng(e));
  corner = null;
  setDrawing(false);
  if (b.getEast() - b.getWest() < 0.005 || b.getNorth() - b.getSouth() < 0.005) return keepBox();
  dropPlace();
  $("place").value = "custom";
  setBox([b.getWest(), b.getSouth(), b.getEast(), b.getNorth()], false);
});

/** The polygons of a KML file as GeoJSON text. */
function kmlToGeojson(text) {
  const doc = new DOMParser().parseFromString(text, "application/xml");
  const tags = (el, name) => [...el.getElementsByTagNameNS("*", name)];
  const ring = (el) => tags(el, "coordinates")[0].textContent.trim().split(/\s+/).map((c) => c.split(",").slice(0, 2).map(Number));
  const polygons = tags(doc, "Polygon")
    .filter((p) => tags(p, "outerBoundaryIs").length > 0)
    .map((p) => [ring(tags(p, "outerBoundaryIs")[0]), ...tags(p, "innerBoundaryIs").map(ring)]);
  if (polygons.length === 0) throw new Error(t().errKml);
  const name = tags(doc, "name")[0]?.textContent.trim();
  return JSON.stringify({ type: "Feature", properties: { name }, geometry: { type: "MultiPolygon", coordinates: polygons } });
}

$("area").addEventListener("change", async () => {
  const file = $("area").files[0];
  placeLayer.clearLayers(); picked = null;
  if (!file) { fileArea = null; return; }
  fileArea = await file.text();
  errorBox.hidden = true;
  if (fileArea.trimStart().startsWith("<")) {
    try { fileArea = kmlToGeojson(fileArea); } catch (e) { dropPlace(); return fail(e.message); }
  }
  try {
    const [w, s, e, n] = bounds(JSON.parse(fileArea));
    if (Number.isFinite(w)) { $("place").value = "custom"; setBox([w, s, e, n]); }
  } catch { /* the library reports a broken file when the report is made */ }
});

// ---------- burned-area maps ----------
// Each file the person picks, with the year read from its name; they can fix it.
let burnedMaps = [];
const yearOf = (name) => { const m = name.match(/(?:19|20)\d{2}/); return m ? Number(m[0]) : null; };
function listBurned() {
  $("burned-list").replaceChildren(...burnedMaps.map((m) => {
    const li = document.createElement("li");
    const label = document.createElement("span");
    label.textContent = m.file.name;
    const year = document.createElement("input");
    year.type = "number"; year.min = "1900"; year.max = "2200"; year.step = "1";
    year.value = m.year ?? ""; year.setAttribute("aria-label", `${t()["burned-year"]}: ${m.file.name}`);
    year.placeholder = t()["burned-year"];
    year.addEventListener("input", () => { m.year = year.value === "" ? null : Number(year.value); li.classList.remove("bad"); });
    const remove = document.createElement("button");
    remove.type = "button"; remove.textContent = t().remove; remove.className = "link";
    remove.addEventListener("click", () => { burnedMaps = burnedMaps.filter((x) => x !== m); listBurned(); });
    li.append(label, year, remove);
    m.li = li; m.input = year;
    return li;
  }));
}
const yearOk = (m) => Number.isInteger(m.year) && m.year >= 1900 && m.year <= 2200;
$("burned").addEventListener("change", () => {
  burnedMaps = [...$("burned").files].sort((a, b) => a.name.localeCompare(b.name)).map((file) => ({ file, year: yearOf(file.name) }));
  listBurned();
});

// ---------- data ----------
const indexes = {};
/** The tile index of a satellite, read once. */
function indexFor(name) {
  indexes[name] ||= fetch(SATELLITES[name].index).then((r) => (r.ok ? r.json() : null)).catch(() => null);
  return indexes[name];
}
function setRecord() {
  indexFor(satellite).then((index) => {
    if (index) { record = lang === "id" ? `${index.first_year} sampai ${index.last_year}` : `${index.first_year} to ${index.last_year}`; applyLanguage(); }
  });
}

/** West, south, east, north of every position in a GeoJSON value. */
function bounds(value, box = [Infinity, Infinity, -Infinity, -Infinity]) {
  if (Array.isArray(value)) {
    if (value.length >= 2 && typeof value[0] === "number" && typeof value[1] === "number") {
      box[0] = Math.min(box[0], value[0]); box[1] = Math.min(box[1], value[1]);
      box[2] = Math.max(box[2], value[0]); box[3] = Math.max(box[3], value[1]);
    } else value.forEach((v) => bounds(v, box));
  } else if (value && typeof value === "object") {
    for (const key of ["features", "geometry", "coordinates"]) if (key in value) bounds(value[key], box);
  }
  return box;
}

const tileName = (lat, lon) =>
  `${lat < 0 ? "S" : "N"}${String(Math.abs(lat)).padStart(2, "0")}_${lon < 0 ? "W" : "E"}${String(Math.abs(lon)).padStart(3, "0")}`;

function tilesFor(areaText, margin, index) {
  const [w, s, e, n] = bounds(JSON.parse(areaText));
  if (!Number.isFinite(w)) return [];
  const names = [];
  for (let lat = Math.floor(s - margin); lat <= Math.floor(n + margin); lat++) {
    for (let lon = Math.floor(w - margin); lon <= Math.floor(e + margin); lon++) {
      const name = tileName(lat, lon);
      if (name in index.tiles) names.push(name);
    }
  }
  return names;
}

async function gunzip(response) {
  return new Response(response.body.pipeThrough(new DecompressionStream("gzip"))).text();
}

function areaText() {
  if (fileArea) return fileArea;
  const [w, s, e, n] = getBox();
  if ([w, s, e, n].every((x) => !Number.isFinite(x) || x === 0)) throw new Error(t().errNoBox);
  if (![w, s, e, n].every(Number.isFinite) || w >= e || s >= n) throw new Error(t().errBox);
  const i = $("place").value;
  const name = i === "custom" ? `${w}, ${s}, ${e}, ${n}` : PLACES[Number(i)][lang];
  return JSON.stringify({
    type: "Feature",
    properties: { name },
    geometry: { type: "Polygon", coordinates: [[[w, s], [e, s], [e, n], [w, n], [w, s]]] },
  });
}

// ---------- output ----------
function say(text, busy = false) {
  idle = false;
  status.textContent = text;
  status.dataset.busy = String(busy);
}
function fail(message) {
  errorBox.textContent = message;
  errorBox.hidden = false;
  say(t().failed);
}
function cell(text, cls) {
  const td = document.createElement("td");
  td.textContent = text;
  if (cls) td.className = cls;
  return td;
}
function fill(tableId, rows) {
  $(tableId).tBodies[0].replaceChildren(
    ...rows.map((cells) => {
      const tr = document.createElement("tr");
      tr.append(...cells.map(([text, cls]) => cell(text, cls)));
      return tr;
    }),
  );
}
function figure(id, value, unit) {
  const el = $(id);
  el.textContent = value;
  if (unit) {
    const small = document.createElement("small");
    small.textContent = unit;
    el.append(small);
  }
}

const SVG = "http://www.w3.org/2000/svg";
function node(name, attrs, text) {
  const el = document.createElementNS(SVG, name);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  if (text !== undefined) el.textContent = text;
  return el;
}
function niceTop(x) {
  if (x <= 0) return 1;
  const p = 10 ** Math.floor(Math.log10(x));
  return [1, 2, 2.5, 5, 10].map((m) => m * p).find((v) => v >= x);
}

function drawChart(years, worstYear) {
  const W = 960, H = 300, left = 64, right = 12, top = 24, bottom = 32;
  const plotW = W - left - right, plotH = H - top - bottom;
  const max = niceTop(Math.max(...years.map((y) => y.footprint_ha)));
  const svg = node("svg", { viewBox: `0 0 ${W} ${H}` });
  for (let i = 0; i <= 4; i++) {
    const y = top + plotH - (plotH * i) / 4;
    svg.append(node("line", { class: "grid", x1: left, x2: W - right, y1: y, y2: y }));
    svg.append(node("text", { class: "axis", x: left - 8, y: y + 4, "text-anchor": "end" }, ha((max * i) / 4)));
  }
  const slot = plotW / years.length;
  const barW = Math.max(4, Math.min(40, slot - 2));
  const tip = $("tip");
  years.forEach((d, i) => {
    const x = left + slot * i + (slot - barW) / 2;
    const h = (plotH * d.footprint_ha) / max;
    svg.append(node("rect", {
      class: "bar" + (d.year === worstYear ? "" : " dim"),
      x, y: top + plotH - h, width: barW, height: Math.max(h, d.footprint_ha > 0 ? 1 : 0),
    }));
    if (years.length <= 16 || i % 2 === 0) {
      svg.append(node("text", { class: "tick", x: x + barW / 2, y: H - 10, "text-anchor": "middle" }, d.days_without_data > 0 ? `${d.year}*` : d.year));
    }
    if (d.year === worstYear) {
      svg.append(node("text", { class: "value", x: x + barW / 2, y: top + plotH - h - 6, "text-anchor": "middle" }, ha(d.footprint_ha)));
    }
    const hit = node("rect", { class: "hit", x: left + slot * i, y: top, width: slot, height: plotH, tabindex: 0 });
    const show = () => {
      tip.replaceChildren();
      const b = document.createElement("b");
      b.textContent = d.year;
      const s = document.createElement("span");
      s.textContent = ` ${ha(d.footprint_ha)} ha`;
      const gap = d.days_without_data > 0 ? `, ${t()["th-gap"].toLowerCase()}: ${d.days_without_data}` : "";
      tip.append(b, s, document.createTextNode(` (${pct(d.share_of_area)})${gap}`));
      tip.hidden = false;
      const box = $("chart").getBoundingClientRect();
      const centre = ((x + barW / 2) / W) * box.width;
      tip.style.left = Math.min(Math.max(8, centre - tip.offsetWidth / 2 + 16), box.width - tip.offsetWidth + 16) + "px";
      tip.style.top = "8px";
    };
    const hide = () => { tip.hidden = true; };
    hit.addEventListener("pointerenter", show);
    hit.addEventListener("pointerleave", hide);
    hit.addEventListener("focus", show);
    hit.addEventListener("blur", hide);
    svg.append(hit);
  });
  $("chart").replaceChildren(svg);
}

// Equal-area grid of the cells: x = R * lon, y = R * sin(lat), in steps of 375 m.
let cellYears = new Map();
let cellSeasons = 0;
const GRID_R = 6371007.181;
const GRID_M = 375;
function cellKey(lat, lon) {
  const x = Math.floor((GRID_R * lon * Math.PI) / 180 / GRID_M);
  const y = Math.floor((GRID_R * Math.sin((lat * Math.PI) / 180)) / GRID_M);
  return `${x},${y}`;
}
map.on("click", (e) => {
  if (drawing) return;
  const years = cellYears.get(cellKey(e.latlng.lat, e.latlng.lng));
  if (years === undefined) return;
  L.popup({ closeButton: false }).setLatLng(e.latlng).setContent(t()["square-hit"](years, cellSeasons)).openOn(map);
});

/** Cells on the map, brighter where more years had fire. */
function drawCells(cells, seasons) {
  cellLayer.clearLayers();
  $("legend").hidden = !cells || cells.cells.length === 0;
  if (!cells) return;
  const ramp = [1, 2, 3, 4, 5].map((i) => token(`--data-${i}`));
  // Not a spread: a large place has more squares than a call takes arguments.
  const max = cells.cells.reduce((m, c) => Math.max(m, c[2]), 1);
  const many = cells.cells.length > MAX_SQUARES;
  $("legend-many").hidden = !many;
  $("legend-many").textContent = many ? t().cellsMany(cells.cells.length.toLocaleString(lang)) : "";
  const R = 6371007.181;
  const dLon = (cells.cell_m / R) * (180 / Math.PI);
  for (const [lat, lon, years] of many ? [] : cells.cells) {
    const dLat = (cells.cell_m / (R * Math.cos((lat * Math.PI) / 180))) * (180 / Math.PI);
    const step = max === 1 ? 4 : Math.min(4, Math.floor(((years - 1) / (max - 1)) * 4.999));
    L.rectangle([[lat - dLat / 2, lon - dLon / 2], [lat + dLat / 2, lon + dLon / 2]], {
      stroke: false, fillColor: ramp[step], fillOpacity: 0.9, interactive: false,
    }).addTo(cellLayer);
  }
  $("legend-min").textContent = lang === "id" ? "1 tahun" : "1 year";
  $("legend-max").textContent = lang === "id" ? `${max} tahun (terbanyak)` : `${max} years (most)`;
  cellYears = new Map(cells.cells.map(([lat, lon, years]) => [cellKey(lat, lon), years]));
  cellSeasons = seasons;
  boxLayer.bringToFront();
}

function render(r, cells) {
  $("headline").textContent = t().headline(r, ha, pct(r.summary.worst_year_footprint_ha / r.area.area_ha));
  figure("f-area", ha(r.area.area_ha), "ha");
  figure("f-years", t().of(r.summary.years_with_fire, r.record.seasons));
  figure("f-mean", ha(r.summary.mean_annual_footprint_ha), "ha");
  if (r.summary.worst_year === null) figure("f-worst", t().none);
  else figure("f-worst", String(r.summary.worst_year), `${ha(r.summary.worst_year_footprint_ha)} ha`);

  drawChart(r.years, r.summary.worst_year);
  drawCells(cells, r.record.seasons);
  fill("t-years", r.years.map((y) => [
    [y.year], [y.detections.toLocaleString(lang), "num"], [y.events.toLocaleString(lang), "num"],
    [ha(y.footprint_ha), "num"],
    ...(r.burned ? [y.burned_ha == null ? [t().nomap, "num dim"] : [ha(y.burned_ha), "num"]] : []),
    [pct(y.share_of_area), "num"],
    [y.days_without_data == null ? "" : y.days_without_data > 0 ? `${y.days_without_data} *` : "0", "num"],
  ]));
  $("th-burned").hidden = !r.burned;
  const burnedText = [];
  if (r.burned && r.burned.footprint_to_burned != null) {
    const compared = r.years.filter((y) => y.burned_ha != null);
    const fp = compared.reduce((sum, y) => sum + y.footprint_ha, 0);
    const bu = compared.reduce((sum, y) => sum + y.burned_ha, 0);
    const of = compared.length < r.years.length ? ` (${compared.length}/${r.years.length})` : "";
    burnedText.push(t().burnedHint(compared.map((y) => y.year).join(", "), ha(fp), ha(bu), r.burned.footprint_to_burned.toLocaleString(lang, { maximumFractionDigits: 2 }), of));
  }
  burnedText.push(...lastBurnedNotes);
  $("burned-hint").textContent = burnedText.join(" ");
  $("burned-hint").hidden = burnedText.length === 0;
  const gapDays = r.years.reduce((sum, y) => sum + (y.days_without_data || 0), 0);
  $("gap-hint").hidden = gapDays === 0;
  $("often-hint").textContent = t()["often-hint"](r.record.seasons);
  const note = partialNote && partialNote.year === r.record.last_year ? t().partial(partialNote.year, partialNote.date) : "";
  $("partial-hint").textContent = note;
  $("partial-hint").hidden = note === "";
  // A period longer than the record would only repeat the worst year.
  fill("t-periods", r.return_periods.filter((p) => !p.beyond_record).map((p) => [
    [t().years(p.period)], [ha(p.footprint_ha), "num"],
  ]));
  const when = (iso) => iso.slice(0, 10);
  fill("t-events", r.largest_events.map((e) => [[when(e.first)], [when(e.last)], [ha(e.ha_in_area), "num"]]));
  const list = t().caveatList(r, gapDays);
  $("caveats").replaceChildren(...list.map((c) => {
    const li = document.createElement("li");
    li.textContent = c;
    return li;
  }));
  result.hidden = false;
}

const paint = () => new Promise((r) => setTimeout(r, 0));

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  errorBox.hidden = true;
  // Before anything is downloaded, and without clearing the result on screen.
  const noYear = burnedMaps.find((m) => !yearOk(m));
  if (noYear) {
    $("burned-box").open = true;
    noYear.li.classList.add("bad");
    noYear.input.focus();
    errorBox.textContent = t().errBurnedYear(noYear.file.name);
    errorBox.hidden = false;
    return;
  }
  const controls = form.querySelectorAll("input, button, select");
  controls.forEach((c) => { c.disabled = true; });
  try {
    await ready;
    const margin = Math.max(0, Number($("margin").value) || 0);
    const area = areaText();
    const files = [...$("csv").files].sort((a, b) => a.name.localeCompare(b.name));
    const options = { margin_deg: margin };
    let rows = 0;
    let builder;
    partialNote = null;
    if (files.length > 0) {
      builder = new AreaReportBuilder(area, JSON.stringify(options));
      for (const [i, file] of files.entries()) {
        say(t().reading(file.name, i + 1, files.length), true);
        await paint();
        rows += builder.addCsv(file.name, await file.text());
      }
    } else {
      let source = SATELLITES[satellite];
      let index = await indexFor(satellite);
      if (!index) throw new Error(t().errData);
      if (tilesFor(area, margin, index).length === 0) {
        for (const other of EXTRA[satellite] || []) {
          const i = await loadIndex(other.index);
          if (i && tilesFor(area, margin, i).length > 0) { source = other; index = i; break; }
        }
      }
      options.record = [index.first_year, index.last_year];
      if (index.last_day && index.last_day < `${index.last_year}-12-31`) {
        const when = new Date(`${index.last_day}T00:00:00Z`).toLocaleDateString(lang, { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });
        partialNote = { year: index.last_year, date: when };
      }
      if (index.data_gaps) options.data_gaps = index.data_gaps.map((g) => ({ first: g.first, last: g.last }));
      builder = new AreaReportBuilder(area, JSON.stringify(options));
      const names = tilesFor(area, margin, index);
      if (names.length > MAX_TILES) throw new Error(t().errLarge(names.length, MAX_TILES));
      if (names.length === 0) throw new Error(t().errNone);
      const megabytes = (names.reduce((sum, name) => sum + index.tiles[name].bytes, 0) / 1e6).toFixed(1);
      for (const [i, name] of names.entries()) {
        say(t().downloading(i + 1, names.length, megabytes), true);
        const response = await fetch(`${source.tiles}${name}.csv.gz`);
        if (!response.ok) throw new Error(t().errTile(name, response.status));
        rows += builder.addCsv(name, await gunzip(response));
      }
    }
    const burnedNotes = [];
    for (const m of burnedMaps) {
      say(t().reading(m.file.name, burnedMaps.indexOf(m) + 1, burnedMaps.length), true);
      await paint();
      const check = JSON.parse(builder.addBurnedMap(m.file.name, m.year, new Uint8Array(await m.file.arrayBuffer())));
      if (check.burned_pixels === 0 && check.other_values > 0) burnedNotes.push(t().burnedOther(m.file.name, check.other_values));
      else if (check.burned_pixels === 0) burnedNotes.push(t().burnedNone(m.file.name));
      else if (check.other_values > 0) burnedNotes.push(t().burnedSome(m.file.name, check.other_values));
    }
    say(t().linking, true);
    await paint();
    lastJson = builder.finish();
    lastCells = JSON.parse(builder.cells());
    builder.free();
    lastReport = JSON.parse(lastJson);
    lastBurnedNotes = burnedNotes;
    render(lastReport, lastCells);
    say(t().done(rows.toLocaleString(lang)));
    const [w, s, e, n] = lastReport.area.bbox;
    map.fitBounds([[s, w], [n, e]], { padding: [40, 40] });
  } catch (e) {
    result.hidden = true;
    cellLayer.clearLayers();
    $("legend").hidden = true;
    lastReport = null;
    fail(e instanceof Error ? e.message : String(e));
  } finally {
    controls.forEach((c) => { c.disabled = false; });
  }
});

$("download").addEventListener("click", () => {
  if (lastJson) save(JSON.stringify(JSON.parse(lastJson), null, 2) + "\n", "application/json", "report.json");
});
function save(text, type, name) {
  const url = URL.createObjectURL(new Blob([text], { type }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  URL.revokeObjectURL(url);
}

$("csv-out").addEventListener("click", () => {
  if (!lastReport) return;
  const lines = ["year,hotspots,hotspot_groups,ha_under_hotspots,share_of_place,days_without_data"];
  for (const y of lastReport.years) {
    lines.push([y.year, y.detections, y.events, y.footprint_ha, y.share_of_area, y.days_without_data ?? ""].join(","));
  }
  save(lines.join("\n") + "\n", "text/csv", "years.csv");
});
$("copy").addEventListener("click", async () => {
  remember();
  try {
    await navigator.clipboard.writeText(location.href);
    $("copy").textContent = t().copied;
    setTimeout(() => { $("copy").textContent = t().link; }, 2000);
  } catch { /* the address bar already holds the link */ }
});
$("share").addEventListener("click", async () => {
  if (!lastReport) return;
  remember();
  const r = lastReport;
  const headline = t().headline(r, ha, pct(r.summary.worst_year_footprint_ha / r.area.area_ha));
  try {
    await navigator.clipboard.writeText(t().shareText(headline, location.href));
    $("share").textContent = t().shared;
    setTimeout(() => { $("share").textContent = t().share; }, 2000);
  } catch { /* nothing to fall back to: the text is on the page */ }
});
$("print").addEventListener("click", () => window.print());

const linked = recall();
applyLanguage();
setRecord();
if (linked) { $("place").value = "custom"; setBox(linked); } else clearBox();
if (linkedPlace) pickPlace(linkedPlace.cc, linkedPlace.group, linkedPlace.id);
else if (linked) setMode("box");
