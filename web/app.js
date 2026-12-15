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
    other: "Bahasa Indonesia", source: "Source", title: "Where has it burned?",
    lead: "Pick a place in Indonesia. You get its fire record from satellite hotspots, {years}.",
    place: "Pick a place", custom: "The box I drew", draw: "Or draw a box on the map", drawing: "Drag on the map to draw the box",
    run: "Show the fire record", idle: "Nothing is uploaded. Only the data around the place is downloaded.",
    advanced: "More options", west: "West", south: "South", east: "East", north: "North",
    areafile: "Or an area file (GeoJSON polygon)", ownfiles: "Use my own FIRMS files instead of the online data",
    margin: "Margin around the area (degrees)", legend: "Years with fire",
    "f-area": "Size of the place", "f-years": "Years with fire", "f-mean": "Under hotspots a year, on average", "f-worst": "Worst year",
    chart: "Area under hotspots, year by year", "chart-hint": "Hectares covered by satellite hotspot detections. This is not the same as burned area.",
    "by-year": "Year by year", "th-year": "Year", "th-det": "Hotspots", "th-ev": "Fires", "th-ha": "Area (ha)", "th-share": "Share of the place",
    "how-often": "How often does a bad year come?", "th-once": "About once in", "th-atleast": "A year with at least (ha)", "th-note": "Note",
    largest: "Largest fires", "th-first": "First seen", "th-last": "Last seen", "th-inside": "Inside the place (ha)",
    caveats: "Before you use these numbers", contact: "Contact the author:", download: "Download report",
    foot: "Hotspot data: NASA FIRMS, VIIRS 375 m (S-NPP). Map: OpenStreetMap contributors. A research tool, not a warning system.",
    years: (n) => `${n} years`, of: (a, b) => `${a} of ${b}`, none: "none", beyond: "Longer than the record, so this is only the worst year seen",
    downloading: (i, n, mb) => `Downloading data ${i} of ${n} (${mb} MB in all)`, reading: (name, i, n) => `Reading ${name} (${i} of ${n})`,
    linking: "Grouping hotspots into fires", done: (rows) => `Done. ${rows} hotspot rows were read.`,
    failed: "That did not work. See the message below.",
    headline: (r, ha, pct) => r.summary.years_with_fire === 0
      ? `No fire was detected here in ${r.record.seasons} years of satellite record.`
      : `Fire was detected here in ${r.summary.years_with_fire} of ${r.record.seasons} years. The worst was ${r.summary.worst_year}: hotspots covered ${ha(r.summary.worst_year_footprint_ha)} ha, ${pct} of the place.`,
    errBox: "The box needs west smaller than east and south smaller than north.",
    errNone: "No hotspot was ever recorded around this place in the online data, which covers Indonesia only. Check the place.",
    errLarge: (n, max) => `This place is too large for the page (${n} data squares, the limit is ${max}). Pick a smaller place.`,
    errData: "The online data is not available here. Use your own files under More options.",
    errTile: (name, code) => `Could not download the data square ${name} (${code}).`,
    caveatList: null,
  },
  id: {
    other: "English", source: "Kode sumber", title: "Di mana saja yang pernah terbakar?",
    lead: "Pilih satu tempat di Indonesia. Anda mendapat riwayat kebakarannya dari titik api satelit, {years}.",
    place: "Pilih tempat", custom: "Kotak yang saya gambar", draw: "Atau gambar kotak di peta", drawing: "Seret di peta untuk menggambar kotak",
    run: "Tampilkan riwayat kebakaran", idle: "Tidak ada yang diunggah. Hanya data di sekitar tempat itu yang diunduh.",
    advanced: "Pilihan lain", west: "Barat", south: "Selatan", east: "Timur", north: "Utara",
    areafile: "Atau file area (poligon GeoJSON)", ownfiles: "Pakai file FIRMS saya sendiri, bukan data online",
    margin: "Jarak tambahan di sekitar area (derajat)", legend: "Jumlah tahun terbakar",
    "f-area": "Luas tempat", "f-years": "Tahun dengan api", "f-mean": "Terkena titik api per tahun, rata-rata", "f-worst": "Tahun terburuk",
    chart: "Luas yang terkena titik api, tahun demi tahun", "chart-hint": "Hektare yang tercakup deteksi titik api satelit. Ini tidak sama dengan luas terbakar.",
    "by-year": "Tahun demi tahun", "th-year": "Tahun", "th-det": "Titik api", "th-ev": "Kebakaran", "th-ha": "Luas (ha)", "th-share": "Porsi tempat",
    "how-often": "Seberapa sering tahun buruk datang?", "th-once": "Kira-kira sekali dalam", "th-atleast": "Setahun dengan paling sedikit (ha)", "th-note": "Catatan",
    largest: "Kebakaran terbesar", "th-first": "Pertama terlihat", "th-last": "Terakhir terlihat", "th-inside": "Di dalam tempat (ha)",
    caveats: "Sebelum memakai angka ini", contact: "Hubungi pembuat:", download: "Unduh laporan",
    foot: "Data titik api: NASA FIRMS, VIIRS 375 m (S-NPP). Peta: kontributor OpenStreetMap. Alat riset, bukan sistem peringatan.",
    years: (n) => `${n} tahun`, of: (a, b) => `${a} dari ${b}`, none: "tidak ada", beyond: "Lebih panjang dari rekor, jadi ini hanya tahun terburuk yang pernah terlihat",
    downloading: (i, n, mb) => `Mengunduh data ${i} dari ${n} (total ${mb} MB)`, reading: (name, i, n) => `Membaca ${name} (${i} dari ${n})`,
    linking: "Mengelompokkan titik api menjadi kebakaran", done: (rows) => `Selesai. ${rows} baris titik api dibaca.`,
    failed: "Tidak berhasil. Lihat pesan di bawah.",
    headline: (r, ha, pct) => r.summary.years_with_fire === 0
      ? `Tidak ada api yang terdeteksi di sini selama ${r.record.seasons} tahun rekor satelit.`
      : `Api terdeteksi di sini pada ${r.summary.years_with_fire} dari ${r.record.seasons} tahun. Yang terburuk ${r.summary.worst_year}: titik api mencakup ${ha(r.summary.worst_year_footprint_ha)} ha, ${pct} dari tempat ini.`,
    errBox: "Kotak harus punya barat lebih kecil dari timur dan selatan lebih kecil dari utara.",
    errNone: "Tidak pernah ada titik api tercatat di sekitar tempat ini dalam data online, yang hanya mencakup Indonesia. Periksa tempatnya.",
    errLarge: (n, max) => `Tempat ini terlalu besar untuk halaman ini (${n} petak data, batasnya ${max}). Pilih tempat yang lebih kecil.`,
    errData: "Data online tidak tersedia di sini. Pakai file sendiri di Pilihan lain.",
    errTile: (name, code) => `Petak data ${name} gagal diunduh (${code}).`,
    caveatList: [
      "Luas di sini adalah area yang tercakup deteksi titik api satelit. Ini bukan luas terbakar.",
      "Awan, asap, dan api gambut yang membara bisa menyembunyikan kebakaran dari satelit. Tahun tanpa deteksi bukan bukti tidak ada api.",
      "Rekor hanya {n} musim. Periode yang lebih panjang dari itu hanya menampilkan musim terburuk.",
      "Kebakaran dihitung pada tahun mulainya (UTC). Area dipotong menjadi petak 375 m, jadi luas tempat kecil bisa meleset sampai satu baris petak.",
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
let lang = (navigator.language || "en").toLowerCase().startsWith("id") ? "id" : "en";
let lastJson = null;
let lastReport = null;
let lastCells = null;
let record = "2012 to 2025";
let idle = true;
const t = () => TEXT[lang];

const ha = (x) => x.toLocaleString(lang, { maximumFractionDigits: x < 100 ? 1 : 0 });
const pct = (x) => (x > 0 && x < 0.0005 ? "<0.1%" : (100 * x).toLocaleString(lang, { maximumFractionDigits: 1 }) + "%");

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
  if ($("draw").getAttribute("aria-pressed") === "true") $("draw").textContent = t().drawing;
  if (lastReport) render(lastReport, lastCells);
}
$("lang").addEventListener("click", () => {
  lang = lang === "en" ? "id" : "en";
  applyLanguage();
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
let fileArea = null;

function getBox() {
  return ["west", "south", "east", "north"].map((id) => Number($(id).value));
}
function setBox([w, s, e, n], fly = true) {
  const r = (x) => Math.round(x * 1000) / 1000;
  $("west").value = r(w); $("south").value = r(s); $("east").value = r(e); $("north").value = r(n);
  boxLayer.setBounds([[s, w], [n, e]]);
  $("box-text").textContent = `${r(w)}, ${r(s)}, ${r(e)}, ${r(n)}`;
  if (fly) map.fitBounds([[s, w], [n, e]], { padding: [40, 40], maxZoom: 11 });
}
function fillPlaces() {
  const select = $("place");
  const current = select.value || "0";
  select.replaceChildren(
    ...PLACES.map((p, i) => new Option(p[lang], String(i))),
    new Option(t().custom, "custom"),
  );
  select.value = current;
}
$("place").addEventListener("change", () => {
  const i = $("place").value;
  if (i !== "custom") { fileArea = null; $("area").value = ""; setBox(PLACES[Number(i)].box); }
});
for (const id of ["west", "south", "east", "north"]) {
  $(id).addEventListener("change", () => {
    const b = getBox();
    if (b.every(Number.isFinite) && b[0] < b[2] && b[1] < b[3]) { $("place").value = "custom"; setBox(b); }
  });
}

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
map.on("mousedown", (e) => { if (drawing) corner = e.latlng; });
map.on("mousemove", (e) => {
  if (drawing && corner) boxLayer.setBounds(L.latLngBounds(corner, e.latlng));
});
map.on("mouseup", (e) => {
  if (!drawing || !corner) return;
  const b = L.latLngBounds(corner, e.latlng);
  corner = null;
  setDrawing(false);
  if (b.getEast() - b.getWest() < 0.005 || b.getNorth() - b.getSouth() < 0.005) return setBox(getBox(), false);
  fileArea = null; $("area").value = "";
  $("place").value = "custom";
  setBox([b.getWest(), b.getSouth(), b.getEast(), b.getNorth()], false);
});

$("area").addEventListener("change", async () => {
  const file = $("area").files[0];
  if (!file) { fileArea = null; return; }
  fileArea = await file.text();
  try {
    const [w, s, e, n] = bounds(JSON.parse(fileArea));
    if (Number.isFinite(w)) { $("place").value = "custom"; setBox([w, s, e, n]); }
  } catch { /* the library reports a broken file when the report is made */ }
});

// ---------- data ----------
const indexReady = fetch("data/index.json").then((r) => (r.ok ? r.json() : null)).catch(() => null);
indexReady.then((index) => {
  if (index) { record = lang === "id" ? `${index.first_year} sampai ${index.last_year}` : `${index.first_year} to ${index.last_year}`; applyLanguage(); }
});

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
      svg.append(node("text", { class: "tick", x: x + barW / 2, y: H - 10, "text-anchor": "middle" }, d.year));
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
      tip.append(b, s, document.createTextNode(` (${pct(d.share_of_area)})`));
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

/** Cells on the map, brighter where more years had fire. */
function drawCells(cells, seasons) {
  cellLayer.clearLayers();
  $("legend").hidden = !cells || cells.cells.length === 0;
  if (!cells) return;
  const ramp = [1, 2, 3, 4, 5].map((i) => token(`--data-${i}`));
  const max = Math.max(1, ...cells.cells.map((c) => c[2]));
  const R = 6371007.181;
  const dLon = (cells.cell_m / R) * (180 / Math.PI);
  for (const [lat, lon, years] of cells.cells) {
    const dLat = (cells.cell_m / (R * Math.cos((lat * Math.PI) / 180))) * (180 / Math.PI);
    const step = max === 1 ? 4 : Math.min(4, Math.floor(((years - 1) / (max - 1)) * 4.999));
    L.rectangle([[lat - dLat / 2, lon - dLon / 2], [lat + dLat / 2, lon + dLon / 2]], {
      stroke: false, fillColor: ramp[step], fillOpacity: 0.9, interactive: false,
    }).addTo(cellLayer);
  }
  $("legend-max").textContent = `1 – ${t().of(max, seasons)}`;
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
    [ha(y.footprint_ha), "num"], [pct(y.share_of_area), "num"],
  ]));
  fill("t-periods", r.return_periods.map((p) => [
    [t().years(p.period)], [ha(p.footprint_ha), "num"], [p.beyond_record ? t().beyond : "", "note"],
  ]));
  const when = (iso) => iso.slice(0, 10);
  fill("t-events", r.largest_events.map((e) => [[when(e.first)], [when(e.last)], [ha(e.ha_in_area), "num"]]));
  const list = t().caveatList ? t().caveatList.map((c) => c.replace("{n}", r.record.seasons)) : r.caveats;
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
    if (files.length > 0) {
      builder = new AreaReportBuilder(area, JSON.stringify(options));
      for (const [i, file] of files.entries()) {
        say(t().reading(file.name, i + 1, files.length), true);
        await paint();
        rows += builder.addCsv(file.name, await file.text());
      }
    } else {
      const index = await indexReady;
      if (!index) throw new Error(t().errData);
      options.record = [index.first_year, index.last_year];
      builder = new AreaReportBuilder(area, JSON.stringify(options));
      const names = tilesFor(area, margin, index);
      if (names.length > MAX_TILES) throw new Error(t().errLarge(names.length, MAX_TILES));
      if (names.length === 0) throw new Error(t().errNone);
      const megabytes = (names.reduce((sum, name) => sum + index.tiles[name].bytes, 0) / 1e6).toFixed(1);
      for (const [i, name] of names.entries()) {
        say(t().downloading(i + 1, names.length, megabytes), true);
        const response = await fetch(`data/tiles/${name}.csv.gz`);
        if (!response.ok) throw new Error(t().errTile(name, response.status));
        rows += builder.addCsv(name, await gunzip(response));
      }
    }
    say(t().linking, true);
    await paint();
    lastJson = builder.finish();
    lastCells = JSON.parse(builder.cells());
    builder.free();
    lastReport = JSON.parse(lastJson);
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
  if (!lastJson) return;
  const url = URL.createObjectURL(new Blob([JSON.stringify(JSON.parse(lastJson), null, 2) + "\n"], { type: "application/json" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = "report.json";
  a.click();
  URL.revokeObjectURL(url);
});

applyLanguage();
setBox(PLACES[0].box);
