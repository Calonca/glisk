//! `read: "diff"`: a unified diff (as `git show` or `git diff` print it) made into records a
//! layout can draw, the way a diff viewer does: one row per file bar, hunk and line, with both
//! line numbers, and the files with their counts.
//!
//! ```text
//! {"files": [{"path", "dir", "name", "old_path", "status", "added", "removed",
//!              "row", "end", "split_row", "split_end", "stop", "longest"}],
//!  "rows":  [{"kind", "file", "old", "new", "text"}],
//!  "tree":  [{"kind", "depth", "name", "file", "status", "added", "removed"}],
//!  "split": [{"kind", "file", "old", "old_text", "old_kind", "new", "new_text", "new_kind", "text"}],
//!  "stops": [{"row", "split_row", "kind", "file", "next_file", "prev_file", "next_hunk", "prev_hunk"}],
//!  "added", "removed", "longest"}   (longest: a line's characters, the most; per file too)
//! ```
//! Files come in the order a file list shows them: at each level folders first, then files, by
//! name (as diff-js lists them). `tree` is that list: `dir` rows (`name` "src/", `file` the first
//! file under it, the counts of all under it) and `file` rows (`name` without its folder), each
//! with its `depth`. Each file's rows end with an `end` row (`text` its name).
//! `split` is the same diff side by side: `kind` file, hunk and note as in `rows` (`text`), and
//! `pair`: an old line (`old`, `old_text`, `old_kind` del or same) beside a new one (`new_kind`
//! add or same); a side without a line has "" in all three. Removed lines are paired with the
//! added lines that follow them, in order. A file's rows are `row` up to `end` (not included),
//! side by side `split_row` up to `split_end`; `stop` is the index of its bar in `stops`.
//! `stops` are the places keys jump to: each file's bar and each hunk, in order, each with the
//! index (in `stops`) of the next and previous file bar and hunk (itself at either end), so a
//! layout steps through them with a state: `key "tab" on stop = $diff.stops[stop].next_file`
//! and `list r in $diff.rows at $diff.stops[stop].row`.
//! Tabs in code are spaces (to the next multiple of 4). `kind` is `file` (the file's bar; `text` its path), `hunk` (`text` the hunk's context, the
//! function it is in), `add`, `del`, `same` (`text` the line without its sign) or `note` ("binary
//! file", "no newline at end of file"). `old` and `new` are line numbers, or "" where a side has
//! none. `row` is the index of the file's bar in `rows`, to scroll to. `status` is git's letter:
//! M, A (added), D (deleted), R (renamed). Text before the first file (a commit's header) is
//! left out.

use crate::json::Value;
use std::collections::BTreeMap;

struct File {
    path: String,
    old_path: String,
    status: &'static str,
    added: usize,
    removed: usize,
    row: usize,
}

/// A path from a `diff --git` or `---`/`+++` line: quotes taken off, `a/` or `b/` dropped.
fn path_of(s: &str) -> String {
    let s = s.trim_end();
    let s = match s.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        Some(q) => unquote(q),
        None => s.to_string(),
    };
    match s.get(..2) {
        Some("a/") | Some("b/") => s[2..].to_string(),
        _ => s,
    }
}

/// git's C-style quoting of unusual paths: `\t`, `\"`, `\\`, octal bytes.
fn unquote(s: &str) -> String {
    let mut bytes = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 1 < b.len() {
            let c = b[i + 1];
            if c.is_ascii_digit() && i + 4 <= b.len() {
                if let Ok(n) = u8::from_str_radix(&s[i + 1..i + 4], 8) {
                    bytes.push(n);
                    i += 4;
                    continue;
                }
            }
            bytes.push(match c {
                b't' => b'\t',
                b'n' => b'\n',
                other => other,
            });
            i += 2;
        } else {
            bytes.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `@@ -12,3 +12,4 @@ fn x()`: the first old and new line numbers, and the context after.
fn hunk(line: &str) -> Option<(usize, usize, String)> {
    let rest = line.strip_prefix("@@ ")?;
    let end = rest.find(" @@")?;
    let mut nums = rest[..end].split(' ');
    let start = |p: Option<&str>, sign: char| -> Option<usize> { p?.strip_prefix(sign)?.split(',').next()?.parse().ok() };
    let old = start(nums.next(), '-')?;
    let new = start(nums.next(), '+')?;
    Some((old, new, rest[end + 3..].trim().to_string()))
}

/// A line's tabs as spaces, to the next multiple of 4 (code's width is then its characters).
fn untab(s: &str) -> String {
    if !s.contains('\t') {
        return s.to_string();
    }
    let mut out = String::new();
    let mut col = 0;
    for c in s.chars() {
        if c == '\t' {
            let n = 4 - col % 4;
            out.extend(std::iter::repeat_n(' ', n));
            col += n;
        } else {
            out.push(c);
            col += 1;
        }
    }
    out
}

/// The file list's order, as diff-js shows it: at each level folders first, then files, by name.
fn tree_key(path: &str) -> Vec<(u8, String)> {
    let parts: Vec<&str> = path.split('/').collect();
    parts.iter().enumerate().map(|(i, p)| (if i + 1 < parts.len() { 0 } else { 1 }, p.to_lowercase())).collect()
}

pub fn parse(text: &str) -> Value {
    // the files in the file list's order: the diff's per-file parts sorted, then read
    let mut starts: Vec<usize> = Vec::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if line.starts_with("diff --git ") {
            starts.push(at);
        }
        at += line.len();
    }
    if starts.len() < 2 {
        return parse_one(text);
    }
    let mut parts: Vec<&str> = starts.iter().enumerate().map(|(i, &a)| &text[a..starts.get(i + 1).copied().unwrap_or(text.len())]).collect();
    let path = |part: &str| parse_one(part).get("files").and_then(|f| if let Value::List(l) = f { l.first().cloned() } else { None }).and_then(|f| f.get("path").and_then(|p| p.str().map(str::to_string))).unwrap_or_default();
    let mut keyed: Vec<(Vec<(u8, String)>, &str)> = parts.drain(..).map(|p| (tree_key(&path(p)), p)).collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    let joined: String = keyed.iter().map(|(_, p)| if p.ends_with('\n') { p.to_string() } else { format!("{p}\n") }).collect();
    parse_one(&joined)
}

fn parse_one(text: &str) -> Value {
    let mut files: Vec<File> = Vec::new();
    let mut rows: Vec<Value> = Vec::new();
    let (mut old, mut new) = (0usize, 0usize);
    let mut in_hunk = false;
    let row = |kind: &str, file: usize, o: Option<usize>, n: Option<usize>, text: &str| {
        let num = |x: Option<usize>| x.map_or(Value::s(""), |v| Value::Num(v as f64));
        Value::obj(vec![("kind", Value::s(kind)), ("file", Value::Num(file as f64)), ("old", num(o)), ("new", num(n)), ("text", Value::s(text))])
    };
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some(rest) = line.strip_prefix("diff --git ") {
            // `a/x b/x`: the new path is the second half (quoted, or after " b/")
            let path = if rest.ends_with('"') {
                rest.rfind(" \"").map(|i| path_of(&rest[i + 1..])).unwrap_or_else(|| path_of(rest))
            } else {
                rest.rfind(" b/").map(|i| path_of(&rest[i + 1..])).unwrap_or_else(|| path_of(rest))
            };
            if let Some(prev) = files.last() {
                let name = prev.path.rsplit('/').next().unwrap_or("").to_string();
                rows.push(row("end", files.len() - 1, None, None, &name));
            }
            files.push(File { path, old_path: String::new(), status: "M", added: 0, removed: 0, row: rows.len() });
            rows.push(Value::Null); // the bar, made when the file is complete
            in_hunk = false;
            continue;
        }
        let fi = files.len().wrapping_sub(1);
        let Some(f) = files.last_mut() else { continue };
        if !in_hunk || line.starts_with("@@ ") {
            if line.starts_with("new file mode") {
                f.status = "A";
            } else if line.starts_with("deleted file mode") {
                f.status = "D";
            } else if let Some(p) = line.strip_prefix("rename from ") {
                f.status = "R";
                f.old_path = path_of(p);
            } else if let Some(p) = line.strip_prefix("rename to ") {
                f.path = path_of(p);
            } else if let Some(p) = line.strip_prefix("+++ ") {
                if p != "/dev/null" {
                    f.path = path_of(p);
                }
            } else if line.starts_with("Binary files ") {
                rows.push(row("note", fi, None, None, "binary file"));
            } else if let Some((o, n, ctx)) = hunk(line) {
                old = o;
                new = n;
                in_hunk = true;
                rows.push(row("hunk", fi, None, None, &ctx));
            }
            continue;
        }
        match line.chars().next() {
            Some('+') => {
                f.added += 1;
                rows.push(row("add", fi, None, Some(new), &untab(&line[1..])));
                new += 1;
            }
            Some('-') => {
                f.removed += 1;
                rows.push(row("del", fi, Some(old), None, &untab(&line[1..])));
                old += 1;
            }
            Some(' ') => {
                rows.push(row("same", fi, Some(old), Some(new), &untab(&line[1..])));
                old += 1;
                new += 1;
            }
            Some('\\') => rows.push(row("note", fi, None, None, line.trim_start_matches('\\').trim())),
            // an empty line inside a hunk is an unchanged empty line (some tools drop the space)
            None => {}
            _ => in_hunk = false,
        }
    }
    if let Some(prev) = files.last() {
        let name = prev.path.rsplit('/').next().unwrap_or("").to_string();
        rows.push(row("end", files.len() - 1, None, None, &name));
    }
    let mut out_files = Vec::new();
    for f in &files {
        let (dir, name) = match f.path.rfind('/') {
            Some(i) => (&f.path[..=i], &f.path[i + 1..]),
            None => ("", f.path.as_str()),
        };
        let mut m = BTreeMap::new();
        m.insert("path".to_string(), Value::s(&f.path));
        m.insert("dir".to_string(), Value::s(dir));
        m.insert("name".to_string(), Value::s(name));
        m.insert("old_path".to_string(), Value::s(&f.old_path));
        m.insert("status".to_string(), Value::s(f.status));
        m.insert("added".to_string(), Value::Num(f.added as f64));
        m.insert("removed".to_string(), Value::Num(f.removed as f64));
        m.insert("row".to_string(), Value::Num(f.row as f64));
        out_files.push(Value::Obj(m.into()));
    }
    for (i, f) in files.iter().enumerate() {
        rows[f.row] = row("file", i, None, None, &f.path);
    }
    // side by side: removed lines beside the added lines after them
    let mut split: Vec<Value> = Vec::new();
    let mut split_at = vec![0usize; rows.len() + 1]; // a unified row's split row
    let field = |r: &Value, k: &str| r.get(k).cloned().unwrap_or(Value::s(""));
    let kind_of = |r: &Value| r.get("kind").and_then(|k| k.str()).unwrap_or("").to_string();
    let pair = |file: Value, l: Option<&Value>, r: Option<&Value>| {
        let side = |x: Option<&Value>, num: &str| match x {
            Some(x) => (x.get(num).cloned().unwrap_or(Value::s("")), field(x, "text"), field(x, "kind")),
            None => (Value::s(""), Value::s(""), Value::s("")),
        };
        let (o, ot, ok) = side(l, "old");
        let (n, nt, nk) = side(r, "new");
        Value::obj(vec![("kind", Value::s("pair")), ("file", file), ("old", o), ("old_text", ot), ("old_kind", ok), ("new", n), ("new_text", nt), ("new_kind", nk), ("text", Value::s(""))])
    };
    let mut i = 0;
    while i < rows.len() {
        split_at[i] = split.len();
        let r = &rows[i];
        match kind_of(r).as_str() {
            "del" | "add" => {
                let start = i;
                while i < rows.len() && kind_of(&rows[i]) == "del" {
                    i += 1;
                }
                let dels = start..i;
                let adds_start = i;
                while i < rows.len() && kind_of(&rows[i]) == "add" {
                    i += 1;
                }
                let (nd, na) = (dels.len(), i - adds_start);
                for k in 0..nd.max(na) {
                    let l = (k < nd).then(|| &rows[start + k]);
                    let rr = (k < na).then(|| &rows[adds_start + k]);
                    split.push(pair(field(r, "file"), l, rr));
                }
                for j in start..i {
                    split_at[j] = split_at[start];
                }
                continue;
            }
            "same" => split.push(pair(field(r, "file"), Some(r), Some(r))),
            _ => {
                let mut x = r.clone();
                if let Value::Obj(m) = &mut x {
                    for k in ["old_text", "old_kind", "new_text", "new_kind"] {
                        m.insert(k.to_string(), Value::s(""));
                    }
                }
                split.push(x);
            }
        }
        i += 1;
    }
    split_at[rows.len()] = split.len();
    let ends: Vec<usize> = (0..files.len()).map(|i| files.get(i + 1).map_or(rows.len(), |n| n.row)).collect();
    for (i, f) in out_files.iter_mut().enumerate() {
        if let Value::Obj(m) = f {
            m.insert("end".into(), Value::Num(ends[i] as f64));
            m.insert("split_row".into(), Value::Num(split_at[files[i].row] as f64));
            m.insert("split_end".into(), Value::Num(split_at[ends[i]] as f64));
        }
    }
    // each file's longest line, in characters, for a sideways scroll
    let mut longest_all = 0usize;
    for (i, f) in out_files.iter_mut().enumerate() {
        let most = rows[files[i].row..ends[i]]
            .iter()
            .filter(|r| matches!(r.get("kind").and_then(|k| k.str()), Some("add" | "del" | "same")))
            .map(|r| r.get("text").and_then(|t| t.str()).map_or(0, |t| t.chars().count()))
            .max()
            .unwrap_or(0);
        longest_all = longest_all.max(most);
        if let Value::Obj(m) = f {
            m.insert("longest".into(), Value::Num(most as f64));
        }
    }
    // the stops: file bars and hunks, with their neighbours of each kind
    let marks: Vec<(usize, bool, usize)> = rows
        .iter()
        .enumerate()
        .filter_map(|(i, r)| match r.get("kind").and_then(|k| k.str()) {
            Some("file") => Some((i, true, r.get("file").and_then(|f| f.num()).unwrap_or(0.0) as usize)),
            Some("hunk") => Some((i, false, r.get("file").and_then(|f| f.num()).unwrap_or(0.0) as usize)),
            _ => None,
        })
        .collect();
    let near = |i: usize, file: bool, forward: bool| -> usize {
        let found = if forward { (i + 1..marks.len()).find(|&j| marks[j].1 == file) } else { (0..i).rev().find(|&j| marks[j].1 == file) };
        found.unwrap_or(i)
    };
    let stops: Vec<Value> = marks
        .iter()
        .enumerate()
        .map(|(i, (row, file, fi))| {
            Value::obj(vec![
                ("row", Value::Num(*row as f64)),
                ("split_row", Value::Num(split_at[*row] as f64)),
                ("kind", Value::s(if *file { "file" } else { "hunk" })),
                ("file", Value::Num(*fi as f64)),
                ("next_file", Value::Num(near(i, true, true) as f64)),
                ("prev_file", Value::Num(near(i, true, false) as f64)),
                ("next_hunk", Value::Num(near(i, false, true) as f64)),
                ("prev_hunk", Value::Num(near(i, false, false) as f64)),
            ])
        })
        .collect();
    for (si, (_, is_file, fi)) in marks.iter().enumerate() {
        if *is_file {
            if let Some(Value::Obj(m)) = out_files.get_mut(*fi) {
                m.insert("stop".into(), Value::Num(si as f64));
            }
        }
    }
    // the file list: folders (`dir`, the first file under it in `file`) and files, by depth
    let mut tree: Vec<(String, Value)> = Vec::new(); // (a folder's path, its row)
    let mut open: Vec<&str> = Vec::new();
    for (i, f) in files.iter().enumerate() {
        let parts: Vec<&str> = f.path.split('/').collect();
        let dirs = &parts[..parts.len() - 1];
        let common = open.iter().zip(dirs).take_while(|(a, b)| a == b).count();
        open.truncate(common);
        for d in &dirs[common..] {
            let at = format!("{}/", dirs[..=open.len()].join("/"));
            tree.push((at, Value::obj(vec![("kind", Value::s("dir")), ("depth", Value::Num(open.len() as f64)), ("name", Value::s(format!("{d}/"))), ("file", Value::Num(i as f64)), ("status", Value::s("")), ("added", Value::Num(0.0)), ("removed", Value::Num(0.0))])));
            open.push(d);
        }
        let name = parts[parts.len() - 1];
        tree.push((String::new(), Value::obj(vec![("kind", Value::s("file")), ("depth", Value::Num(dirs.len() as f64)), ("name", Value::s(name)), ("file", Value::Num(i as f64)), ("status", Value::s(f.status)), ("added", Value::Num(f.added as f64)), ("removed", Value::Num(f.removed as f64))])));
    }
    let tree: Vec<Value> = tree
        .into_iter()
        .map(|(dir, mut v)| {
            if !dir.is_empty() {
                let under = files.iter().filter(|f| f.path.starts_with(&dir));
                let (a, r) = under.fold((0, 0), |(a, r), f| (a + f.added, r + f.removed));
                if let Value::Obj(m) = &mut v {
                    m.insert("added".into(), Value::Num(a as f64));
                    m.insert("removed".into(), Value::Num(r as f64));
                }
            }
            v
        })
        .collect();
    let added: usize = files.iter().map(|f| f.added).sum();
    let removed: usize = files.iter().map(|f| f.removed).sum();
    Value::obj(vec![("files", Value::List(out_files)), ("rows", Value::List(rows)), ("split", Value::List(split)), ("tree", Value::List(tree)), ("stops", Value::List(stops)), ("added", Value::Num(added as f64)), ("removed", Value::Num(removed as f64)), ("longest", Value::Num(longest_all as f64))])
}
