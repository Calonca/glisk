// glisk: one small UI written in the glisk language, drawn with its data.
//
// Props:
//   widget   path of a .glisk file (on this computer)
//   source   the widget's text itself (instead of `widget`)
//   data     the data: an object, or the path of a .json file (none for `@name`: its source)
//   params   a library widget's parameters, as {"dir": "...", ...}
//   glisk   the glisk program (default: `glisk` on PATH)
//   timing   log the time from a click to the new render (for measuring)
//   tree     a shown tree already made (`glisk herdr ... > tree.json`): drawn without the program
// props().dir (set by the mod bench) is a folder whose glisk.json holds the same keys.
// props().picture is a picture to show large, alone (a dialog render.js opens for a clicked one).
// props() {dir, glisk, state} (a mod bench: a test host that runs this file on its own): the
// run folder is a library of one widget, `mod`; the glisk program runs there with it as its
// library (the package's relative paths are the run's), its source again every `every` seconds;
// the widget fills the pane (full, no hint bar); `state` the states it starts with; its pictures
// under bench/ in Herdr's folder, its icons in mods/bench/icons; .glisk-cache/busy holds 1 while
// the tree shown is not finished (a picture waits for it).
//
// image() loads only files under Herdr's own folder, so a picture at an absolute path is copied
// into `.glisk-cache` there (named by a hash of its path, copied again when the file is newer).
//
// A library widget's data from its source is kept in a file under `.glisk-cache` (a large diff
// does not fit in one program argument), and binding reads it from there.
//
// The widget is bound here, in this process: `glisk js` gives it compiled to a JavaScript module
// (again on each refresh; written to .compiled/<hash>.js in this folder and imported, once per
// text; it binds with rt.js), the data is read once per fetch, and a click on a button,
// toggle or list row (or a key) only binds again with the new state, with lists' rows bound as
// they come into view. A glisk without `js` (older) binds its `glisk ir` with bind.js; one
// without `ir` either binds through `glisk herdr`. A button that sends a message has no agent to go to
// here: the message is only logged. A button that runs an action runs it through `glisk act`
// (a library widget's package): an action that gives data, or fills one part of it, writes the
// data file; any other is followed by fetching the data again (`refresh` only fetches, keeping
// the parts actions filled). The button draws pressed meanwhile. `expand` shows the widget's
// full-screen form in this pane, with one muted line at the top to go back (or Esc), and the
// widget's hint bar at the bottom. Keys reach the widget once it is clicked (it takes the focus):
// full screen all of them, else only the arrows and page keys. A host with an agent (facts)
// passes its own onSend to renderTree.

import { View, div, image } from "gpui-kit";
import { v_flex, h_flex, VirtualListScrollHandle } from "gpui-base";
import { exec, props, closeOverlay, setShared, readTextFile, writeTextFile, theme, appHome, checking, settings, home } from "herdr";
import { DiffView, DiffCtrl, findDiff, showPicture, CanvasView, ownCanvas, userMoved, userMoves, toEnd, pictureView, renderTree, rowsWanted, handleKey, tabTo, syncLists, syncInputs, followedAtEnd, listEnds, noteFollowEnds, findNode, clickNode, dragRoot, dragPreview, dragging, cancelDrag } from "./render.js";
import { bind, warmUp, states, keptStates, forgetUnfinished } from "./rt.js";

// the machine's zone at a time, in seconds east of UTC (`local(t)`)
const localZone = (t) => -new Date(t * 1000).getTimezoneOffset() * 60;

// A tree as text, to see a tick's tree is the same; null when it holds what text cannot show
// (a list's rows built when drawn, a function)
function treeText(tree) {
  let ok = true;
  const text = JSON.stringify(tree, (_k, v) => {
    if (typeof v === "function") ok = false;
    return v;
  });
  return ok ? text : null;
}

// what render.js writes on a canvas node while drawing it (not the canvas's content)
const DRAWN_KEYS = new Set(["drawnAt", "slow", "looping", "wantsMore", "later"]);

// `text` is `old` (the JSON of `data`, an object) with items added at the end of its last key's
// list: {data, key, added}, the old items the same objects; else null
function appended(old, text, data) {
  if (!old || !text || text.length <= old.length || !data || typeof data !== "object" || Array.isArray(data)) return null;
  const key = Object.keys(data).at(-1);
  if (key === undefined || !Array.isArray(data[key]) || !data[key].length) return null;
  // where a text's last list closes: `]` then `}` at its end (spaces between)
  const closing = (t) => {
    let e = t.length - 1;
    const ws = () => { while (e >= 0 && " \n\r\t".includes(t[e])) e--; };
    ws();
    if (t[e] !== "}") return -1;
    e--;
    ws();
    return t[e] === "]" ? e : -1;
  };
  const a = closing(old), b = closing(text);
  if (a < 0 || b < 0 || b <= a) return null;
  const head = old.slice(0, a);
  if (!text.startsWith(head)) return null;
  const rest = text.slice(a, b).trimStart();
  if (!rest.startsWith(",")) return null;
  let added;
  try {
    added = JSON.parse("[" + rest.slice(1) + "]");
  } catch {
    return null;
  }
  if (!added.length) return null;
  return { data: { ...data, [key]: data[key].concat(added) }, key, added: added.length };
}

export default class Glisk extends View {
  init(p, cx) {
    // (this view's own: what a canvas's own view sets redraws this one too, `wakeMe`)
    this.acx = cx;
    this.tree = null;
    this.inputs = new Map(); // the widget's text boxes, by id (render.js syncInputs)
    this.pans = new Map(); // the widget's sideways scroll, kept across its lists
    this.views = new Map(); // each panned canvas's view: {x, y, k}
    this.form = {}; // what render.js keeps for this showing of the widget (formOf)
    this.error = null;
    this.state = {};
    this.busy = new Set();
    this.full = false;
    this.focus = cx.focus_handle();
    // a clicked picture shown large (render.js showLarge): this view is that dialog, no widget
    this.picture = props()?.picture ?? null;
    if (this.picture) {
      this.openedAt = Date.now();
      // (the keyboard, for Escape: the widget behind keeps it otherwise)
      cx.timer.after(1, () => this.focus.focus());
      return;
    }
    bindTab(cx);
    // a scroll handle per list, made outside render and kept across trees
    this.handles = new Map();
    this.bench = !!props()?.dir && !props()?.glisk;
    // the mod bench's host: a run folder (see the top)
    this.runDir = props()?.dir && props()?.glisk ? props().dir : null;
    if (this.runDir) {
      this.full = true;
      const st = props().state;
      if (st && typeof st === "object") this.state = { ...st };
    }
    if (this.runDir && checking()) return;
    cx.spawn(async (cx) => {
      try {
        this.opts = await this.options(props() ?? p);
      } catch (e) {
        this.error = String(e?.message ?? e);
        return cx.notify();
      }
      // (the timer first: a first refresh Herdr cut off, a long first bind, ended this task, and
      // the source never ran again)
      // a run folder's source again every `every` seconds (the states kept)
      const every = Number(this.pkg?.every) || 0;
      if (this.runDir && this.fromSource() && every >= 0.25) {
        // one fetch at a time; one Herdr cut off (a bind too long) never ends, so after 20 s the
        // next goes ahead
        cx.timer.every(every * 1000, (cx) => {
          if (this.fetchingSince && Date.now() - this.fetchingSince < 20000) return;
          // (not between keys: a refresh landing mid-typing made that key's bind wait for its own,
          // 358 ms; it goes once the typing has paused, at most a few seconds late)
          if (Date.now() - (this.typedAt ?? 0) < 800 && Date.now() - (this.lastFetch ?? 0) < 4000) return;
          this.lastFetch = Date.now();
          const mine = (this.fetchingSince = Date.now());
          cx.spawn(async (cx) => {
            try {
              await this.refresh(cx, true);
            } finally {
              if (this.fetchingSince === mine) this.fetchingSince = 0;
            }
          });
        });
      }
      const first = (this.fetchingSince = Date.now());
      try {
        await this.refresh(cx);
      } finally {
        if (this.fetchingSince === first) this.fetchingSince = 0;
      }
    });
  }

  async options(p) {
    if (this.runDir) {
      const src = await this.g(["source", "@mod"]);
      this.pkg = src.code === 0 ? JSON.parse(src.stdout || "{}") : {};
      // without a source in the package: mod.json as it is
      const fromSource = !!(this.pkg.run || this.pkg.host);
      return { widget: "@mod", glisk: p.glisk, timing: true, ...(fromSource ? {} : { data: `${this.runDir}/mod.json` }) };
    }
    if (!p?.dir) return p ?? {};
    const text = await readTextFile(`${p.dir}/glisk.json`);
    if (!text) throw new Error(`cannot read ${p.dir}/glisk.json`);
    return JSON.parse(text);
  }

  // Copies the tree's absolute pictures into the cache, in one program run.
  async cache(tree) {
    const paths = [];
    const walk = (n) => {
      if ((n.k === "image" || n.k === "picture") && n.path.startsWith("/")) paths.push(n.path);
      // a lazy list's rows: only a short list's (pictures are not in long ones), and only when its
      // rows can hold a picture (building rows to look costs as much as drawing them; a compiled
    // widget's list has no template to look into: any picture in the widget counts)
      if (n.lazy && (n.template ? hasImage(n.template) : this.imagesIn)) for (let i = 0; i < Math.min(n.count, 500); i++) walk(n.row(i));
      (n.kids ?? []).forEach(walk);
    };
    walk(tree);
    this.cached ??= new Map();
    const todo = paths.filter((p) => !this.cached.has(p));
    if (!todo.length || checking()) return;
    const dir = `${appHome()}/.glisk-cache`;
    const pairs = todo.flatMap((p) => [p, `${dir}/${cacheName(p)}`]);
    const r = await exec("python3", ["-c", COPY, dir, ...pairs]);
    if (r.code === 0) todo.forEach((p) => this.cached.set(p, `.glisk-cache/${cacheName(p)}`));
  }

  // The glisk program; for a run folder, there with it as its library.
  g(args) {
    const glisk = this.opts?.glisk ?? props()?.glisk ?? "glisk";
    return this.runDir ? exec(glisk, [...args, "--library", this.runDir], { cwd: this.runDir, timeout: 25000 }) : exec(glisk, args);
  }

  // The library widget's data file, one per widget and parameters.
  // The widget's kept states (`state open = {} kept`): one file per widget and its parameters.
  // (a run folder: .glisk-kept.json in it, so a bench run started again finds them)
  keptFile() {
    if (this.runDir) return `${this.runDir}/.glisk-kept.json`;
    const o = this.opts ?? {};
    return `${appHome()}/.glisk-cache/kept-${cacheName(String(o.widget) + JSON.stringify(o.params ?? {}))}.json`;
  }

  async loadKept() {
    try {
      if (this.runDir) {
        const r = await exec("cat", [this.keptFile()]);
        this.keptText = r.code === 0 ? r.stdout : null;
      } else this.keptText = await readTextFile(this.keptFile());
      const kept = this.keptText ? JSON.parse(this.keptText) : {};
      if (kept && typeof kept === "object") this.state = { ...kept, ...this.state };
    } catch (e) {
      this.keptText = null;
    }
  }

  // After a state changed: the kept ones written when they differ from what is stored, one write
  // at a time (a click may set several states), always the latest.
  saveKept(cx) {
    if (!this.ir || checking()) return;
    const kept = keptStates(this.ir, states(this.ir, this.state));
    if (!Object.keys(kept).length) return;
    this.keptWanted = JSON.stringify(kept);
    if (this.keptWriting || this.keptWanted === this.keptText) return;
    this.keptWriting = true;
    cx.spawn(async () => {
      try {
        await exec("mkdir", ["-p", `${appHome()}/.glisk-cache`]);
        while (this.keptWanted !== this.keptText) {
          const text = this.keptWanted;
          // (a run folder is outside Herdr's own: written by the shell)
          if (this.runDir) {
            await exec("sh", ["-c", 'printf %s "$1" > "$0"', this.keptFile(), text]);
            this.keptText = text;
            continue;
          }
          try {
            await writeTextFile(this.keptFile(), text, this.keptText ?? null);
          } catch (e) {
            // another view of the same widget wrote it: write ours over what is there now
            await writeTextFile(this.keptFile(), text, await readTextFile(this.keptFile()));
          }
          this.keptText = text;
        }
      } catch (e) {
        console.log(`glisk: keeping the states failed: ${e?.message ?? e}`);
      } finally {
        this.keptWriting = false;
      }
    });
  }

  dataFile() {
    const o = this.opts;
    return `${appHome()}/.glisk-cache/data-${cacheName(String(o.widget) + JSON.stringify(o.params ?? {}))}.json`;
  }

  params() {
    return Object.entries(this.opts.params ?? {}).flatMap(([k, v]) => ["--param", `${k}=${v}`]);
  }

  // A library widget (`@name`) without data takes it from its own source, into the data file;
  // `fetch` false binds the data already there.
  fromSource() {
    const o = this.opts;
    return !o.source && o.data == null && String(o.widget ?? "").startsWith("@");
  }

  async fetchData() {
    const file = this.dataFile();
    const prev = this.haveData ? ["--previous", file] : [];
    const r = await this.g(["data", this.opts.widget, ...this.params(), ...prev, "--out", file]);
    if (r.code !== 0) throw new Error((r.stderr || r.stdout).trim().split("\n")[0]);
    this.haveData = true;
  }

  // `fetch`: run the source again; `reread`: the data changed (fetched, or an action wrote it),
  // so read it again; else only bind again (a state changed). `again`: lists start where `at` says.
  // `tick`: a `tick`'s rebind; a tree that came out the same is not drawn again (a cat's 10 ticks a
  // second whose blink changes once in 40: each redraw risked Herdr's "interrupted" banner)
  // Bound once before the first fetch: no data, `loading` true (any failure left to the fetch)
  async firstLook(cx) {
    try {
      await this.loadIr();
      if (this.keptText === undefined) await this.loadKept();
      if (!this.ir) return;
      this.tree = this.bindNow({}, { now: Date.now() / 1000, zone: localZone, loading: true, full: this.full, width: this.width > 0 ? Math.floor(this.width) : undefined, height: this.height > 0 ? Math.floor(this.height) : undefined, budget: 25 });
      if (this.tree?.unfinished) this.tree = null;
      cx.notify();
    } catch {
      this.tree = null;
    }
  }

  async refresh(cx, fetch = true, again = false, reread = fetch, tick = false) {
    const o = this.opts;
    try {
      if (this.fromSource() && (fetch || !this.haveData) && !checking()) {
        // the first fetch: the widget drawn first with no data and `loading` true ("Loading…",
        // not its empty line, nor nothing, while a slow source runs)
        if (!this.tree && !this.dataRead && !this.noIr && !o.tree) await this.firstLook(cx);
        await exec("mkdir", ["-p", `${appHome()}/.glisk-cache`]);
        await this.fetchData();
      }
      if (o.tree && !Object.keys(this.state).length) {
        const text = typeof o.tree === "string" ? await readTextFile(o.tree) : JSON.stringify(o.tree);
        this.tree = JSON.parse(text);
        this.error = null;
      } else {
        this.irChanged = this.dataChanged = false;
        if (!this.noIr && (fetch || !this.ir)) await this.loadIr();
        // the first time: the states this widget keeps, as they were left
        if (!this.noIr && this.keptText === undefined) await this.loadKept();
        if (this.noIr) await this.herdrTree();
        else {
          if (reread || this.data === undefined) await this.loadData();
          // fetched again and nothing changed (the source's output, the program): the tree shown
          // stays (states and ticks bind through refresh(cx, false))
          if (fetch && !again && this.tree && !this.tree.unfinished && !this.irChanged && !this.dataChanged && this.boundAt) {
            cx.notify();
            if (this.acx && this.acx !== cx) try { this.acx.notify(); } catch {}
            return;
          }
          const t0 = Date.now();
          if (!this.bindSince) this.bindSince = t0;
          // a bind Herdr cuts off (too long in one call) never returns: after 1 s the next goes
          // on, the walks it stopped mid-step started again (not its part taken as the answer;
          // the busy mark kept on). Three in a row: left until the next change.
          const guard = {};
          this.bindGuard = guard;
          cx.timer.after(1000, (cx) => {
            if (this.bindGuard !== guard) return;
            this.bindGuard = null;
            this.cutOff = (this.cutOff ?? 0) + 1;
            // (the fetch it was part of never ends: the next one may go)
            this.fetchingSince = 0;
            console.log(`glisk: a bind was cut off (${this.cutOff}); binding again`);
            forgetUnfinished();
            if (this.cutOff <= 3) cx.spawn(async (cx) => this.refresh(cx, false));
          });
          // wrapped rows are measured 25 ms at a time: the rest on the next frames
          const tree = this.bindNow(this.data, { now: Date.now() / 1000, zone: localZone, loading: !this.dataRead, full: this.full, width: this.width > 0 ? Math.floor(this.width) : undefined, height: this.height > 0 ? Math.floor(this.height) : undefined, budget: 25 });
          this.bindGuard = null;
          if (!tree.unfinished) this.cutOff = 0;
          // not done in its time (long lists being filtered): the tree shown stays, and the next
          // frame binds again, going on where this one stopped
          if (tree.unfinished) {
            this.slowBind = true;
            // (`drawable`: a search's rows so far, drawn now in place of the last query's)
            if (!this.tree || this.tree.unfinished || tree.drawable) this.tree = tree;
            const turn = (this.workTurn = (this.workTurn ?? 0) + 1);
            cx.timer.after(1, (cx) => { if (turn === this.workTurn) cx.spawn(async (cx) => this.refresh(cx, false)); });
          } else {
            // how long the bind took, over all its frames: typing waits for a pause when long
            this.slowBind = Date.now() - this.bindSince > 40;
            this.bindSince = 0;
            if (tick && this.tree && !this.tree.unfinished) {
              const text = treeText(tree);
              if (text != null && text === this.treeText) return;
              this.treeText = text;
            } else this.treeText = undefined;
            this.tree = tree;
            this.boundAt = Date.now();
          }
          // while idle, the columns a click may want next (other sort keys) are worked out
          if (!this.warming) {
            this.warming = true;
            const step = (cx) => {
              if (warmUp(5)) cx.timer.after(30, step);
              else this.warming = false;
            };
            cx.timer.after(60, step);
          }
          if (o.timing) console.log(`glisk: bound in ${Date.now() - t0} ms${tree.unfinished ? " (unfinished: going on)" : this.tree.measure ? " (measuring the rest)" : ""}`);
          if (!tree.unfinished) emptyRows(tree, (this.emptySaid ??= new Set()));
          this.error = null;
          if (this.tree.measure) this.measureLater(cx, this.tree);
        }
      }
    } catch (e) {
      this.error = String(e?.message ?? e);
    }
    if (this.tree) {
      await this.cache(this.tree);
      const walk = (n) => {
        if (n.k === "list" && !this.handles.has(n.id)) this.handles.set(n.id, VirtualListScrollHandle.new());
        (n.kids ?? []).forEach(walk);
      };
      walk(this.tree);
      this.syncCanvases(cx);
      this.syncDiffs(cx);
      syncInputs(this.tree, this.inputs, this.treeOpts(), cx);
      syncLists(this.tree, this.treeOpts(), { again, later: (fn) => cx.timer.after(20, (cx) => { fn(cx); cx.notify(); }) });
      this.endsSoon(cx);
      this.timersSoon(cx);
      this.whensNow(cx);
      this.rowsLater(cx, this.tree);
    }
    if (this.clickAt) this.treeMs = Date.now() - this.clickAt;
    if (this.ir) this.ticking(cx);
    // the mod bench: .glisk-cache/busy holds 1 while the tree shown is not finished (a long walk
    // or filter going on over frames), so a picture waits for the finished tree
    if (this.runDir && !checking()) {
      const busy = !this.tree || !!this.tree.unfinished;
      if (busy !== this.busyMark) {
        this.busyMark = busy;
        await exec("sh", ["-c", 'echo "$1" > "$0"', `${appHome()}/.glisk-cache/busy`, busy ? "1" : "0"]);
      }
    }
    cx.notify();
    if (this.acx && this.acx !== cx) try { this.acx.notify(); this.acx.timer.after(1, (c) => c.notify()); } catch {}
  }

  // `tick N`: binds again every N seconds with the clock moved on (no commands run), while the
  // widget is the one shown; one timer at a time.
  ticking(cx) {
    const s = Number(this.ir?.tick);
    if (!(s >= 0.05) || this.ticks) return;
    this.ticks = true;
    const turn = (this.tickTurn = (this.tickTurn ?? 0) + 1);
    const next = (cx) => {
      if (turn !== this.tickTurn || !(Number(this.ir?.tick) >= 0.05)) {
        this.ticks = false;
        return;
      }
      cx.spawn(async (cx) => this.refresh(cx, false, false, false, true));
      cx.timer.after(Number(this.ir.tick) * 1000, next);
    };
    cx.timer.after(s * 1000, next);
  }

  // A list whose rows are slow to bind draws the ones a frame had no time for as gaps; while the
  // tree is shown, another frame comes for them (checked every 50 ms once a list was that slow,
  // so scrolling to rows not bound yet fills them too; given up after a second if none is).
  rowsLater(cx, tree) {
    const t0 = Date.now();
    const step = (cx) => {
      if (this.tree !== tree) return;
      const want = rowsWanted(tree);
      if (want === "more") cx.notify();
      if (want || Date.now() - t0 < 1000) cx.timer.after(50, step);
    };
    cx.timer.after(50, step);
  }

  // Measures a tree's wrapped rows over the next frames, while it is still the one shown.
  measureLater(cx, tree) {
    const t0 = Date.now();
    const step = (cx) => {
      if (this.tree !== tree || !tree.measure) return;
      // a followed list at its end stays there as its rows grow to their measured heights
      // (not when the wheel or a key moved it since: scrolled up, it stays)
      const ends = followedAtEnd(tree, this.treeOpts()), moved = userMoves;
      if (ends.length) cx.timer.after(20, (cx) => { if (moved === userMoves) ends.forEach(toEnd); cx.notify(); });
      const done = tree.measure(25);
      // (and at once, so the frame drawn with the new heights is already at the end: measured
      // from the end back, the rows above grew and the first frames showed mid-transcript)
      ends.forEach(toEnd);
      if (done) {
        tree.measure = null;
        if (this.opts?.timing) console.log(`glisk: all rows measured ${Date.now() - t0} ms later`);
      } else cx.timer.after(16, step);
      cx.notify();
    };
    cx.timer.after(16, step);
  }

  widgetArgs() {
    const o = this.opts;
    return o.source ? ["-e", o.source] : [o.widget];
  }

  // The widget compiled to JavaScript (`glisk js`): written to .compiled/<hash of the text>.js
  // in this mod's folder (it imports ../rt.js), imported, and kept per hash. `this.mod` binds,
  // `this.ir` (its `ir`: states, tick, about) is what the rest reads. An older glisk without
  // `js` gives the IR for bind.js (`glisk ir`); one without `ir` either binds through
  // `glisk herdr`.
  async loadIr() {
    if (checking()) return;
    if (!this.noJs) {
      const r = await this.g(["js", ...this.widgetArgs()]);
      if (r.code === 0) {
        // the same text: the same module (a bind with nothing new is left out)
        if (r.stdout === this.modText && this.mod) return;
        if (r.stdout !== this.badJs) {
          try {
            this.useMod(await compiledModule(r.stdout), r.stdout);
            return;
          } catch (e) {
            // (rt.js older or newer than the program: the IR still binds; this text not tried again)
            this.badJs = r.stdout;
            console.log(`glisk: the compiled widget did not load (${e?.message ?? e}); binding its IR`);
          }
        }
      } else {
        const msg = (r.stderr || r.stdout).trim();
        if (!/no command `js`/.test(msg)) throw new Error(msg.split("\n")[0]);
        this.noJs = true;
      }
    }
    const r = await this.g(["ir", ...this.widgetArgs()]);
    if (r.code === 0) {
      if (r.stdout === this.modText && this.mod) return;
      const ir = JSON.parse(r.stdout);
      this.useMod({ ir, bind: (data, st, env) => bind(ir, data, st, env) }, r.stdout);
      return;
    }
    const msg = (r.stderr || r.stdout).trim();
    if (/no command `ir`/.test(msg)) {
      this.noIr = true;
      return;
    }
    throw new Error(msg.split("\n")[0]);
  }

  useMod(m, text) {
    this.mod = m;
    this.ir = m.ir;
    this.modText = text;
    this.irChanged = true;
    // (a compiled widget has no `root` to look into: its code says whether it reads `now` or
    // walks; a walk is taken to read every state)
    if (this.ir.root) {
      this.walkStateNames = walkStates(this.ir);
      this.readsNow = JSON.stringify(this.ir.root).includes('["name","now"]');
    } else {
      this.walkStateNames = new Set(text.includes("cwalk(") ? (this.ir.states ?? []).map((s) => s.name) : []);
      this.readsNow = text.includes("E.now");
      this.imagesIn = /k: "(image|picture)"/.test(text);
    }
  }

  // The widget bound with `data` and the states now.
  bindNow(data, env) {
    return this.mod.bind(data, states(this.ir, this.state), env);
  }

  // The data: the source's (fetched into the data file), a .json file, or the object given.
  // Data not from the source is checked against the widget once, as `glisk herdr` did.
  async loadData() {
    const o = this.opts;
    let file = null;
    if (this.fromSource()) file = this.haveData ? this.dataFile() : null;
    else if (typeof o.data === "string") file = o.data;
    if (file) {
      const t0 = Date.now();
      const r = await exec("cat", [file]);
      if (r.code !== 0) throw new Error(`cannot read ${file}`);
      const t1 = Date.now();
      // the same text read again: the same object (a bind with nothing new is left out)
      if (r.stdout === this.dataText && this.data !== undefined) return;
      // the text the last one was with items added to its last list (a log read again, lines
      // added): only those parsed, the old items kept as they were (15,000 lines parsed and
      // compared every second took 200-300 ms)
      const grown = appended(this.dataText, r.stdout, this.data);
      this.dataText = r.stdout;
      this.dataChanged = true;
      if (grown) {
        this.data = grown.data;
        this.keyTexts?.delete(grown.key);
        this.dataRead = true;
        if (o.timing) console.log(`glisk: data read ${t1 - t0} ms (${r.stdout.length} bytes), ${grown.added} items added, parsed ${Date.now() - t1} ms`);
        return;
      }
      // each key whose value reads the same as before keeps its object, so what the widget
      // worked out from it is kept (an action's detail written beside 3,000 commits: their lanes
      // were worked out again, and Herdr cut the bind off)
      const next = JSON.parse(r.stdout || "{}");
      const was = this.data, texts = (this.keyTexts ??= new Map());
      if (next && typeof next === "object" && !Array.isArray(next)) {
        const keep = was && typeof was === "object" && !Array.isArray(was);
        for (const k of Object.keys(next)) {
          const text = JSON.stringify(next[k]);
          if (keep && k in was && texts.get(k) === text) next[k] = was[k];
          texts.set(k, text);
        }
      } else texts.clear();
      this.data = next;
      // (`loading` in the widget: true until a fetch's data was read once)
      this.dataRead = true;
      if (o.timing) console.log(`glisk: data read ${t1 - t0} ms (${r.stdout.length} bytes), parsed ${Date.now() - t1} ms`);
    } else {
      this.data = this.fromSource() ? {} : o.data ?? {};
      if (!this.fromSource()) this.dataRead = true;
    }
    if (!this.fromSource() && !checking()) {
      const arg = typeof o.data === "string" ? o.data : JSON.stringify(o.data ?? {});
      const r = await this.g(["check", ...this.widgetArgs(), arg]);
      if (r.code !== 0) throw new Error((r.stderr || r.stdout).trim().split("\n")[0]);
    }
  }

  // An older glisk: the whole tree from `glisk herdr`, made anew for every state.
  async herdrTree() {
    const o = this.opts;
    const args = ["herdr", ...this.widgetArgs()];
    if (this.fromSource()) {
      if (this.haveData) args.push(this.dataFile());
    } else args.push(typeof o.data === "string" ? o.data : JSON.stringify(o.data ?? {}));
    args.push("--state", JSON.stringify(this.state));
    if (this.full) args.push("--full");
    // a widget whose lists wrap their lines is split at the width it is shown at
    if (this.width > 0) args.push("--width", String(Math.floor(this.width)));
    const r = await this.g(args);
    if (r.code !== 0) throw new Error((r.stderr || r.stdout).trim().split("\n")[0]);
    this.tree = JSON.parse(r.stdout);
    this.error = null;
  }

  // A button's action: `refresh` runs the program again (its source, or the data file anew);
  // any other is the package's, run through `glisk act`; then the data is fetched again.
  run(action, args, id, cx) {
    console.log(`glisk: run ${action} ${JSON.stringify(args)} from ${id}`);
    // `browse URL`: a web address opened in the person's browser, here (never on the space's machine)
    if (action === "browse") {
      const url = String(args?.[0] ?? "");
      if (/^https?:\/\//i.test(url)) cx.open_url(url);
      return;
    }
    if (this.opts?.timing) this.clickAt = Date.now();
    this.busy.add(id);
    cx.notify();
    // one action at a time, in the order they were asked for (two `act`s at once both write the
    // data file: the slower one won, a commit's header with another's message); a run still
    // waiting when the same action is asked again is dropped (the newer one gives the data)
    const seq = (this.actSeq = (this.actSeq ?? 0) + 1);
    (this.actLatest ??= new Map()).set(action, seq);
    const before = this.actChain ?? Promise.resolve();
    let done;
    this.actChain = new Promise((res) => (done = res));
    cx.spawn(async (cx) => {
      try {
        await before;
      } catch (e) {
        // (an earlier run's failure is its own)
      }
      if (this.actLatest.get(action) !== seq) {
        this.busy.delete(id);
        cx.notify();
        return done();
      }
      try {
        await this.runNow(action, args, id, cx);
      } finally {
        if (this.busy.delete(id)) cx.notify();
        done();
      }
    });
  }

  async runNow(action, args, id, cx) {
    {
      let fetch = true;
      if (action !== "refresh") {
        const file = this.dataFile();
        const keep = this.fromSource() && this.haveData ? ["--previous", file, "--out", file] : [];
        const tA = Date.now();
        const r = await this.g(["act", this.opts.widget, action, ...args, ...this.params(), ...keep]);
        if (this.opts?.timing) console.log(`glisk: act ${action} ${Date.now() - tA} ms`);
        if (r.code !== 0) console.log(`glisk: ${action} failed: ${(r.stderr || r.stdout).trim().split("\n")[0]}`);
        else if (keep.length) {
          const a = JSON.parse(r.stdout || "{}");
          if (a.wrote) fetch = false;
          else if (a.printed) console.log(`glisk: ${action} printed ${JSON.stringify(a.printed)}`);
        }
      }
      // an action that gave data: lists start again where their `at` says
      await this.refresh(cx, fetch, !fetch, true);
      this.busy.delete(id);
      cx.notify();
    }
  }

  set(state, value, cx) {
    this.setMany([{ state, value }], cx);
  }

  // Typing in a text box: when binds take long (a search over 20,000 rows) or the typed state is
  // read by a `walk`, the bind waits until typing pauses for 90 ms, so a word typed is bound once,
  // not a key at a time (the box shows its own text meanwhile)
  typed(state, value, cx) {
    // cancel any unfinished walk/filter continuation from an earlier keystroke
    this.workTurn = (this.workTurn ?? 0) + 1;
    if (!this.slowBind && !this.walkStateNames?.has(state)) return this.set(state, value, cx);
    this.state = { ...this.state, [state]: value };
    this.saveKept(cx);
    const turn = (this.typeTurn = (this.typeTurn ?? 0) + 1);
    cx.timer.after(90, (cx) => {
      if (turn === this.typeTurn) cx.spawn(async (cx) => this.refresh(cx, false));
    });
  }

  // A click's states, all set at once: one bind for them
  setMany(sets, cx) {
    if (this.opts?.timing) this.clickAt = Date.now();
    const next = { ...this.state };
    for (const s of sets) next[s.state] = s.value;
    this.state = next;
    this.saveKept(cx);
    (this.acx ?? cx).spawn(async (cx) => this.refresh(cx, false));
  }

  // Enter in a text box: bound now with the text it holds, then its `enter` done as a click
  enter(id, cx) {
    if (this.ir && !this.noIr) {
      try {
        this.tree = this.bindNow(this.data, { now: Date.now() / 1000, zone: localZone, loading: !this.dataRead, full: this.full, width: this.width > 0 ? Math.floor(this.width) : undefined, height: this.height > 0 ? Math.floor(this.height) : undefined, budget: 25 });
      } catch (e) {
        this.error = String(e?.message ?? e);
      }
    }
    const n = this.tree && findNode(this.tree, id);
    if (n?.enter) clickNode({ ...n.enter, id }, this.treeOpts(), cx);
    cx.notify();
    if (this.acx && this.acx !== cx) try { this.acx.notify(); this.acx.timer.after(1, (c) => c.notify()); } catch {}
  }

  // A drop on a list (`drop`): bound now with what was dropped and where, then its click done
  dropped(list, dragged, place, cx) {
    console.log(`glisk: drop ${JSON.stringify(dragged)} on ${list} at ${place}`);
    this.bindFor({ drop: { list, dragged, place } }, list, "dropped", cx);
  }

  // Binds now with `extra` in the env (a drop, a bar's click), then does the click the element
  // `id` got under `field`
  bindFor(extra, id, field, cx, statesOnly = false) {
    if (!this.ir || this.noIr) return;
    let tree;
    try {
      tree = this.bindNow(this.data, { now: Date.now() / 1000, zone: localZone, loading: !this.dataRead, full: this.full, width: this.width > 0 ? Math.floor(this.width) : undefined, height: this.height > 0 ? Math.floor(this.height) : undefined, ...extra });
    } catch (e) {
      this.error = String(e?.message ?? e);
      return cx.notify();
    }
    const n = findNode(tree, id);
    const c = n?.[field];
    if (c) clickNode(statesOnly ? { set: c.set, id } : { ...c, id }, this.treeOpts(), cx);
  }

  // `hover px = at.x, py = at.y`: binds with where the pointer is and sets the states, at most once
  // a frame (a slow bind: every 50 ms); the last place waits for its turn
  pointAt(id, at, cx) {
    this.pointWant = { id, at };
    if (this.pointBusy) return;
    const go = (cx) => {
      const w = this.pointWant;
      this.pointWant = null;
      if (!w || this.pointGone === w.id) return (this.pointBusy = false);
      const t0 = Date.now();
      this.bindFor({ point: { id: w.id, x: w.at.x, y: w.at.y } }, w.id, "pointed", cx, true);
      this.pointBusy = true;
      cx.timer.after(Date.now() - t0 > 8 ? 50 : 16, (cx) => {
        this.pointBusy = false;
        if (this.pointWant) go(cx);
      });
    };
    this.pointGone = null;
    go(cx);
  }

  // the pointer left: the states back to their first values
  pointLeft(id, names, cx) {
    this.pointWant = null;
    this.pointGone = id;
    const first = (s) => (this.ir?.states ?? []).find((x) => x.name === s)?.first ?? null;
    this.setMany(names.map((state) => ({ state, value: first(state) })), cx);
  }

  // `expand`: the full-screen form, in this pane; the same, or the line at the top, goes back.
  expand(cx) {
    this.full = !this.full;
    this.focus.focus(); // the keys go to the widget it now shows
    cx.spawn(async (cx) => this.refresh(cx, false));
  }

  // A clicked element as bound now, when the tree shown was bound over 250 ms ago: a click that
  // reads `now` (`on started = now`) gets the time it is clicked at, not the last bind's.
  fresh(n) {
    if (!this.ir || this.noIr || !n?.id || Date.now() - (this.boundAt ?? 0) < 250) return n;
    // only a widget that reads the clock can have a click that changed since (`started = now`);
    // bound without splitting wrapped rows (5,000 of them would hold the click up)
    if (!this.readsNow) return n;
    try {
      const tree = this.bindNow(this.data, { now: Date.now() / 1000, zone: localZone, loading: !this.dataRead, full: this.full, width: this.width > 0 ? Math.floor(this.width) : undefined, height: this.height > 0 ? Math.floor(this.height) : undefined, split: false });
      const f = findNode(tree, n.id);
      return f && f.k === n.k ? f : n;
    } catch {
      return n;
    }
  }

  // `when COND CLICK`: the tree holds the whens whose condition holds now; one that did not hold
  // the bind before has its click done (after this bind, as a click would be)
  whensNow(cx) {
    const now = this.tree?.whens ?? [];
    const before = this.whensHeld ?? new Set();
    this.whensHeld = new Set(now.map((w) => w.id));
    const fresh = now.filter((w) => !before.has(w.id));
    if (fresh.length) cx.timer.after(1, (cx) => fresh.forEach((w) => clickNode(w, this.treeOpts(), cx)));
  }

  // `at TIME CLICK`: each click done once, when the clock passes its time. One whose time has
  // already passed when it is first seen is not done (a widget opened later does not repeat it).
  timersSoon(cx) {
    const now = Date.now() / 1000;
    const seen = (this.timersSeen ??= new Map()); // an `at` and its time: "past", "waits", "done"
    const key = (t, i) => `${i}|${t.at}`;
    let next = Infinity;
    (this.tree?.timers ?? []).forEach((t, i) => {
      if (!seen.has(key(t, i))) seen.set(key(t, i), t.at <= now ? "past" : "waits");
      if (seen.get(key(t, i)) === "waits") next = Math.min(next, t.at);
    });
    if (next === Infinity || next === this.timerAt) return;
    this.timerAt = next;
    const turn = (this.timerTurn = (this.timerTurn ?? 0) + 1);
    cx.timer.after(Math.max(1, Math.ceil((next - now) * 1000)), (cx) => {
      if (turn !== this.timerTurn) return;
      this.timerAt = null;
      const now = Date.now() / 1000;
      // bound now, so what the click sets is worked out at this time (`started = now`)
      let tree = this.tree;
      if (this.ir && !this.noIr) {
        try {
          tree = this.bindNow(this.data, { now, zone: localZone, loading: !this.dataRead, full: this.full, width: this.width > 0 ? Math.floor(this.width) : undefined, height: this.height > 0 ? Math.floor(this.height) : undefined });
        } catch {}
      }
      (tree?.timers ?? []).forEach((t, i) => {
        if (seen.get(key(t, i)) !== "waits" || t.at > now + 0.01) return;
        seen.set(key(t, i), "done");
        clickNode({ ...t, id: "at" }, this.treeOpts(), cx);
      });
      this.timersSoon(cx);
    });
  }

  // Lists with `end s`: once drawn (after a bind, a scroll, a key), each state set to whether
  // its list is at its end, where that changed
  endsSoon(cx) {
    if (this.endsPending) return;
    this.endsPending = true;
    cx.timer.after(60, (cx) => {
      this.endsPending = false;
      noteFollowEnds(this.tree, this.treeOpts());
      const sets = listEnds(this.tree, this.treeOpts());
      if (sets.length) this.setMany(sets, cx);
    });
  }

  // Big canvases (ownCanvas) as views of their own, by id: made once, given the canvas anew only
  // when it changed (its shapes, size or view settings: its text without functions), so a tree
  // bound again for a tick or a hover leaves them as drawn
  // treeOpts for a canvas's own view: what its events call is called with its cx, whose notify
  // redraws only it; this view is redrawn after (a stroke drawn showed on the next tick)
  childOpts() {
    const o = this.treeOpts(), out = {};
    const wake = () => {
      try {
        this.acx?.notify();
      } catch {}
    };
    for (const [k, f] of Object.entries(o)) {
      // (only the event callbacks, `on…`: the rest are read while drawing)
      out[k] = typeof f !== "function" || !/^on[A-Z]/.test(k) ? f : (...a) => {
        const r = f(...a);
        if (r && typeof r.then === "function") r.then(wake, wake);
        else wake();
        return r;
      };
    }
    return out;
  }

  syncCanvases(cx) {
    const views = (this.canvasViews ??= new Map());
    const seen = new Set();
    const walk = (n) => {
      if (ownCanvas(n)) {
        seen.add(n.id);
        const v = views.get(n.id);
        const zseq = n.zoom ? (this.form?.zoomResets?.get(n.zoom.state) ?? 0) : 0;
        // the node bind kept (nothing it read changed, nor a widget zoom/fit click): skip
        if (v && v.node === n && v.zseq === zseq) return;
        // (without what render.js writes on the node as it draws it: each tick was a change)
        const text = JSON.stringify(n, (k, v) => (DRAWN_KEYS.has(k) ? undefined : v));
        const props = { n, opts: this.childOpts() };
        try {
          if (!v) views.set(n.id, { entity: cx.new(CanvasView, props), text, node: n, zseq });
          else if ((v.node = n) && (v.text !== text || v.zseq !== zseq)) {
            v.text = text;
            v.zseq = zseq;
            v.entity.set_props(props);
          }
        } catch (e) {
          console.log(`glisk: canvas view ${n.id}: ${e?.message ?? e}`);
        }
        return;
      }
      (n.kids ?? []).forEach(walk);
    };
    if (this.tree) walk(this.tree);
    for (const [id, v] of views) if (!seen.has(id)) {
      v.entity.release();
      views.delete(id);
    }
  }

  // Each diff in the tree as a view of its own (DiffView: it reads git and draws itself), with
  // the controller its keys go to; kept while a diff of that id is shown, told when its values
  // (what it compares, the file asked for) change.
  syncDiffs(cx) {
    const views = (this.diffViews ??= new Map());
    const seen = new Set();
    const opts = {
      machine: null, homeOf: () => home(), icon: this.iconPath(), timing: !!this.opts?.timing,
      picture: (path, cx) => showPicture(path, this.treeOpts(), cx),
    };
    const walk = (n) => {
      if (n.k === "diff") {
        seen.add(n.id);
        const v = views.get(n.id);
        const { id, css, ...own } = n;
        const text = JSON.stringify(own);
        try {
          if (!v) {
            const ctrl = new DiffCtrl();
            views.set(n.id, { entity: cx.new(DiffView, { n, ctrl, opts }), ctrl, text });
          } else if (v.text !== text) {
            v.text = text;
            v.entity.set_props({ n, ctrl: v.ctrl, opts });
          }
        } catch (e) {
          console.log(`glisk: diff view ${n.id}: ${e?.message ?? e}`);
        }
        return;
      }
      if (n.k !== "list") (n.kids ?? []).forEach(walk);
    };
    if (this.tree) walk(this.tree);
    for (const [id, v] of views) if (!seen.has(id)) {
      v.ctrl.dispose();
      v.entity.release();
      views.delete(id);
    }
  }

  // Where the icons are: the mod bench serves them from its run folder, Herdr from this mod's.
  iconPath() {
    return this.bench ? (name) => `bench/icons/${name}.svg` : this.runDir ? (name) => `mods/bench/icons/${name}.svg` : undefined;
  }

  // What renderTree and the key helpers are given.
  treeOpts() {
    return {
      onSet: (s, v, cx) => this.set(s, v, cx), onSets: (sets, cx) => this.setMany(sets, cx), onSend: (m, id) => console.log(`glisk: send ${JSON.stringify(m)} from ${id}`),
      onRun: (action, args, id, cx) => this.run(action, args, id, cx), onExpand: (_id, cx) => { if (!this.full && !this.runDir) this.expand(cx); },
      busy: (id) => this.busy.has(id), full: this.full, listHandle: (id) => this.handles.get(id),
      viewer: this.bench || this.runDir ? "bench" : "glisk",
      onViewerClose: () => {
        const f = this.inputs?.focused ? this.inputs.get(this.inputs.focused)?.input : null;
        if (f) f.focus(); else this.focus.focus();
      },
      canvasView: (n) => this.canvasViews?.get(n.id)?.entity ?? null,
      diffView: (n) => this.diffViews?.get(n.id)?.entity ?? null,
      diffCtrl: (id) => this.diffViews?.get(id)?.ctrl ?? null,
      inputs: this.inputs, pans: this.pans, views: this.views, form: this.form, room: true, onDrop: (list, dragged, place, cx) => this.dropped(list, dragged, place, cx),
      // `statesOnly` while a bar is dragged: its run or send waits for the release
      fresh: (n) => this.fresh(n),
      onSeek: (id, at, cx, statesOnly) => this.bindFor({ seek: { id, at } }, id, "sought", cx, statesOnly),
      // `draw CLICK`: a line drawn on a canvas, its points in the canvas's units
      onDraw: (id, points, cx) => this.bindFor({ drawn: { id, points } }, id, "drawn", cx),
      onPoint: (id, at, cx) => this.pointAt(id, at, cx),
      onPointLeave: (id, names, cx) => this.pointLeft(id, names, cx),
      // `hover`: the value while over, the state's first value once the pointer leaves
      onHover: (s, v, cx, was) => {
        if (v !== undefined) return this.set(s, v, cx);
        // left: back to the first value, unless something else set it since
        if (JSON.stringify(this.state?.[s] ?? null) !== JSON.stringify(was ?? null)) return;
        this.set(s, (this.ir?.states ?? []).find((x) => x.name === s)?.first ?? null, cx);
      }, onInput: (s, v, cx) => { this.typedAt = Date.now(); this.typed(s, v, cx); }, onEnter: (id, cx) => this.enter(id, cx),
      // a list's scroll bar dragged: its end noted, as after the wheel
      onUserScroll: (cx) => this.endsSoon(cx),
    };
  }

  // The width the tree is drawn in (the root less its padding), in the app's own pixels. A tree
  // whose lists wrap is bound again when it changes, once the size has settled.
  resized(size, cx) {
    const z = Number(settings()?.zoom) > 0 ? Number(settings().zoom) : 1;
    const w = Math.max(0, size.width / z - 24), h = Math.max(0, size.height / z - 24);
    if (Math.abs(w - (this.width ?? 0)) < 1 && Math.abs(h - (this.height ?? 0)) < 1) return;
    this.width = w;
    this.height = h;
    // bound again when its rows wrap at the width, or its layout reads `width` or `height`
    if (!this.tree?.wraps && !this.tree?.sized) return;
    const turn = (this.sizeTurn = (this.sizeTurn ?? 0) + 1);
    cx.timer.after(150, (cx) => {
      if (turn === this.sizeTurn) cx.spawn(async (cx) => this.refresh(cx, false));
    });
  }

  key(e, cx) {
    // Escape ends a drag where it started
    if (dragging(this.treeOpts()) && e.key === "escape") {
      cancelDrag();
      cx.stop_propagation();
      return cx.notify();
    }
    // Tab and Shift+Tab: the next text box or list (unless the widget declares Tab, or a diff
    // takes it: its next file)
    const diff = this.inputs.focused ? null : findDiff(this.tree);
    const diffTab = diff && this.diffViews?.get(diff.id)?.ctrl.takesTab();
    if (e.key === "tab" && !diffTab && !(this.tree?.keys ?? []).some((k) => k.key === (e.modifiers?.shift ? "shift-tab" : "tab"))) {
      const to = tabTo(this.tree, this.treeOpts(), this.inputs, e.modifiers?.shift ? -1 : 1, cx);
      if (to) {
        if (!to.input) this.focus.focus();
        return cx.stop_propagation();
      }
    }
    // a text box has the keyboard: its keys are its own; Escape gives it up
    if (this.inputs.focused) {
      if (e.key === "escape") {
        this.inputs.get(this.inputs.focused)?.input.blur();
        this.focus.focus();
        cx.stop_propagation();
      }
      return;
    }
    // a declared Escape (`key "escape"`, under an `if` while it holds) comes before closing full screen
    if (this.full && !this.runDir && e.key === "escape" && !(this.tree?.keys ?? []).some((k) => k.key === "escape")) {
      this.expand(cx);
      return cx.stop_propagation();
    }
    // (a key the diff took draws only its view again, not the widget)
    const t0 = Date.now(), o = this.treeOpts();
    let byDiff = false;
    const ctrlOf = o.diffCtrl;
    o.diffCtrl = (id) => {
      const c = ctrlOf(id);
      return c && { handleKey: (...a) => (byDiff = c.handleKey(...a)) };
    };
    if (handleKey(this.tree, e, o, cx, { full: this.full })) {
      console.log(`glisk: key ${e.keystroke}`);
      cx.stop_propagation();
      if (!byDiff) cx.notify();
      else if (this.opts?.timing) console.log(`glisk: diff key ${e.keystroke} handled in ${Date.now() - t0} ms`);
    }
  }

  // Runs when the dialog closes (Escape, press beside the picture, or dimmed backdrop): tell the
  // opener so it can take the keyboard back.
  async close() {
    if (this.picture) setShared("glisk:picture:closed", props()?.overlay ?? Date.now());
  }

  // The picture alone, fitted; its size in pixels is read by drawing it once, unseen, at its own
  // size. A press beside it closes it (not the second press of the double click that opened it).
  renderPicture() {
    const opts = { form: this.form, views: this.views, onBeside: () => { if (Date.now() - this.openedAt > 400) closeOverlay(props().overlay); } };
    const root = v_flex().size_full().relative().overflow_hidden().track_focus(this.focus).on_key_down((e, cx) => {
      if (e.key !== "escape") return;
      cx.stop_propagation();
      closeOverlay(props().overlay);
    });
    if (this.pixels) return root.child(pictureView(this.picture, this.pixels, opts));
    return root.child(div().absolute().top(0).left(0).opacity(0).child(image(this.picture)).on_size_change((s, cx) => {
      if (!(s.width > 0 && s.height > 0)) return;
      const z = Number(settings()?.zoom) > 0 ? Number(settings().zoom) : 1;
      this.pixels = [s.width / z, s.height / z];
      cx.notify();
    }));
  }

  render(cx) {
    if (this.picture) return this.renderPicture();
    if (this.clickAt && this.treeMs != null) {
      console.log(`glisk: click to new tree ${this.treeMs} ms, to render ${Date.now() - this.clickAt} ms`);
      this.clickAt = null;
      this.treeMs = null;
    }
    const t = theme();
    let root = v_flex().id("root").size_full().p(12).min_w(0)
      .on_size_change((size, cx) => this.resized(size, cx))
      .track_focus(this.focus).key_context(KEY_CONTEXT).on_key_down((e, cx) => { const typing = !!this.inputs.focused; if (!typing) userMoved(); this.key(e, cx); if (!typing) this.endsSoon(cx); }).on_mouse_down("left", () => this.focus.focus())
      .on_scroll_wheel((_e, cx) => { userMoved(); this.endsSoon(cx); })
      // Tab reaches a mod only as an action (bindTab)
      .on_action("glisk::tab", (_e, cx) => this.key({ key: "tab", keystroke: "tab", modifiers: {} }, cx))
      .on_action("glisk::tab-back", (_e, cx) => this.key({ key: "tab", keystroke: "shift-tab", modifiers: { shift: true } }, cx));
    if (this.error) return root.child(div().text_size(13).text_color(t.muted).child(this.error));
    if (!this.tree) return root;
    root = dragRoot(root, this.treeOpts());
    const picture = (p) => (p.startsWith("/") ? this.cached?.get(p) ?? p : this.bench ? `bench/data/${p}` : p);
    // the mod bench serves the icons from its run folder, Herdr from this mod's folder
    const icon = this.iconPath();
    const tree = renderTree(this.tree, { ...this.treeOpts(), image: picture, icon, cx, width: this.width > 0 ? this.width : undefined });
    // a tree not finished yet (a search's rows so far): a thin line in the top padding says more
    // is coming, so a partial count is not read as the answer
    if (this.tree.unfinished) root = root.relative().child(div().absolute().top(5).left(12).right(12).h(2).rounded(1).bg(t.accent));
    // a run folder fills the pane: no back line or hint bar (host chrome the widget cannot size)
    const preview = dragPreview(this.treeOpts());
    if (!this.full || this.runDir) return root.child(tree).children(preview ? [preview] : []);
    // the hint bar, as diff-js's: each key in a small box, then what it does
    // as diff-js's: under a line, each key in a small box, then what it does
    const hints = h_flex().flex_none().flex_wrap().gap_x(14).gap_y(4).pt(6).border_t_1().border_color(t.border).items_center().text_size(12).children((this.tree.hints ?? []).map((h) =>
      h_flex().gap(6).items_center()
        .child(div().px(5).rounded(3).bg(t.raised).text_color(t.foreground).child(h.keys))
        .child(div().text_color(t.muted).child(h.label))));
    return root.gap(8).child(div().id("back").flex_none().text_size(12).text_color(t.muted).cursor_pointer()
      .on_click((_e, cx) => this.expand(cx)).child("← back"))
      .child(v_flex().flex_1().min_h(0).min_w(0).child(tree))
      .child(hints)
      .children(preview ? [preview] : []);
  }
}

// A list with items whose first row draws nothing: said once in the log (an `if` about the
// whole list put inside its row drew every row empty, and nothing said why)
function emptyRows(tree, said) {
  const walk = (n) => {
    if (n.k === "list") {
      const total = n.lazy ? n.count ?? 0 : n.kids?.length ?? 0;
      const row = total ? (n.lazy ? n.row?.(0) : n.kids[0]) : null;
      if (row && !(row.kids ?? []).length && !said.has(n.id)) {
        said.add(n.id);
        console.log(`glisk: ${n.id} has ${total} items but its first row draws nothing (an \`if\` inside the row that is false for it?)`);
      }
      return;
    }
    (n.kids ?? []).forEach(walk);
  };
  walk(tree);
}

// State names read (directly or via `let`) inside any `walk(...)` call in the IR: typing into
// one is debounced from the very first keystroke.
function walkStates(ir) {
  const states = new Set((ir?.states ?? []).map((s) => s.name));
  const out = new Set();
  if (!states.size) return out;
  const lets = new Map();
  const namesOf = (x, s = new Set()) => {
    if (!Array.isArray(x)) return s;
    if (x[0] === "name") s.add(x[1]);
    else for (const p of x) if (Array.isArray(p)) namesOf(p, s);
    return s;
  };
  const scanExpr = (x) => {
    if (!Array.isArray(x)) return;
    if (x[0] === "call" && x[1] === "walk") {
      const seen = new Set();
      const stack = [...namesOf(x[2])];
      while (stack.length) {
        const nm = stack.pop();
        if (seen.has(nm)) continue;
        seen.add(nm);
        if (states.has(nm)) out.add(nm);
        const le = lets.get(nm);
        if (le) for (const d of namesOf(le)) stack.push(d);
      }
    }
    for (const p of x) if (Array.isArray(p)) scanExpr(p);
  };
  const scanElem = (e) => {
    if (!e || typeof e !== "object") return;
    if (e.k === "let" && e.name && e.x) lets.set(e.name, e.x);
    for (const [k, v] of Object.entries(e)) {
      if (k === "kids" || k === "else" || k === "behind") (v ?? []).forEach(scanElem);
      else if (k === "props" && v && typeof v === "object") {
        for (const pv of Object.values(v)) if (Array.isArray(pv)) scanExpr(pv);
      } else if (Array.isArray(v)) scanExpr(v);
    }
  };
  (ir?.root ?? []).forEach(scanElem);
  return out;
}

// Whether an IR element (a list's row template) holds an `image`, kept per element.
const imageMemo = new WeakMap();
function hasImage(e) {
  if (!e || typeof e !== "object") return false;
  let v = imageMemo.get(e);
  if (v === undefined) imageMemo.set(e, (v = e.k === "image" || e.k === "picture" || (e.kids ?? []).some(hasImage) || (e.else ?? []).some(hasImage)));
  return v;
}

const KEY_CONTEXT = "Glisk";

// Tab and Shift+Tab come to a mod only through a key binding and an action (once per app).
function bindTab(cx) {
  if (globalThis.__gliskTabBound) return;
  try {
    cx.bind_keys([
      { keystroke: "tab", action: "glisk::tab", context: KEY_CONTEXT },
      { keystroke: "shift-tab", action: "glisk::tab-back", context: KEY_CONTEXT },
    ]);
    globalThis.__gliskTabBound = true;
  } catch (e) {
    console.warn(`glisk: no Tab binding: ${e?.message ?? e}`);
  }
}

// This mod's folder: where main.js is, from a stack line ("at … (/…/mods/glisk/main.js?v=1:5:9)");
// Herdr's modules have no import.meta.url.
const MOD_DIR = /\((\/[^()]*?)\/main\.js(?:\?[^:)]*)?:\d+/.exec(String(new Error().stack))?.[1] ?? null;

// A compiled widget's module, by a hash of its text: written once to .compiled/<hash>.js beside
// main.js (a hidden folder: writing there does not reload the mod) and imported from there, so
// its `import … from "../rt.js"` finds this mod's rt.js (and with it the bind.js main.js uses).
const compiled = new Map();
function compiledModule(text) {
  const hash = textHash(text);
  let m = compiled.get(hash);
  if (!m) {
    m = (async () => {
      const dir = `${MOD_DIR ?? `${appHome()}/mods/glisk`}/.compiled`;
      const file = `${dir}/${hash}.js`;
      let was = null;
      try {
        was = await readTextFile(file);
      } catch {}
      if (was !== text) {
        await exec("mkdir", ["-p", dir]);
        await writeTextFile(file, text, was ?? null);
      }
      return await import(`./.compiled/${hash}.js`);
    })();
    compiled.set(hash, m);
    m.catch(() => compiled.delete(hash));
  }
  return m;
}

// 64 bits of a text, as 16 hex digits: FNV-1a, and the same with another start and prime.
function textHash(s) {
  let a = 0x811c9dc5, b = 0x050c5d1f;
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    a = Math.imul(a ^ c, 0x01000193) >>> 0;
    b = Math.imul(b ^ c, 0x5bd1e995) >>> 0;
  }
  return a.toString(16).padStart(8, "0") + b.toString(16).padStart(8, "0");
}

// FNV-1a of the path, then its extension: one name per source file.
function cacheName(path) {
  let h = 0x811c9dc5;
  for (let i = 0; i < path.length; i++) h = Math.imul(h ^ path.charCodeAt(i), 0x01000193) >>> 0;
  const ext = /\.[A-Za-z0-9]{1,5}$/.exec(path)?.[0] ?? "";
  return h.toString(16).padStart(8, "0") + ext.toLowerCase();
}

// argv: the cache folder, then pairs of source and destination. A missing source is skipped.
const COPY = `
import os, shutil, sys
os.makedirs(sys.argv[1], exist_ok=True)
a = sys.argv[2:]
for src, dst in zip(a[::2], a[1::2]):
    try:
        if not os.path.exists(dst) or os.path.getmtime(src) > os.path.getmtime(dst):
            shutil.copyfile(src, dst + ".part"); os.replace(dst + ".part", dst)
    except OSError:
        pass
`;
