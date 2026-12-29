// A `diff` element drawn by the host: the files a range changes as a tree (left), the selected
// file's diff or every file's one after another (right), unified or side by side, wrapped or
// panned sideways, syntax-coloured, the changed words marked. Ported from the diff-js mod (its
// reading, rows and drawing), without its commit picker or window chrome: the widget says what
// to compare (`dir`, `range` or `base`/`head`, `file`, `files`), the view reads git itself.
//
// Used by the glisk mod and the facts mod alike: a host keeps a DiffCtrl per diff node (by its
// id), passes it and the node to a DiffView it keeps (cx.new(DiffView, { n, ctrl, opts })), hands
// a changed node to ctrl.show({ n, opts }) and keys to ctrl.handleKey(name, e, { full }) (true:
// taken). opts:
//   machine        the machine git runs on (null: this computer)
//   homeOf(m)      that machine's home folder, for a `dir` starting with "~"
//   icon(name)     a path for svg() (chevrons), as render.js's
//   timing         log how long reading and laying out took
//   picture(p, cx) show a picture (a path under Herdr's folder) large: a picture file is drawn as
//                  its pictures, before and after, read from git into .glisk-cache/diff
//
// Reading: frame 0 shows the files the widget passed (`files`, from `read: "diff-stat"`); then
// git lists the range (name-status and numstat, untracked files for the working tree) and reads
// the selected file's diff; then the whole range's diff in one run when it is small enough
// (ALL_AT_ONCE_MAX lines, FILES_AT_ONCE files), else only the files next to the selected one
// (and all of them, in the tree's order, while "all files" is on). A range read once is kept
// (RANGES of them, the last used): stepping commits back and forth shows each at once. The
// working tree is read again every POLL ms while the window is active, and so is a failed read.
//
// Rows are LINE_ROW high, one per piece of a wrapped line (a uniform list: no row is measured),
// laid out 8 ms at a time with the last rows showing meanwhile.

import { View, div, svg, image } from "gpui-kit";
import { v_flex, h_flex, Scrollbar, v_virtual_list, VirtualListScrollHandle, h_resizable, v_resizable, resizable_panel } from "gpui-base";
import { exec, theme, settings, home, appHome, readTextFile, writeTextFile } from "herdr";
import * as herdr from "herdr";
import {
  EMPTY_TREE, parseRangeSpec, rangeKey, parseCommit, parseDefaultBranch, parseFiles, parseUntracked, parseDiff, splitDiff,
  pathspec, diffRowsIter, RowStore, buildTree, visibleNodes,
} from "./diff_parse.js";
import { makeFit, wrap as wrapText, segments, widthOf } from "./diff_wrap.js";

const READ = ["--no-optional-locks", "-c", "core.quotepath=false", "-c", "core.fsmonitor=false", "-c", "diff.autoRefreshIndex=false"];
const DIFF = ["diff", "-U3", "--no-color", "--no-ext-diff", "--no-textconv", "-M", "--end-of-options"];
const EXEC_CAP = 8 * 1024 * 1024 - 64 * 1024; // output this long was probably cut
const NO_UPSTREAM = "this branch has no upstream: nothing counts as unpushed";

const CODE = 12.5, CHAR = CODE * 0.6, TREE_WIDTH = 260, NARROW = 640;
const PROBE = 200, PROBE_WIDE = 64, PROBES = 64, PROBES_MAX = 4096; // what is measured, see probes()
const PAN = 8, PAN_MAX = 4000, POLL = 4000, MAX_LINE = 2000;
const ALL_AT_ONCE_MAX = 200000, FILES_AT_ONCE = 500, RANGES = 16, RANGES_ROWS = 600000;
const LIST_ROW = 26, LINE_ROW = 20, ROWS_MAX = 950000;
const TOGGLES = [["all-files", "a", "all files"], ["side-by-side", "s", "side by side"], ["wrap", "w", "wrap"]];

const alpha = (c, a) => (c ?? "#808080").slice(0, 7) + a;
const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;
const now = () => Date.now();
function uiZoom() {
  const z = Number(settings()?.zoom);
  return z > 0 ? z : 1;
}

class GitError extends Error {}
function failure(r) {
  const first = (r.stderr || "").split("\n").map((l) => l.trim()).find(Boolean);
  if (first) return first.replace(/^fatal: /, "");
  return `git stopped with code ${r.code}`;
}
function answer(r) {
  if (r.code !== 0) throw new GitError(failure(r));
  return r.stdout.replace(/\n+$/, "");
}

// The syntax colours (limn, 246 KB) are loaded the first time a diff draws code, not when the
// mod starts; until then rows are drawn plain.
let syntax = null, syntaxAsked = false;
const syntaxWaiting = new Set();
function loadSyntax(view) {
  if (syntax) return syntax;
  syntaxWaiting.add(view);
  if (!syntaxAsked) {
    syntaxAsked = true;
    import("./diff_syntax_limn.js").then(
      (m) => {
        syntax = m;
        for (const v of syntaxWaiting) v.syntaxCame();
        syntaxWaiting.clear();
      },
      (e) => console.log(`diff: no syntax colours: ${e?.message ?? e}`),
    );
  }
  return null;
}

const EMPTY_ROWS = new RowStore();
const freshRepo = () => ({
  stage: "idle", why: null, range: null, commit: null, commits: null, files: [], tree: [], shown: null, stamp: "", seeded: false,
  diffs: new Map(), cut: new Set(), version: 0, rows: null, rowsKey: "", pending: new Set(),
});

// Ranges read, the last used last: `machine|dir|range` -> repo. Shared by every diff view (a
// widget stepping through commits makes a view per tree it is in, the same one kept).
const rangeCache = new Map();
function cachedRepo(key) {
  const r = rangeCache.get(key);
  if (r) {
    rangeCache.delete(key);
    rangeCache.set(key, r);
  }
  return r ?? null;
}
function keepRepo(key, repo) {
  rangeCache.delete(key);
  rangeCache.set(key, repo);
  while (rangeCache.size > RANGES) rangeCache.delete(rangeCache.keys().next().value);
  // (and fewer when they are long: 200,000 rows take some 60 to 80 MB)
  let rows = 0;
  for (const [k, r] of [...rangeCache].reverse()) {
    rows += r.rows?.length ?? 0;
    if (k !== key && rows > RANGES_ROWS) rangeCache.delete(k);
  }
}

// The files a widget passed (`read: "diff-stat"`: {path, old_path, status, added, removed,
// binary}) as the view's own.
function seedFiles(list) {
  const out = [];
  for (const f of Array.isArray(list) ? list : []) {
    if (!f || typeof f.path !== "string" || !f.path) continue;
    const bin = f.binary === true;
    const num = (x) => (bin || typeof x !== "number" ? null : x);
    out.push({ path: f.path, oldPath: f.old_path ? String(f.old_path) : null, status: String(f.status || "M").slice(0, 1), added: num(f.added), removed: num(f.removed) });
  }
  return out;
}

// Runs of text ({ text, color, bg, w }) on one line, in their container's font.
function runs(list, size, { truncate = false } = {}) {
  const el = truncate ? h_flex().w_full().min_w(0).overflow_hidden().whitespace_nowrap() : h_flex().whitespace_nowrap().flex_shrink_0();
  return el.text_size(size).children(list.map((s) => {
    let d = div().child(s.text);
    if (s.w !== undefined) d = d.w(s.w).flex_shrink_0();
    if (s.color) d = d.text_color(s.color);
    if (s.bg) d = d.bg(s.bg).rounded(3);
    return d;
  }));
}
const label = (text, size = 13) => div().text_size(size).whitespace_nowrap().flex_shrink_0().child(text);
const muted = (text, t) => div().text_size(13).text_color(t.muted).child(text);

// A picture file (by its name): shown as pictures, before and after, not as lines.
const PICTURE = /\.(png|jpe?g|gif|webp|svg)$/i;
const isPicture = (path) => PICTURE.test(path);
// Pictures larger than this are not read (their text in base64 must stay under exec's 8 MiB).
const PICTURE_MAX = 5000000;
// One side of a picture, on the machine git runs on. $1: "blob" (git's, $2 "rev:path") or "file"
// (the working tree's, $2 its path); $3 "info": its size in bytes and git's id of its content
// (the name it is kept under here), else its bytes in base64.
const PICTURE_READ = String.raw`if [ "$3" = info ]; then
  if [ "$1" = blob ]; then echo "$(git cat-file -s "$2") $(git rev-parse --verify --quiet "$2")"
  else echo "$(wc -c < "$2" | tr -d ' ') $(git hash-object -- "$2")"; fi
else
  if [ "$1" = blob ]; then git cat-file blob "$2"; else cat -- "$2"; fi | base64 | tr -d '\n'
fi`;
// Here: the base64 file decoded to the picture (removed after), its size in pixels printed.
const PICTURE_DECODE = String.raw`
import base64, os, re, struct, sys
src, out = sys.argv[1], sys.argv[2]
if not os.path.exists(out):
    with open(src, "rb") as f: data = base64.b64decode(f.read())
    with open(out + ".part", "wb") as f: f.write(data)
    os.replace(out + ".part", out)
try: os.remove(src)
except OSError: pass
with open(out, "rb") as f: b = f.read()
w = h = 0
try:
    if b[:8] == b"\x89PNG\r\n\x1a\n": w, h = struct.unpack(">II", b[16:24])
    elif b[:4] == b"GIF8": w, h = struct.unpack("<HH", b[6:10])
    elif b[:2] == b"\xff\xd8":
        i = 2
        while i + 9 < len(b):
            if b[i] != 0xFF: i += 1; continue
            m = b[i + 1]
            if m in (0xD8, 0x01) or 0xD0 <= m <= 0xD7: i += 2; continue
            n = struct.unpack(">H", b[i + 2:i + 4])[0]
            if 0xC0 <= m <= 0xCF and m not in (0xC4, 0xC8, 0xCC):
                h, w = struct.unpack(">HH", b[i + 5:i + 9]); break
            i += 2 + n
    elif b[:4] == b"RIFF" and b[8:12] == b"WEBP":
        k = b[12:16]
        if k == b"VP8 ": w, h = (struct.unpack("<H", b[26:28])[0] & 0x3FFF), (struct.unpack("<H", b[28:30])[0] & 0x3FFF)
        elif k == b"VP8L":
            v = struct.unpack("<I", b[21:25])[0]; w, h = (v & 0x3FFF) + 1, ((v >> 14) & 0x3FFF) + 1
        elif k == b"VP8X": w, h = int.from_bytes(b[24:27], "little") + 1, int.from_bytes(b[27:30], "little") + 1
    else:
        t = b[:65536].decode("utf-8", "replace")
        m = re.search(r"<svg\b[^>]*>", t, re.S)
        if m:
            tag = m.group(0)
            num = lambda a: (lambda x: float(x.group(1)) if x else 0)(re.search(a + r"""\s*=\s*["']\s*([0-9.]+)\s*(px)?\s*["']""", tag))
            w, h = num(r"\bwidth"), num(r"\bheight")
            vb = re.search(r"""viewBox\s*=\s*["']([^"']*)["']""", tag)
            if vb and not (w and h):
                p = [float(x) for x in re.split(r"[\s,]+", vb.group(1).strip())]
                if len(p) == 4: w, h = (w or p[2]), (h or p[3])
            if not (w and h): w, h = 300, 150
except Exception: pass
print(int(round(w)), int(round(h)))
`;
// Pictures decoded already (their file's name: its pixels), for every view.
const picturesKept = new Map();
const bytesText = (n) => (n < 1024 ? `${n} B` : n < 1048576 ? `${(n / 1024).toFixed(1)} KB` : `${(n / 1048576).toFixed(1)} MB`);

// The view's settings, kept for every diff opened (glisk's and facts' alike).
const SETTINGS = () => `${appHome()}/diff-settings.json`;
const OLD_SETTINGS = () => `${home()}/.local/share/wasm-mods/diff/settings.json`;
let kept = null, keptText = null;
// Read again for each view: the last choice made in any view (this mod's or another's, before a
// restart too) is the one a new view starts with.
async function readKept() {
  const text = await readTextFile(SETTINGS()).catch(() => null);
  if (text != null) {
    keptText = text;
    try {
      kept = JSON.parse(text);
    } catch (_) {
      kept ??= {};
    }
    return kept;
  }
  if (kept) return kept;
  // (once: the WASM diff's, where diff-js kept them)
  const old = await readTextFile(OLD_SETTINGS()).catch(() => null);
  try {
    kept = old ? JSON.parse(old) : {};
  } catch (_) {
    kept = {};
  }
  return kept;
}
function writeKept(values) {
  kept = { ...(kept ?? {}), ...values };
  const text = JSON.stringify(kept);
  if (text === keptText || herdr.checking?.()) return;
  const was = keptText;
  keptText = text;
  writeTextFile(SETTINGS(), text, was).catch(async () => {
    // changed meanwhile (another view): written over what is there now
    const there = await readTextFile(SETTINGS()).catch(() => null);
    writeTextFile(SETTINGS(), text, there).catch(() => {});
  });
}

// What a host keeps per diff node: the keys go to it, and it hands them to its view.
export class DiffCtrl {
  constructor() {
    this.view = null;
  }
  // The node with new values. Not through the entity's `set_props`: Herdr first notes every
  // property the view reaches, to undo a failed update, and refuses a view that reaches 100,000
  // of them, as one holding a few thousand lines does. It then stayed on the range it had.
  show({ n, opts }) {
    this.view?.props({ n, opts });
    this.view?.redraw();
  }
  // A key (render.js keyName's name): true when the diff took it.
  handleKey(name, e, { full = false } = {}) {
    return this.view ? this.view.key(name, e, full) : false;
  }
  // Whether Tab goes to the diff (the next file) rather than to the host's next stop.
  takesTab() {
    return !!this.view;
  }
  dispose() {
    this.view?.dispose();
    this.view = null;
  }
}

export const isDiffNode = (n) => n?.k === "diff";
// The first diff in a tree (not inside lists' rows: a diff is never there).
export function findDiff(n) {
  if (!n) return null;
  if (n.k === "diff") return n;
  for (const k of n.kids ?? []) {
    const d = findDiff(k);
    if (d) return d;
  }
  return null;
}

export class DiffView extends View {
  init(props, cx) {
    this.cx = cx;
    this.allFiles = false; this.sideBySide = false; this.wrap = false;
    this.treeWidth = TREE_WIDTH; this.treeHeight = 120; this.lit = null; this.litPair = null;
    this.folded = []; this.pan = 0; this.panPart = 0;
    this.selected = null; this.gen = 0; this.repo = freshRepo(); this.repoKey = null;
    this.size = { width: 0, height: 0 };
    this.paneWidth = 0; this.probed = 0; this.widths = new Map(); this.widthsVersion = 0; this.toMeasure = null; this.found = new Map();
    this.fileHandle = VirtualListScrollHandle.new(); this.lineHandle = VirtualListScrollHandle.new();
    this.files = { first: 0, count: 0 }; this.lines = { first: 0, count: 0 };
    this.tokens = new Map(); this.tokensVersion = -1;
    this.seen = {};
    this.live = true;
    // Redrawn from a task of its own: a key or a new value comes in the host's call, whose `cx`
    // (this one, resolved to the call running) would draw the host again, not this view.
    this.wakeup = null;
    cx.spawn(async (cx) => {
      while (this.live) {
        await new Promise((resolve) => {
          this.wakeup = resolve;
        });
        this.wakeup = null;
        if (!this.live) return;
        cx.notify();
      }
    });
    this.toColour = []; this.colourWake = null;
    cx.spawn(async (cx) => {
      while (this.live) {
        if (!this.toColour.length) {
          await new Promise((resolve) => {
            this.colourWake = resolve;
          });
          this.colourWake = null;
        }
        await new Promise((resolve) => cx.timer.after(1, () => resolve()));
        const until = now() + 8;
        while (this.toColour.length && now() < until) this.toColour.shift()();
        if (this.live && !this.toColour.length) this.redraw();
      }
    });
    this.props(props);
    readKept().then((k) => {
      if (!this.live) return;
      // what the widget sets wins over what was kept
      if (this.seen.all === undefined) this.allFiles = !!k.all_files;
      if (this.seen.side === undefined) this.sideBySide = !!k.side_by_side;
      if (this.seen.wrap === undefined) this.wrap = !!k.wrap;
      if (k.tree_width > 0) this.treeWidth = k.tree_width;
      if (k.tree_height > 0) this.treeHeight = k.tree_height;
      this.started = true;
      this.redraw();
    });
    // Polled: the working tree, and a read that failed (another machine out of reach for a
    // moment comes back by itself); a range of commits never changes.
    cx.timer.every(POLL, (cx) => {
      if (!this.live) return;
      const active = typeof herdr.window === "function" ? herdr.window()?.active !== false : true;
      if (!active || this.busy || !this.spec) return;
      const stage = this.repo.stage;
      if (stage === "failed" || (stage === "ready" && this.repo.range?.head === null)) this.reload(false, cx);
    });
    // All files: the file whose rows are at the top is the selected one.
    cx.timer.every(200, (cx) => {
      if (!this.live) return;
      // a file chosen before the file list was drawn: shown in it once it is
      if (this.reveal && this.files.count > 0) {
        this.reveal = false;
        this.revealSelected();
        this.redraw();
      }
      if (!this.allFiles || this.lines.first === this.seenFirst) return;
      this.seenFirst = this.lines.first;
      const row = this.rows().at(this.lines.first);
      const f = row && row.file !== undefined ? this.repo.files[row.file] : null;
      if (f && f.path !== this.selected) {
        this.selected = f.path;
        this.revealSelected();
        this.redraw();
      }
    });
  }

  // (a host that calls the entity's `set_props`: see DiffCtrl.show)
  update(props) {
    this.props(props);
  }

  dispose() {
    this.live = false;
    this.gen++;
    this.toColour = [];
    this.colourWake?.();
    syntaxWaiting.delete(this);
    this.wakeup?.();
  }

  // Draws this view again (from anywhere: the host's call, a task, an event).
  redraw() {
    this.wakeup?.();
  }

  syntaxCame() {
    if (!this.live) return;
    this.tokens.clear();
    this.redraw();
  }

  // The node's values: what to compare (a new range switches to it, from the ranges kept), the
  // file asked for, the toggles the widget sets.
  props({ n, ctrl, opts }) {
    this.opts = opts ?? {};
    if (ctrl) ctrl.view = this;
    this.n = n;
    const machine = this.opts.machine ?? null;
    const dir = this.expand(String(n.dir ?? ""), machine);
    const spec = parseRangeSpec(n.range, n.base, n.head);
    const key = `${machine ?? ""}|${dir}|${rangeKey(spec)}`;
    // the toggles the widget sets, when it sets them anew
    for (const [k, f] of [["all", "allFiles"], ["side", "sideBySide"], ["wrap", "wrap"]]) {
      if (n[k] !== undefined && n[k] !== this.seen[k]) {
        this[f] = !!n[k];
        if (k === "wrap") this.pan = 0;
      }
      this.seen[k] = n[k];
    }
    const fileAsked = typeof n.file === "string" && n.file ? n.file : null;
    if (key !== this.repoKey) {
      this.repoKey = key;
      this.shownGen = (this.shownGen ?? 0) + 1;
      this.place = { dir, machine };
      this.spec = dir && spec ? spec : null;
      this.gen++;
      this.busy = false;
      // (each range keeps the file it was on, for when it is shown again)
      this.repo.lastSelected = this.selected;
      const had = cachedRepo(key);
      this.repo = had ?? freshRepo();
      this.lit = null; this.litPair = null; this.cursor = null; this.pendingFile = null;
      // (kept per file and line: those of the range before)
      this.tokens.clear(); this.toColour = [];
      this.lines = { first: 0, count: 0 }; this.seenFirst = 0;
      keepRepo(key, this.repo);
      if (!had) {
        const seeded = seedFiles(n.files);
        if (seeded.length) {
          this.repo.files = seeded;
          this.repo.tree = buildTree(seeded);
          this.repo.seeded = true;
        }
      }
      this.opening = fileAsked;
      this.selected = had ? had.lastSelected ?? null : null;
      if (!this.repo.files.some((f) => f.path === this.selected)) this.selected = null;
      if (this.opening && this.repo.files.some((f) => f.path === this.opening)) {
        const i = this.repo.files.findIndex((f) => f.path === this.opening);
        this.opening = null;
        this.select(i);
        this.reveal = true;
      }
      if (this.selected === null) this.stepFile(0);
      this.lineHandle.scroll_to_item(0, "top");
      if (!this.spec) {
        this.repo.stage = "failed";
        this.repo.why = !dir ? "no folder to read" : "nothing to compare: the range is not one git takes";
      } else this.reload(false, this.cx);
    } else if (fileAsked && fileAsked !== this.seen.file) {
      const i = this.repo.files.findIndex((f) => f.path === fileAsked);
      if (i >= 0) {
        this.select(i);
        this.revealSelected();
        this.fetchAround(this.cx);
      } else this.opening = fileAsked;
    }
    this.seen.file = fileAsked;
  }

  expand(dir, machine) {
    if (dir !== "~" && !dir.startsWith("~/")) return dir;
    const h = this.opts.homeOf ? this.opts.homeOf(machine) : machine ? null : home();
    if (!h) return dir === "~" ? "" : dir.slice(2);
    return dir === "~" ? h : `${h}/${dir.slice(2)}`;
  }

  git(args) {
    const { dir, machine } = this.place;
    // (a folder "" is the home folder: the command's own)
    return exec("git", [...READ, ...args], { cwd: dir || undefined, on: machine ?? undefined, timeout: 120000 });
  }

  log(text) {
    if (this.opts.timing) console.log(`glisk: diff ${text}`);
  }

  // --- reading -----------------------------------------------------------------------------

  // Reads the range again; `force` also drops the file diffs already read (else they stay while
  // the file list comes back the same).
  reload(force, cx) {
    const gen = ++this.gen;
    const repo = this.repo;
    if (!repo.range && (force || repo.stage !== "failed")) repo.stage = "resolving";
    this.reading = true;
    if (force) {
      repo.diffs.clear(); repo.cut.clear(); repo.pictures?.clear(); repo.version++; repo.stamp = "";
    }
    this.busy = true;
    cx.spawn(async (cx) => {
      const t0 = now();
      try {
        const { range, commit } = await this.resolve(this.spec);
        if (gen !== this.gen) return;
        const listed = await this.list(range, !!this.spec.commit);
        if (gen !== this.gen) return;
        const stamp = `${range.base} ${range.head}\n${listed.status}\n${listed.numstat}\n${listed.untracked}`;
        if (stamp !== repo.stamp) {
          const files = [...parseFiles(listed.status, listed.numstat), ...parseUntracked(listed.untracked)];
          // (the diffs already read stay when only the order or the counts the widget passed differ)
          const same = repo.stamp === "" && repo.seeded && files.length === repo.files.length && files.every((f, i) => f.path === repo.files[i]?.path);
          repo.tree = buildTree(files); repo.shown = null; repo.files = files; repo.seeded = false;
          if (!same) {
            repo.diffs.clear(); repo.cut.clear(); repo.pending.clear(); repo.pictures?.clear();
          }
          repo.version++; repo.stamp = stamp;
        }
        repo.commits = this.spec.commit ? 1 : listed.commits;
        repo.range = range; repo.commit = commit; repo.stage = "ready"; repo.why = null;
        this.log(`${range.label}: ${repo.files.length} files listed in ${now() - t0} ms`);
        if (this.opening) {
          const i = repo.files.findIndex((f) => f.path === this.opening);
          this.opening = null;
          if (i >= 0) {
            this.select(i);
            this.reveal = true;
          }
        }
        if (!repo.files.some((f) => f.path === this.selected)) {
          this.selected = null;
          this.stepFile(0);
        }
        this.reading = false;
        this.redraw();
        await this.readDiffs(gen, cx);
      } catch (e) {
        if (gen !== this.gen) return;
        if (!(e instanceof GitError)) console.log(`diff: ${e?.stack ?? e}`);
        repo.stage = "failed";
        repo.why = e instanceof GitError ? e.message : String(e?.message ?? e);
      } finally {
        if (gen === this.gen) {
          this.busy = false;
          this.reading = false;
        }
        this.redraw();
      }
    });
  }

  // The commits a spec names (parseRangeSpec): { range: { base, head (null: the working tree),
  // label }, commit (one commit: its subject and author) }.
  async resolve(spec) {
    const head = async () => {
      const r = await this.git(["rev-parse", "--verify", "--quiet", "HEAD"]);
      if (r.code === 0) return r.stdout.trim();
      if (r.code === 1) return null;
      throw new GitError(failure(r));
    };
    const rev = async (name) => {
      const r = await this.git(["rev-parse", "--verify", "--quiet", "--end-of-options", `${name}^{commit}`]);
      if (r.code === 0) return r.stdout.trim();
      const e = failure(r);
      throw new GitError(e.includes("not a git") ? e : `no commit ${name} in this repository`);
    };
    if (spec.worktree) {
      const base = spec.base === "HEAD" ? (await head()) ?? EMPTY_TREE : await rev(spec.base);
      return { range: { base, head: null, label: spec.base === "HEAD" ? "uncommitted" : `${spec.base} (working tree)` }, commit: null };
    }
    if (spec.upstream) {
      const up = await this.git(["rev-parse", "--verify", "--quiet", "--abbrev-ref", "--symbolic-full-name", "@{upstream}"]);
      if (up.code !== 0) {
        const e = failure(up);
        throw new GitError(e.includes("not a git") ? e : NO_UPSTREAM);
      }
      const upstream = up.stdout.trim();
      const base = await this.git(["merge-base", "@{upstream}", "HEAD"]);
      if (base.code !== 0) throw new GitError(`${upstream} and HEAD share no history`);
      const h = await head();
      if (!h) throw new GitError("no commit yet");
      return { range: { base: base.stdout.trim(), head: h, label: `${upstream}..HEAD` }, commit: null };
    }
    if (spec.branch) {
      const def = parseDefaultBranch(answer(await this.git(["for-each-ref", "--format=%(refname)%09%(symref:short)", "refs/remotes/origin/HEAD", "refs/heads/main", "refs/heads/master"])));
      if (!def) throw new GitError("can't tell the default branch (no origin/HEAD, main or master)");
      const base = await this.git(["merge-base", "--end-of-options", def, "HEAD"]);
      if (base.code !== 0) throw new GitError(`${def} and HEAD share no history`);
      const h = await head();
      if (!h) throw new GitError("no commit yet");
      return { range: { base: base.stdout.trim(), head: h, label: `${def}..HEAD` }, commit: null };
    }
    if (spec.mergeBase) {
      const [a, b] = spec.mergeBase;
      const [ha, hb] = await Promise.all([rev(a), rev(b)]);
      const base = await this.git(["merge-base", "--end-of-options", ha, hb]);
      if (base.code !== 0) throw new GitError(`${a} and ${b} share no history`);
      return { range: { base: base.stdout.trim(), head: hb, label: `${a}...${b}` }, commit: null };
    }
    if (spec.commit) {
      const r = await this.git(["log", "-n1", "--format=%H%x00%P%x00%an%x00%s", "--end-of-options", spec.commit, "--"]);
      const commit = r.code === 0 ? parseCommit(r.stdout) : null;
      if (!commit) {
        const e = failure(r);
        throw new GitError(e.includes("not a git") ? e : `no commit ${spec.commit} in this repository`);
      }
      // a root commit: against the empty tree
      return { range: { base: commit.parent ?? EMPTY_TREE, head: commit.hash, label: commit.hash.slice(0, 7) }, commit };
    }
    const [base, h] = await Promise.all([rev(spec.base), rev(spec.head)]);
    return { range: { base, head: h, label: `${spec.base}..${spec.head}` }, commit: null };
  }

  async list(range, one) {
    const revs = range.head ? [range.base, range.head] : [range.base];
    const worktree = range.head === null;
    const count = !worktree && range.base !== EMPTY_TREE && !one ? `${range.base}..${range.head}` : null;
    const [status, numstat, untracked, commits] = await Promise.all([
      this.git(["diff", "--name-status", "-z", "-M", "--end-of-options", ...revs, "--"]),
      this.git(["diff", "--numstat", "-z", "-M", "--end-of-options", ...revs, "--"]),
      worktree ? this.git(["ls-files", "--others", "--exclude-standard", "-z"]) : null,
      count ? this.git(["rev-list", "--count", count]) : null,
    ]);
    return {
      status: answer(status), numstat: answer(numstat),
      untracked: untracked && untracked.code === 0 ? untracked.stdout : "",
      commits: commits && commits.code === 0 ? Number(commits.stdout.trim()) : null,
    };
  }

  // One file's diff, read once (a read under way is not asked again).
  async readOne(f, gen, cx) {
    const repo = this.repo, range = repo.range;
    if (!range || !f || f.status === "?" || repo.diffs.has(f.path) || repo.pending.has(f.path)) return;
    repo.pending.add(f.path);
    const revs = range.head ? [range.base, range.head] : [range.base];
    const t0 = now();
    try {
      const r = await this.git([...DIFF, ...revs, "--", ...(f.oldPath ? [pathspec(f.oldPath)] : []), pathspec(f.path)]);
      if (repo.diffs.has(f.path) || (gen !== this.gen && this.repo !== repo)) return;
      let out = r.stdout;
      if (r.code === 0 && out.length >= EXEC_CAP) {
        out = out.slice(0, out.lastIndexOf("\n"));
        repo.cut.add(f.path);
      }
      const t1 = now();
      repo.diffs.set(f.path, r.code === 0 ? { ok: parseDiff(out) } : { err: failure(r) });
      repo.version++;
      this.log(`${f.path}: ${(out.length / 1048576).toFixed(2)} MiB, git ${t1 - t0} ms, parse ${now() - t1} ms`);
      if (this.live) this.redraw();
    } finally {
      repo.pending.delete(f.path);
    }
  }

  // The files in the tree's order (as Tab steps through them).
  order() {
    return this.repo.tree.filter((n) => !n.dir).map((n) => this.repo.files[n.file]);
  }

  // The selected file's diff first; then the whole range's in one run when it is small (at most
  // ALL_AT_ONCE_MAX changed lines and FILES_AT_ONCE files); else its neighbours, and every file
  // (from the selected one on) while all files are shown.
  async readDiffs(gen, cx) {
    const repo = this.repo, range = repo.range, revs = range.head ? [range.base, range.head] : [range.base];
    const want = (f) => f && f.status !== "?" && !repo.diffs.has(f.path);
    const sel = repo.files.find((f) => f.path === this.selected);
    if (want(sel)) await this.readOne(sel, gen, cx);
    if (gen !== this.gen) return;
    const lines = repo.files.reduce((n, f) => n + (f.added ?? 0) + (f.removed ?? 0), 0);
    this.small = lines <= ALL_AT_ONCE_MAX && repo.files.length <= FILES_AT_ONCE;
    if (this.small && repo.files.some(want)) {
      const t0 = now();
      const r = await this.git([...DIFF, ...revs, "--"]);
      if (gen !== this.gen) return;
      if (r.code === 0) {
        const t1 = now();
        let took = false;
        for (const [path, text] of splitDiff(r.stdout, r.stdout.length >= EXEC_CAP)) {
          if (path === null || repo.diffs.has(path) || !repo.files.some((f) => f.path === path && f.status !== "?")) continue;
          repo.diffs.set(path, { ok: parseDiff(text) });
          took = true;
        }
        if (took) {
          repo.version++;
          this.redraw();
        }
        this.log(`whole diff ${(r.stdout.length / 1048576).toFixed(2)} MiB, git ${t1 - t0} ms, split and parse ${now() - t1} ms`);
      }
    }
    await this.fetchRest(gen, cx);
  }

  // What is still missing, one file at a time: all of it for a small range or all files shown;
  // else the selected file and the ones beside it.
  async fetchRest(gen, cx) {
    const order = this.order();
    const at = Math.max(0, order.findIndex((f) => f.path === this.selected));
    const list = this.small || this.allFiles ? [...order.slice(at), ...order.slice(0, at)] : [order[at], order[at + 1], order[at - 1]];
    for (const f of list) {
      if (gen !== this.gen || !this.live) return;
      if (f && f.status !== "?" && !this.repo.diffs.has(f.path)) await this.readOne(f, gen, cx);
    }
  }

  // After the selection moved (or all files went on): what it needs, read now.
  fetchAround(cx) {
    if (this.repo.stage !== "ready" || !this.repo.range) return;
    const gen = this.gen;
    cx.spawn(async (cx) => this.fetchRest(gen, cx));
  }

  // --- the view's state --------------------------------------------------------------------

  toggle(name, cx) {
    if (name === "side-by-side") this.sideBySide = !this.sideBySide;
    else if (name === "wrap") {
      this.wrap = !this.wrap;
      this.pan = 0;
    } else if (name === "all-files") {
      this.allFiles = !this.allFiles;
      const i = this.repo.files.findIndex((f) => f.path === this.selected);
      if (i >= 0) this.select(i);
      if (this.allFiles) this.fetchAround(cx);
    } else return;
    this.keepSettings();
    this.redraw();
  }

  keepSettings() {
    writeKept({ all_files: this.allFiles, side_by_side: this.sideBySide, wrap: this.wrap, tree_width: Math.round(this.treeWidth), tree_height: Math.round(this.treeHeight) });
  }

  fold(path) {
    const i = this.folded.indexOf(path);
    if (i >= 0) this.folded.splice(i, 1);
    else this.folded.push(path);
    this.repo.shown = null;
  }

  shown() {
    this.repo.shown ??= visibleNodes(this.repo.tree, this.folded);
    return this.repo.shown;
  }

  folderAt(index) {
    const n = this.repo.tree[this.shown()[index]];
    return n?.dir ? n.path : null;
  }

  selectedRow() {
    if (this.selected === null) return null;
    const tree = this.repo.tree, files = this.repo.files;
    const i = this.shown().findIndex((n) => !tree[n].dir && files[tree[n].file].path === this.selected);
    return i >= 0 ? i : null;
  }

  // Row `index` of the file list chosen: a file shows; a folder hands on to the file next to it
  // in the direction the selection moved.
  pickRow(index) {
    const nodes = this.shown().map((i) => this.repo.tree[i]);
    const here = this.selectedRow() ?? 0;
    let found = null;
    if (index >= here) found = nodes.slice(index).find((n) => !n.dir);
    else found = nodes.slice(0, index + 1).reverse().find((n) => !n.dir) ?? nodes.slice(index).find((n) => !n.dir);
    if (found) this.select(found.file);
  }

  select(file) {
    const f = this.repo.files[file];
    if (!f) return;
    if (this.allFiles) {
      this.selected = f.path;
      if (this.repo.rowsKey !== this.rowsKey().key) this.pendingFile = file;
      const at = Math.max(0, this.rows().fileRow(file));
      this.scrollTo(this.lineHandle, this.lines, at, this.rows().length);
      this.seenFirst = at;
    } else if (this.selected !== f.path) {
      this.selected = f.path;
      // a new file starts at its first line
      this.lineHandle.scroll_to_item(0, "top");
      this.lit = null;
      this.litPair = null;
    }
  }

  // A list's row on top. The handle brings a row to the near edge: below the rows showing that
  // is the bottom one, so it is asked for the row a screenful past it.
  scrollTo(handle, seen, row, total) {
    if (total <= 0) return;
    const to = row > seen.first && seen.count > 2 ? Math.min(total - 1, row + seen.count - 2) : row;
    handle.scroll_to_item(to, "top");
  }

  stepFile(by) {
    this.cursor = null;
    const tree = this.repo.tree;
    const files = this.shown().map((n, row) => [row, tree[n]]).filter(([, n]) => !n.dir);
    if (!files.length) return;
    const r = this.selectedRow();
    const at = Math.max(0, files.findIndex(([row]) => row === r));
    const [, n] = files[(((at + by) % files.length) + files.length) % files.length];
    this.select(n.file);
    this.revealSelected();
  }

  revealSelected() {
    const row = this.selectedRow();
    if (row === null) return;
    const { first, count } = this.files;
    if (count > 0 && (row <= first || row + 2 >= first + count)) this.scrollTo(this.fileHandle, this.files, row, this.shown().length);
  }

  digits() {
    const diffs = this.allFiles ? [...this.repo.diffs.values()] : [this.repo.diffs.get(this.selected)];
    return Math.max(3, ...diffs.filter((d) => d?.ok).map((d) => d.ok.digits));
  }

  // How many characters of code fit on a line (one side's, side by side), to wrap at.
  codeCols() {
    const width = this.size.width;
    const diff = width < NARROW ? width - 4 : width - 4 - this.treeWidth - 12;
    const column = this.sideBySide ? diff / 2 - 1 : diff;
    const gutter = (this.sideBySide ? this.digits() + 3 : 2 * this.digits() + 4) * CHAR;
    return Math.max(8, Math.floor((column - gutter - 16) / CHAR));
  }

  // What lines are wrapped to: measured, the diff's width and its characters', as laid out at
  // this zoom. Until both have come (they follow the first layout), the guess above.
  wrapFit() {
    const z = uiZoom(), cell = this.probed > 0 ? this.probed / PROBE / z : CHAR;
    let room = this.codeCols();
    if (this.paneWidth > 0) {
      const line = this.paneWidth / z - 16, column = this.sideBySide ? (line - 1) / 2 : line;
      // edges fall on whole pixels, each up to one off
      room = Math.max(2, (column - 2 / Math.min(1, z)) / cell - (this.sideBySide ? this.digits() + 3 : 2 * this.digits() + 4));
    }
    room = Math.floor(room * 100) / 100;
    const key = `${room}/${this.probed}/${z}/${this.widthsVersion}`;
    if (this.lastFit?.key !== key) this.lastFit = { ...makeFit(room, this.widths, 1 / z / cell), key, cell, zoom: z };
    return this.lastFit;
  }

  // What the rows depend on: all files, side by side, the file (one file shown), what lines are
  // wrapped to, the diffs read.
  rowsKey() {
    const fit = this.wrap ? this.wrapFit() : null;
    return { key: `${this.allFiles}|${this.sideBySide}|${this.allFiles ? null : this.selected}|${fit?.key ?? null}|${this.repo.version}`, fit };
  }

  rows() {
    return this.repo.rows ?? EMPTY_ROWS;
  }

  // Lays the rows out again when what they depend on changed: the selected file's, or (all
  // files) every file's after its name bar. A slice at a time (a long diff takes more than a
  // frame may), the last rows showing meanwhile.
  layRows(cx) {
    const repo = this.repo, { key, fit } = this.rowsKey();
    if (repo.rowsKey === key || (repo.building?.key === key && repo.building.gen === this.shownGen)) return;
    // (another range shown meanwhile stops it: shown again, this one is laid out anew)
    const building = { key, gen: this.shownGen };
    repo.building = building; this.lit = null; this.litPair = null;
    const t0 = now();
    const iter = this.allRows(fit);
    const out = new RowStore();
    // characters whose width is not known are measured, and the rows laid out again: at once
    // when none was, else when all that are missing are known
    const measure = () => {
      if (!fit || this.widths.size >= PROBES_MAX) return;
      const left = [...fit.missing].filter((cp) => !this.widths.has(cp) && !this.found.has(cp));
      if (left.length) this.toMeasure = new Set([...(this.toMeasure ?? []), ...left]);
    };
    const early = () => this.widths.size === 0 && !this.toMeasure && fit?.missing.size > 0;
    const step = () => {
      const until = now() + 8;
      for (let n = 0; ; n++) {
        if ((n & 255) === 0 && now() > until) return false;
        const r = iter.next();
        if (r.done) return true;
        // Herdr draws at most a million list rows in a render
        if (out.length >= ROWS_MAX) {
          out.add({ k: "notice", file: r.value.file ?? -1, text: "the rest isn't shown: Herdr lists a million rows at most (turn wrap off to see more)" });
          return true;
        }
        out.add(r.value);
      }
    };
    const done = () => {
      repo.rows = out; repo.rowsKey = key; repo.rowsFit = fit; repo.building = null;
      measure();
      if (now() - t0 > 5) this.log(`${out.length} rows laid out in ${now() - t0} ms`);
      if (this.pendingFile !== null && this.pendingFile !== undefined) {
        const f = this.pendingFile;
        this.pendingFile = null;
        this.select(f);
      }
    };
    if (step()) return done();
    if (early()) measure();
    cx.spawn(async (cx) => {
      for (;;) {
        await new Promise((resolve) => cx.timer.after(1, () => resolve()));
        if (repo.building !== building || building.gen !== this.shownGen || !this.live) return;
        if (step()) {
          done();
          this.redraw();
          return;
        }
        if (early()) {
          measure();
          this.redraw();
        }
      }
    });
  }

  *allRows(fit) {
    const repo = this.repo;
    const order = repo.tree.filter((n) => !n.dir).map((n) => n.file);
    const self = this;
    function* fileRows(i) {
      const f = repo.files[i];
      if (f.status === "?") {
        yield { k: "notice", file: i, text: "untracked: git doesn't have its content, so it can't be shown here" };
        return;
      }
      // (drawn as pictures only when it is the one file shown)
      if (isPicture(f.path)) {
        yield { k: "notice", file: i, text: "a picture: shown when it is the one file shown (a: all files off)" };
        return;
      }
      const d = repo.diffs.get(f.path);
      if (!d) {
        yield { k: "notice", file: i, text: "reading…" };
        return;
      }
      if (d.err) {
        yield { k: "notice", file: i, text: `can't read it: ${d.err} (Enter reads it again)` };
        return;
      }
      yield* diffRowsIter(i, d.ok, self.sideBySide, fit);
      if (repo.cut.has(f.path)) yield { k: "notice", file: i, text: "cut here: git's output passed the 8 MiB a command may return" };
    }
    if (!this.allFiles) {
      const i = repo.files.findIndex((f) => f.path === this.selected);
      if (i >= 0 && (repo.diffs.has(this.selected) || repo.files[i].status === "?")) {
        yield* fileRows(i);
        const at = order.indexOf(i);
        yield { k: "end", file: i, next: at >= 0 && at + 1 < order.length };
      }
      return;
    }
    for (const i of order) {
      yield { k: "file", file: i };
      yield* fileRows(i);
      yield { k: "end", file: i, next: false };
    }
    if (order.length) yield { k: "diffend" };
  }

  // A line's tokens, [start, end, role][], worked out when first drawn. The syntax module gets
  // the whole hunk (it colours each side as one source) and is kept per hunk.
  lineTokens(file, hunk, line, text) {
    if (this.tokensVersion !== this.repo.version) {
      this.tokens.clear();
      this.tokensVersion = this.repo.version;
    }
    const key = `${file}:${hunk}:${line}`;
    let t = this.tokens.get(key);
    if (t === undefined) {
      const s = loadSyntax(this);
      if (!s) return [];
      const hkey = `${file}:${hunk}`;
      let of = this.tokens.get(hkey);
      if (of === undefined) {
        const path = this.repo.files[file]?.path ?? "";
        const lines = this.repo.diffs.get(path)?.ok?.hunks[hunk]?.lines;
        of = lines ? s.hunkTokens(lines, s.languageOf(path)) : () => [];
        this.tokens.set(hkey, of);
      }
      t = text.length > MAX_LINE ? [] : of(line, true);
      // (Herdr cuts off a drawing that takes long, and its rows stay empty: coloured in a task
      // of its own, plain until then)
      if (!t) {
        this.toColour.push(() => of(line));
        this.colourWake?.();
        return [];
      }
      this.tokens.set(key, t);
    }
    return t;
  }

  wheel(dx) {
    const chars = Math.min(PAN_MAX, Math.max(0, this.pan + this.panPart - dx / CHAR));
    this.pan = Math.floor(chars);
    this.panPart = chars - this.pan;
  }

  // --- keys ----------------------------------------------------------------------------------

  // A key from the host (render.js keyName's name): Tab and Shift+Tab step files, ↑↓ (j k) move
  // in the file list, PgUp PgDn Home End (g G) page the diff, ←→ pan (unless wrapped), a s w the
  // toggles, ] [ the next and previous hunk, Enter folds a folder or reads a failed file again.
  // Only this view is drawn again.
  key(name, _e, full) {
    const cx = this.cx;
    if (!cx || !name) return false;
    const letters = full;
    const move = { up: -1, down: 1, ...(letters ? { k: -1, j: 1 } : {}) }[name];
    let handled = true;
    const toggle = letters && TOGGLES.find(([, key]) => key === name);
    if (name === "tab" || name === "shift-tab") {
      this.stepFile(name === "tab" ? 1 : -1);
      this.fetchAround(cx);
    } else if (toggle) this.toggle(toggle[0], cx);
    else if (["pageup", "pagedown", "home", "end", ...(letters ? ["g", "G"] : [])].includes(name)) this.page(name);
    else if (move && this.repo.stage === "ready" && this.repo.files.length) {
      const count = this.shown().length;
      const next = Math.max(0, Math.min(count - 1, (this.cursor ?? this.selectedRow() ?? -1) + move));
      this.cursor = next;
      if (!this.folderAt(next)) {
        this.pickRow(next);
        this.cursor = this.selectedRow();
        this.fetchAround(cx);
      }
      this.fileHandle.scroll_to_item(next);
    } else if ((name === "left" || name === "right") && !this.wrap) this.pan = name === "right" ? Math.min(PAN_MAX, this.pan + PAN) : Math.max(0, this.pan - PAN);
    else if (letters && (name === "]" || name === "[")) this.hunk(name === "]" ? 1 : -1);
    else if (name === "enter") {
      const folder = this.cursor != null ? this.folderAt(this.cursor) : null;
      if (folder) this.fold(folder);
      else if (this.repo.stage === "failed" || this.repo.diffs.get(this.selected)?.err) {
        if (this.repo.diffs.get(this.selected)?.err) this.repo.diffs.delete(this.selected);
        this.reload(this.repo.stage === "failed", cx);
      } else handled = false;
    } else handled = false;
    if (handled) this.redraw();
    return handled;
  }

  page(k) {
    const total = this.rows().length, { first, count } = this.lines;
    if (k === "end" || k === "G") return this.lineHandle.scroll_to_bottom();
    if (k === "home" || k === "g") return this.lineHandle.scroll_to_item(0, "top");
    const pg = Math.max(1, count - 3), mid = first + Math.floor(count / 2);
    this.lineHandle.scroll_to_item(Math.max(0, Math.min(total - 1, k === "pageup" ? mid - pg : mid + pg)), "center");
  }

  // The next or previous hunk's line on top (all files: on to the next file's).
  hunk(by) {
    const rows = this.rows(), total = rows.length;
    if (!total) return;
    const isHunk = (i) => rows.kind[i] === 1;
    let i = this.lines.first + by;
    while (i >= 0 && i < total && !isHunk(i)) i += by;
    if (i < 0 || i >= total) {
      // past the last hunk of one file: on to the next file
      if (!this.allFiles && by > 0) {
        this.stepFile(1);
        this.fetchAround(this.cx);
      }
      return;
    }
    this.scrollTo(this.lineHandle, this.lines, i, total);
  }

  // --- drawing -------------------------------------------------------------------------------

  palette(t) {
    const ansi = (i) => t[`ansi${i}`];
    return {
      text: t.foreground, subtext: t.muted, muted: t.dim, number: alpha(t.dim, "cc"), border: t.border,
      red: ansi(1), green: ansi(2), ansi,
      status: (s) => ({ A: ansi(2), D: ansi(1), R: ansi(4), C: ansi(4), "?": t.dim })[s] ?? ansi(3),
      token: (k) => ({ c: t.dim, s: ansi(2), n: ansi(3), k: ansi(5), f: ansi(4), t: ansi(6), p: t.muted })[k] ?? t.foreground,
      line: (kind) => (kind === "+" ? [alpha(ansi(2), "1c"), "+", ansi(2)] : kind === "-" ? [alpha(ansi(1), "1c"), "−", ansi(1)] : [null, " ", t.dim]),
    };
  }

  icon(name) {
    return this.opts.icon ? this.opts.icon(name) : `mods/glisk/icons/${name}.svg`;
  }

  // A small toggle as glisk draws a button: on (filled) or plain.
  toggleButton(id, text, on, t, click) {
    let el = h_flex().id(id).cursor_pointer().rounded(6).items_center().justify_center().text_size(12).py(2).px(8)
      .on_click((_e, cx) => {
        click(cx);
        cx.stop_propagation();
      });
    el = on ? el.bg(t.selected) : el.hover((s) => s.bg(t.hover));
    return el.child(label(text, 12));
  }

  summary(p, t) {
    const repo = this.repo, list = [];
    const add = repo.files.reduce((n, f) => n + (f.added ?? 0), 0), del = repo.files.reduce((n, f) => n + (f.removed ?? 0), 0);
    // (before git answered: what the widget asked for)
    const label = repo.range?.label ?? (this.spec?.commit ? this.spec.commit.slice(0, 7) : this.n?.range);
    if (label) list.push({ text: `${label}   `, color: p.subtext });
    const what = [];
    if (repo.commits !== null && repo.commits !== undefined) what.push(plural(repo.commits, "commit"));
    if (repo.range || repo.files.length) {
      what.push(plural(repo.files.length, "file"));
      list.push({ text: `${what.join(" · ")}   `, color: p.muted });
      list.push({ text: `+${add}`, color: p.green }, { text: ` −${del}`, color: p.red });
    }
    if ((repo.range || repo.files.length) && (repo.stage === "resolving" || this.reading || (repo.stage === "ready" && this.busy))) list.push({ text: "   reading…", color: p.muted });
    if (repo.commit) list.push({ text: `   ${repo.commit.subject}`, color: p.text });
    const toggles = [
      this.toggleButton("diff-all", "all files", this.allFiles, t, (cx) => this.toggle("all-files", cx)),
      this.toggleButton("diff-side", "side by side", this.sideBySide, t, (cx) => this.toggle("side-by-side", cx)),
      this.toggleButton("diff-wrap", "wrap", this.wrap, t, (cx) => this.toggle("wrap", cx)),
    ];
    return h_flex().w_full().gap(4).items_center().child(div().flex_1().min_w(0).overflow_hidden().child(runs(list, 12, { truncate: true }))).children(toggles);
  }

  fileItem(n, p) {
    const counts = [];
    if (n.added > 0) counts.push({ text: `+${n.added}`, color: alpha(p.green, "d9") });
    if (n.removed > 0) counts.push({ text: ` −${n.removed}`, color: alpha(p.red, "d9") });
    const indent = div().w(6 + n.depth * 14).h(1).flex_shrink_0();
    const row = h_flex().w_full().items_center().child(indent);
    if (n.dir) {
      const open = !this.folded.includes(n.path);
      return row.child(h_flex().w(14).flex_shrink_0().items_center().child(svg(this.icon(open ? "chevron-down" : "chevron-right")).size(11).text_color(p.muted)))
        .child(div().text_size(12.5).text_color(p.subtext).w_full().min_w(0).truncate().child(`${n.name}/`))
        .child(div().flex_1().min_w(0)).child(runs(counts, 11.5));
    }
    const f = this.repo.files[n.file];
    const right = f.added === null && f.status !== "?" ? runs([{ text: "bin", color: p.muted }], 11.5) : runs(counts, 11.5);
    return row.child(h_flex().w(16).flex_shrink_0().items_center().child(runs([{ text: f.status, color: p.status(f.status) }], 11.5)))
      .child(div().text_size(12.5).w_full().min_w(0).truncate().child(n.name))
      .child(div().flex_1().min_w(0)).child(right);
  }

  fileList(p, t) {
    // the renderer may run after the list changed: it keeps the tree it was made for
    const shown = this.shown(), sel = this.selectedRow(), tree = this.repo.tree, cursor = this.cursor;
    const list = v_virtual_list("diff-files", shown.length, LIST_ROW, (i) => String(i), (range) => {
      this.files = { first: range.start, count: range.end - range.start };
      const rows = [];
      for (let i = range.start; i < range.end; i++) {
        const node = tree[shown[i]];
        if (!node) continue;
        rows.push(h_flex().w_full().h(LIST_ROW).gap(8).px(8).items_center().overflow_hidden().cursor_pointer().text_color(t.foreground).rounded(4)
          .when(i === sel, (el) => el.bg(t.selected))
          .when(i !== sel && i === cursor, (el) => el.bg(alpha(t.foreground, "0d")))
          .child(div().flex_1().min_w(0).overflow_hidden().h_full().flex().items_center().child(this.fileItem(node, p))));
      }
      return rows;
    }).track_scroll(this.fileHandle).size_full().on_item_click((key, cx) => {
      const i = Number(key);
      this.cursor = i;
      const folder = this.folderAt(i);
      if (folder) this.fold(folder);
      else {
        this.pickRow(i);
        this.fetchAround(cx);
      }
      this.redraw();
    });
    return div().relative().w_full().h_full().child(list).child(Scrollbar.vertical("diff-files").absolute().inset_0().mode("always"));
  }

  fileBar(f, p) {
    const list = [{ text: `${f.status}  `, color: p.status(f.status) }];
    if (f.oldPath) list.push({ text: `${f.oldPath} → `, color: p.muted });
    const cut = f.path.lastIndexOf("/");
    if (cut >= 0) list.push({ text: f.path.slice(0, cut + 1), color: p.subtext });
    const counts = f.added !== null && f.removed !== null
      ? [{ text: `−${f.removed}`, color: p.red }, { text: `  +${f.added}`, color: p.green }]
      : [{ text: f.status === "?" ? "untracked" : isPicture(f.path) ? "picture" : "binary", color: p.muted }];
    return h_flex().w_full().items_center().p(6).bg(alpha(p.text, "12")).rounded(4).overflow_hidden()
      .child(runs(list, 12)).child(runs([{ text: f.path.slice(cut + 1), color: p.text }], 12).font_semibold())
      .child(div().flex_1().min_w(0)).child(runs(counts, 12));
  }

  // Hidden text that tells, laid out, how wide the code's characters are: a plain one always (it
  // changes with the zoom), others when a diff to wrap has them (each once a font).
  probes() {
    const mono = this.mono();
    if (this.probedFont !== mono) {
      this.probedFont = mono; this.widths = new Map(); this.found = new Map(); this.widthsVersion++; this.probed = 0; this.toMeasure = null;
    }
    const probe = (id, text, take) => div().id(`diff-probe-${mono}-${id}`).flex_shrink_0().whitespace_nowrap().on_size_change((size, cx) => take(size.width, cx)).child(text);
    const list = [probe("cell", "0".repeat(PROBE), (px, cx) => {
      if (px > 0 && px !== this.probed) {
        this.probed = px;
        if (this.wrap) this.redraw();
      }
    })];
    if (this.toMeasure && this.probed > 0) {
      const batch = [...this.toMeasure].slice(0, PROBES);
      for (const cp of batch) {
        list.push(probe(cp, String.fromCodePoint(cp).repeat(PROBE_WIDE), (px, cx) => {
          if (!this.toMeasure?.has(cp) || !(this.probed > 0)) return;
          this.toMeasure.delete(cp);
          this.found.set(cp, px / PROBE_WIDE / (this.probed / PROBE));
          if (this.toMeasure.size) {
            if (batch.every((c) => !this.toMeasure.has(c))) this.redraw();
            return;
          }
          this.widths = new Map([...this.widths, ...this.found]); this.found = new Map(); this.toMeasure = null; this.widthsVersion++;
          this.redraw();
        }));
      }
    }
    return div().absolute().top(0).left(0).w(1).h(1).overflow_hidden().invisible()
      .child(v_flex().items_start().font_family(mono).text_size(CODE).children(list));
  }

  mono() {
    return String(settings()?.font_family || "JetBrains Mono");
  }

  // Runs of a wrapped line, each from where it begins to where the next does, both whole pixels
  // of the screen (a width rounded run by run would drift). The first `gutter` are numbers and
  // the sign.
  fitted(list, gutter) {
    const fit = this.fit;
    if (!fit) return list;
    const px = fit.cell * fit.zoom, out = [];
    let x = 0;
    const put = (r, text, w) => {
      if (w === null) {
        out.push({ ...r, text });
        return;
      }
      const from = Math.round(x);
      x += w * px;
      out.push({ ...r, text, w: (Math.round(x) - from) / fit.zoom });
    };
    list.forEach((r, i) => {
      if (i < gutter) put(r, r.text, r.text.length);
      else for (const text of segments(r.text)) put(r, text, widthOf(fit, text));
    });
    return out;
  }

  // A line's code (piece `part` when wrapping, else what is right of the sideways pan),
  // syntax-coloured, the changed part on a stronger fill.
  code(line, cell, part, tokens, mark, p) {
    const t = line.text;
    // never inside a character of two code units
    const whole = (c) => (c > 0 && c < t.length && (t.charCodeAt(c) & 0xfc00) === 0xdc00 && (t.charCodeAt(c - 1) & 0xfc00) === 0xd800 ? c - 1 : c);
    let s, e;
    if (this.fit) {
      const w = this.wrapped(line)[part];
      [s, e] = w ?? [t.length, t.length];
    } else {
      s = whole(Math.min(this.pan, t.length));
      e = t.length;
    }
    const cuts = new Set([s, e]);
    for (const [a, b] of tokens) {
      cuts.add(whole(a));
      cuts.add(whole(b));
    }
    const change = cell.change && cell.change[0] < cell.change[1] ? cell.change.map(whole) : null;
    if (change) {
      cuts.add(change[0]);
      cuts.add(change[1]);
    }
    const at = [...cuts].filter((c) => c >= s && c <= e).sort((x, y) => x - y);
    const out = [];
    for (let k = 0; k + 1 < at.length; k++) {
      const a = at[k], b = at[k + 1];
      const tok = tokens.find(([x, y]) => x <= a && a < y);
      const color = p.token(tok ? tok[2] : "");
      const bg = change && change[0] <= a && b <= change[1] ? alpha(mark, "47") : null;
      const last = out[out.length - 1];
      if (last && last.color === color && last.bg === bg) last.text += t.slice(a, b);
      else out.push({ text: t.slice(a, b), color, bg });
    }
    return out;
  }

  // A line's wrapped pieces, kept on the line (a long line is drawn as many rows).
  wrapped(line) {
    if (line.wrapFit !== this.fit.key) {
      line.wrapFit = this.fit.key;
      line.pieces = wrapText(line.text, this.fit);
    }
    return line.pieces;
  }

  filled(el, fill) {
    const r = h_flex().w_full().h_full().items_center().child(el);
    return fill ? r.bg(fill) : r;
  }

  endMarker(text, last, p) {
    const color = last ? alpha(p.muted, "b3") : p.border;
    const rule = () => {
      const line = () => div().h(1).w_full().bg(color);
      return v_flex().flex_1().min_w(0).child(line()).when(last, (el) => el.child(div().h(2)).child(line()));
    };
    return h_flex().w_full().gap(12).items_center()
      .child(div().w(4).h(1).flex_shrink_0()).child(rule())
      .child(div().flex_shrink_0().whitespace_nowrap().text_size(last ? 12 : 11.5).text_color(last ? p.subtext : p.muted).child(text))
      .child(rule()).child(div().w(4).h(1).flex_shrink_0());
  }

  diffRow(r, p, t, digits) {
    const repo = this.repo;
    const diffOf = (file) => repo.diffs.get(repo.files[file]?.path)?.ok;
    const num = (n) => (n === null ? " ".repeat(digits) : String(n).padStart(digits));
    switch (r.k) {
      case "file": return this.fileBar(repo.files[r.file], p);
      case "hunk": {
        const ctx = diffOf(r.file)?.hunks[r.hunk]?.context ?? "";
        return runs([{ text: `⋯${" ".repeat(2 * digits + 2)}`, color: p.muted }, { text: ctx, color: p.muted }], 11.5);
      }
      case "notice": return div().text_size(13).text_color(t.muted).whitespace_nowrap().child(`    ${r.text}`);
      case "uni": {
        const hunk = diffOf(r.file)?.hunks[r.hunk], line = hunk?.lines[r.cell.line];
        if (!line) return div();
        const [fill, sign, mark] = p.line(line.kind);
        const list = r.part === 0
          ? [{ text: `${num(line.old)} ${num(line.new)} `, color: p.number }, { text: `${sign} `, color: mark }]
          : [{ text: " ".repeat(2 * digits + 4), color: p.number }];
        list.push(...this.code(line, r.cell, r.part, this.lineTokens(r.file, r.hunk, r.cell.line, line.text), mark, p));
        return this.filled(runs(this.fitted(list, r.part === 0 ? 2 : 1), CODE), fill);
      }
      case "split": {
        const lines = diffOf(r.file)?.hunks[r.hunk]?.lines;
        if (!lines) return div();
        const half = (cell, old) => {
          if (!cell) return div().flex_1().min_w(0).h_full().bg(alpha(p.text, "0b"));
          const line = lines[cell.line];
          const [fill, sign, mark] = p.line(line.kind);
          const pieces = this.fit ? this.wrapped(line).length : 1;
          const list = r.part === 0
            ? [{ text: `${num(old ? line.old : line.new)} `, color: p.number }, { text: `${sign} `, color: mark }]
            : [{ text: " ".repeat(digits + 3), color: p.number }];
          if (r.part < pieces) list.push(...this.code(line, cell, r.part, this.lineTokens(r.file, r.hunk, cell.line, line.text), mark, p));
          return div().flex_1().min_w(0).h_full().overflow_hidden().child(this.filled(runs(this.fitted(list, r.part === 0 ? 2 : 1), CODE), fill));
        };
        return h_flex().w_full().h_full().child(half(r.left, true)).child(div().w(1).h_full().flex_shrink_0().bg(p.border)).child(half(r.right, false));
      }
      case "end": {
        const name = (repo.files[r.file]?.path ?? "").split("/").pop();
        return this.endMarker(r.next ? `end of ${name}  ·  tab for the next file` : `end of ${name}`, false, p);
      }
      case "diffend": {
        const add = repo.files.reduce((n, f) => n + (f.added ?? 0), 0), del = repo.files.reduce((n, f) => n + (f.removed ?? 0), 0);
        return this.endMarker(`end of diff  ·  ${plural(repo.files.length, "file")}  +${add} −${del}`, true, p);
      }
      default: return div();
    }
  }

  diff(p, t, cx) {
    const f = this.repo.files.find((x) => x.path === this.selected);
    if (!f) return muted("pick a file", t);
    const bar = this.fileBar(f, p);
    if (!this.allFiles && isPicture(f.path)) return v_flex().gap(6).w_full().h_full().child(bar).child(this.picturePanel(f, p, t));
    this.layRows(cx);
    const rows = this.rows();
    this.fit = this.repo.rowsFit ?? null;
    if (!rows.length) {
      const d = this.repo.diffs.get(f.path);
      return v_flex().gap(6).w_full().child(bar).child(muted(d?.err ? `can't read it: ${d.err} (Enter reads it again)` : "reading…", t));
    }
    const digits = this.digits();
    const list = v_virtual_list("diff-lines", rows.length, LINE_ROW, (i) => String(i), (range) => {
      const t0 = now();
      this.lines = { first: range.start, count: range.end - range.start };
      const out = [];
      for (let i = range.start; i < range.end; i++) {
        out.push(h_flex().w_full().h(LINE_ROW).gap(8).px(8).items_center().overflow_hidden()
          .when(this.lit !== null && (i === this.lit || i === this.litPair), (el) => el.bg(t.selected))
          .child(div().flex_1().min_w(0).overflow_hidden().h_full().flex().items_center().child(this.diffRow(rows.at(i), p, t, digits))));
      }
      if (this.opts.timing && range.end - range.start > 1) {
        const ms = now() - t0;
        if (ms > (this.slowest ?? -1)) {
          this.slowest = ms;
          this.log(`screen of ${range.end - range.start} rows coloured and built in ${ms} ms`);
        }
      }
      return out;
    }).track_scroll(this.lineHandle).size_full().on_item_click((key, cx) => {
      this.light(Number(key));
      this.redraw();
    });
    const box = div().relative().w_full().flex_1().min_h(0).font_family(this.mono()).child(list)
      .child(Scrollbar.vertical("diff-lines").absolute().inset_0().mode("always"))
      .on_scroll_wheel((e, cx) => {
        if (this.wrap) return;
        const m = e.modifiers ?? {}, d = e.delta ?? {};
        const x = (Number(d.x) || 0) / uiZoom(), y = (Number(d.y) || 0) / uiZoom();
        const dx = m.shift && !x ? y : Math.abs(x) > Math.abs(y) ? x : 0;
        if (!dx) return;
        this.wheel(dx);
        cx.stop_propagation();
        this.redraw();
      });
    return v_flex().gap(6).w_full().h_full().child(bar).child(box).when(!this.wrap, (el) => el.child(this.sideBar(t)));
  }

  // --- pictures ------------------------------------------------------------------------------

  // A picture file's two sides, read once: `old` and `new` each null (none on that side),
  // undefined (being read), { path (under Herdr's folder), w, h, bytes }, { bytes, big } or { err }.
  pictures(f) {
    const repo = this.repo, range = repo.range;
    const all = (repo.pictures ??= new Map());
    let got = all.get(f.path);
    if (got || !range || !this.cx) return got ?? { old: undefined, new: undefined };
    got = { old: undefined, new: undefined };
    all.set(f.path, got);
    const sides = {
      old: f.status === "A" || f.status === "?" ? null : ["blob", `${range.base}:${f.oldPath ?? f.path}`],
      new: f.status === "D" ? null : range.head ? ["blob", `${range.head}:${f.path}`] : ["file", f.path],
    };
    for (const side of ["old", "new"]) {
      if (!sides[side]) {
        got[side] = null;
        continue;
      }
      this.cx.spawn(async () => {
        try {
          got[side] = await this.readPicture(sides[side][0], sides[side][1], f.path);
        } catch (e) {
          got[side] = { err: String(e?.message ?? e) };
        }
        this.redraw();
      });
    }
    return got;
  }

  // One side of a picture: its size and id asked of git (where it runs), its bytes brought here
  // (in base64, as exec returns text) and decoded under Herdr's folder, where image() reads, once
  // a content.
  async readPicture(kind, spec, path) {
    const { dir, machine } = this.place;
    const run = (what) => exec("sh", ["-c", PICTURE_READ, "sh", kind, spec, what], { cwd: dir || undefined, on: machine ?? undefined, timeout: 60000 });
    const info = await run("info");
    const [size, id] = info.stdout.trim().split(/\s+/);
    const bytes = Number(size);
    if (info.code !== 0 || !/^[0-9a-f]{7,}$/.test(id ?? "") || !(bytes >= 0)) return { err: failure(info) || "git doesn't have it" };
    if (bytes > PICTURE_MAX) return { bytes, big: true };
    const ext = (path.match(PICTURE)?.[1] ?? "png").toLowerCase();
    const name = `${id}.${ext}`;
    let px = picturesKept.get(name);
    if (!px) {
      const r = await run("data");
      if (r.code !== 0) return { err: failure(r) };
      const folder = `${appHome()}/.glisk-cache/diff`;
      await exec("mkdir", ["-p", folder]);
      const tmp = `${folder}/${name}.${now()}.b64`;
      await writeTextFile(tmp, r.stdout.trim(), null);
      const d = await exec("python3", ["-c", PICTURE_DECODE, tmp, `${folder}/${name}`]);
      if (d.code !== 0) return { err: failure(d) };
      const [w, h] = d.stdout.trim().split(/\s+/).map(Number);
      picturesKept.set(name, (px = [w || 0, h || 0]));
    }
    return { path: `.glisk-cache/diff/${name}`, w: px[0], h: px[1], bytes };
  }

  // A picture file in the diff's place: added, removed (marked so), or before and after side by
  // side (one above the other when narrow), each with its size in pixels and in bytes, fitted
  // to its half; clicked, shown large.
  picturePanel(f, p, t) {
    const got = this.pictures(f);
    const z = uiZoom();
    const W = Math.max(120, this.paneWidth > 0 ? this.paneWidth / z : this.size.width - this.treeWidth - 12);
    // (the pane less its file's bar)
    const H = Math.max(120, (this.paneHeight > 0 ? this.paneHeight / z : this.size.height - 40) - 44);
    const sides = [];
    if (got.old !== null) sides.push(["old", got.old]);
    if (got.new !== null) sides.push(["new", got.new]);
    const two = sides.length === 2, narrow = two && W < 560;
    const boxW = two && !narrow ? (W - 16) / 2 : W, boxH = (two && narrow ? (H - 16) / 2 : H) - 26;
    const word = (side) => (!two ? (side === "old" ? "removed" : f.status === "?" ? "untracked" : "added") : side === "old" ? "before" : "after");
    const colour = (side) => (!two ? (side === "old" ? p.red : p.green) : p.subtext);
    const one = ([side, pic]) => {
      const head = [{ text: word(side), color: colour(side) }];
      if (pic?.w > 0) head.push({ text: `   ${pic.w} × ${pic.h} px`, color: p.subtext });
      if (pic?.bytes >= 0) head.push({ text: `   ${bytesText(pic.bytes)}`, color: p.muted });
      let body;
      if (pic === undefined) body = muted("reading…", t);
      else if (pic.err) body = div().text_size(12).text_color(t.ansi3).child(`can't read it: ${pic.err}`);
      else if (pic.big) body = muted(`too large to show here (over ${bytesText(PICTURE_MAX)})`, t);
      else {
        const pw = pic.w > 0 ? pic.w : boxW, ph = pic.h > 0 ? pic.h : boxH;
        // fitted; a small one (an icon) drawn larger, up to 8 times
        const k = Math.max(0.01, Math.min(boxW / pw, boxH / ph, Math.max(1, Math.min(8, 160 / Math.max(pw, ph)))));
        const dw = Math.max(1, Math.round(pw * k)), dh = Math.max(1, Math.round(ph * k));
        const edge = side === "old" && !two ? p.red : side === "new" && !two ? p.green : p.border;
        body = div().id(`diff-picture-${side}`).cursor_pointer().hover((s) => s.opacity(0.85)).rounded(4).border_1().border_color(edge)
          .bg(alpha(p.text, "0d")).overflow_hidden().when(side === "old" && !two, (e) => e.opacity(0.6))
          .child(image(pic.path).w(dw).h(dh))
          .on_click((_e, cx) => {
            cx.stop_propagation();
            this.opts.picture?.(pic.path, cx);
          });
      }
      return v_flex().gap(6).w(boxW).min_w(0).items_start().child(runs(head, 12)).child(body);
    };
    return (narrow ? v_flex() : h_flex().items_start()).gap(16).w_full().flex_1().min_h(0).overflow_hidden().pt(4).children(sides.map(one));
  }

  // Lights row `i` up, and its pair: the line it was compared with (unified), until another is
  // clicked. Side by side, a row already holds both.
  light(i) {
    const rows = this.rows(), r = rows.at(i);
    this.lit = i; this.litPair = null;
    if (!r || r.k !== "uni") return;
    const lines = this.repo.diffs.get(this.repo.files[r.file]?.path)?.ok?.hunks[r.hunk]?.lines;
    if (!lines) return;
    const at = r.cell.line, kind = lines[at].kind;
    if (kind === " ") return;
    let start = at;
    while (start > 0 && lines[start - 1].kind !== " " && !(lines[start - 1].kind === "+" && lines[start].kind === "-")) start--;
    let after = start;
    while (after < lines.length && lines[after].kind === "-") after++;
    let end = after;
    while (end < lines.length && lines[end].kind === "+") end++;
    const pair = kind === "-" ? (at - start < end - after ? after + (at - start) : null) : at - after < after - start ? start + (at - after) : null;
    if (pair === null) return;
    for (let d = -4000; d <= 4000; d++) {
      const q = rows.at(i + d);
      if (q && q.k === "uni" && q.file === r.file && q.hunk === r.hunk && q.cell.line === pair && q.part === 0) {
        this.litPair = i + d;
        return;
      }
    }
  }

  // The sideways scroll's bar, under the diff: drag its thumb or press its track.
  sideBar(t) {
    const longest = this.longestLine(), cols = this.codeCols();
    if (longest <= cols) return div();
    const span = Math.max(1, Math.min(PAN_MAX, longest - cols)), share = cols / (cols + span), at = Math.min(1, this.pan / span);
    const thumb = Math.max(share * 100, 4);
    return div().px(8).w_full().flex_none().child(div().id("diff-side-bar").relative().w_full().h(10)
      .on_mouse_down("left", (e, cx) => {
        if (!e.bounds) return;
        this.sideDrag = { x: e.bounds.x, width: Math.max(1, e.bounds.width), span };
        this.dragSide(e.position.x, cx);
        cx.stop_propagation();
      })
      .child(div().absolute().top(3).h(4).w_full().rounded(2).bg(alpha(t.foreground, "10")))
      .child(div().absolute().top(2).h(6).rounded(3).bg(alpha(t.foreground, "55")).left(`${at * (100 - thumb)}%`).w(`${thumb}%`)));
  }

  dragSide(x, cx) {
    const d = this.sideDrag;
    if (!d) return;
    this.pan = Math.round(Math.max(0, Math.min(1, (x - d.x) / d.width)) * d.span);
    this.panPart = 0;
    this.redraw();
  }

  longestLine() {
    let most = 0;
    const one = (d) => {
      if (!d?.ok) return;
      if (d.ok.longest === undefined) {
        let n = 0;
        for (const h of d.ok.hunks) for (const l of h.lines) if (l.text.length > n) n = l.text.length;
        d.ok.longest = n;
      }
      most = Math.max(most, d.ok.longest);
    };
    if (this.allFiles) for (const d of this.repo.diffs.values()) one(d);
    else one(this.repo.diffs.get(this.selected));
    return most;
  }

  body(p, t, cx) {
    const repo = this.repo;
    if (repo.stage === "failed" && !repo.files.length) return div().text_size(13).text_color(t.ansi3).child(repo.why ?? "can't read it");
    if (!repo.files.length) return muted(repo.range ? "no changes in this range" : "reading…", t);
    const narrow = this.size.width > 0 && this.size.width < NARROW;
    const files = this.fileList(p, t), diff = this.diff(p, t, cx);
    // the diff's width (its rows take all of it) is what lines are wrapped to
    const diffPane = div().id("diff-pane").size_full().min_w(0).overflow_hidden().flex().flex_col()
      .on_size_change((size, cx) => {
        if (size.width > 0 && size.width !== this.paneWidth) {
          this.paneWidth = size.width;
          if (this.wrap) this.redraw();
        }
        // (a picture is fitted to the pane's height)
        if (size.height > 0 && size.height !== this.paneHeight) {
          this.paneHeight = size.height;
          if (isPicture(this.selected ?? "")) this.redraw();
        }
      });
    if (narrow) {
      return v_resizable("diff-files-top").w_full().flex_1().min_h(0)
        .on_resize((sizes, cx) => {
          this.treeHeight = sizes[0] / uiZoom();
          this.keepSettings();
          this.redraw();
        })
        .child(resizable_panel().size(this.treeHeight * uiZoom()).size_range(60 * uiZoom()).child(div().size_full().pb(8).child(files)))
        .child(resizable_panel().child(diffPane.child(diff)));
    }
    return h_resizable("diff-files-left").w_full().flex_1().min_h(0)
      .on_resize((sizes, cx) => {
        this.treeWidth = sizes[0] / uiZoom();
        this.keepSettings();
        this.redraw();
      })
      .child(resizable_panel().size(this.treeWidth * uiZoom()).size_range(140 * uiZoom(), 900 * uiZoom()).child(div().size_full().pr(12).child(files)))
      .child(resizable_panel().child(diffPane.child(diff)));
  }

  render() {
    const cx = this.cx;
    const t = theme(), p = this.palette(t);
    let root = v_flex().id("diff").size_full().min_h(0).min_w(0).relative().gap(8).text_color(t.foreground).text_size(13)
      .on_mouse_down("left", () => {
        this.sideDrag = null;
      })
      .on_mouse_move((e, cx) => this.dragSide(e.position.x, cx)).on_mouse_up("left", () => {
        this.sideDrag = null;
      })
      // a release outside the view never arrives here: leaving the view ends the drag
      .on_hover((over) => {
        if (!over) this.sideDrag = null;
      })
      .on_size_change((size, cx) => {
        const z = uiZoom(), s = { width: size.width / z, height: size.height / z };
        if (s.width !== this.size.width || s.height !== this.size.height) {
          this.size = s;
          this.redraw();
        }
      });
    if (!this.started) return root.child(muted("loading…", t));
    if (this.repo.stage === "failed" && this.repo.files.length) root = root.child(div().text_size(12).text_color(t.ansi3).child(this.repo.why ?? ""));
    return root.child(this.summary(p, t)).child(this.body(p, t, cx)).child(this.probes());
  }
}
