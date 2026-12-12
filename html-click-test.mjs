// node html-click-test.mjs [PAGE.html]  (a page made by `glisk html --page` for library/option-preview)
// Runs the page's own script against a minimal fake DOM, clicks Roomy then Compact, and checks
// the page bound again each time. Without PAGE it makes the page with target/debug/glisk (after
// `cargo build`), else with `glisk` on PATH.
import { existsSync, readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
const here = (p) => fileURLToPath(new URL(p, import.meta.url));
const glisk = existsSync(here("./target/debug/glisk")) ? here("./target/debug/glisk") : "glisk";
const page = process.argv[2]
  ? readFileSync(process.argv[2], "utf8")
  : execFileSync(glisk, ["html", here("./library/option-preview.glisk"), here("./library/option-preview.json"), "--page"], { encoding: "utf8" });
const json = page.match(/<script type="application\/json">([\s\S]*?)<\/script>/)[1];
const code = page.match(/<script>([\s\S]*?)<\/script>/)[1];
const bodyHtml = page.match(/<\/style><div>([\s\S]*?)<\/div><script/)[1];
const body = { innerHTML: bodyHtml, querySelectorAll: () => [], querySelector: () => null };
const clicks = [];
const root = {
  firstElementChild: { nextElementSibling: body },
  querySelector: () => ({ textContent: json }),
  addEventListener: (t, h) => t === "click" && clicks.push(h),
  contains: () => true,
  querySelectorAll: () => [],
  dispatchEvent: () => true,
};
// a detached element, for what the script makes once (drag marks, measuring boxes)
const el = () => ({ style: {}, dataset: {}, classList: { add() {}, remove() {}, toggle() {} }, setAttribute() {}, append() {}, appendChild() {}, remove() {}, querySelector: () => null, querySelectorAll: () => [] });
globalThis.document = { currentScript: { parentElement: root }, addEventListener: () => {}, createElement: el, createElementNS: el, body: el() };
globalThis.ResizeObserver = class { observe() {} unobserve() {} disconnect() {} };
globalThis.atob = (s) => Buffer.from(s, "base64").toString("binary");
eval(code);
// the button with this label, as an element: its data-* attributes as its dataset
const pick = (html, label) => {
  const m = [...html.matchAll(/<button([^>]*)>([^<]*)</g)].find((x) => x[2] === label);
  if (!m) throw new Error(`no button ${label}`);
  const dataset = {};
  for (const [, k, v] of m[1].matchAll(/data-([a-z-]+)="([^"]*)"/g)) dataset[k.replace(/-(.)/g, (_, c) => c.toUpperCase())] = v.replace(/&quot;/g, '"').replace(/&amp;/g, "&");
  const b = { dataset, tagName: "BUTTON", classList: { contains: () => false } };
  b.closest = (sel) => (/\[data-(s|set)\]/.test(sel) ? b : null);
  return b;
};
// a click on the button: each click listener of the page gets it
const click = async (label) => {
  const target = pick(body.innerHTML, label);
  for (const h of clicks) await h({ target, detail: 1, preventDefault() {}, stopImmediatePropagation() {} });
};
const on = (label) => new RegExp(`class="on"[^>]*>${label}<`).test(body.innerHTML);
const shown = () => body.innerHTML.match(/<span[^>]*>([^<]*)<\/span>/)[1];
const before = shown();
const t0 = performance.now();
await click("Roomy");
console.log("after Roomy:", on("Roomy"), shown(), `${(performance.now() - t0).toFixed(1)} ms (first click loads the module)`);
if (!on("Roomy") || on("Compact") || shown() === before) throw new Error("the click on Roomy did not bind the page again");
const t1 = performance.now();
await click("Compact");
console.log("after Compact:", on("Compact"), shown(), `${(performance.now() - t1).toFixed(1)} ms`);
if (!on("Compact") || on("Roomy") || shown() !== before) throw new Error("the click on Compact did not bind the page again");
console.log("html click: ok");
