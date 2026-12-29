// node diff-switch-test.mjs: a diff element shown with another range shows that range, however long
// the one before was (mod/main.js syncDiffs, mod/diff_view.js). The mod runs with gpui and herdr
// stubbed, on a repository made here; as in Herdr, an entity's `set_props` is refused when its view
// reaches 100,000 properties, and git may be slow.
import { execFile, execFileSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";

const dir = mkdtempSync(join(tmpdir(), "glisk-diff-"));
process.on("exit", () => rmSync(dir, { recursive: true, force: true }));

// an element: every method gives the element back
const element = () => {
  const p = new Proxy({}, { get: (_o, k) => (k === "then" ? undefined : () => p) });
  return p;
};
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
let slow = 0; // ms each git takes
globalThis.host = {
  element,
  exec: async (cmd, args, { cwd } = {}) => {
    await wait(slow);
    return new Promise((resolve) => execFile(cmd, args, { cwd, maxBuffer: 1 << 26 }, (e, stdout, stderr) => resolve({ code: e ? e.code ?? 1 : 0, stdout, stderr })));
  },
};
const stubs = {
  "gpui-kit": "export const div = host.element, image = div, svg = div; export class PathBuilder {} export class View {}",
  "gpui-base": `export const v_flex = host.element, h_flex = v_flex, v_virtual_list = v_flex, h_resizable = v_flex, v_resizable = v_flex, resizable_panel = v_flex, Input = v_flex, Textarea = v_flex;
    export const Scrollbar = { vertical: v_flex, horizontal: v_flex }, VirtualListScrollHandle = { new: v_flex }, Popup = { new: v_flex };
    export class InputState {} export class TextareaState {}`,
  herdr: `export const exec = host.exec, theme = () => new Proxy({}, { get: () => "#808080" }), settings = () => ({}), home = () => "/", appHome = () => "/", checking = () => true, props = () => ({}), fonts = () => [], shared = () => null;
    export const readTextFile = async () => JSON.stringify({ all_files: true, side_by_side: true }), writeTextFile = async () => {}, closeOverlay = () => {}, openOverlay = closeOverlay, setShared = closeOverlay;`,
};
cpSync(fileURLToPath(new URL("./mod", import.meta.url)), join(dir, "mod"), { recursive: true });
writeFileSync(join(dir, "package.json"), '{"type":"module"}');
for (const [name, text] of Object.entries(stubs)) {
  mkdirSync(join(dir, "node_modules", name), { recursive: true });
  writeFileSync(join(dir, "node_modules", name, "package.json"), '{"type":"module","main":"index.js"}');
  writeFileSync(join(dir, "node_modules", name, "index.js"), text);
}
const { default: Glisk } = await import(join(dir, "mod", "main.js"));

// how many properties a view reaches, counted up to `most`
function reaches(view, most) {
  const seen = new Set([view]), todo = [view];
  let n = 0;
  while (todo.length && n < most) {
    const o = todo.pop();
    if (ArrayBuffer.isView(o)) {
      n += o.length;
      continue;
    }
    for (const k of Reflect.ownKeys(o)) {
      n++;
      const v = Object.getOwnPropertyDescriptor(o, k).value;
      if (v && typeof v === "object" && !seen.has(v)) {
        seen.add(v);
        todo.push(v);
      }
    }
  }
  return n;
}
const cx = {
  spawn: (f) => void f(cx),
  timer: { after: (ms, f) => setTimeout(() => f(cx), ms).unref(), every: (ms, f) => setInterval(() => f(cx), ms).unref() },
  notify() {},
  new(View, props) {
    const view = new View();
    let drawing = false;
    const draw = () => {
      if (drawing) return;
      drawing = true;
      setTimeout(() => {
        drawing = false;
        view.render(own);
      }, 1);
    };
    const own = { ...cx, notify: draw, spawn: (f) => void f(own) };
    view.init(props, own);
    draw();
    return {
      set_props(p) {
        if (reaches(view, 100000) >= 100000) return console.log("(set_props refused: the view reaches 100,000 properties)");
        view.update?.(p);
        draw();
      },
      release() {},
    };
  },
};

// a repository: a short commit, a long one, another short one
const repo = join(dir, "repo");
mkdirSync(repo);
const git = (...args) => execFileSync("git", args, { cwd: repo, encoding: "utf8", env: { ...process.env, GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_SYSTEM: "/dev/null" } }).trim();
git("init", "-q");
const commit = (subject, files) => {
  for (const [name, text] of Object.entries(files)) writeFileSync(join(repo, name), text);
  git("add", ".");
  git("-c", "user.name=Example", "-c", "user.email=example@example.com", "commit", "-qm", subject);
  return git("rev-parse", "HEAD");
};
const lines = (n, word) => Array.from({ length: n }, (_, i) => `${word} ${i}\n`).join("");
commit("first", { "a.txt": "a\n" });
const short = commit("short", { "a.txt": "b\n" });
const long = commit("long", Object.fromEntries(Array.from({ length: 20 }, (_, i) => [`long${i}.txt`, lines(1000, "line")])));
const last = commit("last", { "a.txt": "c\n" });

const widget = Object.assign(Object.create(Glisk.prototype), { opts: {} });
const show = (hash) => {
  widget.tree = { k: "column", kids: [{ k: "diff", id: "diff", dir: repo, range: `${hash}^!`, files: [] }] };
  widget.syncDiffs(cx);
};
const view = () => widget.diffViews.get("diff").ctrl.view;
// the commit whose rows are drawn, all of its files read
const drawn = () => {
  const { repo: r } = view(), rows = r.rows;
  if (r.stage !== "ready" || !rows?.length || r.rowsKey !== view().rowsKey().key || r.files.some((f) => !r.diffs.has(f.path))) return null;
  return r.range.head;
};
async function shows(hash, what) {
  for (let i = 0; i < 400 && drawn() !== hash; i++) await wait(10);
  assert.equal(view().repo.range?.head, hash, `${what}: the diff stayed on another commit`);
  assert.equal(drawn(), hash, `${what}: its rows were not drawn`);
}

show(short);
await shows(short, "the first commit");
show(long);
await shows(long, "a long commit");
show(last);
// at once, before git answers: nothing of the commit before
assert.equal(view().repo.files.length, 0, "the files of the commit before are still there");
await shows(last, "the commit after a long one");

// back to the long one and away while its rows are laid out again, then back
view().repo.version++;
show(long);
view().repo.version++;
view().render();
show(short);
await wait(5);
show(long);
await shows(long, "a commit left while it was laid out");

// slow git: each choice made before the one before was answered
const other = git("rev-parse", `${short}^`);
slow = 60;
show(other);
await wait(30);
show(last);
await wait(30);
show(short);
await shows(short, "the last of several quick choices");
await wait(300);
assert.equal(drawn(), short, "a late answer of an earlier choice took its place");

console.log("diff switch: ok");
process.exit(0);
