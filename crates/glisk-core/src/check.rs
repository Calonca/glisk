//! Checking a widget: every name is known, every value fits where it is used, and the form of
//! the data is inferred from those uses. The result (the widget plus its data's form) is the IR.

use crate::json::Value;
use crate::syntax::{mentions_name, Action, BinOp, Click, Diag, Elem, Expr, ExprKind, Kind, Props, Span, TextPart, Widget};
use std::collections::BTreeMap;

/// What a place in the data holds, as far as the widget's uses tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum K {
    /// Used only where anything goes.
    Unknown,
    /// Shown as text: a number, text or true/false all do.
    Scalar,
    Num,
    Text,
    Bool,
    List,
    Record,
}

impl K {
    pub fn word(self) -> &'static str {
        match self {
            K::Unknown => "anything",
            K::Scalar => "text or a number",
            K::Num => "a number",
            K::Text => "text",
            K::Bool => "true/false",
            K::List => "a list",
            K::Record => "a record",
        }
    }
}

/// The inferred form of the data, one node per place.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub kind: K,
    /// Where the use that decided the kind is.
    pub at: Span,
    pub fields: BTreeMap<String, Shape>,
    pub item: Option<Box<Shape>>,
    /// Read as `a ?? b`: it may be missing (or null).
    pub optional: bool,
}

impl Shape {
    fn new(at: Span) -> Shape {
        Shape { kind: K::Unknown, at, fields: BTreeMap::new(), item: None, optional: false }
    }

    /// One line per place: `items: list of` / `  label: text or a number`.
    pub fn describe(&self) -> String {
        let mut out = String::new();
        for (k, v) in &self.fields {
            v.describe_into(k, 0, &mut out);
        }
        out
    }

    fn describe_into(&self, name: &str, depth: usize, out: &mut String) {
        let pad = "  ".repeat(depth);
        let at = out.len();
        self.describe_kind(name, &pad, depth, out);
        if self.optional {
            // after the line's own text, before its newline
            if let Some(nl) = out[at..].find('\n') {
                out.insert_str(at + nl, " (may be missing)");
            }
        }
    }

    fn describe_kind(&self, name: &str, pad: &str, depth: usize, out: &mut String) {
        match self.kind {
            // read by place: `circles: a list of lists`, then `  [0]: a number`
            K::List if !self.fields.is_empty() => {
                out.push_str(&format!("{pad}{name}: a list, by place\n"));
                for (k, v) in &self.fields {
                    v.describe_into(&format!("[{k}]"), depth + 1, out);
                }
            }
            K::List => {
                let item = self.item.as_deref();
                match item.map(|i| i.kind) {
                    Some(K::Record) => {
                        out.push_str(&format!("{pad}{name}: a list of records\n"));
                        for (k, v) in &item.unwrap().fields {
                            v.describe_into(k, depth + 1, out);
                        }
                    }
                    // rows of values read by place: `circles: a list of lists`, `  [0]: a number`
                    Some(K::List) if !item.unwrap().fields.is_empty() => {
                        out.push_str(&format!("{pad}{name}: a list of lists, by place\n"));
                        for (k, v) in &item.unwrap().fields {
                            v.describe_into(&format!("[{k}]"), depth + 1, out);
                        }
                    }
                    Some(k) => out.push_str(&format!("{pad}{name}: a list of {}\n", plural(k))),
                    None => out.push_str(&format!("{pad}{name}: a list\n")),
                }
            }
            K::Record => {
                out.push_str(&format!("{pad}{name}: a record\n"));
                for (k, v) in &self.fields {
                    v.describe_into(k, depth + 1, out);
                }
            }
            k => out.push_str(&format!("{pad}{name}: {}\n", k.word())),
        }
    }

    /// A list read by place: its members in order (`none` where no place is read).
    fn by_place(&self, f: impl Fn(&Shape) -> Value, none: Value) -> Vec<Value> {
        let n = self.fields.keys().filter_map(|k| k.parse::<usize>().ok()).max().map_or(0, |m| m + 1);
        (0..n).map(|i| self.fields.get(&i.to_string()).map_or(none.clone(), &f)).collect()
    }

    /// An example of data of this form, for the agent to fill in.
    pub fn example(&self) -> Value {
        match self.kind {
            K::Unknown | K::Scalar | K::Text => Value::s("…"),
            K::Num => Value::Num(1.0),
            K::Bool => Value::Bool(true),
            K::List if !self.fields.is_empty() => Value::List(self.by_place(|s| s.example(), Value::Null)),
            K::List => Value::List(vec![self.item.as_ref().map_or(Value::Null, |i| i.example())]),
            K::Record => Value::Obj(self.fields.iter().map(|(k, v)| (k.clone(), v.example())).collect()),
        }
    }

    /// The form as JSON: `{"items":[{"label":"scalar","value":"number"}]}`.
    pub fn to_value(&self) -> Value {
        match self.kind {
            K::Unknown => Value::s("any"),
            K::Scalar => Value::s("scalar"),
            K::Num => Value::s("number"),
            K::Text => Value::s("text"),
            K::Bool => Value::s("bool"),
            K::List if !self.fields.is_empty() => Value::List(self.by_place(|s| s.to_value(), Value::s("any"))),
            K::List => Value::List(vec![self.item.as_ref().map_or(Value::s("any"), |i| i.to_value())]),
            K::Record => Value::Obj(self.fields.iter().map(|(k, v)| (k.clone(), v.to_value())).collect()),
        }
    }
}

fn plural(k: K) -> &'static str {
    match k {
        K::Num => "numbers",
        K::Text => "texts",
        K::Bool => "true/false values",
        K::List => "lists",
        K::Record => "records",
        K::Scalar => "texts or numbers",
        K::Unknown => "values",
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Step {
    Field(String),
    Item,
    /// `c[0]`: one place of a list read as a row of values (`[x, y, r, "red"]`), each its own
    /// kind; kept in the list's shape `fields` as "0", "1", …
    At(usize),
}

/// A place in the data: `$items` then `[]` then `.label`.
#[derive(Clone, Debug, PartialEq)]
struct Path {
    root: String,
    steps: Vec<Step>,
}

/// A list a function makes (its items are not a place in the data).
#[derive(Clone, Debug, PartialEq)]
enum Made {
    /// `group(list, key)`: {key, items, count}; `items` are the list's (at this path).
    Group(Path),
    /// `entries(record)`: {key, value}.
    Entries,
    /// `split`, `keys`: texts.
    Texts,
    /// `flatten(list, children, open)`: a node's fields (the list's items, at this path) and
    /// depth, kids, open.
    Flat(Path),
    /// `walk(value, open)`: {key, path, depth, kind, value, kids, open}.
    Walk,
    /// A list made here (`[a, b]`, `map`, `+`): its items are this.
    Of(Box<Ty>),
    /// `by(list, it.key)`: a lookup, read with `[key]`, giving one of the list's items (this).
    By(Box<Ty>),
}

/// What an expression gives.
#[derive(Clone, Debug, PartialEq)]
enum Ty {
    Data(Path),
    K(K),
    /// A list made by a function.
    Made(Made),
    /// An item of a list made by a function.
    Item(Made),
    /// A record made here (`{done: false}`, `merge`): its fields, and for others the record it
    /// was made from.
    Rec(Vec<(String, Ty)>, Option<Box<Ty>>),
}

/// What an item of a made list is.
fn item_ty(m: Made) -> Ty {
    match m {
        Made::Texts => Ty::K(K::Text),
        Made::Of(t) => *t,
        m => Ty::Item(m),
    }
}

/// The checked widget: the IR every later stage reads.
#[derive(Clone, Debug)]
pub struct Checked {
    pub widget: Widget,
    pub shape: Shape,
}

#[derive(Clone)]
enum Local {
    Item(Path),
    Index,
    Made(Made),
    /// A name with a fixed kind (`now`).
    K(K),
    /// A `let`'s value, or a named list item of a made list.
    Ty(Ty),
}

struct Checker<'a> {
    shape: Shape,
    diags: Vec<Diag>,
    states: BTreeMap<String, (K, Span)>,
    locals: Vec<(String, Local)>,
    widget: &'a Widget,
    /// In a list's `drop`: its rows' item name (not seen there: `dragged` is).
    drop_row: Option<String>,
    /// How many `for` and `list` the element is inside.
    loops: usize,
    /// Inside a canvas: only shapes (and `for`, `if` around them) go there.
    in_canvas: bool,
    /// The selected rows' names (`list … as sel`) with their items, for keys.
    sels: Vec<(String, Local)>,
    /// Inside a `fn`'s body: only its parameters are seen.
    in_fn: bool,
}

pub fn check(mut widget: Widget) -> Result<Checked, Vec<Diag>> {
    // CSS attributes: checked, their literals written the binders' way
    let mut css_diags = Vec::new();
    fn css(elems: &mut [Elem], out: &mut Vec<Diag>) {
        for e in elems.iter_mut() {
            let head = e.kind.name();
            let p = &e.props;
            // a word and an attribute that set the same property: said once
            let mut words: Vec<(&str, Span)> = Vec::new();
            for (w, x) in [("gap", &p.gap), ("width", &p.width), ("height", &p.height)] {
                if x.is_some() {
                    words.push((w, e.at));
                }
            }
            if p.wrap {
                words.push(("wrap", e.at));
            }
            for a in &p.css {
                if let Some((w, _)) = words.iter().find(|(w, _)| crate::css::word_sets(w).contains(&a.name.as_str()) || (a.name == "flex" && w == &"fill")) {
                    out.push(Diag::new(a.at, format!("`{w}` already sets {}; drop one", a.name)));
                }
            }
            for a in e.props.css.iter_mut() {
                if let Err(m) = crate::css::check_attr(a, head) {
                    out.push(Diag::new(a.at, m));
                }
            }
            css(&mut e.kids, out);
            if let Kind::If { otherwise, .. } = &mut e.kind {
                css(otherwise, out);
            }
        }
    }
    css(&mut widget.root, &mut css_diags);
    if let Some(tab) = &mut widget.tab {
        css(std::slice::from_mut(tab), &mut css_diags);
    }
    let widget = widget;
    let mut c = Checker { shape: Shape::new(Span::default()), diags: Vec::new(), states: BTreeMap::new(), locals: Vec::new(), widget: &widget, drop_row: None, loops: 0, sels: Vec::new(), in_canvas: false, in_fn: false };
    c.shape.kind = K::Record;
    // each `fn` once, its parameters of any kind (each call checks it again with its arguments')
    for f in &widget.fns {
        c.in_fn = true;
        c.locals = f.params.iter().map(|p| (p.clone(), Local::K(K::Unknown))).collect();
        c.expr(&f.body, K::Unknown);
        c.locals.clear();
        c.in_fn = false;
    }
    for s in &widget.states {
        if s.name == "full" {
            c.diags.push(Diag::new(s.at, "`full` is given by the host (true when the widget is shown full screen): name the state otherwise"));
        }
        let k = match s.first {
            Value::Num(_) => K::Num,
            Value::Bool(_) => K::Bool,
            Value::Obj(_) => K::Record,
            Value::List(_) => K::List,
            _ => K::Text,
        };
        c.states.insert(s.name.clone(), (k, s.at));
    }
    // the widget's own `let`s first: a selected row's list (`as sel`) may be one
    for e in &widget.root {
        if let Kind::Let { .. } = &e.kind {
            c.elem(e);
        }
    }
    // `list … as sel`: the selected row's item, for the keys
    for (e, inside) in crate::syntax::selected_lists(&widget.root) {
        let Kind::List { list, sel: Some(name), .. } = &e.kind else { continue };
        if inside {
            c.err(e.at, format!("`as {name}` names the selected row for the widget's keys: the list goes outside `for` and `list`"));
            continue;
        }
        if e.props.selected.is_none() {
            c.err(e.at, format!("`as {name}` names the selected row: give the list `selected`, as in `selected cur == r.id`"));
        }
        if let Some(l) = c.item_of(list, "`list` goes over a list, as in `list item in $items`") {
            c.sels.push((name.clone(), l));
        }
    }
    for e in &widget.root {
        if !matches!(e.kind, Kind::Let { .. }) {
            c.elem(e);
        }
    }
    if let Some(e) = &widget.tab {
        c.tab_icon(e);
    }
    let unused: Vec<_> = widget.states.iter().filter(|s| !uses_state(&widget.root, &s.name)).map(|s| (s.at, s.name.clone())).collect();
    for (at, name) in unused {
        c.diags.push(Diag::new(at, format!("state `{name}` is never used")));
    }
    let Checker { shape, mut diags, .. } = c;
    diags.extend(css_diags);
    diags.sort_by_key(|d| d.at);
    diags.dedup();
    if diags.is_empty() {
        Ok(Checked { widget, shape })
    } else {
        diags.sort_by_key(|d| d.at);
        diags.dedup();
        Err(diags)
    }
}

fn uses_state(elems: &[Elem], name: &str) -> bool {
    elems.iter().any(|e| {
        let here = match &e.kind {
            Kind::Button { click, .. } | Kind::Key { click, .. } | Kind::At { click, .. } | Kind::When { click, .. } => click.set.iter().any(|s| s.state == name),
            Kind::List { click, moves, drop, .. } => click.set.iter().chain(moves.set.iter()).chain(drop.set.iter()).any(|s| s.state == name),
            Kind::Bar(_, click) => click.set.iter().any(|s| s.state == name),
            Kind::Shape { click, .. } => click.set.iter().any(|s| s.state == name),
            Kind::Toggle { state, .. } => state == name,
            Kind::Input { state, enter, .. } => state == name || enter.set.iter().any(|s| s.state == name),
            _ => false,
        } || e.props.hover.iter().any(|h| h.0 == name)
            || e.props.link.set.iter().any(|s| s.state == name)
            || e.props.end.as_ref().is_some_and(|h| h.0 == name)
            || e.props.seen.iter().any(|h| h.1 == name)
            || e.props.zoom.as_ref().is_some_and(|h| h.0 == name)
            || e.props.scroll_pan.as_ref().is_some_and(|h| h.0 == name)
            || e.props.view.as_ref().is_some_and(|h| h.0 == name);
        here || uses_state(&e.kids, name) || matches!(&e.kind, Kind::If { otherwise, .. } if uses_state(otherwise, name)) || mentions(e, name)
    })
}

/// An element's behavioural words (`md`, `hollow`, …), written or not.
fn behaviour(p: &Props) -> impl Iterator<Item = &crate::syntax::Word> {
    [&p.md, &p.scrolls, &p.hollow, &p.rail, &p.fixed, &p.center, &p.arrow, &p.primary].into_iter()
}

/// Whether the element's own expressions name `name` (shallow, good enough for "never used").
fn mentions(e: &Elem, name: &str) -> bool {
    let ex = crate::syntax::mentions_name;
    let p = &e.props;
    let mut all: Vec<&Expr> = [&p.gap, &p.width, &p.height, &p.max, &p.limit, &p.selected, &p.icon, &p.at, &p.wrap_if, &p.wrap_lines, &p.code, &p.scroll, &p.scroll_from, &p.round].into_iter().flatten().collect();
    all.extend(behaviour(p).filter_map(|w| w.cond()));
    all.extend(p.css.iter().map(|a| &a.value));
    all.extend(p.hover.iter().map(|h| &h.2));
    click_exprs(&p.link, &mut all);
    if let Kind::Let { value, .. } = &e.kind {
        all.push(value);
    }
    match &e.kind {
        Kind::Text(x) | Kind::Image(x) | Kind::Chip(x) | Kind::Icon(x) => all.push(x),
        Kind::Bar(x, click) => {
            all.push(x);
            click_exprs(click, &mut all);
        }
        Kind::Chart { values, .. } => all.push(values),
        Kind::Button { label, click } => {
            all.push(label);
            click_exprs(click, &mut all);
        }
        Kind::List { list, click, moves, drag, drop, .. } => {
            all.push(list);
            click_exprs(click, &mut all);
            click_exprs(moves, &mut all);
            all.extend(drag.iter());
            click_exprs(drop, &mut all);
        }
        Kind::Key { click, .. } => click_exprs(click, &mut all),
        Kind::At { time, click } | Kind::When { cond: time, click } => {
            all.push(time);
            click_exprs(click, &mut all);
        }
        Kind::Toggle { label, .. } => all.push(label),
        Kind::Input { placeholder, enter, .. } => {
            all.push(placeholder);
            click_exprs(enter, &mut all);
        }
        Kind::For { list, .. } => all.push(list),
        Kind::If { cond, .. } => all.push(cond),
        Kind::Shape { args, click, .. } => {
            all.extend(args.iter());
            click_exprs(click, &mut all);
        }
        Kind::Diff { args } => all.extend(args.iter().map(|a| &a.1)),
        _ => {}
    }
    all.iter().any(|x| ex(x, name))
}

fn click_exprs<'a>(c: &'a Click, all: &mut Vec<&'a Expr>) {
    all.extend(c.when.iter());
    all.extend(c.copy.iter());
    for s in &c.set {
        all.push(&s.value);
    }
    match &c.then {
        Some(Action::Send(m)) => all.push(m),
        Some(Action::Run { args, .. }) => all.extend(args.iter()),
        None => {}
    }
}

/// Can a value of kind `have` stand where `want` is needed? (Unknown data is narrowed instead.)
fn fits(have: K, want: K) -> bool {
    have == want || want == K::Unknown || (want == K::Scalar && matches!(have, K::Num | K::Text | K::Bool | K::Scalar))
}

impl Checker<'_> {
    fn err(&mut self, at: Span, msg: impl Into<String>) {
        self.diags.push(Diag::new(at, msg));
    }

    /// `hover s = x`: a state of x's kind (not a map: one value at a time). Following the pointer
    /// (`hover px = at.x, py = at.y`, on a row, column or canvas): `at` is `{x, y}`, where the
    /// pointer is (a canvas's units; else 0 to 1 across the element), and several states may be set.
    fn hover(&mut self, p: &Props, kind: &Kind) {
        let Some(first) = p.hover.first() else { return };
        let follows = p.hover.iter().any(|h| crate::syntax::mentions_name(&h.2, "at"));
        let mark = self.locals.len();
        if follows {
            if !matches!(kind, Kind::Row | Kind::Column | Kind::Stack | Kind::Canvas) {
                let why = if matches!(kind, Kind::List { .. }) { "a list's hover names the row's item; put the hover on a row or column in it, or a canvas" } else { "only a row, a column, a stack or a canvas follows the pointer" };
                self.err(first.1, format!("`ev.x` and `ev.y` (`on_point`) are where the pointer is: {why}"));
            }
            let num = |v: f64| Expr { kind: crate::syntax::ExprKind::Num(v), at: first.1 };
            let rec = Expr { kind: crate::syntax::ExprKind::Rec(vec![("x".into(), num(0.0)), ("y".into(), num(0.0))]), at: first.1 };
            let ty = self.expr(&rec, K::Unknown);
            self.locals.push(("at".into(), Local::Ty(ty)));
        } else if p.hover.len() > 1 {
            self.err(p.hover[1].1, "`on_hover` sets one state, unless it follows the pointer: `on_point: set px = (ev.x if ev.over else 0), py = (ev.y if ev.over else 0)`");
        }
        for (state, at, x) in &p.hover {
            match self.states.get(state).copied() {
                Some((K::Record, sat)) => self.err(*at, format!("`on_hover` sets a plain state; `{state}` is a map (declared at {sat})")),
                Some((k, _)) => {
                    self.expr(x, k);
                }
                None => self.no_state(state, *at),
            }
        }
        self.locals.truncate(mark);
    }

    fn elem(&mut self, e: &Elem) {
        let p = &e.props;
        match &e.kind {
            Kind::Shape { shape: "picture", .. } if !self.in_canvas => self.err(e.at, "an image with a place (`image path x y w h`) is drawn in a `canvas`; elsewhere `image path` alone"),
            Kind::Shape { shape, .. } if !self.in_canvas => self.err(e.at, format!("a `{shape}` is drawn in a `canvas`: `canvas 400 240`, then the shapes under it")),
            // (`let` too: a value worked out once for the shapes under it)
            Kind::Shape { .. } | Kind::For { .. } | Kind::If { .. } | Kind::Let { .. } => {}
            k if self.in_canvas => self.err(e.at, format!("a canvas holds shapes (rect, circle, line, path, poly, label), with `for`, `if` and `let`; not `{}`", k.name())),
            _ => {}
        }
        if let Some(x) = &p.round {
            self.expr(x, K::Num);
        }
        if !matches!(e.kind, Kind::List { .. }) {
            self.hover(p, &e.kind);
        }
        // an `if` about the whole list (`if len(rows) == 0`) put inside its row: each row is drawn
        // empty while it holds, and the "nothing" line never shows (it goes after the list)
        if let Kind::List { var, index, list, .. } = &e.kind {
            let src = match &list.kind {
                ExprKind::Name(n) => Some(format!("{:?}", ExprKind::Name(n.clone()))),
                ExprKind::Data(d) => Some(format!("{:?}", ExprKind::Data(d.clone()))),
                _ => None,
            };
            if let Some(src) = src {
                for k in &e.kids {
                    let Kind::If { cond, .. } = &k.kind else { continue };
                    let row = mentions_name(cond, var) || index.as_ref().is_some_and(|i| mentions_name(cond, i));
                    if !row && format!("{:?}", cond.kind).contains(&src) {
                        self.err(k.at, "this `if` reads the whole list but is inside each of its rows: to show something when the list is empty (or not), put it after the list, at the list's indentation");
                    }
                }
            }
        }
        for x in [&p.gap, &p.width, &p.height, &p.max, &p.limit, &p.at, &p.scroll, &p.scroll_from].into_iter().flatten() {
            self.expr(x, K::Num);
        }
        if let Some(x) = &p.wrap_if {
            self.expr(x, K::Bool);
        }
        if matches!(e.kind, Kind::Row) && p.wrap && p.wrap_if.is_none() && p.scrolls.written() {
            self.err(e.at, "a row that wraps never runs out of room, so it does not scroll: drop `flex-wrap` or `overflow-x`".to_string());
        }
        if let Some(x) = &p.wrap_lines {
            if matches!(e.kind, Kind::Text(_)) {
                self.expr(x, K::Num);
            } else {
                self.err(x.at, "`max-lines=N` is for a text; a row wraps onto as many lines as it needs".to_string());
            }
        }
        if let Some(x) = p.selected.as_ref().filter(|_| !matches!(e.kind, Kind::List { .. })) {
            self.expr(x, K::Bool);
        }
        if let Some(x) = &p.icon {
            self.expr(x, K::Text);
        }
        if let Some(x) = &p.code {
            self.expr(x, K::Scalar);
        }
        // `zoom z`: a number state the host sets (an image that pans); `pixels W H`
        if let Some((s, at)) = &p.zoom {
            match self.states.get(s).copied() {
                Some((K::Num, _)) => {}
                Some((k, sat)) => self.err(*at, format!("`zoom=` keeps a number state; `{s}` is {} (declared at {sat}): `state {s} = 0`", k.word())),
                None => self.no_state(s, *at),
            }
        }
        // `ev.first`, `ev.last`: number states the host sets to the rows in view
        for (f, s, at) in &p.seen {
            match self.states.get(s).copied() {
                Some((K::Num, _)) => {}
                Some((k, sat)) => self.err(*at, format!("`ev.{f}` sets a number state (a row's place); `{s}` is {} (declared at {sat}): `state {s} = 0`", k.word())),
                None => self.no_state(s, *at),
            }
        }
        // `scroll … pan p`: a number state the host sets to the sideways pan
        if let Some((s, at)) = &p.scroll_pan {
            match self.states.get(s).copied() {
                Some((K::Num, _)) => {}
                Some((k, sat)) => self.err(*at, format!("`pan=` keeps a number state; `{s}` is {} (declared at {sat}): `state {s} = 0`", k.word())),
                None => self.no_state(s, *at),
            }
        }
        // `view v`: a map state the host sets to the part in view
        if let Some((s, at)) = &p.view {
            match self.states.get(s).copied() {
                Some((K::Record, _)) => {}
                Some((k, sat)) => self.err(*at, format!("`on_view: set v = ev` sets a map state; `{s}` is {} (declared at {sat}): `state {s} = {{}}`", k.word())),
                None => self.no_state(s, *at),
            }
            if !p.pan {
                self.err(*at, "`on_view` goes with `pan`: `canvas 4000 3000 pan on_view: set v = ev`");
            }
        }
        if let Some((w, h)) = &p.pixels {
            self.expr(w, K::Num);
            self.expr(h, K::Num);
        }
        if (p.zoom.is_some() || p.pixels.is_some()) && !p.pan {
            self.err(e.at, "`zoom=` and `pixels` go with `pan`: `image cur.path pan zoom=z pixels cur.w cur.h on_view: set z = ev.zoom`");
        }
        // `end s`: a true/false state the host sets
        if let Some((s, at)) = &p.end {
            match self.states.get(s).copied() {
                Some((K::Bool, _)) => {}
                Some((k, sat)) => self.err(*at, format!("`ev.at_end` sets a true/false state; `{s}` is {} (declared at {sat}): `state {s} = true`", k.word())),
                None => self.no_state(s, *at),
            }
        }
        // CSS attributes: what they read (literals pass)
        for a in &p.css {
            if !matches!(a.value.kind, ExprKind::Num(_) | ExprKind::Text(_)) {
                self.expr(&a.value, K::Unknown);
            }
        }
        for c in behaviour(p).filter_map(|w| w.cond()) {
            self.expr(c, K::Bool);
        }
        match &e.kind {
            // parsing puts the part's elements in its place; one left means none was found
            Kind::Use(name) => self.err(e.at, format!("no part `{name}` is here")),
            Kind::Text(x) => {
                self.expr(x, K::Scalar);
                // an `md` text's click: what its links do, `link` their url
                if !p.link.is_empty() {
                    if !p.md.written() {
                        self.err(e.at, "a text's click is what its links do: mark it `md` (`text line md run open link`)");
                    }
                    let mark = self.locals.len();
                    self.locals.push(("link".into(), Local::K(K::Text)));
                    self.click(&p.link);
                    self.locals.truncate(mark);
                }
            }
            Kind::Image(x) | Kind::Icon(x) => {
                self.expr(x, K::Text);
                // an image's click (a gallery's thumbnail)
                if !p.link.is_empty() {
                    if p.pan {
                        self.err(e.at, "an image that pans is dragged: give the click to a button beside it");
                    }
                    self.click(&p.link);
                }
            }
            Kind::Chip(x) => {
                self.expr(x, K::Scalar);
            }
            // a box clicked as a whole (a tab holding a text and a chip)
            Kind::Popover { open, click } => {
                self.expr(open, K::Bool);
                self.click(click);
                if e.kids.len() < 2 {
                    self.err(e.at, "a popover holds what it hangs from, then what floats under it: `popover menu on menu = false`, then `button \"more\" on menu = not menu`, then a column of choices");
                }
            }
            Kind::Row | Kind::Column | Kind::Stack => {
                if !p.link.is_empty() {
                    self.click(&p.link);
                }
            }
            Kind::Dot => {}
            Kind::Diff { args } => {
                let has = |n: &str| args.iter().any(|a| a.0 == n);
                for (name, x) in args {
                    let want = match name.as_str() {
                        "files" => K::List,
                        "side" | "wrap" | "all" => K::Bool,
                        _ => K::Text,
                    };
                    self.expr(x, want);
                }
                if !has("dir") {
                    self.err(e.at, "a diff names its repository's folder: `diff dir=$dir range=\"main...HEAD\"`");
                }
                match (has("range"), has("base")) {
                    (true, true) => self.err(e.at, "a diff takes `range=` or `base=` (with `head=`), not both"),
                    (false, false) => self.err(e.at, "a diff takes what it compares: `range=\"main...HEAD\"`, or `base=\"main\"` (the working tree against it) with `head=` for a commit"),
                    _ => {}
                }
                if has("head") && !has("base") {
                    self.err(e.at, "`head=` goes with `base=`: the commits compared are `base` and `head`");
                }
                if self.in_canvas {
                    self.err(e.at, "a diff in a canvas: put it beside the canvas");
                }
            }
            Kind::Canvas if p.rows => {
                self.err(e.at, "a canvas with `layer=\"behind\"` is drawn behind a list's rows: put it right under the `list` line, beside the row");
                return;
            }
            Kind::Canvas if p.tab => {
                self.err(e.at, "the tab's icon (`layer=\"tab\"`) is not inside another element: write it at the start of a line, beside the widget's own");
                return;
            }
            Kind::Canvas => {
                if p.width.is_none() || p.height.is_none() {
                    self.err(e.at, "a canvas names its size, the space its shapes are drawn in: `canvas 400 240`");
                }
                if self.in_canvas {
                    self.err(e.at, "a canvas in a canvas: draw its shapes in the outer one");
                }
                // `draw CLICK`: `at` the drawn line's points, a list of {x, y}
                if !p.draw.is_empty() {
                    let num = |v: f64| Expr { kind: crate::syntax::ExprKind::Num(v), at: e.at };
                    let rec = Expr { kind: crate::syntax::ExprKind::Rec(vec![("x".into(), num(0.0)), ("y".into(), num(0.0))]), at: e.at };
                    let list = Expr { kind: crate::syntax::ExprKind::List(vec![rec]), at: e.at };
                    let ty = self.expr(&list, K::Unknown);
                    let mark = self.locals.len();
                    self.locals.push(("at".into(), Local::Ty(ty)));
                    self.click(&p.draw);
                    self.locals.truncate(mark);
                    if p.in_row {
                        self.err(e.at, "a canvas in a list's row is not drawn on: `on_draw` goes on a canvas of its own");
                    }
                }
                let was = std::mem::replace(&mut self.in_canvas, true);
                self.block(&e.kids);
                self.in_canvas = was;
                return;
            }
            Kind::Shape { shape, args, click } => {
                for (i, a) in args.iter().enumerate() {
                    match (*shape, i) {
                        ("path", _) | ("picture", 0) => {
                            self.expr(a, K::Text);
                        }
                        ("label", 2) => {
                            self.expr(a, K::Scalar);
                        }
                        ("poly", _) | ("line", _) if *shape == "poly" || args.len() == 1 => match self.expr(a, K::List) {
                            Ty::Data(mut path) => {
                                path.steps.push(Step::Item);
                                for f in ["x", "y"] {
                                    let mut q = path.clone();
                                    q.steps.push(Step::Field(f.into()));
                                    self.constrain(&q, K::Num, a.at);
                                }
                            }
                            Ty::K(K::Unknown | K::List) | Ty::Made(_) => {}
                            _ => self.err(a.at, format!("a {shape}'s points are a list of {{x, y}}, as in `{shape} $outline`")),
                        },
                        _ => {
                            self.expr(a, K::Num);
                        }
                    }
                }
                self.click(click);
            }
            Kind::Bar(x, click) => {
                self.expr(x, K::Num);
                // a click on the bar sees `at`: where, from 0 at its start to 1 at its end
                if !click.is_empty() {
                    let mark = self.locals.len();
                    self.locals.push(("at".into(), Local::K(K::Num)));
                    self.click(click);
                    self.locals.truncate(mark);
                }
            }
            Kind::Chart { values, .. } => match self.expr(values, K::List) {
                Ty::Data(mut path) => {
                    path.steps.push(Step::Item);
                    self.constrain(&path, K::Num, values.at);
                }
                _ => self.err(values.at, "a chart's values come from the data, as in `chart $values kind=\"bars\"`"),
            },
            Kind::Button { label, click } => {
                self.expr(label, K::Scalar);
                self.click(click);
            }
            Kind::When { cond, click } => {
                if self.loops > 0 {
                    self.err(e.at, "a `when` goes outside `for` and `list`: one condition, one click (under `if` it watches only while shown)");
                }
                self.expr(cond, K::Bool);
                self.click(click);
            }
            Kind::At { time, click } => {
                if self.loops > 0 {
                    self.err(e.at, "an `at` goes outside `for` and `list`: one time, one click (under `if` it waits only while shown)");
                }
                self.expr(time, K::Num);
                self.click(click);
            }
            Kind::Key { click, .. } => {
                if self.loops > 0 {
                    self.err(e.at, "a `key` goes outside `for` and `list`: one key does one thing");
                }
                // the selected rows (`as sel`) are seen by keys
                let mark = self.locals.len();
                let sels = self.sels.clone();
                self.locals.extend(sels);
                self.click(click);
                self.locals.truncate(mark);
            }
            Kind::List { var, index, list, click, moves, drag, drop, .. } => {
                for n in std::iter::once(var).chain(index.iter()) {
                    if n == "it" {
                        self.err(e.at, "`it` is the item inside a list function (`filter($jobs, it.state == \"running\")`): name the loop otherwise");
                    }
                }
                let item = self.item_of(list, "`list` goes over a list, as in `list item in $items`");
                let mark = self.locals.len();
                if let Some(l) = item {
                    self.locals.push((var.clone(), l));
                }
                if let Some(i) = index {
                    self.locals.push((i.clone(), Local::Index));
                }
                self.loops += 1;
                // the row's own click and `selected` see the item, as its children do
                self.click(click);
                self.click(moves);
                // the drag value, with the row's item: what `dragged` is in a drop
                let dragged = drag.as_ref().map(|d| self.expr(d, K::Unknown));
                self.hover(p, &e.kind);
                if let Some(x) = &p.selected {
                    self.expr(x, K::Bool);
                }
                for k in &e.kids {
                    self.row_kid(k);
                }
                self.block(&e.kids);
                self.loops -= 1;
                self.locals.truncate(mark);
                // a canvas behind the rows: sees the widget's names, not a row's item
                for b in &p.behind {
                    let bp = &b.props;
                    if bp.width.is_none() {
                        self.err(b.at, "a canvas behind a list's rows names its width, the units across the list: `canvas 100 layer=\"behind\"`");
                    }
                    if bp.height.is_some() {
                        self.err(b.at, "a canvas behind a list's rows is as tall as the rows: drop `height` (`y` counts rows: row i from i to i + 1)");
                    }
                    if bp.pan || !bp.hover.is_empty() {
                        self.err(b.at, "a canvas behind a list's rows scrolls with them: no `pan` or `hover` there");
                    }
                    for x in [&bp.width].into_iter().flatten() {
                        self.expr(x, K::Num);
                    }
                    for a in &bp.css {
                        self.expr(&a.value, K::Unknown);
                    }
                    let was = std::mem::replace(&mut self.in_canvas, true);
                    self.block(&b.kids);
                    self.in_canvas = was;
                }
                // a drop sees only `dragged` and `place` (and the widget's states): it lands on
                // the list, not on one of its rows
                if !drop.is_empty() {
                    let mark = self.locals.len();
                    self.locals.push(("dragged".into(), dragged.map_or(Local::K(K::Scalar), Local::Ty)));
                    self.locals.push(("place".into(), Local::K(K::Num)));
                    let was = self.drop_row.replace(var.clone());
                    self.click(drop);
                    self.drop_row = was;
                    self.locals.truncate(mark);
                }
                return;
            }
            Kind::Toggle { state, state_at, label } => {
                self.expr(label, K::Scalar);
                match self.states.get(state).copied() {
                    Some((K::Bool, _)) => {}
                    Some((k, at)) => self.err(*state_at, format!("a toggle needs a true/false state; `{state}` is {} (declared at {at})", k.word())),
                    None => self.no_state(state, *state_at),
                }
            }
            Kind::Input { placeholder, state, state_at, enter, .. } => {
                self.expr(placeholder, K::Scalar);
                match self.states.get(state).copied() {
                    Some((K::Text, _)) => {}
                    Some((k, at)) => self.err(*state_at, format!("an input holds text: `{state}` is {} (declared at {at}); declare it as `state {state} = \"\"`", k.word())),
                    None => self.no_state(state, *state_at),
                }
                self.click(enter);
            }
            Kind::For { var, index, list } => {
                for n in std::iter::once(var).chain(index.iter()) {
                    if n == "it" {
                        self.err(e.at, "`it` is the item inside a list function (`filter($jobs, it.state == \"running\")`): name the loop otherwise");
                    }
                }
                let item = self.item_of(list, "`for` goes over a list, as in `for item in $items`");
                let mark = self.locals.len();
                if let Some(l) = item {
                    self.locals.push((var.clone(), l));
                }
                if let Some(i) = index {
                    self.locals.push((i.clone(), Local::Index));
                }
                self.loops += 1;
                self.block(&e.kids);
                self.loops -= 1;
                self.locals.truncate(mark);
                return;
            }
            Kind::If { cond, otherwise } => {
                self.expr(cond, K::Bool);
                self.block(otherwise);
            }
            Kind::Let { name, value } => {
                if self.states.contains_key(name) {
                    self.err(e.at, format!("`{name}` is a state: name the `let` otherwise"));
                }
                let t = self.expr(value, K::Unknown);
                self.locals.push((name.clone(), Local::Ty(t)));
                return;
            }
        }
        self.block(&e.kids);
    }

    /// A block's elements: a `let` in it holds for the rest of the block.
    /// `canvas 16 16 layer="tab"`: shapes alone, legible in a tab. What is written out is checked
    /// here, what comes from the data once it is bound (`tab::problem`).
    fn tab_icon(&mut self, e: &Elem) {
        let p = &e.props;
        let lit = |x: &Option<Expr>| match x.as_ref().map(|x| &x.kind) {
            Some(crate::syntax::ExprKind::Num(n)) => Some(*n),
            _ => None,
        };
        let side = match (lit(&p.width), lit(&p.height)) {
            (Some(w), Some(h)) if w == h && (8.0..=32.0).contains(&w) => w,
            _ => {
                self.err(e.at, "a tab's icon is a small square, 8 to 32 units a side: `canvas 16 16 layer=\"tab\"`");
                return;
            }
        };
        if p.pan || p.zoom.is_some() || p.view.is_some() || !p.hover.is_empty() || !p.draw.is_empty() {
            self.err(e.at, "a tab's icon is only looked at: no `pan`, `zoom` or `on_…` there (a click on the tab shows it)");
        }
        self.tab_shapes(&e.kids, side);
        let was = std::mem::replace(&mut self.in_canvas, true);
        let states = std::mem::take(&mut self.states);
        let before = self.diags.len();
        self.block(&e.kids);
        for d in &mut self.diags[before..] {
            if let Some(name) = states.keys().find(|n| d.msg.contains(&format!("`{n}`"))) {
                d.msg = format!("`{name}` is a state: a tab's icon is drawn before its widget is opened, so it reads the data (`$…`) alone");
            }
        }
        self.states = states;
        self.in_canvas = was;
    }

    fn tab_shapes(&mut self, es: &[Elem], side: f64) {
        use crate::syntax::{ExprKind, TextPart};
        for e in es {
            match &e.kind {
                Kind::Shape { click, .. } if !click.is_empty() => self.err(e.at, "a shape of a tab's icon is not clicked: a click there shows the tab"),
                Kind::Shape { shape, args, .. } => {
                    let nums: Vec<Option<f64>> = args.iter().map(|a| if let ExprKind::Num(n) = a.kind { Some(n) } else { None }).collect();
                    let text = args.last().and_then(|a| match &a.kind {
                        ExprKind::Text(parts) => parts.iter().map(|p| if let TextPart::Lit(s) = p { Some(s.as_str()) } else { None }).collect::<Option<String>>(),
                        _ => None,
                    });
                    if let Some(why) = crate::tab::problem(shape, &nums, text.as_deref(), side) {
                        self.err(e.at, why);
                    }
                }
                Kind::If { otherwise, .. } => self.tab_shapes(otherwise, side),
                _ => {}
            }
            self.tab_shapes(&e.kids, side);
        }
    }

    fn block(&mut self, kids: &[Elem]) {
        let mark = self.locals.len();
        for k in kids {
            self.elem(k);
        }
        self.locals.truncate(mark);
    }

    fn click(&mut self, click: &Click) {
        if let Some(w) = &click.when {
            self.expr(w, K::Bool);
        }
        if let Some(c) = &click.copy {
            self.expr(c, K::Scalar);
        }
        for s in &click.set {
            match (self.states.get(&s.state).copied(), &s.key) {
                (Some((K::Record, _)), Some(key)) => {
                    self.expr(key, K::Scalar);
                    self.expr(&s.value, K::Unknown);
                }
                // `on open = {}`: the map emptied
                (Some((K::Record, _)), None) if matches!(&s.value.kind, ExprKind::Rec(f) if f.is_empty()) => {}
                (Some((K::Record, at)), None) => self.err(s.state_at, format!("`{}` is a map (declared at {at}): set one of its keys, as in `set {0}[a.id] = true`, or empty it, `set {0} = {{}}`", s.state)),
                (Some((k, at)), Some(_)) => self.err(s.state_at, format!("`{}[…] =` sets a key of a map state (`state {0} = {{}}`); `{0}` is {} (declared at {at})", s.state, k.word())),
                (Some((k, _)), None) => {
                    self.expr(&s.value, k);
                }
                (None, _) => self.no_state(&s.state, s.state_at),
            }
        }
        match &click.then {
            Some(Action::Send(m)) => {
                self.expr(m, K::Scalar);
            }
            Some(Action::Run { action, at, args }) => {
                if action == "refresh" && !args.is_empty() {
                    self.err(*at, "`refresh` takes no values: it runs the widget's source again");
                }
                if action == "browse" && args.len() != 1 {
                    self.err(*at, "`browse` takes one value: the web address the host opens in the person's browser");
                }
                for a in args {
                    self.expr(a, K::Unknown); // a record or list goes as its JSON (a state saved whole)
                }
            }
            None => {}
        }
    }

    /// What a list's row may hold: the row itself is what is clicked, and all rows are one height.
    fn row_kid(&mut self, e: &Elem) {
        let why = match &e.kind {
            // a button in a row is its own click (delete, expand), apart from the row's
            Kind::Toggle { .. } => Some("a toggle in a list's row: its state is one for the whole widget; use a button with a map state, as in `button \"✓\" on done[t.id] = not done[t.id]`"),
            Kind::Input { .. } => Some("an input in a list's row: rows are clicked as a whole; put the input above the list"),
            // a canvas in a row is as tall as the row (lanes, a bar); the row is clicked as a whole
            Kind::Canvas if e.props.pan => Some("a canvas that pans in a list's row: a drag there scrolls the list; draw it without `pan`"),
            Kind::Canvas if !e.props.hover.is_empty() => Some("a hover on a canvas in a list's row: give the list its hover (`on_hover: set over = (t.id if ev.over else \"\")`)"),
            Kind::Shape { click, .. } if !click.is_empty() => Some("a shape's click in a list's row: the row is clicked as a whole; give the list the click"),
            Kind::Bar(_, c) if !c.is_empty() => Some("a bar's click in a list's row: rows are clicked as a whole; put the bar outside the list"),
            Kind::List { .. } => Some("a list inside a list's row: rows are one line each"),
            // an `md` text's links: the list's click finds the link under the press
            Kind::Text(_) if !e.props.link.is_empty() && !e.props.md.written() => Some("a text's click in a list's row: rows are clicked as a whole; give the row the click (an `md` text's links can have one: `text b.text md wrap on url = link`)"),
            Kind::Image(_) if e.props.pan => Some("an image that pans in a list's row: a drag there scrolls the list; put it outside the list (a detail under it)"),
            Kind::Popover { .. } => Some("a popover in a list's row: rows are one line each; put it above the list"),
            Kind::Diff { .. } => Some("a diff in a list's row: it scrolls on its own; put it outside the list (full screen, under it)"),
            Kind::Row | Kind::Column | Kind::Stack if !e.props.link.is_empty() => Some("a clicked row, column or stack in a list's row: the row is clicked as a whole; give the list the click, or use a button"),
            _ => None,
        };
        if let Some(w) = why {
            self.err(e.at, w);
        }
        // a canvas in a list's row is stretched to the row: guide lines drawn from its top to short
        // of its bottom (`height 1.3`, lines `0` to `1`) leave a gap under every row
        if let (Kind::Canvas, Some(crate::syntax::Expr { kind: ExprKind::Num(h), .. })) = (&e.kind, &e.props.height) {
            fn short(e: &Elem, h: f64) -> Option<(Span, f64)> {
                if let Kind::Shape { shape: "line", args, .. } = &e.kind {
                    if let (Some(ExprKind::Num(y1)), Some(ExprKind::Num(y2))) = (args.get(1).map(|a| &a.kind), args.get(3).map(|a| &a.kind)) {
                        let (lo, hi) = (y1.min(*y2), y1.max(*y2));
                        if lo <= 0.0 && hi > 0.0 && hi < h - 1e-9 {
                            return Some((e.at, hi));
                        }
                    }
                }
                let more = match &e.kind {
                    Kind::If { otherwise, .. } => otherwise.as_slice(),
                    _ => &[],
                };
                e.kids.iter().chain(more).find_map(|k| short(k, h))
            }
            if let Some((at, hi)) = short(e, *h) {
                self.err(at, format!("this line stops at {hi}, short of its canvas's height {h}: a canvas in a list's row is stretched to the row, so the line leaves a gap under each row; draw it to {h} (or give the canvas `height {hi}`)"));
            }
        }
        for k in &e.kids {
            self.row_kid(k);
        }
        if let Kind::If { otherwise, .. } = &e.kind {
            for k in otherwise {
                self.row_kid(k);
            }
        }
    }

    fn no_state(&mut self, name: &str, at: Span) {
        let have: Vec<String> = self.widget.states.iter().map(|s| format!("`{}`", s.name)).collect();
        let hint = if have.is_empty() { format!("declare it at the top: `state {name} = 0`") } else { format!("the states are {}", have.join(", ")) };
        self.err(at, format!("no state `{name}`: {hint}"));
    }

    /// Narrows a place in the data to `want`, creating the places on the way.
    fn constrain(&mut self, path: &Path, want: K, at: Span) {
        let mut node = self.shape.fields.entry(path.root.clone()).or_insert_with(|| Shape::new(at));
        let mut so_far = format!("${}", path.root);
        let mut conflict: Option<(String, K, K, Span)> = None;
        for st in &path.steps {
            let need = match st {
                Step::Field(_) => K::Record,
                Step::Item | Step::At(_) => K::List,
            };
            if let Err((had, was)) = narrow(node, need, at) {
                conflict = Some((so_far.clone(), had, need, was));
                break;
            }
            node = match st {
                Step::Field(f) => {
                    so_far.push('.');
                    so_far.push_str(f);
                    node.fields.entry(f.clone()).or_insert_with(|| Shape::new(at))
                }
                Step::Item => {
                    so_far.push_str("[]");
                    node.item.get_or_insert_with(|| Box::new(Shape::new(at)))
                }
                Step::At(i) => {
                    so_far.push_str(&format!("[{i}]"));
                    node.fields.entry(i.to_string()).or_insert_with(|| Shape::new(at))
                }
            };
        }
        if conflict.is_none() {
            if let Err((had, was)) = narrow(node, want, at) {
                conflict = Some((so_far, had, want, was));
            }
        }
        if let Some((place, had, need, was)) = conflict {
            self.err(at, format!("`{place}` is used here as {} but as {} at {was}", need.word(), had.word()));
        }
    }

    /// Marks a place in the data as one that may be missing (`$extra ?? []`).
    fn optional(&mut self, path: &Path) {
        let Some(mut node) = self.shape.fields.get_mut(&path.root) else { return };
        for st in &path.steps {
            let next = match st {
                Step::Field(f) => node.fields.get_mut(f),
                Step::Item => node.item.as_deref_mut(),
                Step::At(i) => node.fields.get_mut(&i.to_string()),
            };
            match next {
                Some(n) => node = n,
                None => return,
            }
        }
        node.optional = true;
    }

    /// What the uses so far say a place in the data holds.
    fn kind_at(&self, path: &Path) -> K {
        let mut node = match self.shape.fields.get(&path.root) {
            Some(n) => n,
            None => return K::Unknown,
        };
        for st in &path.steps {
            node = match st {
                Step::Field(f) => match node.fields.get(f) {
                    Some(n) => n,
                    None => return K::Unknown,
                },
                Step::Item => match &node.item {
                    Some(n) => n,
                    None => return K::Unknown,
                },
                Step::At(i) => match node.fields.get(&i.to_string()) {
                    Some(n) => n,
                    None => return K::Unknown,
                },
            };
        }
        node.kind
    }

    /// Checks an expression where a value of kind `want` is needed; returns what it gives.
    fn expr(&mut self, e: &Expr, want: K) -> Ty {
        let ty = self.ty(e, want);
        match &ty {
            Ty::Data(p) => self.constrain(p, want, e.at),
            Ty::K(k) => {
                if !fits(*k, want) && *k != K::Unknown {
                    self.err(e.at, format!("{} is needed here, but this is {}", want.word(), k.word()));
                }
            }
            Ty::Made(_) if !matches!(want, K::List | K::Unknown) => self.err(e.at, format!("{} is needed here, but this is a list", want.word())),
            Ty::Item(_) if !matches!(want, K::Record | K::Unknown) => self.err(e.at, format!("{} is needed here, but this is a record (read one of its fields)", want.word())),
            Ty::Rec(..) if !matches!(want, K::Record | K::Unknown) => self.err(e.at, format!("{} is needed here, but this is a record (read one of its fields)", want.word())),
            Ty::Made(_) | Ty::Item(_) | Ty::Rec(..) => {}
        }
        ty
    }

    fn ty(&mut self, e: &Expr, want: K) -> Ty {
        match &e.kind {
            ExprKind::Nothing => Ty::K(K::Unknown),
            ExprKind::Num(_) => Ty::K(K::Num),
            ExprKind::Bool(_) => Ty::K(K::Bool),
            ExprKind::Text(parts) => {
                for p in parts {
                    if let TextPart::Expr(x) = p {
                        self.expr(x, K::Scalar);
                    }
                }
                Ty::K(K::Text)
            }
            ExprKind::Data(d) if self.in_fn => {
                self.err(e.at, format!("a fn reads only its parameters: pass `${d}` in, as `f(${d})`"));
                Ty::K(K::Unknown)
            }
            ExprKind::Data(d) => Ty::Data(Path { root: d.clone(), steps: Vec::new() }),
            ExprKind::Name(n) => {
                if let Some((_, l)) = self.locals.iter().rev().find(|(name, _)| name == n) {
                    return match l {
                        Local::Item(p) => Ty::Data(p.clone()),
                        Local::Index => Ty::K(K::Num),
                        Local::Made(m) => item_ty(m.clone()),
                        Local::K(k) => Ty::K(*k),
                        Local::Ty(t) => t.clone(),
                    };
                }
                if self.in_fn && n != "it" {
                    self.err(e.at, format!("a fn reads only its parameters: pass `{n}` in as one (`fn f(x, {n}) = …`)"));
                    return Ty::K(K::Unknown);
                }
                if let Some((k, _)) = self.states.get(n) {
                    return Ty::K(*k);
                }
                // `loading`: the host is still fetching the data the first time
                if n == "full" || n == "loading" {
                    return Ty::K(K::Bool);
                }
                // what the host tells: its clock and the widget's size (app pixels)
                // `fps`: the frames the host drew in the last second (0 on a page or the CLI)
                if matches!(n.as_str(), "now" | "width" | "height" | "fps") {
                    return Ty::K(K::Num);
                }
                if n == "it" {
                    self.err(e.at, "`it` is the item inside a list function, as in `filter($jobs, it.state == \"running\")`");
                    return Ty::K(K::Unknown);
                }
                let hint = if self.drop_row.as_ref() == Some(n) {
                    format!("`{n}` is a row's item, and a drop lands on the whole list: the row dragged is `ev.item` (its `drag=` value, as `drag={n}.id`), where it lands `ev.index`")
                } else if FLAG_WORDS.contains(&n.as_str()) || PROP_WORDS.contains(&n.as_str()) {
                    format!("`{n}` is not a property of this element")
                } else {
                    format!("unknown name `{n}`: data is written `${n}`")
                };
                self.err(e.at, hint);
                Ty::K(K::Unknown)
            }
            ExprKind::Field(base, f) => {
                let t = self.ty(base, K::Record);
                self.field_of(t, f, e.at)
            }
            ExprKind::Index(base, idx) => {
                // a state that holds a map: `open[a.id]` (a missing key reads as nothing: false)
                if let ExprKind::Name(n) = &base.kind {
                    if matches!(self.states.get(n), Some((K::Record, _))) && !self.locals.iter().any(|(l, _)| l == n) {
                        self.expr(idx, K::Scalar);
                        return Ty::K(K::Unknown);
                    }
                }
                let bt = self.ty(base, K::List);
                // a lookup (`by`): its key, the item it gives (or nothing)
                if let Ty::Made(Made::By(t)) = bt {
                    self.expr(idx, K::Scalar);
                    return *t;
                }
                self.expr(idx, K::Num);
                match bt {
                    Ty::Data(mut p) => {
                        // a written place (`c[0]`): that member's own kind (a row of values)
                        p.steps.push(match idx.kind {
                            ExprKind::Num(n) if n >= 0.0 && n.fract() == 0.0 && n < 64.0 => Step::At(n as usize),
                            _ => Step::Item,
                        });
                        Ty::Data(p)
                    }
                    Ty::K(K::Unknown) => Ty::K(K::Unknown),
                    Ty::K(K::List) => Ty::K(K::Unknown),
                    Ty::Made(m) => item_ty(m),
                    Ty::Item(_) | Ty::Rec(..) => {
                        self.err(e.at, "`[ ]` picks an item of a list, but this is a record");
                        Ty::K(K::Unknown)
                    }
                    Ty::K(k) => {
                        self.err(e.at, format!("`[ ]` picks an item of a list from the data, but this is {}", k.word()));
                        Ty::K(K::Unknown)
                    }
                }
            }
            ExprKind::Neg(x) => {
                self.expr(x, K::Num);
                Ty::K(K::Num)
            }
            ExprKind::Not(x) => {
                self.expr(x, K::Bool);
                Ty::K(K::Bool)
            }
            ExprKind::Bin(BinOp::Else, l, r) => {
                // `a ?? b`: either; what the first gives (a place in the data may then be missing)
                let a = self.expr(l, want);
                if let Ty::Data(p) = &a {
                    self.optional(p);
                }
                self.expr(r, want);
                a
            }
            // `+` on lists joins them: `added + [q]`
            ExprKind::Bin(BinOp::Add, l, r) if self.is_list(l) || self.is_list(r) => {
                let a = self.expr(l, K::List);
                self.expr(r, K::List);
                self.list_of(a)
            }
            // `+` with text on a side joins them as text: `$name + " bed"`
            ExprKind::Bin(BinOp::Add, l, r) if is_text(l) || is_text(r) => {
                self.expr(l, K::Scalar);
                self.expr(r, K::Scalar);
                Ty::K(K::Text)
            }
            ExprKind::Bin(op, l, r) => match op {
                BinOp::Else => unreachable!(),
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => {
                    self.expr(l, K::Num);
                    self.expr(r, K::Num);
                    Ty::K(K::Num)
                }
                BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                    self.expr(l, K::Num);
                    self.expr(r, K::Num);
                    Ty::K(K::Bool)
                }
                BinOp::Eq | BinOp::Ne => {
                    self.expr(l, K::Scalar);
                    self.expr(r, K::Scalar);
                    Ty::K(K::Bool)
                }
                BinOp::And | BinOp::Or => {
                    self.expr(l, K::Bool);
                    self.expr(r, K::Bool);
                    Ty::K(K::Bool)
                }
            },
            ExprKind::Cond(then, cond, other) => {
                self.expr(cond, K::Bool);
                let a = self.expr(then, want);
                self.expr(other, want);
                match a {
                    Ty::K(k) => Ty::K(k),
                    // a list either way (`split(a, "|") if c else split(b, "|")`): its items are the first's
                    // (in a `let`, nothing is wanted yet: a list or a record stays one, its items the
                    // first's: `let rows = reverse(byText) if desc else byNum`)
                    Ty::Data(_) | Ty::Made(_) if want == K::List || want == K::Unknown => a,
                    Ty::Rec(..) | Ty::Item(_) if want == K::Record || want == K::Unknown => a,
                    Ty::Data(_) | Ty::Made(_) | Ty::Item(_) | Ty::Rec(..) => Ty::K(if want == K::Unknown { K::Scalar } else { want }),
                }
            }
            ExprKind::Call(name, args) if self.widget.fns.iter().any(|f| &f.name == name) => {
                let w = self.widget;
                let f = w.fns.iter().find(|f| &f.name == name).unwrap();
                if args.len() != f.params.len() {
                    self.err(e.at, format!("`{name}` takes {} value{} ({}), not {}", f.params.len(), if f.params.len() == 1 { "" } else { "s" }, f.params.join(", "), args.len()));
                    return Ty::K(K::Unknown);
                }
                // the body with its parameters the arguments' kinds, and nothing else in view
                let tys: Vec<Ty> = args.iter().map(|a| self.expr(a, K::Unknown)).collect();
                let locals = std::mem::replace(&mut self.locals, f.params.iter().cloned().zip(tys.into_iter().map(Local::Ty)).collect());
                let was = std::mem::replace(&mut self.in_fn, true);
                let t = self.ty(&f.body, want);
                self.locals = locals;
                self.in_fn = was;
                t
            }
            ExprKind::Call(name, args) => self.call(e.at, name, args),
            ExprKind::Rec(fields) => Ty::Rec(fields.iter().map(|(k, x)| (k.clone(), self.expr(x, K::Unknown))).collect(), None),
            ExprKind::List(items) => {
                let mut first = None;
                for x in items {
                    let t = self.expr(x, K::Unknown);
                    first.get_or_insert(t);
                }
                Ty::Made(Made::Of(Box::new(first.unwrap_or(Ty::K(K::Unknown)))))
            }
            ExprKind::Fn(n, _) => {
                self.err(e.at, format!("`{n} => …` names the item of a list function, as in `map($cards, {n} => {n}.title)`"));
                Ty::K(K::Unknown)
            }
        }
    }

    /// Whether an expression is a list, as far as known before checking it (for `+`).
    fn is_list(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::List(_) => true,
            ExprKind::Call(n, _) => matches!(n.as_str(), "filter" | "sort" | "map" | "concat" | "take" | "skip" | "slice" | "reverse" | "unique" | "split" | "keys"),
            ExprKind::Bin(BinOp::Add, l, r) => self.is_list(l) || self.is_list(r),
            ExprKind::Name(n) => match self.locals.iter().rev().find(|(name, _)| name == n) {
                Some((_, Local::Ty(t))) => matches!(t, Ty::Made(_) | Ty::K(K::List)) || matches!(t, Ty::Data(p) if self.kind_at(p) == K::List),
                Some(_) => false,
                None => matches!(self.states.get(n), Some((K::List, _))),
            },
            ExprKind::Data(_) | ExprKind::Field(..) => {
                // a place in the data already used as a list
                let mut steps = Vec::new();
                let mut x = e;
                loop {
                    match &x.kind {
                        ExprKind::Field(b, f) => {
                            steps.push(Step::Field(f.clone()));
                            x = b;
                        }
                        ExprKind::Data(d) => {
                            steps.reverse();
                            return self.kind_at(&Path { root: d.clone(), steps }) == K::List;
                        }
                        _ => return false,
                    }
                }
            }
            _ => false,
        }
    }

    /// The list a list expression's type stands for (made lists keep their items).
    fn list_of(&self, t: Ty) -> Ty {
        match t {
            Ty::Data(p) => {
                let mut p = p;
                p.steps.push(Step::Item);
                Ty::Made(Made::Of(Box::new(Ty::Data(p))))
            }
            Ty::Made(m) => Ty::Made(m),
            _ => Ty::Made(Made::Of(Box::new(Ty::K(K::Unknown)))),
        }
    }

    /// A field of a value: `.f` read from what an expression gave.
    fn field_of(&mut self, t: Ty, f: &str, at: Span) -> Ty {
        let f = &f.to_string();
        match t {
            Ty::Data(mut p) => {
                p.steps.push(Step::Field(f.clone()));
                Ty::Data(p)
            }
            Ty::K(K::Unknown) => Ty::K(K::Unknown),
            Ty::Rec(fields, base) => match (fields.iter().find(|(k, _)| k == f), base) {
                (Some((_, t)), _) => t.clone(),
                // the record it was made from
                (None, Some(b)) => self.field_of(*b.clone(), f, at),
                (None, None) => {
                    let has: Vec<String> = fields.iter().map(|(k, _)| format!("`{k}`")).collect();
                    self.err(at, format!("`.{f}`: this record has {}", if has.is_empty() { "no fields".into() } else { has.join(", ") }));
                    Ty::K(K::Unknown)
                }
            },
            Ty::Item(m) => match (&m, f.as_str()) {
                (Made::Group(_), "key") => Ty::K(K::Scalar),
                (Made::Group(p), "items") => Ty::Data(p.clone()),
                (Made::Group(_), "count") => Ty::K(K::Num),
                (Made::Entries, "key") => Ty::K(K::Text),
                (Made::Entries, "value") => Ty::K(K::Unknown),
                (Made::Flat(_), "depth" | "kids") => Ty::K(K::Num),
                (Made::Flat(_), "open") => Ty::K(K::Bool),
                (Made::Walk, "path" | "kind" | "dotted" | "preview" | "parent") => Ty::K(K::Text),
                (Made::Walk, "depth" | "kids") => Ty::K(K::Num),
                // `hit`: the row matched the search itself (not only kept for a row under it)
                (Made::Walk, "open" | "hit") => Ty::K(K::Bool),
                (Made::Walk, "key" | "value") => Ty::K(K::Scalar),
                (Made::Flat(p), _) => {
                    let mut p = p.clone();
                    p.steps.push(Step::Field(f.clone()));
                    Ty::Data(p)
                }
                (m, _) => {
                    let has = match m {
                        Made::Group(_) => "key, items and count",
                        Made::Entries => "key and value",
                        Made::Walk => "key, path, dotted, parent, depth, kind, value, preview, kids, open and hit",
                        _ => "no fields",
                    };
                    self.err(at, format!("`.{f}`: this record has {has}"));
                    Ty::K(K::Unknown)
                }
            },
            Ty::Made(_) => {
                self.err(at, format!("`.{f}` reads a field of a record, but this is a list"));
                Ty::K(K::Unknown)
            }
            // a map (a state `{}`, a record made here): its field, whatever it holds
            Ty::K(K::Record) => Ty::K(K::Unknown),
            Ty::K(k) => {
                self.err(at, format!("`.{f}` reads a field of a record, but this is {}", k.word()));
                Ty::K(K::Unknown)
            }
        
        }
    }

    /// What an item of a list expression is, for a loop or a list function's `it`.
    fn item_of(&mut self, list: &Expr, what: &str) -> Option<Local> {
        match self.expr(list, K::List) {
            Ty::Data(mut p) => {
                p.steps.push(Step::Item);
                Some(Local::Item(p))
            }
            Ty::Made(Made::Of(t)) => Some(Local::Ty(*t)),
            Ty::Made(Made::By(_)) => {
                self.err(list.at, "a lookup made with `by` is read with its key (`sizes[r.path]`): go over the list it was made from");
                None
            }
            Ty::Made(m) => Some(Local::Made(m)),
            // a list state: its items are not known before it is filled
            Ty::K(K::List) => Some(Local::K(K::Unknown)),
            Ty::K(K::Unknown) => None,
            _ => {
                self.err(list.at, what);
                None
            }
        }
    }

    /// Checks `x` with `it` the item `item` (a list function's key or condition).
    fn with_it(&mut self, item: &Option<Local>, x: &Expr, want: K) -> Ty {
        let mark = self.locals.len();
        // `c => …` names the item; `it` stays the outer list function's
        let (name, x) = match &x.kind {
            ExprKind::Fn(n, body) => (n.clone(), &**body),
            _ => ("it".to_string(), x),
        };
        if let Some(l) = item {
            self.locals.push((name, l.clone()));
        } else {
            self.locals.push((name, Local::K(K::Unknown)));
        }
        let t = self.expr(x, want);
        self.locals.truncate(mark);
        t
    }

    fn call(&mut self, at: Span, name: &str, args: &[Expr]) -> Ty {
        let n = args.len();
        let uses_it = |x: &Expr| crate::syntax::mentions_name(x, "it");
        // a list function's first argument: the list; the type it keeps
        let list_ty = |c: &mut Self, x: &Expr| -> (Ty, Option<Local>) {
            let t = c.expr(x, K::List);
            let item = match &t {
                Ty::Data(p) => {
                    let mut p = p.clone();
                    p.steps.push(Step::Item);
                    Some(Local::Item(p))
                }
                Ty::Made(Made::Of(t)) => Some(Local::Ty((**t).clone())),
                Ty::Made(Made::By(_)) => {
                    c.err(x.at, "a lookup made with `by` is read with its key, `sizes[r.path]`; keep the list for `{name}`");
                    None
                }
                Ty::Made(m) => Some(Local::Made(m.clone())),
                Ty::K(K::Unknown) | Ty::K(K::List) => None,
                _ => {
                    c.err(x.at, format!("`{name}` takes a list first"));
                    None
                }
            };
            (t, item)
        };
        match (name, n) {
            ("len", 1) => {
                // a list's items, or a text's letters; data not yet known to be text is a list
                // (an item of a list not yet known: either, `max($lines, len(it))`)
                if let Ty::Data(p) = self.ty(&args[0], K::Unknown) {
                    let known = self.kind_at(&p);
                    if !(known == K::Unknown && matches!(p.steps.last(), Some(Step::Item))) {
                        let want = if matches!(known, K::Unknown | K::List) { K::List } else { K::Text };
                        self.constrain(&p, want, args[0].at);
                    }
                }
                return Ty::K(K::Num);
            }
            ("sum" | "max" | "min", 1) => {
                let (_, item) = list_ty(self, &args[0]);
                if let Some(Local::Item(p)) = item {
                    self.constrain(&p, K::Num, args[0].at);
                }
            }
            ("sum" | "max" | "min", 2) if uses_it(&args[1]) => {
                let (_, item) = list_ty(self, &args[0]);
                self.with_it(&item, &args[1], K::Num);
            }
            ("max" | "min", n) if n >= 2 => {
                for a in args {
                    self.expr(a, K::Num);
                }
            }
            // a value by a walk row's path: `get($doc, r.path)`
            ("get", 2) => {
                self.expr(&args[0], K::Unknown);
                self.expr(&args[1], K::Scalar);
                return Ty::K(K::Unknown);
            }
            ("floor" | "ceil", 1) => {
                self.expr(&args[0], K::Num);
            }
            ("round", 1 | 2) => {
                for a in args {
                    self.expr(a, K::Num);
                }
            }
            // a time as the host's clock shows it (`clock(local(now))`): day, clock and weekday
            // read it as they read UTC
            ("local", 1) => {
                self.expr(&args[0], K::Num);
            }
            // a text's width in pixels (`measure(t, "small")`)
            ("measure", 1 | 2) => {
                self.expr(&args[0], K::Scalar);
                if let Some(a) = args.get(1) {
                    self.expr(a, K::Text);
                }
            }
            // how many of a list of widths fit in a room (`fit(map(tabs, measure(it.name) + 20), width, 4)`)
            ("fit", 2 | 3) => {
                let (_, item) = list_ty(self, &args[0]);
                if let Some(Local::Item(p)) = item {
                    self.constrain(&p, K::Num, args[0].at);
                }
                for a in &args[1..] {
                    self.expr(a, K::Num);
                }
            }
            // a number from 0 to 1 that depends only on its value (`random(floor(now / 3))`)
            // a Markdown text's lines as rows to draw (`list b in md_blocks($lines)`)
            // (`md_doc(text)`: a whole Markdown text's blocks, as `markdown` draws them)
            ("md_blocks", 1 | 2) | ("md_doc", 1) => {
                if name == "md_doc" {
                    self.expr(&args[0], K::Scalar);
                } else {
                    if let Some(w) = args.get(1) {
                        self.expr(w, K::Bool);
                    }
                    let (_, item) = list_ty(self, &args[0]);
                    if let Some(Local::Item(p)) = item {
                        self.constrain(&p, K::Text, args[0].at);
                    }
                }
                let k = |k: K| Ty::K(k);
                let row = Ty::Rec(
                    vec![
                        ("kind".into(), k(K::Text)),
                        ("text".into(), k(K::Text)),
                        ("level".into(), k(K::Num)),
                        ("lang".into(), k(K::Text)),
                        ("done".into(), k(K::Bool)),
                        ("cells".into(), Ty::Made(Made::Texts)),
                        ("header".into(), k(K::Bool)),
                        ("align".into(), Ty::Made(Made::Texts)),
                        ("number".into(), k(K::Num)),
                        // `md_blocks(lines, true)`: a code block's lines, a table's rows
                        ("lines".into(), Ty::Made(Made::Texts)),
                        ("rows".into(), Ty::Made(Made::Of(Box::new(Ty::Rec(vec![("cells".into(), Ty::Made(Made::Texts)), ("header".into(), k(K::Bool))], None))))),
                        // (a table's columns: their widths, and the least they give way to)
                        ("cols".into(), Ty::Made(Made::Of(Box::new(Ty::Rec(vec![("width".into(), k(K::Num)), ("least".into(), k(K::Num))], None))))),
                    ],
                    None,
                );
                return Ty::Made(Made::Of(Box::new(row)));
            }
            ("random", 1) => {
                self.expr(&args[0], K::Scalar);
            }
            ("when", 1) => {
                self.expr(&args[0], K::Num);
                return Ty::K(K::Text);
            }
            ("past", 1) => {
                self.expr(&args[0], K::Num);
                return Ty::K(K::Bool);
            }
            ("slice", 3) => {
                let (t, _) = list_ty(self, &args[0]);
                self.expr(&args[1], K::Num);
                self.expr(&args[2], K::Num);
                return t;
            }
            ("take" | "skip", 2) => {
                let (t, _) = list_ty(self, &args[0]);
                self.expr(&args[1], K::Num);
                return t;
            }
            ("reverse", 1) => return list_ty(self, &args[0]).0,
            ("unique", 1) => {
                let (t, item) = list_ty(self, &args[0]);
                if let Some(Local::Item(p)) = item {
                    self.constrain(&p, K::Scalar, args[0].at);
                }
                return t;
            }
            ("unique", 2) => {
                let (t, item) = list_ty(self, &args[0]);
                self.with_it(&item, &args[1], K::Scalar);
                return t;
            }
            // a key, or a list of keys written out (`[it.done, lower(it.text)]`): by the first, then the next
            ("sort", 2 | 3) => {
                let (t, item) = list_ty(self, &args[0]);
                match &args[1].kind {
                    ExprKind::List(keys) => {
                        for k in keys {
                            self.with_it(&item, k, K::Scalar);
                        }
                    }
                    _ => {
                        self.with_it(&item, &args[1], K::Scalar);
                    }
                }
                if n == 2 {
                    return t;
                }
                if !matches!(&args[2].kind, ExprKind::Name(w) if w == "desc" || w == "asc") {
                    self.err(args[2].at, "`sort`'s third word is `desc` (largest first) or `asc`");
                }
                return t;
            }
            ("map", 2) => {
                let (_, item) = list_ty(self, &args[0]);
                let t = self.with_it(&item, &args[1], K::Unknown);
                return Ty::Made(Made::Of(Box::new(t)));
            }
            ("merge", n) if n >= 2 => {
                // later fields win; a field not set here is the first record's
                let mut base = None;
                let mut fields: Vec<(String, Ty)> = Vec::new();
                for a in args {
                    match self.expr(a, K::Record) {
                        Ty::Rec(fs, b) => {
                            if base.is_none() {
                                base = b;
                            }
                            for (k, t) in fs {
                                fields.retain(|f| f.0 != k);
                                fields.push((k, t));
                            }
                        }
                        t if base.is_none() && fields.is_empty() => base = Some(Box::new(t)),
                        _ => {}
                    }
                }
                return Ty::Rec(fields, base);
            }
            ("concat", n) if n >= 1 => {
                let mut first = None;
                for a in args {
                    let t = self.expr(a, K::List);
                    first.get_or_insert(t);
                }
                return self.list_of(first.unwrap_or(Ty::K(K::Unknown)));
            }
            ("filter", 2) => {
                let (t, item) = list_ty(self, &args[0]);
                self.with_it(&item, &args[1], K::Bool);
                return t;
            }
            ("count", 1) => {
                list_ty(self, &args[0]);
            }
            ("count", 2) | ("index", 2) => {
                let (_, item) = list_ty(self, &args[0]);
                self.with_it(&item, &args[1], K::Bool);
            }
            // `justify(list, it.w / it.h, room, height, gap)`: rows of pictures as wide as the
            // room, {items: [{item, w, h}], h}
            ("justify", 5) => {
                let (_, item) = list_ty(self, &args[0]);
                self.with_it(&item, &args[1], K::Num);
                for a in &args[2..] {
                    self.expr(a, K::Num);
                }
                let t = match item {
                    Some(Local::Item(p)) => Ty::Data(p),
                    Some(Local::Ty(t)) => t,
                    Some(Local::Made(m)) => item_ty(m),
                    _ => Ty::K(K::Unknown),
                };
                let cell = Ty::Rec(vec![("item".into(), t), ("w".into(), Ty::K(K::Num)), ("h".into(), Ty::K(K::Num))], None);
                let row = Ty::Rec(vec![("items".into(), Ty::Made(Made::Of(Box::new(cell)))), ("h".into(), Ty::K(K::Num))], None);
                return Ty::Made(Made::Of(Box::new(row)));
            }
            // `pack(events, it.start, it.end)`: each item in the lowest lane free at its start
            ("pack", 3) => {
                let (_, item) = list_ty(self, &args[0]);
                self.with_it(&item, &args[1], K::Num);
                self.with_it(&item, &args[2], K::Num);
                let t = match item {
                    Some(Local::Item(p)) => Ty::Data(p),
                    Some(Local::Ty(t)) => t,
                    Some(Local::Made(m)) => item_ty(m),
                    _ => Ty::K(K::Unknown),
                };
                let n = || Ty::K(K::Num);
                return Ty::Made(Made::Of(Box::new(Ty::Rec(vec![("item".into(), t), ("lane".into(), n()), ("lanes".into(), n()), ("of".into(), n())], None))));
            }
            // `lanes(log, it.hash, it.parents)`: a commit graph's lanes, a row per commit
            ("lanes", 3) => {
                let (_, item) = list_ty(self, &args[0]);
                self.with_it(&item, &args[1], K::Scalar);
                self.with_it(&item, &args[2], K::Unknown);
                let t = match item {
                    Some(Local::Item(p)) => Ty::Data(p),
                    Some(Local::Ty(t)) => t,
                    Some(Local::Made(m)) => item_ty(m),
                    _ => Ty::K(K::Unknown),
                };
                let n = || Ty::K(K::Num);
                let line = Ty::Rec(vec![("x1".into(), n()), ("y1".into(), n()), ("x2".into(), n()), ("y2".into(), n()), ("color".into(), n())], None);
                let row = Ty::Rec(vec![("item".into(), t), ("col".into(), n()), ("color".into(), n()), ("width".into(), n()), ("lines".into(), Ty::Made(Made::Of(Box::new(line))))], None);
                return Ty::Made(Made::Of(Box::new(row)));
            }
            // `by(list, it.key)`: a lookup by key, `sizes[r.path].size` (the first item of a key)
            ("by", 2) => {
                let (_, item) = list_ty(self, &args[0]);
                self.with_it(&item, &args[1], K::Scalar);
                let t = match item {
                    Some(Local::Item(p)) => Ty::Data(p),
                    Some(Local::Ty(t)) => t,
                    Some(Local::Made(m)) => item_ty(m),
                    _ => Ty::K(K::Unknown),
                };
                return Ty::Made(Made::By(Box::new(t)));
            }
            ("group", 2) => {
                let (t, item) = list_ty(self, &args[0]);
                self.with_it(&item, &args[1], K::Scalar);
                return match t {
                    Ty::Data(p) => Ty::Made(Made::Group(p)),
                    _ => {
                        self.err(args[0].at, "`group` takes a list from the data");
                        Ty::K(K::Unknown)
                    }
                };
            }
            // a list of lists as one list: `flatten(map($cols, it.cards))`
            ("flatten", 1) => {
                let (_, item) = list_ty(self, &args[0]);
                let inner = match item {
                    Some(Local::Item(p)) => Ty::Data(p),
                    Some(Local::Ty(t)) => t,
                    Some(Local::Made(m)) => item_ty(m),
                    _ => Ty::K(K::Unknown),
                };
                return match inner {
                    Ty::Data(mut p) => {
                        self.constrain(&p, K::List, args[0].at);
                        p.steps.push(Step::Item);
                        Ty::Made(Made::Of(Box::new(Ty::Data(p))))
                    }
                    Ty::Made(Made::Of(t)) => Ty::Made(Made::Of(t)),
                    Ty::Made(m) => Ty::Made(m),
                    _ => Ty::Made(Made::Of(Box::new(Ty::K(K::Unknown)))),
                };
            }
            ("abs" | "sqrt", 1) => {
                self.expr(&args[0], K::Num);
            }
            ("flatten", 2 | 3) => {
                let (t, item) = list_ty(self, &args[0]);
                self.with_it(&item, &args[1], K::List);
                if n == 3 {
                    self.with_it(&item, &args[2], K::Unknown);
                }
                return match t {
                    Ty::Data(mut p) => {
                        p.steps.push(Step::Item);
                        Ty::Made(Made::Flat(p))
                    }
                    _ => {
                        self.err(args[0].at, "`flatten` takes a list from the data");
                        Ty::K(K::Unknown)
                    }
                };
            }
            ("walk", 1..=4) => {
                self.expr(&args[0], K::Unknown);
                // open, then match: what `it` (a row) is open by, and which rows a search keeps
                // (`true`: no search); then the order of each level's members
                for a in &args[1..] {
                    self.with_it(&Some(Local::Made(Made::Walk)), a, K::Unknown);
                }
                return Ty::Made(Made::Walk);
            }
            ("keys" | "entries", 1) => {
                self.expr(&args[0], K::Record);
                return Ty::Made(if name == "keys" { Made::Texts } else { Made::Entries });
            }
            ("has", 2) => {
                let (_, item) = list_ty(self, &args[0]);
                if let Some(Local::Item(p)) = item {
                    self.constrain(&p, K::Scalar, args[0].at);
                }
                self.expr(&args[1], K::Scalar);
                return Ty::K(K::Bool);
            }
            ("split", 2) => {
                self.expr(&args[0], K::Scalar);
                self.expr(&args[1], K::Scalar);
                return Ty::Made(Made::Texts);
            }
            ("join", 2) => {
                let (_, item) = list_ty(self, &args[0]);
                if let Some(Local::Item(p)) = item {
                    self.constrain(&p, K::Scalar, args[0].at);
                }
                self.expr(&args[1], K::Scalar);
                return Ty::K(K::Text);
            }
            // mark(text, q): the text for an `md` text, q's matches (any case) as ==marks==
            ("mark", 2) => {
                self.expr(&args[0], K::Scalar);
                self.expr(&args[1], K::Scalar);
                return Ty::K(K::Text);
            }
            ("starts" | "ends" | "contains", 2) => {
                self.expr(&args[0], K::Scalar);
                self.expr(&args[1], K::Scalar);
                return Ty::K(K::Bool);
            }
            // `string` takes anything: null is "null" (a JSON explorer's values), a list or record
            // its JSON
            ("string", 1) => {
                self.expr(&args[0], K::Unknown);
                return Ty::K(K::Text);
            }
            ("lower" | "upper" | "trim", 1) => {
                self.expr(&args[0], K::Scalar);
                return Ty::K(K::Text);
            }
            ("day" | "clock", 1) => {
                self.expr(&args[0], K::Num);
                return Ty::K(K::Text);
            }
            ("replace", 3) => {
                for a in args {
                    self.expr(a, K::Scalar);
                }
                return Ty::K(K::Text);
            }
            ("substring", 2 | 3) => {
                self.expr(&args[0], K::Scalar);
                for a in &args[1..] {
                    self.expr(a, K::Num);
                }
                return Ty::K(K::Text);
            }
            // a number as text with `digits` decimals ("1.0", "12.5": a column's points line up)
            ("fixed", 2) => {
                self.expr(&args[0], K::Num);
                self.expr(&args[1], K::Num);
                return Ty::K(K::Text);
            }
            ("pad", 2 | 3) => {
                self.expr(&args[0], K::Scalar);
                self.expr(&args[1], K::Num);
                if let Some(f) = args.get(2) {
                    self.expr(f, K::Scalar);
                }
                return Ty::K(K::Text);
            }
            ("date", 3) => {
                for a in args {
                    self.expr(a, K::Num);
                }
                return Ty::K(K::Num);
            }
            ("number" | "date", 1) => {
                self.expr(&args[0], K::Scalar);
            }
            ("days" | "weekday", 1) => {
                self.expr(&args[0], K::Num);
            }
            _ => {
                let how = match name {
                    "len" => "len(list or text)",
                    "sum" => "sum(list of numbers) or sum(list, it.size)",
                    "max" => "max(list), max(list, it.cpu) or max(a, b, …)",
                    "min" => "min(list), min(list, it.cpu) or min(a, b, …)",
                    "when" => "when(unix time), as in `\"resets {when($resets_at)}\"`",
                    "past" => "past(unix time), as in `\"over\" if past($ends_at) else …`",
                    "starts" | "ends" | "contains" => "starts(text, part), ends(text, part) or contains(text, part)",
                    "mark" => "mark(text, q): the text for an `md` text, each match of q (any case) marked: `text mark(l, q) md`",
                    "slice" => "slice(list, from, to): the items from `from` up to `to`, not included",
                    "take" | "skip" => "take(list, n) or skip(list, n)",
                    "sort" => "sort(list, it.field) or sort(list, it.field, desc)",
                    "filter" => "filter(list, condition with it), as in `filter($jobs, it.state == \"running\")`",
                    "count" | "index" => "count(list) or count(list, condition with it); index(list, condition)",
                    "group" => "group(list, it.field): records {key, items, count}",
                    "by" => "by(list, it.key): a lookup read with [key], as in `by($sizes, it.path)[r.path]`",
                    "flatten" => "flatten(list, it.children) or flatten(list, it.children, open[it.id])",
                    "walk" => "walk(value), walk(value, open[it.path]), walk(value, open, match) or walk(value, open, true, order): a row per member of any JSON value, {key, path, depth, kind, value, kids, open, hit}; with match only the rows it holds for and their ancestors (open)",
                    "unique" | "reverse" => "unique(list) or unique(list, it.field); reverse(list)",
                    "keys" | "entries" => "keys(record) or entries(record): {key, value}",
                    "has" => "has(list, value)",
                    "split" | "join" => "split(text, separator) or join(list, separator)",
                    "replace" | "substring" | "pad" => "replace(text, old, new), substring(text, from, to), pad(value, width, \"0\")",
                    "lower" | "upper" | "trim" | "string" | "number" => "lower(text), upper(text), trim(text), string(value) or number(text)",
                    "date" | "day" | "clock" | "weekday" | "days" => "date(\"2026-11-28T10:30\") → unix time (UTC without a zone); date(y, m, d) the same from numbers (m + 1, d 0: a month on, its last day); day(t) \"2026-11-28\", clock(t) \"10:30\", weekday(t) 1 (Monday) to 7; days(n): n days in seconds",
                    "measure" | "fit" => "measure(text) or measure(text, \"small\"): its width in pixels; fit(widths, room) or fit(widths, room, gap): how many fit",
                    "fixed" => "fixed(number, digits): the number as text with that many decimals, fixed(1, 1) \"1.0\"",
                    "pack" => "pack(list, it.start, it.end): a row per item, {item, lane, lanes, of}: the lowest lane free at its start (an end is not taken), how many lanes all use, how many its overlapping group uses",
                    _ => "round(number) or round(number, digits)",
                };
                self.err(at, format!("`{name}` is written {how}"));
            }
        }
        Ty::K(K::Num)
    }
}

const FLAG_WORDS: [&str; 10] = ["strong", "muted", "big", "huge", "small", "good", "bad", "accent", "clip", "mono"];
const PROP_WORDS: [&str; 7] = ["gap", "width", "height", "max", "selected", "wrap", "icon"];

/// Narrows one node; on a clash returns what it was and where that was decided.
fn narrow(node: &mut Shape, want: K, at: Span) -> Result<(), (K, Span)> {
    let have = node.kind;
    let next = match (have, want) {
        (h, w) if h == w => return Ok(()),
        (_, K::Unknown) => return Ok(()),
        (K::Unknown, w) => w,
        (K::Scalar, w @ (K::Num | K::Text | K::Bool)) => w,
        (K::Num | K::Text | K::Bool, K::Scalar) => return Ok(()),
        _ => return Err((have, node.at)),
    };
    node.kind = next;
    node.at = at;
    Ok(())
}

/// Checks data against the inferred form. Errors name the place, as in `items[2].value`.
pub fn validate(shape: &Shape, data: &Value) -> Vec<String> {
    let mut errs = Vec::new();
    if !matches!(data, Value::Obj(_)) {
        errs.push(format!("the data must be a record ({{...}}), not {}", data.kind()));
        return errs;
    }
    for (k, v) in &shape.fields {
        match data.get(k) {
            Some(Value::Null) | None if v.optional => {}
            Some(x) => walk(v, x, k, &mut errs),
            None => errs.push(format!("data: `{k}` is missing ({}, used at {})", v.kind.word(), v.at)),
        }
    }
    errs
}

fn walk(shape: &Shape, v: &Value, place: &str, errs: &mut Vec<String>) {
    if errs.len() >= 20 {
        return;
    }
    let ok = match (shape.kind, v) {
        (K::Unknown, _) => true,
        (K::Scalar, Value::Num(_) | Value::Str(_) | Value::Bool(_)) => true,
        (K::Num, Value::Num(_)) | (K::Text, Value::Str(_)) | (K::Bool, Value::Bool(_)) => true,
        (K::List, Value::List(items)) => {
            if let Some(item) = &shape.item {
                for (i, x) in items.iter().enumerate() {
                    walk(item, x, &format!("{place}[{i}]"), errs);
                }
            }
            // read by place (`c[0]`, `c[3]`): each its own kind
            for (k, s) in &shape.fields {
                let Ok(i) = k.parse::<usize>() else { continue };
                // a list may be shorter: a place past its end reads as nothing
                if let Some(x) = items.get(i).filter(|x| !matches!(x, Value::Null)) {
                    walk(s, x, &format!("{place}[{i}]"), errs);
                }
            }
            true
        }
        (K::Record, Value::Obj(_)) => {
            for (k, s) in &shape.fields {
                match v.get(k) {
                    Some(Value::Null) | None if s.optional => {}
                    Some(x) => walk(s, x, &format!("{place}.{k}"), errs),
                    None => errs.push(format!("data: `{place}.{k}` is missing ({}, used at {})", s.kind.word(), s.at)),
                }
            }
            true
        }
        _ => false,
    };
    if !ok {
        let shown = match v {
            Value::Str(s) => format!(" \"{}\"", s.chars().take(30).collect::<String>()),
            Value::Num(_) | Value::Bool(_) => format!(" {}", v.display()),
            _ => String::new(),
        };
        errs.push(format!("data: `{place}` should be {} (used at {}), got {}{shown}", shape.kind.word(), shape.at, v.kind()));
    }
}

/// Whether an expression is text by its form alone: a quoted text, a function giving text, or a
/// `+` with such a side (`+` then joins text).
fn is_text(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Text(_) => true,
        ExprKind::Call(n, _) => matches!(n.as_str(), "lower" | "upper" | "trim" | "string" | "replace" | "substring" | "pad" | "fixed" | "day" | "clock" | "join" | "mark"),
        ExprKind::Bin(BinOp::Add, l, r) => is_text(l) || is_text(r),
        _ => false,
    }
}
