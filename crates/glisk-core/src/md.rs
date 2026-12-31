//! Inline markdown in one text (`text line md`): `**bold**`, `*italic*` or `_italic_`, `` `code` ``,
//! `~~strike~~`, `==marked==` (a search's match) and `[label](url)`, read into runs. A mark opens only where it closes later, so a
//! lone `*` stays as it is; `\` before a mark keeps it literal. bind.js has the same reader, and
//! the tests hold the two to the same runs.

/// A run of a text: its letters, a code tone ("" none) and the marks it is drawn with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub tone: &'static str,
    pub b: bool,
    pub i: bool,
    pub mono: bool,
    pub s: bool,
    /// `==marked==`: drawn on the accent's faint fill (a search's match).
    pub mark: bool,
    /// A link's url (the run is drawn as a link; the text's click has it as `link`).
    pub link: Option<String>,
    /// A link's click: the text's, bound with its url as `link`.
    pub click: Option<crate::bind::Click>,
}

impl Run {
    /// Drawn in more than the text's own style.
    pub fn marked(&self) -> bool {
        self.b || self.i || self.mono || self.s || self.mark || self.link.is_some()
    }
}

const ESCAPES: &str = "\\`*_~[]()=";

/// `mark(text, q)`: the text as Markdown that shows it as it is, each match of q (letters in any
/// case) between `==` marks (bind.js `markText` the same).
pub fn mark(text: &str, q: &str) -> String {
    let esc = |s: &[char]| s.iter().fold(String::new(), |mut o, c| {
        if ESCAPES.contains(*c) {
            o.push('\\');
        }
        o.push(*c);
        o
    });
    let low = |c: &char| c.to_lowercase().collect::<String>();
    let t: Vec<char> = text.chars().collect();
    let q: Vec<char> = q.chars().collect();
    if q.is_empty() {
        return esc(&t);
    }
    let (mut out, mut i, mut from) = (String::new(), 0, 0);
    while i + q.len() <= t.len() {
        if t[i..i + q.len()].iter().zip(&q).all(|(a, b)| low(a) == low(b)) {
            out += &esc(&t[from..i]);
            out += "==";
            out += &esc(&t[i..i + q.len()]);
            out += "==";
            i += q.len();
            from = i;
        } else {
            i += 1;
        }
    }
    out + &esc(&t[from..])
}

/// The runs of `s` read as inline markdown.
pub fn runs(s: &str) -> Vec<Run> {
    let c: Vec<char> = s.chars().collect();
    let n = c.len();
    let at = |i: usize, m: &str| m.chars().enumerate().all(|(k, ch)| c.get(i + k) == Some(&ch));
    // where `m` comes again after `from` (not escaped)
    let later = |from: usize, m: &str| -> Option<usize> {
        let mut j = from;
        while j < n {
            if c[j] == '\\' {
                j += 2;
                continue;
            }
            if at(j, m) {
                return Some(j);
            }
            j += 1;
        }
        None
    };
    let alnum = |i: Option<usize>| i.and_then(|i| c.get(i)).is_some_and(|ch| ch.is_alphanumeric());
    let mut out: Vec<Run> = Vec::new();
    let mut cur = Run::default();
    let flush = |cur: &mut Run, out: &mut Vec<Run>| {
        if !cur.text.is_empty() {
            let next = Run { text: String::new(), ..cur.clone() };
            out.push(std::mem::replace(cur, next));
        }
    };
    let (mut b, mut it, mut st, mut mk) = (false, None::<char>, false, false);
    let mut i = 0;
    while i < n {
        let ch = c[i];
        if ch == '\\' && i + 1 < n && ESCAPES.contains(c[i + 1]) {
            cur.text.push(c[i + 1]);
            i += 2;
            continue;
        }
        if ch == '`' {
            // as many backticks as opened it close it; not closed, they are letters
            let ticks = |from: usize| c[from..].iter().take_while(|x| **x == '`').count();
            let k = ticks(i);
            let mut j = i + k;
            let mut end = None;
            while j < n {
                match ticks(j) {
                    0 => j += 1,
                    m if m == k => {
                        end = Some(j);
                        break;
                    }
                    m => j += m,
                }
            }
            if let Some(j) = end {
                flush(&mut cur, &mut out);
                out.push(Run { text: c[i + k..j].iter().collect(), mono: true, ..cur.clone() });
                i = j + k;
            } else {
                cur.text.extend(&c[i..i + k]);
                i += k;
            }
            continue;
        }
        if ch == '[' {
            if let Some(k) = (i + 1..n).find(|&k| c[k] == ']' || c[k] == '[').filter(|&k| c[k] == ']' && c.get(k + 1) == Some(&'(')) {
                if let Some(e) = (k + 2..n).find(|&e| c[e] == ')') {
                    flush(&mut cur, &mut out);
                    let label: String = c[i + 1..k].iter().collect();
                    let url: String = c[k + 2..e].iter().collect();
                    out.push(Run { text: if label.is_empty() { url.clone() } else { label }, link: Some(url.trim().to_string()), ..cur.clone() });
                    i = e + 1;
                    continue;
                }
            }
        }
        let mut toggled = false;
        if at(i, "**") && (b || later(i + 2, "**").is_some()) {
            flush(&mut cur, &mut out);
            b = !b;
            i += 2;
            toggled = true;
        } else if at(i, "~~") && (st || later(i + 2, "~~").is_some()) {
            flush(&mut cur, &mut out);
            st = !st;
            i += 2;
            toggled = true;
        } else if at(i, "==") && (mk || later(i + 2, "==").is_some()) {
            flush(&mut cur, &mut out);
            mk = !mk;
            i += 2;
            toggled = true;
        } else if at(i, "**") || at(i, "~~") || at(i, "==") {
            // a double mark that does not close later: its letters as they are
            cur.text.push(ch);
            cur.text.push(ch);
            i += 2;
            continue;
        } else if ch == '*' || ch == '_' {
            let closes = it == Some(ch) && (ch == '*' || !alnum(Some(i + 1)));
            let opens = it.is_none() && (ch == '*' || !alnum(i.checked_sub(1))) && !c.get(i + 1).is_some_and(|x| x.is_whitespace()) && later(i + 1, &ch.to_string()).is_some();
            if closes || opens {
                flush(&mut cur, &mut out);
                it = if closes { None } else { Some(ch) };
                i += 1;
                toggled = true;
            }
        }
        if toggled {
            cur.b = b;
            cur.i = it.is_some();
            cur.s = st;
            cur.mark = mk;
            continue;
        }
        cur.text.push(ch);
        i += 1;
    }
    flush(&mut cur, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn show(s: &str) -> String {
        runs(s)
            .iter()
            .map(|r| {
                let mut m = String::new();
                for (on, k) in [(r.b, "b"), (r.i, "i"), (r.mono, "c"), (r.s, "s"), (r.mark, "m")] {
                    if on {
                        m.push_str(k);
                    }
                }
                if let Some(l) = &r.link {
                    m.push_str(&format!("@{l}"));
                }
                format!("{}{}", if m.is_empty() { String::new() } else { format!("<{m}>") }, r.text)
            })
            .collect::<Vec<_>>()
            .join("|")
    }

    #[test]
    fn reads_inline_marks() {
        assert_eq!(show("Cover **the beds** now"), "Cover |<b>the beds| now");
        assert_eq!(show("*frost* and _cold_ in snake_case"), "<i>frost| and |<i>cold| in snake_case");
        assert_eq!(show("run `beds --north` first"), "run |<c>beds --north| first");
        assert_eq!(show("~~mint~~ [the guide](https://example.org/beds) ok"), "<s>mint| |<@https://example.org/beds>the guide| ok");
        assert_eq!(show("***both***"), "<bi>both");
        assert_eq!(show("the ==frost== bed, a == b"), "the |<m>frost| bed, a == b");
        // unclosed marks and escapes stay literal
        assert_eq!(show("2 * 3 and **open"), "2 * 3 and **open");
        assert_eq!(show(r"a \*b\* c"), "a *b* c");
        assert_eq!(show("[no link] (x)"), "[no link] (x)");
        assert_eq!(show("``a ` b`` and `open and ``` too"), "<c>a ` b| and `open and ``` too");
    }

    fn shown(s: &str) -> Vec<String> {
        doc(s)
            .iter()
            .map(|b| {
                let f = |k: &str| b.get(k).map(|v| v.display()).unwrap_or_default();
                let lines = match b.get("lines") {
                    Some(crate::json::Value::List(l)) => l.iter().map(|x| x.display()).collect::<Vec<_>>().join("/"),
                    _ => f("text"),
                };
                format!("{}{} {}", f("kind"), f("level"), lines).trim().to_string()
            })
            .collect()
    }

    #[test]
    fn reads_a_document() {
        // a paragraph's lines are one; blank lines part blocks, none at the ends
        assert_eq!(shown("\n\none\r\ntwo\n\n\nthree\n"), ["para0 one two", "blank0", "para0 three"]);
        assert_eq!(shown("## Why\ntext"), ["heading2 Why", "para0 text"]);
        // an item's next lines go on with it, also without the indent
        assert_eq!(shown("- a\n  more\n  - b\n1. c\nlast"), ["list0 a more", "list1 b", "list0 c last"]);
        assert_eq!(shown("> a\n> b\n\n> c"), ["quote0 a b", "blank0", "quote0 c"]);
        assert_eq!(shown("> a\n>\n> b"), ["quote0 a", "quote0 b"]);
        assert_eq!(shown("```rs\nlet a;\n\n  b\n```\nend"), ["code0 let a;//  b", "para0 end"]);
        // bold over a line break is one text
        assert_eq!(shown("**a\nb**"), ["para0 **a b**"]);
    }

    #[test]
    fn a_document_keeps_what_does_not_close() {
        assert_eq!(shown("a\n```\n# b\nc"), ["para0 a", "para0 ```", "heading1 b", "para0 c"]);
        assert_eq!(shown("```\nx\n```\n```rs\ny"), ["code0 x", "para0 ```rs", "para0 y"]);
        assert_eq!(shown("```one line```"), ["para0 ```one line```"]);
        assert!(shown("").is_empty() && shown("\n \n").is_empty());
        for s in ["#", "#no", "-", ">", "|", "| a", "[a](", "**", "`", "1.", "---", "\\"] {
            doc(s);
            runs(s);
        }
    }
}

/// `md_blocks(lines)`: a Markdown text's lines as rows to draw one by one (bind.js `mdBlocks` the
/// same): `{kind, text, level, lang, done, cells, header}`. kind: heading (level 1 to 6), para,
/// list and task (level: the indent, 2 spaces a step; a task's `done`), quote, code (a line in a
/// fence, `lang` its info: ```py), table (`cells`, `header` on the row over a `|---|` line), rule
/// (`---`) and blank. Fence lines and a table's `|---|` line give no row.
/// `md_blocks(lines, true)`: a fenced code block as one block (`lines`, its lines) and a table as
/// one (`rows`: `{cells, header}`), so each can scroll sideways on its own. A table row's `align`:
/// each column's alignment from its `|:--|:-:|--:|` line (left, center, right); a table's `cols`:
/// its columns' widths (`table_cols`).
pub fn whole_blocks(lines: &[String]) -> Vec<crate::json::Value> {
    use crate::json::Value;
    let mut out: Vec<Value> = Vec::new();
    for b in blocks(lines) {
        let Value::Obj(m) = &b else { continue };
        let kind = m.get("kind").map(|k| k.display()).unwrap_or_default();
        if let Some(Value::Obj(last)) = out.last_mut() {
            let same = last.get("kind").map(|k| k.display()) == Some(kind.clone());
            if same && kind == "code" && last.get("lang") == m.get("lang") {
                if let Some(Value::List(ls)) = last.get_mut("lines") {
                    ls.push(m.get("text").cloned().unwrap_or(Value::Null));
                }
                continue;
            }
            if same && kind == "table" {
                if let Some(Value::List(rs)) = last.get_mut("rows") {
                    rs.push(Value::obj(vec![("cells", m.get("cells").cloned().unwrap_or(Value::List(vec![]))), ("header", m.get("header").cloned().unwrap_or(Value::Bool(false)))]));
                }
                continue;
            }
        }
        let mut n = m.clone();
        if kind == "code" {
            n.insert("lines".into(), Value::List(vec![m.get("text").cloned().unwrap_or(Value::Null)]));
        } else if kind == "table" {
            n.insert("rows".into(), Value::List(vec![Value::obj(vec![("cells", m.get("cells").cloned().unwrap_or(Value::List(vec![]))), ("header", m.get("header").cloned().unwrap_or(Value::Bool(false)))])]));
        }
        out.push(Value::Obj(n));
    }
    for b in out.iter_mut() {
        let Value::Obj(m) = b else { continue };
        if let Some(cols) = m.get("rows").map(table_cols) {
            m.insert("cols".into(), cols);
        }
    }
    out
}

/// A column no wider than this for its text alone: a longer one wraps.
const COL_MOST: f64 = 480.0;
/// A text no wider than this stays on one line.
const COL_SHORT: f64 = 130.0;
/// Where the table has less room, a longer text's column keeps this, or its longest word up to the most.
const COL_LEAST: (f64, f64) = (80.0, 240.0);

/// A table's columns, each `{width, least}` in pixels: as wide as its widest cell is drawn (a
/// link's label without its address, no marks), and the least it gives way to by wrapping
/// (rt.js `tableCols` the same).
fn table_cols(rows: &crate::json::Value) -> crate::json::Value {
    use crate::json::Value;
    let Value::List(rows) = rows else { return Value::List(vec![]) };
    let mut cols: Vec<(f64, f64)> = Vec::new();
    for r in rows {
        let bold = matches!(r.get("header"), Some(Value::Bool(true)));
        let Some(Value::List(cells)) = r.get("cells") else { continue };
        for (i, c) in cells.iter().enumerate() {
            // the text's width and its longest word's
            let (mut all, mut word, mut longest) = (0.0, 0.0, 0.0f64);
            for run in runs(&c.display()) {
                for ch in run.text.chars() {
                    // (code in a text is drawn a little wider than the layout has it)
                    let w = crate::layout::letters_width(ch.encode_utf8(&mut [0; 4]), 13.0, run.mono, bold || run.b) * if run.mono { 1.06 } else { 1.0 };
                    all += w;
                    word = if ch == ' ' { 0.0 } else { word + w };
                    longest = longest.max(word);
                }
            }
            // (a text wraps 4 % short of its room: layout.rs `wrap_px`)
            let px = |w: f64| (w / 0.96).ceil() + 1.0;
            let width = px(all).min(COL_MOST);
            let least = if width <= COL_SHORT { width } else { width.min(px(longest).clamp(COL_LEAST.0, COL_LEAST.1)) };
            if i == cols.len() {
                cols.push((0.0, 0.0));
            }
            cols[i] = (cols[i].0.max(width), cols[i].1.max(least));
        }
    }
    Value::List(cols.into_iter().map(|(w, l)| Value::obj(vec![("width", Value::Num(w)), ("least", Value::Num(l))])).collect())
}

/// A fence's info (a ``` line; one with more backticks in it is code in a paragraph).
fn fence_of(t: &str) -> Option<&str> {
    t.strip_prefix("```").filter(|r| !r.contains('`'))
}

/// `md_doc(text)`: a Markdown text's blocks as `markdown` draws them (bind.js `mdDoc` the same):
/// as `md_blocks(lines, true)`, with a paragraph's lines one text (a list item's and a quote's
/// too), one blank between blocks and none at the ends. A fence that never closes is text.
pub fn doc(text: &str) -> Vec<crate::json::Value> {
    use crate::json::Value;
    let lines: Vec<String> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect();
    let mut open = None;
    for (i, l) in lines.iter().enumerate() {
        if fence_of(l.trim()).is_some() {
            open = if open.is_some() { None } else { Some(i) };
        }
    }
    let literal = |l: &str| {
        Value::obj(vec![("kind", Value::s("para")), ("text", Value::s(l.trim())), ("level", Value::Num(0.0)), ("literal", Value::Bool(true))])
    };
    let all = match open {
        Some(i) => {
            let mut a = whole_blocks(&lines[..i]);
            a.push(literal(&lines[i]));
            a.extend(whole_blocks(&lines[i + 1..]));
            a
        }
        None => whole_blocks(&lines),
    };
    let field = |v: &Value, k: &str| v.get(k).map(|x| x.display()).unwrap_or_default();
    let mut out: Vec<Value> = Vec::new();
    // a quote's empty line parts its paragraphs
    let mut parted = false;
    for b in all {
        let (kind, t) = (field(&b, "kind"), field(&b, "text"));
        if kind == "quote" && t.is_empty() {
            parted = true;
            continue;
        }
        if kind == "blank" && out.last().is_none_or(|l| field(l, "kind") == "blank") {
            continue;
        }
        let cut = std::mem::take(&mut parted);
        if let Some(Value::Obj(last)) = out.last_mut() {
            let was = last.get("kind").map(|x| x.display()).unwrap_or_default();
            let on = match kind.as_str() {
                "para" => matches!(was.as_str(), "para" | "list" | "task" | "quote"),
                "quote" => was == "quote",
                _ => false,
            };
            if on && !cut && b.get("literal").is_none() && last.get("literal").is_none() {
                let before = last.get("text").map(|x| x.display()).unwrap_or_default();
                last.insert("text".into(), Value::s(&format!("{before} {t}")));
                continue;
            }
        }
        out.push(b);
    }
    if out.last().is_some_and(|l| field(l, "kind") == "blank") {
        out.pop();
    }
    out
}

pub fn blocks(lines: &[String]) -> Vec<crate::json::Value> {
    use crate::json::Value;
    let row = |kind: &str, text: &str, level: f64| -> std::collections::BTreeMap<String, Value> {
        std::collections::BTreeMap::from([
            ("kind".to_string(), Value::s(kind)),
            ("text".to_string(), Value::s(text)),
            ("level".to_string(), Value::Num(level)),
        ])
    };
    let is_sep = |t: &str| t.starts_with('|') && t.len() > 2 && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '));
    let mut out = Vec::new();
    let mut fence: Option<String> = None;
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim();
        if let Some(rest) = fence_of(t) {
            fence = if fence.is_some() { None } else { Some(rest.trim().to_string()) };
            continue;
        }
        if let Some(lang) = &fence {
            let mut r = row("code", l, 0.0);
            r.insert("lang".into(), Value::s(lang));
            out.push(Value::Obj(r.into()));
            continue;
        }
        let indent = l.chars().take_while(|c| *c == ' ').count() as f64;
        let mut r;
        if t.is_empty() {
            r = row("blank", "", 0.0);
        } else if is_sep(t) {
            continue;
        } else if t.starts_with('|') {
            let inner = t.trim_start_matches('|');
            let inner = inner.strip_suffix('|').unwrap_or(inner);
            let cells: Vec<Value> = inner.split('|').map(|c| Value::s(c.trim())).collect();
            r = row("table", t, 0.0);
            r.insert("cells".into(), Value::List(cells));
            let next = lines.get(i + 1).map(|n| n.trim()).unwrap_or("");
            r.insert("header".into(), Value::Bool(is_sep(next)));
            // each column's alignment, from the table's `|:--|:-:|--:|` line: left, center, right
            let first = (0..=i).rev().take_while(|&j| lines[j].trim().starts_with('|')).last().unwrap_or(i);
            let sep = lines[first..].iter().map(|l| l.trim()).take_while(|l| l.starts_with('|')).find(|l| is_sep(l));
            let align: Vec<Value> = match sep {
                Some(s) => {
                    let s = s.trim_start_matches('|');
                    let s = s.strip_suffix('|').unwrap_or(s);
                    s.split('|')
                        .map(|c| {
                            let c = c.trim();
                            Value::s(if c.starts_with(':') && c.ends_with(':') && c.len() > 1 { "center" } else if c.ends_with(':') { "right" } else { "left" })
                        })
                        .collect()
                }
                None => vec![],
            };
            r.insert("align".into(), Value::List(align));
        } else if let Some(h) = (1..=6).find(|n| t.starts_with(&format!("{} ", "#".repeat(*n)))) {
            r = row("heading", t[h + 1..].trim(), h as f64);
        } else if t == "---" || t == "***" || t == "___" {
            r = row("rule", "", 0.0);
        } else if let Some(q) = t.strip_prefix('>') {
            r = row("quote", q.trim(), 0.0);
        } else if let Some(item) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ ")) {
            let level = (indent / 2.0).floor();
            let lower = item.get(..3).map(str::to_lowercase);
            if matches!(lower.as_deref(), Some("[ ]") | Some("[x]")) {
                r = row("task", item[3..].trim(), level);
                r.insert("done".into(), Value::Bool(lower.as_deref() == Some("[x]")));
            } else {
                r = row("list", item, level);
            }
        } else if let Some((n, rest)) = t.split_once(". ").filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
            r = row("list", rest, (indent / 2.0).floor());
            r.insert("number".into(), Value::Num(n.parse().unwrap_or(0.0)));
        } else {
            r = row("para", t, 0.0);
        }
        out.push(Value::Obj(r.into()));
    }
    out
}
