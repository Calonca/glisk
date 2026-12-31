//! Binding: the checked widget, its data and its current state give the shown tree, a plain tree
//! where every value is computed, every `for` expanded and every `if` decided. Targets draw it.

use crate::check::Checked;
use crate::json::{fmt_num, Value};
use crate::syntax::{Action, BinOp, Elem, Expr, ExprKind, Kind, TextPart, Word};
use crate::syntax;
use std::collections::BTreeMap;

/// What a click does, in this order: set a state (the host binds again), send a text or run an
/// action, open the widget full screen.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Click {
    /// Sets each `state` to its `value`.
    pub set: Vec<(String, Value)>,
    /// The host gives this text to the agent, as if the person had typed it.
    pub send: Option<String>,
    /// The host runs the package's action with the values appended (`refresh`: the source again).
    pub run: Option<(String, Vec<String>)>,
    /// The host shows the widget full screen.
    pub expand: bool,
    /// The host puts this text on the clipboard.
    pub copy: Option<String>,
}

impl Click {
    pub fn is_empty(&self) -> bool {
        self.set.is_empty() && self.send.is_none() && self.run.is_none() && !self.expand && self.copy.is_none()
    }

    fn put(&self, m: &mut BTreeMap<String, Value>) {
        if !self.set.is_empty() {
            m.insert("set".into(), Value::List(self.set.iter().map(|(state, value)| Value::obj(vec![("state", Value::s(state)), ("value", value.clone())])).collect()));
        }
        if let Some(text) = &self.send {
            m.insert("send".into(), Value::s(text));
        }
        if let Some((action, args)) = &self.run {
            m.insert("run".into(), Value::obj(vec![("action", Value::s(action)), ("args", Value::List(args.iter().map(Value::s).collect()))]));
        }
        if self.expand {
            m.insert("expand".into(), Value::Bool(true));
        }
        if let Some(c) = &self.copy {
            m.insert("copy".into(), Value::s(c));
        }
    }
}

/// What the host tells about how the widget is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Env {
    /// The host's clock (unix seconds), for `when` and `past`.
    pub now: Option<f64>,
    /// The widget's width in pixels: wrapped texts in a list's rows are split into lines at it
    /// (each row then has its own height `h`). Without it they stay one line.
    pub width: Option<f64>,
    /// Shown full screen: `full` is true.
    pub full: bool,
    /// The widget's height in pixels, for `height` in the layout (none: 0).
    pub height: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    /// `wrap`: over several lines instead of cut.
    Text { text: String, wrap: bool },
    /// `click`: an image that is clicked (a gallery's thumbnail).
    /// `zoom`: the state the host keeps to the zoom in % (0 fitted) and its value now; `pixels`:
    /// the picture's size (100% known).
    Image { path: String, pan: bool, click: Click, zoom: Option<(String, f64)>, pixels: Option<(f64, f64)> },
    Row { gap: f64, wrap: bool },
    Column { gap: f64 },
    Bar { value: f64, max: f64, seeks: bool, limit: Option<f64> },
    Chart { line: bool, values: Vec<f64>, max: f64 },
    /// Clicking does `click`.
    Button { label: String, click: Click, selected: bool },
    /// Clicking sets `state` to `!on`.
    Toggle { label: String, state: String, on: bool },
    /// A one-line text box holding `state`'s text; typing sets it, Enter does `enter`.
    Input { placeholder: String, state: String, value: String, enter: Click, lines: Option<f64> },
    /// A small labelled pill, with an icon from `icons::ICONS` or none.
    Chip { label: String, icon: Option<String> },
    Icon(String),
    /// A small round mark in its meaning colour; a ring with `hollow`.
    Dot,
    /// A list that scrolls; its children are its rows (`Item`), all one height. `height`: at most.
    List,
    /// One row of a list: a column of its children; clicking it does `click`.
    Item { click: Click, selected: bool, moves: Option<Click> },
    /// Shapes drawn in its own space (`width` × `height` of the node); `pan`: panned and zoomed.
    /// `row`: in a list's row (as tall as the row; `pw` its width in pixels once laid out).
    /// `zoom`: the state the host keeps to its zoom in % (0 fitted), and its value now.
    /// `draws`: lines are drawn on it with the pointer (`draw CLICK`); `drawn`: that click, bound
    /// for a line just drawn (env `drawn`), for the host to do.
    /// `max`: the most it zooms, in %; `view`: the map state kept to the part in view.
    Canvas { pan: bool, row: bool, zoom: Option<(String, f64)>, draws: bool, max: Option<f64>, world: bool, view: Option<String> },
    /// `stack`: its first child sizes the box; the rest overlay it filling its bounds, with empty
    /// space letting clicks pass through.
    Stack,
    /// `popover <bool>`: its first child what it hangs from, the rest floating under it while
    /// `open` (only then bound); the node's `click`: what a press outside them does.
    Popover { open: bool },
    /// A shape of a canvas, its geometry by name (`x`, `y`, `w`, `h`, `r`, `x1` …, `d`,
    /// `points`, `text`, `round`, `stroke`: its `width`).
    Shape { shape: &'static str, geo: Vec<(&'static str, Value)>, click: Click },
    /// `diff`: a git diff the host reads and draws (its files, hunks and keys), with the values
    /// it was given by name (`dir`, `range` or `base` and `head`, `file`, `files`, `side`, `wrap`,
    /// `all`). Nothing here reads git: a host without one shows `files`.
    Diff { attrs: Vec<(&'static str, Value)> },
}

/// A declared key: `key "tab" "next file" on file = file + 1`.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyBind {
    pub name: String,
    pub label: Option<String>,
    pub click: Click,
}

/// Which keys a host gives a list without the widget declaring them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nav {
    /// The first list whose rows are clicked: up/down (j/k) move to the next or previous row and
    /// do its click without `expand`; Enter does the full click (full screen only).
    Select,
    /// The first list whose rows are not clicked (else the select list): PgUp/PgDn, Home/End
    /// (g/G full screen) scroll it.
    Page,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// A list whose rows can differ in height by what they hold (an `if` on the row, or a `for`,
    /// stacked in a column): the host measures them, as wrapped ones.
    pub varies: bool,
    /// `kind@line`, then `#i` for each loop around it: `bar@6#2`.
    pub id: String,
    pub shown: Shown,
    /// Its behavioural words that hold (`hollow`, `rail`, …).
    pub words: Words,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub kids: Vec<Node>,
    /// The place in the data a text came from, as `pictures[2].caption` (for the agent's tools).
    pub from: Option<String>,
    /// The root's declared keys, in order (the first of a name wins).
    pub keys: Vec<KeyBind>,
    /// The root's `at TIME CLICK`s shown now: each time (unix seconds) and its click.
    pub timers: Vec<(f64, Click)>,
    /// The root's `when`s whose condition holds now, by id: the host does each one's click when
    /// it was not there the bind before.
    pub whens: Vec<(String, Click)>,
    /// A list's default keys.
    pub nav: Vec<Nav>,
    /// A list's row to keep at the top: the host scrolls there whenever it changes.
    pub at: Option<f64>,
    /// The tree's root: it carries the keys and the hints.
    is_root: bool,
    /// The root: the layout reads `width` or `height` (bind again when the size changes).
    pub sized: bool,
    /// A text's runs: coloured when it is code of a known language (tone), marked with `md`.
    pub runs: Option<Vec<crate::md::Run>>,
    /// A list's sideways scroll: its longest line in characters.
    pub scroll: Option<f64>,
    /// `scroll W from X`: where the sideways scroll starts.
    pub scroll_from: Option<f64>,
    /// `scroll W pan p`: the state the host keeps to the pan, and its value now.
    pub scroll_pan: Option<(String, f64)>,
    /// A list kept at its end as rows arrive, unless scrolled up.
    pub follow: bool,
    /// `ev.first`, `ev.last`: the states the host keeps to the rows in view, and their values now.
    pub seen: Vec<(String, String, f64)>,
    /// A list's one-line row height, kept when its rows were split to the host's width.
    pub rowh: Option<f64>,
    /// `hover`: the state set while the pointer is over it, and its value (a list's row: with
    /// its item); the host sets the state back to its first value when the pointer leaves.
    pub hover: Option<(String, Value)>,
    /// `hover px = at.x, py = at.y`: the states set where the pointer is (the host binds with
    /// the pointer's place and sets them; back to their first values when it leaves).
    pub point: Vec<String>,
    /// A list's row: the value it is dragged with (`drag`).
    pub drag: Option<Value>,
    /// A list that takes drops (`drop`).
    pub drops: bool,
    /// Bars without `max` share the scale of their loop; until the loop ends this is set.
    /// (`rowh` above is set by `layout::split_wrapped`.)
    auto_max: bool,
    src: (u32, u32),
    /// CSS attributes as bound (those that are a node's own field, as `gap`, moved there).
    pub css: BTreeMap<String, Value>,
    /// A list's `end`: the state the host keeps set to whether it is at its end, and its value now.
    pub end: Option<(String, bool)>,
    /// A wrapped text's `wrap N`: at most N lines, the last ending in "…".
    pub lines: Option<usize>,
    /// A canvas in a list's row: its width in pixels, as laid out at the host's width.
    pub pw: Option<f64>,
    /// A list's canvases drawn behind its rows (`rows`: `y` counts rows), each row drawing the
    /// part of them in its band.
    pub behind: Vec<Node>,
    /// A row's or column's click (`row … on tab = 1`): the box clicked as a whole.
    pub click: Option<Click>,
}

/// A node's behavioural words, as bound (their conditions held).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Words {
    pub scrolls: bool,
    pub hollow: bool,
    pub rail: bool,
    pub fixed: bool,
    pub center: bool,
    pub arrow: bool,
    pub primary: bool,
}

impl Node {
    /// A CSS attribute's text, when it is one.
    pub fn css_str(&self, k: &str) -> Option<&str> {
        match self.css.get(k) {
            Some(Value::Str(s)) => Some(s),
            _ => None,
        }
    }
    /// Bold: `font-weight` 600 or more (`strong`, `big`, `huge`).
    pub fn bold(&self) -> bool {
        self.css_num("font-weight").is_some_and(|w| w >= 600.0)
    }
    /// Fixed-width letters: `font-family="mono"` (`mono`).
    pub fn mono(&self) -> bool {
        self.css_str("font-family") == Some("mono")
    }
    /// Takes the room its row leaves, down to nothing: `flex` (or `flex-grow`) over 0 with
    /// `min-width=0` (`fill`). Without `min-width=0` it keeps its content's width at least.
    pub fn fills(&self) -> bool {
        self.css_num("flex").or(self.css_num("flex-grow")).is_some_and(|g| g > 0.0) && self.css_num("min-width") == Some(0.0)
    }
    /// A text that may be cut with "…" to its room: `text-overflow` (`clip`).
    pub fn clips(&self) -> bool {
        self.css.contains_key("text-overflow")
    }
    /// Set against the end of its room: `text-align="right"` (`right`).
    pub fn right(&self) -> bool {
        self.css_str("text-align") == Some("right")
    }
    /// Its colour's name (`color`), as "good" or "accent 40%".
    pub fn tone(&self) -> Option<&str> {
        self.css_str("color")
    }
    /// A CSS attribute's number (px, or a plain number), when it is one.
    pub fn css_num(&self, k: &str) -> Option<f64> {
        match self.css.get(k) {
            Some(Value::Num(x)) => Some(*x),
            _ => None,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self.shown {
            Shown::Text { .. } => "text",
            Shown::Image { .. } => "image",
            Shown::Row { .. } => "row",
            Shown::Popover { .. } => "popover",
            Shown::Column { .. } => "column",
            Shown::Stack => "stack",
            Shown::Bar { .. } => "bar",
            Shown::Chart { .. } => "chart",
            Shown::Button { .. } => "button",
            Shown::Toggle { .. } => "toggle",
            Shown::Input { .. } => "input",
            Shown::Chip { .. } => "chip",
            Shown::Icon(_) => "icon",
            Shown::Dot => "dot",
            Shown::List => "list",
            Shown::Item { .. } => "item",
            Shown::Canvas { .. } => "canvas",
            Shown::Shape { shape, .. } => shape,
            Shown::Diff { .. } => "diff",
        }
    }

    /// The shown tree as JSON, for targets outside Rust (Herdr's mod).
    pub fn to_value(&self) -> Value {
        let mut m: BTreeMap<String, Value> = BTreeMap::new();
        m.insert("id".into(), Value::s(&self.id));
        m.insert("k".into(), Value::s(self.kind()));
        if !self.css.is_empty() {
            m.insert("css".into(), Value::Obj(self.css.clone().into()));
        }
        if let Some((s, on)) = &self.end {
            m.insert("end".into(), Value::obj(vec![("state", Value::s(s)), ("on", Value::Bool(*on))]));
        }
        if let Some(v) = &self.drag {
            m.insert("drag".into(), v.clone());
        }
        if let Some(c) = &self.click {
            c.put(&mut m);
        }
        if self.drops {
            m.insert("drop".into(), Value::Bool(true));
        }
        if let Some((state, v)) = &self.hover {
            m.insert("hover".into(), Value::obj(vec![("state", Value::s(state)), ("value", v.clone())]));
        }
        if !self.point.is_empty() {
            m.insert("point".into(), Value::List(self.point.iter().map(Value::s).collect()));
        }
        match &self.shown {
            Shown::Text { text, wrap } => {
                m.insert("text".into(), Value::s(text));
                if let Some(runs) = &self.runs {
                    m.insert("runs".into(), runs_value(runs));
                }
                if *wrap {
                    m.insert("wrap".into(), Value::Bool(true));
                }
                if let Some(l) = self.lines {
                    m.insert("lines".into(), Value::Num(l as f64));
                }
            }
            Shown::Image { path: p, pan, click, zoom, pixels } => {
                m.insert("path".into(), Value::s(p));
                if *pan {
                    m.insert("pan".into(), Value::Bool(true));
                }
                click.put(&mut m);
                if let Some((s, v)) = zoom {
                    m.insert("zoom".into(), Value::obj(vec![("state", Value::s(s)), ("value", Value::Num(*v))]));
                }
                if let Some((w, h)) = pixels {
                    m.insert("pixels".into(), Value::List(vec![Value::Num(*w), Value::Num(*h)]));
                }
            }
            Shown::Row { gap, wrap } => {
                m.insert("gap".into(), Value::Num(*gap));
                if *wrap {
                    m.insert("wrap".into(), Value::Bool(true));
                }
            }
            Shown::Column { gap } => {
                m.insert("gap".into(), Value::Num(*gap));
            }
            Shown::Stack => {}
            Shown::Popover { open } => {
                m.insert("open".into(), Value::Bool(*open));
            }
            Shown::Bar { value, max, seeks, limit } => {
                m.insert("value".into(), Value::Num(*value));
                m.insert("max".into(), Value::Num(*max));
                if let Some(l) = limit {
                    m.insert("limit".into(), Value::Num(*l));
                }
                if *seeks {
                    m.insert("seek".into(), Value::Bool(true));
                }
            }
            Shown::Chart { line, values, max } => {
                m.insert("line".into(), Value::Bool(*line));
                m.insert("values".into(), Value::List(values.iter().map(|v| Value::Num(*v)).collect()));
                m.insert("max".into(), Value::Num(*max));
            }
            Shown::Button { label, click, selected } => {
                m.insert("label".into(), Value::s(label));
                click.put(&mut m);
                m.insert("selected".into(), Value::Bool(*selected));
            }
            Shown::Chip { label, icon } => {
                m.insert("label".into(), Value::s(label));
                if let Some(i) = icon {
                    m.insert("icon".into(), Value::s(i));
                }
            }
            Shown::Icon(name) => {
                m.insert("icon".into(), Value::s(name));
            }
            Shown::Dot => {}
            Shown::List => {
                // the reference layout's row height, so a host can size a short list before measuring
                if let Some(h) = self.rowh {
                    m.insert("rowh".into(), Value::Num(h));
                } else if let Some(first) = self.kids.first() {
                    m.insert("rowh".into(), Value::Num(crate::layout::row_height(first).round()));
                }
                if !self.nav.is_empty() {
                    m.insert("nav".into(), Value::List(self.nav.iter().map(|n| Value::s(if *n == Nav::Select { "select" } else { "page" })).collect()));
                }
                if let Some(a) = self.at {
                    m.insert("at".into(), Value::Num(a));
                }
                if let Some(x) = self.scroll {
                    m.insert("scroll".into(), Value::Num(x));
                }
                if let Some(x) = self.scroll_from {
                    m.insert("scrollFrom".into(), Value::Num(x));
                }
                if let Some((s, v)) = &self.scroll_pan {
                    m.insert("panState".into(), Value::obj(vec![("state", Value::s(s)), ("value", Value::Num(*v))]));
                }
                if self.follow {
                    m.insert("follow".into(), Value::Bool(true));
                }
                if !self.seen.is_empty() {
                    let each = self.seen.iter().map(|(f, s, v)| (f.as_str(), Value::obj(vec![("state", Value::s(s)), ("value", Value::Num(*v))])));
                    m.insert("seen".into(), Value::obj(each.collect()));
                }
                if !self.behind.is_empty() {
                    m.insert("behind".into(), Value::List(self.behind.iter().map(|b| b.to_value()).collect()));
                }
            }
            Shown::Item { click, selected, moves } => {
                click.put(&mut m);
                if let Some(mv) = moves {
                    let mut o = BTreeMap::new();
                    mv.put(&mut o);
                    m.insert("move".into(), Value::Obj(o.into()));
                }
                m.insert("selected".into(), Value::Bool(*selected));
            }
            Shown::Input { placeholder, state, value, enter, lines } => {
                if let Some(l) = lines {
                    m.insert("lines".into(), Value::Num(*l));
                }
                m.insert("placeholder".into(), Value::s(placeholder));
                m.insert("state".into(), Value::s(state));
                m.insert("value".into(), Value::s(value));
                if !enter.is_empty() {
                    let mut e = BTreeMap::new();
                    enter.put(&mut e);
                    m.insert("enter".into(), Value::Obj(e.into()));
                }
            }
            Shown::Canvas { pan, row, zoom, draws, max, world, view } => {
                if *pan {
                    m.insert("pan".into(), Value::Bool(true));
                }
                if let Some(x) = max {
                    m.insert("zoomMax".into(), Value::Num(*x));
                    if *world {
                        m.insert("zoomWorld".into(), Value::Bool(true));
                    }
                }
                if let Some(s) = view {
                    m.insert("view".into(), Value::obj(vec![("state", Value::s(s))]));
                }
                if *draws {
                    m.insert("draws".into(), Value::Bool(true));
                }
                if let Some((s, v)) = zoom {
                    m.insert("zoom".into(), Value::obj(vec![("state", Value::s(s)), ("value", Value::Num(*v))]));
                }
                if *row {
                    m.insert("row".into(), Value::Bool(true));
                }
                if let Some(w) = self.pw {
                    m.insert("pw".into(), Value::Num(w));
                }
            }
            Shown::Shape { geo, click, .. } => {
                for (k, v) in geo {
                    m.insert((*k).into(), v.clone());
                }
                click.put(&mut m);
            }
            Shown::Diff { attrs } => {
                for (k, v) in attrs {
                    m.insert((*k).into(), v.clone());
                }
            }
            Shown::Toggle { label, state, on } => {
                m.insert("label".into(), Value::s(label));
                m.insert("on".into(), Value::Bool(*on));
                m.insert("set".into(), Value::obj(vec![("state", Value::s(state)), ("value", Value::Bool(!on))]));
            }
        }
        let w = self.words;
        for (name, on) in [("scrolls", w.scrolls), ("hollow", w.hollow), ("rail", w.rail), ("fixed", w.fixed), ("center", w.center), ("arrow", w.arrow), ("primary", w.primary)] {
            if on {
                m.insert(name.into(), Value::Bool(true));
            }
        }
        if let Some(w) = self.width {
            m.insert("w".into(), Value::Num(w));
        }
        if let Some(h) = self.height {
            m.insert("h".into(), Value::Num(h));
        }
        if !self.kids.is_empty() {
            m.insert("kids".into(), Value::List(self.kids.iter().map(|k| k.to_value()).collect()));
        }
        if !self.keys.is_empty() {
            let keys = self
                .keys
                .iter()
                .map(|k| {
                    let mut km = BTreeMap::new();
                    km.insert("key".to_string(), Value::s(&k.name));
                    if let Some(l) = &k.label {
                        km.insert("label".to_string(), Value::s(l));
                    }
                    k.click.put(&mut km);
                    Value::Obj(km.into())
                })
                .collect();
            m.insert("keys".into(), Value::List(keys));
        }
        if !self.timers.is_empty() {
            let timers = self
                .timers
                .iter()
                .map(|(at, c)| {
                    let mut km = BTreeMap::new();
                    km.insert("at".to_string(), Value::Num(*at));
                    c.put(&mut km);
                    Value::Obj(km.into())
                })
                .collect();
            m.insert("timers".into(), Value::List(timers));
        }
        if !self.whens.is_empty() {
            let whens = self
                .whens
                .iter()
                .map(|(id, c)| {
                    let mut km = BTreeMap::new();
                    km.insert("id".to_string(), Value::s(id));
                    c.put(&mut km);
                    Value::Obj(km.into())
                })
                .collect();
            m.insert("whens".into(), Value::List(whens));
        }
        if self.is_root && wraps(self) {
            m.insert("wraps".into(), Value::Bool(true));
        }
        if self.is_root && self.sized {
            m.insert("sized".into(), Value::Bool(true));
        }
        if self.is_root {
            let hints = self.hints();
            if !hints.is_empty() {
                m.insert("hints".into(), Value::List(hints.into_iter().map(|(k, l)| Value::obj(vec![("keys", Value::s(k)), ("label", Value::s(l))])).collect()));
            }
        }
        Value::Obj(m.into())
    }

    /// The hint bar a host shows full screen: the declared keys that have a label, then the
    /// defaults its lists get. Both hosts show this same line.
    pub fn hints(&self) -> Vec<(String, String)> {
        let shown = |name: &str| name.replace("shift-tab", "⇧tab").replace("ctrl-", "ctrl ").replace("alt-", "alt ").replace("pageup", "pgup").replace("pagedown", "pgdn").replace("down", "↓").replace("up", "↑");
        let mut out: Vec<(String, String)> = Vec::new();
        for k in &self.keys {
            if let Some(l) = &k.label {
                // two keys with one label share a hint: `tab ⇧tab  file`
                match out.iter_mut().find(|h| &h.1 == l) {
                    Some(h) => h.0 = format!("{} {}", h.0, shown(&k.name)),
                    None => out.push((shown(&k.name), l.clone())),
                }
            }
        }
        let mut navs = Vec::new();
        fn walk(n: &Node, navs: &mut Vec<Nav>) {
            navs.extend(n.nav.iter().copied());
            n.kids.iter().for_each(|k| walk(k, navs));
        }
        walk(self, &mut navs);
        if navs.contains(&Nav::Select) {
            out.push(("↑↓".into(), "move".into()));
        }
        if navs.contains(&Nav::Page) {
            out.push(("pgup pgdn".into(), "page".into()));
        }
        // a diff's own keys (the host's), but those the widget declares
        if has_diff(self) {
            for (keys, glyph, label) in DIFF_HINTS {
                if !self.keys.iter().any(|k| keys.split(' ').any(|x| x == k.name)) && !out.iter().any(|h| h.1 == label) {
                    out.push((glyph.to_string(), label.to_string()));
                }
            }
        }
        out
    }
}

/// The keys a host gives a `diff` (those it takes, as the hint bar shows them, what they do),
/// after the widget's own.
pub const DIFF_HINTS: [(&str, &str, &str); 6] = [("tab", "tab", "next file"), ("up down", "↑↓", "files"), ("a", "a", "all files"), ("s", "s", "side by side"), ("w", "w", "wrap"), ("]", "]", "next hunk")];

/// Whether a `diff` is in the tree.
pub fn has_diff(n: &Node) -> bool {
    matches!(n.shown, Shown::Diff { .. }) || n.kids.iter().any(has_diff)
}

/// The states' current values: the first values, overridden by `given` where it names a state
/// with a value of the same kind.
pub fn states(c: &Checked, given: &Value) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    for s in &c.widget.states {
        let v = match given.get(&s.name) {
            Some(v) if std::mem::discriminant(v) == std::mem::discriminant(&s.first) => v.clone(),
            _ => s.first.clone(),
        };
        out.insert(s.name.clone(), v);
    }
    out
}

/// The icon of the widget's tab (`canvas 16 16 layer="tab"`), bound: a `canvas` node with its
/// shapes. None when the widget has none. Data still missing reads as empty, as in [`bind`], so a
/// tab has its icon before its widget was ever opened.
pub fn tab(c: &Checked, data: &Value, now: Option<f64>) -> Option<Node> {
    let e = c.widget.tab.as_ref()?;
    let states = states(c, &Value::Null);
    let mut b = Binder { data, states: &states, now, full: false, width: None, height: None, keys: Vec::new(), timers: Vec::new(), whens: Vec::new(), locals: Vec::new(), loops: Vec::new(), its: std::cell::RefCell::new(Vec::new()), sels: Vec::new(), sel_names: Vec::new(), fns: &c.widget.fns };
    for e in &c.widget.root {
        if let Kind::Let { name, value } = &e.kind {
            let v = b.eval(value);
            b.locals.push((name.clone(), v, None));
        }
    }
    let mut kids = Vec::new();
    b.elem(e, &mut kids);
    kids.pop()
}

/// Binds the widget. The data should have passed `check::validate`; anything missing reads as
/// empty instead of failing, so a target always gets a tree.
/// `now` (unix seconds) is the host's clock, for `when`; without it `when` gives a UTC date.
pub fn bind(c: &Checked, data: &Value, states: &BTreeMap<String, Value>, env: Env) -> Node {
    let mut b = Binder { data, states, now: env.now, full: env.full, width: env.width, height: env.height, keys: Vec::new(), timers: Vec::new(), whens: Vec::new(), locals: Vec::new(), loops: Vec::new(), its: std::cell::RefCell::new(Vec::new()), sels: Vec::new(), sel_names: Vec::new(), fns: &c.widget.fns };
    // the widget's own `let`s first: a selected row's list (`as sel`) may be one
    for e in &c.widget.root {
        if let Kind::Let { name, value } = &e.kind {
            let v = b.eval(value);
            b.locals.push((name.clone(), v, None));
        }
    }
    b.find_selected(&c.widget.root);
    let mut kids = Vec::new();
    for e in &c.widget.root {
        b.elem(e, &mut kids);
    }
    for k in kids.iter_mut() {
        default_bars(k);
    }
    let mut root = if kids.len() == 1 {
        kids.pop().unwrap()
    } else {
        Node { varies: false, id: "root".into(), shown: Shown::Column { gap: 4.0 }, words: Words::default(), width: None, height: None, kids, from: None, keys: Vec::new(), timers: Vec::new(), whens: Vec::new(), nav: Vec::new(), at: None, rowh: None, is_root: false, sized: false, runs: None, scroll: None, scroll_from: None, scroll_pan: None, follow: false, seen: Vec::new(), auto_max: false, hover: None, point: Vec::new(), drag: None, drops: false, src: (0, 0), css: BTreeMap::new(), end: None, lines: None, pw: None, behind: Vec::new(), click: None }
    };
    root.is_root = true;
    // a list without `height` takes the room left wherever the host gives a height (full screen,
    // or a small form of a set height), so the columns holding one fill
    if env.full || env.height.is_some() {
        fill_to_lists(&mut root);
    }
    root.keys = std::mem::take(&mut b.keys);
    root.timers = std::mem::take(&mut b.timers);
    root.whens = std::mem::take(&mut b.whens);
    assign_nav(&mut root);
    root.sized = reads_size(c);
    root
}

/// Whether the layout reads `width` or `height` (not a state of that name): the host then binds
/// again when the widget's size changes.
pub fn reads_size(c: &Checked) -> bool {
    let names: Vec<&str> = ["width", "height"].into_iter().filter(|n| !c.widget.states.iter().any(|s| s.name == *n)).collect();
    fn ex(e: &Expr, names: &[&str]) -> bool {
        names.iter().any(|n| syntax::mentions_name(e, n))
    }
    fn click(c: &syntax::Click, names: &[&str]) -> bool {
        c.when.as_ref().is_some_and(|w| ex(w, names))
            || c.set.iter().any(|s| ex(&s.value, names) || s.key.as_ref().is_some_and(|k| ex(k, names)))
            || match &c.then {
                Some(Action::Send(m)) => ex(m, names),
                Some(Action::Run { args, .. }) => args.iter().any(|a| ex(a, names)),
                None => false,
            }
    }
    fn el(e: &Elem, names: &[&str]) -> bool {
        let p = &e.props;
        let props = [&p.gap, &p.width, &p.height, &p.max, &p.limit, &p.selected, &p.at, &p.wrap_if, &p.wrap_lines, &p.icon, &p.code, &p.scroll, &p.scroll_from, &p.round].iter().any(|x| x.as_ref().is_some_and(|x| ex(x, names)))
            || [&p.md, &p.scrolls, &p.hollow, &p.rail, &p.fixed, &p.center, &p.arrow, &p.primary].iter().any(|w| w.cond().is_some_and(|x| ex(x, names)));
        let own = match &e.kind {
            Kind::Let { value, .. } => ex(value, names),
            Kind::Text(x) | Kind::Image(x) => ex(x, names) || click(&p.link, names),
            Kind::Chip(x) | Kind::Icon(x) => ex(x, names),
            Kind::Bar(x, c) => ex(x, names) || click(c, names),
            Kind::Chart { values, .. } => ex(values, names),
            Kind::Button { label, click: c } => ex(label, names) || click(c, names),
            Kind::Toggle { label, .. } => ex(label, names),
            Kind::Input { placeholder, enter, .. } => ex(placeholder, names) || click(enter, names),
            Kind::For { list, .. } => ex(list, names),
            Kind::List { list, click: c, moves, .. } => ex(list, names) || click(c, names) || click(moves, names),
            Kind::Key { click: c, .. } | Kind::At { click: c, .. } => click(c, names),
            Kind::When { cond, click: c } => ex(cond, names) || click(c, names),
            Kind::If { cond, otherwise } => ex(cond, names) || otherwise.iter().any(|k| el(k, names)),
            Kind::Shape { args, click: c, .. } => args.iter().any(|a| ex(a, names)) || click(c, names),
            Kind::Diff { args } => args.iter().any(|a| ex(&a.1, names)),
            Kind::Row | Kind::Column | Kind::Stack => click(&p.link, names),
            Kind::Popover { open, click: c } => ex(open, names) || click(c, names),
            Kind::Dot | Kind::Use(_) | Kind::Canvas => false,
        };
        props || own || e.kids.iter().any(|k| el(k, names))
    }
    !names.is_empty() && c.widget.root.iter().any(|e| el(e, &names))
}

struct Binder<'a> {
    data: &'a Value,
    states: &'a BTreeMap<String, Value>,
    now: Option<f64>,
    full: bool,
    width: Option<f64>,
    height: Option<f64>,
    keys: Vec<KeyBind>,
    timers: Vec<(f64, Click)>,
    whens: Vec<(String, Click)>,
    /// The items a list function goes over, innermost last: `it` in its arguments.
    /// The items of the list functions being worked out, innermost last: `it` (no name) or a named
    /// one (`c => …`).
    its: std::cell::RefCell<Vec<(Option<String>, Value)>>,
    /// Each loop name with its value and its place in the data.
    locals: Vec<(String, Value, Option<String>)>,
    loops: Vec<usize>,
    /// The selected rows' items (`list … as sel`), seen by keys; a name missing has no row selected.
    sels: Vec<(String, Value, Option<String>)>,
    /// Every name given with `as`.
    sel_names: Vec<String>,
    /// The widget's `fn`s.
    fns: &'a [syntax::FnDef],
}

impl Binder<'_> {
    /// The item of each `list … as sel`'s selected row (the first whose `selected` holds).
    fn find_selected(&mut self, root: &[Elem]) {
        let mut lists = Vec::new();
        self.shown_lists(root, false, &mut lists);
        for (e, inside) in lists {
            let Kind::List { var, index, list, sel: Some(name), .. } = &e.kind else { continue };
            self.sel_names.push(name.clone());
            let Some(selected) = e.props.selected.as_ref().filter(|_| !inside) else { continue };
            let Value::List(items) = self.eval(list) else { continue };
            let place = self.place(list);
            for (i, item) in items.into_iter().enumerate() {
                let p = place.as_ref().map(|p| format!("{p}[{i}]"));
                self.locals.push((var.clone(), item.clone(), p.clone()));
                if let Some(ix) = index {
                    self.locals.push((ix.clone(), Value::Num(i as f64), None));
                }
                let on = truthy(&self.eval(selected));
                self.locals.truncate(self.locals.len() - 1 - usize::from(index.is_some()));
                if on {
                    self.sels.push((name.clone(), item, p));
                    break;
                }
            }
        }
    }

    /// The lists named with `as`, with whether each is inside a `for` or `list` or under an `if`
    /// branch not shown (as bind.js `selectedRows`): an `if` whose condition reads only states,
    /// data and the widget's own lets is decided here, so a hidden list is never worked out.
    fn shown_lists<'a>(&self, es: &'a [Elem], inside: bool, out: &mut Vec<(&'a Elem, bool)>) {
        for e in es {
            if let Kind::If { cond, otherwise } = &e.kind {
                let mut names = Vec::new();
                syntax::free_names(cond, &mut names);
                if !inside && names.iter().all(|n| self.states.contains_key(n) || self.locals.iter().any(|l| &l.0 == n)) {
                    let on = truthy(&self.eval(cond));
                    self.shown_lists(if on { &e.kids } else { otherwise }, false, out);
                    self.shown_lists(if on { otherwise } else { &e.kids }, true, out);
                    continue;
                }
            }
            if let Kind::List { sel: Some(_), .. } = &e.kind {
                out.push((e, inside));
            }
            let deeper = inside || matches!(e.kind, Kind::For { .. } | Kind::List { .. });
            self.shown_lists(&e.kids, deeper, out);
            if let Kind::If { otherwise, .. } = &e.kind {
                self.shown_lists(otherwise, deeper, out);
            }
        }
    }

    /// Whether a key's click reads a selected row that has none (`as sel`, nothing selected).
    fn missing_sel(&self, c: &syntax::Click) -> bool {
        self.sel_names.iter().any(|n| !self.sels.iter().any(|s| &s.0 == n) && syntax::click_mentions(c, n))
    }

    fn id(&self, kind: &str, e: &Elem) -> String {
        let mut s = format!("{kind}@{}", e.at.line);
        for i in &self.loops {
            s.push_str(&format!("#{i}"));
        }
        s
    }

    fn num(&self, e: &Option<Expr>) -> Option<f64> {
        e.as_ref().map(|x| as_num(&self.eval(x)))
    }

    /// A block's elements: a `let` in it holds for the rest of the block.
    fn block(&mut self, kids: &[Elem], out: &mut Vec<Node>) {
        let mark = self.locals.len();
        for k in kids {
            self.elem(k, out);
        }
        self.locals.truncate(mark);
    }

    fn elem(&mut self, e: &Elem, out: &mut Vec<Node>) {
        let mut shown = match &e.kind {
            Kind::Use(_) => return,
            Kind::Let { name, value } => {
                let v = self.eval(value);
                self.locals.push((name.clone(), v, None));
                return;
            }
            Kind::For { var, index, list } => {
                let items = match self.eval(list) {
                    Value::List(items) => items,
                    _ => Vec::new(),
                };
                let start = out.len();
                let place = self.place(list);
                for (i, item) in items.into_iter().enumerate() {
                    self.locals.push((var.clone(), item, place.as_ref().map(|p| format!("{p}[{i}]"))));
                    if let Some(ix) = index {
                        self.locals.push((ix.clone(), Value::Num(i as f64), None));
                    }
                    self.loops.push(i);
                    self.block(&e.kids, out);
                    self.loops.pop();
                    self.locals.pop();
                    if index.is_some() {
                        self.locals.pop();
                    }
                }
                finish_bars(&mut out[start..]);
                return;
            }
            Kind::If { cond, otherwise } => {
                let branch = if truthy(&self.eval(cond)) { &e.kids } else { otherwise };
                self.block(branch, out);
                return;
            }
            Kind::When { cond, click } => {
                if truthy(&self.eval(cond)) {
                    let click = self.click(click);
                    self.whens.push((format!("when@{}:{}", e.at.line, e.at.col), click));
                }
                return;
            }
            Kind::At { time, click } => {
                // a time that is no number is no time: nothing waits
                let at = as_num(&self.eval(time));
                if at.is_finite() {
                    let click = self.click(click);
                    self.timers.push((at, click));
                }
                return;
            }
            Kind::Key { name, label, click } => {
                // the first key of a name wins (`if full` / `else` may each declare one)
                if !self.keys.iter().any(|k| &k.name == name) {
                    // a key that reads a selected row (`as sel`) does nothing while none is
                    let mark = self.locals.len();
                    self.locals.extend(self.sels.clone());
                    let missing = self.missing_sel(click);
                    let click = if missing { Click::default() } else { self.click(click) };
                    self.locals.truncate(mark);
                    self.keys.push(KeyBind { name: name.clone(), label: label.clone(), click });
                }
                return;
            }
            Kind::List { var, index, list, click, moves, drag, drop, .. } => {
                let items = match self.eval(list) {
                    Value::List(items) => items,
                    _ => Vec::new(),
                };
                let place = self.place(list);
                let mut rows = Vec::new();
                for (i, item) in items.into_iter().enumerate() {
                    self.locals.push((var.clone(), item, place.as_ref().map(|p| format!("{p}[{i}]"))));
                    if let Some(ix) = index {
                        self.locals.push((ix.clone(), Value::Num(i as f64), None));
                    }
                    self.loops.push(i);
                    let mut row = Node {
                        varies: false,
                        id: self.id("item", e),
                        shown: Shown::Item { click: self.click(click), selected: e.props.selected.as_ref().is_some_and(|s| truthy(&self.eval(s))), moves: (!moves.is_empty()).then(|| self.click(moves)) },
                        words: Words::default(),
                        width: None,
                        height: None,
                        kids: Vec::new(),
                        from: None,
                        keys: Vec::new(), timers: Vec::new(), whens: Vec::new(),
                        nav: Vec::new(),
                        at: None,
                        rowh: None, is_root: false, sized: false, runs: None, scroll: None, scroll_from: None, scroll_pan: None, follow: false, seen: Vec::new(),
                        auto_max: false,
                        hover: self.hover(&e.props),
                        point: Vec::new(),
                        drag: None,
                        drops: false,
                        src: (e.at.line, e.at.col),
                        css: BTreeMap::new(),
                        end: None,
                        lines: None,
                        pw: None,
                        behind: Vec::new(),
                        click: None,
                    };
                    row.drag = drag.as_ref().map(|d| self.eval(d));
                    self.block(&e.kids, &mut row.kids);
                    rows.push(row);
                    self.loops.pop();
                    self.locals.pop();
                    if index.is_some() {
                        self.locals.pop();
                    }
                }
                finish_bars(&mut rows);
                let varies = {
                    let own = row_names(e);
                    varies_rows(&e.kids, &|c: &Expr| {
                        let mut ns = Vec::new();
                        syntax::free_names(c, &mut ns);
                        if ns.iter().any(|n| own.contains(n)) { None } else { Some(truthy(&self.eval(c))) }
                    }, true)
                };
                out.push(Node { varies, id: self.id("list", e), shown: Shown::List, words: Words::default(), width: None, height: self.num(&e.props.height), kids: rows, from: None, keys: Vec::new(), timers: Vec::new(), whens: Vec::new(), nav: Vec::new(), at: self.num(&e.props.at), rowh: None, is_root: false, sized: false, runs: None, scroll: self.num(&e.props.scroll).filter(|x| *x > 0.0), scroll_from: self.num(&e.props.scroll_from), scroll_pan: e.props.scroll_pan.as_ref().map(|(s, _)| (s.clone(), self.states.get(s).map_or(0.0, as_num))), follow: e.props.follow, seen: e.props.seen.iter().map(|(f, s, _)| (f.clone(), s.clone(), self.states.get(s).map_or(0.0, as_num))).collect(), auto_max: false, hover: None, point: Vec::new(), drag: None, drops: !drop.is_empty(), src: (e.at.line, e.at.col), css: BTreeMap::new(), end: None, lines: None, pw: None, behind: Vec::new(), click: None });
                let mut behind = Vec::new();
                for b in &e.props.behind {
                    self.elem(b, &mut behind);
                }
                let n = out.last_mut().unwrap();
                n.behind = behind;
                n.end = e.props.end.as_ref().map(|(s, _)| (s.clone(), self.states.get(s).is_some_and(truthy)));
                self.apply_css(&e.props, n);
                return;
            }
            Kind::Popover { open, .. } => Shown::Popover { open: truthy(&self.eval(open)) },
            Kind::Text(x) => Shown::Text { text: self.eval(x).display(), wrap: e.props.wrap && e.props.wrap_if.as_ref().is_none_or(|c| self.eval(c) == Value::Bool(true)) },
            Kind::Image(x) => Shown::Image {
                path: self.eval(x).display(),
                pan: e.props.pan,
                click: self.click(&e.props.link),
                zoom: e.props.zoom.as_ref().map(|(s, _)| (s.clone(), self.states.get(s).map_or(0.0, as_num))),
                pixels: e.props.pixels.as_ref().map(|(w, h)| (as_num(&self.eval(w)), as_num(&self.eval(h)))).filter(|(w, h)| *w > 0.0 && *h > 0.0),
            },
            Kind::Row => Shown::Row { gap: self.num(&e.props.gap).unwrap_or(8.0), wrap: e.props.wrap && e.props.wrap_if.as_ref().is_none_or(|c| self.eval(c) == Value::Bool(true)) },
            Kind::Column => Shown::Column { gap: self.num(&e.props.gap).unwrap_or(4.0) },
            Kind::Stack => Shown::Stack,
            Kind::Bar(x, c) => Shown::Bar { value: as_num(&self.eval(x)), max: self.num(&e.props.max).unwrap_or(f64::NAN), seeks: !c.is_empty(), limit: self.num(&e.props.limit) },
            Kind::Chart { line, values } => {
                let values: Vec<f64> = match self.eval(values) {
                    Value::List(v) => v.iter().map(as_num).collect(),
                    _ => Vec::new(),
                };
                let max = self.num(&e.props.max).unwrap_or_else(|| values.iter().cloned().fold(0.0, f64::max));
                Shown::Chart { line: *line, values, max }
            }
            Kind::Button { label, click } => Shown::Button {
                label: self.eval(label).display(),
                click: self.click(click),
                selected: e.props.selected.as_ref().is_some_and(|s| truthy(&self.eval(s))),
            },
            Kind::Chip(x) => Shown::Chip {
                label: self.eval(x).display(),
                icon: e.props.icon.as_ref().map(|i| self.eval(i).display()).filter(|i| !i.is_empty()),
            },
            Kind::Icon(x) => Shown::Icon(self.eval(x).display()),
            Kind::Dot => Shown::Dot,
            Kind::Diff { args } => Shown::Diff {
                attrs: args
                    .iter()
                    .filter_map(|(name, x)| {
                        let name = syntax::DIFF_ATTRS.iter().find(|n| *n == name)?;
                        let v = self.eval(x);
                        Some((*name, match *name {
                            "files" => match v {
                                Value::List(_) => v,
                                _ => Value::List(Vec::new()),
                            },
                            "side" | "wrap" | "all" => Value::Bool(truthy(&v)),
                            _ => Value::s(v.display()),
                        }))
                    })
                    .collect(),
            },
            Kind::Canvas => Shown::Canvas { pan: e.props.pan, row: e.props.in_row, zoom: e.props.zoom.as_ref().map(|(s, _)| (s.clone(), self.states.get(s).map_or(0.0, as_num))), draws: !e.props.draw.is_empty(), max: self.num(&e.props.max), world: e.props.max_world, view: e.props.view.as_ref().map(|(s, _)| s.clone()) },
            Kind::Shape { shape, args, click } => {
                let v: Vec<Value> = args.iter().map(|a| self.eval(a)).collect();
                let n = |i: usize| Value::Num(as_num(&v[i]));
                let names: &[&'static str] = match *shape {
                    "rect" => &["x", "y", "w", "h"],
                    "circle" => &["x", "y", "r"],
                    "line" if args.len() == 1 => &[],
                    "line" => &["x1", "y1", "x2", "y2"],
                    "label" => &["x", "y"],
                    "picture" => &["", "x", "y", "w", "h"],
                    _ => &[],
                };
                let mut geo: Vec<(&'static str, Value)> = names.iter().enumerate().filter(|(_, k)| !k.is_empty()).map(|(i, k)| (*k, n(i))).collect();
                match *shape {
                    "path" => geo.push(("d", path_commands(&v[0].display()))),
                    "poly" => geo.push(("points", points(&v[0]))),
                    "line" if v.len() == 1 => geo.push(("points", points(&v[0]))),
                    "label" => geo.push(("text", Value::s(v[2].display()))),
                    "picture" => geo.insert(0, ("path", Value::s(v[0].display()))),
                    "rect" => {
                        if let Some(r) = self.num(&e.props.round) {
                            geo.push(("round", Value::Num(r)));
                        }
                    }
                    _ => {}
                }
                // `width` on a shape is its stroke's
                if let Some(w) = self.num(&e.props.width) {
                    geo.push(("stroke", Value::Num(w)));
                }
                Shown::Shape { shape, geo, click: self.click(click) }
            }
            Kind::Input { placeholder, state, enter, lines, .. } => Shown::Input {
                lines: *lines,
                placeholder: self.eval(placeholder).display(),
                state: state.clone(),
                value: self.states.get(state).map(|v| v.display()).unwrap_or_default(),
                enter: self.click(enter),
            },
            Kind::Toggle { state, label, .. } => Shown::Toggle {
                label: self.eval(label).display(),
                state: state.clone(),
                on: self.states.get(state).is_some_and(truthy),
            },
        };
        let holds = |w: &Word| match w {
            Word::No => false,
            Word::Yes => true,
            Word::If(c) => truthy(&self.eval(c)),
        };
        let p = &e.props;
        let words = Words { scrolls: holds(&p.scrolls), hollow: holds(&p.hollow), rail: holds(&p.rail), fixed: holds(&p.fixed), center: holds(&p.center), arrow: holds(&p.arrow), primary: holds(&p.primary) };
        let md = holds(&p.md);
        // code: coloured runs, from the language its file name's extension names; `md`: marked
        // runs, the text their letters, a link's click bound with its url as `link`
        let runs = match (&mut shown, &e.props.code) {
            (Shown::Text { text, .. }, Some(c)) => crate::highlight::runs(text, &self.eval(c).display()).map(|rs| rs.into_iter().map(|(text, tone)| crate::md::Run { text, tone, ..Default::default() }).collect()),
            (Shown::Text { text, .. }, None) if md => {
                let mut rs = crate::md::runs(text);
                for r in rs.iter_mut() {
                    if let (Some(url), false) = (&r.link, e.props.link.is_empty()) {
                        self.locals.push(("link".into(), Value::s(url), None));
                        r.click = Some(self.click(&e.props.link)).filter(|c| !c.is_empty());
                        self.locals.pop();
                    }
                }
                *text = rs.iter().map(|r| r.text.as_str()).collect();
                Some(rs)
            }
            _ => None,
        };
        let auto_max = matches!(shown, Shown::Bar { max, .. } if max.is_nan());
        let shown_wraps = matches!(shown, Shown::Text { wrap: true, .. });
        let mut node = Node {
                        varies: false,
            id: self.id(e.kind.name(), e),
            shown,
            words,
            width: if matches!(e.kind, Kind::Shape { .. }) { None } else { self.num(&e.props.width) },
            height: self.num(&e.props.height),
            kids: Vec::new(),
            from: match &e.kind {
                Kind::Text(x) => self.place(x),
                _ => None,
            },
            keys: Vec::new(), timers: Vec::new(), whens: Vec::new(),
            nav: Vec::new(),
            at: None,
            rowh: None, is_root: false, sized: false, runs, scroll: None, scroll_from: None, scroll_pan: None, follow: false, seen: Vec::new(),
            auto_max,
            hover: self.hover(&e.props),
            point: if follows(&e.props) { e.props.hover.iter().map(|h| h.0.clone()).collect() } else { Vec::new() },
                        drag: None,
                        drops: false,
            src: (e.at.line, e.at.col),
            css: BTreeMap::new(),
            end: None,
            lines: match &shown_wraps {
                true => self.num(&e.props.wrap_lines).map(|n| n.max(1.0) as usize),
                false => None,
            },
            pw: None,
            behind: Vec::new(),
            // a row's or column's click: the box clicked as a whole
            click: match &e.kind {
                Kind::Row | Kind::Column | Kind::Stack if !e.props.link.is_empty() => Some(self.click(&e.props.link)),
                Kind::Popover { click, .. } if !click.is_empty() => Some(self.click(click)),
                _ => None,
            },
        };
        self.apply_css(&e.props, &mut node);
        let mut kids = Vec::new();
        // a closed popover: only what it hangs from
        let shown_kids = if matches!(node.shown, Shown::Popover { open: false }) { &e.kids[..e.kids.len().min(1)] } else { &e.kids[..] };
        self.block(shown_kids, &mut kids);
        node.kids = kids;
        caption_width(&mut node);
        out.push(node);
    }

    /// The CSS attributes, bound: numbers kept in their range, a value of the wrong sort left out;
    /// those that are the node's own fields set there (as their words would).
    fn apply_css(&self, p: &syntax::Props, n: &mut Node) {
        for a in &p.css {
            let v = self.eval(&a.value);
            let Some(v) = css_value(&a.name, v) else { continue };
            if let Some(rest) = css_field(n, &a.name, &v) {
                n.css.insert(a.name.clone(), rest);
            }
        }
    }

    fn hover(&self, p: &syntax::Props) -> Option<(String, Value)> {
        if follows(p) {
            return None;
        }
        p.hover.first().map(|(s, _, x)| (s.clone(), self.eval(x)))
    }

    fn click(&self, c: &syntax::Click) -> Click {
        // `… if cond`: no click while it does not hold
        if c.when.as_ref().is_some_and(|w| !truthy(&self.eval(w))) {
            return Click::default();
        }
        Click {
            set: c
                .set
                .iter()
                .map(|s| {
                    let v = self.eval(&s.value);
                    // one key of a map state: the whole map with that key set
                    let v = match &s.key {
                        Some(k) => {
                            let mut m = match self.states.get(&s.state) {
                                Some(Value::Obj(m)) => m.clone(),
                                _ => crate::json::Map::new(),
                            };
                            m.insert(self.eval(k).display(), v);
                            Value::Obj(m)
                        }
                        None => v,
                    };
                    (s.state.clone(), v)
                })
                .collect(),
            send: match &c.then {
                Some(Action::Send(m)) => Some(self.eval(m).display()),
                _ => None,
            },
            run: match &c.then {
                Some(Action::Run { action, args, .. }) => Some((action.clone(), args.iter().map(|a| self.eval(a).display()).collect())),
                _ => None,
            },
            expand: c.expand,
            copy: c.copy.as_ref().map(|x| self.eval(x).display()),
        }
    }

    /// Where in the data an expression reads, when it only reads: `$pictures[2].caption`.
    fn place(&self, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Data(d) => Some(d.clone()),
            ExprKind::Name(n) => self.locals.iter().rev().find(|l| &l.0 == n).and_then(|l| l.2.clone()),
            ExprKind::Field(b, f) => Some(format!("{}.{f}", self.place(b)?)),
            ExprKind::Index(b, i) => Some(format!("{}[{}]", self.place(b)?, self.eval(i).display())),
            _ => None,
        }
    }

    /// A value read from the data, a state or a local without copying it: `$diff.stops[stop].row`
    /// copies one number, not the whole diff (copying it made a big diff's every toggle take seconds).
    fn eval_ref<'v>(&'v self, e: &Expr) -> std::borrow::Cow<'v, Value> {
        use std::borrow::Cow;
        match &e.kind {
            ExprKind::Data(d) => self.data.get(d).map_or(Cow::Owned(Value::Null), Cow::Borrowed),
            ExprKind::Name(n) => {
                if let Some(v) = self.item_named(n) {
                    return Cow::Owned(v);
                }
                if let Some((_, v, _)) = self.locals.iter().rev().find(|(name, _, _)| name == n) {
                    return Cow::Borrowed(v);
                }
                match self.states.get(n) {
                    Some(v) => Cow::Borrowed(v),
                    None => Cow::Owned(self.eval(e)),
                }
            }
            ExprKind::Field(b, f) => match self.eval_ref(b) {
                Cow::Borrowed(v) => v.get(f).map_or(Cow::Owned(Value::Null), Cow::Borrowed),
                Cow::Owned(v) => Cow::Owned(v.get(f).cloned().unwrap_or(Value::Null)),
            },
            ExprKind::Index(b, i) => {
                let key = self.eval(i);
                let pick = |v: &'v Value| -> Option<&'v Value> {
                    match (v, &key) {
                        (Value::List(items), k) => {
                            let i = as_num(k);
                            (i >= 0.0 && (i as usize) < items.len()).then(|| &items[i as usize])
                        }
                        (Value::Obj(m), k) => m.get(&k.display()),
                        _ => None,
                    }
                };
                match self.eval_ref(b) {
                    Cow::Borrowed(v) => pick(v).map_or(Cow::Owned(Value::Null), Cow::Borrowed),
                    Cow::Owned(v) => Cow::Owned(match (&v, &key) {
                        (Value::List(items), k) => {
                            let i = as_num(k);
                            if i >= 0.0 && (i as usize) < items.len() { items[i as usize].clone() } else { Value::Null }
                        }
                        (Value::Obj(m), k) => m.get(&k.display()).cloned().unwrap_or(Value::Null),
                        _ => Value::Null,
                    }),
                }
            }
            _ => Cow::Owned(self.eval(e)),
        }
    }

    fn eval(&self, e: &Expr) -> Value {
        if matches!(e.kind, ExprKind::Data(_) | ExprKind::Field(..) | ExprKind::Index(..)) {
            return self.eval_ref(e).into_owned();
        }
        match &e.kind {
            ExprKind::Nothing => Value::Null,
            ExprKind::Num(n) => Value::Num(*n),
            ExprKind::Bool(b) => Value::Bool(*b),
            ExprKind::Text(parts) => {
                let mut s = String::new();
                for p in parts {
                    match p {
                        TextPart::Lit(l) => s.push_str(l),
                        TextPart::Expr(x) => s.push_str(&self.eval(x).display()),
                    }
                }
                Value::Str(s)
            }
            ExprKind::Data(d) => self.data.get(d).cloned().unwrap_or(Value::Null),
            ExprKind::Name(n) => {
                if let Some(v) = self.item_named(n) {
                    return v;
                }
                if let Some((_, v, _)) = self.locals.iter().rev().find(|(name, _, _)| name == n) {
                    return v.clone();
                }
                match self.states.get(n) {
                    Some(v) => v.clone(),
                    None if n == "full" => Value::Bool(self.full),
                    // still fetching the data the first time: only a host fetching knows (false here)
                    None if n == "loading" => Value::Bool(false),
                    None if n == "now" => self.now.map_or(Value::Null, Value::Num),
                    None if n == "width" => self.width.map_or(Value::Null, Value::Num),
                    None if n == "height" => self.height.map_or(Value::Null, Value::Num),
                    None if n == "fps" => Value::Num(0.0),
                    None => Value::Null,
                }
            }
            ExprKind::Field(b, f) => self.eval(b).get(f).cloned().unwrap_or(Value::Null),
            ExprKind::Index(b, i) => {
                let i = as_num(&self.eval(i));
                match self.eval(b) {
                    Value::List(items) if i >= 0.0 && (i as usize) < items.len() => items[i as usize].clone(),
                    _ => Value::Null,
                }
            }
            ExprKind::Rec(fields) => Value::Obj(fields.iter().map(|(k, x)| (k.clone(), self.eval(x))).collect()),
            ExprKind::List(items) => Value::List(items.iter().map(|x| self.eval(x)).collect()),
            // only a list function's argument (with_it); elsewhere the checker refuses it
            ExprKind::Fn(..) => Value::Null,
            ExprKind::Neg(x) => Value::Num(-as_num(&self.eval(x))),
            ExprKind::Not(x) => Value::Bool(!truthy(&self.eval(x))),
            ExprKind::Bin(op, l, r) => {
                if matches!(op, BinOp::And | BinOp::Or) {
                    let a = truthy(&self.eval(l));
                    let short = if *op == BinOp::And { !a } else { a };
                    return Value::Bool(if short { a } else { truthy(&self.eval(r)) });
                }
                if *op == BinOp::Else {
                    let a = self.eval(l);
                    return if a == Value::Null { self.eval(r) } else { a };
                }
                let (a, b) = (self.eval(l), self.eval(r));
                // `+` on lists joins them
                if *op == BinOp::Add && (matches!(a, Value::List(_)) || matches!(b, Value::List(_))) {
                    let mut out = match a {
                        Value::List(x) => x,
                        _ => Vec::new(),
                    };
                    if let Value::List(y) = b {
                        out.extend(y);
                    }
                    return Value::List(out);
                }
                // `+` with text on a side joins them as text (bind.js the same)
                if *op == BinOp::Add && (matches!(a, Value::Str(_)) || matches!(b, Value::Str(_))) {
                    return Value::Str(format!("{}{}", a.display(), b.display()));
                }
                let (x, y) = (as_num(&a), as_num(&b));
                match op {
                    BinOp::Add => Value::Num(x + y),
                    BinOp::Sub => Value::Num(x - y),
                    BinOp::Mul => Value::Num(x * y),
                    BinOp::Div => Value::Num(if y == 0.0 { 0.0 } else { x / y }),
                    BinOp::Rem => Value::Num(if y == 0.0 { 0.0 } else { x % y }),
                    BinOp::Lt => Value::Bool(x < y),
                    BinOp::Le => Value::Bool(x <= y),
                    BinOp::Gt => Value::Bool(x > y),
                    BinOp::Ge => Value::Bool(x >= y),
                    BinOp::Eq => Value::Bool(same(&a, &b)),
                    BinOp::Ne => Value::Bool(!same(&a, &b)),
                    BinOp::And | BinOp::Or | BinOp::Else => unreachable!(),
                }
            }
            ExprKind::Cond(then, cond, other) => {
                if truthy(&self.eval(cond)) {
                    self.eval(then)
                } else {
                    self.eval(other)
                }
            }
            ExprKind::Call(name, args) if self.fns.iter().any(|f| &f.name == name) => {
                // its body with only its parameters, the arguments' values, in view
                let f = self.fns.iter().find(|f| &f.name == name).unwrap();
                let locals = f.params.iter().zip(args).map(|(p, a)| (p.clone(), self.eval(a), None)).collect();
                let sub = Binder { data: self.data, states: self.states, now: self.now, full: self.full, width: self.width, height: self.height, keys: Vec::new(), timers: Vec::new(), whens: Vec::new(), locals, loops: Vec::new(), its: std::cell::RefCell::new(Vec::new()), sels: Vec::new(), sel_names: Vec::new(), fns: self.fns };
                sub.eval(&f.body)
            }
            ExprKind::Call(name, args) => self.call(name, args),
        }
    }

    /// `x` with `it` the item: a list function's key or condition; `c => …` names it instead.
    fn with_it(&self, item: &Value, x: &Expr) -> Value {
        let (name, body) = match &x.kind {
            ExprKind::Fn(n, b) => (Some(n.clone()), &**b),
            _ => (None, x),
        };
        self.its.borrow_mut().push((name, item.clone()));
        let v = self.eval(body);
        self.its.borrow_mut().pop();
        v
    }

    /// A list function's item by its name (`it`: the innermost unnamed one).
    fn item_named(&self, n: &str) -> Option<Value> {
        let its = self.its.borrow();
        let want = if n == "it" { None } else { Some(n) };
        its.iter().rev().find(|(name, _)| name.as_deref() == want).map(|(_, v)| v.clone())
    }

    fn call(&self, name: &str, args: &[Expr]) -> Value {
        let list = |i: usize| match args.get(i).map(|a| self.eval(a)) {
            Some(Value::List(items)) => items,
            _ => Vec::new(),
        };
        // the list functions: their later arguments are worked out for each item, as `it`
        let keyed = |i: usize| args.get(i).is_some_and(|a| syntax::mentions_name(a, "it"));
        match (name, args.len()) {
            ("filter", 2) => return Value::List(list(0).into_iter().filter(|x| truthy(&self.with_it(x, &args[1]))).collect()),
            ("map", 2) => return Value::List(list(0).iter().map(|x| self.with_it(x, &args[1])).collect()),
            ("count", 2) => return Value::Num(list(0).iter().filter(|x| truthy(&self.with_it(x, &args[1]))).count() as f64),
            ("index", 2) => return Value::Num(list(0).iter().position(|x| truthy(&self.with_it(x, &args[1]))).map_or(-1.0, |i| i as f64)),
            ("sort", 2 | 3) => {
                let desc = matches!(args.get(2).map(|a| &a.kind), Some(ExprKind::Name(w)) if w == "desc");
                let mut keyed: Vec<(Value, Value)> = list(0).into_iter().map(|x| (self.with_it(&x, &args[1]), x)).collect();
                keyed.sort_by(|a, b| {
                    let o = funcs::order(&a.0, &b.0);
                    if desc { o.reverse() } else { o }
                });
                return Value::List(keyed.into_iter().map(|p| p.1).collect());
            }
            ("unique", 1 | 2) => {
                let mut seen = std::collections::HashSet::new();
                return Value::List(list(0).into_iter().filter(|x| seen.insert(if args.len() == 2 { self.with_it(x, &args[1]) } else { x.clone() }.to_json())).collect());
            }
            // rows of pictures as wide as the room (bind.js the same): items are added to a row
            // until, scaled to fill the room, it is no taller than `height`; the last row keeps
            // `height` unless it fills the room at less. Widths whole pixels, the last one taking
            // what rounding left.
            ("justify", 5) => {
                let items = list(0);
                let ratios: Vec<f64> = items.iter().map(|x| { let r = as_num(&self.with_it(x, &args[1])); if r.is_finite() && r > 0.0 { r } else { 1.0 } }).collect();
                let (room, height, gap) = (as_num(&self.eval(&args[2])).max(1.0), as_num(&self.eval(&args[3])).max(1.0), as_num(&self.eval(&args[4])).max(0.0));
                let mut rows = Vec::new();
                let mut start = 0;
                while start < items.len() {
                    let mut end = start;
                    let mut sum = 0.0;
                    let mut h = height;
                    let mut full = false;
                    while end < items.len() {
                        sum += ratios[end];
                        end += 1;
                        let fit = (room - gap * (end - start - 1) as f64) / sum;
                        if fit <= height {
                            h = fit.floor().max(1.0);
                            full = true;
                            break;
                        }
                    }
                    let inner = room - gap * (end - start - 1) as f64;
                    let mut cells = Vec::new();
                    let mut used = 0.0;
                    for i in start..end {
                        let w = if full && i == end - 1 { (inner - used).max(1.0) } else { (ratios[i] * h).floor().max(1.0) };
                        used += w;
                        cells.push(Value::obj(vec![("item", items[i].clone()), ("w", Value::Num(w)), ("h", Value::Num(h))]));
                    }
                    rows.push(Value::obj(vec![("items", Value::List(cells)), ("h", Value::Num(h))]));
                    start = end;
                }
                return Value::List(rows);
            }
            // intervals packed in lanes (bind.js the same): a row per item, in order
            ("pack", 3) => {
                let items = list(0);
                let spans: Vec<(f64, f64)> = items.iter().map(|x| {
                    let s = as_num(&self.with_it(x, &args[1]));
                    (s, as_num(&self.with_it(x, &args[2])).max(s))
                }).collect();
                let (lane, lanes, of) = funcs::pack(&spans);
                return Value::List(items.into_iter().enumerate().map(|(i, item)| Value::obj(vec![
                    ("item", item), ("lane", Value::Num(lane[i] as f64)), ("lanes", Value::Num(lanes as f64)), ("of", Value::Num(of[i] as f64)),
                ])).collect());
            }
            // a commit graph's lanes (bind.js the same): a row per commit, in order
            ("lanes", 3) => {
                let items = list(0);
                let ids: Vec<String> = items.iter().map(|x| self.with_it(x, &args[1]).display()).collect();
                let parents: Vec<Vec<String>> = items.iter().map(|x| match self.with_it(x, &args[2]) {
                    Value::List(l) => l.iter().map(|p| p.display()).filter(|p| !p.is_empty()).collect(),
                    Value::Null => Vec::new(),
                    v => v.display().split_whitespace().map(String::from).collect(),
                }).collect();
                let rows = funcs::lanes(&ids, &parents);
                let width = rows.iter().map(|r| r.2).max().unwrap_or(0) as f64;
                return Value::List(items.into_iter().zip(rows).map(|(item, (col, color, _, lines))| Value::obj(vec![
                    ("item", item), ("col", Value::Num(col as f64)), ("color", Value::Num(color as f64)), ("width", Value::Num(width.max(1.0))),
                    ("lines", Value::List(lines.into_iter().map(|(x1, y1, x2, y2, c)| Value::obj(vec![("x1", Value::Num(x1)), ("y1", Value::Num(y1)), ("x2", Value::Num(x2)), ("y2", Value::Num(y2)), ("color", Value::Num(c as f64))])).collect())),
                ])).collect());
            }
            // a lookup: each item under its key's text (the first of a key)
            ("by", 2) => {
                let mut m = BTreeMap::new();
                for x in list(0) {
                    let k = self.with_it(&x, &args[1]).display();
                    m.entry(k).or_insert(x);
                }
                return Value::Obj(m.into());
            }
            ("group", 2) => {
                let mut groups: Vec<(Value, Vec<Value>)> = Vec::new();
                let mut at: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
                for x in list(0) {
                    let k = self.with_it(&x, &args[1]);
                    let i = *at.entry(k.to_json()).or_insert_with(|| {
                        groups.push((k.clone(), Vec::new()));
                        groups.len() - 1
                    });
                    groups[i].1.push(x);
                }
                return Value::List(groups.into_iter().map(|(k, items)| Value::obj(vec![("key", k), ("count", Value::Num(items.len() as f64)), ("items", Value::List(items))])).collect());
            }
            ("walk", 1 | 2) => {
                let mut out = Vec::new();
                self.walk(&self.eval(&args[0]), args.get(1), "", 0, &mut out, None);
                return Value::List(out);
            }
            // walk(value, open, match[, order]): a match of `true` is no search (`open` used)
            ("walk", 3 | 4) => {
                let mut out = Vec::new();
                // a match of `true` (written, or worked out without `it`: `q == ""`) is no search
                // (or an `or` with such a side: `q == "" or contains(…it…)` while q is empty)
                fn true_without_it(b: &Binder, e: &Expr) -> bool {
                    match &e.kind {
                        crate::syntax::ExprKind::Bool(true) => true,
                        crate::syntax::ExprKind::Bin(crate::syntax::BinOp::Or, a, c) => true_without_it(b, a) || true_without_it(b, c),
                        _ => !crate::syntax::mentions_name(e, "it") && b.eval(e) == Value::Bool(true),
                    }
                }
                let all = true_without_it(self, &args[2]);
                let m = if all { None } else { Some(&args[2]) };
                self.walk_in(&self.eval(&args[0]), (if all { Some(&args[1]) } else { None }, m, args.get(3)), ("", ""), 0, &mut out);
                return Value::List(out);
            }
            // a list of lists as one list
            ("flatten", 1) => {
                return Value::List(list(0).into_iter().flat_map(|x| match x {
                    Value::List(l) => l,
                    other => vec![other],
                }).collect());
            }
            ("flatten", 2 | 3) => {
                let mut out = Vec::new();
                self.flatten(&list(0), args, 0, &mut out);
                return Value::List(out);
            }
            ("sum" | "max" | "min", 2) if keyed(1) => {
                let nums: Vec<f64> = list(0).iter().map(|x| as_num(&self.with_it(x, &args[1]))).collect();
                return Value::Num(funcs::numbers(name, &nums));
            }
            _ => {}
        }
        let vals: Vec<Value> = args.iter().map(|a| self.eval(a)).collect();
        if let Some(v) = funcs::plain(name, &vals, self.now) {
            return v;
        }
        let nums: Vec<f64> = match (vals.len(), vals.first()) {
            (1, Some(Value::List(items))) => items.iter().map(as_num).collect(),
            _ => vals.iter().map(as_num).collect(),
        };
        Value::Num(funcs::numbers(name, &nums))
    }

    /// The rows of any JSON value: one per member of an object (in key order) or item of a list,
    /// at every depth: {key, path ("/a/0/b", `~` and `/` in keys written ~0 ~1), depth, kind
    /// (object, list, text, number, bool, null), value (a scalar's, else null), kids (how many
    /// members), open}; a member's own follow it while it is open (`open` with `it` the row;
    /// always without it).
    /// With `matching`: only the rows it holds for, and their ancestors (open); gives whether any
    /// row was kept.
    fn walk(&self, v: &Value, open: Option<&Expr>, path: &str, depth: usize, out: &mut Vec<Value>, matching: Option<&Expr>) -> bool {
        self.walk_in(v, (open, matching, None), (path, ""), depth, out)
    }

    /// `walk` with the dotted path too (`rows[3].label`); `order`: each level's members sorted by
    /// it (`it` a row: `[it.kind != "object", lower(it.key)]`, folders first).
    fn walk_in(&self, v: &Value, (open, matching, order): (Option<&Expr>, Option<&Expr>, Option<&Expr>), (path, dotted): (&str, &str), depth: usize, out: &mut Vec<Value>) -> bool {
        let mut any = false;
        let members: Vec<(Value, String, &Value)> = match v {
            // a record's keys as the file wrote them (as JavaScript keeps them: index-like keys
            // first, by number)
            Value::Obj(m) => {
                let mut ks = m.in_order();
                let index = |k: &str| (k == "0" || (!k.starts_with('0') && k.len() < 10 && k.bytes().all(|b| b.is_ascii_digit()))).then(|| k.parse::<u64>().ok()).flatten();
                ks.sort_by_key(|(k, _)| index(k).map_or((1, 0), |n| (0, n)));
                ks.into_iter().map(|(k, x)| (Value::s(k), k.replace('~', "~0").replace('/', "~1"), x)).collect()
            }
            Value::List(l) => l.iter().enumerate().map(|(i, x)| (Value::Num(i as f64), i.to_string(), x)).collect(),
            _ => return false,
        };
        let mut rows: Vec<(BTreeMap<String, Value>, &Value, usize, String, String)> = Vec::new();
        for (key, part, x) in members {
            let (kind, kids) = match x {
                Value::Obj(m) => ("object", m.len()),
                Value::List(l) => ("list", l.len()),
                Value::Str(_) => ("text", 0),
                Value::Num(_) => ("number", 0),
                Value::Bool(_) => ("bool", 0),
                Value::Null => ("null", 0),
            };
            let here = format!("{path}/{part}");
            let dot = match &key {
                Value::Num(_) => format!("{dotted}[{part}]"),
                _ => {
                    let k = key.display();
                    let ident = k.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
                    if !ident {
                        format!("{dotted}[\"{}\"]", k.replace('\\', "\\\\").replace('"', "\\\""))
                    } else if dotted.is_empty() {
                        k
                    } else {
                        format!("{dotted}.{k}")
                    }
                }
            };
            let mut row = BTreeMap::from([
                ("dotted".to_string(), Value::s(&dot)),
                ("parent".to_string(), Value::s(path)),
                ("key".to_string(), key),
                ("path".to_string(), Value::s(&here)),
                ("depth".to_string(), Value::Num(depth as f64)),
                ("kind".to_string(), Value::s(kind)),
                ("value".to_string(), if kids == 0 && !matches!(x, Value::Obj(_) | Value::List(_)) { x.clone() } else { Value::Null }),
                ("kids".to_string(), Value::Num(kids as f64)),
            ]);
            if matches!(x, Value::Obj(_) | Value::List(_)) {
                row.insert("preview".into(), Value::Str(preview(x)));
            }
            rows.push((row, x, kids, here, dot));
        }
        if let Some(o) = order {
            let mut keyed: Vec<(Value, _)> = rows.into_iter().map(|r| (self.with_it(&Value::Obj(r.0.clone().into()), o), r)).collect();
            keyed.sort_by(|a, b| funcs::order(&a.0, &b.0));
            rows = keyed.into_iter().map(|p| p.1).collect();
        }
        for (mut row, x, kids, here, dot) in rows {
            if let Some(m) = matching {
                let hit = truthy(&self.with_it(&Value::Obj(row.clone().into()), m));
                let at = out.len();
                out.push(Value::Null);
                let below = kids > 0 && depth < funcs::MAX_DEPTH && self.walk_in(x, (None, matching, order), (&here, &dot), depth + 1, out);
                if hit || below {
                    row.insert("open".into(), Value::Bool(below));
                    // the row matched itself: `count(rows, it.hit)` is how many matched
                    row.insert("hit".into(), Value::Bool(hit));
                    out[at] = Value::Obj(row.into());
                    any = true;
                } else {
                    out.truncate(at);
                }
                continue;
            }
            let is_open = open.is_none_or(|o| truthy(&self.with_it(&Value::Obj(row.clone().into()), o)));
            row.insert("open".into(), Value::Bool(is_open));
            row.insert("hit".into(), Value::Bool(false));
            out.push(Value::Obj(row.into()));
            any = true;
            if is_open && kids > 0 && depth < funcs::MAX_DEPTH {
                self.walk_in(x, (open, None, order), (&here, &dot), depth + 1, out);
            }
        }
        any
    }

    /// The rows of a tree: each node's fields with `depth`, `kids` (how many children) and `open`;
    /// a node's children follow it when it is open (always, without the third argument).
    fn flatten(&self, nodes: &[Value], args: &[Expr], depth: usize, out: &mut Vec<Value>) {
        for n in nodes {
            let kids = match self.with_it(n, &args[1]) {
                Value::List(k) => k,
                _ => Vec::new(),
            };
            let open = args.get(2).is_none_or(|o| truthy(&self.with_it(n, o)));
            let mut row = match n {
                Value::Obj(m) => m.clone(),
                other => BTreeMap::from([("value".to_string(), other.clone())]).into(),
            };
            row.insert("depth".into(), Value::Num(depth as f64));
            row.insert("kids".into(), Value::Num(kids.len() as f64));
            row.insert("open".into(), Value::Bool(open));
            out.push(Value::Obj(row));
            if open && depth < funcs::MAX_DEPTH {
                self.flatten(&kids, args, depth + 1, out);
            }
        }
    }
}

/// The language's functions that take plain values (the list functions with `it` are the
/// binder's). bind.js has the same, and the tests hold the two to the same answers.
mod funcs {
    use super::{as_num, past, same, when};
    use crate::json::Value;
    use std::cmp::Ordering;

    /// How deep `flatten` goes (data is a tree; this only bounds a mistake).
    pub const MAX_DEPTH: usize = 64;

    /// Sorting: numbers first, by value; then the rest by their text, letter by letter.
    pub fn order(a: &Value, b: &Value) -> Ordering {
        match (a, b) {
            // a list of keys: by the first, then the next (`[it.kind != "object", lower(it.key)]`)
            (Value::List(x), Value::List(y)) => x.iter().zip(y).map(|(p, q)| order(p, q)).find(|o| o.is_ne()).unwrap_or(x.len().cmp(&y.len())),
            (Value::Num(x), Value::Num(y)) => x.partial_cmp(y).unwrap_or(Ordering::Equal),
            (Value::Num(_), _) => Ordering::Less,
            (_, Value::Num(_)) => Ordering::Greater,
            _ => a.display().cmp(&b.display()),
        }
    }

    pub fn numbers(name: &str, nums: &[f64]) -> f64 {
        match name {
            "sum" => nums.iter().sum(),
            "max" => nums.iter().cloned().fold(f64::NEG_INFINITY, f64::max).max(if nums.is_empty() { 0.0 } else { f64::NEG_INFINITY }),
            "min" => {
                if nums.is_empty() {
                    0.0
                } else {
                    nums.iter().cloned().fold(f64::INFINITY, f64::min)
                }
            }
            _ => 0.0,
        }
    }

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    /// A count from a value: whole, not below 0.
    fn count(v: Option<&Value>) -> usize {
        let n = v.map_or(0.0, as_num);
        if n.is_finite() && n > 0.0 { n.trunc() as usize } else { 0 }
    }

    /// Rust's whitespace, as `trim` takes it off (bind.js uses the same set).
    fn trim(s: &str) -> &str {
        s.trim()
    }

    pub fn plain(name: &str, v: &[Value], now: Option<f64>) -> Option<Value> {
        let text = |i: usize| v.get(i).map(|x| x.display()).unwrap_or_default();
        let items = |i: usize| match v.get(i) {
            Some(Value::List(l)) => l.clone(),
            _ => Vec::new(),
        };
        Some(match (name, v.len()) {
            ("when", _) => Value::Str(when(v.first().map_or(0.0, as_num), now)),
            ("past", _) => Value::Bool(past(v.first().map_or(0.0, as_num), now)),
            ("slice", _) => {
                let l = items(0);
                let at = |i: usize| (v.get(i).map_or(0.0, as_num).max(0.0) as usize).min(l.len());
                let (a, b) = (at(1), at(2));
                Value::List(if a < b { l[a..b].to_vec() } else { Vec::new() })
            }
            ("take", _) => Value::List(items(0).into_iter().take(count(v.get(1))).collect()),
            ("skip", _) => Value::List(items(0).into_iter().skip(count(v.get(1))).collect()),
            ("reverse", _) => Value::List(items(0).into_iter().rev().collect()),
            ("count", 1) => Value::Num(items(0).len() as f64),
            ("has", _) => Value::Bool(items(0).iter().any(|x| same(x, v.get(1).unwrap_or(&Value::Null)))),
            // a record with fields set or added: `merge(c, {done: true})`
            ("merge", _) => {
                let mut out = std::collections::BTreeMap::new();
                for x in v {
                    if let Value::Obj(m) = x {
                        out.extend(m.iter().map(|(k, y)| (k.clone(), y.clone())));
                    }
                }
                Value::Obj(out.into())
            }
            // lists joined: `concat(a, b, [c])`
            ("concat", _) => Value::List(v.iter().flat_map(|x| match x {
                Value::List(l) => l.clone(),
                _ => Vec::new(),
            }).collect()),
            ("keys", _) => Value::List(match v.first() {
                Some(Value::Obj(m)) => m.keys().map(Value::s).collect(),
                _ => Vec::new(),
            }),
            ("entries", _) => Value::List(match v.first() {
                Some(Value::Obj(m)) => m.iter().map(|(k, x)| Value::obj(vec![("key", Value::s(k)), ("value", x.clone())])).collect(),
                _ => Vec::new(),
            }),
            ("len", _) => Value::Num(match v.first() {
                Some(Value::List(l)) => l.len() as f64,
                Some(Value::Str(s)) => s.chars().count() as f64,
                _ => 0.0,
            }),
            ("starts", _) => Value::Bool(text(0).starts_with(&text(1))),
            ("ends", _) => Value::Bool(text(0).ends_with(&text(1))),
            ("contains", _) => Value::Bool(text(0).contains(&text(1))),
            ("mark", _) => Value::Str(crate::md::mark(&text(0), &text(1))),
            ("lower", _) => Value::Str(text(0).to_lowercase()),
            ("upper", _) => Value::Str(text(0).to_uppercase()),
            ("trim", _) => Value::Str(trim(&text(0)).to_string()),
            // null as "null", a list or record as its JSON (bind.js the same); a number whole, as
            // its JSON (0.6180339887, not the 0.62 a text shows)
            ("string", _) => Value::Str(match v.first() {
                None | Some(Value::Null) => "null".into(),
                Some(x @ (Value::List(_) | Value::Obj(_))) => x.to_json_sorted(),
                Some(x @ Value::Num(_)) => x.to_json(),
                _ => text(0),
            }),
            ("number", _) => Value::Num(v.first().map_or(0.0, as_num)),
            ("split", _) => {
                let (s, sep) = (text(0), text(1));
                Value::List(if sep.is_empty() { s.chars().map(|c| Value::Str(c.to_string())).collect() } else { s.split(sep.as_str()).map(Value::s).collect() })
            }
            ("join", _) => Value::Str(items(0).iter().map(|x| x.display()).collect::<Vec<_>>().join(&text(1))),
            ("replace", _) => {
                let (s, old) = (text(0), text(1));
                Value::Str(if old.is_empty() { s } else { s.replace(&old, &text(2)) })
            }
            ("substring", _) => {
                let c = chars(&text(0));
                let at = |i: usize, or: usize| v.get(i).map_or(or, |x| count(Some(x)).min(c.len()));
                let (a, b) = (at(1, 0), at(2, c.len()));
                Value::Str(if a < b { c[a..b].iter().collect() } else { String::new() })
            }
            ("pad", _) => {
                let s = text(0);
                let fill = text(2).chars().next().unwrap_or(' ');
                let n = s.chars().count();
                let w = count(v.get(1));
                Value::Str(format!("{}{s}", fill.to_string().repeat(w.saturating_sub(n))))
            }
            // a text's width in pixels, as the layout measures it (`measure(t.name, "small")`)
            ("measure", _) => Value::Num(crate::layout::measure(&text(0), &text(1))),
            // how many of a list of widths fit in `room`, `gap` between them (the tabs a strip holds)
            ("fit", _) => {
                let (room, gap) = (v.get(1).map_or(0.0, as_num), v.get(2).map_or(0.0, as_num));
                let mut used = 0.0;
                let mut n = 0;
                if let Some(Value::List(ws)) = v.first() {
                    for w in ws {
                        let add = as_num(w) + if n > 0 { gap } else { 0.0 };
                        if used + add > room + 0.001 {
                            break;
                        }
                        used += add;
                        n += 1;
                    }
                }
                Value::Num(n as f64)
            }
            // the host's zone is known to bind.js (Herdr, the page); here, UTC
            ("local", _) => Value::Num(v.first().map_or(0.0, as_num)),
            // FNV-1a of its text, from 0 to 1 (bind.js the same)
            ("random", _) => {
                let mut h: u32 = 0x811c_9dc5;
                for b in v.first().map_or(String::new(), |x| x.display()).bytes() {
                    h ^= b as u32;
                    h = h.wrapping_mul(0x0100_0193);
                }
                Value::Num(h as f64 / 4_294_967_296.0)
            }
            ("md_doc", _) => Value::List(crate::md::doc(&v.first().map_or(String::new(), |x| x.display()))),
            ("md_blocks", _) => match v.first() {
                Some(Value::List(l)) if v.get(1).is_some_and(super::truthy) => Value::List(crate::md::whole_blocks(&l.iter().map(|x| x.display()).collect::<Vec<_>>())),
                Some(Value::List(l)) => Value::List(crate::md::blocks(&l.iter().map(|x| x.display()).collect::<Vec<_>>())),
                _ => Value::List(Vec::new()),
            },
            // a value by a walk row's path (`get($doc, r.path)`: "/rows/3/label"), null when missing
            ("get", _) => {
                let mut x = v.first().cloned().unwrap_or(Value::Null);
                // a walk path (`/beds/0`), or a key or place without the slash (`get(c, 0)`)
                let path = text(1);
                let parts: Vec<&str> = if path.is_empty() { Vec::new() } else { path.strip_prefix('/').unwrap_or(&path).split('/').collect() };
                for part in parts {
                    let part = part.replace("~1", "/").replace("~0", "~");
                    x = match &x {
                        Value::Obj(m) => m.get(&part).cloned().unwrap_or(Value::Null),
                        Value::List(l) => part.parse::<usize>().ok().and_then(|i| l.get(i).cloned()).unwrap_or(Value::Null),
                        _ => Value::Null,
                    };
                }
                x
            }
            ("abs", _) => Value::Num(v.first().map_or(0.0, as_num).abs()),
            ("sqrt", _) => Value::Num(v.first().map_or(0.0, as_num).max(0.0).sqrt()),
            ("floor", _) => Value::Num(v.first().map_or(0.0, as_num).floor() + 0.0),
            ("ceil", _) => Value::Num(v.first().map_or(0.0, as_num).ceil() + 0.0),
            // the number as text with `digits` decimals, rounded as `round` (bind.js the same)
            ("fixed", _) => {
                let d = v.get(1).map_or(0.0, as_num).clamp(0.0, 6.0) as usize;
                let m = 10f64.powi(d as i32);
                let r = (v.first().map_or(0.0, as_num) * m).round() / m;
                let r = if r == 0.0 { 0.0 } else { r };
                Value::Str(format!("{r:.d$}"))
            }
            ("round", _) => {
                let d = v.get(1).map_or(0.0, as_num).clamp(0.0, 6.0) as i32;
                let m = 10f64.powi(d);
                Value::Num((v.first().map_or(0.0, as_num) * m).round() / m)
            }
            // date(y, m, d): a day's start, a month or day past the end going on (m 13: the next
            // year's January; d 0: the month before's last day), as JavaScript's Date.UTC
            ("date", 3) => {
                let n = |i: usize| v.get(i).map_or(0.0, as_num);
                let (y, m, d) = (n(0).floor() as i64, n(1).floor() as i64 - 1, n(2).floor() as i64);
                Value::Num(((days_from_civil(y + m.div_euclid(12), m.rem_euclid(12) + 1, 1) + d - 1) * 86_400) as f64)
            }
            ("date", _) => Value::Num(date(&text(0)).unwrap_or(0.0)),
            ("days", _) => Value::Num(v.first().map_or(0.0, as_num) * 86_400.0),
            ("day", _) => {
                let (y, m, d, _, _) = parts(v.first().map_or(0.0, as_num));
                Value::Str(format!("{y:04}-{m:02}-{d:02}"))
            }
            ("clock", _) => {
                let (_, _, _, h, mi) = parts(v.first().map_or(0.0, as_num));
                Value::Str(format!("{h:02}:{mi:02}"))
            }
            ("weekday", _) => {
                let t = secs(v.first().map_or(0.0, as_num));
                Value::Num(((t.div_euclid(86_400) + 3).rem_euclid(7) + 1) as f64)
            }
            _ => return None,
        })
    }

    /// Unix seconds (or milliseconds, when that large, as `when` takes them), whole.
    fn secs(t: f64) -> i64 {
        let t = if t.abs() > 1e11 { t / 1000.0 } else { t };
        if t.is_finite() { t.floor() as i64 } else { 0 }
    }

    fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
        let y = if m <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let mp = (m + 9) % 12;
        let doy = (153 * mp + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// (year, month, day, hour, minute) of a unix time, in UTC.
    fn parts(t: f64) -> (i64, i64, i64, i64, i64) {
        let s = secs(t);
        let (days, rest) = (s.div_euclid(86_400), s.rem_euclid(86_400));
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        (yoe + era * 400 + i64::from(m <= 2), m, d, rest / 3600, rest % 3600 / 60)
    }

    /// An ISO date, `2026-11-28`, with a time `T10:30` or ` 10:30:15` (seconds may have a
    /// fraction), and a zone `Z` or `+01:00`; without a zone, UTC. Anything else: none.
    /// A commit graph's lanes, newest first: for each commit its lane, its lane's colour, the
    /// lanes in use, and the lines of its row (in lane units: a lane's centre at col + 0.5; y 0 the
    /// row's top, 0.5 the dot, 1 its bottom) with their colours. A lane waits for the commit it
    /// leads to; a commit takes the lane waiting for it (the leftmost), the others waiting for it
    /// join it; its first parent goes on in its lane, the others join a lane waiting for them or
    /// take a free one (a new colour).
    /// Intervals `[start, end)` packed in lanes: each in the lowest lane free at its start, taken
    /// in order of start (then of the list). Gives each one's lane, how many lanes all use, and
    /// how many its group of overlapping intervals uses (a day's column split in that many).
    pub fn pack(spans: &[(f64, f64)]) -> (Vec<usize>, usize, Vec<usize>) {
        let mut order: Vec<usize> = (0..spans.len()).collect();
        order.sort_by(|&a, &b| spans[a].0.partial_cmp(&spans[b].0).unwrap_or(std::cmp::Ordering::Equal).then(a.cmp(&b)));
        let mut lane = vec![0; spans.len()];
        let mut of = vec![1; spans.len()];
        let mut ends: Vec<f64> = Vec::new();
        let (mut group, mut group_end, mut group_lanes, mut lanes) = (Vec::new(), f64::NEG_INFINITY, 0usize, 0usize);
        for &i in &order {
            let (s, e) = spans[i];
            // a new group once nothing before is still going
            if s >= group_end && !group.is_empty() {
                for &j in &group {
                    of[j] = group_lanes;
                }
                group.clear();
                group_lanes = 0;
            }
            let l = ends.iter().position(|&x| x <= s).unwrap_or(ends.len());
            if l == ends.len() {
                ends.push(e);
            } else {
                ends[l] = e;
            }
            lane[i] = l;
            group.push(i);
            group_end = if group.len() == 1 { e } else { group_end.max(e) };
            group_lanes = group_lanes.max(l + 1);
            lanes = lanes.max(l + 1);
        }
        for &j in &group {
            of[j] = group_lanes;
        }
        (lane, lanes, of)
    }

    pub fn lanes(ids: &[String], parents: &[Vec<String>]) -> Vec<(usize, usize, usize, Vec<(f64, f64, f64, f64, usize)>)> {
        let mut active: Vec<Option<(String, usize)>> = Vec::new();
        let mut next = 0;
        let mut out = Vec::new();
        for (id, ps) in ids.iter().zip(parents) {
            let found = active.iter().position(|a| a.as_ref().is_some_and(|a| &a.0 == id));
            let col = found.unwrap_or_else(|| active.iter().position(|a| a.is_none()).unwrap_or(active.len()));
            let color = match found {
                Some(j) => active[j].as_ref().map_or(0, |a| a.1),
                None => {
                    next += 1;
                    next - 1
                }
            };
            let mut lines = Vec::new();
            let mid = col as f64 + 0.5;
            for (j, a) in active.iter_mut().enumerate() {
                let Some((h, c)) = a.clone() else { continue };
                if &h == id {
                    lines.push((j as f64 + 0.5, 0.0, mid, 0.5, c));
                    *a = None;
                } else {
                    lines.push((j as f64 + 0.5, 0.0, j as f64 + 0.5, 1.0, c));
                }
            }
            if active.len() <= col {
                active.resize(col + 1, None);
            }
            for (i, p) in ps.iter().enumerate() {
                // the first parent goes on in this lane (lanes waiting for it meet at it); one a lane
                // to the left already waits for: this lane joins it there and ends (git's `|/`: a
                // branch off the main line frees its lane for the next)
                let left = if i == 0 { active[..col].iter().position(|a| a.as_ref().is_some_and(|a| &a.0 == p)) } else { None };
                if let Some(k) = left {
                    lines.push((mid, 0.5, k as f64 + 0.5, 1.0, active[k].as_ref().map_or(0, |a| a.1)));
                } else if i == 0 {
                    active[col] = Some((p.clone(), color));
                    lines.push((mid, 0.5, mid, 1.0, color));
                } else if let Some(k) = active.iter().position(|a| a.as_ref().is_some_and(|a| &a.0 == p)) {
                    lines.push((mid, 0.5, k as f64 + 0.5, 1.0, active[k].as_ref().map_or(0, |a| a.1)));
                } else {
                    let k = active.iter().position(|a| a.is_none()).unwrap_or(active.len());
                    if k == active.len() {
                        active.push(None);
                    }
                    active[k] = Some((p.clone(), next));
                    lines.push((mid, 0.5, k as f64 + 0.5, 1.0, next));
                    next += 1;
                }
            }
            let used = active.len().max(col + 1);
            while active.last().is_some_and(|a| a.is_none()) {
                active.pop();
            }
            out.push((col, color, used, lines));
        }
        out
    }

    pub fn date(s: &str) -> Option<f64> {
        let b = s.trim().as_bytes();
        let num = |from: usize, len: usize| -> Option<i64> {
            let d = b.get(from..from + len)?;
            d.iter().all(u8::is_ascii_digit).then(|| d.iter().fold(0i64, |a, c| a * 10 + i64::from(c - b'0')))
        };
        let (y, m, d) = (num(0, 4)?, num(5, 2)?, num(8, 2)?);
        if b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
            return None;
        }
        let mut i = 10;
        let (mut h, mut mi, mut sec, mut frac) = (0, 0, 0, 0.0);
        if matches!(b.get(i), Some(b'T' | b't' | b' ')) {
            h = num(i + 1, 2)?;
            if b.get(i + 3) != Some(&b':') {
                return None;
            }
            mi = num(i + 4, 2)?;
            i += 6;
            if b.get(i) == Some(&b':') {
                sec = num(i + 1, 2)?;
                i += 3;
                if b.get(i) == Some(&b'.') {
                    let start = i + 1;
                    i = start;
                    while b.get(i).is_some_and(u8::is_ascii_digit) {
                        i += 1;
                    }
                    if i == start {
                        return None;
                    }
                    frac = format!("0.{}", std::str::from_utf8(&b[start..i]).ok()?).parse().ok()?;
                }
            }
            if h > 23 || mi > 59 || sec > 60 {
                return None;
            }
        }
        let mut offset = 0;
        match b.get(i) {
            None => {}
            Some(b'Z' | b'z') if i + 1 == b.len() => {}
            Some(&c @ (b'+' | b'-')) => {
                let oh = num(i + 1, 2)?;
                let om = match (b.get(i + 3), b.len()) {
                    (Some(b':'), n) if n == i + 6 => num(i + 4, 2)?,
                    (Some(_), n) if n == i + 5 => num(i + 3, 2)?,
                    (None, _) => 0,
                    _ => return None,
                };
                offset = (oh * 3600 + om * 60) * if c == b'-' { -1 } else { 1 };
            }
            _ => return None,
        }
        Some((days_from_civil(y, m, d) * 86_400 + h * 3600 + mi * 60 + sec - offset) as f64 + frac)
    }
}

/// Whether a unix time (seconds or milliseconds, as for `when`) is before `now`; without a clock,
/// false (nothing is known to be over).
pub fn past(t: f64, now: Option<f64>) -> bool {
    let t = if t.abs() > 1e11 { t / 1000.0 } else { t };
    now.is_some_and(|n| t < n)
}

/// A unix time (seconds, or milliseconds when that large) said from `now`: "in 2 h 5 min",
/// "12 min ago", "now". Without `now`, the UTC date and time.
pub fn when(t: f64, now: Option<f64>) -> String {
    let t = if t.abs() > 1e11 { t / 1000.0 } else { t };
    let Some(now) = now else {
        let s = t.floor() as i64;
        let (days, rest) = (s.div_euclid(86_400), s.rem_euclid(86_400));
        // days since 1970-01-01 to a civil date (Howard Hinnant's algorithm)
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + i64::from(m <= 2);
        return format!("{y}-{m:02}-{d:02} {:02}:{:02} UTC", rest / 3600, rest % 3600 / 60);
    };
    let diff = t - now;
    let s = diff.abs().round() as i64;
    if s < 60 {
        return "now".into();
    }
    let (d, h, m) = (s / 86_400, s % 86_400 / 3600, s % 3600 / 60);
    let span = if d > 0 {
        if h > 0 { format!("{d} d {h} h") } else { format!("{d} d") }
    } else if h > 0 {
        if m > 0 { format!("{h} h {m} min") } else { format!("{h} h") }
    } else {
        format!("{m} min")
    };
    if diff > 0.0 { format!("in {span}") } else { format!("{span} ago") }
}

/// `==`: a missing value (a map state's absent key, a missing field) is nothing, so it equals
/// the empty value of the other side (`false`, `0`, `""`) as well as nothing.
fn same(a: &Value, b: &Value) -> bool {
    let empty = |v: &Value| matches!(v, Value::Null | Value::Bool(false)) || matches!(v, Value::Num(n) if *n == 0.0) || matches!(v, Value::Str(s) if s.is_empty());
    match (a, b) {
        (Value::Null, x) | (x, Value::Null) => empty(x),
        (Value::Num(x), Value::Num(y)) => x == y,
        _ => a == b,
    }
}

/// A path's text (`M x y L x y Q cx cy x y C ax ay bx by x y Z`, absolute, numbers apart by
/// spaces or commas; more numbers after a command repeat it, after M as L) as its commands,
/// `[["M", x, y], …]`; empty when it is not one, so nothing is drawn.
pub fn path_commands(d: &str) -> Value {
    let mut out = Vec::new();
    let mut cmd: Option<char> = None;
    let mut nums: Vec<f64> = Vec::new();
    let arity = |c: char| match c {
        'M' | 'L' => 2,
        'Q' => 4,
        'C' => 6,
        _ => 0,
    };
    let toks = d.replace(',', " ");
    let mut toks = toks.split_whitespace().flat_map(|t| {
        // `M10` and `L5` stuck to their numbers
        let (head, rest) = t.split_at(t.chars().next().map_or(0, |c| if c.is_ascii_alphabetic() { c.len_utf8() } else { 0 }));
        [head, rest].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>()
    });
    let flush = |c: char, nums: &mut Vec<f64>, out: &mut Vec<Value>| {
        let mut l = vec![Value::s(c.to_string())];
        l.extend(nums.drain(..).map(Value::Num));
        out.push(Value::List(l));
    };
    loop {
        let t = toks.next();
        match t {
            None => break,
            Some(w) if w.len() == 1 && w.chars().all(|c| c.is_ascii_alphabetic()) => {
                let c = w.chars().next().unwrap();
                if !matches!(c, 'M' | 'L' | 'Q' | 'C' | 'Z') || !nums.is_empty() || (cmd.is_none() && c != 'M') {
                    return Value::List(Vec::new());
                }
                if c == 'Z' {
                    out.push(Value::List(vec![Value::s("Z")]));
                    cmd = Some('Z');
                } else {
                    cmd = Some(c);
                }
            }
            Some(w) => {
                // plain numbers only (no `inf`, `NaN`), as bind.js reads them
                let plain = w.chars().all(|c| c.is_ascii_digit() || "+-.eE".contains(c)) && w.chars().any(|c| c.is_ascii_digit());
                let Ok(x) = w.parse::<f64>().map_err(|_| ()).and_then(|x| if plain { Ok(x) } else { Err(()) }) else { return Value::List(Vec::new()) };
                let c = match cmd {
                    Some('Z') | None => return Value::List(Vec::new()),
                    Some(c) => c,
                };
                nums.push(x);
                if nums.len() == arity(c) {
                    flush(c, &mut nums, &mut out);
                    if c == 'M' {
                        cmd = Some('L');
                    }
                }
            }
        }
    }
    if !nums.is_empty() {
        return Value::List(Vec::new());
    }
    Value::List(out)
}

/// A poly's points: `[[x, y], …]` from a list of `{x, y}`.
fn points(v: &Value) -> Value {
    match v {
        Value::List(ps) => Value::List(
            ps.iter()
                .map(|p| match p {
                    Value::Obj(o) => Value::List(vec![Value::Num(o.get("x").map_or(0.0, as_num)), Value::Num(o.get("y").map_or(0.0, as_num))]),
                    _ => Value::List(vec![Value::Num(0.0), Value::Num(0.0)]),
                })
                .collect(),
        ),
        _ => Value::List(Vec::new()),
    }
}

pub fn as_num(v: &Value) -> f64 {
    match v {
        Value::Num(n) => *n,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Str(s) => s.trim().parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Num(n) => *n != 0.0,
        Value::Str(s) => !s.is_empty(),
        Value::List(l) => !l.is_empty(),
        Value::Obj(_) => true,
    }
}

/// Full screen, a list without `height` takes the height its column leaves; so does each element
/// in a column on the way down to it, as with `fill` (else a host's flex layout gives it none).
fn fill_to_lists(n: &mut Node) {
    fn has_list(n: &Node) -> bool {
        match n.shown {
            Shown::List => n.height.is_none(),
            // a diff scrolls on its own, as such a list does
            Shown::Diff { .. } => n.fills() || n.height.is_none(),
            _ => n.kids.iter().any(has_list),
        }
    }
    if matches!(n.shown, Shown::List) {
        return;
    }
    let column = matches!(n.shown, Shown::Column { .. } | Shown::Stack);
    for k in n.kids.iter_mut() {
        if column && !matches!(k.shown, Shown::List) && has_list(k) && !k.fills() {
            k.css.insert("flex".into(), Value::Num(1.0));
            k.css.insert("min-width".into(), Value::Num(0.0));
        }
        fill_to_lists(k);
    }
}

/// The default keys: `select` to the first list whose rows are clicked, `page` to the first whose
/// rows are not, else to the select list too.
fn assign_nav(root: &mut Node) {
    fn lists<'a>(n: &'a mut Node, out: &mut Vec<&'a mut Node>) {
        if matches!(n.shown, Shown::List) {
            out.push(n);
            return;
        }
        for k in n.kids.iter_mut() {
            lists(k, out);
        }
    }
    let mut all = Vec::new();
    lists(root, &mut all);
    let clicked = |n: &Node| n.kids.iter().any(|k| matches!(&k.shown, Shown::Item { click, .. } if !click.is_empty()));
    let select = all.iter().position(|n| clicked(n));
    let page = all.iter().position(|n| !clicked(n)).or(select);
    if let Some(i) = select {
        all[i].nav.push(Nav::Select);
    }
    if let Some(i) = page {
        all[i].nav.push(Nav::Page);
    }
}

/// Bars without `max` made by the same source line within one loop share the largest value.
fn finish_bars(nodes: &mut [Node]) {
    fn collect(n: &Node, m: &mut BTreeMap<(u32, u32), f64>) {
        if let (true, Shown::Bar { value, .. }) = (n.auto_max, &n.shown) {
            let e = m.entry(n.src).or_insert(0.0);
            *e = e.max(*value);
        }
        n.kids.iter().for_each(|k| collect(k, m));
    }
    fn apply(n: &mut Node, m: &BTreeMap<(u32, u32), f64>) {
        if n.auto_max {
            if let Shown::Bar { max, .. } = &mut n.shown {
                *max = m[&n.src];
                n.auto_max = false;
            }
        }
        n.kids.iter_mut().for_each(|k| apply(k, m));
    }
    let mut maxes = BTreeMap::new();
    nodes.iter().for_each(|n| collect(n, &mut maxes));
    nodes.iter_mut().for_each(|n| apply(n, &maxes));
}

/// A bar alone without `max` is a percentage.
fn default_bars(n: &mut Node) {
    if n.auto_max {
        if let Shown::Bar { max, .. } = &mut n.shown {
            *max = 100.0;
        }
        n.auto_max = false;
    }
    n.kids.iter_mut().for_each(default_bars);
}

/// A text's runs as the tree gives them: `[{text, tone?, b?, i?, mono?, s?, link?, set?, send?,
/// run?, expand?}]` (a link's click with it).
pub fn runs_value(runs: &[crate::md::Run]) -> Value {
    Value::List(
        runs.iter()
            .map(|r| {
                let mut m = BTreeMap::new();
                m.insert("text".to_string(), Value::s(&r.text));
                if !r.tone.is_empty() {
                    m.insert("tone".into(), Value::s(r.tone));
                }
                for (on, k) in [(r.b, "b"), (r.i, "i"), (r.mono, "mono"), (r.s, "s"), (r.mark, "mark")] {
                    if on {
                        m.insert(k.into(), Value::Bool(true));
                    }
                }
                if let Some(l) = &r.link {
                    m.insert("link".into(), Value::s(l));
                }
                if let Some(c) = &r.click {
                    c.put(&mut m);
                }
                Value::Obj(m.into())
            })
            .collect(),
    )
}

/// A text's runs cut as its text was: `split` is the text with line breaks put in (in place of
/// a space, or between letters).
pub fn recut_runs(runs: &[crate::md::Run], split: &str) -> Vec<crate::md::Run> {
    let mut out: Vec<crate::md::Run> = runs.iter().map(|r| crate::md::Run { text: String::new(), ..r.clone() }).collect();
    let mut src = runs.iter().enumerate().flat_map(|(i, r)| r.text.chars().map(move |c| (i, c))).peekable();
    let mut last = 0;
    for c in split.chars() {
        match src.peek() {
            Some(&(i, o)) if o == c => {
                out[i].text.push(c);
                last = i;
                src.next();
            }
            // a line break in place of a space: it takes the space's place
            Some(&(i, ' ')) if c == '\n' => {
                out[i].text.push(c);
                last = i;
                src.next();
            }
            // a line break put in (or the "…" of a cut text): with the run of the letter before it
            _ => out[last].text.push(c),
        }
    }
    out.retain(|r| !r.text.is_empty());
    out
}

/// Formats for the terminal and the tree: numbers plainly.
pub fn short(n: f64) -> String {
    fmt_num(n)
}

/// The width an image is drawn at.
pub fn image_size(width: Option<f64>, height: Option<f64>) -> (f64, f64) {
    match (width, height) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) => (w, (w * 0.75).round()),
        (None, Some(h)) => ((h * 4.0 / 3.0).round(), h),
        (None, None) => (120.0, 90.0),
    }
}

/// A column holding a picture (or anything of fixed width) and texts takes the picture's width:
/// the texts are its captions and are cut to it, instead of widening the column.
fn caption_width(n: &mut Node) {
    if n.width.is_some() || !matches!(n.shown, Shown::Column { .. }) {
        return;
    }
    let fixed = n
        .kids
        .iter()
        .filter_map(|k| match k.shown {
            Shown::Image { pan: true, .. } if k.width.is_none() => None,
            Shown::Image { .. } => Some(image_size(k.width, k.height).0),
            // a canvas's width is its drawing's space: it is drawn as wide as its column
            Shown::Text { .. } | Shown::Canvas { .. } => None,
            _ => k.width,
        })
        .fold(None, |a: Option<f64>, w| Some(a.map_or(w, |a| a.max(w))));
    let has_text = n.kids.iter().any(|k| matches!(k.shown, Shown::Text { .. }) && k.width.is_none());
    // (a column that also holds a list is a view, not a captioned picture)
    let has_list = n.kids.iter().any(|k| matches!(k.shown, Shown::List));
    if let (Some(w), true, false) = (fixed, has_text, has_list) {
        n.width = Some(w);
    }
}

/// What only the data can make wrong: icon names not in the set, buttons that would send nothing.
pub fn data_problems(n: &Node, out: &mut Vec<String>) {
    let name = match &n.shown {
        Shown::Icon(i) => Some(i),
        Shown::Chip { icon: Some(i), .. } => Some(i),
        _ => None,
    };
    if let Some(i) = name {
        if !crate::icons::exists(i) {
            out.push(format!("data: no icon `{i}` (for {}): there are {}", n.id, crate::icons::names()));
        }
    }
    if let Shown::Button { click: Click { send: Some(m), .. }, .. } | Shown::Item { click: Click { send: Some(m), .. }, .. } = &n.shown {
        if m.trim().is_empty() {
            out.push(format!("data: {} would send an empty message", n.id));
        }
    }
    n.kids.iter().for_each(|k| data_problems(k, out));
}

/// Whether a list's rows hold a text that wraps: the host then passes its width (`--width`) and
/// binds again when it changes.
/// The names a list's row template makes (`as`, its loops, its lets), as bind.js `rowNames`.
fn row_names(e: &Elem) -> Vec<String> {
    let mut out = Vec::new();
    if let Kind::List { var, index, sel, .. } = &e.kind {
        out.push(var.clone());
        out.extend(index.clone());
        out.extend(sel.clone());
    }
    fn walk(es: &[Elem], out: &mut Vec<String>) {
        for x in es {
            match &x.kind {
                Kind::Let { name, .. } => out.push(name.clone()),
                Kind::For { var, index, .. } | Kind::List { var, index, .. } => {
                    out.push(var.clone());
                    out.extend(index.clone());
                }
                _ => {}
            }
            walk(&x.kids, out);
            if let Kind::If { otherwise, .. } = &x.kind {
                walk(otherwise, out);
            }
        }
    }
    walk(&e.kids, &mut out);
    out
}

/// Whether rows made from these elements can differ in height (bind.js `variesRows`): a `for`,
/// or an `if` that depends on the row, among elements stacked one under another.
fn varies_rows(es: &[Elem], fixed: &dyn Fn(&Expr) -> Option<bool>, vertical: bool) -> bool {
    es.iter().any(|e| {
        if let Kind::If { cond, otherwise } = &e.kind {
            match fixed(cond) {
                Some(c) => return varies_rows(if c { &e.kids } else { otherwise }, fixed, vertical),
                None if vertical => return true,
                // in a row, a branch that may hold something taller than a line of text (a chip)
                None if taller_than_text(&e.kids) || taller_than_text(otherwise) => return true,
                None => {}
            }
        }
        if matches!(e.kind, Kind::For { .. }) && (vertical || taller_than_text(&e.kids)) {
            return true;
        }
        // a height from the row (a justified gallery's row of pictures, `height (c.h)`)
        if e.props.height.as_ref().is_some_and(|h| fixed(h).is_none()) {
            return true;
        }
        let v = match e.kind {
            Kind::Row => false,
            Kind::Column | Kind::Stack => true,
            _ => vertical,
        };
        varies_rows(&e.kids, fixed, v) || matches!(&e.kind, Kind::If { otherwise, .. } if varies_rows(otherwise, fixed, v))
    })
}

/// Whether these elements hold one taller than a line of text: a row with chips beside its text
/// is taller than one without (a commit graph's rows with a tag; bind.js `tallerThanText`).
fn taller_than_text(es: &[Elem]) -> bool {
    es.iter().any(|e| {
        matches!(e.kind, Kind::Chip(_) | Kind::Button { .. } | Kind::Toggle { .. } | Kind::Input { .. } | Kind::Image(_) | Kind::Column | Kind::Stack)
            || taller_than_text(&e.kids)
            || matches!(&e.kind, Kind::If { otherwise, .. } if taller_than_text(otherwise))
    })
}

pub fn wraps(n: &Node) -> bool {
    // a wrapped text, or a canvas taking the room its row leaves (its width in pixels)
    fn wrapping(n: &Node) -> bool {
        matches!(n.shown, Shown::Text { wrap: true, .. }) || (matches!(n.shown, Shown::Canvas { row: true, .. }) && n.fills()) || n.kids.iter().any(wrapping)
    }
    if matches!(n.shown, Shown::List) {
        // a canvas behind its rows takes its width in pixels too
        return n.varies || !n.behind.is_empty() || n.kids.iter().any(wrapping);
    }
    // a text kept to N lines is cut to them wherever it is (gpui has no line clamp)
    (matches!(n.shown, Shown::Text { wrap: true, .. }) && n.lines.is_some()) || n.kids.iter().any(wraps)
}

/// A CSS attribute's value as bound, in its range; None: left out (nothing, or the wrong sort).
pub fn css_value(name: &str, v: Value) -> Option<Value> {
    let num = |x: f64, lo: f64, hi: f64| Some(Value::Num(x.clamp(lo, hi)));
    match (name, v) {
        (_, Value::Str(s)) => Some(Value::Str(s)),
        ("opacity", Value::Num(x)) => num(x, 0.0, 1.0),
        ("font-size", Value::Num(x)) => num(x, 8.0, 40.0),
        ("font-weight", Value::Num(x)) => num((x / 100.0).round() * 100.0, 400.0, 700.0),
        ("line-height", Value::Num(x)) => num(x, 0.1, 4.0),
        ("flex" | "flex-grow", Value::Num(x)) => num(x, 0.0, 100.0),
        (_, Value::Num(x)) => num(x, 0.0, 100_000.0),
        _ => None,
    }
}

/// Sets what a CSS attribute means on the node's own fields; gives back the value to keep in its
/// `css` (None: it is said by the fields alone).
fn css_field(n: &mut Node, name: &str, v: &Value) -> Option<Value> {
    let s = if let Value::Str(s) = v { s.as_str() } else { "" };
    let x = if let Value::Num(x) = v { Some(*x) } else { None };
    match (name, &mut n.shown) {
        ("flex-direction", Shown::Row { gap, .. }) if s == "column" => {
            n.shown = Shown::Column { gap: *gap };
            None
        }
        ("flex-direction", Shown::Column { gap }) if s == "row" => {
            n.shown = Shown::Row { gap: *gap, wrap: false };
            None
        }
        ("flex-direction", _) => None,
        ("flex-wrap", Shown::Row { wrap, .. }) => {
            *wrap = s == "wrap";
            None
        }
        ("flex-wrap", _) => None,
        ("gap", Shown::Row { gap, .. } | Shown::Column { gap }) => {
            *gap = x.unwrap_or(*gap);
            None
        }
        // between a row's items, or a column's
        ("column-gap", Shown::Row { gap, .. }) | ("row-gap", Shown::Column { gap }) => {
            *gap = x.unwrap_or(*gap);
            None
        }
        ("width", _) if x.is_some() => {
            n.width = x;
            None
        }
        ("height", _) if x.is_some() => {
            n.height = x;
            None
        }
        ("white-space", Shown::Text { wrap, .. }) => {
            *wrap = s == "normal";
            None
        }
        _ => Some(v.clone()),
    }
}

/// A hover that follows the pointer: `at` in its values.
fn follows(p: &syntax::Props) -> bool {
    p.hover.iter().any(|h| syntax::mentions_name(&h.2, "at"))
}

/// A list's or object's members in short (a walk row's `preview`, bind.js the same): `{name:
/// "example", version: 2, …}`, at most about 60 letters; a text at most 20 letters, nested values
/// `{…}` and `[…]`.
fn preview(x: &Value) -> String {
    let short = |v: &Value| -> String {
        match v {
            Value::Str(s) if s.chars().count() > 20 => format!("\"{}…\"", s.chars().take(20).collect::<String>()),
            Value::Str(s) => format!("\"{s}\""),
            Value::Obj(m) => (if m.is_empty() { "{}" } else { "{…}" }).to_string(),
            Value::List(l) => (if l.is_empty() { "[]" } else { "[…]" }).to_string(),
            Value::Null => "null".to_string(),
            v => v.display(),
        }
    };
    let (open, close, parts): (&str, &str, Vec<String>) = match x {
        Value::Obj(m) => ("{", "}", m.iter().map(|(k, v)| format!("{k}: {}", short(v))).collect()),
        Value::List(l) => ("[", "]", l.iter().map(short).collect()),
        _ => return String::new(),
    };
    let mut s = open.to_string();
    for (i, p) in parts.iter().enumerate() {
        let piece = if i > 0 { format!(", {p}") } else { p.clone() };
        if s.chars().count() + piece.chars().count() > 60 {
            s.push_str(if i > 0 { ", …" } else { "…" });
            break;
        }
        s.push_str(&piece);
    }
    s.push_str(close);
    s
}
