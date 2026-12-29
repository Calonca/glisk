//! The checked widget as JSON (`glisk ir`): what a host's binder (bind.js) reads to bind the
//! widget in its own process, on every change of state, without running this program.
//!
//! ```text
//! {"glisk_ir": 20, "about": "...", "states": [{"name": "stop", "first": 0, "kept": true?}], "tick": SECONDS?, "root": [ELEM...],
//!  "fns": [{"name", "params": [name...], "body": EXPR}]?}
//! A ["call", name, args] to one of `fns` works out its body with only its parameters in scope
//! (no data, states, loop names or `it` from where it is called), set to the arguments' values.
//! ELEM: {"k": "text", "line": 7, "col": 3, "props": {...}, "kids": [ELEM...], ...the kind's own}
//!   text/image/bar/chip/icon: "x": EXPR       chart: "stroke": bool (a line), "values": EXPR
//!   button: "label": EXPR, "click": CLICK     toggle: "state": name, "label": EXPR
//!   input: "placeholder": EXPR, "state": name, "enter": CLICK
//!   for: "var", "index"?, "list": EXPR       list: "var", "index"?, "list": EXPR, "click": CLICK, "move": CLICK?, "as": NAME?, "drag": EXPR?, "drop": CLICK?
//!   key: "name", "label"?, "click": CLICK     if: "cond": EXPR, "else": [ELEM...]
//!   diff: "args": [[name, EXPR]...] (dir range base head file files side wrap all, those written)
//!   row, column, dot: nothing more; `use` is resolved when parsed and not written
//! props: gap width height max selected at wrap_if wrap_lines icon code scroll: EXPR; "wrap": true; "follow": true; "max_world": true; "hover": [STATE, EXPR, …];
//!        "flags": [[name, EXPR or null]...]  the behavioural words (md scrolls hollow rail fixed
//!          center arrow); the bound node has each that holds (but md) as `name: true`. Style
//!          words (strong, muted, fill, …) are written out as "css" by the parser.
//!        "end": state  (a list: the host keeps the true/false state set to "scrolled to its end")
//!        "seen": {"first": state, "last": state}  (a list: the host keeps the number states set
//!          to the first and the last row in view)
//!        "css": [[property, EXPR]...]  CSS attributes, a class's folded in; literals written the
//!          binders' way: px as numbers, "50%", keywords and theme colours ("good 12%") as text
//! CLICK: {"set": [[state, EXPR, KEY?]...] (with KEY: that key of a map state), "send": EXPR?, "run": [action, [EXPR...]]?, "expand": true?, "if": EXPR? (the click is there only while it holds)}
//! EXPR: [op, ...]: ["num", n] ["bool", b] ["text", [part...]] (a part is a string or an EXPR)
//!   ["data", name] ["name", name] ["field", EXPR, name] ["index", EXPR, EXPR] ["neg", EXPR]
//!   ["not", EXPR] ["bin", "+", EXPR, EXPR] ["cond", THEN, COND, ELSE] ["call", name, [EXPR...]]
//!   ["rec", [[name, EXPR]...]] (a record made here) ["items", [EXPR...]] (a list made here)
//!   ["fn", name, EXPR] (a list function's argument with its item named); ["nothing"] (no value:
//!   a style word's attribute while its condition does not hold); "+" on two lists joins
//!   them; ["bin", "??", A, B] is A unless it is missing. A `let` line: {"k": "let", "name", "x"}.
//! ```
//! A host refuses an IR whose `glisk_ir` is newer than it knows.

use crate::check::Checked;
use crate::json::Value;
use crate::syntax::{Action, Click, Elem, Expr, ExprKind, Kind, TextPart};

/// The IR's version: raised when its form changes in a way an older binder cannot read.
pub const VERSION: f64 = 36.0;

pub fn widget(c: &Checked) -> Value {
    let w = &c.widget;
    let mut m = vec![
        ("glisk_ir", Value::Num(VERSION)),
        ("about", Value::s(&w.about)),
        ("states", Value::List(w.states.iter().map(|s| {
            let mut m = vec![("name", Value::s(&s.name)), ("first", s.first.clone())];
            if s.kept {
                m.push(("kept", Value::Bool(true)));
            }
            Value::obj(m)
        }).collect())),
        ("root", elems(&w.root)),
    ];
    if !w.fns.is_empty() {
        m.push(("fns", Value::List(w.fns.iter().map(|f| Value::obj(vec![("name", Value::s(&f.name)), ("params", Value::List(f.params.iter().map(Value::s).collect())), ("body", expr(&f.body))])).collect())));
    }
    if let Some(t) = w.tick {
        m.push(("tick", Value::Num(t)));
    }
    Value::obj(m)
}

fn elems(es: &[Elem]) -> Value {
    Value::List(es.iter().filter(|e| !matches!(e.kind, Kind::Use(_))).map(elem).collect())
}

fn opt(e: &Option<Expr>) -> Option<Value> {
    e.as_ref().map(expr)
}

fn elem(e: &Elem) -> Value {
    let mut m: Vec<(&str, Value)> = vec![("k", Value::s(e.kind.name())), ("line", Value::Num(e.at.line.into())), ("col", Value::Num(e.at.col.into()))];
    match &e.kind {
        Kind::Chip(x) | Kind::Icon(x) => m.push(("x", expr(x))),
        // an `md` text's click: what its links do
        Kind::Text(x) => {
            m.push(("x", expr(x)));
            if !e.props.link.is_empty() {
                m.push(("click", click(&e.props.link)));
            }
        }
        Kind::Image(x) => {
            m.push(("x", expr(x)));
            if e.props.pan {
                m.push(("pan", Value::Bool(true)));
            }
            if !e.props.link.is_empty() {
                m.push(("click", click(&e.props.link)));
            }
        }
        Kind::Bar(x, c) => {
            m.push(("x", expr(x)));
            if !c.is_empty() {
                m.push(("click", click(c)));
            }
        }
        Kind::Chart { line, values } => {
            m.push(("stroke", Value::Bool(*line)));
            m.push(("values", expr(values)));
        }
        Kind::Button { label, click: c } => {
            m.push(("label", expr(label)));
            m.push(("click", click(c)));
        }
        Kind::Toggle { state, label, .. } => {
            m.push(("state", Value::s(state)));
            m.push(("label", expr(label)));
        }
        Kind::Input { placeholder, state, enter, lines, .. } => {
            m.push(("placeholder", expr(placeholder)));
            m.push(("state", Value::s(state)));
            m.push(("enter", click(enter)));
            if let Some(l) = lines {
                m.push(("lines", Value::Num(*l)));
            }
        }
        Kind::For { var, index, list } => {
            m.push(("var", Value::s(var)));
            if let Some(i) = index {
                m.push(("index", Value::s(i)));
            }
            m.push(("list", expr(list)));
        }
        Kind::List { var, index, list, click: c, moves, sel, drag, drop } => {
            m.push(("var", Value::s(var)));
            if let Some(i) = index {
                m.push(("index", Value::s(i)));
            }
            m.push(("list", expr(list)));
            m.push(("click", click(c)));
            // canvases drawn behind the rows (`rows`), bound outside them
            if !e.props.behind.is_empty() {
                m.push(("behind", elems(&e.props.behind)));
            }
            if !moves.is_empty() {
                m.push(("move", click(moves)));
            }
            if let Some(s) = sel {
                m.push(("as", Value::s(s)));
            }
            if let Some(d) = drag {
                m.push(("drag", expr(d)));
            }
            if !drop.is_empty() {
                m.push(("drop", click(drop)));
            }
        }
        Kind::At { time, click: c } | Kind::When { cond: time, click: c } => {
            m.push(("x", expr(time)));
            m.push(("click", click(c)));
        }
        Kind::Key { name, label, click: c } => {
            m.push(("name", Value::s(name)));
            if let Some(l) = label {
                m.push(("label", Value::s(l)));
            }
            m.push(("click", click(c)));
        }
        Kind::If { cond, otherwise } => {
            m.push(("cond", expr(cond)));
            m.push(("else", elems(otherwise)));
        }
        Kind::Canvas => {
            if e.props.pan {
                m.push(("pan", Value::Bool(true)));
            }
            // in a list's row: as tall as the row
            if e.props.in_row {
                m.push(("row", Value::Bool(true)));
            }
            // behind a list's rows: `y` counts rows
            if e.props.rows {
                m.push(("rows", Value::Bool(true)));
            }
        }
        Kind::Shape { args, click: c, .. } => {
            m.push(("args", Value::List(args.iter().map(expr).collect())));
            if !c.is_empty() {
                m.push(("click", click(c)));
            }
        }
        Kind::Let { name, value } => {
            m.push(("name", Value::s(name)));
            m.push(("x", expr(value)));
        }
        // a box clicked as a whole
        Kind::Row | Kind::Column | Kind::Stack => {
            if !e.props.link.is_empty() {
                m.push(("click", click(&e.props.link)));
            }
        }
        Kind::Popover { open, click: c } => {
            m.push(("x", expr(open)));
            if !c.is_empty() {
                m.push(("click", click(c)));
            }
        }
        Kind::Diff { args } => m.push(("args", Value::List(args.iter().map(|(n, x)| Value::List(vec![Value::s(n), expr(x)])).collect()))),
        Kind::Dot | Kind::Use(_) => {}
    }
    let p = &e.props;
    let mut props: Vec<(&str, Value)> = Vec::new();
    for (name, x) in [("gap", &p.gap), ("width", &p.width), ("height", &p.height), ("max", &p.max), ("limit", &p.limit), ("selected", &p.selected), ("at", &p.at), ("wrap_if", &p.wrap_if), ("wrap_lines", &p.wrap_lines), ("icon", &p.icon), ("code", &p.code), ("scroll", &p.scroll), ("scroll_from", &p.scroll_from), ("round", &p.round)] {
        if let Some(v) = opt(x) {
            props.push((name, v));
        }
    }
    // [STATE, EXPR, …]: one pair, or several following the pointer (`at` in them)
    if !p.hover.is_empty() {
        props.push(("hover", Value::List(p.hover.iter().flat_map(|(state, _, x)| [Value::s(state), expr(x)]).collect())));
    }
    if p.follow {
        props.push(("follow", Value::Bool(true)));
    }
    if p.max_world {
        props.push(("max_world", Value::Bool(true)));
    }
    if let Some((s, _)) = &p.end {
        props.push(("end", Value::s(s)));
    }
    if !p.seen.is_empty() {
        props.push(("seen", Value::obj(p.seen.iter().map(|(f, s, _)| (f.as_str(), Value::s(s))).collect())));
    }
    if let Some((s, _)) = &p.zoom {
        props.push(("zoom", Value::s(s)));
    }
    if let Some((s, _)) = &p.scroll_pan {
        props.push(("scroll_pan", Value::s(s)));
    }
    if let Some((s, _)) = &p.view {
        props.push(("view", Value::s(s)));
    }
    if !p.draw.is_empty() {
        props.push(("draw", click(&p.draw)));
    }
    if let Some((w, h)) = &p.pixels {
        props.push(("pixels", Value::List(vec![expr(w), expr(h)])));
    }
    if p.wrap {
        props.push(("wrap", Value::Bool(true)));
    }
    let words: Vec<Value> = [("md", &p.md), ("scrolls", &p.scrolls), ("hollow", &p.hollow), ("rail", &p.rail), ("fixed", &p.fixed), ("center", &p.center), ("arrow", &p.arrow), ("primary", &p.primary)]
        .into_iter()
        .filter(|(_, w)| w.written())
        .map(|(name, w)| Value::List(vec![Value::s(name), w.cond().map(expr).unwrap_or(Value::Null)]))
        .collect();
    if !words.is_empty() {
        props.push(("flags", Value::List(words)));
    }
    if !p.css.is_empty() {
        props.push(("css", Value::List(p.css.iter().map(|a| Value::List(vec![Value::s(&a.name), expr(&a.value)])).collect())));
    }
    m.push(("props", Value::obj(props)));
    if !e.kids.is_empty() {
        m.push(("kids", elems(&e.kids)));
    }
    Value::obj(m)
}

fn click(c: &Click) -> Value {
    let mut m: Vec<(&str, Value)> = Vec::new();
    if !c.set.is_empty() {
        m.push((
            "set",
            Value::List(
                c.set
                    .iter()
                    .map(|s| {
                        let mut v = vec![Value::s(&s.state), expr(&s.value)];
                        if let Some(k) = &s.key {
                            v.push(expr(k));
                        }
                        Value::List(v)
                    })
                    .collect(),
            ),
        ));
    }
    match &c.then {
        Some(Action::Send(x)) => m.push(("send", expr(x))),
        Some(Action::Run { action, args, .. }) => m.push(("run", Value::List(vec![Value::s(action), Value::List(args.iter().map(expr).collect())]))),
        None => {}
    }
    if c.expand {
        m.push(("expand", Value::Bool(true)));
    }
    if let Some(x) = &c.copy {
        m.push(("copy", expr(x)));
    }
    if let Some(w) = &c.when {
        m.push(("if", expr(w)));
    }
    Value::obj(m)
}

pub fn expr(e: &Expr) -> Value {
    let l = |items: Vec<Value>| Value::List(items);
    let b = |x: &Expr| expr(x);
    match &e.kind {
        ExprKind::Nothing => l(vec![Value::s("nothing")]),
        ExprKind::Num(n) => l(vec![Value::s("num"), Value::Num(*n)]),
        ExprKind::Bool(v) => l(vec![Value::s("bool"), Value::Bool(*v)]),
        ExprKind::Text(parts) => l(vec![
            Value::s("text"),
            Value::List(
                parts
                    .iter()
                    .map(|p| match p {
                        TextPart::Lit(s) => Value::s(s),
                        TextPart::Expr(x) => expr(x),
                    })
                    .collect(),
            ),
        ]),
        ExprKind::Data(d) => l(vec![Value::s("data"), Value::s(d)]),
        ExprKind::Name(n) => l(vec![Value::s("name"), Value::s(n)]),
        ExprKind::Field(x, f) => l(vec![Value::s("field"), b(x), Value::s(f)]),
        ExprKind::Index(x, i) => l(vec![Value::s("index"), b(x), b(i)]),
        ExprKind::Neg(x) => l(vec![Value::s("neg"), b(x)]),
        ExprKind::Not(x) => l(vec![Value::s("not"), b(x)]),
        ExprKind::Bin(op, x, y) => l(vec![Value::s("bin"), Value::s(op.text()), b(x), b(y)]),
        ExprKind::Cond(t, c, o) => l(vec![Value::s("cond"), b(t), b(c), b(o)]),
        ExprKind::Call(name, args) => l(vec![Value::s("call"), Value::s(name), Value::List(args.iter().map(expr).collect())]),
        ExprKind::Rec(fields) => l(vec![Value::s("rec"), Value::List(fields.iter().map(|(k, x)| Value::List(vec![Value::s(k), expr(x)])).collect())]),
        ExprKind::List(items) => l(vec![Value::s("items"), Value::List(items.iter().map(expr).collect())]),
        ExprKind::Fn(name, body) => l(vec![Value::s("fn"), Value::s(name), b(body)]),
    }
}
