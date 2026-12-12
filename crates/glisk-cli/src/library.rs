//! The library: widgets kept by name with example data, found again by words. No files here:
//! the caller reads the folder and hands over each widget's name and text.
//!
//! Lookup is word overlap, not an embedding: each widget is indexed by the words of its name,
//! its description, the elements it uses and its data's field names, with plain stemming and a
//! short list of words that mean the same here. For a library of up to a few hundred widgets that
//! is instant and good enough; `list` lets the agent read them all and choose.

use crate::check::{Shape, K};
use crate::syntax::{Elem, Kind};
use crate::compile;
use crate::json::Value;
use std::collections::BTreeMap;

pub struct Entry {
    pub name: String,
    pub source: String,
    /// Where its data comes from, if it has a package: [`Package::describe`].
    pub feed: Option<String>,
}

pub struct Summary {
    pub name: String,
    pub about: String,
    /// The data's form on one line: `title, items[label, value]`.
    pub form: String,
    /// Words to match, with their weight: 3 name, 2 description, 1 elements and fields.
    words: BTreeMap<String, u32>,
    pub error: Option<String>,
    pub feed: Option<String>,
}

impl Summary {
    /// For `find`: the name and the data's form, then the whole description, indented.
    pub fn card(&self) -> String {
        let mut out = format!("{}  (data: {})\n", self.name, self.form);
        if let Some(f) = &self.feed {
            out.push_str(&format!("    data from: {f}\n"));
        }
        let mut line = String::from("   ");
        for w in self.about.split_whitespace() {
            if line.len() + w.len() > 92 {
                out.push_str(&line);
                out.push('\n');
                line = String::from("   ");
            }
            line.push(' ');
            line.push_str(w);
        }
        out.push_str(&line);
        out.push('\n');
        out
    }

    pub fn line(&self) -> String {
        match &self.error {
            Some(e) => format!("{}  (does not check: {e})", self.name),
            None => match &self.feed {
                Some(f) => format!("{} — {} — data: {} — from: {f}", self.name, self.about, self.form),
                None => format!("{} — {} — data: {}", self.name, self.about, self.form),
            },
        }
    }
}

/// The data's form on one line.
pub fn compact(shape: &Shape) -> String {
    fn one(name: &str, s: &Shape) -> String {
        match s.kind {
            K::List => match s.item.as_deref() {
                Some(i) if i.kind == K::Record => format!("{name}[{}]", fields(i)),
                _ => format!("{name}[]"),
            },
            K::Record => format!("{name}{{{}}}", fields(s)),
            _ => name.to_string(),
        }
    }
    fn fields(s: &Shape) -> String {
        s.fields.iter().map(|(k, v)| one(k, v)).collect::<Vec<_>>().join(", ")
    }
    fields(shape)
}

/// Lower case, plural and -ing endings dropped, then the shared word for a few synonyms.
fn stem(w: &str) -> String {
    let w = w.to_lowercase();
    let s = if w.len() > 5 && w.ends_with("ing") {
        w[..w.len() - 3].to_string()
    } else if w.len() > 4 && w.ends_with("ies") {
        format!("{}y", &w[..w.len() - 3])
    } else if w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") {
        w[..w.len() - 1].to_string()
    } else {
        w
    };
    const SAME: [(&str, &[&str]); 9] = [
        ("chart", &["graph", "plot", "histogram", "diagram"]),
        ("image", &["picture", "photo", "pic", "thumbnail", "screenshot", "img"]),
        ("list", &["item", "row", "entry"]),
        ("compare", &["comparison", "versu", "vs", "before", "after", "diff", "change"]),
        ("number", &["value", "count", "amount", "measure", "metric", "stat"]),
        ("time", &["trend", "history", "over", "timeline", "sery", "day", "week", "month"]),
        ("button", &["click", "pick", "choose", "option", "select", "tab"]),
        ("toggle", &["switch", "checkbox", "check", "show", "hide"]),
        ("bar", &["progress", "meter", "gauge", "percent"]),
    ];
    for (to, from) in SAME {
        if s == to || from.contains(&s.as_str()) {
            return to.to_string();
        }
    }
    s
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).filter(|w| !STOP.contains(&w.to_lowercase().as_str())).map(stem)
}

const STOP: [&str; 16] = ["a", "an", "the", "of", "in", "on", "as", "and", "or", "to", "with", "for", "one", "each", "its", "by"];

fn elements(es: &[Elem], out: &mut Vec<&'static str>) {
    for e in es {
        out.push(match &e.kind {
            Kind::Chart { line: true, .. } => "line",
            k => k.name(),
        });
        if matches!(e.kind, Kind::Chart { .. }) {
            out.push("chart");
        }
        elements(&e.kids, out);
        if let Kind::If { otherwise, .. } = &e.kind {
            elements(otherwise, out);
        }
    }
}

fn shape_words(s: &Shape, out: &mut Vec<String>) {
    for (k, v) in &s.fields {
        out.extend(words(k));
        shape_words(v, out);
    }
    if let Some(i) = &s.item {
        shape_words(i, out);
    }
}

pub fn summarize(e: &Entry) -> Summary {
    let mut weights: BTreeMap<String, u32> = BTreeMap::new();
    let mut add = |w: String, n: u32| {
        let x = weights.entry(w).or_insert(0);
        *x = (*x).max(n);
    };
    for w in words(&e.name) {
        add(w, 3);
    }
    match compile(&e.source) {
        Ok(c) => {
            for w in words(&c.widget.about) {
                add(w, 2);
            }
            let mut els = Vec::new();
            elements(&c.widget.root, &mut els);
            for el in els {
                add(stem(el), 1);
            }
            let mut fs = Vec::new();
            shape_words(&c.shape, &mut fs);
            for f in fs {
                add(f, 1);
            }
            if !c.widget.states.is_empty() {
                add("interactive".into(), 1);
            }
            Summary { name: e.name.clone(), about: c.widget.about.clone(), form: compact(&c.shape), words: weights, error: None, feed: e.feed.clone() }
        }
        Err(ds) => {
            let first = ds.first().map(|d| format!("{}:{}: {}", d.at.line, d.at.col, d.msg)).unwrap_or_default();
            Summary { name: e.name.clone(), about: String::new(), form: String::new(), words: weights, error: Some(first), feed: e.feed.clone() }
        }
    }
}

/// Why a description would not help `find`, if it would not: it must say what the widget shows
/// and when to use it in words of its own, not only repeat the name, the elements or the fields.
pub fn description_problem(name: &str, source: &str) -> Option<String> {
    let c = compile(source).ok()?;
    let about = c.widget.about.trim();
    const HOW: &str = "start the widget with comment lines that say what it shows and when to use it, as in\n\
        -- Amounts per label as horizontal bars on one shared scale.\n\
        -- Use it to compare a handful of counts, sizes or durations at a glance.";
    if about.is_empty() {
        return Some(format!("the widget needs a description: {HOW}"));
    }
    let mut known: Vec<String> = words(name).collect();
    let mut els = Vec::new();
    elements(&c.widget.root, &mut els);
    known.extend(els.iter().map(|e| stem(e)));
    shape_words(&c.shape, &mut known);
    let all: Vec<String> = words(about).collect();
    let own = all.iter().filter(|w| !known.contains(w)).collect::<std::collections::BTreeSet<_>>().len();
    if all.len() < 8 || own < 4 {
        return Some(format!(
            "the description is too thin to be found by ({} words, {own} beyond the name, elements and fields; 8 and 4 are needed): {HOW}",
            all.len()
        ));
    }
    None
}

/// The widgets matching `query`, best first, with their scores. Widgets that match no word are left out.
pub fn find<'a>(all: &'a [Summary], query: &str) -> Vec<(u32, &'a Summary)> {
    let q: Vec<String> = words(query).collect();
    let mut hits: Vec<(u32, &Summary)> = all
        .iter()
        .filter(|s| s.error.is_none())
        .map(|s| {
            let score = q.iter().map(|w| s.words.get(w).copied().unwrap_or(0)).sum();
            (score, s)
        })
        .filter(|(score, _)| *score > 0)
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.name.cmp(&b.1.name)));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, src: &str) -> Summary {
        summarize(&Entry { name: name.into(), source: src.into(), feed: None })
    }

    #[test]
    fn thin_descriptions_are_refused() {
        let src = |about: &str| format!("{about}\nfor i in $items\n  bar i.value\n");
        assert!(description_problem("bars", &src("")).unwrap().starts_with("the widget needs a description"));
        assert!(description_problem("bars", &src("-- Bars of items values.")).unwrap().starts_with("the description is too thin"));
        assert_eq!(description_problem("bars", &src("-- Amounts per label as bars on one shared scale.\n-- Use it to compare a handful of counts.")), None);
    }

    #[test]
    fn finds_by_meaning_words() {
        let lib = vec![
            entry("bar-chart", "-- Counts per label as horizontal bars.\nfor i in $items\n  row\n    text i.label\n    bar i.value\n"),
            entry("picture-grid", "-- Pictures with captions.\nrow flex-wrap=\"wrap\"\n  for p in $pictures\n    image p.path\n"),
            entry("trend", "-- A number over time.\nchart $values kind=\"line\"\n"),
        ];
        let names = |q: &str| find(&lib, q).iter().map(|h| h.1.name.as_str()).collect::<Vec<_>>();
        assert_eq!(names("graph of counts")[0], "bar-chart");
        assert_eq!(names("photos")[0], "picture-grid");
        assert_eq!(names("history line")[0], "trend");
        assert!(names("zebra").is_empty());
        assert_eq!(lib[0].form, "items[label, value]");
    }

    #[test]
    fn a_broken_widget_is_listed_not_found() {
        let s = entry("broken", "imge $p\n");
        assert!(s.line().contains("does not check: 1:1"));
        assert!(find(std::slice::from_ref(&s), "image").is_empty());
    }
}

// ---------------------------------------------------------------- packages

/// The data sources a host provides itself, by name. `agents`:
/// `{"projects":[{"name","heading","agents":[{"name","state","label","doing"}]}]}`,
/// state one of working, blocked, done, idle.
pub const HOSTS: [&str; 1] = ["agents"];

/// How a command's output is read.
#[derive(Clone, Debug, PartialEq)]
pub enum Read {
    /// JSON (the default).
    Json,
    /// Picture paths, one per line, each read as `{path, name, w, h}`: its size in pixels from
    /// its file's header (PNG, JPEG, GIF, WebP, BMP; null when not known).
    Images,
    /// The whole output as one text, without its last newline.
    Text,
    /// A list of texts, one per line.
    Lines,
    /// A list of records, one per line, split at tabs into these columns; `true`: read as a number.
    Columns(Vec<(String, bool)>),
    /// The same, but records end with a NUL (`git log -z`), so the last column may hold lines
    /// and tabs (a commit's message body).
    Records(Vec<(String, bool)>),
    /// A unified diff made into files and rows: [`crate::diff`].
    Diff,
    /// `git diff --raw --numstat -M -z` made into the diff's files and their counts, without
    /// their lines: [`crate::diff::parse_stat`].
    DiffStat,
    /// JSON lines: a list of values, one per line (blank lines skipped; a line that is not JSON
    /// becomes `{"error", "line"}`, so one bad line does not lose the rest).
    Jsonl,
    /// Path lines (`find`, `git ls-files`) nested into an object for `walk`: a folder is an
    /// object of what is in it, a file `true`.
    Paths,
}

/// One command: words run without a shell, how its output is read, and the folder it runs in.
/// `{name}` in a word or the folder is a parameter's value.
#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub run: Vec<String>,
    pub read: Read,
    pub cwd: Option<String>,
    /// A source command's data when it fails (exits with an error): `"or": []`, so the layout
    /// can say in words what is missing instead of the widget showing an error.
    pub or: Option<Value>,
    /// What the command reads on its standard input: an action's value (`"stdin": true`).
    pub stdin: Option<String>,
}

impl Command {
    pub fn json(run: Vec<String>) -> Command {
        Command { run, read: Read::Json, cwd: None, or: None, stdin: None }
    }
}

/// Where a library widget's data comes from: kept beside it as `NAME.package.json`. The layout
/// never names it; the package pairs them. No program text anywhere: a host source, or commands
/// that already exist where the widget's space runs.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// `{"host": "agents"}`: the host supplies it.
    Host(String),
    /// `{"run": command}`: the data is what the command prints.
    Run(Command),
    /// `{"run": {"key": command, ...}}`: the data is `{"key": what it prints, ...}`.
    Named(Vec<(String, Command)>),
}

/// A value whoever shows the widget gives each time (`--param dir=...`).
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    pub about: String,
    pub default: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    pub params: Vec<Param>,
    /// None: the data is passed when the widget is shown (the package only declares actions).
    pub source: Option<Source>,
    /// Seconds between runs of the commands (a host source keeps itself current).
    pub every: Option<f64>,
    /// `sooner`: `{"every": N, "while": "a.b"}`: the next run after N seconds instead, while that
    /// place in the data is set (a number not 0, a text or list not empty, true): checks running.
    pub sooner: Option<(f64, String)>,
    /// What buttons may run (`button "Stop" run stop a.id`), by name; `refresh` is built in.
    pub actions: Vec<(String, Act)>,
}

/// A declared action: its commands run in order (stopping at the first that fails), the button's
/// values appended to the last; what the last prints is the new data (`data`), one part of it
/// (`into`), or nothing (the host runs the source again). `answer`: a click answers the intent
/// and the host records it; an answer may run nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct Act {
    pub steps: Vec<Command>,
    pub data: bool,
    pub into: Option<String>,
    pub answer: bool,
    /// `"stdin": true`: the first value a button passes is the last step's standard input (any
    /// text, a whole note or a state as JSON), not a word of it.
    pub stdin: bool,
}

impl Act {
    pub fn plain(run: Vec<String>) -> Act {
        Act { steps: vec![Command::json(run)], data: false, into: None, answer: false, stdin: false }
    }
}

pub const DEFAULT_EVERY: f64 = 60.0;

/// An action's, command's or parameter's name: lower case letters, digits and `_`, starting with
/// a letter.
pub fn action_name_ok(n: &str) -> bool {
    n.chars().next().is_some_and(|c| c.is_ascii_lowercase()) && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn argv(v: &Value, what: &str) -> Result<Vec<String>, String> {
    match v {
        Value::List(xs) if !xs.is_empty() => xs.iter().map(|x| x.str().map(str::to_string).ok_or(format!("{what}: every word is a text"))).collect(),
        _ => Err(format!("{what}: a command is a list of words, as [\"cat\", \"~/x.json\"]")),
    }
}

fn command(v: &Value, what: &str) -> Result<Command, String> {
    let Value::Obj(m) = v else { return argv(v, what).map(Command::json) };
    let run = argv(m.get("run").unwrap_or(&Value::Null), &format!("{what}.run"))?;
    let read = match m.get("read").map(|r| r.str()) {
        None | Some(Some("json")) => Read::Json,
        Some(Some("text")) => Read::Text,
        Some(Some("lines")) => Read::Lines,
        Some(Some("diff")) => Read::Diff,
        Some(Some("diff-stat")) => Read::DiffStat,
        Some(Some("jsonl")) => Read::Jsonl,
        Some(Some("paths")) => Read::Paths,
        Some(Some("images")) => Read::Images,
        Some(Some(r @ ("columns" | "records"))) => {
            let Some(Value::List(cols)) = m.get("columns") else {
                return Err(format!("{what}: \"read\": \"{r}\" needs \"columns\": [\"name\", \"time:number\", ...]"));
            };
            let mut out = Vec::new();
            for c in cols {
                let c = c.str().ok_or(format!("{what}.columns: each column is a name"))?;
                let (n, num) = match c.strip_suffix(":number") {
                    Some(n) => (n, true),
                    None => (c, false),
                };
                if n.is_empty() || !n.chars().all(|c| c.is_alphanumeric() || c == '_') {
                    return Err(format!("{what}.columns: `{c}` is not a name (letters, digits, _; `:number` after it reads a number)"));
                }
                out.push((n.to_string(), num));
            }
            if out.is_empty() {
                return Err(format!("{what}.columns: name at least one column"));
            }
            if r == "records" { Read::Records(out) } else { Read::Columns(out) }
        }
        _ => return Err(format!("{what}.read is json, jsonl, text, lines, columns, records, diff, diff-stat or paths")),
    };
    if m.contains_key("columns") && !matches!(read, Read::Columns(_) | Read::Records(_)) {
        return Err(format!("{what}: \"columns\" goes with \"read\": \"columns\" or \"records\""));
    }
    let cwd = match m.get("cwd") {
        None => None,
        Some(Value::Str(s)) if !s.is_empty() => Some(s.clone()),
        Some(_) => return Err(format!("{what}.cwd is a folder")),
    };
    Ok(Command { run, read, cwd, or: m.get("or").cloned(), stdin: None })
}

fn command_value(c: &Command) -> Value {
    let words = Value::List(c.run.iter().map(Value::s).collect());
    if c.read == Read::Json && c.cwd.is_none() && c.or.is_none() {
        return words;
    }
    let mut p = vec![("run", words)];
    match &c.read {
        Read::Json => {}
        Read::Text => p.push(("read", Value::s("text"))),
        Read::Lines => p.push(("read", Value::s("lines"))),
        Read::Diff => p.push(("read", Value::s("diff"))),
        Read::DiffStat => p.push(("read", Value::s("diff-stat"))),
        Read::Jsonl => p.push(("read", Value::s("jsonl"))),
        Read::Paths => p.push(("read", Value::s("paths"))),
        Read::Images => p.push(("read", Value::s("images"))),
        Read::Columns(cols) | Read::Records(cols) => {
            p.push(("read", Value::s(if matches!(c.read, Read::Records(_)) { "records" } else { "columns" })));
            p.push(("columns", Value::List(cols.iter().map(|(n, num)| Value::s(if *num { format!("{n}:number") } else { n.clone() })).collect())));
        }
    }
    if let Some(d) = &c.cwd {
        p.push(("cwd", Value::s(d)));
    }
    if let Some(v) = &c.or {
        p.push(("or", v.clone()));
    }
    Value::obj(p)
}

/// The parameters named in a word: `{dir}`; `{{` and `}}` are plain braces. Anything else in
/// braces that looks like a name is an error, so a typo is not run as written.
fn named_in(word: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let cs: Vec<char> = word.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        match cs[i] {
            '{' if cs.get(i + 1) == Some(&'{') => i += 2,
            '}' if cs.get(i + 1) == Some(&'}') => i += 2,
            '{' => {
                let end = cs[i..].iter().position(|c| *c == '}').map(|p| p + i);
                let name: String = end.map(|e| cs[i + 1..e].iter().collect()).unwrap_or_default();
                if end.is_none() || name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    return Err(format!("`{word}`: a `{{` starts a parameter, as in {{dir}}; write {{{{ for the brace itself"));
                }
                out.push(name);
                i = end.unwrap() + 1;
            }
            '}' => return Err(format!("`{word}`: a lone `}}`; write }}}} for the brace itself")),
            _ => i += 1,
        }
    }
    Ok(out)
}

/// A folder as a command's `cwd` names it: `~` and `~/…` are the home folder.
pub fn expand_home(d: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    if d == "~" { home } else if let Some(r) = d.strip_prefix("~/") { format!("{home}/{r}") } else { d.to_string() }
}

/// One word with the parameters' values put in. A word that did not start with `-` may not start
/// with one once filled: a value never becomes an option of the program.
pub fn fill_word(word: &str, values: &BTreeMap<String, String>) -> Result<String, String> {
    let mut out = String::new();
    let cs: Vec<char> = word.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        match cs[i] {
            '{' if cs.get(i + 1) == Some(&'{') => {
                out.push('{');
                i += 2;
            }
            '}' if cs.get(i + 1) == Some(&'}') => {
                out.push('}');
                i += 2;
            }
            '{' => {
                let end = cs[i..].iter().position(|c| *c == '}').map(|p| p + i).ok_or(format!("`{word}`: a `{{` is not closed"))?;
                let name: String = cs[i + 1..end].iter().collect();
                out.push_str(values.get(&name).ok_or(format!("no value for the parameter `{name}`"))?);
                i = end + 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    if out.starts_with('-') && !word.starts_with('-') {
        return Err(format!("`{word}` would start with `-` ({out:?}): a parameter's value may not become an option"));
    }
    Ok(out)
}

impl Command {
    /// The command with the parameters' values put in.
    pub fn filled(&self, values: &BTreeMap<String, String>) -> Result<Command, String> {
        Ok(Command {
            run: self.run.iter().map(|w| fill_word(w, values)).collect::<Result<_, _>>()?,
            read: self.read.clone(),
            cwd: self.cwd.as_ref().map(|d| fill_word(d, values)).transpose()?,
            or: self.or.clone(),
            stdin: self.stdin.clone(),
        })
    }

    /// Reads what the command printed.
    pub fn read_output(&self, bytes: &[u8]) -> Result<Value, String> {
        let text = String::from_utf8_lossy(bytes);
        let lines = || -> Vec<&str> {
            let t = text.strip_suffix('\n').unwrap_or(&text);
            if t.is_empty() { Vec::new() } else { t.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect() }
        };
        match &self.read {
            Read::Json => crate::json::parse(&text).map_err(|e| format!("`{}` did not print JSON: {} at {}:{}", show_command(&self.run), e.msg, e.line, e.col)),
            Read::Text => Ok(Value::s(text.strip_suffix('\n').unwrap_or(&text))),
            Read::Lines => Ok(Value::List(lines().into_iter().map(Value::s).collect())),
            Read::Diff => Ok(crate::diff::parse(&text)),
            Read::DiffStat => Ok(crate::diff::parse_stat(&text)),
            Read::Paths => Ok(nest_paths(&text)),
            // a relative path is the command's (its `cwd`, else where glisk runs)
            Read::Images => Ok(Value::List(
                lines()
                    .into_iter()
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| {
                        let p = std::path::Path::new(l);
                        let full = match &self.cwd {
                            Some(d) if p.is_relative() => std::path::Path::new(&crate::library::expand_home(d)).join(p),
                            _ => p.to_path_buf(),
                        };
                        let size = crate::imgsize::size_of(&full);
                        let name = p.file_name().map_or(l.to_string(), |n| n.to_string_lossy().into_owned());
                        Value::obj(vec![
                            ("path", Value::s(l)),
                            ("name", Value::s(&name)),
                            ("w", size.map_or(Value::Null, |s| Value::Num(s.0 as f64))),
                            ("h", size.map_or(Value::Null, |s| Value::Num(s.1 as f64))),
                        ])
                    })
                    .collect(),
            )),
            Read::Jsonl => Ok(Value::List(
                text.lines()
                    .enumerate()
                    .filter(|(_, l)| !l.trim().is_empty())
                    .map(|(i, l)| crate::json::parse(l).unwrap_or_else(|e| Value::obj(vec![("error", Value::s(e.msg)), ("line", Value::Num((i + 1) as f64))])))
                    .collect(),
            )),
            Read::Columns(cols) | Read::Records(cols) => {
                let mut rows = Vec::new();
                // records: each ends with a NUL; a newline at a record's start or end is git's
                let recs: Vec<&str> = if matches!(self.read, Read::Records(_)) {
                    text.split('\0').map(|r| r.trim_matches('\n')).filter(|r| !r.is_empty()).collect()
                } else {
                    lines()
                };
                for (n, line) in recs.into_iter().enumerate() {
                    let mut parts = line.splitn(cols.len(), '\t');
                    let mut rec = BTreeMap::new();
                    for (name, num) in cols {
                        let cell = parts.next().unwrap_or("");
                        let v = if *num {
                            Value::Num(cell.trim().parse().map_err(|_| format!("`{}` line {}: column `{name}` is not a number: {cell:?}", show_command(&self.run), n + 1))?)
                        } else {
                            Value::s(cell)
                        };
                        rec.insert(name.clone(), v);
                    }
                    rows.push(Value::Obj(rec.into()));
                }
                Ok(Value::List(rows))
            }
        }
    }
}

impl Package {
    pub fn from_value(v: &Value) -> Result<Package, String> {
        let Value::Obj(m) = v else { return Err("a package is a JSON object".into()) };
        let mut params = Vec::new();
        match m.get("params") {
            None => {}
            Some(Value::Obj(ps)) => {
                for (name, p) in ps {
                    if !action_name_ok(name) {
                        return Err(format!("parameter `{name}`: a name is lower case letters, digits and _"));
                    }
                    let (about, default) = match p {
                        Value::Str(s) => (s.clone(), None),
                        Value::Obj(o) => (
                            o.get("about").and_then(|a| a.str()).unwrap_or("").to_string(),
                            match o.get("default") {
                                None => None,
                                Some(Value::Str(d)) => Some(d.clone()),
                                Some(_) => return Err(format!("params.{name}.default is a text")),
                            },
                        ),
                        _ => return Err(format!("params.{name}: say what it is, as \"the repository folder\", or {{\"about\": \"...\", \"default\": \"...\"}}")),
                    };
                    if about.trim().is_empty() {
                        return Err(format!("params.{name}: say what it is (the one showing the widget reads it)"));
                    }
                    params.push(Param { name: name.clone(), about, default });
                }
            }
            Some(_) => return Err("`params` is an object: {\"dir\": \"the repository folder\"}".into()),
        }
        let source = match (m.get("host"), m.get("run")) {
            (Some(h), None) => {
                let h = h.str().ok_or("`host` is a name")?;
                if !HOSTS.contains(&h) {
                    return Err(format!("no host source `{h}`: there is {}", HOSTS.join(", ")));
                }
                Some(Source::Host(h.to_string()))
            }
            (None, Some(Value::Obj(named))) if !named.is_empty() && !named.contains_key("run") => {
                Some(Source::Named(named.iter().map(|(k, v)| Ok((k.clone(), command(v, &format!("run.{k}"))?))).collect::<Result<_, String>>()?))
            }
            (None, Some(r)) => Some(Source::Run(command(r, "run")?)),
            (Some(_), Some(_)) => return Err("a package has `host` or `run`, not both".into()),
            (None, None) => None,
        };
        let every = match m.get("every") {
            None => None,
            // down to a quarter second: a small file read often (a reply being typed); a fetch whose
            // output did not change is not bound again
            Some(Value::Num(n)) if *n >= 0.25 => Some(*n),
            Some(_) => return Err("`every` is a number of seconds, at least 0.25".into()),
        };
        if every.is_some() && !matches!(source, Some(Source::Run(_) | Source::Named(_))) {
            return Err("`every` goes with `run`".into());
        }
        let sooner = match m.get("sooner") {
            None => None,
            Some(Value::Obj(o)) => {
                let n = match o.get("every") {
                    Some(Value::Num(n)) if *n >= 0.25 => *n,
                    _ => return Err("`sooner.every` is a number of seconds, at least 0.25".into()),
                };
                let w = match o.get("while") {
                    Some(Value::Str(w)) if !w.is_empty() => w.clone(),
                    _ => return Err("`sooner.while` names a place in the data, as \"pr.running\"".into()),
                };
                if every.is_none() {
                    return Err("`sooner` goes with `every`".into());
                }
                Some((n, w))
            }
            Some(_) => return Err("`sooner` is {\"every\": seconds, \"while\": \"a place in the data\"}".into()),
        };
        let mut actions = Vec::new();
        match m.get("actions") {
            None => {}
            Some(Value::Obj(acts)) => {
                for (name, a) in acts {
                    if !action_name_ok(name) {
                        return Err(format!("action `{name}`: a name is lower case letters, digits and _"));
                    }
                    if name == "refresh" {
                        return Err("`refresh` is built in (it runs the source again) and is not declared".into());
                    }
                    if name == "browse" {
                        return Err("`browse` is built in (the host opens a web address in the person's browser) and is not declared".into());
                    }
                    let what = format!("actions.{name}");
                    let Value::Obj(am) = a else { return Err(format!("{what} is an object, as {{\"run\": [\"cmd\", \"arg\"]}}")) };
                    let flag = |k: &str| match am.get(k) {
                        None | Some(Value::Bool(false)) => Ok(false),
                        Some(Value::Bool(true)) => Ok(true),
                        Some(_) => Err(format!("{what}.{k} is true or false")),
                    };
                    let (data, answer, stdin) = (flag("data")?, flag("answer")?, flag("stdin")?);
                    let into = match am.get("into") {
                        None => None,
                        Some(Value::Str(s)) if !s.is_empty() => Some(s.clone()),
                        Some(_) => return Err(format!("{what}.into is the name of a part of the data, as \"diff\"")),
                    };
                    let steps = match (am.get("run"), am.get("steps")) {
                        (Some(_), Some(_)) => return Err(format!("{what} has `run` or `steps`, not both")),
                        (Some(_), None) => vec![command(a, &what)?],
                        (None, Some(Value::List(ss))) if !ss.is_empty() => ss.iter().enumerate().map(|(i, s)| command(s, &format!("{what}.steps[{i}]"))).collect::<Result<_, _>>()?,
                        (None, Some(_)) => return Err(format!("{what}.steps is a list of commands, run in order")),
                        (None, None) if answer => Vec::new(),
                        (None, None) => return Err(format!("{what}: a command is needed (`run`, or `steps`); only an answer may run nothing")),
                    };
                    if steps.iter().any(|c| c.or.is_some()) {
                        return Err(format!("{what}: `or` goes with the source's commands; an action's failure is reported"));
                    }
                    if steps.len() > 1 && am.keys().any(|k| matches!(k.as_str(), "read" | "columns" | "cwd" | "or")) {
                        return Err(format!("{what}: with `steps`, `read`, `columns` and `cwd` go in each step"));
                    }
                    if data && into.is_some() {
                        return Err(format!("{what}: `data` (all of the data) or `into` (one part), not both"));
                    }
                    if (data || into.is_some()) && steps.is_empty() {
                        return Err(format!("{what}: `data` and `into` read a command's output, and it runs none"));
                    }
                    if stdin && steps.is_empty() {
                        return Err(format!("{what}: `stdin` gives a value to a command, and it runs none"));
                    }
                    actions.push((name.clone(), Act { steps, data, into, answer, stdin }));
                }
            }
            Some(_) => return Err("`actions` is an object of named actions".into()),
        }
        if source.is_none() && actions.is_empty() {
            return Err("a package needs `host`, `run` or `actions`".into());
        }
        let p = Package { params, source, every, sooner, actions };
        // every {name} in a command is declared
        for (where_, c) in p.commands() {
            for w in c.run.iter().chain(c.cwd.iter()) {
                for n in named_in(w).map_err(|e| format!("{where_}: {e}"))? {
                    if !p.params.iter().any(|x| x.name == n) {
                        let have = if p.params.is_empty() { "it declares none (\"params\": {...})".to_string() } else { format!("it declares {}", p.params.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", ")) };
                        return Err(format!("{where_}: no parameter `{n}`: {have}"));
                    }
                }
            }
        }
        if let Some(Source::Named(n)) = &p.source {
            if let Some((k, _)) = n.iter().find(|(k, _)| p.params.iter().any(|x| &x.name == k)) {
                return Err(format!("run.{k}: a command and a parameter both give `{k}` to the data"));
            }
        }
        Ok(p)
    }

    /// Every command, with where it is: `run`, `run.log`, `actions.create.steps[1]`.
    pub fn commands(&self) -> Vec<(String, &Command)> {
        let mut out = Vec::new();
        match &self.source {
            Some(Source::Run(c)) => out.push(("run".to_string(), c)),
            Some(Source::Named(n)) => out.extend(n.iter().map(|(k, c)| (format!("run.{k}"), c))),
            _ => {}
        }
        for (name, a) in &self.actions {
            for (i, c) in a.steps.iter().enumerate() {
                out.push((if a.steps.len() == 1 { format!("actions.{name}") } else { format!("actions.{name}.steps[{i}]") }, c));
            }
        }
        out
    }

    /// The parameters' values: those given, else the defaults. Errors name what is missing or unknown.
    pub fn values(&self, given: &[(String, String)]) -> Result<BTreeMap<String, String>, String> {
        let mut out = BTreeMap::new();
        for (k, v) in given {
            if !self.params.iter().any(|p| &p.name == k) {
                let have = if self.params.is_empty() { "it takes none".to_string() } else { format!("it takes {}", self.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")) };
                return Err(format!("no parameter `{k}`: {have}"));
            }
            out.insert(k.clone(), v.clone());
        }
        for p in &self.params {
            if !out.contains_key(&p.name) {
                match &p.default {
                    Some(d) => {
                        out.insert(p.name.clone(), d.clone());
                    }
                    None => return Err(format!("the parameter `{}` is needed ({}): --param {}=...", p.name, p.about, p.name)),
                }
            }
        }
        Ok(out)
    }

    pub fn to_value(&self) -> Value {
        let mut pairs = Vec::new();
        if !self.params.is_empty() {
            let ps = self
                .params
                .iter()
                .map(|p| {
                    let v = match &p.default {
                        None => Value::s(&p.about),
                        Some(d) => Value::obj(vec![("about", Value::s(&p.about)), ("default", Value::s(d))]),
                    };
                    (p.name.clone(), v)
                })
                .collect();
            pairs.push(("params", Value::Obj(ps)));
        }
        match &self.source {
            Some(Source::Host(h)) => pairs.push(("host", Value::s(h))),
            Some(Source::Run(c)) => pairs.push(("run", command_value(c))),
            Some(Source::Named(n)) => pairs.push(("run", Value::Obj(n.iter().map(|(k, c)| (k.clone(), command_value(c))).collect()))),
            None => {}
        }
        if let Some(e) = self.every {
            pairs.push(("every", Value::Num(e)));
        }
        if let Some((n, w)) = &self.sooner {
            pairs.push(("sooner", Value::obj(vec![("every", Value::Num(*n)), ("while", Value::s(w))])));
        }
        if !self.actions.is_empty() {
            let acts = self
                .actions
                .iter()
                .map(|(n, a)| {
                    let mut m: BTreeMap<String, Value> = match a.steps.as_slice() {
                        [] => BTreeMap::new(),
                        [one] => match command_value(one) {
                            Value::Obj(o) => o.into_inner(),
                            words => [("run".to_string(), words)].into_iter().collect(),
                        },
                        many => [("steps".to_string(), Value::List(many.iter().map(command_value).collect()))].into_iter().collect(),
                    };
                    if a.data {
                        m.insert("data".into(), Value::Bool(true));
                    }
                    if let Some(i) = &a.into {
                        m.insert("into".into(), Value::s(i));
                    }
                    if a.answer {
                        m.insert("answer".into(), Value::Bool(true));
                    }
                    if a.stdin {
                        m.insert("stdin".into(), Value::Bool(true));
                    }
                    (n.clone(), Value::Obj(m.into()))
                })
                .collect();
            pairs.push(("actions", Value::Obj(acts)));
        }
        Value::obj(pairs)
    }

    pub fn action(&self, name: &str) -> Option<&Act> {
        self.actions.iter().find(|a| a.0 == name).map(|a| &a.1)
    }

    /// One line: `the host's agents`, `every 60 s: cat ~/x.json; actions: stop`.
    pub fn describe(&self) -> String {
        let shown = |c: &Command| {
            let mut s = show_command(&c.run);
            if let Some(d) = &c.cwd {
                s = format!("(in {d}) {s}");
            }
            if let Some(v) = &c.or {
                s = format!("{s} (or {} when it fails)", v.to_json());
            }
            match &c.read {
                Read::Json => s,
                Read::Text => format!("{s} (text)"),
                Read::Lines => format!("{s} (lines)"),
                Read::Diff => format!("{s} (a diff)"),
                Read::DiffStat => format!("{s} (a diff's files)"),
                Read::Jsonl => format!("{s} (JSON lines)"),
                Read::Paths => format!("{s} (paths)"),
                Read::Images => format!("{s} (images)"),
                Read::Columns(cols) | Read::Records(cols) => format!("{s} ({} {})", if matches!(c.read, Read::Records(_)) { "records" } else { "columns" }, cols.iter().map(|c| c.0.as_str()).collect::<Vec<_>>().join(", ")),
            }
        };
        let every = crate::json::fmt_num(self.every.unwrap_or(DEFAULT_EVERY));
        let mut out = match &self.source {
            Some(Source::Host(h)) => format!("the host's {h}"),
            Some(Source::Run(c)) => format!("every {every} s: {}", shown(c)),
            Some(Source::Named(n)) => format!("every {every} s: {}", n.iter().map(|(k, c)| format!("{k} = {}", shown(c))).collect::<Vec<_>>().join("; ")),
            None => "passed when shown".into(),
        };
        if !self.params.is_empty() {
            out = format!("params {}; {out}", self.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "));
        }
        if !self.actions.is_empty() {
            out.push_str(&format!(
                "; actions: {}",
                self.actions
                    .iter()
                    .map(|(n, a)| {
                        let what = if a.steps.is_empty() { "(records the answer)".to_string() } else { a.steps.iter().map(shown).collect::<Vec<_>>().join(", then ") };
                        let into = if a.data { " (prints the data)".to_string() } else { a.into.as_ref().map_or(String::new(), |i| format!(" (fills {i})")) };
                        format!("{n}{} = {what}{into}", if a.answer { " [answer]" } else { "" })
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        out
    }
}

/// A command as one line, quoted so [`split_command`] gives the same words back.
pub fn show_command(argv: &[String]) -> String {
    let special = |c: char| c.is_whitespace() || "'\"\\|&;<>()`$*?".contains(c);
    argv.iter().map(|w| if w.is_empty() || w.contains(special) { format!("'{}'", w.replace('\'', "'\\''")) } else { w.clone() }).collect::<Vec<_>>().join(" ")
}

/// Splits a command written as one line into its words, as a shell would quote them, but runs
/// nothing: no pipes, redirections, variables, globs or `;`. A word starting with `~/` is kept as
/// written; the one running it puts that machine's home folder there.
pub fn split_command(line: &str) -> Result<Vec<String>, String> {
    let no_shell = |what: &str| Err(format!("{what}: the command runs without a shell; give one program and its arguments (several commands: one --run each, as name=cmd)"));
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut started = false;
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            c if c.is_whitespace() => {
                if started {
                    words.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            '\'' => {
                started = true;
                loop {
                    match it.next() {
                        Some('\'') => break,
                        Some(c) => cur.push(c),
                        None => return Err("a `'` is not closed".into()),
                    }
                }
            }
            '"' => {
                started = true;
                loop {
                    match it.next() {
                        Some('"') => break,
                        Some('\\') => match it.next() {
                            Some(c) => cur.push(c),
                            None => return Err("a `\"` is not closed".into()),
                        },
                        Some('$') | Some('`') => return no_shell("`$` and `` ` `` inside \"…\" would need a shell (use '…' for them as plain text, ~/ for the home folder)"),
                        Some(c) => cur.push(c),
                        None => return Err("a `\"` is not closed".into()),
                    }
                }
            }
            '\\' => {
                started = true;
                match it.next() {
                    Some(c) => cur.push(c),
                    None => return Err("a `\\` ends the command".into()),
                }
            }
            '|' | '&' | ';' | '<' | '>' | '(' | ')' | '`' => return no_shell(&format!("`{c}` is a shell operator")),
            '$' => return no_shell("`$` would need a shell (use ~/ for the home folder)"),
            '*' | '?' => return no_shell(&format!("`{c}` is a pattern only a shell expands (quote it to mean the character)")),
            c => {
                started = true;
                cur.push(c);
            }
        }
    }
    if started {
        words.push(cur);
    }
    if words.is_empty() {
        return Err("the command is empty".into());
    }
    Ok(words)
}

// ---------------------------------------------------------------- plan and build
//
// A host runs a package's commands itself (on the machine of the widget's space), in two calls
// around the running: `plan` gives the commands with the parameters filled in, `build` turns what
// they printed into the data. The host never fills parameters or reads output itself.

/// What one command did: its exit code, what it printed, and its error output.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub code: i32,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

impl Output {
    pub fn from_value(v: &Value) -> Result<Output, String> {
        Ok(Output {
            code: v.get("code").and_then(|c| c.num()).ok_or("each output has `code` (the exit code)")? as i32,
            stdout: v.get("stdout").and_then(|s| s.str()).unwrap_or("").as_bytes().to_vec(),
            stderr: v.get("stderr").and_then(|s| s.str()).unwrap_or("").to_string(),
        })
    }
}

/// What an action's run gives.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// `data`: the widget's new data (parameters added).
    Data(Value),
    /// `into`: the new value of one part.
    Into(String, Value),
    /// Neither: what the last command printed, as text (the host runs the source again).
    Printed(String),
}

fn failed(c: &Command, o: &Output) -> String {
    let last = o.stderr.lines().rev().find(|l| !l.trim().is_empty()).map(str::trim).unwrap_or("no message");
    format!("`{}` failed (exit code {}): {last}", show_command(&c.run), o.code)
}

/// What a source command gives: its output read, or when it failed, its `or` value if it has one.
fn read_or(c: &Command, o: &Output) -> Result<Value, String> {
    match (&c.or, o.code) {
        (_, 0) => c.read_output(&o.stdout),
        (Some(v), _) => Ok(v.clone()),
        (None, _) => Err(failed(c, o)),
    }
}

impl Package {
    /// The source's commands, filled: one without a key, or one per key.
    pub fn plan_source(&self, values: &BTreeMap<String, String>) -> Result<Vec<(Option<String>, Command)>, String> {
        match &self.source {
            None => Err("it has no source: its data is passed when it is shown".into()),
            Some(Source::Host(h)) => Err(format!("it takes its data from the host ({h})")),
            Some(Source::Run(c)) => Ok(vec![(None, c.filled(values)?)]),
            Some(Source::Named(n)) => n.iter().map(|(k, c)| Ok((Some(k.clone()), c.filled(values)?))).collect(),
        }
    }

    /// An action's steps, filled, the button's values appended to the last.
    pub fn plan_action(&self, name: &str, args: &[String], values: &BTreeMap<String, String>) -> Result<Vec<Command>, String> {
        let act = self.action(name).ok_or_else(|| {
            let have: Vec<&str> = self.actions.iter().map(|a| a.0.as_str()).collect();
            format!("no action `{name}`{}", if have.is_empty() { String::new() } else { format!(": it has {}", have.join(", ")) })
        })?;
        let mut steps: Vec<Command> = act.steps.iter().map(|c| c.filled(values)).collect::<Result<_, _>>()?;
        // the first value is the standard input: any text, never a word of the command
        let args = if act.stdin {
            let Some((first, rest)) = args.split_first() else {
                return Err(format!("`{name}` reads its first value on its standard input: the button passes one, as `run {name} draft`"));
            };
            // a record or list goes in as one JSON line ending with a newline, so `tee -a
            // posts.jsonl` appends a line; a text goes in as it is
            let is_json = (first.starts_with('{') || first.starts_with('[')) && crate::json::parse(first).is_ok();
            if let Some(last) = steps.last_mut() {
                last.stdin = Some(if is_json && !first.ends_with('\n') { format!("{first}\n") } else { first.clone() });
            }
            rest
        } else {
            args
        };
        if let Some(bad) = args.iter().find(|a| a.starts_with('-')) {
            return Err(format!("the value {bad:?} starts with `-`: a value a button passes may not become an option"));
        }
        if let Some(last) = steps.last_mut() {
            last.run.extend(args.iter().cloned());
        } else if !args.is_empty() {
            return Err(format!("`{name}` runs nothing, so it takes no values"));
        }
        Ok(steps)
    }

    /// The data from the source's outputs (in plan order), with the parameters added. With the
    /// previous data, the parts an `into` action fills are kept as they were.
    /// Seconds until the source runs again, after it gave `data`: `sooner`'s while its place in
    /// the data is set, else `every`.
    pub fn next_every(&self, data: &Value) -> Option<f64> {
        let every = self.every?;
        let Some((n, path)) = &self.sooner else { return Some(every) };
        let mut v = Some(data);
        for part in path.split('.') {
            v = match v {
                Some(Value::Obj(m)) => m.get(part),
                _ => None,
            };
        }
        let set = match v {
            Some(Value::Num(x)) => *x != 0.0,
            Some(Value::Str(s)) => !s.is_empty(),
            Some(Value::List(l)) => !l.is_empty(),
            Some(Value::Bool(b)) => *b,
            Some(Value::Obj(o)) => !o.is_empty(),
            _ => false,
        };
        Some(if set { *n } else { every })
    }

    pub fn build_source(&self, values: &BTreeMap<String, String>, outputs: &[Output], previous: Option<&Value>) -> Result<Value, String> {
        let plan = self.plan_source(values)?;
        if outputs.len() != plan.len() {
            return Err(format!("{} outputs for {} commands", outputs.len(), plan.len()));
        }
        let mut data = match plan.len() {
            1 if plan[0].0.is_none() => read_or(&plan[0].1, &outputs[0])?,
            _ => {
                let mut m = BTreeMap::new();
                for ((k, c), o) in plan.iter().zip(outputs) {
                    m.insert(k.clone().unwrap_or_default(), read_or(c, o)?);
                }
                Value::Obj(m.into())
            }
        };
        self.add_params(&mut data, values)?;
        if let (Some(Value::Obj(prev)), Value::Obj(m)) = (previous, &mut data) {
            for (_, a) in &self.actions {
                if let Some(part) = &a.into {
                    if let Some(v) = prev.get(part) {
                        m.insert(part.clone(), v.clone());
                    }
                }
            }
        }
        Ok(data)
    }

    /// The parameters' values go into the data under their names.
    fn add_params(&self, data: &mut Value, values: &BTreeMap<String, String>) -> Result<(), String> {
        if values.is_empty() {
            return Ok(());
        }
        let Value::Obj(m) = data else { return Err("with parameters, the data must be a record ({...}): they are added to it".into()) };
        for (k, v) in values {
            if m.contains_key(k) {
                return Err(format!("the data already has `{k}`, which is also a parameter"));
            }
            m.insert(k.clone(), Value::s(v));
        }
        Ok(())
    }

    /// What an action's steps (outputs in order, up to the first that failed) give.
    pub fn build_action(&self, name: &str, args: &[String], values: &BTreeMap<String, String>, outputs: &[Output]) -> Result<Outcome, String> {
        let steps = self.plan_action(name, args, values)?;
        let act = self.action(name).unwrap();
        for (c, o) in steps.iter().zip(outputs) {
            if o.code != 0 {
                return Err(failed(c, o));
            }
        }
        if outputs.len() != steps.len() {
            return Err(format!("{} outputs for {} steps", outputs.len(), steps.len()));
        }
        let Some((last, out)) = steps.last().zip(outputs.last()) else { return Ok(Outcome::Printed(String::new())) };
        if act.data {
            let mut d = last.read_output(&out.stdout)?;
            self.add_params(&mut d, values)?;
            return Ok(Outcome::Data(d));
        }
        if let Some(part) = &act.into {
            return Ok(Outcome::Into(part.clone(), last.read_output(&out.stdout)?));
        }
        Ok(Outcome::Printed(String::from_utf8_lossy(&out.stdout).trim_end().to_string()))
    }
}

/// A filled command as the host runs it: `{"argv": [...], "cwd": "..."}` (plus `key` for a named
/// source command). `~` and a leading `~/` are the running machine's home folder.
pub fn planned_value(key: Option<&str>, c: &Command) -> Value {
    let mut p = Vec::new();
    if let Some(k) = key {
        p.push(("key", Value::s(k)));
    }
    // a standard input goes in through `sh`, as a parameter (never part of the script), so a
    // host that runs argv as it is feeds it without a pipe of its own
    match &c.stdin {
        Some(input) => {
            let mut argv = vec![Value::s("sh"), Value::s("-c"), Value::s("printf %s \"$0\" | \"$@\""), Value::s(input)];
            argv.extend(c.run.iter().map(Value::s));
            p.push(("argv", Value::List(argv)));
        }
        None => p.push(("argv", Value::List(c.run.iter().map(Value::s).collect()))),
    }
    if let Some(d) = &c.cwd {
        p.push(("cwd", Value::s(d)));
    }
    Value::obj(p)
}

/// Path lines nested into an object: `a/b/c` gives `{"a": {"b": {"c": true}}}`. A path that
/// another one goes on from, or that ends in `/`, is a folder (an object, maybe empty); any other
/// is a file (`true`). A leading `./` and empty parts are left out; blank lines are skipped.
pub fn nest_paths(text: &str) -> Value {
    fn put(node: &mut BTreeMap<String, Value>, parts: &[&str], folder: bool) {
        let Some((first, rest)) = parts.split_first() else { return };
        let last = rest.is_empty();
        let slot = node.entry(first.to_string()).or_insert_with(|| if last && !folder { Value::Bool(true) } else { Value::Obj(BTreeMap::new().into()) });
        if !last || folder {
            if !matches!(slot, Value::Obj(_)) {
                *slot = Value::Obj(BTreeMap::new().into());
            }
            if let Value::Obj(m) = slot {
                put(m, rest, folder);
            }
        }
    }
    let mut root = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let folder = line.ends_with('/');
        let line = line.strip_prefix("./").unwrap_or(line);
        let parts: Vec<&str> = line.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
        put(&mut root, &parts, folder);
    }
    Value::Obj(root.into())
}
