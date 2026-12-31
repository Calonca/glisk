//! The `glisk` command: the agent's tools around the core.

use glisk::json::{self, Value};
use glisk::library::{self, Command, Entry, Outcome, Output, Package, Source};
use glisk::{check, compile, layout, target};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
glisk: small UIs in a tiny language

  glisk check WIDGET [DATA] [--size WxH] [--zoom 1.5]   errors with line:col; with --size (the pane, less the host's 12 px padding), what
                                           overflows too (--zoom: at that text size, as Herdr's zoom)
  glisk shape WIDGET                      the data's form, and an example to fill in
  glisk text  WIDGET DATA [--width PX]    draw it as terminal text
  glisk tree  WIDGET DATA [--size WxH]    every element's box, then what overflows
  glisk herdr WIDGET DATA                 the shown tree as JSON, for Herdr's glisk mod
  glisk js WIDGET                         the widget as a JavaScript module: its own bind(data, states,
                                           env), importing ../rt.js (a host loads it from .compiled/)
  glisk ir WIDGET                         the checked widget as JSON, for a host's binder (rt.js):
                                           the host binds it with its data and state itself
  glisk html  WIDGET DATA                 a self-contained HTML fragment (style, markup, and
                                           for a widget with state, the script that binds it)

  glisk icon  WIDGET [DATA]               the icon of the widget's tab (its canvas on the `tab` layer) as
                                           JSON, `null` when it has none; -e 'DRAWING': shapes
                                           alone, or one or two letters or digits; one without
                                           `color` is drawn as the host's plain icons are

  glisk css                               the CSS properties an element takes as attributes
                                           (`padding=8`), with their values
  glisk icons [DIR]                       the icon names, or write them as SVG files into DIR
  glisk list                              the library: name, description, data's form
  glisk find WORDS...                     the matching widgets, best first, with descriptions
  glisk show NAME                         a library widget and its example data
  glisk add NAME WIDGET [DATA] [--size WxH] [--run [KEY=]'CMD ARGS'...] [--every S] [--host NAME]
                                           keep a widget: it must check, fit its example data,
                                           and start with comment lines saying what it shows
                                           and when to use it (they are what `find` searches);
                                           --run: commands (no shell) printing its data as JSON,
                                           run by the host every S seconds (default 60); several
                                           are named, and the data is {KEY: output}; without
                                           DATA they run once now for the example. --host NAME:
                                           data the host supplies (agents)
                                           --action NAME='CMD ARGS': what `button ... run NAME`
                                           runs (the button's values appended); --action-data:
                                           what it prints is the new data
  glisk source @NAME                      the widget's package JSON (exit 1: it has none)
  glisk data @NAME                        run its commands once here, check, print the data
  glisk act @NAME ACTION [VALUES...]      run one action once here (refresh: the source)
  glisk plan @NAME [ACTION [VALUES...]]   the commands a host runs for the source (or an
                                           action), parameters filled in, as JSON
  glisk build @NAME [ACTION [VALUES...]] --outputs JSON [--previous DATA]
                                           what those commands printed, made into the data
                                           (checked), or the failure, as JSON

  --param NAME=VALUE (--param-file NAME=PATH: the file's text) gives a package's parameter, for
  data, act, plan, build, text, tree, herdr and html. --full binds as shown full screen;
  --width W splits wrapped texts in lists' rows at a widget W px wide (each row gets its height).
  add --package FILE.json keeps a package as written (params, read modes, steps, answers).
  data --previous DATA keeps the parts `into` actions filled.
  data/act --out FILE: write the whole data to FILE instead of printing it (act: {\"ok\":true,
  \"wrote\":true}, or {\"ok\":true,\"printed\":...,\"refresh\":true} for an action that gives no
  data; an `into` action needs --previous DATA to fill into).

WIDGET is a .glisk file, `@NAME` from the library, or `-e 'TEXT'`. DATA is a .json file,
or JSON itself (starting with `{`). --state JSON sets the widget's states ({\"shown\": 1}).
--color adds ANSI emphasis to text. html: --images inline puts pictures in as data: URIs
(else their paths as given); --page makes a whole page. A page with state binds again by itself (the
Herdr mod's rt.js is put in it). The library is --library DIR, else $GLISK_LIBRARY,
else ~/.local/share/glisk/library. text/tree/herdr/html with @NAME and no DATA use its source.
`when(t)` says a unix time from this computer's clock (\"in 2 h 5 min\").

Functions (pure; a list function's later arguments are worked out per item, as `it`):
  lists    filter($jobs, it.state == \"running\")   sort($jobs, it.cpu, desc)   group($files, it.dir)
           (records {key, items, count})   count(list[, cond])   index(list, cond) (-1: none)
           unique(list[, it.key])   take/skip(list, n)   slice(list, from, to)   reverse(list)
           has(list, value)   sum/max/min(list[, it.size])   len(list or text)   join(list, sep)
           flatten(lists) (one list)   flatten($tree, it.children[, open[it.id]]) (rows with depth, kids, open: one list
           draws a tree)   walk(value[, open[it.path][, match]]) (any JSON as rows {key, path,
           dotted, parent, depth, kind, value, preview, kids, open}; match: those rows and their ancestors;
           `true` no search; a fourth: each level's order, [it.kind != \"object\", lower(it.key)])
           keys(record)   entries(record) (records {key, value})   by(list, it.key) (a lookup:
           by($sizes, it.path)[r.path])   get(value, r.path) (a value by its walk path)
  text     split(text, sep)   contains/starts/ends(text, part)   lower/upper/trim(text)
           replace(text, old, new)   substring(text, from[, to])   pad(value, width[, \"0\"])
           string(value)   number(text)   round(n[, digits])   floor/ceil/abs/sqrt(n)   a % b   random(x) (0 to 1, by x)
           measure(text[, \"small\"]) (its width in pixels)   fit(widths, room[, gap]) (how many fit)
  time     date(\"2026-11-28T10:30\") (unix seconds; UTC without a zone)   day(t) \"2026-11-28\"
           clock(t) \"10:30\"   weekday(t) 1 (Monday) to 7   days(n) (n days in seconds)
           when(t)   past(t)   now   local(t) (the host's clock)
  size     width, height: the widget's size in pixels (`if width < 320`); bound again on resize
A map state: `state open = {}`, set one key with `on open[r.id] = not open[r.id]`, read
`open[r.id]` (a missing key: nothing, false), empty it with `on open = {}`.
";

struct Args {
    cmd: String,
    rest: Vec<String>,
    state: Value,
    width: f64,
    height: f64,
    size_given: bool,
    color: bool,
    library: PathBuf,
    replace: bool,
    inline_images: bool,
    wasm_url: Option<String>,
    page: bool,
    runs: Vec<String>,
    host: Option<String>,
    every: Option<f64>,
    /// --action NAME='cmd' (false) and --action-data NAME='cmd' (true), in order.
    actions: Vec<(String, bool)>,
    params: Vec<(String, String)>,
    full: bool,
    /// --width W: the widget's width in pixels, to split wrapped texts in lists' rows.
    wrap_width: Option<f64>,
    outputs: Option<Value>,
    previous: Option<Value>,
    package_file: Option<String>,
    out: Option<String>,
}

fn library_dir(given: Option<String>) -> PathBuf {
    if let Some(d) = given.or_else(|| std::env::var("GLISK_LIBRARY").ok()).filter(|d| !d.is_empty()) {
        return PathBuf::from(d);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".local/share/glisk/library")
}

fn read_json(arg: &str, what: &str) -> Result<Value, String> {
    let (name, text) = if arg.trim_start().starts_with('{') || arg.trim_start().starts_with('[') {
        (what.to_string(), arg.to_string())
    } else {
        (arg.to_string(), std::fs::read_to_string(arg).map_err(|e| format!("cannot read {arg}: {e}"))?)
    };
    json::parse(&text).map_err(|e| format!("{name}:{}:{}: {}", e.line, e.col, e.msg))
}

/// The padding the host draws a widget inside, each side (mods/glisk/main.js `p(12)`).
const HOST_PAD: f64 = 12.0;

fn parse_args() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let cmd = it.next().ok_or_else(|| USAGE.to_string())?;
    if cmd == "-h" || cmd == "--help" || cmd == "help" {
        return Err(USAGE.to_string());
    }
    let mut a = Args { cmd, rest: Vec::new(), state: Value::Obj(Default::default()), width: 460.0, height: 300.0, size_given: false, color: false, library: PathBuf::new(), replace: false, inline_images: false, wasm_url: None, page: false, runs: Vec::new(), host: None, every: None, actions: Vec::new(), params: Vec::new(), full: false, wrap_width: None, outputs: None, previous: None, package_file: None, out: None };
    let mut lib = None;
    let mut zoom = 1.0;
    while let Some(x) = it.next() {
        let mut val = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match x.as_str() {
            "-e" => {
                let v = val("-e")?;
                a.rest.push(format!("\0{v}"));
            }
            "--state" => a.state = read_json(&val("--state")?, "state")?,
            "--width" => {
                a.width = val("--width")?.parse().map_err(|_| "--width wants pixels")?;
                a.wrap_width = Some(a.width);
            }
            "--size" => {
                let v = val("--size")?;
                let (w, h) = v.split_once('x').ok_or("--size wants WxH, as in 460x300")?;
                a.width = w.parse().map_err(|_| "--size wants WxH")?;
                a.height = h.parse().map_err(|_| "--size wants WxH")?;
                a.size_given = true;
                a.wrap_width = Some(a.width);
            }
            // the host's text size (Herdr's zoom): everything is that much bigger, so the widget
            // has the size divided by it
            "--zoom" => {
                let v = val("--zoom")?;
                let z: f64 = v.trim_end_matches('%').parse().map_err(|_| "--zoom wants a factor (1.5) or a percentage (150%)")?;
                zoom = if v.ends_with('%') { z / 100.0 } else { z };
                if !(0.5..=4.0).contains(&zoom) {
                    return Err("--zoom is from 0.5 to 4 (or 50% to 400%)".into());
                }
            }
            "--library" => lib = Some(val("--library")?),
            "--color" => a.color = true,
            "--replace" => a.replace = true,
            "--page" => a.page = true,
            // the page binds with the compiled widget now: --wasm is accepted and not needed
            "--wasm" => a.wasm_url = Some(val("--wasm")?),
            "--run" => a.runs.push(val("--run")?),
            "--host" => a.host = Some(val("--host")?),
            "--action" => a.actions.push((val("--action")?, false)),
            "--action-data" => a.actions.push((val("--action-data")?, true)),
            "--param" | "--param-file" => {
                let v = val(&x)?;
                let (k, rest) = v.split_once('=').ok_or(format!("{x} wants NAME=VALUE"))?;
                let value = if x == "--param-file" { std::fs::read_to_string(rest).map_err(|e| format!("cannot read {rest}: {e}"))? } else { rest.to_string() };
                if a.params.iter().any(|p| p.0 == k) {
                    return Err(format!("the parameter {k} is given twice"));
                }
                a.params.push((k.to_string(), value));
            }
            "--full" => a.full = true,
            "--outputs" => a.outputs = Some(read_json(&val("--outputs")?, "outputs")?),
            "--previous" => a.previous = Some(read_json(&val("--previous")?, "previous")?),
            "--package" => a.package_file = Some(val("--package")?),
            "--out" => a.out = Some(val("--out")?),
            "--every" => a.every = Some(val("--every")?.parse().ok().filter(|n: &f64| *n >= 1.0).ok_or("--every wants seconds, at least 1")?),
            "--images" => {
                let v = val("--images")?;
                a.inline_images = match v.as_str() {
                    "inline" => true,
                    "paths" => false,
                    _ => return Err("--images is inline or paths".into()),
                };
            }
            s if s.starts_with("--") => return Err(format!("unknown option {s}\n\n{USAGE}")),
            s => a.rest.push(s.to_string()),
        }
    }
    if zoom != 1.0 {
        a.width = (a.width / zoom).floor();
        a.height = (a.height / zoom).floor();
        a.wrap_width = a.wrap_width.map(|w| (w / zoom).floor());
    }
    // `--size` is the pane: the host draws the widget inside its 12 px padding (Herdr's glisk
    // host), so the widget has 24 px less each way (a calendar checked at the pane's size fit,
    // and its last week went past the bottom in the picture)
    if a.size_given {
        a.width = (a.width - 2.0 * HOST_PAD).max(1.0);
        a.height = (a.height - 2.0 * HOST_PAD).max(1.0);
        a.wrap_width = a.wrap_width.map(|w| (w - 2.0 * HOST_PAD).max(1.0));
    }
    a.library = library_dir(lib);
    Ok(a)
}

/// A widget argument: `-e` text (marked with a leading NUL), `@name`, or a file.
/// The widgets it `use`s are appended from the library, each behind `== part "NAME"`.
fn widget(arg: &str, lib: &std::path::Path) -> Result<(String, String), String> {
    let (name, text) = if let Some(text) = arg.strip_prefix('\0') {
        ("widget".to_string(), text.to_string())
    } else {
        let path = match arg.strip_prefix('@') {
            Some(name) => lib.join(format!("{name}.glisk")),
            None => PathBuf::from(arg),
        };
        (arg.to_string(), std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?)
    };
    let mut text = glisk::syntax::own_source(&text).to_string();
    for part in glisk::syntax::uses(&text) {
        let path = lib.join(format!("{part}.glisk"));
        // a missing part is reported by the parser, at the `use` line
        if let Ok(p) = std::fs::read_to_string(&path) {
            text.push_str(&format!("\n{}\"{part}\"\n{}", glisk::syntax::PART_MARK, glisk::syntax::own_source(&p)));
        }
    }
    Ok((name, text))
}

fn entries(lib: &std::path::Path) -> Result<Vec<Entry>, String> {
    let dir = std::fs::read_dir(lib).map_err(|e| format!("cannot read the library {}: {e}", lib.display()))?;
    let mut out = Vec::new();
    for f in dir.flatten() {
        let p = f.path();
        if p.extension().is_some_and(|e| e == "glisk") {
            if let (Some(name), Ok(source)) = (p.file_stem().and_then(|s| s.to_str()), std::fs::read_to_string(&p)) {
                let feed = match package(lib, name) {
                    Ok(Some(p)) => Some(p.describe()),
                    Ok(None) => None,
                    Err(e) => Some(format!("(a broken package: {e})")),
                };
                out.push(Entry { name: name.to_string(), source, feed });
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// The package beside a library widget, if it has one.
fn package(lib: &std::path::Path, name: &str) -> Result<Option<Package>, String> {
    let path = lib.join(format!("{name}.package.json"));
    let Ok(text) = std::fs::read_to_string(&path) else { return Ok(None) };
    let v = json::parse(&text).map_err(|e| format!("{}:{}:{}: {}", path.display(), e.line, e.col, e.msg))?;
    Package::from_value(&v).map(Some).map_err(|e| format!("{}: {e}", path.display()))
}

/// The package `add` was asked for: --host NAME, or --run [KEY=]'cmd args' (one or more) with
/// --every; and --action / --action-data NAME='cmd args'. None when none of them is given.
fn new_package(a: &Args) -> Result<Option<Package>, String> {
    if let Some(f) = &a.package_file {
        if a.host.is_some() || !a.runs.is_empty() || !a.actions.is_empty() || a.every.is_some() {
            return Err("--package or --run/--host/--action/--every, not both".into());
        }
        let v = read_json(f, "package")?;
        return Package::from_value(&v).map(Some).map_err(|e| format!("{f}: {e}"));
    }
    let source = match (&a.host, a.runs.as_slice()) {
        (None, []) => {
            if a.every.is_some() {
                return Err("--every goes with --run".into());
            }
            None
        }
        (Some(_), [_, ..]) => return Err("--host or --run, not both".into()),
        (Some(h), []) => {
            if a.every.is_some() {
                return Err("a host keeps its own source current: --every goes with --run".into());
            }
            Some(Source::Host(h.clone()))
        }
        (None, runs) => {
            let mut named = Vec::new();
            let mut plain = Vec::new();
            for r in runs {
                match keyed(r) {
                    Some((k, cmd)) => named.push((k.to_string(), Command::json(library::split_command(cmd).map_err(|e| format!("--run {r}: {e}"))?))),
                    None => plain.push(Command::json(library::split_command(r).map_err(|e| format!("--run {r}: {e}"))?)),
                }
            }
            Some(match (plain.len(), named.len()) {
                (1, 0) => Source::Run(plain.pop().unwrap()),
                (0, _) => {
                    let mut seen = std::collections::BTreeSet::new();
                    if let Some((k, _)) = named.iter().find(|(k, _)| !seen.insert(k.clone())) {
                        return Err(format!("--run {k}= is given twice"));
                    }
                    Source::Named(named)
                }
                _ => return Err("several commands each need a name: --run name='cmd args', and the data is {\"name\": what it prints}".into()),
            })
        }
    };
    let mut actions: Vec<(String, library::Act)> = Vec::new();
    for (spec, data) in &a.actions {
        let flag = if *data { "--action-data" } else { "--action" };
        let (k, cmd) = keyed(spec).ok_or(format!("{flag} {spec}: give it a name, as {flag} stop='queue cancel'"))?;
        if actions.iter().any(|x| x.0 == k) {
            return Err(format!("{flag} {k}= is given twice"));
        }
        let mut act = library::Act::plain(library::split_command(cmd).map_err(|e| format!("{flag} {spec}: {e}"))?);
        act.data = *data;
        actions.push((k.to_string(), act));
    }
    if source.is_none() && actions.is_empty() {
        return Ok(None);
    }
    let every = if matches!(source, Some(Source::Run(_) | Source::Named(_))) { Some(a.every.unwrap_or(library::DEFAULT_EVERY)) } else { None };
    let p = Package { params: Vec::new(), source, every, sooner: None, actions };
    // the same rules a stored package is read with
    Package::from_value(&p.to_value())?;
    Ok(Some(p))
}

/// `name=rest` when it starts with an action or command name and `=`.
fn keyed(s: &str) -> Option<(&str, &str)> {
    s.split_once('=').filter(|(k, _)| library::action_name_ok(k))
}

/// The first button whose action the package does not have: `refresh` needs a source, any other
/// name a declaration.
fn action_problem(wname: &str, c: &glisk::check::Checked, p: Option<&Package>) -> Option<String> {
    let mut used = Vec::new();
    glisk::syntax::actions(&c.widget.root, &mut used);
    for (action, at, _) in used {
        let ok = match (action.as_str(), p) {
            ("refresh", Some(p)) => p.source.is_some(),
            ("refresh", None) => false,
            // (the host's: a web address opened in the person's browser)
            ("browse", _) => true,
            (n, p) => p.is_some_and(|p| p.action(n).is_some()),
        };
        if !ok {
            let have: Vec<&str> = p.map(|p| p.actions.iter().map(|a| a.0.as_str()).collect()).unwrap_or_default();
            let why = if action == "refresh" {
                "`refresh` runs the widget's source again, and it has none (give it --run or --host)".to_string()
            } else {
                format!(
                    "no action `{action}`: {} (declare it with --action {action}='cmd args')",
                    if have.is_empty() { "the package declares none".to_string() } else { format!("the package declares {}", have.join(", ")) }
                )
            };
            return Some(format!("{wname}:{}:{}: {why}", at.line, at.col));
        }
    }
    None
}

/// The library name in a widget argument (`@name`), if it is one.
fn lib_name(arg: &str) -> Option<&str> {
    arg.strip_prefix('@')
}

/// The narrowest a library widget is commonly shown (pinned at a side: 240–380 px).
const NARROW: f64 = 300.0;

const RUN_LIMIT: std::time::Duration = std::time::Duration::from_secs(20);

/// Runs one filled command here (no shell). `~` and a leading `~/` (also in the folder) are this
/// machine's home. Killed with everything it started after RUN_LIMIT. A failing exit is an Output,
/// not an error: `build` says what it means.
fn run_one(c: &Command) -> Result<Output, String> {
    use std::io::Read;
    use std::os::unix::process::CommandExt;
    let home = std::env::var("HOME").unwrap_or_default();
    let tilde = |w: &str| if w == "~" { home.clone() } else if let Some(r) = w.strip_prefix("~/") { format!("{home}/{r}") } else { w.to_string() };
    let words: Vec<String> = c.run.iter().map(|w| tilde(w)).collect();
    let shown = library::show_command(&c.run);
    let mut cmd = std::process::Command::new(&words[0]);
    cmd.args(&words[1..]).stdin(if c.stdin.is_some() { std::process::Stdio::piped() } else { std::process::Stdio::null() }).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).process_group(0);
    if let Some(d) = &c.cwd {
        cmd.current_dir(tilde(d));
    }
    let mut child = cmd.spawn().map_err(|e| format!("cannot run `{shown}`{}: {e}", c.cwd.as_ref().map_or(String::new(), |d| format!(" in {d}"))))?;
    // the standard input, written from its own thread so a command that prints while it reads
    // does not stall
    if let (Some(input), Some(mut pipe)) = (c.stdin.clone(), child.stdin.take()) {
        std::thread::spawn(move || {
            use std::io::Write;
            let _ = pipe.write_all(input.as_bytes());
        });
    }
    let mut out = child.stdout.take().unwrap();
    let mut err = child.stderr.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = out.read_to_end(&mut b);
        b
    });
    let err_reader = std::thread::spawn(move || {
        let mut b = String::new();
        let _ = err.read_to_string(&mut b);
        b
    });
    let start = std::time::Instant::now();
    let status = loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            break st;
        }
        if start.elapsed() > RUN_LIMIT {
            // the whole group: what it started goes too
            let _ = std::process::Command::new("kill").args(["-KILL", "--", &format!("-{}", child.id())]).status();
            let _ = child.kill();
            return Err(format!("`{shown}` did not finish within {} s", RUN_LIMIT.as_secs()));
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    Ok(Output { code: status.code().unwrap_or(-1), stdout: reader.join().unwrap_or_default(), stderr: err_reader.join().unwrap_or_default() })
}

/// The parameters' values for a library widget (none without a package).
fn values(a: &Args, p: Option<&Package>) -> Result<BTreeMap<String, String>, String> {
    match p {
        Some(p) => p.values(&a.params),
        None if a.params.is_empty() => Ok(BTreeMap::new()),
        None => Err("--param: this widget has no package, so it takes no parameters".into()),
    }
}

/// The data a package's commands give now, on this machine.
fn fetch(name: &str, p: &Package, a: &Args) -> Result<Value, String> {
    let vals = values(a, Some(p))?;
    let plan = p.plan_source(&vals).map_err(|e| format!("{name}: {e}"))?;
    let outputs = plan.iter().map(|(_, c)| run_one(c)).collect::<Result<Vec<_>, _>>()?;
    // with --previous, the parts an action filled stay as they were
    p.build_source(&vals, &outputs, a.previous.as_ref())
}

/// Runs an action's steps here, stopping at the first that fails.
fn run_steps(steps: &[Command]) -> Result<Vec<Output>, String> {
    let mut outs = Vec::new();
    for c in steps {
        let o = run_one(c)?;
        let bad = o.code != 0;
        outs.push(o);
        if bad {
            break;
        }
    }
    Ok(outs)
}

/// The widget's own problems with this data, one per line (`check WIDGET DATA`).
fn fit_problems(name: &str, src: &str, data: &Value, a: &Args) -> Result<Vec<String>, String> {
    let c = compile(src).map_err(|ds| ds.iter().map(|d| format!("{name}:{}:{}: {}\n", d.at.line, d.at.col, d.msg)).collect::<String>())?;
    let problems = check::validate(&c.shape, data);
    if !problems.is_empty() {
        return Ok(problems);
    }
    shown_problems(name, src, data, a)
}

/// One part of the data checked against the widget: the shape restricted to that part.
fn part_problems(src: &str, part: &str, v: &Value) -> Result<Vec<String>, String> {
    let c = compile(src).map_err(|_| "the widget does not check".to_string())?;
    let Some(s) = c.shape.fields.get(part) else { return Err(format!("the widget does not use `${part}`, which the action fills")) };
    let mut only = c.shape.clone();
    only.fields = [(part.to_string(), s.clone())].into_iter().collect();
    Ok(check::validate(&only, &Value::Obj([(part.to_string(), v.clone())].into_iter().collect())))
}

/// DATA when given; else for a library widget its source (or, from a host, its example); else {}.
fn data_arg(a: &Args, lib: &std::path::Path) -> Result<Value, String> {
    if let Some(d) = a.rest.get(1) {
        let mut data = read_json(d, "data")?;
        // given data with parameters: they are added to it, as a host's build does
        if !a.params.is_empty() {
            let p = a.rest.first().and_then(|w| lib_name(w)).map(|n| package(lib, n)).transpose()?.flatten();
            let vals = values(a, p.as_ref())?;
            let Value::Obj(m) = &mut data else { return Err("with parameters, the data must be a record".into()) };
            for (k, v) in vals {
                match m.get(&k) {
                    Some(Value::Str(have)) if *have == v => {}
                    Some(_) => return Err(format!("the data already has `{k}`, which is also a parameter")),
                    None => {
                        m.insert(k, Value::s(v));
                    }
                }
            }
        }
        return Ok(data);
    }
    let Some(name) = a.rest.first().and_then(|w| lib_name(w)) else { return Ok(Value::Obj(Default::default())) };
    match package(lib, name)? {
        Some(Package { source: Some(Source::Host(_)), .. }) => read_json(&lib.join(format!("{name}.json")).to_string_lossy(), "data"),
        Some(p @ Package { source: Some(_), .. }) => fetch(name, &p, a),
        _ => Ok(Value::Obj(Default::default())),
    }
}

/// This computer's clock, for `when`.
fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    let m = msg.to_string();
    eprint!("{m}");
    if !m.ends_with('\n') {
        eprintln!();
    }
    ExitCode::from(1)
}

fn main() -> ExitCode {
    let a = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            let _ = fail(e);
            return ExitCode::from(2);
        }
    };
    match run(&a) {
        Ok(code) => code,
        Err(e) => fail(e),
    }
}

fn run(a: &Args) -> Result<ExitCode, String> {
    let lib = a.library.as_path();
    let need = |i: usize, what: &str| a.rest.get(i).cloned().ok_or_else(|| format!("{what} is needed\n\n{USAGE}"));
    match a.cmd.as_str() {
        "css" => {
            print!("{}", glisk::css::reference());
            Ok(ExitCode::SUCCESS)
        }
        "icons" => {
            let Some(dir) = a.rest.first() else {
                println!("{}", glisk::icons::names());
                return Ok(ExitCode::SUCCESS);
            };
            std::fs::create_dir_all(dir).map_err(|e| format!("cannot make {dir}: {e}"))?;
            for (name, _, _) in glisk::icons::ICONS {
                let svg = glisk::icons::svg(name, None, "black").unwrap();
                std::fs::write(format!("{dir}/{name}.svg"), svg + "\n").map_err(|e| e.to_string())?;
            }
            println!("{} icons in {dir}", glisk::icons::ICONS.len());
            Ok(ExitCode::SUCCESS)
        }
        "list" => {
            let mut out = std::io::stdout().lock();
            for e in entries(lib)? {
                // a closed pipe (`| head`) just ends the listing
                if writeln!(out, "{}", library::summarize(&e).line()).is_err() {
                    break;
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "find" => {
            if a.rest.is_empty() {
                return Err(format!("words to look for are needed\n\n{USAGE}"));
            }
            let all: Vec<_> = entries(lib)?.iter().map(library::summarize).collect();
            let hits = library::find(&all, &a.rest.join(" "));
            if hits.is_empty() {
                println!("nothing matches; `glisk list` shows every widget");
            }
            let mut out = std::io::stdout().lock();
            for (_, s) in hits.iter().take(8) {
                if write!(out, "{}", s.card()).is_err() {
                    break;
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "show" => {
            let name = need(0, "a widget's name")?;
            let (_, src) = widget(&format!("@{name}"), lib)?;
            print!("{src}");
            if let Ok(d) = std::fs::read_to_string(lib.join(format!("{name}.json"))) {
                println!("-- example data ({name}.json):\n{}", d.trim_end());
            }
            if let Some(p) = package(lib, &name)? {
                println!("-- data from: {} ({name}.package.json: {})", p.describe(), p.to_value().to_json());
            }
            Ok(ExitCode::SUCCESS)
        }
        "source" => {
            let arg = need(0, "a widget, as @name")?;
            let name = lib_name(&arg).unwrap_or(&arg);
            widget(&format!("@{name}"), lib)?;
            match package(lib, name)? {
                Some(p) => {
                    println!("{}", p.to_value().to_json());
                    Ok(ExitCode::SUCCESS)
                }
                None => Err(format!("{name} has no source: its data is passed when it is shown")),
            }
        }
        "data" => {
            let arg = need(0, "a widget, as @name")?;
            let name = lib_name(&arg).unwrap_or(&arg).to_string();
            let (_, src) = widget(&format!("@{name}"), lib)?;
            let p = package(lib, &name)?.ok_or(format!("{name} has no source: its data is passed when it is shown"))?;
            let data = match &p.source {
                Some(Source::Host(h)) => {
                    eprintln!("{name} takes its data from the host ({h}): only a host such as facts can supply it; this is its example");
                    read_json(&lib.join(format!("{name}.json")).to_string_lossy(), "data")?
                }
                _ => fetch(&name, &p, a)?,
            };
            let problems = fit_problems(&format!("@{name}"), &src, &data, a)?;
            if !problems.is_empty() {
                return Err(format!("the data from {} does not fit {name}: {}", p.describe(), problems.join("; ")));
            }
            match &a.out {
                Some(f) => write_data(f, &data)?,
                None => println!("{}", data.to_json()),
            }
            Ok(ExitCode::SUCCESS)
        }
        "act" => {
            let arg = need(0, "a widget, as @name")?;
            let name = lib_name(&arg).unwrap_or(&arg).to_string();
            let action = need(1, "an action's name")?;
            let args = &a.rest[2..];
            let (_, src) = widget(&format!("@{name}"), lib)?;
            let p = package(lib, &name)?.ok_or(format!("{name} has no package, so no actions"))?;
            let fits = |data: &Value, from: &str| -> Result<(), String> {
                let problems = fit_problems(&format!("@{name}"), &src, data, a)?;
                if problems.is_empty() { Ok(()) } else { Err(format!("the data from {from} does not fit {name}: {}", problems.join("; "))) }
            };
            // a web address opened in the browser here (a host opens it in the person's own)
            if action == "browse" {
                let url = match args {
                    [u] if u.starts_with("https://") || u.starts_with("http://") => u,
                    _ => return Err("`browse` takes one web address (http:// or https://)".into()),
                };
                let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
                let ok = std::process::Command::new(opener).arg(url).status().map_err(|e| format!("{opener}: {e}"))?.success();
                if !ok {
                    return Err(format!("{opener} could not open {url}"));
                }
                println!("{}", Value::obj(vec![("ok", Value::Bool(true)), ("printed", Value::s(String::new())), ("refresh", Value::Bool(false))]).to_json());
                return Ok(ExitCode::SUCCESS);
            }
            if action == "refresh" {
                if !args.is_empty() {
                    return Err("`refresh` takes no values".into());
                }
                let data = fetch(&name, &p, a)?;
                fits(&data, &p.describe())?;
                match &a.out {
                    Some(f) => {
                        write_data(f, &data)?;
                        println!(r#"{{"ok":true,"wrote":true}}"#);
                    }
                    None => println!("{}", data.to_json()),
                }
                return Ok(ExitCode::SUCCESS);
            }
            let vals = values(a, Some(&p))?;
            let steps = p.plan_action(&action, args, &vals).map_err(|e| format!("{name}: {e}"))?;
            let outs = run_steps(&steps)?;
            match p.build_action(&action, args, &vals, &outs)? {
                Outcome::Data(d) => {
                    fits(&d, &format!("action {action}"))?;
                    match &a.out {
                        Some(f) => {
                            write_data(f, &d)?;
                            println!(r#"{{"ok":true,"wrote":true}}"#);
                        }
                        None => println!("{}", d.to_json()),
                    }
                }
                Outcome::Into(part, v) => {
                    let problems = part_problems(&src, &part, &v)?;
                    if !problems.is_empty() {
                        return Err(format!("what action {action} prints does not fit `{part}` of {name}: {}", problems.join("; ")));
                    }
                    match (&a.out, &a.previous) {
                        (Some(f), Some(Value::Obj(prev))) => {
                            let mut d = prev.clone();
                            d.insert(part, v);
                            write_data(f, &Value::Obj(d))?;
                            println!(r#"{{"ok":true,"wrote":true}}"#);
                        }
                        (Some(_), _) => return Err(format!("`{action}` fills `{part}`: --out needs the data shown now as --previous")),
                        (None, _) => println!("{}", Value::Obj([(part, v)].into_iter().collect()).to_json()),
                    }
                }
                Outcome::Printed(t) => match &a.out {
                    Some(_) => println!("{}", Value::obj(vec![("ok", Value::Bool(true)), ("printed", Value::s(t)), ("refresh", Value::Bool(p.source.is_some()))]).to_json()),
                    None if !t.is_empty() => println!("{t}"),
                    None => {}
                },
            }
            Ok(ExitCode::SUCCESS)
        }
        "plan" => {
            let arg = need(0, "a widget, as @name")?;
            let name = lib_name(&arg).unwrap_or(&arg).to_string();
            widget(&format!("@{name}"), lib)?;
            let p = package(lib, &name)?.ok_or(format!("{name} has no package: its data is passed when it is shown"))?;
            let vals = values(a, Some(&p))?;
            let out = match a.rest.get(1).map(String::as_str) {
                None | Some("refresh") => {
                    let plan = p.plan_source(&vals).map_err(|e| format!("{name}: {e}"))?;
                    Value::obj(vec![("commands", Value::List(plan.iter().map(|(k, c)| library::planned_value(k.as_deref(), c)).collect()))])
                }
                Some(action) => {
                    let steps = p.plan_action(action, &a.rest[2..], &vals).map_err(|e| format!("{name}: {e}"))?;
                    let act = p.action(action).unwrap();
                    let mut pairs = vec![("steps", Value::List(steps.iter().map(|c| library::planned_value(None, c)).collect()))];
                    if act.answer {
                        pairs.push(("answer", Value::Bool(true)));
                    }
                    Value::obj(pairs)
                }
            };
            println!("{}", out.to_json());
            Ok(ExitCode::SUCCESS)
        }
        "build" => {
            let arg = need(0, "a widget, as @name")?;
            let name = lib_name(&arg).unwrap_or(&arg).to_string();
            let (_, src) = widget(&format!("@{name}"), lib)?;
            let answer = |r: Result<Vec<(&str, Value)>, String>| -> ExitCode {
                match r {
                    Ok(mut pairs) => {
                        pairs.insert(0, ("ok", Value::Bool(true)));
                        println!("{}", Value::obj(pairs).to_json());
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        println!("{}", Value::obj(vec![("ok", Value::Bool(false)), ("error", Value::s(e))]).to_json());
                        ExitCode::from(1)
                    }
                }
            };
            let r = (|| -> Result<Vec<(&str, Value)>, String> {
                let p = package(lib, &name)?.ok_or(format!("{name} has no package"))?;
                let vals = values(a, Some(&p))?;
                let outs = match &a.outputs {
                    Some(Value::List(xs)) => xs.iter().map(Output::from_value).collect::<Result<Vec<_>, _>>()?,
                    _ => return Err("--outputs is a JSON list, one {\"code\", \"stdout\", \"stderr\"} per command in plan order".into()),
                };
                let fits = |d: &Value| -> Result<(), String> {
                    let problems = fit_problems(&format!("@{name}"), &src, d, a)?;
                    if problems.is_empty() { Ok(()) } else { Err(format!("the data does not fit {name}: {}", problems.join("; "))) }
                };
                match a.rest.get(1).map(String::as_str) {
                    None | Some("refresh") => {
                        let d = p.build_source(&vals, &outs, a.previous.as_ref())?;
                        fits(&d)?;
                        // (when the host runs it again: sooner while checks run, say)
                        let next = p.next_every(&d);
                        let mut out = vec![("data", d)];
                        if let Some(n) = next {
                            out.push(("every", Value::Num(n)));
                        }
                        Ok(out)
                    }
                    Some(action) => {
                        let args = &a.rest[2..];
                        let act = p.action(action).ok_or(format!("no action `{action}`"))?;
                        let mut pairs = match p.build_action(action, args, &vals, &outs)? {
                            Outcome::Data(d) => {
                                fits(&d)?;
                                vec![("data", d)]
                            }
                            Outcome::Into(part, v) => {
                                let Some(Value::Obj(prev)) = &a.previous else { return Err(format!("`{action}` fills `{part}` of the data: give the data shown now with --previous")) };
                                let mut d = prev.clone();
                                d.insert(part, v);
                                let d = Value::Obj(d);
                                fits(&d)?;
                                vec![("data", d)]
                            }
                            Outcome::Printed(t) => vec![("printed", Value::s(t)), ("refresh", Value::Bool(p.source.is_some()))],
                        };
                        if act.answer {
                            pairs.push(("answer", Value::Bool(true)));
                        }
                        Ok(pairs)
                    }
                }
            })();
            Ok(answer(r))
        }
        "add" => {
            let name = need(0, "a name")?;
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
                return Err("a name is lower case letters, digits and dashes, as in bar-chart".into());
            }
            let (wname, src) = widget(&need(1, "a widget")?, lib)?;
            let pkg = new_package(a)?;
            let c = compile(&src).map_err(|ds| ds.iter().map(|d| format!("{wname}:{}:{}: {}\n", d.at.line, d.at.col, d.msg)).collect::<String>())?;
            if let Some(p) = library::description_problem(&name, &src) {
                return Err(format!("{wname}: {p}"));
            }
            // the example: given, or what the commands print now
            let data = match (a.rest.get(2), &pkg) {
                (Some(d), _) => read_json(d, "data")?,
                (None, Some(p @ Package { source: Some(Source::Run(_) | Source::Named(_)), .. })) => {
                    fetch(&name, p, a).map_err(|e| format!("{e}\n(an example DATA is needed when the commands cannot run here)"))?
                }
                (None, _) => return Err(format!("example data is needed\n\n{USAGE}")),
            };
            let mut problems = check::validate(&c.shape, &data);
            if problems.is_empty() {
                problems = shown_problems(&wname, &src, &data, a)?;
            }
            if !problems.is_empty() {
                return Err(problems.join("\n"));
            }
            let keeps = if pkg.is_none() && a.replace { package(lib, &name)? } else { None };
            if let Some(e) = action_problem(&wname, &c, pkg.as_ref().or(keeps.as_ref())) {
                return Err(e);
            }
            let target = lib.join(format!("{name}.glisk"));
            if target.exists() && !a.replace {
                return Err(format!("{name} is already in the library; --replace to change it"));
            }
            std::fs::create_dir_all(lib).map_err(|e| format!("cannot make {}: {e}", lib.display()))?;
            std::fs::write(&target, format!("{}\n", glisk::syntax::own_source(&src).trim_end())).map_err(|e| e.to_string())?;
            std::fs::write(lib.join(format!("{name}.json")), data.to_json_pretty() + "\n").map_err(|e| e.to_string())?;
            let pkg_path = lib.join(format!("{name}.package.json"));
            match &pkg {
                Some(p) => std::fs::write(&pkg_path, p.to_value().to_json_pretty() + "\n").map_err(|e| e.to_string())?,
                // --replace without a source keeps the one it had
                None if !a.replace => {
                    let _ = std::fs::remove_file(&pkg_path);
                }
                None => {}
            }
            let feed = package(lib, &name)?.map(|p| p.describe());
            println!("kept {name}: {}", library::summarize(&Entry { name: name.clone(), source: src.clone(), feed }).line());
            // library widgets get pinned at a narrow side; say so when the example does not fit there
            if let Ok(r) = prep(a, &src, &data) {
                let l = layout::layout(&r.tree, NARROW, 4000.0);
                if let Some(first) = l.issues.first() {
                    eprintln!("warning: at {NARROW} px wide (a pinned side) it does not fit: {first}; prefer `fill` to fixed widths");
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "check" | "shape" => {
            let (name, src) = widget(&need(0, "a widget")?, lib)?;
            let c = match compile(&src) {
                Ok(c) => c,
                Err(ds) => return Err(ds.iter().map(|d| format!("{name}:{}:{}: {}\n", d.at.line, d.at.col, d.msg)).collect()),
            };
            if let Some(n) = lib_name(&a.rest[0]) {
                if let Some(e) = action_problem(&name, &c, package(lib, n)?.as_ref()) {
                    return Err(e);
                }
            }
            if let Some(d) = a.rest.get(1) {
                let data = read_json(d, "data")?;
                let mut problems = check::validate(&c.shape, &data);
                if problems.is_empty() {
                    problems = shown_problems(&name, &src, &data, a)?;
                }
                if !problems.is_empty() {
                    return Err(problems.join("\n"));
                }
            }
            if a.cmd == "check" {
                println!("ok");
            }
            print!("{}", c.shape.describe());
            if a.cmd == "shape" {
                println!("example: {}", c.shape.example().to_json());
            }
            Ok(ExitCode::SUCCESS)
        }
        "js" => {
            let (name, src) = widget(&need(0, "a widget")?, lib)?;
            let c = compile(&src).map_err(|ds| ds.iter().map(|d| format!("{name}:{}:{}: {}\n", d.at.line, d.at.col, d.msg)).collect::<String>())?;
            print!("{}", glisk::codegen_js::module(&c, "../rt.js"));
            Ok(ExitCode::SUCCESS)
        }
        "ir" => {
            let (name, src) = widget(&need(0, "a widget")?, lib)?;
            let c = compile(&src).map_err(|ds| ds.iter().map(|d| format!("{name}:{}:{}: {}\n", d.at.line, d.at.col, d.msg)).collect::<String>())?;
            println!("{}", glisk::ir::widget(&c).to_json());
            Ok(ExitCode::SUCCESS)
        }
        "icon" => {
            let (name, text) = widget(&need(0, "a widget or a drawing")?, lib)?;
            let (src, wrapped) = glisk::tab::source(&text);
            let c = compile(&src).map_err(|ds| {
                ds.into_iter().map(|d| if wrapped { glisk::tab::unwrapped(d) } else { d }).map(|d| format!("{name}:{}:{}: {}\n", d.at.line, d.at.col, d.msg)).collect::<String>()
            })?;
            // the data shown now, else what is known before the first fetch: the parameters
            let mut data = a.rest.get(1).map_or(Ok(Value::Obj(Default::default())), |d| read_json(d, "data"))?;
            if let Value::Obj(m) = &mut data {
                let p = lib_name(&a.rest[0]).map(|n| package(lib, n)).transpose()?.flatten();
                let known = p.and_then(|p| p.values(&a.params).ok()).unwrap_or_else(|| a.params.iter().cloned().collect());
                for (k, v) in known {
                    if m.get(&k).is_none() {
                        m.insert(k, Value::s(v));
                    }
                }
            }
            match glisk::bind::tab(&c, &data, Some(now())) {
                Some(icon) => {
                    glisk::tab::drawable(&icon).map_err(|e| format!("{name}: {e}"))?;
                    println!("{}", icon.to_value().to_json());
                }
                None => println!("null"),
            }
            Ok(ExitCode::SUCCESS)
        }
        "text" | "tree" | "herdr" => {
            let (name, src) = widget(&need(0, "a widget")?, lib)?;
            let data = data_arg(a, lib)?;
            let r = prep(a, &src, &data).map_err(|p| p.lines(&name))?;
            let t: Box<dyn glisk::Target> = if a.cmd == "text" { Box::new(glisk::Terminal { color: a.color }) } else { target(&a.cmd).unwrap() };
            print!("{}", t.render(&r.tree, a.width, a.height));
            if a.cmd == "herdr" {
                println!();
            }
            Ok(ExitCode::SUCCESS)
        }
        "html" => {
            let (name, src) = widget(&need(0, "a widget")?, lib)?;
            let data = data_arg(a, lib)?;
            let mut data = data;
            if a.inline_images {
                let base = a.rest.get(1).filter(|d| !d.trim_start().starts_with('{')).and_then(|d| std::path::Path::new(d).parent().map(|p| p.to_path_buf()));
                inline_images(&mut data, base.as_deref());
            }
            let r = prep(a, &src, &data).map_err(|p| p.lines(&name))?;
            let fragment = glisk::html::page(&r.tree, &r.checked, &data, &Value::Obj(r.states.clone().into()), a.full);
            if a.page {
                // a whole page that follows the system's light or dark, ground and widget together
                let title = glisk::html::esc(if r.checked.widget.about.is_empty() { &name } else { &r.checked.widget.about });
                print!("<!doctype html>\n<meta charset=\"utf-8\">\n<meta name=\"color-scheme\" content=\"light dark\">\n<title>{title}</title>\n<body style=\"margin:24px;max-width:600px\">\n{fragment}");
            } else {
                print!("{fragment}");
            }
            Ok(ExitCode::SUCCESS)
        }
        other => Err(format!("no command `{other}`\n\n{USAGE}")),
    }
}

/// What leaves the screen of `--size`, as problems.
/// What only the shown tree can tell (icon names from the data, empty messages), then, with
/// `--size`, what does not fit.
fn shown_problems(name: &str, src: &str, data: &Value, a: &Args) -> Result<Vec<String>, String> {
    let r = prep(a, src, data).map_err(|p| p.lines(name))?;
    if !a.size_given {
        return Ok(Vec::new());
    }
    let l = layout::layout(&r.tree, a.width, a.height);
    Ok(l.issues.iter().map(|i| format!("overflow at {}x{}: {i}", a.width, a.height)).collect())
}

/// In the data, replaces each text naming a picture file (by its extension, relative paths from
/// `base`) with a data: URI of the file, so the page and its later bindings need no files.
fn inline_images(v: &mut Value, base: Option<&std::path::Path>) {
    match v {
        Value::Str(p) => {
            let ext = p.rsplit('.').next().unwrap_or("").to_lowercase();
            let mime = match ext.as_str() {
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "gif" => "image/gif",
                "webp" => "image/webp",
                "svg" => "image/svg+xml",
                _ => return,
            };
            let path = match base {
                Some(b) if !p.starts_with('/') => b.join(&*p),
                _ => PathBuf::from(&*p),
            };
            if let Ok(bytes) = std::fs::read(&path) {
                *p = format!("data:{mime};base64,{}", glisk::html::base64(&bytes));
            }
        }
        Value::List(items) => items.iter_mut().for_each(|x| inline_images(x, base)),
        Value::Obj(m) => m.values_mut().for_each(|x| inline_images(x, base)),
        _ => {}
    }
}

/// Writes data to a file at once (a reader never sees half of it).
fn write_data(path: &str, data: &Value) -> Result<(), String> {
    let tmp = format!("{path}.part");
    std::fs::write(&tmp, data.to_json()).map_err(|e| format!("cannot write {tmp}: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("cannot write {path}: {e}"))
}

/// Binds with this computer's clock, full screen with --full.
fn prep(a: &Args, src: &str, data: &Value) -> Result<glisk::Ready, glisk::Problem> {
    glisk::prepare_env(src, data, &a.state, glisk::bind::Env { now: Some(now()), full: a.full, width: a.wrap_width.or(a.size_given.then_some(a.width)), height: a.size_given.then_some(a.height) })
}
