// node page-keys-test.mjs: which list PgUp/PgDn/Home/End act on (mod/render.js handleKey).
// render.js is loaded with its gpui and herdr imports stubbed; the lists' scroll handles are fakes.
import { readFileSync, writeFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import assert from "node:assert/strict";

const dir = mkdtempSync(join(tmpdir(), "glisk-keys-"));
const src = readFileSync(new URL("./mod/render.js", import.meta.url), "utf8")
  .replace(/^import .* from "gpui-kit";$/m, "const div = () => {}, image = div, svg = div, PathBuilder = class {}, View = class {};")
  .replace(/^import .* from "gpui-base";$/m, "const v_flex = () => {}, h_flex = v_flex, Scrollbar = {}, v_virtual_list = v_flex, InputState = class {}, Input = v_flex, TextareaState = class {}, Textarea = v_flex, Popup = v_flex;")
  .replace(/^import .* from "herdr";$/m, "const theme = () => ({}), settings = () => ({});")
  .replace(/^(import|export) .* from "\.\/diff_view\.js";$/gm, (_, k) => (k === "import" ? "const findDiff = () => null;" : ""))
  .replace(/from "\.\/rt\.js"/, `from ${JSON.stringify(new URL("./mod/rt.js", import.meta.url).href)}`);
writeFileSync(join(dir, "render.mjs"), src);
const { handleKey } = await import(join(dir, "render.mjs"));

// a fake VirtualListScrollHandle: rows of 18 px, a view 180 px high
function handle() {
  const h = { y: 0, calls: [] };
  h.offset = () => ({ y: h.y });
  h.viewport_size = () => ({ height: 180 });
  h.scroll_to_item = (i, how) => h.calls.push([i, how]);
  h.scroll_to_bottom = () => h.calls.push(["bottom"]);
  return h;
}
const key = (k) => ({ key: k, modifiers: {} });

// The diff view: a file tree (rows clicked, one selected) beside the diff's rows (not clicked).
function diffView() {
  const stop = { value: 0 };
  const files = Array.from({ length: 17 }, (_, i) => ({ id: `f${i}`, k: "row", set: [{ state: "stop", value: i }], get selected() { return stop.value === i; } }));
  const tree = { k: "list", id: "tree", nav: ["select"], kids: files };
  const diff = { k: "list", id: "diff", nav: ["page"], kids: Array.from({ length: 300 }, (_, i) => ({ id: `d${i}`, k: "row" })) };
  const handles = { tree: handle(), diff: handle() };
  const form = {};
  const opts = { form, listHandle: (id) => handles[id], onSet: (s, v) => (stop.value = v) };
  return { tree: { k: "column", kids: [tree, diff] }, stop, handles, opts, form };
}
const cx = { notify() {}, timer: { after() {} } };

for (const full of [true, false]) {
  // PgDn scrolls the diff of the file being read; the selected file stays
  {
    const v = diffView();
    assert.equal(handleKey(v.tree, key("pagedown"), v.opts, cx, { full }), true);
    assert.equal(v.stop.value, 0, `pagedown changed file (full=${full})`);
    assert.equal(v.handles.diff.calls.length, 1, "pagedown did not scroll the diff");
    assert.equal(v.handles.diff.calls[0][1], "center");
    assert.ok(v.handles.diff.calls[0][0] > 5, "pagedown went backwards");
    assert.equal(handleKey(v.tree, key("end"), v.opts, cx, { full }), true);
    assert.equal(v.stop.value, 0, "end changed file");
  }
  // the same after a file was clicked with the pointer (the tree is the list last clicked)
  {
    const v = diffView();
    v.form.lastList = "tree";
    handleKey(v.tree, key("pagedown"), v.opts, cx, { full });
    assert.equal(v.stop.value, 0, `pagedown after a click changed file (full=${full})`);
    assert.equal(v.handles.diff.calls.length, 1);
    // ↓ still moves the tree's selection
    handleKey(v.tree, key("down"), v.opts, cx, { full });
    assert.equal(v.stop.value, 1, "down did not move to the next file");
  }
}

// A log: one list, its rows clicked: End selects its last line, PgDn moves the selection a page.
{
  const sel = { value: 0 };
  const rows = Array.from({ length: 100 }, (_, i) => ({ id: `l${i}`, k: "row", set: [{ state: "pick", value: i }], get selected() { return sel.value === i; } }));
  const log = { k: "list", id: "log", nav: ["select", "page"], kids: rows };
  const h = handle();
  const opts = { form: {}, listHandle: () => h, onSet: (_s, v) => (sel.value = v) };
  handleKey({ k: "column", kids: [log] }, key("end"), opts, cx, { full: true });
  assert.equal(sel.value, 99, "a log's End did not select its last line");
  handleKey({ k: "column", kids: [log] }, key("home"), opts, cx, { full: true });
  assert.equal(sel.value, 0);
  handleKey({ k: "column", kids: [log] }, key("pagedown"), opts, cx, { full: true });
  assert.ok(sel.value > 1 && sel.value < 99, `a log's PgDn moved to ${sel.value}`);
}

// A board: columns, each a list of clicked rows; the column last clicked takes the paging keys.
{
  const sel = { a: 0, b: 0 };
  const col = (id, nav) => ({ k: "list", id, nav, kids: Array.from({ length: 30 }, (_, i) => ({ id: `${id}${i}`, k: "row", set: [{ state: id, value: i }], get selected() { return sel[id] === i; } })) });
  const board = { k: "row", kids: [col("a", ["select", "page"]), col("b", [])] };
  const opts = { form: { lastList: "b" }, listHandle: () => handle(), onSet: (s, v) => (sel[s] = v) };
  handleKey(board, key("end"), opts, cx, { full: true });
  assert.deepEqual(sel, { a: 0, b: 29 }, "End did not act on the column last clicked");
}

console.log("page keys: ok");
