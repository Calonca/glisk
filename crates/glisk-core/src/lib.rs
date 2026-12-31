//! glisk-core: pure Rust parser, checker, stdlib, binder, layout and terminal renderer.
//!
//! Reads no files, touches no clock, starts no threads: text in, text out.

pub mod bind;
pub mod check;
pub mod codegen_js;
pub mod css;
pub mod diff;
pub mod highlight;
pub mod icons;
pub mod imgsize;
pub mod ir;
pub mod json;
pub mod layout;
pub mod md;
pub mod syntax;
pub mod tab;
pub mod text;

use bind::Node;
use check::Checked;
use json::Value;
use std::collections::BTreeMap;
pub use syntax::Diag;

/// Parses and checks a widget.
pub fn compile(src: &str) -> Result<Checked, Vec<Diag>> {
    let w = syntax::parse(src)?;
    let parts = syntax::part_ranges(src);
    check::check(w).map_err(|ds| ds.into_iter().map(|d| syntax::in_part(d, &parts)).collect())
}

/// A widget ready to draw: checked, with data that fits it.
pub struct Ready {
    pub checked: Checked,
    pub tree: Node,
    pub states: BTreeMap<String, Value>,
}

#[derive(Debug)]
pub enum Problem {
    Widget(Vec<Diag>),
    Data(Vec<String>),
}

impl Problem {
    /// One error per line: `widget:7:12: ...` or `data: ...`.
    pub fn lines(&self, name: &str) -> String {
        match self {
            Problem::Widget(ds) => ds.iter().map(|d| format!("{name}:{}:{}: {}\n", d.at.line, d.at.col, d.msg)).collect(),
            Problem::Data(es) => es.iter().map(|e| format!("{e}\n")).collect(),
        }
    }
}

pub fn prepare(src: &str, data: &Value, state: &Value) -> Result<Ready, Problem> {
    prepare_env(src, data, state, bind::Env::default())
}

/// As [`prepare`], with the host's clock (unix seconds) for `when`.
pub fn prepare_at(src: &str, data: &Value, state: &Value, now: Option<f64>) -> Result<Ready, Problem> {
    prepare_env(src, data, state, bind::Env { now, ..Default::default() })
}

/// As [`prepare`], with what the host tells: its clock, and whether it shows the widget full screen.
pub fn prepare_env(src: &str, data: &Value, state: &Value, env: bind::Env) -> Result<Ready, Problem> {
    let checked = compile(src).map_err(Problem::Widget)?;
    let errs = check::validate(&checked.shape, data);
    if !errs.is_empty() {
        return Err(Problem::Data(errs));
    }
    let states = bind::states(&checked, state);
    let mut tree = bind::bind(&checked, data, &states, env);
    if let Some(w) = env.width {
        layout::split_wrapped(&mut tree, w);
    }
    let mut bad = Vec::new();
    bind::data_problems(&tree, &mut bad);
    if !bad.is_empty() {
        return Err(Problem::Data(bad));
    }
    Ok(Ready { checked, tree, states })
}

/// A place a shown tree can be drawn. Targets in other languages take [`Node::to_value`].
pub trait Target {
    fn render(&self, tree: &Node, width: f64, height: f64) -> String;
}

/// Herdr's mods: the shown tree as JSON.
pub struct Herdr;
impl Target for Herdr {
    fn render(&self, tree: &Node, _: f64, _: f64) -> String {
        tree.to_value().to_json()
    }
}

/// A terminal: lines of text, 8 px per column.
pub struct Terminal {
    pub color: bool,
}
impl Target for Terminal {
    fn render(&self, tree: &Node, width: f64, _: f64) -> String {
        text::render(tree, (width / 8.0).max(10.0) as usize, self.color)
    }
}

/// The reference layout: each element's box, then what leaves the screen or is cut.
pub struct Boxes;
impl Target for Boxes {
    fn render(&self, tree: &Node, width: f64, height: f64) -> String {
        let l = layout::layout(tree, width, height);
        let mut out = layout::tree_text(&l);
        out.push_str(&format!("size: {}×{} on a screen of {}×{}\n", l.width.round(), l.height.round(), width, height));
        if l.issues.is_empty() {
            out.push_str("overflow: none\n");
        }
        for i in &l.issues {
            out.push_str(&format!("overflow: {i}\n"));
        }
        out
    }
}

pub fn target(name: &str) -> Option<Box<dyn Target>> {
    match name {
        "herdr" => Some(Box::new(Herdr)),
        "text" => Some(Box::new(Terminal { color: false })),
        "tree" => Some(Box::new(Boxes)),
        _ => None,
    }
}

/// One request as JSON, one answer as JSON: the whole API for WASM and other hosts.
pub fn run(request: &str) -> String {
    let fail = |errors: Vec<Value>| Value::obj(vec![("ok", Value::Bool(false)), ("errors", Value::List(errors))]).to_json();
    let req = match json::parse(request) {
        Ok(r) => r,
        Err(e) => return fail(vec![Value::obj(vec![("msg", Value::s(format!("request: {} at {}:{}", e.msg, e.line, e.col)))])]),
    };
    let src = req.get("widget").and_then(|v| v.str()).unwrap_or("");
    let diag = |ds: Vec<Diag>| fail(ds.into_iter().map(|d| Value::obj(vec![("line", Value::Num(d.at.line.into())), ("col", Value::Num(d.at.col.into())), ("msg", Value::s(d.msg))])).collect());
    let op = req.get("op").and_then(|v| v.str()).unwrap_or("render");
    match op {
        "check" | "shape" => match compile(src) {
            Ok(c) => {
                let mut pairs = vec![("ok", Value::Bool(true)), ("shape", c.shape.to_value()), ("about", Value::s(&c.widget.about))];
                if let Some(d) = req.get("data") {
                    let errs = check::validate(&c.shape, d);
                    if !errs.is_empty() {
                        return fail(errs.into_iter().map(|e| Value::obj(vec![("msg", Value::s(e))])).collect());
                    }
                }
                pairs.push(("example", c.shape.example()));
                Value::obj(pairs).to_json()
            }
            Err(ds) => diag(ds),
        },
        "render" => {
            let empty = Value::Obj(BTreeMap::new().into());
            let data = req.get("data").unwrap_or(&empty);
            let state = req.get("state").unwrap_or(&empty);
            let name = req.get("target").and_then(|v| v.str()).unwrap_or("herdr");
            let Some(t) = target(name) else {
                return fail(vec![Value::obj(vec![("msg", Value::s(format!("no target `{name}`: there are herdr, text, tree")))])]);
            };
            let w = req.get("width").and_then(|v| v.num()).unwrap_or(460.0);
            let h = req.get("height").and_then(|v| v.num()).unwrap_or(300.0);
            let env = bind::Env { now: req.get("now").and_then(|v| v.num()), full: matches!(req.get("full"), Some(Value::Bool(true))), width: req.get("width").and_then(|v| v.num()), height: req.get("height").and_then(|v| v.num()) };
            match prepare_env(src, data, state, env) {
                Ok(r) => {
                    let states = Value::Obj(r.states.clone().into());
                    Value::obj(vec![("ok", Value::Bool(true)), ("output", Value::s(t.render(&r.tree, w, h))), ("state", states)]).to_json()
                }
                Err(Problem::Widget(ds)) => diag(ds),
                Err(Problem::Data(es)) => fail(es.into_iter().map(|e| Value::obj(vec![("msg", Value::s(e))])).collect()),
            }
        }
        other => fail(vec![Value::obj(vec![("msg", Value::s(format!("no op `{other}`: there are check, shape, render")))])]),
    }
}
