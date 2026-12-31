//! The reference layout: boxes for every element of a shown tree, and what leaves the screen or is
//! cut. Only for the agent's tools; each target lays out with its own toolkit. Text is measured at
//! a fixed width per character, so boxes are close to, not equal to, what a target draws.

use crate::bind::{Node, Shown};
use crate::json::Value;

#[derive(Clone, Debug)]
pub struct Boxed {
    pub id: String,
    pub depth: usize,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub what: String,
    pub leaf: bool,
    /// Inside a row that scrolls sideways: past the right edge is scrolled to, not cut.
    pub sideways: bool,
}

#[derive(Debug, Default)]
pub struct Layout {
    pub boxes: Vec<Boxed>,
    pub issues: Vec<String>,
    pub width: f64,
    pub height: f64,
    /// The screen's height: a list without `height` takes at most what is left of it, and scrolls.
    screen_h: f64,
    /// Inside a list's row: buttons there are compact, one line tall.
    in_row: bool,
    /// Inside a row that scrolls sideways (`row scrolls`).
    sideways: bool,
}

pub fn font_size(n: &Node) -> f64 {
    if let Some(x) = n.css_num("font-size") {
        return x;
    }
    if n.mono() {
        12.0
    } else {
        13.0
    }
}

/// A line's height: `line-height` (a multiplier, or "20px"), else 1.4 times the font size.
pub fn line_height(n: &Node) -> f64 {
    match n.css.get("line-height") {
        Some(Value::Num(m)) => (font_size(n) * m).round(),
        Some(Value::Str(s)) => s.trim_end_matches("px").parse().unwrap_or(18.0),
        _ => (font_size(n) * 1.4).round(),
    }
}

/// A letter's width in the font's size (em), measured on what Herdr draws: a space, narrow
/// letters, m and w, other capitals, digits, other small letters, other signs; wide (CJK) and
/// emoji letters. bind.js's `em` is the same.
pub fn em(c: char) -> f64 {
    match c {
        // a line break is the space it replaced (a text split into its lines averages as it did whole)
        ' ' | '\n' => 0.206,
        'i' | 'l' | 'j' | 't' | 'f' | 'r' | 'I' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' => 0.283,
        'm' | 'w' | 'M' | 'W' => 0.875,
        '0'..='9' => 0.573,
        c if (c as u32) >= 0x1F000 => 1.25,
        c if (c as u32) >= 0x2E80 => 1.0,
        c if c.is_uppercase() => 0.656,
        c if c.is_lowercase() || !c.is_ascii() => 0.579,
        _ => 0.436,
    }
}

/// What a text is estimated to take, unrounded: its letters' widths, 8% over what Herdr draws (its
/// font may differ), bold 7% wider; fixed-width letters 0.6 of the size.
/// The room under a `row scrolls` for its sideways bar (render.js the same).
pub const SCROLL_BAR: f64 = 12.0;
/// A list's row: 6 px sides, and 10 px more on the right kept for the list's scroll bar (it is
/// drawn there, not over the rows' ends)
pub const ROW_SIDES: f64 = 22.0;

/// A letter's width in a fixed-width font (em): 0.6, but wide (CJK) and emoji letters come from
/// another font, as wide as `em` has them. bind.js's `monoEm` is the same.
pub fn mono_em(c: char) -> f64 {
    if (c as u32) >= 0x2E80 { em(c) } else { 0.6 }
}

pub(crate) fn letters_width(s: &str, size: f64, mono: bool, bold: bool) -> f64 {
    if mono {
        return s.chars().map(mono_em).sum::<f64>() * size;
    }
    let sum: f64 = s.chars().map(em).sum();
    sum * size * 1.08 * if bold { 1.07 } else { 1.0 }
}

/// `measure(text, style)`: a text's width in pixels as the layout measures it (bind.js
/// `measureText` the same); `style`'s words: small, big, huge, mono, strong.
pub fn measure(s: &str, style: &str) -> f64 {
    let has = |w: &str| style.split_whitespace().any(|x| x == w);
    let mono = has("mono");
    let size = if has("huge") { 24.0 } else if has("big") { 17.0 } else if has("small") { 11.0 } else if mono { 12.0 } else { 13.0 };
    letters_width(s, size, mono, has("strong")).ceil()
}

fn letters_of(s: &str, n: &Node) -> f64 {
    let (mono, bold, size) = (n.mono(), n.bold(), font_size(n));
    // `md` runs in bold or code: each run as it is drawn (the text whole or split into lines)
    if let Some(runs) = n.runs.as_ref().filter(|rs| rs.iter().any(|r| r.b || r.mono)) {
        if runs.iter().map(|r| r.text.chars().count()).sum::<usize>() == s.chars().count() {
            return runs.iter().map(|r| letters_width(&r.text, size, mono || r.mono, bold || r.b)).sum();
        }
    }
    letters_width(s, size, mono, bold)
}

/// A letter's width in `s` on average (what a line of it holds is counted in letters; a line
/// break counts as the space it replaced, so a text split into its lines averages as it did whole).
fn per_char(s: &str, n: &Node) -> f64 {
    let count = s.chars().count();
    if count == 0 { letters_of("n", n) } else { letters_of(s, n) / count as f64 }
}

pub fn text_width(s: &str, n: &Node) -> f64 {
    letters_of(s, n).ceil()
}

/// A text's lines at `w` pixels, word by word as each line measures (bind.js `wrapPx`): a line of
/// wide letters is not cut. Kept 4 % short of `w` (the host's font is not the table). Mono text
/// by its columns (all letters alike).
pub fn wrap_px(s: &str, n: &Node, w: f64) -> Vec<String> {
    if n.mono() {
        return crate::text::wrap_lines(s, ((w / per_char(s, n)).floor() as usize).max(1));
    }
    let bold = n.bold();
    let (size, room) = (font_size(n), w * 0.96);
    // `md` runs in bold or code: each letter as wide as its run draws it
    if let Some(runs) = n.runs.as_ref().filter(|rs| rs.iter().any(|r| r.b || r.mono)) {
        if runs.iter().map(|r| r.text.as_str()).collect::<String>() == s {
            let ws: Vec<f64> = runs.iter().flat_map(|r| r.text.chars().map(move |c| letters_width(&c.to_string(), size, r.mono, bold || r.b))).collect();
            return wrap_letters(s, &ws, room);
        }
    }
    let wide = |x: &str| letters_width(x, size, false, bold);
    let fits = |x: &str| wide(x) <= room;
    let space = wide(" ");
    let mut out = Vec::new();
    for para in s.split('\n') {
        // (the line's width added up word by word, as rt.js: a long paragraph stays quick there)
        let (mut line, mut line_w) = (String::new(), 0.0);
        for word in para.split(' ') {
            let word_w = wide(word);
            if !line.is_empty() && line_w + space + word_w > room {
                out.push(std::mem::take(&mut line));
            }
            line_w = if line.is_empty() { word_w } else { line_w + space + word_w };
            line = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            // a word longer than the line: cut where it no longer fits
            while line_w > room {
                let cs: Vec<char> = line.chars().collect();
                let mut k = 1;
                while k < cs.len() && fits(&cs[..k + 1].iter().collect::<String>()) {
                    k += 1;
                }
                if k >= cs.len() {
                    break;
                }
                out.push(cs[..k].iter().collect());
                line = cs[k..].iter().collect();
                line_w = wide(&line);
            }
        }
        out.push(line);
    }
    out
}

/// A text's lines, each letter of the width given (as `wrap_px`; bind.js `wrapLetters` the same).
fn wrap_letters(s: &str, widths: &[f64], room: f64) -> Vec<String> {
    let cs: Vec<char> = s.chars().collect();
    let mut sums = vec![0.0];
    for w in widths {
        sums.push(sums[sums.len() - 1] + w);
    }
    let fits = |a: usize, b: usize| sums[b] - sums[a] <= room;
    let text = |a: usize, b: usize| cs[a..b].iter().collect::<String>();
    let mut out = Vec::new();
    // the line so far: its letters from `a` to `b`; a word's from `i` to `j`
    let (mut a, mut b, mut i) = (0, 0, 0);
    loop {
        let j = (i..cs.len()).find(|&k| cs[k] == ' ' || cs[k] == '\n').unwrap_or(cs.len());
        if b > a && !fits(a, j) {
            out.push(text(a, b));
            a = i;
        } else if b == a {
            a = i;
        }
        b = j;
        // a word longer than the line: cut where it no longer fits
        while !fits(a, b) {
            let mut k = 1;
            while a + k < b && fits(a, a + k + 1) {
                k += 1;
            }
            if a + k >= b {
                break;
            }
            out.push(text(a, a + k));
            a += k;
        }
        if j == cs.len() || cs[j] == '\n' {
            out.push(text(a, b));
            a = j + 1;
            b = j + 1;
        }
        if j == cs.len() {
            return out;
        }
        i = j + 1;
    }
}

/// The lines a wrapped text takes at width `w`.
fn wrapped_lines(s: &str, n: &Node, w: f64) -> usize {
    let lines = wrap_px(s, n, w).len();
    n.lines.map_or(lines, |most| lines.min(most.max(1)))
}

const BAR_MIN: f64 = 40.0;
const DOT: f64 = 8.0;

/// Four sides: top, right, bottom, left.
#[derive(Clone, Copy, Default)]
pub struct Sides {
    pub t: f64,
    pub r: f64,
    pub b: f64,
    pub l: f64,
}

impl Sides {
    pub fn h(&self) -> f64 {
        self.l + self.r
    }
    pub fn v(&self) -> f64 {
        self.t + self.b
    }
}

/// A box's sides from CSS: `padding` then `padding-top`…, or `border-width` then `border-top-width`….
fn sides(n: &Node, all: &str, side: impl Fn(&str) -> String) -> Sides {
    let a = n.css_num(all).unwrap_or(0.0);
    let s = |k: &str| n.css_num(&side(k)).unwrap_or(a);
    Sides { t: s("top"), r: s("right"), b: s("bottom"), l: s("left") }
}

/// An element's margin, and its border and padding together (what is inside its box's edge).
pub fn insets(n: &Node) -> (Sides, Sides) {
    if n.css.is_empty() {
        return (Sides::default(), Sides::default());
    }
    let m = sides(n, "margin", |s| format!("margin-{s}"));
    let b = sides(n, "border-width", |s| format!("border-{s}-width"));
    let mut p = sides(n, "padding", |s| format!("padding-{s}"));
    // a button's or chip's padding replaces its own on the sides given (its own is in its width)
    let own = match n.shown {
        Shown::Button { .. } => 10.0,
        Shown::Chip { .. } => 8.0,
        _ => 0.0,
    };
    if own > 0.0 {
        let given = |s: &str| n.css.contains_key("padding") || n.css.contains_key(&format!("padding-{s}"));
        if given("left") {
            p.l -= own;
        }
        if given("right") {
            p.r -= own;
        }
    }
    (m, Sides { t: b.t + p.t, r: b.r + p.r, b: b.b + p.b, l: b.l + p.l })
}

/// A width from CSS: px, or a part of the parent's (`"50%"`).
fn css_len(n: &Node, k: &str, parent: f64) -> Option<f64> {
    match n.css.get(k)? {
        Value::Num(x) => Some(*x),
        Value::Str(s) => s.strip_suffix('%')?.parse::<f64>().ok().map(|p| (parent * p / 100.0).floor()),
        _ => None,
    }
}

/// A flex weight: `flex`/`flex-grow` (0: not stretched), else 1 for what fills.
fn grow(n: &Node) -> Option<f64> {
    n.css_num("flex").or_else(|| n.css_num("flex-grow"))
}

/// The width an element wants (margins in), and whether it stretches to fill what is left.
fn intrinsic(n: &Node) -> (f64, bool) {
    let (mut w, mut fills) = intrinsic_content(n);
    if n.css.is_empty() {
        return (w, fills);
    }
    let (m, inner) = insets(n);
    if let Some(g) = grow(n) {
        fills = g > 0.0;
    }
    // the content's width, its padding and border round it (a set width is the box's own)
    if n.width.is_none() && !fills {
        w += inner.h();
    }
    if let Some(lo) = css_len(n, "min-width", 0.0).filter(|_| !matches!(n.css.get("min-width"), Some(Value::Str(_)))) {
        w = w.max(lo);
    }
    if let Some(hi) = css_len(n, "max-width", 0.0).filter(|_| !matches!(n.css.get("max-width"), Some(Value::Str(_)))) {
        w = w.min(hi);
    }
    (w + m.h(), fills)
}

/// What a child wants in a parent `parent` wide: as `intrinsic`, a part of the parent resolved.
fn want(k: &Node, parent: f64) -> (f64, bool) {
    let (w, f) = intrinsic(k);
    if !matches!(k.css.get("width"), Some(Value::Str(_))) {
        return (w, f);
    }
    let (m, _) = insets(k);
    (css_len(k, "width", parent).unwrap_or(0.0) + m.h(), false)
}

/// The width an element's content wants, and whether it stretches.
fn intrinsic_content(n: &Node) -> (f64, bool) {
    if n.fills() {
        return (BAR_MIN, true);
    }
    // a canvas's width is its drawing's: it is drawn as wide as its place, keeping its aspect; in
    // a list's row 12 px a unit (`fill`: the room its row leaves), as tall as the row
    if let Shown::Canvas { row: true, .. } = n.shown {
        return if n.fills() { (BAR_MIN, true) } else { (row_canvas_w(n), false) };
    }
    // a popover is as wide as what it hangs from (the rest floats)
    if let Shown::Popover { .. } = n.shown {
        return n.kids.first().map_or((0.0, false), intrinsic);
    }
    if matches!(n.shown, Shown::Canvas { .. }) {
        return (BAR_MIN, true);
    }
    // an image that pans spans its place, as a canvas does (unless it has a width)
    if matches!(n.shown, Shown::Image { pan: true, .. }) && n.width.is_none() {
        return (BAR_MIN, true);
    }
    if let Some(w) = n.width {
        return (w, false);
    }
    match &n.shown {
        Shown::Text { wrap: true, .. } => (BAR_MIN, true),
        Shown::Text { text, .. } => (text_width(text, n), false),
        Shown::Image { .. } => (image_size(n).0, false),
        Shown::Bar { .. } | Shown::Chart { .. } => (BAR_MIN, true),
        Shown::Button { label, .. } => (text_width(label, n) + 20.0, false),
        Shown::Toggle { label, .. } => (text_width(label, n) + 22.0, false),
        Shown::Input { .. } => (n.width.unwrap_or(160.0), n.width.is_none()),
        Shown::Chip { label, icon } => (chip_text_width(label) + 16.0 + if icon.is_some() { 17.0 } else { 0.0 }, false),
        Shown::Icon(_) => (n.width.unwrap_or(16.0), false),
        Shown::Popover { .. } => n.kids.first().map_or((0.0, false), intrinsic),
        Shown::Dot => (DOT, false),
        // a list spans its column, as a bar does
        Shown::List => (n.kids.iter().map(|k| intrinsic(k).0).fold(0.0, f64::max) + ROW_SIDES, true),
        Shown::Item { .. } => (n.kids.iter().map(|k| intrinsic(k).0).fold(0.0, f64::max), true),
        Shown::Column { .. } => n.kids.iter().map(intrinsic).fold((0.0, false), |(w, f), (kw, kf)| (w.max(kw), f || kf)),
        Shown::Stack => n.kids.first().map_or((0.0, false), intrinsic),
        Shown::Canvas { .. } | Shown::Shape { .. } => (0.0, false),
        // a diff spans its column (its own panes, scrolled)
        Shown::Diff { .. } => (320.0, true),
        // a row that scrolls sideways spans its column, as a list does
        Shown::Row { wrap: false, .. } if n.words.scrolls => (BAR_MIN, true),
        Shown::Row { gap, wrap } => {
            let kids: Vec<_> = n.kids.iter().map(intrinsic).collect();
            if *wrap {
                (kids.iter().map(|k| k.0).fold(0.0, f64::max), true)
            } else {
                let w = kids.iter().map(|k| k.0).sum::<f64>() + gap * kids.len().saturating_sub(1) as f64;
                (w, kids.iter().any(|k| k.1))
            }
        }
    }
}

/// A text box's height: one line, or `lines` of them; a box of lines that sends with Enter grows
/// from one line with its text's lines, up to `lines`.
pub fn input_height(lines: Option<f64>, sends: bool, value: &str) -> f64 {
    match lines {
        None => 28.0,
        Some(l) if sends => (value.split('\n').count() as f64).clamp(1.0, l) * 18.0 + 12.0,
        Some(l) => l * 18.0 + 12.0,
    }
}

/// Whether a shape of a canvas behind a list's rows reaches row `i`'s band (`y` from i to i + 1):
/// by its rows (a path or polygon: always).
pub fn in_band(k: &Node, i: f64) -> bool {
    let Shown::Shape { shape, geo, .. } = &k.shown else { return false };
    let g = |name: &str| geo.iter().find(|(n, _)| *n == name).map_or(0.0, |(_, v)| crate::bind::as_num(v));
    let (lo, hi) = match *shape {
        "rect" | "picture" => (g("y"), g("y") + g("h")),
        "circle" => (g("y") - g("r"), g("y") + g("r")),
        "line" if geo.iter().any(|(n, _)| *n == "points") => return true,
        "line" => (g("y1").min(g("y2")), g("y1").max(g("y2"))),
        "label" => (g("y") - 0.5, g("y") + 0.5),
        _ => return true,
    };
    lo <= i + 1.0 && hi >= i
}

/// A canvas in a list's row without `fill`: 12 px a unit of its width.
pub fn row_canvas_w(n: &Node) -> f64 {
    (n.width.unwrap_or(0.0) * 12.0).round()
}

/// A canvas drawn `w` wide: its height keeps its drawing's aspect.
/// The least a canvas that fills is tall (unless its aspect is less).
pub const FILL_CANVAS_MIN: f64 = 120.0;

pub fn canvas_height(n: &Node, w: f64) -> f64 {
    match (n.width, n.height) {
        (Some(cw), Some(ch)) if cw > 0.0 => (w * ch / cw).round(),
        _ => 0.0,
    }
}

/// An image that pans without a height: this tall.
pub const PAN_IMAGE_H: f64 = 240.0;

fn image_size(n: &Node) -> (f64, f64) {
    crate::bind::image_size(n.width, n.height)
}

fn describe(n: &Node) -> String {
    let cut = |s: &str| {
        let t: String = s.chars().take(40).collect();
        if t.chars().count() < s.chars().count() { format!("{t}…") } else { t }
    };
    let click = |c: &crate::bind::Click| {
        let mut out = String::new();
        for (state, value) in &c.set {
            out.push_str(&format!(" sets {state} = {}", value.to_json()));
        }
        if let Some(m) = &c.send {
            out.push_str(&format!(" sends {}", crate::json::Value::s(m).to_json()));
        }
        match &c.run {
            Some((action, args)) if action == "refresh" && args.is_empty() => out.push_str(" runs refresh (fetches the data again)"),
            Some((action, args)) => out.push_str(&format!(" runs {action}{}", args.iter().map(|a| format!(" {}", crate::json::Value::s(a).to_json())).collect::<String>())),
            None => {}
        }
        if c.expand {
            out.push_str(" opens full screen");
        }
        out
    };
    match &n.shown {
        Shown::Text { text, wrap } => format!("\"{}\"{}", cut(text), if *wrap { " wraps" } else { "" }),
        Shown::List => format!("{} rows", n.kids.len()),
        Shown::Popover { open } => format!("popover{}", if *open { ", open" } else { "" }),
        Shown::Item { click: c, selected, .. } => format!("{}{}", if *selected { "selected" } else { "" }, click(c)).trim().to_string(),
        Shown::Image { path: p, .. } => cut(p),
        Shown::Bar { value, max, .. } => format!("{} of {}", crate::bind::short(*value), crate::bind::short(*max)),
        Shown::Chart { values, .. } => format!("{} values", values.len()),
        Shown::Button { label, selected, click: c } => format!("\"{}\"{}{}", cut(label), if *selected { " selected" } else { "" }, click(c)),
        Shown::Toggle { label, on, .. } => format!("\"{}\" {}", cut(label), if *on { "on" } else { "off" }),
        Shown::Input { placeholder, value, state, enter, .. } => format!("into {state} \"{}\"{}{}", cut(value), if value.is_empty() { format!(" ({})", cut(placeholder)) } else { String::new() }, if enter.is_empty() { String::new() } else { format!(" enter{}", click(enter)) }),
        Shown::Chip { label, icon } => format!("\"{}\"{}", cut(label), icon.as_ref().map_or(String::new(), |i| format!(" icon {i}"))),
        Shown::Icon(i) => i.clone(),
        Shown::Dot => if n.words.hollow { "hollow".into() } else { String::new() },
        Shown::Row { .. } | Shown::Column { .. } | Shown::Stack => String::new(),
        Shown::Canvas { pan, .. } => format!("{}×{}, {} shapes{}", crate::bind::short(n.width.unwrap_or(0.0)), crate::bind::short(n.height.unwrap_or(0.0)), n.kids.len(), if *pan { ", pans" } else { "" }),
        Shown::Shape { geo, click: c, .. } => format!("{}{}", geo.iter().map(|(k, v)| format!("{k} {}", v.to_json())).collect::<Vec<_>>().join(" "), click(c)),
        Shown::Diff { attrs } => cut(&crate::diff::shown_summary(attrs)),
    }
}

pub fn layout(root: &Node, screen_w: f64, screen_h: f64) -> Layout {
    let mut l = Layout { screen_h, ..Layout::default() };
    let (iw, fills) = intrinsic(root);
    let w = if fills { screen_w } else { iw };
    let h = place(root, 0.0, 0.0, w, 0, &mut l);
    l.width = w;
    l.height = h;
    // Report the outermost element that leaves the screen, not each of its children.
    let mut inside: Option<usize> = None; // depth of the last reported element
    let mut issues = Vec::new();
    for b in &l.boxes {
        if inside.is_some_and(|d| b.depth > d) {
            continue;
        }
        inside = None;
        if b.depth == 0 && !b.leaf {
            continue;
        }
        let (right, bottom) = (b.x + b.w - screen_w, b.y + b.h - screen_h);
        let mut parts = Vec::new();
        if right > 0.5 && !b.sideways {
            parts.push(format!("past the right edge by {} px", right.ceil()));
        }
        if bottom > 0.5 {
            parts.push(format!("past the bottom by {} px", bottom.ceil()));
        }
        if !parts.is_empty() {
            issues.push(format!("{} goes {}", b.id, parts.join(" and ")));
            inside = Some(b.depth);
        }
    }
    l.issues.extend(issues);
    l
}

/// Places `n` at (x, y) in a slot `w` wide (its margins in it); returns the height it takes
/// (margins in). Its box is its border's edge.
fn place(n: &Node, x: f64, y: f64, w: f64, depth: usize, l: &mut Layout) -> f64 {
    let (m, inner) = insets(n);
    let index = l.boxes.len();
    let (bx, by, bw) = (x + m.l, y + m.t, (w - m.h()).max(0.0));
    l.boxes.push(Boxed { id: n.id.clone(), depth, x: bx, y: by, w: bw, h: 0.0, what: describe(n), leaf: n.kids.is_empty() && !matches!(n.shown, Shown::Row { .. } | Shown::Column { .. } | Shown::Stack), sideways: l.sideways });
    let reported = l.issues.len();
    // a list that takes the room left stops at this box's bottom padding, border and margin
    let screen = l.screen_h;
    l.screen_h = screen - inner.b - m.b;
    let content = place_content(n, bx + inner.l, by + inner.t, (bw - inner.h()).max(0.0), depth, l);
    l.screen_h = screen;
    let mut h = content + inner.v();
    // a set height is the box's own (the elements whose `height` sizes their content keep that)
    if let (Some(fh), Shown::Text { .. } | Shown::Bar { .. } | Shown::Button { .. } | Shown::Toggle { .. } | Shown::Chip { .. } | Shown::Dot | Shown::Row { .. } | Shown::Column { .. } | Shown::Stack | Shown::Input { .. }) = (n.height, &n.shown) {
        h = fh;
    }
    if let Some(lo) = n.css_num("min-height") {
        h = h.max(lo);
    }
    if let Some(hi) = n.css_num("max-height") {
        h = h.min(hi);
    }
    // what is cut at its edge is not reported
    if n.css.get("overflow").is_some_and(|v| v.display() == "hidden") {
        l.issues.truncate(reported);
    }
    l.boxes[index].h = h;
    h + m.v()
}

/// The widths of a row's children: a fixed one its own; what fills shares what is left by its
/// weight (`flex`), kept within its `min-width`/`max-width` (one that reaches a bound keeps it,
/// the others share again, as CSS does), at least 40 px unless its `min-width` says less.
fn row_widths(n: &Node, w: f64, gap: f64) -> Vec<f64> {
    let kids: Vec<(f64, bool)> = n.kids.iter().map(|k| want(k, w)).collect();
    let fixed: f64 = kids.iter().filter(|k| !k.1).map(|k| k.0).sum();
    let gaps = gap * kids.len().saturating_sub(1) as f64;
    let bound = |k: &Node, which: &str| {
        // a `fill`'s `min-width=0` is what makes it one: it still keeps 40 px while there is room
        if which == "min-width" && k.fills() {
            return None;
        }
        let (m, _) = insets(k);
        css_len(k, which, w).map(|x| x + m.h())
    };
    let weight = |k: &Node| grow(k).unwrap_or(1.0).max(0.0);
    let mut frozen: Vec<Option<f64>> = vec![None; kids.len()];
    for _ in 0..=kids.len() {
        let taken: f64 = frozen.iter().flatten().sum();
        let wsum: f64 = n.kids.iter().zip(&kids).zip(&frozen).filter(|((_, k), f)| k.1 && f.is_none()).map(|((c, _), _)| weight(c)).sum();
        if wsum <= 0.0 {
            break;
        }
        let unit = (w - fixed - gaps - taken) / wsum;
        let mut changed = false;
        for (i, (c, k)) in n.kids.iter().zip(&kids).enumerate() {
            if !k.1 || frozen[i].is_some() {
                continue;
            }
            let size = unit * weight(c);
            if let Some(hi) = bound(c, "max-width").filter(|hi| size > *hi) {
                frozen[i] = Some(hi);
                changed = true;
            } else if let Some(lo) = bound(c, "min-width").filter(|lo| size < *lo) {
                frozen[i] = Some(lo);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let taken: f64 = frozen.iter().flatten().sum();
    let wsum: f64 = n.kids.iter().zip(&kids).zip(&frozen).filter(|((_, k), f)| k.1 && f.is_none()).map(|((c, _), _)| weight(c)).sum();
    let unit = if wsum > 0.0 { (w - fixed - gaps - taken) / wsum } else { 0.0 };
    let mut widths: Vec<f64> = n
        .kids
        .iter()
        .zip(&kids)
        .zip(&frozen)
        .map(|((c, (kw, kf)), f)| match (kf, f) {
            (false, _) => *kw,
            (true, Some(x)) => *x,
            (true, None) => (unit * weight(c)).max(bound(c, "min-width").unwrap_or(BAR_MIN)),
        })
        .collect();
    // a row that scrolls sideways keeps its children's widths: what is past its edge is scrolled to
    if !n.words.scrolls {
        shrink(n, &mut widths, w - gaps);
    }
    widths
}

/// A row whose children need more than its `room`: its texts give way, as gpui and the page
/// shrink them (min width 0): `fill` texts (spacers) first, down to nothing, then `clip` texts by
/// their widths. Others keep theirs (a text cut without `clip` is reported).
fn shrink(n: &Node, widths: &mut [f64], room: f64) {
    let text_without = |k: &Node, f: fn(&Node) -> bool| matches!(k.shown, Shown::Text { wrap: false, .. }) && f(k) && k.width.is_none() && !k.css.contains_key("width") && (!k.css.contains_key("min-width") || k.fills());
    let mut over = widths.iter().sum::<f64>() - room;
    for (k, kw) in n.kids.iter().zip(widths.iter_mut()) {
        if over > 0.0 && text_without(k, Node::fills) {
            let take = kw.min(over);
            *kw -= take;
            over -= take;
        }
    }
    // clip texts and chips give way together, each in proportion to its width (`flex-shrink=0`
    // keeps one whole); a chip keeps room for "…" and its icon
    let keeps = |k: &Node| k.css.get("flex-shrink").and_then(|v| v.num()) == Some(0.0);
    let chip = |k: &Node| matches!(k.shown, Shown::Chip { .. }) && k.width.is_none() && !k.css.contains_key("width") && !keeps(k);
    let clip = |k: &Node| (text_without(k, Node::clips) && !k.fills() && !keeps(k)) || chip(k);
    let basis: f64 = n.kids.iter().zip(widths.iter()).filter(|(k, _)| clip(k)).map(|(_, w)| *w).sum();
    if over > 0.0 && basis > 0.0 {
        let part = (over / basis).min(1.0);
        for (k, kw) in n.kids.iter().zip(widths.iter_mut()) {
            if clip(k) {
                *kw -= *kw * part;
                if let Shown::Chip { icon, .. } = &k.shown {
                    *kw = kw.max(chip_min(icon.is_some()));
                }
            }
        }
    }
}

/// Where a child goes across its parent: `align-self`, else the parent's `align-items`, else `default`.
fn align_of<'a>(parent: &'a Node, k: &'a Node, default: &'a str) -> String {
    k.css.get("align-self").or_else(|| parent.css.get("align-items")).map_or(default.to_string(), |v| v.display())
}

/// Places the content of `n` at (x, y), `w` wide (inside its padding and border); its height.
fn place_content(n: &Node, x: f64, y: f64, w: f64, depth: usize, l: &mut Layout) -> f64 {
    match &n.shown {
        // first child sets the stack's size; the rest overlay its full bounds
        Shown::Stack => {
            let h = n.kids.first().map_or(0.0, |k| place(k, x, y, w, depth + 1, l));
            for k in n.kids.iter().skip(1) {
                place(k, x, y, w, depth + 1, l);
            }
            h
        }
        // as tall as what it hangs from; the rest floats over what follows (placed under it)
        Shown::Popover { .. } => {
            let h = n.kids.first().map_or(0.0, |k| place(k, x, y, w, depth + 1, l));
            let mut cy = y + h + 4.0;
            // (at its own width when it has one: a long text read in it)
            for k in n.kids.iter().skip(1) {
                cy += place(k, x, cy, k.width.unwrap_or(w), depth + 1, &mut Layout { screen_h: f64::INFINITY, in_row: l.in_row, ..Layout::default() });
            }
            h
        }
        // drawn as wide as it is placed, as tall as its aspect makes it; its shapes are no boxes
        // in a list's row: as tall as the row (it adds nothing to it)
        Shown::Canvas { row: true, .. } => 0.0,
        // `fill`: the room left in its column, at least its aspect's height or 120 px (the
        // smaller), its drawing fitted in it
        Shown::Canvas { .. } if n.fills() && l.screen_h.is_finite() => {
            let aspect = canvas_height(n, w);
            (l.screen_h - y).max(aspect.min(FILL_CANVAS_MIN)).floor()
        }
        Shown::Canvas { .. } => canvas_height(n, w),
        Shown::Shape { .. } => 0.0,
        // the room left in its column (full screen), else its height (320 px without)
        Shown::Diff { .. } if (n.fills() || n.height.is_none()) && l.screen_h.is_finite() => (l.screen_h - y).max(200.0).floor(),
        Shown::Diff { .. } => n.height.unwrap_or(320.0),
        Shown::Text { text, wrap: true } => line_height(n) * wrapped_lines(text, n, w) as f64,
        Shown::Text { text: s, .. } => {
            let need = text_width(s, n);
            if need > w + 0.5 && !n.clips() && !n.fills() {
                let short: String = s.chars().take(40).collect();
                let what = match &n.from {
                    Some(p) => format!("{p} \"{short}\""),
                    None => format!("\"{short}\""),
                };
                l.issues.push(format!("{} ({what}) is cut: the text needs {} px, it gets {}; shorten it or mark the element `clip`", n.id, need.ceil(), w.round()));
            } else if w < need.min(24.0) - 0.5 {
                // a `clip` or `fill` text squeezed so that hardly a letter shows (the room taken by
                // fixed widths beside it: at a narrow size, or a bigger text size, `--zoom 1.5`)
                let short: String = s.chars().take(40).collect();
                l.issues.push(format!("{} (\"{short}\") is squeezed to {} px: hardly a letter shows; give the fixed widths beside it less room at this size", n.id, w.max(0.0).round()));
            }
            line_height(n)
        }
        // `fill`: the room left in its column (full screen), at least its height (120 px without)
        Shown::Image { pan: true, .. } if n.fills() && l.screen_h.is_finite() => (l.screen_h - y).max(n.height.unwrap_or(FILL_CANVAS_MIN)).floor(),
        Shown::Image { pan: true, .. } => n.height.unwrap_or(PAN_IMAGE_H),
        Shown::Image { .. } => image_size(n).1,
        Shown::Bar { .. } => 8.0,
        Shown::Chart { .. } => n.height.unwrap_or(48.0),
        // the design system's one control height, in a list's row too
        Shown::Button { .. } => 24.0,
        Shown::Toggle { .. } => 20.0,
        Shown::Input { lines, enter, value, .. } => input_height(*lines, !enter.is_empty(), value),
        // (the design system's small control height)
        Shown::Chip { .. } => 20.0,
        Shown::Icon(_) => n.width.unwrap_or(16.0),
        Shown::Dot => DOT,
        Shown::List => {
            // rows one under another, all the first row's height; only those in view are kept
            // (a row's content: inside its sides and the bar's gutter)
            let rw = (w - ROW_SIDES).max(0.0);
            let row_h = n.kids.first().map_or(0.0, |k| height_of(k, rw, 0.0, f64::INFINITY));
            let total = row_h * n.kids.len() as f64;
            let room = n.height.unwrap_or((l.screen_h - y).max(row_h));
            // a list that takes drops keeps its height, empty too: there is room to drop on
            let shown = if n.drops && n.height.is_some() { room } else { total.min(room) };
            for (i, k) in n.kids.iter().enumerate() {
                let ky = y + row_h * i as f64;
                if ky + row_h > y + shown + 0.5 {
                    break; // the rest scrolls
                }
                place(k, x + 6.0, ky, rw, depth + 1, l);
            }
            shown
        }
        Shown::Item { .. } => {
            let mut cy = y;
            let was = std::mem::replace(&mut l.in_row, true);
            for k in &n.kids {
                let (kw, kf) = want(k, w);
                let kw = if kf { w } else { kw.min(w) };
                cy += place(k, x, cy, kw, depth + 1, l);
            }
            l.in_row = was;
            cy - y
        }
        Shown::Column { gap } => {
            let mut cy = y;
            for (i, k) in n.kids.iter().enumerate() {
                if i > 0 {
                    cy += gap;
                }
                let (kw, kf) = want(k, w);
                let align = align_of(n, k, "start");
                // a row or column with no alignment set spans its column, as gpui and the page
                // stretch it (a part of its width, `width="50%"` inside, is of that)
                let unset = !k.css.contains_key("align-self") && !n.css.contains_key("align-items");
                let stretch = align == "stretch" || (unset && matches!(k.shown, Shown::Row { .. } | Shown::Column { .. } | Shown::Stack));
                let mut kw = if kf || (stretch && k.width.is_none() && !k.css.contains_key("width")) { w } else { kw };
                if matches!(k.shown, Shown::Text { .. } | Shown::List) && k.width.is_none() {
                    kw = kw.min(w); // a text is cut to its column (`place` reports it); a list's rows too
                } else if kw > w + 0.5 {
                    l.issues.push(format!("{} is wider than its column: {} px in {}", k.id, kw.ceil(), w.round()));
                }
                let kx = match align.as_str() {
                    "center" => x + ((w - kw) / 2.0).max(0.0).round(),
                    "end" => x + (w - kw).max(0.0),
                    _ => x,
                };
                // a list without `height` takes the room left: what comes after it keeps its own
                let after: f64 = if open_list(k) { n.kids[i + 1..].iter().map(|a| gap + height_of(a, w, 0.0, f64::INFINITY)).sum() } else { 0.0 };
                let screen = l.screen_h;
                l.screen_h = screen - after;
                cy += place(k, kx, cy, kw, depth + 1, l);
                l.screen_h = screen;
            }
            cy - y
        }
        Shown::Row { gap, wrap: false } => {
            let widths = row_widths(n, w, *gap);
            // heights first, to centre the children on the row's line
            let heights: Vec<f64> = n.kids.iter().zip(&widths).map(|(k, kw)| height_in(k, *kw, y, l.screen_h, l.in_row)).collect();
            let row_h = heights.iter().cloned().fold(0.0, f64::max);
            // a row of its own height (`row height=44`): its children centred in it (bind.js and
            // Herdr the same)
            let row_h = n.height.map_or(row_h, |fh| row_h.max(fh - insets(n).1.v()));
            // what is left along the row, spread as `justify-content` says
            let count = n.kids.len() as f64;
            let free = (w - widths.iter().sum::<f64>() - gap * (count - 1.0).max(0.0)).max(0.0);
            let (lead, between) = match n.css.get("justify-content").map(|v| v.display()).as_deref() {
                Some("center") => ((free / 2.0).round(), 0.0),
                Some("end") => (free, 0.0),
                Some("space-between") if count > 1.0 => (0.0, free / (count - 1.0)),
                Some("space-around") if count > 0.0 => (free / count / 2.0, free / count),
                Some("space-evenly") => (free / (count + 1.0), free / (count + 1.0)),
                _ => (0.0, 0.0),
            };
            let mut cx = x + lead;
            let scrolls = n.words.scrolls;
            let was_sideways = l.sideways;
            l.sideways = was_sideways || scrolls;
            // a row that fills its column's height holds panes: at the top, not centred
            // in a list's row, one without its own height too (as Herdr draws it: an arrow beside a
            // long text opened under its key stays at the top, and is pressed there)
            // (only when a child may take several lines, a wrapped text or a column: a chip beside a
            // small text is centred on it; bind.js and Herdr the same)
            let tall = n.kids.iter().any(|k| matches!(k.shown, Shown::Text { wrap: true, .. } | Shown::Column { .. } | Shown::Stack));
            let default = if n.fills() || (l.in_row && n.height.is_none() && tall) { "start" } else { "center" };
            for ((k, kw), kh) in n.kids.iter().zip(&widths).zip(&heights) {
                let ky = match align_of(n, k, default).as_str() {
                    "start" | "stretch" => y,
                    "end" => y + row_h - kh,
                    _ => y + ((row_h - kh) / 2.0).round(),
                };
                place(k, cx.round(), ky, *kw, depth + 1, l);
                cx += kw + gap + between;
            }
            l.sideways = was_sideways;
            let used = cx - gap - between - x - lead;
            if used > w + 0.5 && !n.kids.is_empty() && !scrolls {
                l.issues.push(format!("{}: its children need {} px, it has {}", n.id, used.ceil(), w.round()));
            }
            // a row that scrolls sideways keeps 12 px under its children for its bar, when they are
            // wider than it (bind.js the same)
            row_h + if scrolls && used > w + 0.5 { SCROLL_BAR } else { 0.0 }
        }
        Shown::Row { gap, wrap: true } => {
            let (mut cx, mut cy, mut line_h) = (x, y, 0.0f64);
            // between lines: `row-gap`, else the gap
            let line_gap = n.css_num("row-gap").unwrap_or(*gap);
            for k in &n.kids {
                let (kw, kf) = want(k, w);
                let kw = if kf { kw.max(BAR_MIN) } else { kw };
                if cx > x && cx + kw > x + w {
                    cx = x;
                    cy += line_h + line_gap;
                    line_h = 0.0;
                }
                let kh = place(k, cx, cy, kw, depth + 1, l);
                line_h = line_h.max(kh);
                cx += kw + gap;
            }
            cy + line_h - y
        }
    }
}

/// A list without `height`, or an element holding one (not inside another list): it takes the
/// room left in its column.
fn open_list(n: &Node) -> bool {
    match n.shown {
        Shown::List => n.height.is_none(),
        // a canvas that fills takes the room left as such a list does
        Shown::Canvas { row: false, .. } if n.fills() => true,
        // and so does a panned picture that fills
        Shown::Image { pan: true, .. } if n.fills() => true,
        // a diff scrolls on its own, as a list without `height` does
        Shown::Diff { .. } => n.fills() || n.height.is_none(),
        _ => n.kids.iter().any(open_list),
    }
}

/// A list row's height as the reference layout measures it (rows do not wrap, so width is moot).
pub fn row_height(n: &Node) -> f64 {
    height_of(n, 100_000.0, 0.0, f64::INFINITY)
}

/// The height an element will take at width `w` placed at `y`, without recording boxes.
fn height_of(n: &Node, w: f64, y: f64, screen_h: f64) -> f64 {
    height_in(n, w, y, screen_h, false)
}

/// The same inside a list's row or not (where buttons are compact).
fn height_in(n: &Node, w: f64, y: f64, screen_h: f64, in_row: bool) -> f64 {
    let mut scratch = Layout { screen_h, in_row, ..Layout::default() };
    place(n, 0.0, y, w, 0, &mut scratch)
}

/// The tree with boxes, one line per element, indented like the source.
pub fn tree_text(l: &Layout) -> String {
    let mut out = String::new();
    for b in &l.boxes {
        out.push_str(&format!(
            "{}{} {},{} {}×{}{}\n",
            "  ".repeat(b.depth),
            b.id,
            b.x.round(),
            b.y.round(),
            b.w.round(),
            b.h.round(),
            if b.what.is_empty() { String::new() } else { format!("  {}", b.what) }
        ));
    }
    out
}

/// Chips use 12 px text.
/// The narrowest a chip is drawn: its padding, "…" and its icon.
pub fn chip_min(icon: bool) -> f64 {
    if icon { 39.0 } else { 22.0 }
}

fn chip_text_width(s: &str) -> f64 {
    letters_width(s, 12.0, false, false).ceil()
}

/// Splits the wrapped texts in lists' rows into lines at the width each gets when the widget is
/// `screen_w` wide, and gives each such row its height: a list keeps building only the rows in
/// view, each its own height. Mono text is cut at the column (code keeps its spaces), other text
/// between words.
pub fn split_wrapped(root: &mut Node, screen_w: f64) {
    if !crate::bind::wraps(root) {
        return;
    }
    let l = layout(root, screen_w, 1.0);
    let widths: std::collections::HashMap<String, f64> = l.boxes.iter().map(|b| (b.id.clone(), b.w)).collect();
    fn split_text(n: &mut Node, w: &std::collections::HashMap<String, f64>) {
        // a canvas in the row: its width in pixels (the host draws its shapes to it)
        if matches!(n.shown, Shown::Canvas { row: true, .. }) {
            n.pw = w.get(&n.id).map(|x| x.round());
            return;
        }
        let mono = n.mono();
        // the text's own width: inside its padding and border
        let (pad, most, size) = (insets(n).1.h(), n.lines, font_size(n));
        let letter = match &n.shown {
            Shown::Text { text, .. } => per_char(text, n),
            _ => 0.0,
        };
        // (proportional text: its lines as they measure, worked out before the text is changed)
        let by_px = match (&n.shown, w.get(&n.id)) {
            (Shown::Text { text, wrap: true }, Some(width)) if !mono => Some(wrap_px(text, n, width - pad)),
            _ => None,
        };
        if let Shown::Text { text, wrap: true } = &mut n.shown {
            let Some(width) = w.get(&n.id) else { return };
            let cols = (((width - pad) / letter).floor() as usize).max(1);
            // mono: the room in the font's size (em), so a line holds what fits by width
            let room_em = (width - pad) / size;
            let lines = if mono {
                text.split('\n')
                    .flat_map(|line| {
                        let chars: Vec<char> = line.chars().collect();
                        let mut out = Vec::new();
                        let mut at = 0;
                        while at < chars.len() || out.is_empty() {
                            // as many letters as fit the room by their widths (wide ones take
                            // more), at least one
                            let mut end = (at + 1).min(chars.len());
                            let mut used = chars.get(at).map_or(0.0, |&c| mono_em(c));
                            while end < chars.len() && used + mono_em(chars[end]) <= room_em + 1e-9 {
                                used += mono_em(chars[end]);
                                end += 1;
                            }
                            // at a space in the line's second half, so words stay whole
                            if end < chars.len() {
                                if let Some(sp) = (at + (end - at) / 2..end).rev().find(|&i| chars[i] == ' ') {
                                    end = sp + 1;
                                }
                            }
                            out.push(chars[at..end].iter().collect::<String>());
                            at = end;
                        }
                        out
                    })
                    .collect::<Vec<_>>()
            } else {
                by_px.unwrap_or_default()
            };
            *text = crate::text::at_most(lines, most, cols).join("\n");
            // a code's runs are cut where its text was (other text is rewrapped: its runs go)
            n.runs = match (&n.runs, mono) {
                (Some(r), true) => Some(crate::bind::recut_runs(r, text)),
                (Some(r), false) if r.iter().any(|x| x.marked()) => Some(crate::bind::recut_runs(r, text)),
                _ => None,
            };
        }
        for k in n.kids.iter_mut() {
            split_text(k, w);
        }
    }
    fn walk(n: &mut Node, widths: &std::collections::HashMap<String, f64>) {
        if matches!(n.shown, Shown::List) {
            let Some(&lw) = widths.get(&n.id) else { return };
            // (a list of one-line rows, the files beside a diff: nothing to measure)
            if !crate::bind::wraps(n) {
                return;
            }
            // a canvas behind the rows: as wide as a row's content (inside its 6 px sides) less
            // its margins, in pixels
            for b in n.behind.iter_mut() {
                let m = b.css_num("margin-left").unwrap_or(0.0) + b.css_num("margin-right").unwrap_or(0.0);
                b.pw = Some((lw - ROW_SIDES - m).max(0.0).round());
            }
            n.rowh = n.kids.first().map(|k| row_height(k).round());
            for item in n.kids.iter_mut() {
                let mut scratch = Layout { screen_h: f64::INFINITY, ..Layout::default() };
                place(item, 0.0, 0.0, lw - ROW_SIDES, 0, &mut scratch);
                let w: std::collections::HashMap<String, f64> = scratch.boxes.iter().map(|b| (b.id.clone(), b.w)).collect();
                split_text(item, &w);
                item.height = Some(height_of(item, lw - ROW_SIDES, 0.0, f64::INFINITY).round());
            }
            // rows that do not wrap, all one line high (a diff without wrap): no heights, the
            // host draws rows of one height (rt.js oneHeight)
            fn wrapping(n: &Node) -> bool {
                matches!(n.shown, Shown::Text { wrap: true, .. }) || (matches!(n.shown, Shown::Canvas { row: true, .. }) && n.fills()) || n.kids.iter().any(wrapping)
            }
            if n.behind.is_empty() && !n.kids.is_empty() && !n.kids.iter().any(wrapping) && n.kids.iter().all(|k| k.height == n.rowh) {
                for k in n.kids.iter_mut() {
                    k.height = None;
                }
            }
            return;
        }
        // a text kept to N lines, outside a list: cut to them at its width
        if matches!(n.shown, Shown::Text { wrap: true, .. }) && n.lines.is_some() {
            split_text(n, widths);
        }
        for k in n.kids.iter_mut() {
            walk(k, widths);
        }
    }
    walk(root, &widths);
}
