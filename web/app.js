import init, { AreaReportBuilder } from "./pkg/karhutla_wasm.js";

const EXAMPLE_AREA = JSON.stringify({
  type: "Feature",
  properties: { name: "Example block, Central Kalimantan" },
  geometry: {
    type: "Polygon",
    coordinates: [[[113.9, -2.7], [114.4, -2.7], [114.4, -2.2], [113.9, -2.2], [113.9, -2.7]]],
  },
});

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

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  errorBox.hidden = true;
  const files = [...$("csv").files].sort((a, b) => a.name.localeCompare(b.name));
  if (files.length === 0) return fail("Choose at least one FIRMS hotspot CSV file.");
  const margin = Number($("margin").value);
  if (!Number.isFinite(margin) || margin < 0) return fail("The margin must be zero or more degrees.");
  const controls = form.querySelectorAll("input, button");
  controls.forEach((c) => { c.disabled = true; });
  try {
    await ready;
    const areaFile = $("area").files[0];
    const area = areaFile ? await areaFile.text() : EXAMPLE_AREA;
    const builder = new AreaReportBuilder(area, JSON.stringify({ margin_deg: margin }));
    let rows = 0;
    for (const [i, file] of files.entries()) {
      say(`Reading ${file.name} (${i + 1} of ${files.length})`, true);
      // Let the page paint the line above before the heavy work.
      await new Promise((r) => setTimeout(r, 0));
      rows += builder.addCsv(file.name, await file.text());
    }
    say("Linking detections into events", true);
    await new Promise((r) => setTimeout(r, 0));
    lastJson = builder.finish();
    builder.free();
    const report = JSON.parse(lastJson);
    render(report);
    download.hidden = false;
    say(`Report for ${report.area.name ?? "the area"}: ${rows.toLocaleString("en")} rows read from ${files.length} files, ${report.run.rows_near_area.toLocaleString("en")} near the area.`);
  } catch (e) {
    fail(e instanceof Error ? e.message : String(e));
  } finally {
    controls.forEach((c) => { c.disabled = false; });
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
