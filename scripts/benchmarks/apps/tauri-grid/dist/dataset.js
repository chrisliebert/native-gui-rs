// Same dataset as scripts/benchmarks/apps/grid_dataset.rs (B-1640): row i is
// computed from i alone with the same 32-bit integer hash, via Math.imul.
"use strict";
const GRID_COLUMNS = ["ID", "Name", "City", "Department", "Joined", "Score", "Active", "Balance"];
const FIRST = ["Ava", "Ben", "Chloe", "Dan", "Ella", "Finn", "Grace", "Hugo", "Ivy", "Jack", "Kira", "Leo", "Maya", "Noah", "Olive", "Pete"];
const LAST = ["Adams", "Baker", "Clark", "Diaz", "Evans", "Fox", "Gray", "Hill", "Ito", "Jones", "King", "Lee", "Moore", "Ng", "Owens", "Park"];
const CITIES = ["Seattle", "Portland", "Denver", "Austin", "Boston", "Chicago", "Miami", "Phoenix", "Atlanta", "Dallas", "Detroit", "Oakland"];
const DEPTS = ["Sales", "Support", "Finance", "Design", "Research", "Legal", "Ops", "Marketing"];

function mix32(x) {
  x = x >>> 0;
  x ^= x >>> 16;
  x = Math.imul(x, 0x7feb352d) >>> 0;
  x ^= x >>> 15;
  x = Math.imul(x, 0x846ca68b) >>> 0;
  x ^= x >>> 16;
  return x >>> 0;
}
function h(row, k) { return mix32((Math.imul(row, 8) + k) >>> 0); }
function pad2(v) { return v < 10 ? "0" + v : String(v); }
function thousands(v) {
  const parts = [];
  for (;;) {
    if (v < 1000) { parts.push(String(v)); break; }
    parts.push(String(v % 1000).padStart(3, "0"));
    v = Math.floor(v / 1000);
  }
  return parts.reverse().join(",");
}
function gridRow(i) {
  const joined = h(i, 4);
  const score = h(i, 5) % 1001;
  const cents = h(i, 7) % 10000000;
  return [
    String(i + 1),
    FIRST[h(i, 1) % 16] + " " + LAST[h(i, 2) % 16],
    CITIES[h(i, 3) % 12],
    DEPTS[h(i, 6) % 8],
    (2015 + joined % 10) + "-" + pad2(1 + Math.floor(joined / 10) % 12) + "-" + pad2(1 + Math.floor(joined / 120) % 28),
    Math.floor(score / 10) + "." + (score % 10),
    h(i, 0) % 3 === 0 ? "No" : "Yes",
    "$" + thousands(Math.floor(cents / 100)) + "." + pad2(cents % 100),
  ];
}
function gridRows(n) { const out = new Array(n); for (let i = 0; i < n; i++) out[i] = gridRow(i); return out; }
function datasetDigest(rows) {
  const enc = new TextEncoder();
  let hash = 0x811c9dc5;
  for (const r of rows) for (const cell of r) {
    for (const b of enc.encode(cell)) { hash ^= b; hash = Math.imul(hash, 0x01000193) >>> 0; }
    hash ^= 0x1f; hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return hash.toString(16).padStart(8, "0");
}
if (typeof module !== "undefined") module.exports = { gridRows, datasetDigest };
