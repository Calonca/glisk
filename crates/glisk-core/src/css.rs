//! CSS properties written as attributes (`padding=8`, `white-space="nowrap"`): which glisk takes,
//! on which elements, with which values, and why the others are left out. The parser reads them;
//! `check_attr` checks one and writes its literal values the one way the binders and hosts read
//! them (px as numbers, aliases as their name).

use crate::syntax::{Attr, Expr, ExprKind, TextPart};

/// What a property's value is.
#[derive(Clone, Copy, PartialEq)]
enum Val {
    /// px (a bare number, or "12px"); `pct`: also "50%" of the parent's width.
    Len { pct: bool },
    /// A plain number between these.
    Num(f64, f64),
    /// One of these words (aliases are written as `alias>name`).
    Kw(&'static [&'static str]),
    /// A theme colour's name, maybe with a strength: "good", "good 12%".
    Color,
    /// 400 to 700 (or "normal", "bold").
    Weight,
    /// A multiplier of the font size (a bare number) or px ("20px").
    LineHeight,
    /// Accepted and does nothing (`display="flex"`, `box-sizing="border-box"`): what glisk does
    /// anyway, written by habit.
    Same(&'static str),
}

/// Which elements a property is for.
#[derive(Clone, Copy, PartialEq)]
enum For {
    /// Every drawn element.
    Box,
    /// Rows and columns: how their children are laid out.
    Container,
    /// Elements that show text: text, button, chip, toggle, input.
    Text,
    /// Texts alone.
    TextOnly,
    /// Text, and the fill of a bar, dot, icon or chart.
    Colour,
}

const LEN: Val = Val::Len { pct: false };
const SIZE: Val = Val::Len { pct: true };
const ALIGN: &[&str] = &["start", "center", "end", "stretch", "flex-start>start", "flex-end>end"];

const PROPS: &[(&str, Val, For)] = &[
    ("padding", LEN, For::Box),
    ("padding-top", LEN, For::Box),
    ("padding-right", LEN, For::Box),
    ("padding-bottom", LEN, For::Box),
    ("padding-left", LEN, For::Box),
    ("margin", LEN, For::Box),
    ("margin-top", LEN, For::Box),
    ("margin-right", LEN, For::Box),
    ("margin-bottom", LEN, For::Box),
    ("margin-left", LEN, For::Box),
    ("width", SIZE, For::Box),
    ("height", LEN, For::Box),
    ("min-width", SIZE, For::Box),
    ("max-width", SIZE, For::Box),
    ("min-height", LEN, For::Box),
    ("max-height", LEN, For::Box),
    ("flex", Val::Num(0.0, 100.0), For::Box),
    ("flex-grow", Val::Num(0.0, 100.0), For::Box),
    // 0 keeps a chip or a `clip` text whole when its row is short (1, the default, lets it give way)
    ("flex-shrink", Val::Num(0.0, 1.0), For::Box),
    ("align-self", Val::Kw(ALIGN), For::Box),
    ("border-width", LEN, For::Box),
    ("border-top-width", LEN, For::Box),
    ("border-right-width", LEN, For::Box),
    ("border-bottom-width", LEN, For::Box),
    ("border-left-width", LEN, For::Box),
    ("border-color", Val::Color, For::Box),
    ("border-style", Val::Kw(&["solid", "dashed"]), For::Box),
    ("border-radius", LEN, For::Box),
    ("overflow", Val::Kw(&["hidden", "visible"]), For::Box),
    ("opacity", Val::Num(0.0, 1.0), For::Box),
    ("background-color", Val::Color, For::Box),
    ("display", Val::Same("flex"), For::Box),
    ("box-sizing", Val::Same("border-box"), For::Box),
    ("gap", LEN, For::Container),
    ("row-gap", LEN, For::Container),
    ("column-gap", LEN, For::Container),
    ("flex-direction", Val::Kw(&["row", "column"]), For::Container),
    ("flex-wrap", Val::Kw(&["wrap", "nowrap"]), For::Container),
    ("justify-content", Val::Kw(&["start", "center", "end", "space-between", "space-around", "space-evenly", "flex-start>start", "flex-end>end"]), For::Container),
    ("align-items", Val::Kw(ALIGN), For::Container),
    ("color", Val::Color, For::Colour),
    ("font-size", Val::Num(8.0, 40.0), For::Text),
    ("font-weight", Val::Weight, For::Text),
    ("font-style", Val::Kw(&["normal", "italic"]), For::Text),
    ("font-family", Val::Kw(&["sans", "mono", "monospace>mono", "sans-serif>sans", "system-ui>sans"]), For::Text),
    ("line-height", Val::LineHeight, For::Text),
    ("text-align", Val::Kw(&["left", "center", "right", "start>left", "end>right"]), For::Text),
    ("text-decoration", Val::Kw(&["none", "underline", "line-through"]), For::Text),
    ("white-space", Val::Kw(&["normal", "nowrap"]), For::TextOnly),
    ("text-overflow", Val::Kw(&["ellipsis", "clip"]), For::TextOnly),
];

/// CSS that glisk leaves out on purpose, and what to write instead.
const LEFT_OUT: &[(&[&str], &str)] = &[
    (&["position", "top", "right", "bottom", "left", "inset", "z-index", "transform", "translate", "rotate", "scale", "float"], "nothing is placed by hand: rows and columns place their children; draw a picture in a `canvas`"),
    (&["grid", "grid-template-columns", "grid-template-rows", "grid-template-areas", "grid-column", "grid-row", "grid-area", "grid-auto-flow", "place-items", "place-content"], "no grid: a grid of cards is `row flex-wrap=\"wrap\"`"),
    (&["box-shadow", "text-shadow", "filter", "backdrop-filter", "transition", "animation", "background-image", "background", "outline"], "glisk draws flat boxes in the theme's colours (a background is `background-color`, an outline a `border-width`)"),
    (&["letter-spacing", "word-spacing", "-webkit-line-clamp", "line-clamp", "text-indent", "word-break", "overflow-wrap", "hyphens"], "Herdr cannot draw it (a long text: `white-space=\"normal\"` wraps it)"),
    (&["text-transform"], "change the text itself: `upper(x)`, `lower(x)`"),
    (&["flex-basis"], "not yet: an element keeps its width (`min-width=0` with `flex=1` lets it take what is left)"),
    (&["font", "border", "border-top", "border-right", "border-bottom", "border-left"], "write it out: `font-size`, `font-weight`; `border-width`, `border-color`, `border-style`"),
    (&["vertical-align", "align-content", "justify-items", "justify-self"], "a row places its children with `align-items` and `justify-content`, a child itself with `align-self`"),
    (&["cursor", "pointer-events", "user-select"], "the host shows a pointer on what can be clicked"),
    (&["visibility", "content"], "show or hide an element with `if`"),
    (&["overflow-x", "overflow-y"], "a list scrolls (`list … height N`); other boxes `overflow=\"hidden\"` or not"),
];

/// The theme's colours by name; `transparent` too.
/// The theme's colours; `blue`, `purple` and `cyan` are its terminal colours 4 to 6 (lanes,
/// series, kinds beyond good/bad/warn).
pub const COLORS: &[&str] = &["fg", "muted", "accent", "good", "bad", "warn", "blue", "purple", "cyan", "border", "track", "selected", "transparent"];

/// Whether an element draws a property (a style word's attribute it does not is left out).
pub fn applies_to(name: &str, head: &str) -> bool {
    PROPS.iter().find(|p| p.0 == name).is_some_and(|p| applies(p.2, head))
}

/// Which elements a property is for, and a word for the message.
fn applies(f: For, head: &str) -> bool {
    let shapes = ["rect", "circle", "line", "path", "poly", "label", "picture"];
    match f {
        For::Box => !shapes.contains(&head),
        For::Container => matches!(head, "row" | "column"),
        For::Text => matches!(head, "text" | "button" | "chip" | "toggle" | "input"),
        For::TextOnly => head == "text",
        For::Colour => matches!(head, "text" | "button" | "chip" | "toggle" | "input" | "bar" | "dot" | "icon" | "chart") || shapes.contains(&head),
    }
}

fn for_words(f: For) -> &'static str {
    match f {
        For::Box => "every element but a canvas's shapes",
        For::Container => "rows and columns",
        For::Text => "text, buttons, chips, toggles and inputs (a column passes nothing down to its children)",
        For::TextOnly => "texts",
        For::Colour => "text, buttons, chips, toggles, inputs, and the fill of bars, dots, icons, charts and a canvas's shapes",
    }
}

/// The names glisk takes, for messages.
pub fn names() -> Vec<&'static str> {
    PROPS.iter().map(|p| p.0).collect()
}

/// Checks one attribute on an element `head` (its name as written: `text`, `row`, …) and writes
/// its literal values the binders' way. Errors are messages for the attribute's place.
pub fn check_attr(a: &mut Attr, head: &str) -> Result<(), String> {
    let Some(&(name, val, f)) = PROPS.iter().find(|p| p.0 == a.name) else {
        if let Some((_, why)) = LEFT_OUT.iter().find(|l| l.0.contains(&a.name.as_str())) {
            return Err(format!("`{}` is not drawn by glisk: {why}", a.name));
        }
        let hint = PROPS.iter().map(|p| p.0).find(|n| near(n, &a.name)).map_or(String::new(), |n| format!("; did you mean `{n}`?"));
        return Err(format!("`{}` is not a property glisk draws{hint}", a.name));
    };
    if !applies(f, head) {
        return Err(format!("`{name}` is for {}, not `{head}`", for_words(f)));
    }
    // `display`: only the value glisk has anyway; the others mean something else here
    if let Val::Same(only) = val {
        let lit = literal_text(&a.value);
        return match lit.as_deref() {
            Some(v) if v == only => Ok(()),
            Some("none") => Err("`display=\"none\"`: hide an element with `if`".into()),
            Some("grid") => Err("no grid: a grid of cards is `row flex-wrap=\"wrap\"`".into()),
            Some(v) if name == "display" => Err(format!("`display=\"{v}\"`: an element's kind says how it lays out (`row`, `column`); `display` may only be \"flex\"")),
            Some(v) => Err(format!("`{name}=\"{v}\"`: glisk's boxes are `{only}` (their width counts their padding and border)")),
            None => Err(format!("`{name}` is written out, not worked out: `{name}=\"{only}\"`")),
        };
    }
    // a canvas's shape may take its own colour (`color="#e8a25c"`: a cat's fur, a cover): one
    // that does not follow the theme, so only there
    if name == "color" && crate::syntax::SHAPES.iter().any(|s| s.0 == head) && colours_in(&a.value).is_some_and(|cs| !cs.is_empty() && cs.iter().all(|c| is_hex(c) || COLORS.contains(&c.split(' ').next().unwrap_or("")))) {
        return Ok(());
    }
    let v = normal(&a.value, name, val).map_err(|e| if e.contains("colours are the theme's") { format!("{e}; a canvas's shapes may also take their own, as \"#e8a25c\"") } else { e })?;
    a.value = v;
    Ok(())
}

/// A value checked and written the binders' way: literals in every branch of `a if c else b`.
fn normal(e: &Expr, name: &str, val: Val) -> Result<Expr, String> {
    let lit = |kind: ExprKind| Expr { kind, at: e.at };
    match &e.kind {
        // a style word's attribute while its condition does not hold: none
        ExprKind::Nothing => Ok(e.clone()),
        ExprKind::Cond(t, c, o) => Ok(lit(ExprKind::Cond(Box::new(normal(t, name, val)?), c.clone(), Box::new(normal(o, name, val)?)))),
        // one of a written-out list (`["blue", "purple", "cyan"][i % 3]`: a lane's colour)
        ExprKind::Index(l, i) if matches!(l.kind, ExprKind::List(_)) => {
            let ExprKind::List(items) = &l.kind else { unreachable!() };
            if items.is_empty() {
                return Err(format!("`{name}`: the list to pick from is empty"));
            }
            let items = items.iter().map(|x| normal(x, name, val)).collect::<Result<Vec<_>, _>>()?;
            Ok(lit(ExprKind::Index(Box::new(Expr { kind: ExprKind::List(items), at: l.at }), i.clone())))
        }
        ExprKind::Neg(x) if matches!(x.kind, ExprKind::Num(_)) => Err(format!("`{name}` is not negative here")),
        ExprKind::Num(n) => match val {
            Val::Len { .. } if *n < 0.0 => Err(format!("`{name}` is not negative here")),
            Val::Len { .. } => Ok(lit(ExprKind::Num(*n))),
            Val::Num(lo, hi) if *n < lo || *n > hi => Err(format!("`{name}` is from {} to {}", short(lo), short(hi))),
            Val::Num(..) => Ok(lit(ExprKind::Num(*n))),
            Val::Weight if [400.0, 500.0, 600.0, 700.0].contains(n) => Ok(lit(ExprKind::Num(*n))),
            Val::Weight => Err("`font-weight` is 400, 500, 600 or 700 (or \"normal\", \"bold\")".into()),
            Val::LineHeight if *n > 0.0 && *n <= 4.0 => Ok(lit(ExprKind::Num(*n))),
            Val::LineHeight => Err("`line-height` is a multiplier of the font size from 0 to 4 (`line-height=1.4`), or px in quotes (`line-height=\"20px\"`)".into()),
            Val::Kw(ws) => Err(format!("`{name}` takes {}", words(ws))),
            Val::Color => Err(colour_message(&short(*n))),
            Val::Same(_) => unreachable!(),
        },
        ExprKind::Text(parts) if parts.iter().all(|p| matches!(p, TextPart::Lit(_))) => {
            let s: String = parts.iter().map(|p| if let TextPart::Lit(x) = p { x.as_str() } else { "" }).collect();
            let s = s.trim();
            match val {
                Val::Len { pct } => {
                    if let Some(px) = s.strip_suffix("px").and_then(|x| x.trim().parse::<f64>().ok()) {
                        return if px < 0.0 { Err(format!("`{name}` is not negative here")) } else { Ok(lit(ExprKind::Num(px))) };
                    }
                    if let Some(p) = s.strip_suffix('%').and_then(|x| x.trim().parse::<f64>().ok()) {
                        if !pct {
                            return Err(format!("`{name}` in px only (a bare number): a part of the parent is for widths (`width=\"50%\"`)"));
                        }
                        if !(0.0..=100.0).contains(&p) {
                            return Err(format!("`{name}` is from 0% to 100% of the parent's width"));
                        }
                        return Ok(lit(ExprKind::Text(vec![TextPart::Lit(format!("{}%", short(p)))])));
                    }
                    if s == "auto" {
                        return Err(format!("`{name}=\"auto\"` is what glisk does without it: leave it out"));
                    }
                    Err(format!("`{s}`: write px (a bare number){}; em, rem, vw, vh and calc() are not taken", if pct { " or a part of the parent's width (`\"50%\"`)" } else { "" }))
                }
                Val::Num(..) => Err(format!("`{name}` is a number: `{name}={}`", s.trim_end_matches("px"))),
                Val::Weight => match s {
                    "normal" => Ok(lit(ExprKind::Num(400.0))),
                    "bold" => Ok(lit(ExprKind::Num(700.0))),
                    _ => Err("`font-weight` is 400, 500, 600 or 700 (or \"normal\", \"bold\")".into()),
                },
                Val::LineHeight => match s.strip_suffix("px").and_then(|x| x.trim().parse::<f64>().ok()) {
                    Some(px) if px > 0.0 => Ok(lit(ExprKind::Text(vec![TextPart::Lit(format!("{}px", short(px)))]))),
                    _ => Err("`line-height` is a multiplier of the font size (`line-height=1.4`) or px in quotes (`line-height=\"20px\"`)".into()),
                },
                Val::Kw(ws) => {
                    for w in ws.iter() {
                        let (alias, to) = w.split_once('>').unwrap_or((w, w));
                        if alias == s {
                            return Ok(lit(ExprKind::Text(vec![TextPart::Lit(to.to_string())])));
                        }
                    }
                    let why = match (name, s) {
                        ("align-items" | "align-self", "baseline") => "; `baseline` needs the font's ascent, which the layout does not have".to_string(),
                        ("flex-direction", "row-reverse" | "column-reverse") => "; reverse the list instead (`reverse(x)`)".to_string(),
                        ("white-space", "pre" | "pre-wrap" | "pre-line") => "; a text keeps its line breaks (`\\n`) with \"normal\"".to_string(),
                        ("font-family", _) => "; the theme's two fonts: a named font is missing on another machine".to_string(),
                        ("overflow", "auto" | "scroll") => "; a list scrolls (`list … height N`)".to_string(),
                        _ => String::new(),
                    };
                    Err(format!("`{name}` takes {}{why}", words(ws)))
                }
                Val::Color => {
                    let (c, strength) = match s.split_once(' ') {
                        Some((c, st)) => (c, Some(st.trim())),
                        None => (s, None),
                    };
                    if !COLORS.contains(&c) {
                        return Err(colour_message(s));
                    }
                    if let Some(st) = strength {
                        match st.strip_suffix('%').and_then(|x| x.parse::<f64>().ok()) {
                            Some(p) if (0.0..=100.0).contains(&p) => return Ok(lit(ExprKind::Text(vec![TextPart::Lit(format!("{c} {}%", short(p)))]))),
                            _ => return Err(format!("`{s}`: a colour's strength is a percent, as in \"good 12%\"")),
                        }
                    }
                    Ok(lit(ExprKind::Text(vec![TextPart::Lit(c.to_string())])))
                }
                Val::Same(_) => unreachable!(),
            }
        }
        // worked out when bound: a number for px and numbers; a keyword is written out in each
        // branch, so it is known here
        _ => match val {
            Val::Len { .. } | Val::Num(..) | Val::LineHeight | Val::Weight => Ok(e.clone()),
            Val::Kw(ws) => Err(format!("`{name}`'s words are written out, each in quotes, so they are known before the data: `{name}=(\"{}\" if c else \"{}\")`", ws[0].split('>').next().unwrap(), ws[1].split('>').next().unwrap())),
            Val::Color => Err(format!("`{name}`'s colours are written out, each in quotes: `{name}=(\"good\" if ok else \"bad\")`")),
            Val::Same(_) => unreachable!(),
        },
    }
}

/// Whether a value is a number worked out when bound (the checker checks it as a number).
pub fn is_number(name: &str) -> bool {
    PROPS.iter().any(|p| p.0 == name && matches!(p.1, Val::Len { .. } | Val::Num(..) | Val::LineHeight | Val::Weight))
}

/// The property a word stands for, when it sets one (for "set twice" with an attribute).
pub fn word_sets(word: &str) -> &'static [&'static str] {
    match word {
        "strong" => &["font-weight"],
        "muted" | "good" | "bad" | "warn" | "accent" => &["color"],
        "big" | "huge" => &["font-size"],
        "small" => &["font-size", "color"],
        "mono" => &["font-family", "font-size"],
        "right" => &["text-align"],
        "strike" => &["text-decoration"],
        "fill" => &["flex", "flex-grow", "min-width"],
        "clip" => &["overflow", "white-space", "text-overflow"],
        "wrap" => &["white-space", "flex-wrap"],
        "tint" => &["background-color"],
        "gap" => &["gap"],
        "width" => &["width"],
        "height" => &["height"],
        _ => &[],
    }
}

fn literal_text(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Text(parts) if parts.iter().all(|p| matches!(p, TextPart::Lit(_))) => Some(parts.iter().map(|p| if let TextPart::Lit(x) = p { x.as_str() } else { "" }).collect()),
        _ => None,
    }
}

/// `#rgb`, `#rrggbb` or `#rrggbbaa`: a colour written out (web.js and render.js accept the same).
pub fn is_hex(s: &str) -> bool {
    s.strip_prefix('#').is_some_and(|h| matches!(h.len(), 3 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit()))
}

/// The texts a colour's value can give: a written one, or each branch of `a if c else b`; None
/// when it is worked out otherwise.
fn colours_in(e: &Expr) -> Option<Vec<String>> {
    match &e.kind {
        ExprKind::Cond(a, _, b) => {
            let mut out = colours_in(a)?;
            out.extend(colours_in(b)?);
            Some(out)
        }
        ExprKind::Nothing => Some(Vec::new()),
        _ => literal_text(e).map(|t| vec![t.trim().to_string()]),
    }
}

fn colour_message(s: &str) -> String {
    format!("`{s}`: colours are the theme's, so they follow it: {} (a faint one: \"good 12%\")", COLORS.join(", "))
}

fn words(ws: &[&str]) -> String {
    let names: Vec<String> = ws.iter().filter(|w| !w.contains('>')).map(|w| format!("\"{w}\"")).collect();
    match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        n => format!("{} or {}", names[..n - 1].join(", "), names[n - 1]),
    }
}

fn short(n: f64) -> String {
    if n.fract() == 0.0 { format!("{}", n as i64) } else { format!("{n}") }
}

/// Two names alike: one letter off, a swap, one the start of the other, or the same words in
/// another order (`size-font`).
fn near(a: &str, b: &str) -> bool {
    if b.len() >= 4 && (a.starts_with(b) || b.starts_with(a)) {
        return true;
    }
    let mut x: Vec<&str> = a.split('-').collect();
    let mut y: Vec<&str> = b.split('-').collect();
    x.sort();
    y.sort();
    if x.len() > 1 && x == y {
        return true;
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 2 {
        return false;
    }
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=b.len() {
        d[0][j] = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()] <= 2
}

/// What `glisk css` prints: each property, its values, and what it is for.
pub fn reference() -> String {
    let mut out = String::from("CSS properties as attributes: `column padding=8 gap=6`, `text $t font-weight=600`.\n\
A bare number is px; other values in quotes (`width=\"50%\"`, `white-space=\"nowrap\"`); a value worked\n\
out in parentheses (`padding=(4 if dense else 8)`), each keyword or colour of it written out.\n\
Sets: `style card` at the top with attributes on the lines under it, then `class=card`.\n\
Colours are the theme's: fg muted accent good bad warn border track selected transparent;\n\
a faint one \"good 12%\". No inheritance: each element says its own.\n\n");
    let mut last = None;
    for (name, val, f) in PROPS {
        if last != Some(*f) {
            out.push_str(&format!("for {}:\n", for_words(*f)));
            last = Some(*f);
        }
        let v = match val {
            Val::Len { pct: true } => "px, or \"N%\" of the parent's width".to_string(),
            Val::Len { pct: false } => "px".to_string(),
            Val::Num(lo, hi) => format!("a number from {} to {}", short(*lo), short(*hi)),
            Val::Kw(ws) => words(ws),
            Val::Color => "a theme colour".to_string(),
            Val::Weight => "400, 500, 600, 700, \"normal\", \"bold\"".to_string(),
            Val::LineHeight => "a multiplier (1.4), or \"20px\"".to_string(),
            Val::Same(only) => format!("\"{only}\" (what glisk does anyway)"),
        };
        out.push_str(&format!("  {name:<20} {v}\n"));
    }
    out.push_str("\nThe style words are shortcuts: strong = font-weight=600, muted = color=\"muted\", big =\n\
font-size=17 font-weight=600, huge = font-size=24 font-weight=600, small = font-size=11 color=\"muted\",\n\
mono = font-family=\"mono\" font-size=12, good/bad/warn/accent = color=…, right = text-align=\"right\",\n\
strike = text-decoration=\"line-through\", fill = flex=1 min-width=0, clip = text-overflow=\"ellipsis\"\n\
(cut with …), tint (a row, column or stack) = background-color=\"<tone> 11%\" border-radius=3. A word\n\
and an attribute for the same property on one element are refused. gap=, width=, height= are the\n\
element's own; white-space=\"normal\" wraps a text (max-lines=N: at most N lines), flex-wrap=\"wrap\"\n\
a row, overflow-x=\"auto\" scrolls a row sideways.\n");
    out
}
