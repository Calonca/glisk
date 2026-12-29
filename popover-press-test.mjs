// node popover-press-test.mjs: a press on what an open popover hangs from is not outside it, so its
// own click closes it (mod/render.js); closed on the press, that click opened it again. render.js
// is loaded with elements that note their calls.
import { readFileSync, writeFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import assert from "node:assert/strict";

const dir = mkdtempSync(join(tmpdir(), "glisk-popover-"));
// an element: every method notes its arguments and gives the element back
globalThis.element = () => {
  const e = { calls: {} };
  const p = new Proxy(e, { get: (o, k) => (k in o ? o[k] : (...a) => ((o.calls[k] ??= []).push(a), p)) });
  return p;
};
// the last popover drawn: what it hangs from, and the element whose `content` is its box
globalThis.popup = { new: (_id, trigger) => (globalThis.drawn = { trigger, el: globalThis.element() }).el };
const src = readFileSync(new URL("./mod/render.js", import.meta.url), "utf8")
  .replace(/^import .* from "gpui-kit";$/m, "const div = globalThis.element, image = div, svg = div, PathBuilder = class {}, View = class {};")
  .replace(/^import .* from "gpui-base";$/m, "const v_flex = globalThis.element, h_flex = v_flex, Scrollbar = {}, v_virtual_list = v_flex, InputState = class {}, Input = v_flex, TextareaState = class {}, Textarea = v_flex, Popup = globalThis.popup;")
  .replace(/^import .* from "herdr";$/m, 'const theme = () => new Proxy({}, { get: () => "#808080" }), settings = () => ({}), fonts = () => [];')
  .replace(/^(import|export) .* from "\.\/diff_view\.js";$/gm, (_, k) => (k === "import" ? "const findDiff = () => null;" : ""))
  .replace(/from "\.\/rt\.js"/, `from ${JSON.stringify(new URL("./mod/rt.js", import.meta.url).href)}`);
writeFileSync(join(dir, "render.mjs"), src);
const { renderTree } = await import(join(dir, "render.mjs"));

const button = { k: "button", id: "b", label: "more", set: [{ state: "menu", value: false }] };
const row = { k: "row", id: "r", gap: 6, set: [{ state: "menu", value: false }], kids: [{ k: "text", id: "t", text: "more" }] };
const text = { k: "text", id: "t", text: "more" };

// How many times the popover's own click is done by each press, one after the other: a press is
// told to every element with `on_mouse_down_out` that it is outside of.
function closes(first, ...presses) {
  let done = 0;
  const popover = { k: "popover", id: "p", open: true, set: [{ state: "shut", value: true }], kids: [first, { k: "text", id: "x", text: "inside" }] };
  renderTree({ k: "column", id: "root", kids: [popover] }, { form: {}, onSet: (s) => (done += s === "shut") });
  const parts = { trigger: globalThis.drawn.trigger, box: globalThis.drawn.el.calls.content[0][0] };
  return presses.map(([on, button = "left"], i) => {
    done = 0;
    for (const [name, el] of Object.entries(parts)) if (name !== on) el.calls.on_mouse_down_out?.[0][0]({ button, position: { x: i, y: 0 } }, {});
    return done;
  });
}

for (const first of [button, row]) assert.deepEqual(closes(first, ["trigger"], ["box"], ["trigger"], ["elsewhere"]), [0, 0, 0, 1]);
// a right press does not click it, and a text has no click: both close the popover
assert.deepEqual(closes(button, ["trigger", "right"], ["elsewhere", "right"]), [1, 1]);
assert.deepEqual(closes(text, ["trigger"], ["box"], ["elsewhere"]), [1, 0, 1]);

console.log("popover press: ok");
