// node list-room-test.mjs: a list with a `height` larger than the room its column leaves shrinks to
// that room in a form with a height of its own (mod/render.js); past the pane's edge its last rows
// could not be scrolled to. render.js is loaded with elements that note their style calls.
import { readFileSync, writeFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import assert from "node:assert/strict";

const dir = mkdtempSync(join(tmpdir(), "glisk-room-"));
// an element: every method notes its arguments and gives the element back
globalThis.element = () => {
  const e = { calls: {} };
  const p = new Proxy(e, { get: (o, k) => (k in o ? o[k] : (...a) => ((o.calls[k] ??= []).push(a), p)) });
  return p;
};
const src = readFileSync(new URL("./mod/render.js", import.meta.url), "utf8")
  .replace(/^import .* from "gpui-kit";$/m, "const div = globalThis.element, image = div, svg = div, PathBuilder = class {}, View = class {};")
  .replace(/^import .* from "gpui-base";$/m, "const v_flex = globalThis.element, h_flex = v_flex, Scrollbar = { vertical: v_flex }, v_virtual_list = v_flex, InputState = class {}, Input = v_flex, TextareaState = class {}, Textarea = v_flex, Popup = v_flex;")
  .replace(/^import .* from "herdr";$/m, 'const theme = () => new Proxy({}, { get: () => "#808080" }), settings = () => ({}), fonts = () => [];')
  .replace(/^(import|export) .* from "\.\/diff_view\.js";$/gm, (_, k) => (k === "import" ? "const findDiff = () => null;" : ""))
  .replace(/from "\.\/rt\.js"/, `from ${JSON.stringify(new URL("./mod/rt.js", import.meta.url).href)}`);
writeFileSync(join(dir, "render.mjs"), src);
const { renderTree } = await import(join(dir, "render.mjs"));

// the style of a list of 100 rows of 18 px with `height=500`, drawn in a column or a row
function drawn(k, opts, rows = 100) {
  const list = { k: "list", id: "l", h: 500, rowh: 18, kids: Array.from({ length: rows }, (_, i) => ({ k: "item", id: `r${i}`, kids: [] })) };
  const tree = renderTree({ k, id: "root", kids: [list] }, { form: {}, ...opts });
  const kids = [...(tree.calls.children ?? []), ...(tree.calls.child ?? [])].flat(2);
  const c = kids.find((e) => e?.calls?.on_size_change)?.calls;
  assert.ok(c, "the list was not found in the drawn tree");
  return { shrinks: !!c.flex_initial, h: c.h?.at(-1)[0], min: c.min_h?.at(-1)[0] };
}

for (const opts of [{ room: true }, { full: true }]) {
  assert.deepEqual(drawn("column", opts), { shrinks: true, h: 500, min: 54 });
  // a short list is as tall as its rows
  assert.deepEqual(drawn("column", opts, 2), { shrinks: true, h: 36, min: 36 });
  // in a row it would give up width
  assert.equal(drawn("row", opts).shrinks, false);
}
// a form as tall as what it holds has no room to shrink to
assert.equal(drawn("column", {}).shrinks, false);

console.log("list room: ok");
