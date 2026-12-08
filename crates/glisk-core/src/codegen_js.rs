//! A checked widget as a JavaScript module (`glisk js`): its own `bind(data, states, env)`,
//! the tree bind.js gives for its IR, with every expression compiled to plain JavaScript (no
//! interpreter: the engine's JIT runs a filter over 10,000 lines as a loop of its own).
//!
//! ```text
//! import { ... } from "<rt>";               the runtime (mods/glisk/rt.js): values, lists, rows
//! export const ir = {glisk_ir, about, states, tick?, sized?}   what a host keeps of the widget
//! export function bind(data, st, env) { … }  the tree, its lists' rows bound when asked for
//! ```
//! A list's row is a closure over the names around it; a `let` a getter worked out on its first
//! read; the names a list's row reads are known here, so a row kept from an earlier bind is used
//! again while they hold.

use crate::check::Checked;
use crate::json::Value;
use crate::syntax::{Action, Click, Elem, Expr, ExprKind, Kind, TextPart, Word};
use std::collections::BTreeSet;

/// The module, importing its runtime from `rt` (as `import … from "<rt>"`).
pub fn module(c: &Checked, rt: &str) -> String {
    let w = &c.widget;
    let mut g = Gen { states: w.states.iter().map(|s| s.name.clone()).collect(), fns: w.fns.iter().map(|f| (f.name.clone(), f.params.len())).collect(), ..Gen::default() };
    let mut fns = String::new();
    for f in &w.fns {
        g.in_fn = true;
        g.scope = f.params.iter().map(|p| (p.clone(), Local::Var(format!("p_{}", ident(p))))).collect();
        let body = g.ex(&f.body);
        let params: Vec<String> = f.params.iter().map(|p| format!("p_{}", ident(p))).collect();
        fns.push_str(&format!("function u_{}(E{}) {{\n  return {body};\n}}\n", ident(&f.name), params.iter().map(|p| format!(", {p}")).collect::<String>()));
        g.in_fn = false;
        g.scope.clear();
    }
    // the widget's own `let`s first (a selected row's list may be one), then the keys' selected
    // rows, then the rest
    let mut body = String::new();
    for e in w.root.iter().filter(|e| matches!(e.kind, Kind::Let { .. })) {
        g.elem(e, "R", &mut body);
    }
    let sels = crate::syntax::selected_lists(&w.root);
    if !sels.is_empty() {
        let names: BTreeSet<&str> = sels.iter().filter_map(|(e, _)| if let Kind::List { sel: Some(s), .. } = &e.kind { Some(s.as_str()) } else { None }).collect();
        for n in &names {
            body.push_str(&format!("  let sel_{} = undefined;\n", ident(n)));
        }
        let root_lets: Vec<String> = g.scope.iter().map(|(n, _)| n.clone()).collect();
        g.sel_walk(&w.root, false, &root_lets, &mut body);
        g.sels = names.iter().map(|s| s.to_string()).collect();
    }
    for e in w.root.iter().filter(|e| !matches!(e.kind, Kind::Let { .. })) {
        g.elem(e, "R", &mut body);
    }
    let mut ir = vec![("glisk_ir", Value::Num(crate::ir::VERSION)), ("about", Value::s(&w.about)), ("states", crate::ir::widget(c).get("states").cloned().unwrap_or(Value::List(vec![])))];
    if let Some(t) = w.tick {
        ir.push(("tick", Value::Num(t)));
    }
    let sized = crate::bind::reads_size(c);
    format!(
        "import {{ {RT} }} from {rt};\n\
         export const ir = {ir};\n\
         const cache = new Map();\n\
         {fns}{memo}\
         export function bind(data, st, env = {{}}) {{\n  data = sameAsBefore(data);\n  const D = data ?? {{}}, S = st ?? {{}}, E = env;\n  const R = [], K = [], T = [], W = [];\n{body}  return finishRoot(R, K, T, W, E, {sized});\n}}\n",
        RT = RT_NAMES.join(", "),
        rt = Value::s(rt).to_json(),
        ir = Value::obj(ir).to_json(),
        memo = g.module,
    )
}

/// What a compiled module uses of rt.js.
pub const RT_NAMES: [&str; 36] = [
    "display", "asNum", "truthy", "isObj", "fieldOf", "binOp", "same", "sortBy", "jsonOf", "pathCommands", "highlight", "mdRuns", "fold", "finishBars", "captionWidth", "sameAsBefore", "lst", "at_", "points_", "css1", "listOf", "finishRoot", "cfilter", "cmap", "csort", "cother", "cplain", "cnums", "ctree", "cwalk", "keyOf_", "memo_", "column_", "col_", "keep_", "conds_",
];

#[derive(Clone)]
enum Local {
    /// A plain value in a JS variable.
    Var(String),
    /// A `let`: a getter, worked out on its first read.
    Let(String),
}

#[derive(Default)]
struct Gen {
    states: BTreeSet<String>,
    fns: Vec<(String, usize)>,
    /// The names in scope, innermost last.
    scope: Vec<(String, Local)>,
    /// The JS names of the list functions' items (`it`), innermost last.
    its: Vec<String>,
    /// The JS expressions of the loops' indices around (for ids), outermost first.
    loops: Vec<String>,
    /// The selected rows' names (`as sel`), known after the widget's own lets.
    sels: Vec<String>,
    in_fn: bool,
    /// Compiling a kept canvas's own code.
    keeping: bool,
    /// How many named items (`c => …`) are around.
    scope_fns: usize,
    next: usize,
    /// Module-level declarations.
    module: String,
}

fn ident(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect()
}

fn js_str(s: &str) -> String {
    Value::s(s).to_json()
}

fn js_num(n: f64) -> String {
    if n.is_nan() {
        "NaN".into()
    } else if n.is_infinite() {
        if n > 0.0 { "Infinity".into() } else { "-Infinity".into() }
    } else if n == 0.0 && n.is_sign_negative() {
        "-0".into()
    } else {
        format!("{n:?}").trim_end_matches(".0").to_string()
    }
}

/// The functions that read the host's clock or zone.
const ENV_FNS: [&str; 3] = ["when", "past", "local"];

fn reads_env(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Call(n, _) if ENV_FNS.contains(&n.as_str())) || matches!(&e.kind, ExprKind::Name(n) if matches!(n.as_str(), "now" | "fps" | "width" | "height" | "full" | "loading")) || children(e).iter().any(|x| reads_env(x))
}

/// Whether an element or anything under it calls a function reading the clock.
fn elem_reads_env(e: &Elem) -> bool {
    elem_exprs(e).iter().any(|x| has_call(x, &|n| ENV_FNS.contains(&n))) || e.kids.iter().any(elem_reads_env) || else_of(e).iter().any(elem_reads_env)
}

fn has_call(e: &Expr, f: &dyn Fn(&str) -> bool) -> bool {
    matches!(&e.kind, ExprKind::Call(n, _) if f(n)) || children(e).iter().any(|x| has_call(x, f))
}

/// The list functions bind.js remembers (and `map`, `lanes`, `walk`, `flatten` of a tree).
fn is_list_fn(name: &str, n: usize) -> bool {
    matches!((name, n), ("filter" | "map" | "count" | "index" | "by" | "group", 2) | ("sort", 2 | 3) | ("unique", 2) | ("pack" | "lanes", 3) | ("justify", 5) | ("flatten", 2 | 3) | ("walk", 2..=4) | ("sum" | "max" | "min", 2))
}

/// Whether an expression mentions `it` as bind.js's `mentionsIt` sees it (a named item counts).
fn mentions_it(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Name(n) => n == "it",
        ExprKind::Fn(..) => true,
        _ => children(e).iter().any(|x| mentions_it(x)),
    }
}

/// Whether an expression holds `["name", n]` anywhere, as bind.js's `mentionsName` sees it.
fn js_mentions(e: &Expr, names: &dyn Fn(&str) -> bool) -> bool {
    match &e.kind {
        ExprKind::Name(n) => names(n),
        _ => children(e).iter().any(|x| js_mentions(x, names)),
    }
}

fn has_fn(e: &Expr) -> bool {
    matches!(e.kind, ExprKind::Fn(..)) || children(e).iter().any(|x| has_fn(x))
}

fn children(e: &Expr) -> Vec<&Expr> {
    match &e.kind {
        ExprKind::Num(_) | ExprKind::Bool(_) | ExprKind::Data(_) | ExprKind::Name(_) | ExprKind::Nothing => vec![],
        ExprKind::Text(parts) => parts.iter().filter_map(|p| if let TextPart::Expr(x) = p { Some(x) } else { None }).collect(),
        ExprKind::Field(b, _) | ExprKind::Neg(b) | ExprKind::Not(b) | ExprKind::Fn(_, b) => vec![b],
        ExprKind::Index(a, b) | ExprKind::Bin(_, a, b) => vec![a, b],
        ExprKind::Cond(a, b, c) => vec![a, b, c],
        ExprKind::Call(_, args) | ExprKind::List(args) => args.iter().collect(),
        ExprKind::Rec(fields) => fields.iter().map(|(_, x)| x).collect(),
    }
}

/// Every expression an element holds (its kind's, its props', its clicks'), not its children's.
fn elem_exprs(e: &Elem) -> Vec<&Expr> {
    exprs_of(e, false)
}

/// The expressions an element's size can depend on (`layout`): not its clicks, `selected`,
/// hover, nor its colours (a diff's line made accent when its hunk is the one shown).
fn exprs_of(e: &Elem, layout: bool) -> Vec<&Expr> {
    let mut out: Vec<&Expr> = Vec::new();
    fn cl<'a>(c: &'a Click, out: &mut Vec<&'a Expr>) {
        for s in &c.set {
            out.push(&s.value);
            if let Some(k) = &s.key {
                out.push(k);
            }
        }
        match &c.then {
            Some(Action::Send(x)) => out.push(x),
            Some(Action::Run { args, .. }) => out.extend(args.iter()),
            None => {}
        }
        if let Some(x) = &c.copy {
            out.push(x);
        }
        if let Some(x) = &c.when {
            out.push(x);
        }
    }
    match &e.kind {
        Kind::Text(x) | Kind::Image(x) | Kind::Chip(x) | Kind::Icon(x) => out.push(x),
        Kind::Bar(x, c) => {
            out.push(x);
            if !layout { cl(c, &mut out); }
        }
        Kind::Chart { values, .. } => out.push(values),
        Kind::Button { label, click } => {
            out.push(label);
            if !layout { cl(click, &mut out); }
        }
        Kind::Toggle { label, .. } => out.push(label),
        Kind::Input { placeholder, enter, .. } => {
            out.push(placeholder);
            if !layout { cl(enter, &mut out); }
        }
        Kind::For { list, .. } => out.push(list),
        Kind::List { list, click, moves, drag, drop, .. } => {
            out.push(list);
            if !layout { cl(click, &mut out); }
            if !layout { cl(moves, &mut out); }
            if let Some(d) = drag {
                out.push(d);
            }
            if !layout { cl(drop, &mut out); }
        }
        Kind::Key { click, .. } => {
            if !layout { cl(click, &mut out); }
        }
        Kind::At { time: x, click } | Kind::When { cond: x, click } | Kind::Popover { open: x, click } => {
            out.push(x);
            if !layout { cl(click, &mut out); }
        }
        Kind::If { cond, .. } => out.push(cond),
        Kind::Shape { args, click, .. } => {
            out.extend(args.iter());
            if !layout { cl(click, &mut out); }
        }
        Kind::Let { value, .. } => out.push(value),
        Kind::Diff { args } => out.extend(args.iter().map(|a| &a.1)),
        Kind::Row | Kind::Column | Kind::Stack | Kind::Canvas | Kind::Dot | Kind::Use(_) => {}
    }
    let p = &e.props;
    let selected = if layout { None } else { p.selected.as_ref() };
    for x in [p.gap.as_ref(), p.width.as_ref(), p.height.as_ref(), p.max.as_ref(), p.limit.as_ref(), selected, p.at.as_ref(), p.wrap_if.as_ref(), p.wrap_lines.as_ref(), p.icon.as_ref(), p.code.as_ref(), p.scroll.as_ref(), p.scroll_from.as_ref(), p.round.as_ref()].into_iter().flatten() {
        out.push(x);
    }
    if !layout {
        for (_, _, x) in &p.hover {
            out.push(x);
        }
    }
    if !layout { cl(&p.draw, &mut out); }
    if !layout { cl(&p.link, &mut out); }
    if let Some((a, b)) = &p.pixels {
        out.push(a);
        out.push(b);
    }
    for w in [&p.md, &p.scrolls, &p.hollow, &p.rail, &p.fixed, &p.center, &p.arrow, &p.primary] {
        if let Some(c) = w.cond() {
            out.push(c);
        }
    }
    for a in &p.css {
        if !(layout && matches!(a.name.as_str(), "color" | "background-color")) {
            out.push(&a.value);
        }
    }
    out
}

/// The free names (and `$data`, as "\0data") an element and everything under it reads.
fn reads(es: &[Elem], out: &mut BTreeSet<String>) {
    reads_of(es, false, out)
}

/// `reads`, or (`layout`) only those its size can depend on.
fn reads_of(es: &[Elem], layout: bool, out: &mut BTreeSet<String>) {
    for e in es {
        for x in exprs_of(e, layout) {
            let mut v = Vec::new();
            crate::syntax::free_names(x, &mut v);
            out.extend(v);
            if reads_data(x) {
                out.insert("\0data".into());
            }
        }
        reads_of(&e.kids, layout, out);
        reads_of(&e.props.behind, layout, out);
        if let Kind::If { otherwise, .. } = &e.kind {
            reads_of(otherwise, layout, out);
        }
    }
}

fn reads_data(e: &Expr) -> bool {
    matches!(e.kind, ExprKind::Data(_)) || children(e).iter().any(|x| reads_data(x))
}

/// The names a list's row gives (its item, index, and the names made in its template).
fn row_names(var: &str, index: &Option<String>, kids: &[Elem]) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = [Some(var.to_string()), index.clone()].into_iter().flatten().collect();
    fn walk(es: &[Elem], out: &mut BTreeSet<String>) {
        for e in es {
            match &e.kind {
                Kind::Let { name, .. } => {
                    out.insert(name.clone());
                }
                Kind::For { var, index, .. } | Kind::List { var, index, .. } => {
                    out.insert(var.clone());
                    if let Some(i) = index {
                        out.insert(i.clone());
                    }
                }
                _ => {}
            }
            walk(&e.kids, out);
            if let Kind::If { otherwise, .. } = &e.kind {
                walk(otherwise, out);
            }
        }
    }
    walk(kids, &mut out);
    out
}

fn has_auto_bar(es: &[Elem]) -> bool {
    es.iter().any(|e| (matches!(e.kind, Kind::Bar(..)) && e.props.max.is_none()) || has_auto_bar(&e.kids) || matches!(&e.kind, Kind::If { otherwise, .. } if has_auto_bar(otherwise)))
}

fn else_of(e: &Elem) -> &[Elem] {
    if let Kind::If { otherwise, .. } = &e.kind { otherwise } else { &[] }
}

fn taller_than_text(es: &[Elem]) -> bool {
    es.iter().any(|e| matches!(e.kind, Kind::Chip(_) | Kind::Button { .. } | Kind::Toggle { .. } | Kind::Input { .. } | Kind::Image(_) | Kind::Column | Kind::Stack) || taller_than_text(&e.kids) || taller_than_text(else_of(e)))
}

/// `fill` written on an element (`flex` with `min-width=0`), as bind.js `fillsIr`.
fn fills(e: &Elem) -> bool {
    let c = &e.props.css;
    c.iter().any(|a| a.name == "flex" || a.name == "flex-grow") && c.iter().any(|a| a.name == "min-width" && matches!(a.value.kind, ExprKind::Num(n) if n == 0.0))
}

impl Gen {
    fn id(&mut self, p: &str) -> String {
        self.next += 1;
        format!("{p}{}", self.next)
    }

    fn lookup(&self, n: &str) -> Option<&Local> {
        self.scope.iter().rev().find(|(m, _)| m == n).map(|(_, l)| l)
    }

    /// An expression's value.
    fn ex(&mut self, e: &Expr) -> String {
        match &e.kind {
            ExprKind::Nothing => "undefined".into(),
            ExprKind::Num(n) => format!("({})", js_num(*n)),
            ExprKind::Bool(b) => b.to_string(),
            ExprKind::Text(parts) => {
                if parts.is_empty() {
                    return "\"\"".into();
                }
                let ps: Vec<String> = parts.iter().map(|p| match p {
                    TextPart::Lit(s) => js_str(s),
                    TextPart::Expr(x) => format!("display({})", self.ex(x)),
                }).collect();
                if ps.len() == 1 && matches!(parts[0], TextPart::Lit(_)) { ps[0].clone() } else { format!("(\"\" + {})", ps.join(" + ")) }
            }
            ExprKind::Data(d) => {
                if self.in_fn { "null".into() } else { format!("(D[{}] ?? null)", js_str(d)) }
            }
            ExprKind::Name(n) => self.name(n),
            ExprKind::Field(b, f) => format!("fieldOf({}, {})", self.ex(b), js_str(f)),
            ExprKind::Index(b, k) => {
                let (b, k) = (self.ex(b), self.ex(k));
                format!("at_({b}, {k})")
            }
            ExprKind::Neg(x) => format!("(-asNum({}))", self.ex(x)),
            ExprKind::Not(x) => format!("(!truthy({}))", self.ex(x)),
            ExprKind::Bin(op, a, b) => {
                let (x, y) = (self.ex(a), self.ex(b));
                match op.text() {
                    "and" => format!("(truthy({x}) && truthy({y}))"),
                    "or" => format!("(truthy({x}) || truthy({y}))"),
                    "==" => format!("same({x}, {y})"),
                    "!=" => format!("(!same({x}, {y}))"),
                    o => format!("binOp({}, {x}, {y})", js_str(o)),
                }
            }
            ExprKind::Cond(t, c, o) => {
                let (t, c, o) = (self.ex(t), self.ex(c), self.ex(o));
                format!("(truthy({c}) ? {t} : {o})")
            }
            ExprKind::Rec(fields) => {
                let fs: Vec<String> = fields.iter().map(|(k, x)| format!("[{}]: {} ?? null", js_str(k), self.ex(x))).collect();
                format!("({{ {} }})", fs.join(", "))
            }
            ExprKind::List(items) => {
                let xs: Vec<String> = items.iter().map(|x| format!("{} ?? null", self.ex(x))).collect();
                format!("[{}]", xs.join(", "))
            }
            // only as a list function's argument (see `item_fn`)
            ExprKind::Fn(..) => "null".into(),
            ExprKind::Call(name, args) => self.call(name, args),
        }
    }

    fn name(&mut self, n: &str) -> String {
        if let Some(v) = n.strip_prefix('\0') {
            return v.to_string();
        }
        if n == "it" {
            if let Some(it) = self.its.last() {
                return it.clone();
            }
        }
        match self.lookup(n) {
            Some(Local::Var(v)) => return v.clone(),
            Some(Local::Let(g)) => return format!("{g}()"),
            None => {}
        }
        if !self.in_fn && self.states.contains(n) {
            return format!("S[{}]", js_str(n));
        }
        match n {
            "loading" => "(!!E.loading)".into(),
            "full" => "(!!E.full)".into(),
            "now" => "(E.now ?? null)".into(),
            "width" => "(E.width ?? null)".into(),
            "fps" => "(E.fps ?? globalThis.gliskFps?.() ?? 0)".into(),
            "height" => "(E.height ?? null)".into(),
            _ => "null".into(),
        }
    }

    /// A list function's argument worked out for each item: `(x) => …` with `it` the item (or
    /// the item named, `c => …`, `it` staying the outer one's).
    fn item_fn(&mut self, x: &Expr) -> String {
        let v = self.id("it");
        if let ExprKind::Fn(name, body) = &x.kind {
            self.scope.push((name.clone(), Local::Var(v.clone())));
            self.scope_fns += 1;
            let b = self.ex(body);
            self.scope_fns -= 1;
            self.scope.pop();
            return format!("(({v}) => {b})");
        }
        self.its.push(v.clone());
        let b = self.ex(x);
        self.its.pop();
        format!("(({v}) => {b})")
    }

    /// A call: a list function over a long list remembered by its list and the values its other
    /// arguments read (a filter of 10,000 lines not done again while nothing it reads changed);
    /// a call that reads only the item (`lower(it)`) remembered per item, across binds.
    fn call(&mut self, name: &str, args: &[Expr]) -> String {
        let user = self.fns.iter().any(|f| f.0 == name);
        if !self.its.is_empty() && !self.in_fn {
            let mut free = Vec::new();
            args.iter().for_each(|a| crate::syntax::free_names(a, &mut free));
            if free.is_empty() && args.iter().any(|a| js_mentions(a, &|n| n == "it")) && !args.iter().any(|a| has_fn(a) || reads_env(a) || reads_data(a)) && !ENV_FNS.contains(&name) {
                let c = self.id("c");
                self.module.push_str(&format!("const {c} = column_();\n"));
                let it = self.its.last().unwrap().clone();
                let inner = self.call_now(name, args);
                return format!("col_({c}, {it}, () => {inner})");
            }
        }
        if self.its.is_empty() && self.scope_fns == 0 && !self.in_fn && !user && is_list_fn(name, args.len()) {
            let mut free = Vec::new();
            args[1..].iter().for_each(|a| crate::syntax::free_names(a, &mut free));
            free.sort();
            free.dedup();
            let mut deps: Vec<String> = free.iter().map(|n| self.name(n)).collect();
            if args[1..].iter().any(|a| reads_data(a)) {
                deps.push("D".into());
            }
            if args[1..].iter().any(reads_env) {
                deps.push("(E.now ?? null)".into());
            }
            let m = self.id("m");
            self.module.push_str(&format!("const {m} = [];\n"));
            let list = self.ex(&args[0]);
            let l = self.id("L");
            // the call worked out on `l` (the list's value, worked out once)
            let mut a2 = args.to_vec();
            a2[0] = Expr { kind: ExprKind::Name(format!("\0{l}")), at: args[0].at };
            let inner = self.call_now(name, &a2);
            return format!("memo_({m}, {list}, [{}], ({l}) => {inner})", deps.join(", "));
        }
        self.call_now(name, args)
    }

    fn call_now(&mut self, name: &str, args: &[Expr]) -> String {
        if let Some((_, _)) = self.fns.iter().find(|f| f.0 == name) {
            let xs: Vec<String> = args.iter().map(|a| format!(", {} ?? null", self.ex(a))).collect();
            return format!("u_{}(E{})", ident(name), xs.concat());
        }
        let n = args.len();
        let l = |g: &mut Gen| g.ex(&args[0]);
        match (name, n) {
            ("filter" | "map" | "count" | "index", 2) => {
                let (list, f) = (l(self), self.item_fn(&args[1]));
                return match name {
                    "filter" => format!("cfilter({list}, {f})"),
                    "map" => format!("cmap({list}, {f})"),
                    _ => format!("cother({}, {list}, [{f}])", js_str(name)),
                };
            }
            ("sort", 2 | 3) => {
                let desc = n == 3 && matches!(&args[2].kind, ExprKind::Name(d) if d == "desc");
                let (list, f) = (l(self), self.item_fn(&args[1]));
                return format!("csort({list}, {f}, {desc})");
            }
            ("unique", 1 | 2) | ("by" | "group", 2) | ("pack" | "lanes", 3) => {
                let list = l(self);
                let fs: Vec<String> = args[1..].iter().map(|a| self.item_fn(a)).collect();
                return format!("cother({}, {list}, [{}])", js_str(name), fs.join(", "));
            }
            ("justify", 5) => {
                let list = l(self);
                let f = self.item_fn(&args[1]);
                let rest: Vec<String> = args[2..].iter().map(|a| self.ex(a)).collect();
                return format!("cother(\"justify\", {list}, [{f}], [{}])", rest.join(", "));
            }
            ("walk", 1..=4) => return self.walk(args),
            ("flatten", 1) => return format!("cother(\"flatten\", {}, [])", l(self)),
            ("flatten", 2 | 3) => {
                let list = l(self);
                let fs: Vec<String> = args[1..].iter().map(|a| self.item_fn(a)).collect();
                return format!("ctree({list}, {}, {})", fs[0], fs.get(1).cloned().unwrap_or("null".into()));
            }
            ("sum" | "max" | "min", 2) if mentions_it(&args[1]) => {
                let (list, f) = (l(self), self.item_fn(&args[1]));
                return format!("cnums({}, {list}, {f})", js_str(name));
            }
            _ => {}
        }
        let xs: Vec<String> = args.iter().map(|a| self.ex(a)).collect();
        format!("cplain({}, [{}], E)", js_str(name), xs.join(", "))
    }

    /// `walk(value[, open[, match[, order]]])`.
    fn walk(&mut self, args: &[Expr]) -> String {
        let v = self.ex(&args[0]);
        let open = args.get(1).map(|a| self.item_fn(a)).unwrap_or("null".into());
        let (all, matcher) = match args.get(2) {
            Some(m) => (self.true_without_it(m), self.item_fn(m)),
            None => ("false".into(), "null".into()),
        };
        let order = args.get(3).map(|a| self.item_fn(a)).unwrap_or("null".into());
        format!("cwalk({v}, {}, {open}, {all}, {matcher}, {order})", args.len())
    }

    /// bind.js `trueWithoutIt`: a match that is `true` without the item (no search).
    fn true_without_it(&mut self, x: &Expr) -> String {
        let mut parts = Vec::new();
        if matches!(x.kind, ExprKind::Bool(true)) {
            return "true".into();
        }
        if let ExprKind::Bin(op, a, b) = &x.kind {
            if op.text() == "or" {
                parts.push(self.true_without_it(a));
                parts.push(self.true_without_it(b));
            }
        }
        if !js_mentions(x, &|n| n == "it") && !has_fn(x) {
            parts.push(format!("({} === true)", self.ex(x)));
        }
        if parts.is_empty() { "false".into() } else { format!("({})", parts.join(" || ")) }
    }

    /// A click's value, as bind.js `clickOf`.
    fn click(&mut self, c: &Click) -> String {
        let mut fs = Vec::new();
        if !c.set.is_empty() {
            let sets: Vec<String> = c.set.iter().map(|s| {
                let v = self.ex(&s.value);
                match &s.key {
                    None => format!("{{ state: {}, value: {v} }}", js_str(&s.state)),
                    Some(k) => {
                        let was = if self.states.contains(&s.state) && !self.in_fn { format!("S[{}]", js_str(&s.state)) } else { "undefined".into() };
                        let k = self.ex(k);
                        format!("{{ state: {}, value: keyOf_({was}, {k}, {v}) }}", js_str(&s.state))
                    }
                }
            }).collect();
            fs.push(format!("set: [{}]", sets.join(", ")));
        }
        match &c.then {
            Some(Action::Send(x)) => {
                let x = self.ex(x);
                fs.push(format!("send: display({x})"));
            }
            Some(Action::Run { action, args, .. }) => {
                let xs: Vec<String> = args.iter().map(|a| format!("display({})", self.ex(a))).collect();
                fs.push(format!("run: {{ action: {}, args: [{}] }}", js_str(action), xs.join(", ")));
            }
            None => {}
        }
        if c.expand {
            fs.push("expand: true".into());
        }
        if let Some(x) = &c.copy {
            let x = self.ex(x);
            fs.push(format!("copy: display({x})"));
        }
        let o = format!("{{ {} }}", fs.join(", "));
        match &c.when {
            Some(w) => {
                let w = self.ex(w);
                format!("(truthy({w}) ? {o} : {{}})")
            }
            None => format!("({o})"),
        }
    }

    /// A click with names given for it (`at`, `link`, `dragged`, `place`).
    fn click_with(&mut self, c: &Click, names: &[(&str, &str)]) -> String {
        let m = self.scope.len();
        for (n, v) in names {
            self.scope.push((n.to_string(), Local::Var(v.to_string())));
        }
        let out = self.click(c);
        self.scope.truncate(m);
        out
    }

    fn id_expr(&self, kind: &str, e: &Elem) -> String {
        if self.loops.is_empty() {
            return js_str(&format!("{kind}@{}", e.at.line));
        }
        format!("`{kind}@{}{}`", e.at.line, self.loops.iter().map(|l| format!("#${{{l}}}")).collect::<String>())
    }

    /// A block's elements into `out`: a `let` in it holds for the rest of the block.
    fn block(&mut self, es: &[Elem], out: &str, code: &mut String) {
        let m = self.scope.len();
        for e in es {
            self.elem(e, out, code);
        }
        self.scope.truncate(m);
    }

    fn elem(&mut self, e: &Elem, out: &str, code: &mut String) {
        // a canvas outside loops: its node kept from the last bind while what it reads holds (a
        // `tick 1` caption over 3,000 shapes does not bind them again)
        if matches!(e.kind, Kind::Canvas) && self.loops.is_empty() && !self.keeping {
            let mut names = BTreeSet::new();
            reads(std::slice::from_ref(e), &mut names);
            if let Some((z, _)) = &e.props.zoom {
                names.insert(z.clone());
            }
            let never = names.iter().any(|n| n == "now" || n == "fps") || elem_reads_env(e);
            let deps: Vec<String> = names.iter().map(|n| if n == "\0data" { "D".to_string() } else { self.name(n) }).collect();
            let k = self.id("k");
            self.module.push_str(&format!("const {k} = {{}};\n"));
            let t = self.id("t");
            let mut inner = String::new();
            self.keeping = true;
            self.elem(e, &t, &mut inner);
            self.keeping = false;
            let deps = if never { "null".into() } else { format!("[{}]", deps.join(", ")) };
            code.push_str(&format!("  {out}.push(...keep_({k}, {deps}, E, () => {{\n  const {t} = [];\n{inner}  return {t};\n  }}));\n"));
            return;
        }
        let p = &e.props;
        match &e.kind {
            Kind::Use(_) => return,
            Kind::Let { name, value } => {
                let g = self.id("g");
                let v = self.ex(value);
                code.push_str(&format!("  let {g}v, {g}d = false;\n  const {g} = () => ({g}d ? {g}v : (({g}d = true), ({g}v = {v} ?? null)));\n"));
                self.scope.push((name.clone(), Local::Let(g)));
                return;
            }
            Kind::For { var, index, list } => {
                let (l, i, st, v) = (self.id("l"), self.id("i"), self.id("s"), self.id("v"));
                let lx = self.ex(list);
                code.push_str(&format!("  {{\n  const {l} = lst({lx}), {st} = {out}.length;\n  for (let {i} = 0; {i} < {l}.length; {i}++) {{\n  const {v} = {l}[{i}];\n"));
                let m = self.scope.len();
                self.scope.push((var.clone(), Local::Var(v)));
                if let Some(ix) = index {
                    self.scope.push((ix.clone(), Local::Var(i.clone())));
                }
                self.loops.push(i);
                self.block(&e.kids, out, code);
                self.loops.pop();
                self.scope.truncate(m);
                code.push_str(&format!("  }}\n  finishBars({out}.slice({st}));\n  }}\n"));
                return;
            }
            Kind::If { cond, otherwise } => {
                let c = self.ex(cond);
                code.push_str(&format!("  if (truthy({c})) {{\n"));
                self.block(&e.kids, out, code);
                code.push_str("  } else {\n");
                self.block(otherwise, out, code);
                code.push_str("  }\n");
                return;
            }
            Kind::At { time, click } => {
                let (t, c) = (self.ex(time), self.click(click));
                let a = self.id("a");
                code.push_str(&format!("  {{ const {a} = asNum({t}); if (Number.isFinite({a})) T.push({{ at: {a}, ...{c} }}); }}\n"));
                return;
            }
            Kind::When { cond, click } => {
                let (x, c) = (self.ex(cond), self.click(click));
                code.push_str(&format!("  if (truthy({x})) W.push({{ id: {}, ...{c} }});\n", js_str(&format!("when@{}:{}", e.at.line, e.at.col))));
                return;
            }
            Kind::Key { name, label, click } => {
                // the selected rows (`as sel`); a key that reads one while none is selected does
                // nothing
                let m = self.scope.len();
                let mut missing = Vec::new();
                for s in self.sels.clone() {
                    if crate::syntax::click_mentions(click, &s) {
                        missing.push(format!("sel_{} === undefined", ident(&s)));
                    }
                    self.scope.push((s.clone(), Local::Var(format!("sel_{}?.item", ident(&s)))));
                }
                let c = self.click(click);
                self.scope.truncate(m);
                let k = self.id("k");
                let lab = label.as_ref().map(|l| format!(", label: {}", js_str(l))).unwrap_or_default();
                let cond = if missing.is_empty() { String::new() } else { format!("if (!({})) ", missing.join(" || ")) };
                code.push_str(&format!("  if (!K.some((x) => x.key === {nm})) {{ const {k} = {{ key: {nm}{lab} }}; {cond}Object.assign({k}, {c}); K.push({k}); }}\n", nm = js_str(name)));
                return;
            }
            Kind::List { .. } => {
                let l = self.list(e, code);
                code.push_str(&format!("  {out}.push({l});\n"));
                return;
            }
            _ => {}
        }
        let n = self.id("n");
        let kind = e.kind.name();
        let num = |g: &mut Gen, x: &Option<Expr>| x.as_ref().map(|x| format!("asNum({})", g.ex(x)));
        let wrap = |g: &mut Gen| -> Option<String> {
            if !p.wrap {
                return None;
            }
            Some(match &p.wrap_if {
                None => "true".into(),
                Some(w) => format!("({} === true)", g.ex(w)),
            })
        };
        match &e.kind {
            Kind::Text(x) => {
                let x = self.ex(x);
                code.push_str(&format!("  const {n} = {{ k: \"text\", text: display({x}) }};\n"));
                if let Some(w) = wrap(self) {
                    code.push_str(&format!("  if ({w}) {n}.wrap = true;\n"));
                    if let Some(l) = num(self, &p.wrap_lines) {
                        let m = self.id("m");
                        code.push_str(&format!("  if ({n}.wrap) {{ const {m} = {l}; {n}.lines = Math.trunc({m} >= 1 ? {m} : 1); }}\n"));
                    }
                }
                if let Some(c) = &p.code {
                    let c = self.ex(c);
                    let r = self.id("r");
                    code.push_str(&format!("  {{ const {r} = highlight({n}.text, display({c})); if ({r}) {n}.runs = {r}; }}\n"));
                } else if p.md.written() {
                    let on = match p.md.cond() {
                        Some(c) => format!("truthy({})", self.ex(c)),
                        None => "true".into(),
                    };
                    let (r, rr) = (self.id("r"), self.id("q"));
                    let link = if p.link.is_empty() { String::new() } else {
                        let c = self.click_with(&p.link, &[("link", &format!("{rr}.link"))]);
                        format!("  for (const {rr} of {r}) {{ if ({rr}.link == null) continue; Object.assign({rr}, {c}); }}\n")
                    };
                    code.push_str(&format!("  if ({on}) {{\n  const {r} = mdRuns({n}.text);\n{link}  {n}.text = {r}.map((x) => x.text).join(\"\");\n  {n}.runs = {r};\n  }}\n"));
                }
            }
            Kind::Image(x) => {
                let x = self.ex(x);
                code.push_str(&format!("  const {n} = {{ k: \"image\", path: display({x}) }};\n"));
                if p.pan {
                    code.push_str(&format!("  {n}.pan = true;\n"));
                }
                if let Some((z, _)) = &p.zoom {
                    code.push_str(&format!("  {n}.zoom = {{ state: {s}, value: asNum(S[{s}]) }};\n", s = js_str(z)));
                }
                if let Some((a, b)) = &p.pixels {
                    let (a, b) = (self.ex(a), self.ex(b));
                    let (pw, ph) = (self.id("w"), self.id("h"));
                    code.push_str(&format!("  {{ const {pw} = asNum({a}), {ph} = asNum({b}); if ({pw} > 0 && {ph} > 0) {n}.pixels = [{pw}, {ph}]; }}\n"));
                }
                if !p.link.is_empty() {
                    let c = self.click(&p.link);
                    code.push_str(&format!("  Object.assign({n}, {c});\n"));
                }
            }
            Kind::Row | Kind::Column | Kind::Stack => {
                match &e.kind {
                    Kind::Stack => code.push_str(&format!("  const {n} = {{ k: \"stack\" }};\n")),
                    _ => {
                        let gap = num(self, &p.gap).unwrap_or(if kind == "row" { "8".into() } else { "4".into() });
                        code.push_str(&format!("  const {n} = {{ k: \"{kind}\", gap: {gap} }};\n"));
                        if kind == "row" {
                            if let Some(w) = wrap(self) {
                                code.push_str(&format!("  if ({w}) {n}.wrap = true;\n"));
                            }
                        }
                    }
                }
                if !p.link.is_empty() {
                    let c = self.click(&p.link);
                    code.push_str(&format!("  Object.assign({n}, {c});\n"));
                }
            }
            Kind::Popover { open, click } => {
                let o = self.ex(open);
                code.push_str(&format!("  const {n} = {{ k: \"popover\", open: truthy({o}) }};\n"));
                if !click.is_empty() {
                    let c = self.click(click);
                    code.push_str(&format!("  Object.assign({n}, {c});\n"));
                }
            }
            Kind::Bar(x, _) => {
                let x = self.ex(x);
                let max = num(self, &p.max).unwrap_or("NaN".into());
                code.push_str(&format!("  const {n} = {{ k: \"bar\", value: asNum({x}), max: {max} }};\n"));
                if let Some(l) = num(self, &p.limit) {
                    code.push_str(&format!("  {n}.limit = {l};\n"));
                }
            }
            Kind::Chart { line, values } => {
                let v = self.ex(values);
                let vs = self.id("v");
                let max = num(self, &p.max).unwrap_or(format!("fold({vs}, 0, Math.max)"));
                code.push_str(&format!("  const {vs} = lst({v}).map(asNum);\n  const {n} = {{ k: \"chart\", line: {line}, values: {vs}, max: {max} }};\n"));
            }
            Kind::Button { label, click } => {
                let l = self.ex(label);
                let c = self.click(click);
                let sel = match &p.selected {
                    Some(s) => format!("truthy({})", self.ex(s)),
                    None => "false".into(),
                };
                code.push_str(&format!("  const {n} = {{ k: \"button\", label: display({l}), ...{c}, selected: {sel} }};\n"));
            }
            Kind::Chip(x) => {
                let x = self.ex(x);
                code.push_str(&format!("  const {n} = {{ k: \"chip\", label: display({x}) }};\n"));
                if let Some(i) = &p.icon {
                    let i = self.ex(i);
                    let ic = self.id("c");
                    code.push_str(&format!("  {{ const {ic} = display({i}); if ({ic}) {n}.icon = {ic}; }}\n"));
                }
            }
            Kind::Icon(x) => {
                let x = self.ex(x);
                code.push_str(&format!("  const {n} = {{ k: \"icon\", icon: display({x}) }};\n"));
            }
            Kind::Dot => code.push_str(&format!("  const {n} = {{ k: \"dot\" }};\n")),
            Kind::Input { placeholder, state, enter, lines, .. } => {
                let ph = self.ex(placeholder);
                let s = js_str(state);
                code.push_str(&format!("  const {n} = {{ k: \"input\", placeholder: display({ph}), state: {s}, value: display(S[{s}] ?? \"\") }};\n"));
                if let Some(l) = lines {
                    code.push_str(&format!("  {n}.lines = {};\n", js_num(*l)));
                }
                if !enter.is_empty() {
                    let c = self.click(enter);
                    code.push_str(&format!("  {n}.enter = {c};\n"));
                }
            }
            Kind::Canvas => {
                code.push_str(&format!("  const {n} = {{ k: \"canvas\" }};\n"));
                if p.pan {
                    code.push_str(&format!("  {n}.pan = true;\n"));
                }
                if let Some((z, _)) = &p.zoom {
                    code.push_str(&format!("  {n}.zoom = {{ state: {s}, value: asNum(S[{s}]) }};\n", s = js_str(z)));
                }
                if let Some(m) = num(self, &p.max) {
                    code.push_str(&format!("  {n}.zoomMax = {m};\n"));
                    if p.max_world {
                        code.push_str(&format!("  {n}.zoomWorld = true;\n"));
                    }
                }
                if let Some((v, _)) = &p.view {
                    code.push_str(&format!("  {n}.view = {{ state: {} }};\n", js_str(v)));
                }
                if p.in_row {
                    code.push_str(&format!("  {n}.row = true;\n"));
                }
            }
            Kind::Diff { args } => {
                code.push_str(&format!("  const {n} = {{ k: \"diff\" }};\n"));
                for name in crate::syntax::DIFF_ATTRS {
                    let Some((_, x)) = args.iter().find(|a| a.0 == name) else { continue };
                    let x = self.ex(x);
                    let v = match name {
                        "files" => format!("lst({x})"),
                        "side" | "wrap" | "all" => format!("truthy({x})"),
                        _ => format!("display({x})"),
                    };
                    code.push_str(&format!("  {n}.{name} = {v};\n"));
                }
            }
            Kind::Shape { shape, args, click } => {
                let vs: Vec<String> = args.iter().map(|a| self.ex(a)).collect();
                let through = *shape == "line" && args.len() == 1;
                let names: &[&str] = if through { &[] } else {
                    match *shape {
                        "rect" => &["x", "y", "w", "h"],
                        "circle" => &["x", "y", "r"],
                        "line" => &["x1", "y1", "x2", "y2"],
                        "label" => &["x", "y"],
                        "picture" => &["", "x", "y", "w", "h"],
                        _ => &[],
                    }
                };
                let mut f = vec![format!("k: {}", js_str(shape))];
                if *shape == "picture" {
                    f.push(format!("path: display({})", vs.first().cloned().unwrap_or("undefined".into())));
                }
                for (i, k) in names.iter().enumerate() {
                    if !k.is_empty() {
                        f.push(format!("{k}: asNum({})", vs.get(i).cloned().unwrap_or("undefined".into())));
                    }
                }
                if *shape == "path" {
                    f.push(format!("d: pathCommands(display({}))", vs.first().cloned().unwrap_or("undefined".into())));
                }
                if *shape == "poly" || through {
                    f.push(format!("points: points_({})", vs.first().cloned().unwrap_or("undefined".into())));
                }
                if *shape == "label" {
                    f.push(format!("text: display({})", vs.get(2).cloned().unwrap_or("undefined".into())));
                }
                code.push_str(&format!("  const {n} = {{ {} }};\n", f.join(", ")));
                if *shape == "rect" {
                    if let Some(r) = num(self, &p.round) {
                        code.push_str(&format!("  {n}.round = {r};\n"));
                    }
                }
                if let Some(w) = num(self, &p.width) {
                    code.push_str(&format!("  {n}.stroke = {w};\n"));
                }
                if !click.is_empty() {
                    let c = self.click(click);
                    code.push_str(&format!("  Object.assign({n}, {c});\n"));
                }
            }
            Kind::Toggle { state, label, .. } => {
                let l = self.ex(label);
                let s = js_str(state);
                let on = self.id("o");
                code.push_str(&format!("  const {on} = truthy(S[{s}]);\n  const {n} = {{ k: \"toggle\", label: display({l}), on: {on}, set: {{ state: {s}, value: !{on} }} }};\n"));
            }
            _ => return,
        }
        code.push_str(&format!("  {n}.id = {};\n", self.id_expr(kind, e)));
        self.tail(e, &n, code);
        if !e.kids.is_empty() {
            let ks = self.id("o");
            code.push_str(&format!("  {{\n  const {ks} = [];\n"));
            let m = self.scope.len();
            if matches!(e.kind, Kind::Popover { .. }) {
                // a closed popover: only what it hangs from
                self.elem(&e.kids[0], &ks, code);
                code.push_str(&format!("  if ({n}.open) {{\n"));
                for k in &e.kids[1..] {
                    self.elem(k, &ks, code);
                }
                code.push_str("  }\n");
            } else {
                for k in &e.kids {
                    self.elem(k, &ks, code);
                }
            }
            self.scope.truncate(m);
            code.push_str(&format!("  if ({ks}.length) {n}.kids = {ks};\n  }}\n"));
        }
        code.push_str(&format!("  captionWidth({n});\n  {out}.push({n});\n"));
    }

    /// What every drawn element has after its kind's own: hover, the pointer, a drawing, a bar's
    /// seek, its behavioural words, its size, its CSS.
    fn tail(&mut self, e: &Elem, n: &str, code: &mut String) {
        let p = &e.props;
        if !p.hover.is_empty() {
            if p.hover.iter().any(|h| crate::syntax::mentions_name(&h.2, "at")) {
                let states: Vec<String> = p.hover.iter().map(|h| js_str(&h.0)).collect();
                code.push_str(&format!("  {n}.point = [{}];\n", states.join(", ")));
                let pt = self.id("p");
                let at = format!("{{ x: {pt}.x, y: {pt}.y }}");
                let m = self.scope.len();
                self.scope.push(("at".into(), Local::Var(format!("({at})"))));
                let sets: Vec<String> = p.hover.iter().map(|h| format!("{{ state: {}, value: {} ?? null }}", js_str(&h.0), self.ex(&h.2))).collect();
                self.scope.truncate(m);
                code.push_str(&format!("  {{ const {pt} = E.point; if ({pt} && {pt}.id === {n}.id) {n}.pointed = {{ set: [{}] }}; }}\n", sets.join(", ")));
            } else {
                let v = self.ex(&p.hover[0].2);
                code.push_str(&format!("  {n}.hover = {{ state: {}, value: {v} ?? null }};\n", js_str(&p.hover[0].0)));
            }
        }
        if matches!(e.kind, Kind::Canvas) && !p.draw.is_empty() {
            let d = self.id("d");
            let c = self.click_with(&p.draw, &[("at", &format!("{d}.points"))]);
            code.push_str(&format!("  {n}.draws = true;\n  {{ const {d} = E.drawn; if ({d} && {d}.id === {n}.id) {n}.drawn = {c}; }}\n"));
        }
        if let Kind::Bar(_, c) = &e.kind {
            if !c.is_empty() {
                let s = self.id("s");
                let c = self.click_with(c, &[("at", &format!("{s}.at"))]);
                code.push_str(&format!("  {n}.seek = true;\n  {{ const {s} = E.seek; if ({s} && {s}.id === {n}.id) {n}.sought = {c}; }}\n"));
            }
        }
        for (name, w) in [("scrolls", &p.scrolls), ("hollow", &p.hollow), ("rail", &p.rail), ("fixed", &p.fixed), ("center", &p.center), ("arrow", &p.arrow), ("primary", &p.primary)] {
            match w {
                Word::No => {}
                Word::Yes => code.push_str(&format!("  {n}.{name} = true;\n")),
                Word::If(c) => {
                    let c = self.ex(c);
                    code.push_str(&format!("  if (truthy({c})) {n}.{name} = true;\n"));
                }
            }
        }
        let shape = matches!(e.kind, Kind::Shape { .. });
        if !shape {
            if let Some(w) = &p.width {
                let w = self.ex(w);
                code.push_str(&format!("  {n}.w = asNum({w});\n"));
            }
        }
        if let Some(h) = &p.height {
            let h = self.ex(h);
            code.push_str(&format!("  {n}.h = asNum({h});\n"));
        }
        self.css(&p.css, n, code);
        if matches!(e.kind, Kind::Bar(..)) {
            code.push_str(&format!("  if (Number.isNaN({n}.max)) {n}.autoMax = {};\n", js_str(&format!("{}:{}", e.at.line, e.at.col))));
        }
    }

    fn css(&mut self, css: &[crate::syntax::Attr], n: &str, code: &mut String) {
        for a in css {
            let v = self.ex(&a.value);
            code.push_str(&format!("  css1({n}, {}, {v});\n", js_str(&a.name)));
        }
    }

    /// The keys' selected rows (bind.js `selectedRows`): each `list … as sel` outside loops, the
    /// first row whose `selected` holds; under an `if` that reads only states, data and the
    /// widget's own lets, only in the branch shown.
    fn sel_walk(&mut self, es: &[Elem], inside: bool, root_lets: &[String], code: &mut String) {
        for e in es {
            if let Kind::If { cond, otherwise } = &e.kind {
                let mut names = Vec::new();
                crate::syntax::free_names(cond, &mut names);
                if !inside && names.iter().all(|n| self.states.contains(n) || root_lets.contains(n)) {
                    let c = self.ex(cond);
                    code.push_str(&format!("  if (truthy({c})) {{\n"));
                    self.sel_walk(&e.kids, false, root_lets, code);
                    code.push_str("  } else {\n");
                    self.sel_walk(otherwise, false, root_lets, code);
                    code.push_str("  }\n");
                    continue;
                }
            }
            if let Kind::List { var, index, list, sel: Some(s), .. } = &e.kind {
                if !inside {
                    if let Some(selx) = &e.props.selected {
                        let (l, i) = (self.id("l"), self.id("i"));
                        let lx = self.ex(list);
                        let m = self.scope.len();
                        self.scope.push((var.clone(), Local::Var(format!("{l}[{i}]"))));
                        if let Some(ix) = index {
                            self.scope.push((ix.clone(), Local::Var(i.clone())));
                        }
                        let sx = self.ex(selx);
                        self.scope.truncate(m);
                        code.push_str(&format!("  {{ const {l} = lst({lx}); for (let {i} = 0; {i} < {l}.length; {i}++) if (truthy({sx})) {{ sel_{} = {{ item: {l}[{i}] }}; break; }} }}\n", ident(s)));
                    }
                }
            }
            let deeper = inside || matches!(e.kind, Kind::For { .. } | Kind::List { .. });
            self.sel_walk(&e.kids, deeper, root_lets, code);
            self.sel_walk(else_of(e), deeper, root_lets, code);
        }
    }

    /// A list: its rows bound when first asked for (rt.js `listOf`), each a closure over the
    /// names around it.
    fn list(&mut self, e: &Elem, code: &mut String) -> String {
        let Kind::List { var, index, list, click, moves, drag, drop, .. } = &e.kind else { unreachable!() };
        let p = &e.props;
        let (items, i, it) = (self.id("L"), self.id("i"), self.id("v"));
        let lx = self.ex(list);
        code.push_str(&format!("  const {items} = lst({lx});\n"));
        // the row's scope: its item and index, one loop more
        let m = self.scope.len();
        self.scope.push((var.clone(), Local::Var(it.clone())));
        if let Some(ix) = index {
            self.scope.push((ix.clone(), Local::Var(i.clone())));
        }
        self.loops.push(i.clone());
        let row_click = self.click(click);
        let move_click = if moves.is_empty() { row_click.clone() } else { self.click(moves) };
        let selected = p.selected.as_ref().map(|s| format!("truthy({})", self.ex(s))).unwrap_or("false".into());
        let mut row = format!("  const r = {{ id: {}, k: \"item\", ...{row_click}, selected: {selected} }};\n", self.id_expr("item", e));
        if !moves.is_empty() {
            row.push_str(&format!("  r.move = {move_click};\n"));
        }
        if let Some((s, _, x)) = p.hover.first() {
            let v = self.ex(x);
            row.push_str(&format!("  r.hover = {{ state: {}, value: {v} ?? null }};\n", js_str(s)));
        }
        if let Some(d) = drag {
            let d = self.ex(d);
            row.push_str(&format!("  r.drag = {d} ?? null;\n"));
        }
        let ks = self.id("o");
        let mut kids = String::new();
        self.block(&e.kids, &ks, &mut kids);
        row.push_str(&format!("  const {ks} = [];\n{kids}  if ({ks}.length) r.kids = {ks};\n  return r;\n"));
        let sel_fn = p.selected.as_ref().map(|s| {
            let s = self.ex(s);
            format!("({it}, {i}) => truthy({s})")
        });
        self.loops.pop();
        self.scope.truncate(m);
        // what the row reads from around it: a kept row is used again while these hold
        let own = row_names(var, index, &e.kids);
        let mut names = BTreeSet::new();
        let mut tmpl = e.clone();
        tmpl.props.behind.clear();
        reads(std::slice::from_ref(&tmpl), &mut names);
        let deps_of = |g: &mut Gen, names: &BTreeSet<String>| {
            let mut deps = Vec::new();
            let mut never = false;
            for n in names {
                if own.contains(n) {
                    continue;
                }
                match n.as_str() {
                    "\0data" => deps.push("D".to_string()),
                    "now" | "fps" => never = true,
                    _ => deps.push(g.name(n)),
                }
            }
            if never { "null".to_string() } else { format!("() => [{}]", deps.join(", ")) }
        };
        let deps = deps_of(self, &names);
        // what its size can depend on: a kept row's height is used again while these hold
        // (a diff's lines, made accent by the hunk shown, are not measured again on each Tab)
        let mut layout_names = BTreeSet::new();
        // (its rows only: the list's own items and `scroll-to` read what does not size a row)
        reads_of(&e.kids, true, &mut layout_names);
        let hdeps = deps_of(self, &layout_names);
        let fixed = |g: &mut Gen, c: &Expr| -> Option<String> {
            let mut ns = Vec::new();
            crate::syntax::free_names(c, &mut ns);
            if ns.iter().any(|x| own.contains(x)) { None } else { Some(format!("truthy({})", g.ex(c))) }
        };
        let has_wrap = self.has_wrap_text(&e.kids, &fixed);
        let varies = self.varies_rows(&e.kids, &fixed, true);
        // the `if`s down a row that alone change its height: one row measured per way they go
        let lets: BTreeSet<String> = {
            let mut out = BTreeSet::new();
            fn walk(es: &[Elem], out: &mut BTreeSet<String>) {
                for x in es {
                    if let Kind::Let { name, .. } = &x.kind {
                        out.insert(name.clone());
                    }
                    walk(&x.kids, out);
                    walk(else_of(x), out);
                }
            }
            walk(&e.kids, &mut out);
            out
        };
        let conds = {
            let m = self.scope.len();
            self.scope.push((var.clone(), Local::Var(it.clone())));
            if let Some(ix) = index {
                self.scope.push((ix.clone(), Local::Var(i.clone())));
            }
            let c = self.varying_conds(&e.kids, &fixed, true, &lets, &it, &i);
            self.scope.truncate(m);
            c
        };
        // whether rows wrap, known without binding any: each wrapped text's `wrap if` reads
        // nothing of the row
        let free = row_free_wraps(&e.kids, &own);
        let wraps_free = match free {
            Some(cs) => {
                let xs: Vec<String> = cs.iter().map(|c| format!("({} === true)", self.ex(c))).collect();
                format!("() => {}", if xs.is_empty() { "false".into() } else { xs.join(" || ") })
            }
            None => "null".into(),
        };
        let mut extra = String::new();
        let mut set = |k: &str, v: String| extra.push_str(&format!("  {k}: {v},\n"));
        if let Some(h) = &p.height {
            set("h", format!("asNum({})", self.ex(h)));
        }
        if let Some(a) = &p.at {
            set("at", format!("asNum({})", self.ex(a)));
        }
        if let Some(s) = &p.scroll {
            set("scroll", format!("asNum({})", self.ex(s)));
        }
        if let Some(f) = &p.scroll_from {
            set("scrollFrom", format!("asNum({})", self.ex(f)));
        }
        if let Some((s, _)) = &p.scroll_pan {
            set("panState", format!("{{ state: {q}, value: asNum(S[{q}] ?? 0) }}", q = js_str(s)));
        }
        if p.follow {
            set("follow", "true".into());
        }
        if let Some((s, _)) = &p.end {
            set("end", format!("{{ state: {q}, on: truthy(S[{q}]) }}", q = js_str(s)));
        }
        if !p.seen.is_empty() {
            let each: Vec<String> = p.seen.iter().map(|(f, s, _)| format!("{f}: {{ state: {q}, value: asNum(S[{q}] ?? 0) }}", q = js_str(s))).collect();
            set("seen", format!("{{ {} }}", each.join(", ")));
        }
        let lid = self.id_expr("list", e);
        let dropped = if drop.is_empty() { "null".into() } else {
            let d = self.id("d");
            let c = self.click_with(drop, &[("dragged", &format!("{d}.dragged")), ("place", &format!("{d}.place"))]);
            format!("({d}) => {c}")
        };
        let mut behind = String::new();
        if !p.behind.is_empty() {
            let b = self.id("b");
            behind.push_str(&format!("  const {b} = [];\n"));
            let mut bcode = String::new();
            for x in &p.behind {
                self.elem(x, &b, &mut bcode);
            }
            behind.push_str(&bcode);
            set("behind", b);
        }
        let css = if p.css.is_empty() { "null".into() } else {
            let mut c = String::new();
            let lnode = self.id("n");
            self.css(&p.css, &lnode, &mut c);
            format!("({lnode}) => {{\n{c}  }}")
        };
        code.push_str(&behind);
        let key = if self.loops.is_empty() { js_str(&format!("{}:{}:", e.at.line, e.at.col)) } else { format!("`{}:{}:{}`", e.at.line, e.at.col, self.loops.iter().map(|l| format!("${{{l}}}")).collect::<Vec<_>>().join(",")) };
        let row_id = if self.loops.is_empty() { js_str(&format!("item@{}", e.at.line)) } else { format!("`item@{}{}`", e.at.line, self.loops.iter().map(|l| format!("#${{{l}}}")).collect::<String>()) };
        format!(
            "listOf({{\n  id: {lid}, items: {items}, key: {key}, cache, E, rowId: {row_id},\n  eager: {eager}, clicked: {clicked},\n  row: ({it}, {i}) => {{\n{row}  }},\n  click: ({it}, {i}) => {row_click_fn},\n  move: ({it}, {i}) => {move_click},\n  sel: {sel},\n  deps: {deps}, hdeps: {hdeps},\n  hasWrap: {has_wrap}, varies: {varies}, wrapsFree: {wraps_free}, conds: () => {conds},\n  drop: {drop}, dropped: {dropped}, css: {css},\n{extra}  }})",
            eager = has_auto_bar(&e.kids),
            clicked = !click.is_empty(),
            row_click_fn = { let m = self.scope.len(); self.scope.push((var.clone(), Local::Var(it.clone()))); if let Some(ix) = index { self.scope.push((ix.clone(), Local::Var(i.clone()))); } let c = self.click(click); self.scope.truncate(m); c },
            sel = sel_fn.unwrap_or("null".into()),
            deps = deps,
            hdeps = hdeps,
            drop = !drop.is_empty(),
        )
    }

    /// bind.js `hasWrapText`, as an expression worked out when the list is bound.
    fn has_wrap_text(&mut self, es: &[Elem], fixed: &dyn Fn(&mut Gen, &Expr) -> Option<String>) -> String {
        let mut any = Vec::new();
        for e in es {
            if let Kind::If { cond, otherwise } = &e.kind {
                if let Some(c) = fixed(self, cond) {
                    let (t, o) = (self.has_wrap_text(&e.kids, fixed), self.has_wrap_text(otherwise, fixed));
                    any.push(format!("({c} ? {t} : {o})"));
                    continue;
                }
            }
            if matches!(e.kind, Kind::Text(_)) && e.props.wrap {
                // (its `wrap if` known for the list: false, one line)
                match e.props.wrap_if.as_ref().and_then(|w| fixed(self, w)) {
                    Some(c) => any.push(format!("({c})")),
                    None => return "true".into(),
                }
                continue;
            }
            if matches!(e.kind, Kind::Canvas) && e.props.in_row && fills(e) {
                return "true".into();
            }
            let (k, o) = (self.has_wrap_text(&e.kids, fixed), self.has_wrap_text(else_of(e), fixed));
            any.push(k);
            any.push(o);
        }
        let any: Vec<String> = any.into_iter().filter(|x| x != "false").collect();
        if any.iter().any(|x| x == "true") {
            return "true".into();
        }
        if any.is_empty() { "false".into() } else { format!("({})", any.join(" || ")) }
    }

    /// bind.js `varyingConds`: the conditions (`(item, i) => bool`) of the `if`s down a row that
    /// change its height, when only they do; else null. An expression worked out when the list
    /// is bound.
    fn varying_conds(&mut self, es: &[Elem], fixed: &dyn Fn(&mut Gen, &Expr) -> Option<String>, vertical: bool, lets: &BTreeSet<String>, it: &str, i: &str) -> String {
        let mut parts = Vec::new();
        for e in es {
            if let Kind::If { cond, otherwise } = &e.kind {
                if let Some(c) = fixed(self, cond) {
                    let (t, o) = (self.varying_conds(&e.kids, fixed, vertical, lets, it, i), self.varying_conds(otherwise, fixed, vertical, lets, it, i));
                    parts.push(format!("({c} ? {t} : {o})"));
                    continue;
                }
                // (in a column or a row: a branch may hold a chip, taller than a line of text)
                let mut ns = Vec::new();
                crate::syntax::free_names(cond, &mut ns);
                if ns.iter().any(|n| lets.contains(n)) {
                    return "null".into();
                }
                // the `if`s in each branch too (an `else if` chain), so a row is known by the
                // way each goes; a branch whose height its row alone makes is deep
                let (t, o) = (self.varying_conds(&e.kids, fixed, vertical, lets, it, i), self.varying_conds(otherwise, fixed, vertical, lets, it, i));
                let (wt, wo) = (self.has_wrap_text(&e.kids, fixed), self.has_wrap_text(otherwise, fixed));
                let c = self.ex(cond);
                parts.push(format!("[((t, o) => ({{ cond: ({it}, {i}) => truthy({c}), deepThen: t === null || {wt}, deepElse: o === null || {wo}, then: t ?? [], else: o ?? [] }}))({t}, {o})]"));
                continue;
            }
            if matches!(e.kind, Kind::Text(_)) && e.props.wrap {
                match e.props.wrap_if.as_ref().and_then(|w| fixed(self, w)) {
                    Some(c) => parts.push(format!("({c} ? null : [])")),
                    None => return "null".into(),
                }
            }
            if matches!(e.kind, Kind::For { .. }) && vertical {
                return "null".into();
            }
            if let Some(h) = &e.props.height {
                if fixed(self, h).is_none() {
                    return "null".into();
                }
            }
            let v = match e.kind {
                Kind::Row => false,
                Kind::Column | Kind::Stack => true,
                _ => vertical,
            };
            parts.push(self.varying_conds(&e.kids, fixed, v, lets, it, i));
            parts.push(self.varying_conds(else_of(e), fixed, v, lets, it, i));
        }
        let parts: Vec<String> = parts.into_iter().filter(|p| p != "[]").collect();
        if parts.iter().any(|p| p == "null") {
            return "null".into();
        }
        if parts.is_empty() { "[]".into() } else { format!("conds_({})", parts.join(", ")) }
    }

    /// bind.js `variesRows`.
    fn varies_rows(&mut self, es: &[Elem], fixed: &dyn Fn(&mut Gen, &Expr) -> Option<String>, vertical: bool) -> String {
        let mut any = Vec::new();
        for e in es {
            if let Kind::If { cond, otherwise } = &e.kind {
                if let Some(c) = fixed(self, cond) {
                    let (t, o) = (self.varies_rows(&e.kids, fixed, vertical), self.varies_rows(otherwise, fixed, vertical));
                    any.push(format!("({c} ? {t} : {o})"));
                    continue;
                }
                if vertical || taller_than_text(&e.kids) || taller_than_text(otherwise) {
                    return "true".into();
                }
            }
            if matches!(e.kind, Kind::For { .. }) && (vertical || taller_than_text(&e.kids)) {
                return "true".into();
            }
            if let Some(h) = &e.props.height {
                if !matches!(h.kind, ExprKind::Num(_)) && fixed(self, h).is_none() {
                    return "true".into();
                }
            }
            let v = match e.kind {
                Kind::Row => false,
                Kind::Column | Kind::Stack => true,
                _ => vertical,
            };
            let (k, o) = (self.varies_rows(&e.kids, fixed, v), self.varies_rows(else_of(e), fixed, v));
            any.push(k);
            any.push(o);
        }
        let any: Vec<String> = any.into_iter().filter(|x| x != "false").collect();
        if any.iter().any(|x| x == "true") {
            return "true".into();
        }
        if any.is_empty() { "false".into() } else { format!("({})", any.join(" || ")) }
    }
}

/// bind.js `rowFreeWraps`: the `wrap if` conditions of a template's wrapped texts, when none reads
/// the row; else None.
fn row_free_wraps<'a>(es: &'a [Elem], names: &BTreeSet<String>) -> Option<Vec<&'a Expr>> {
    let mut out = Vec::new();
    fn walk<'a>(es: &'a [Elem], names: &BTreeSet<String>, out: &mut Vec<&'a Expr>) -> bool {
        for k in es {
            if matches!(k.kind, Kind::Canvas) && k.props.in_row && fills(k) {
                return false;
            }
            if matches!(k.kind, Kind::Text(_)) && k.props.wrap {
                match &k.props.wrap_if {
                    Some(c) if !js_mentions(c, &|n| names.contains(n)) => out.push(c),
                    _ => return false,
                }
            }
            if !walk(&k.kids, names, out) || !walk(else_of(k), names, out) {
                return false;
            }
        }
        true
    }
    walk(es, names, &mut out).then_some(out)
}
