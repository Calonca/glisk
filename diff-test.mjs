// The diff view's parser and wrapping: `node --test diff-test.mjs`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { parseDiff, parseFiles, splitDiff, parseArg, changed, diffRows, parseRangeSpec, rangeKey, EMPTY_TREE, buildTree, visibleNodes, RowStore, diffRowsIter } from "./mod/diff_parse.js";
import { makeFit, segments, widthOf, wrap, wrappedLines } from "./mod/diff_wrap.js";

test("hunks: line numbers, kinds and the enclosing function", () => {
  const d = parseDiff([
    "diff --git a/src/app.js b/src/app.js",
    "--- a/src/app.js",
    "+++ b/src/app.js",
    "@@ -3,4 +3,5 @@ function load() {",
    " const a = 1;",
    "-const b = 2;",
    "+const b = 3;",
    "+const c = 4;",
    "@@ -20,2 +21,1 @@",
    " x",
    "-y",
  ].join("\n"));
  assert.equal(d.hunks.length, 2);
  assert.equal(d.hunks[0].context, "function load() {");
  assert.deepEqual(d.hunks[0].lines.map((l) => [l.kind, l.old, l.new]), [[" ", 3, 3], ["-", 4, null], ["+", null, 4], ["+", null, 5]]);
  assert.deepEqual(d.hunks[1].lines.map((l) => [l.kind, l.old, l.new]), [[" ", 20, 21], ["-", 21, null]]);
  assert.equal(d.digits, 2);
});

test("a removed line that looks like a header stays a removed line", () => {
  const d = parseDiff("diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,1 @@\n--- not a header\n keep\n");
  assert.equal(d.hunks[0].lines[0].kind, "-");
  assert.equal(d.hunks[0].lines[0].text, "-- not a header");
});

test("binary files, and the no-newline marker", () => {
  assert.equal(parseDiff("diff --git a/l.bin b/l.bin\nBinary files /dev/null and b/l.bin differ\n").binary, true);
  const d = parseDiff("@@ -1 +1 @@\n-old\n\\ No newline at end of file\n+new\n\\ No newline at end of file\n");
  assert.deepEqual(d.hunks[0].lines.map((l) => l.kind), ["-", "+"]);
});

test("a whole diff split by file: renames, binary, quoted paths, a cut end", () => {
  const out = [
    "diff --git a/docs/notes.txt b/docs/guide.txt",
    "similarity index 100%",
    "rename from docs/notes.txt",
    "rename to docs/guide.txt",
    "diff --git a/logo.bin b/logo.bin",
    "Binary files /dev/null and b/logo.bin differ",
    'diff --git "a/caf\\303\\251.txt" "b/caf\\303\\251.txt"',
    '--- "a/caf\\303\\251.txt"',
    '+++ "b/caf\\303\\251.txt"',
    "@@ -1 +1 @@",
    "-a",
    "+b",
    "diff --git a/my notes.md b/my notes.md",
    "--- /dev/null",
    "+++ b/my notes.md",
    "@@ -0,0 +1 @@",
    "+x",
  ].join("\n");
  assert.deepEqual(splitDiff(out, false).map(([p]) => p), ["docs/guide.txt", "logo.bin", null, "my notes.md"]);
  assert.deepEqual(splitDiff(out, true).map(([p]) => p), ["docs/guide.txt", "logo.bin", null]);
});

test("file list from name-status and numstat", () => {
  const names = "M\0src/app.js\0A\0logo.bin\0R100\0docs/notes.txt\0docs/guide.txt\0D\0old.txt\0";
  const numstat = "3\t1\tsrc/app.js\0-\t-\tlogo.bin\0" + "0\t0\t\0docs/notes.txt\0docs/guide.txt\0" + "0\t5\told.txt\0";
  assert.deepEqual(parseFiles(names, numstat).map((f) => [f.path, f.oldPath, f.status, f.added, f.removed]), [
    ["src/app.js", null, "M", 3, 1],
    ["logo.bin", null, "A", null, null],
    ["docs/guide.txt", "docs/notes.txt", "R", 0, 0],
    ["old.txt", null, "D", 0, 5],
  ]);
});

test("what a diff is opened with", () => {
  assert.deepEqual(parseArg("branch:src/a:b.rs"), { source: "branch", file: "src/a:b.rs" });
  assert.deepEqual(parseArg("a1b2c3d"), { source: { commit: "a1b2c3d" }, file: null });
  assert.equal(parseArg("--output=x"), null);
});

test("changed words, wrapping, side-by-side rows", () => {
  assert.deepEqual(changed("let x = 5;", "let x = 6;"), [[8, 9], [8, 9]]);
  assert.equal(changed("abc", "xyz"), null);
  assert.deepEqual(wrap("aaaa bbbb cccc", 6), [[0, 5], [5, 10], [10, 14]]);
  const d = parseDiff("@@ -1,2 +1,2 @@\n same\n-old\n+new\n");
  assert.deepEqual(diffRows(0, d, true, null).map((r) => r.k), ["hunk", "split", "split"]);
});

// The rows' text put back together, and the cells each takes at most.
const joined = (text, pieces) => pieces.map(([a, b]) => text.slice(a, b)).join("");
const FIT = (room) => makeFit(room, new Map([[0x6f22, 1.667], [0xd55c, 1.534], [0x1f600, 2.08], [0x1f389, 2.08], [0x1f1ef, 1], [0x1f1f5, 1], [0x1f468, 2.08], [0x200d, 0], [0xfe0f, 0], [0x2764, 2.08], [0x301, 0]]), 0.1);

test("wide characters are wrapped by their width", () => {
  const ja = "日本語の文章がここにある。".repeat(7);
  const pieces = wrap(ja, FIT(20));
  assert.equal(joined(ja, pieces), ja);
  for (const [a, b] of pieces) assert.ok((b - a) * 1.667 <= 20);
  assert.ok(pieces.slice(0, -1).every(([a, b]) => b - a === 11));
  assert.equal(wrappedLines(ja, FIT(20)), pieces.length);
  // As many rows whichever way they are counted; a plain line as before.
  assert.equal(wrappedLines("a".repeat(21), FIT(20)), 2);
  assert.deepEqual(wrap("aaaa bbbb cccc", FIT(6)), [[0, 5], [5, 10], [10, 14]]);
});

test("no row begins or ends inside a character", () => {
  for (const text of ["😀🎉".repeat(30), "a" + "😀".repeat(40), "🇯🇵".repeat(20), "👨‍👨‍👨x".repeat(12), "❤️".repeat(30), "e\u0301".repeat(60)]) {
    for (let room = 2; room < 24; room += 0.7) {
      const pieces = wrap(text, FIT(room));
      assert.equal(joined(text, pieces), text);
      for (const [a, b] of pieces) {
        assert.ok(b > a, `an empty row in ${text} at ${room}`);
        assert.ok(text.slice(a, b).isWellFormed(), `half a character in ${text} at ${room}`);
        if (room > 9) assert.ok(!/^[\u0301\u200d\ufe0f]/.test(text.slice(a, b)) && !/\u200d$/.test(text.slice(a, b)), `a mark on its own in ${text} at ${room}`);
      }
    }
  }
  assert.deepEqual(wrap("🇯🇵🇯🇵", FIT(3.4)), [[0, 4], [4, 8]]);
});

test("what isn't measured is taken as wide, and asked for", () => {
  const fit = FIT(10);
  const pieces = wrap("λμ→x".repeat(6), fit);
  assert.ok(pieces.length >= 6);
  assert.deepEqual([...fit.missing].sort((a, b) => a - b), [0x3bb, 0x3bc, 0x2192]);
});

test("the widths of a line's parts", () => {
  const fit = FIT(10);
  assert.equal(widthOf(fit, "abc"), 3);
  assert.ok(Math.abs(widthOf(fit, "a漢字") - 4.334) < 1e-9);
  assert.equal(widthOf(fit, "😀"), null);
  for (const text of ["a漢😀b e\u0301x 1️⃣k ああ", "", "plain", "👨‍👨‍👨", "עברית abc"]) assert.equal(segments(text).join(""), text);
  assert.deepEqual(segments("a漢😀b"), ["a漢", "😀", "b"]);
});

test("what a diff compares: ranges, a commit, base and head", () => {
  assert.deepEqual(parseRangeSpec("origin/main...feature"), { mergeBase: ["origin/main", "feature"], head: "feature" });
  assert.deepEqual(parseRangeSpec("main..HEAD"), { base: "main", head: "HEAD" });
  assert.deepEqual(parseRangeSpec("...topic"), { mergeBase: ["HEAD", "topic"], head: "topic" });
  assert.deepEqual(parseRangeSpec("abc123^!"), { commit: "abc123" });
  assert.deepEqual(parseRangeSpec("HEAD"), { commit: "HEAD" });
  assert.deepEqual(parseRangeSpec("uncommitted"), { worktree: true, base: "HEAD" });
  assert.deepEqual(parseRangeSpec("unpushed"), { upstream: true });
  assert.deepEqual(parseRangeSpec("branch"), { branch: true });
  assert.deepEqual(parseRangeSpec(null, "main"), { worktree: true, base: "main" });
  assert.deepEqual(parseRangeSpec("", "main", "feature"), { base: "main", head: "feature" });
  // never an option, a space or nothing
  assert.equal(parseRangeSpec("--output=x"), null);
  assert.equal(parseRangeSpec("a b..c"), null);
  assert.equal(parseRangeSpec("main...-x"), null);
  assert.equal(parseRangeSpec(null, "-p"), null);
  assert.equal(parseRangeSpec(null, null), null);
  assert.equal(parseRangeSpec("", ""), null);
  assert.notEqual(rangeKey(parseRangeSpec("a...b")), rangeKey(parseRangeSpec("a..b")));
  assert.equal(EMPTY_TREE.length, 40);
});

test("the file tree: folders first, single-child folders joined, folding", () => {
  const files = parseFiles("M\0src/ui/a.rs\0A\0src/ui/b.rs\0M\0README.md\0", "1\t2\tsrc/ui/a.rs\0" + "3\t0\tsrc/ui/b.rs\0" + "-\t-\tREADME.md\0");
  const tree = buildTree(files);
  assert.deepEqual(tree.map((n) => [n.name, n.depth, n.dir, n.added, n.removed]), [["src/ui", 0, true, 4, 2], ["a.rs", 1, false, 1, 2], ["b.rs", 1, false, 3, 0], ["README.md", 0, false, 0, 0]]);
  assert.equal(files[2].added, null);
  assert.deepEqual(visibleNodes(tree, ["src/ui"]), [0, 3]);
});

test("rows: packed and read back, a file's bar found", () => {
  const d = parseDiff("@@ -1,2 +1,2 @@\n keep\n-old line\n+new line\n");
  const store = new RowStore();
  store.add({ k: "file", file: 0 });
  for (const r of diffRowsIter(0, d, false, null)) store.add(r);
  store.add({ k: "end", file: 0, next: true });
  assert.equal(store.length, 6);
  assert.equal(store.fileRow(0), 0);
  assert.deepEqual(store.at(3).cell.change, [0, 3]);
  assert.deepEqual(store.at(5), { k: "end", file: 0, next: true });
  // side by side: one row a pair
  const side = [...diffRowsIter(0, d, true, null)];
  assert.deepEqual(side.map((r) => r.k), ["hunk", "split", "split"]);
});
