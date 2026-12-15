import init, { AreaReportBuilder } from "./pkg/karhutla_wasm.js";

const $ = (id) => document.getElementById(id);
const form = $("form");
const status = $("status");
const errorBox = $("error");
const result = $("result");
const download = $("download");
const ready = init();
let lastJson = null;

const ha = (x) => x.toLocaleString("en", { maximumFractionDigits: x < 100 ? 1 : 0 });
const pct = (x) => (x > 0 && x < 0.0005 ? "<0.1%" : (100 * x).toLocaleString("en", { maximumFractionDigits: 1 }) + "%");

function say(text, busy = false) {
  status.textContent = text;
  status.dataset.busy = String(busy);
}

function fail(message) {
  errorBox.textContent = message;
  errorBox.hidden = false;
  say("The report was not made. Fix the input and try again.");
}

function cell(text, cls) {
  const td = document.createElement("td");
  td.textContent = text;
  if (cls) td.className = cls;
  return td;
}

function fill(tableId, rows) {
  const body = $(tableId).tBodies[0];
  body.replaceChildren(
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

/** A round number at or above x, for the top of the axis. */
function niceTop(x) {
  if (x <= 0) return 1;
  const p = 10 ** Math.floor(Math.log10(x));
  return [1, 2, 2.5, 5, 10].map((m) => m * p).find((v) => v >= x);
}

function drawChart(years, worstYear) {
  const W = 960, H = 320, left = 64, right = 12, top = 24, bottom = 32;
  const plotW = W - left - right, plotH = H - top - bottom;
  const max = niceTop(Math.max(...years.map((y) => y.footprint_ha)));
  const svg = node("svg", { viewBox: `0 0 ${W} ${H}` });
  for (let i = 0; i <= 4; i++) {
    const v = (max * i) / 4;
    const y = top + plotH - (plotH * i) / 4;
    svg.append(node("line", { class: "grid", x1: left, x2: W - right, y1: y, y2: y }));
    svg.append(node("text", { class: "axis", x: left - 8, y: y + 4, "text-anchor": "end" }, ha(v)));
  }
  const slot = plotW / years.length;
  const barW = Math.max(4, Math.min(40, slot - 2));
  const everyOther = years.length > 16;
  const tip = $("tip");
  years.forEach((d, i) => {
    const x = left + slot * i + (slot - barW) / 2;
    const h = (plotH * d.footprint_ha) / max;
    const bar = node("rect", {
      class: "bar" + (d.year === worstYear ? "" : " dim"),
      x, y: top + plotH - h, width: barW, height: Math.max(h, d.footprint_ha > 0 ? 1 : 0),
    });
    svg.append(bar);
    if (!everyOther || i % 2 === 0) {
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
      tip.append(b, s, document.createTextNode(`, ${pct(d.share_of_area)} of the area, ${d.events} events`));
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

function render(r) {
  figure("f-area", ha(r.area.area_ha), "ha");
  figure("f-years", `${r.summary.years_with_fire} of ${r.record.seasons}`);
  figure("f-mean", ha(r.summary.mean_annual_footprint_ha), "ha");
  if (r.summary.worst_year === null) figure("f-worst", "none");
  else figure("f-worst", String(r.summary.worst_year), `${ha(r.summary.worst_year_footprint_ha)} ha`);

  drawChart(r.years, r.summary.worst_year);
  fill("t-years", r.years.map((y) => [
    [y.year], [y.detections.toLocaleString("en"), "num"], [y.events.toLocaleString("en"), "num"],
    [ha(y.footprint_ha), "num"], [pct(y.share_of_area), "num"],
  ]));
  fill("t-periods", r.return_periods.map((p) => [
    [`${p.period} years`], [ha(p.footprint_ha), "num"], [ha(p.largest_event_ha), "num"],
    [p.beyond_record ? "Longer than the record: worst season shown" : "", "note"],
  ]));
  fill("t-events", r.largest_events.map((e) => [
    [e.first.replace("T", " ").replace("Z", "")], [e.last.replace("T", " ").replace("Z", "")],
    [ha(e.ha_in_area), "num"], [ha(e.footprint_ha), "num"],
  ]));
  $("caveats").replaceChildren(...r.caveats.map((c) => {
    const li = document.createElement("li");
    li.textContent = c;
    return li;
  }));
  result.hidden = false;
}

const MAX_TILES = 60;
const indexReady = fetch("data/index.json").then((r) => (r.ok ? r.json() : null)).catch(() => null);
indexReady.then((index) => {
  if (index) $("span-years").textContent = `${index.first_year} to ${index.last_year}`;
  else {
    // No online data next to this page: own files only.
    document.querySelector('input[name="data-kind"][value="files"]').checked = true;
    document.querySelector('input[name="data-kind"][value="online"]').disabled = true;
    showChoice();
  }
});

const picked = (name) => document.querySelector(`input[name="${name}"]:checked`).value;
function showChoice() {
  $("area-box").hidden = picked("area-kind") !== "box";
  $("area-file").hidden = picked("area-kind") !== "file";
  const own = picked("data-kind") === "files";
  $("data-files").hidden = !own;
  $("data-hint").textContent = own
    ? "FIRMS VIIRS 375 m CSV, S-NPP, one file per year. Whole years give a correct record. No file leaves your computer."
    : "Only the squares around the area are downloaded, a few megabytes. The report is computed in this page.";
}
document.querySelectorAll('input[type="radio"]').forEach((r) => r.addEventListener("change", showChoice));

/** The area as GeoJSON text, from the box or the file. */
async function readArea() {
  if (picked("area-kind") === "file") {
    const file = $("area").files[0];
    if (!file) throw new Error("Choose a GeoJSON file for the area, or use a box.");
    return file.text();
  }
  const [w, s, e, n] = ["west", "south", "east", "north"].map((id) => Number($(id).value));
  if (![w, s, e, n].every(Number.isFinite) || w >= e || s >= n) {
    throw new Error("The box needs west smaller than east and south smaller than north, in degrees.");
  }
  return JSON.stringify({
    type: "Feature",
    properties: { name: `Box ${w}, ${s} to ${e}, ${n}` },
    geometry: { type: "Polygon", coordinates: [[[w, s], [e, s], [e, n], [w, n], [w, s]]] },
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

/** Names of the one-degree squares that the area and its margin touch. */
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

const paint = () => new Promise((r) => setTimeout(r, 0));

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  errorBox.hidden = true;
  const margin = Number($("margin").value);
  if (!Number.isFinite(margin) || margin < 0) return fail("The margin must be zero or more degrees.");
  const controls = form.querySelectorAll("input, button");
  const wasDisabled = [...controls].map((c) => c.disabled);
  controls.forEach((c) => { c.disabled = true; });
  try {
    await ready;
    const area = await readArea();
    const own = picked("data-kind") === "files";
    const options = { margin_deg: margin };
    let rows = 0, sources = 0, what = "";
    let builder;
    if (own) {
      const files = [...$("csv").files].sort((a, b) => a.name.localeCompare(b.name));
      if (files.length === 0) throw new Error("Choose at least one FIRMS hotspot CSV file.");
      builder = new AreaReportBuilder(area, JSON.stringify(options));
      for (const [i, file] of files.entries()) {
        say(`Reading ${file.name} (${i + 1} of ${files.length})`, true);
        await paint();
        rows += builder.addCsv(file.name, await file.text());
      }
      sources = files.length;
      what = "files";
    } else {
      const index = await indexReady;
      if (!index) throw new Error("The online data is not available here. Use your own files.");
      options.record = [index.first_year, index.last_year];
      builder = new AreaReportBuilder(area, JSON.stringify(options));
      const names = tilesFor(area, margin, index);
      if (names.length > MAX_TILES) {
        throw new Error(`The area touches ${names.length} squares of data; this page takes up to ${MAX_TILES}. Use a smaller area, or the command line for a large one.`);
      }
      if (names.length === 0) {
        throw new Error("No hotspot was ever recorded around this area in the online data, which covers Indonesia only. Check the coordinates.");
      }
      const megabytes = names.reduce((sum, name) => sum + index.tiles[name].bytes, 0) / 1e6;
      for (const [i, name] of names.entries()) {
        say(`Downloading data ${i + 1} of ${names.length} (${megabytes.toFixed(1)} MB in all)`, true);
        const response = await fetch(`data/tiles/${name}.csv.gz`);
        if (!response.ok) throw new Error(`Could not download the data square ${name} (${response.status}).`);
        rows += builder.addCsv(name, await gunzip(response));
      }
      sources = names.length;
      what = "data squares";
    }
    say("Linking detections into events", true);
    await paint();
    lastJson = builder.finish();
    builder.free();
    const report = JSON.parse(lastJson);
    render(report);
    download.hidden = false;
    say(`Report for ${report.area.name ?? "the area"}: ${rows.toLocaleString("en")} rows read from ${sources} ${what}, ${report.run.rows_near_area.toLocaleString("en")} near the area.`);
  } catch (e) {
    result.hidden = true;
    download.hidden = true;
    fail(e instanceof Error ? e.message : String(e));
  } finally {
    controls.forEach((c, i) => { c.disabled = wasDisabled[i]; });
  }
});

download.addEventListener("click", () => {
  if (!lastJson) return;
  const url = URL.createObjectURL(new Blob([JSON.stringify(JSON.parse(lastJson), null, 2) + "\n"], { type: "application/json" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = "report.json";
  a.click();
  URL.revokeObjectURL(url);
});
