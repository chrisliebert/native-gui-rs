#!/usr/bin/env node
// Runtime smoke for docs/webview-tax-calculator.html (BIZ-002, B-193).
//
// Loads the page's embedded script under a minimal DOM stub — faithful enough
// for the page's getElementById/createElement/appendChild/textContent usage —
// and asserts that the table renders, the custom-renderer toggle recomputes,
// and the fleet math holds. Run from the repository root:
//
//   node scripts/webview_tax_calculator_smoke.mjs
import { readFileSync } from "node:fs";

const page = readFileSync("docs/webview-tax-calculator.html", "utf8");
const js = page.match(/<script>([\s\S]*?)<\/script>/)[1];

const store = new Map();
function el(tag = "div") {
  let text = "";
  return {
    tag, children: [], className: "", value: "1", checked: false, max: "5000", listeners: {},
    get textContent() { return text; },
    set textContent(v) { text = v; this.children.length = 0; },
    appendChild(c) { this.children.push(c); return c; },
    addEventListener(name, fn) { this.listeners[name] = fn; },
  };
}
const tbody = el("tbody");
globalThis.document = {
  getElementById(id) { if (!store.has(id)) store.set(id, el()); return store.get(id); },
  querySelector(sel) { return sel.includes("tbody") ? tbody : el(); },
  createElement(tag) { return el(tag); },
  createTextNode(text) { return { textContent: text }; },
};

await import("data:text/javascript;base64," + Buffer.from(
  js + "\n;globalThis.__t = { FRAMEWORKS, fmtMib, render, visible };"
).toString("base64"));

const t = globalThis.__t;
const assert = (cond, msg) => { if (!cond) { console.error("FAIL:", msg); process.exit(1); } };

assert(t.FRAMEWORKS.length === 5, "five framework rows");
assert(t.fmtMib(16.84) === "16.84 MiB", "byte formatting < 100");
assert(t.fmtMib(143) === "143 MiB", "byte formatting >= 100");
assert(t.fmtMib(2048) === "2.00 GiB", "GiB promotion");
assert(t.visible().length === 3, "custom renderers hidden by default");
assert(tbody.children.length === 3, "table renders 3 rows by default");
assert(store.get("cards").children.length === 2, "cards exclude the baseline");

store.get("customs").checked = true;
store.get("customs").listeners["change"]();
assert(tbody.children.length === 5, "toggle re-renders 5 rows");
assert(store.get("cards").children.length === 4, "cards recompute after toggle");
assert(store.get("fleet-col").textContent.includes("instance(s)"), "fleet header updates");

store.get("instances-num").value = "10";
store.get("instances-num").listeners["input"]();
assert(store.get("fleet-summary").textContent.includes("10 instances"), "summary reflects the count");
const cards = store.get("cards").children;
assert(cards[2].children[0].textContent.includes("iced"), "card order is stable");
assert(cards[2].children[1].textContent === "1.27 GiB RAM", "iced 10x fleet RAM");
assert(cards[3].children[1].textContent === "1.40 GiB RAM", "electron 10x fleet RAM");
assert(cards[3].children[cards[3].children.length - 1].textContent.includes("estimate"),
  "estimate rows stay flagged");

console.log("webview-tax-calculator smoke PASS (render, toggle, fleet math, estimate flags)");
