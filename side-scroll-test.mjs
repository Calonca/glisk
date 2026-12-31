// node side-scroll-test.mjs: what scrolls sideways in a list's row (a table, a code block) leaves an
// up and down wheel to the list (mod/render.js). render.js is loaded with elements that note their
// style calls.
import { readFileSync, writeFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import assert from "node:assert/strict";

const dir = mkdtempSync(join(tmpdir(), "glisk-side-"));
// an element: every method notes its arguments and gives the element back
globalThis.element = () => {
  const e = { calls: {} };
  const p = new Proxy(e, { get: (o, k) => (k in o ? o[k] : (...a) => ((o.calls[k] ??= []).push(a), p)) });
  return p;
};
const src = readFileSync(new URL("./mod/render.js", import.meta.url), "utf8")
  .replace(/^import .* from "gpui-kit";$/m, "const div = globalThis.element, image = div, svg = div, PathBuilder = class {}, View = class {};")
  .replace(/^import .* from "gpui-base";$/m, "const v_flex = globalThis.element, h_flex = v_flex, Scrollbar = { vertical: v_flex, horizontal: v_flex }, v_virtual_list = (_id, _count, _sizes, _key, build) => ((globalThis.build = build), v_flex()), InputState = class {}, Input = v_flex, TextareaState = class {}, Textarea = v_flex, Popup = v_flex;")
  .replace(/^import .* from "herdr";$/m, 'const theme = () => new Proxy({}, { get: () => "#808080" }), settings = () => ({}), fonts = () => [];')
  .replace(/^(import|export) .* from "\.\/diff_view\.js";$/gm, (_, k) => (k === "import" ? "const findDiff = () => null;" : ""))
  .replace(/from "\.\/rt\.js"/, `from ${JSON.stringify(new URL("./mod/rt.js", import.meta.url).href)}`);
writeFileSync(join(dir, "render.mjs"), src);
const { renderTree } = await import(join(dir, "render.mjs"));

// every element drawn in `e`
const all = (e) => (e?.calls ? [e, ...[...(e.calls.children ?? []), ...(e.calls.child ?? [])].flat(3).flatMap(all)] : []);

const code = { k: "row", id: "code", gap: 0, scrolls: true, kids: [{ k: "text", id: "t", text: "a long line" }] };
const list = { k: "list", id: "l", h: 100, rowh: 18, kids: [{ k: "item", id: "i", kids: [code] }] };
renderTree({ k: "column", id: "root", kids: [list] }, { form: {}, room: true });
const row = globalThis.build({ start: 0, end: 1 });
const area = [row].flat(2).flatMap(all).find((e) => e.calls.id?.[0][0] === "code-x");
assert.ok(area, "the sideways area was not found in the drawn row");
// gpui moves an area of the x axis alone by an up and down wheel too
assert.ok(area.calls.overflow_scroll && !area.calls.overflow_x_scroll);

console.log("side scroll: ok");
