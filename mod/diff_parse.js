// What the diff view reads from git and how its rows are laid out, as plain data (ported from
// the diff-js mod). No Herdr imports: `node --test diff-test.mjs` runs these as they are.

import { wrap, wrappedLines } from "./diff_wrap.js";

// git's empty tree: the "before" of a root commit, or of a repo with no commit yet.
export const EMPTY_TREE = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

// A commit hash, full or abbreviated: only those reach git's command line, where anything
// else could read as an option or a range.
export const isCommitId = (s) => typeof s === "string" && s.length >= 4 && s.length <= 64 && /^[0-9a-fA-F]+$/.test(s);
export const short = (hash) => hash.slice(0, 7);

// The pill that picks a source: "uncommitted", "unpushed", "branch", or { commit: hash }.
export const sourceName = (s) => (typeof s === "string" ? s : `commit ${short(s.commit)}`);
export const sameSource = (a, b) => (typeof a === "string" || typeof b === "string" ? a === b : a.commit === b.commit);

// What a diff is opened with: a commit's hash, or a source's name, with `:<file>` to start
// on that file (`branch:src/a.rs`). Null: anything else.
export function parseArg(arg) {
  if (typeof arg !== "string") return null;
  const at = arg.indexOf(":");
  const name = at >= 0 ? arg.slice(0, at) : arg;
  const file = at >= 0 && arg.slice(at + 1) ? arg.slice(at + 1) : null;
  if (["uncommitted", "unpushed", "branch"].includes(name)) return { source: name, file };
  if (isCommitId(name)) return { source: { commit: name }, file };
  return null;
}

// What a `diff` element compares, from its `range=`, or its `base=` and `head=` (head null:
// the working tree against base). The view asks git what each name is:
//   { worktree: true, base: rev }              base against the working tree (untracked too)
//   { worktree: true, upstream: true }         ("unpushed" in the working tree: not used)
//   { upstream: true }                         "unpushed": @{upstream}'s merge base to HEAD
//   { branch: true }                           "branch": the default branch's merge base to HEAD
//   { mergeBase: [a, b], head: b }             "a...b": what b changed since it left a
//   { base: a, head: b }                       "a..b", or base= and head=
//   { commit: rev }                            "rev^!" or one revision: the commit against its
//                                              first parent (the empty tree for a root commit)
// null: nothing to compare. A name starting with "-" is never taken (it would read as an
// option), nor one with spaces or control characters.
export function parseRangeSpec(range, base, head) {
  const ok = (s) => typeof s === "string" && s !== "" && !s.startsWith("-") && !/[\s\x00-\x1f]/.test(s);
  if (range == null || range === "") {
    if (!ok(base)) return null;
    if (head == null || head === "") return { worktree: true, base };
    return ok(head) ? { base, head } : null;
  }
  const r = String(range).trim();
  if (r === "uncommitted") return { worktree: true, base: "HEAD" };
  if (r === "unpushed") return { upstream: true };
  if (r === "branch") return { branch: true };
  const three = r.indexOf("...");
  if (three >= 0) {
    const a = r.slice(0, three) || "HEAD", b = r.slice(three + 3) || "HEAD";
    return ok(a) && ok(b) ? { mergeBase: [a, b], head: b } : null;
  }
  const two = r.indexOf("..");
  if (two >= 0) {
    const a = r.slice(0, two) || "HEAD", b = r.slice(two + 2) || "HEAD";
    return ok(a) && ok(b) ? { base: a, head: b } : null;
  }
  const rev = r.endsWith("^!") ? r.slice(0, -2) : r;
  return ok(rev) ? { commit: rev } : null;
}

// A spec's key: two specs with one key show the same diff (a cache's key, with the folder).
export const rangeKey = (spec) => (spec ? JSON.stringify(spec) : "");

// `log -n1 --format=%H%x00%P%x00%an%x00%s`.
export function parseCommit(out) {
  const f = out.replace(/\n+$/, "").split("\0");
  if (f.length < 3) return null;
  const hash = f[0].trim();
  if (!isCommitId(hash)) return null;
  return { hash, parent: f[1].trim().split(/\s+/)[0] || null, author: f[2], subject: f.slice(3).join("\0") };
}

// `for-each-ref --format=%(refname)%09%(symref:short) refs/remotes/origin/HEAD
// refs/heads/main refs/heads/master`: where origin/HEAD points, else main, else master.
export function parseDefaultBranch(out) {
  const refs = out.split("\n").filter((l) => l.includes("\t")).map((l) => l.split("\t"));
  const find = (name) => refs.find(([r]) => r === name);
  const origin = find("refs/remotes/origin/HEAD");
  if (origin && origin[1]) return origin[1];
  return ["main", "master"].find((b) => find(`refs/heads/${b}`)) ?? null;
}

// `--name-status -z` (`M␀path␀`, `R100␀old␀new␀`) joined with `--numstat -z`
// (`added␉removed␉path␀`, renames `added␉removed␉␀old␀new␀`, `-` for binary).
// Files: { path, oldPath (renames and copies, else null), status, added, removed } with
// null counts for binary files and untracked ones.
export function parseFiles(status, numstat) {
  const files = [];
  const parts = status.split("\0").filter(Boolean);
  for (let i = 0; i < parts.length; ) {
    const code = parts[i++];
    const kind = code[0] ?? "M";
    const first = parts[i++];
    if (first === undefined) break;
    if (kind === "R" || kind === "C") files.push({ path: parts[i++] ?? first, oldPath: first, status: kind, added: null, removed: null });
    else files.push({ path: first, oldPath: null, status: kind, added: null, removed: null });
  }
  const index = new Map(files.map((f, i) => [f.path, i]));
  const it = numstat.split("\0");
  for (let i = 0; i < it.length; ) {
    const cols = it[i++].split("\t");
    if (cols.length < 3) continue;
    let path = cols.slice(2).join("\t");
    if (path === "") { i++; path = it[i++] ?? ""; }
    const f = files[index.get(path)];
    if (f) {
      f.added = /^\d+$/.test(cols[0]) ? +cols[0] : null;
      f.removed = /^\d+$/.test(cols[1]) ? +cols[1] : null;
    }
  }
  return files;
}

// `ls-files --others --exclude-standard -z`.
export const parseUntracked = (out) => out.split("\0").filter(Boolean).map((path) => ({ path, oldPath: null, status: "?", added: null, removed: null }));

// One file's `git diff -U3`: { hunks: [{ ranges, context, lines: [{ kind, old, new, text }] }],
// binary, digits }. Kinds: " " context, "+" added, "-" removed. Tabs become four spaces.
export function parseDiff(out) {
  const diff = { hunks: [], binary: false, digits: 1 };
  let old = 0, nu = 0, hunk = null, most = 1;
  const start = (p) => { const n = parseInt((p ?? "").slice(1).split(",")[0], 10); return Number.isFinite(n) ? n : 1; };
  for (const line of out.split("\n")) {
    if (line.startsWith("Binary files ") || line === "GIT binary patch") diff.binary = true;
    else if (line.startsWith("@@ ")) {
      const rest = line.slice(3), at = rest.indexOf(" @@");
      const ranges = at >= 0 ? rest.slice(0, at) : rest, context = at >= 0 ? rest.slice(at + 3).trim() : "";
      const parts = ranges.split(/\s+/);
      old = start(parts[0]); nu = start(parts[1]);
      hunk = { ranges, context, lines: [] };
      diff.hunks.push(hunk);
    } else if (hunk) {
      const kind = line[0];
      if (kind !== "+" && kind !== "-" && kind !== " ") continue; // `\ No newline at end of file`
      const l = { kind, old: kind === "+" ? null : old, new: kind === "-" ? null : nu, text: line.slice(1).replaceAll("\t", "    ") };
      if (l.old !== null) { old++; if (l.old > most) most = l.old; }
      if (l.new !== null) { nu++; if (l.new > most) most = l.new; }
      hunk.lines.push(l);
    }
  }
  diff.digits = String(most).length;
  return diff;
}

// A whole range's `git diff` cut into each file's part, with the path it's under (the new
// one for a rename or a copy). A path git quoted is null: that file is read on its own.
// `cut`: the output was cut short, so its last part is dropped.
export function splitDiff(out, cut) {
  const starts = [];
  let at = 0;
  for (const line of out.split("\n")) {
    if (line.startsWith("diff --git ")) starts.push(at);
    at += line.length + 1;
  }
  const parts = starts.map((s, k) => {
    const text = out.slice(s, k + 1 < starts.length ? starts[k + 1] : out.length);
    return [partPath(text), text];
  });
  if (cut) parts.pop();
  return parts;
}

function partPath(text) {
  const lines = text.split("\n");
  const first = lines[0];
  let to = null, plus = null, minus = null;
  for (const line of lines.slice(1)) {
    if (line.startsWith("@@ ")) break;
    if (line.startsWith("rename to ")) to = line.slice(10);
    else if (line.startsWith("copy to ")) to = line.slice(8);
    else if (line.startsWith("+++ ")) plus = line.slice(4);
    else if (line.startsWith("--- ")) minus = line.slice(4);
  }
  let path = null;
  if (to !== null) path = to;
  else if (plus !== null && plus !== "/dev/null") path = plus.startsWith("b/") ? plus.slice(2) : null;
  else if (minus !== null && minus !== "/dev/null") path = minus.startsWith("a/") ? minus.slice(2) : null;
  else {
    // No `---`/`+++` (a mode change, a binary file): `diff --git a/P b/P`.
    const both = first.startsWith("diff --git a/") ? first.slice(13) : null;
    if (both === null || both.length < 3) return null;
    const half = Math.floor((both.length - 3) / 2);
    const a = both.slice(0, half), b = both.slice(half);
    path = b === ` b/${a}` ? a : null;
  }
  return path === null || path.startsWith('"') ? null : path;
}

// A path as git printed it: from the top of the checkout, taken literally.
export const pathspec = (path) => `:(top,literal)${path}`;

// --- rows ---------------------------------------------------------------------------------

const LONG_LINE = 20000;
const isWord = (c) => /[\p{L}\p{N}_]/u.test(c);

// The part of `old` and `new` that differs ([start, end) indices), once their common start
// and end are taken off, widened to whole words; null when they share too little.
export function changed(old, nu) {
  let prefix = 0;
  while (prefix < old.length && prefix < nu.length && old[prefix] === nu[prefix]) prefix++;
  let suffix = 0;
  while (suffix < old.length - prefix && suffix < nu.length - prefix && old[old.length - 1 - suffix] === nu[nu.length - 1 - suffix]) suffix++;
  const longest = Math.max(old.length, nu.length);
  if (longest === 0 || (prefix + suffix) * 10 < longest * 3) return null;
  const widen = (s, start, end) => {
    while (start > 0 && isWord(s[start - 1])) start--;
    while (end < s.length && isWord(s[end])) end++;
    return [start, end];
  };
  return [widen(old, prefix, old.length - suffix), widen(nu, prefix, nu.length - suffix)];
}

// The rows of file `file`'s diff (without its bar and end), wrapped to `fit` (makeFit) if given.
// Rows: { k: "hunk", file, hunk } | { k: "uni", file, hunk, cell, part }
//     | { k: "split", file, hunk, left, right, part } | { k: "notice", file, text };
// a cell is { line, change: [start, end] | null }.
export const diffRows = (file, diff, sideBySide, fit) => [...diffRowsIter(file, diff, sideBySide, fit)];

// The same rows one at a time, so a long diff can be laid out in slices.
export function* diffRowsIter(file, diff, sideBySide, fit) {
  if (diff.binary) { yield { k: "notice", file, text: "binary file" }; return; }
  if (!diff.hunks.length) { yield { k: "notice", file, text: "no changes to show (a rename or a mode change)" }; return; }
  // (a long line's pieces are kept on it, as diff_view.js `wrapped` does: finding them again while
  // a row is drawn takes longer than Herdr lets a drawing take, and the rows stayed empty)
  const pieces = (line) => {
    if (!fit) return 1;
    if (line.text.length <= LONG_LINE || !fit.key) return wrappedLines(line.text, fit);
    if (line.wrapFit !== fit.key) {
      line.pieces = wrap(line.text, fit);
      line.wrapFit = fit.key;
    }
    return line.pieces.length;
  };
  const out = [];
  for (let h = 0; h < diff.hunks.length; h++) {
    const hunk = diff.hunks[h];
    out.push({ k: "hunk", file, hunk: h });
    const lines = hunk.lines;
    const split = (left, right) => {
      const a = left ? pieces(lines[left.line]) : 1, b = right && right !== left ? pieces(lines[right.line]) : 1, n = a > b ? a : b;
      for (let part = 0; part < n; part++) out.push({ k: "split", file, hunk: h, left, right, part });
    };
    const uni = (cell) => { for (let part = 0, n = pieces(lines[cell.line]); part < n; part++) out.push({ k: "uni", file, hunk: h, cell, part }); };
    let i = 0;
    while (i < lines.length) {
      if (lines[i].kind === " ") {
        const cell = { line: i, change: null };
        if (sideBySide) split(cell, cell); else uni(cell);
        i++;
        if (out.length > 256) yield* out.splice(0);
        continue;
      }
      // A change: removed lines, then the added lines replacing them.
      let after = i;
      while (after < lines.length && lines[after].kind === "-") after++;
      let end = after;
      while (end < lines.length && lines[end].kind === "+") end++;
      // Cells made as they're drawn, so a long run is laid out a slice at a time.
      const removed = after - i, added = end - after, from = i;
      i = end;
      const pair = (k) => {
        const left = k < removed ? { line: from + k, change: null } : null;
        const right = k < added ? { line: after + k, change: null } : null;
        if (left && right) {
          const c = changed(lines[left.line].text, lines[right.line].text);
          if (c) { left.change = c[0]; right.change = c[1]; }
        }
        return [left, right];
      };
      if (sideBySide) {
        for (let k = 0; k < Math.max(removed, added); k++) {
          split(...pair(k));
          if (out.length > 256) yield* out.splice(0);
        }
      } else {
        // Removed lines first, then the added ones, each marked against its pair.
        for (let k = 0; k < removed; k++) {
          uni(pair(k)[0]);
          if (out.length > 256) yield* out.splice(0);
        }
        for (let k = 0; k < added; k++) {
          uni(pair(k)[1]);
          if (out.length > 256) yield* out.splice(0);
        }
      }
      yield* out.splice(0);
    }
    yield* out.splice(0);
  }
}

// Rows kept packed (a diff of a few hundred thousand lines has as many rows: an object
// each is more than the script's heap holds). `add` takes a row as diffRowsIter makes it,
// `at` gives one back.
const KINDS = ["file", "hunk", "uni", "split", "notice", "end", "diffend"];
const KIND = Object.fromEntries(KINDS.map((k, i) => [k, i]));
export class RowStore {
  constructor() {
    this.length = 0;
    this.cap = 1024;
    this.cols = ["kind", "file", "hunk", "a", "b", "part"];
    this.kind = new Uint8Array(this.cap);
    for (const c of this.cols.slice(1)) this[c] = new Int32Array(this.cap);
    this.extra = new Map(); // row → its changes, or a notice's text
  }

  add(r) {
    if (this.length === this.cap) {
      this.cap *= 2;
      for (const c of this.cols) { const next = new this[c].constructor(this.cap); next.set(this[c]); this[c] = next; }
    }
    const i = this.length++;
    this.kind[i] = KIND[r.k];
    this.file[i] = r.file ?? -1;
    this.hunk[i] = r.hunk ?? -1;
    this.part[i] = r.part ?? 0;
    if (r.k === "uni") { this.a[i] = r.cell.line; if (r.cell.change) this.extra.set(i, r.cell.change); }
    else if (r.k === "split") {
      this.a[i] = r.left ? r.left.line : -1;
      this.b[i] = r.right ? r.right.line : -1;
      if (r.left?.change || r.right?.change) this.extra.set(i, [r.left?.change ?? null, r.right?.change ?? null]);
    } else if (r.k === "notice") this.extra.set(i, r.text);
    else if (r.k === "end") this.a[i] = r.next ? 1 : 0;
  }

  at(i) {
    if (i < 0 || i >= this.length) return undefined;
    const k = KINDS[this.kind[i]], file = this.file[i], hunk = this.hunk[i], part = this.part[i];
    switch (k) {
      case "uni": return { k, file, hunk, part, cell: { line: this.a[i], change: this.extra.get(i) ?? null } };
      case "split": {
        const ch = this.extra.get(i);
        const left = this.a[i] >= 0 ? { line: this.a[i], change: ch?.[0] ?? null } : null;
        const right = this.b[i] >= 0 ? { line: this.b[i], change: ch?.[1] ?? null } : null;
        return { k, file, hunk, part, left, right };
      }
      case "notice": return { k, file, text: this.extra.get(i) };
      case "end": return { k, file, next: this.a[i] === 1 };
      case "diffend": return { k };
      default: return { k, file, hunk };
    }
  }

  // The row of file `file`'s name bar, or -1.
  fileRow(file) {
    for (let i = 0; i < this.length; i++) if (this.kind[i] === 0 && this.file[i] === file) return i;
    return -1;
  }
}

// --- the file tree ------------------------------------------------------------------------

// The changed files as a folder tree, like an editor's: folders first, then files, by name;
// a folder holding only one folder shows as one (`src/ui`); each folder sums its files'
// lines. Nodes in display order: { name, path, depth, dir, file (index), added, removed }.
export function buildTree(files) {
  const root = { dirs: new Map(), files: [] };
  files.forEach((f, i) => {
    const parts = f.path.split("/");
    const name = parts.pop();
    let dir = root;
    for (const part of parts) {
      if (!dir.dirs.has(part)) dir.dirs.set(part, { dirs: new Map(), files: [] });
      dir = dir.dirs.get(part);
    }
    dir.files.push([name, i]);
  });
  const out = [];
  const byName = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
  const flatten = (dir, prefix, depth) => {
    let total = [0, 0];
    for (const key of [...dir.dirs.keys()].sort(byName)) {
      let name = key, child = dir.dirs.get(key);
      while (child.files.length === 0 && child.dirs.size === 1) {
        const [next, grand] = [...child.dirs.entries()][0];
        name = `${name}/${next}`;
        child = grand;
      }
      const path = prefix ? `${prefix}/${name}` : name;
      const node = { name, path, depth, dir: true, file: -1, added: 0, removed: 0 };
      out.push(node);
      const [a, r] = flatten(child, path, depth + 1);
      node.added = a; node.removed = r;
      total = [total[0] + a, total[1] + r];
    }
    const sorted = [...dir.files].sort((x, y) => byName(x[0], y[0]) || x[1] - y[1]);
    for (const [name, i] of sorted) {
      const a = files[i].added ?? 0, r = files[i].removed ?? 0;
      total = [total[0] + a, total[1] + r];
      out.push({ name, path: files[i].path, depth, dir: false, file: i, added: a, removed: r });
    }
    return total;
  };
  flatten(root, "", 0);
  return out;
}

// The nodes shown with these folders folded, by their index in `nodes`.
export function visibleNodes(nodes, folded) {
  const out = [];
  let under = null;
  nodes.forEach((n, i) => {
    if (under !== null) {
      if (n.path.startsWith(under) && n.path[under.length] === "/") return;
      under = null;
    }
    if (n.dir && folded.includes(n.path)) under = n.path;
    out.push(i);
  });
  return out;
}
