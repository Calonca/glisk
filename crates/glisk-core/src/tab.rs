//! The icon of a tab: a drawing in the language's own shapes, small enough for a tab bar.
//!
//! A widget gives its own as `canvas 16 16 layer="tab"`. A drawing given to one tab from outside
//! (a host's property, a file) is the shapes alone, or one or two letters or digits: [`source`]
//! makes a widget of it.

use crate::bind::{Node, Shown};
use crate::json::Value;
use crate::syntax::{Diag, SHAPES};

/// How large a host draws it, in its pixels.
pub const SIZE: f64 = 14.0;

/// More shapes than this are not told apart at [`SIZE`] (and a tab bar draws them on every frame).
pub const MOST: usize = 24;

const HEAD: &str = "canvas 16 16 layer=\"tab\"";

/// An accent written after its letter.
fn accent(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}')
}

/// What an icon's label is written with: letters, digits and the signs on a keyboard. Every other
/// character is a picture (or part of one), with a look of its own that no colour changes.
fn written(c: char) -> bool {
    let picture = matches!(c as u32, 0x2100..=0x2bff | 0x3200..=0x33ff | 0xfe00..=0xfe0f | 0x1f000..=0x1ffff);
    c.is_ascii_graphic() || accent(c) || (c.is_alphanumeric() && !picture)
}

/// A drawing as a widget's text, and whether it was wrapped (its lines are then one further down
/// and two columns in: [`unwrapped`] puts an error back in its place).
pub fn source(text: &str) -> (String, bool) {
    let t = text.trim();
    // (a picture character too, so that it is refused as one)
    let short = t.chars().filter(|c| !accent(*c)).count() <= 2 || !t.chars().all(written);
    if !t.is_empty() && short && !t.chars().any(|c| c.is_whitespace() || c.is_control()) {
        let quoted: String = t.chars().flat_map(|c| if matches!(c, '"' | '\\' | '{' | '}') { vec!['\\', c] } else { vec![c] }).collect();
        return (format!("{HEAD}\n  label 8 8 \"{quoted}\" align=\"center\"\n"), true);
    }
    let first = text.lines().map(str::trim_start).find(|l| !l.is_empty() && !l.starts_with("--")).unwrap_or("");
    let word = first.split_whitespace().next().unwrap_or("");
    if SHAPES.iter().any(|s| s.0 == word) || matches!(word, "polyline" | "picture") {
        return (std::iter::once(HEAD.to_string()).chain(text.lines().map(|l| format!("  {l}"))).collect::<Vec<_>>().join("\n") + "\n", true);
    }
    (text.to_string(), false)
}

pub fn unwrapped(mut d: Diag) -> Diag {
    d.at.line = d.at.line.saturating_sub(1).max(1);
    d.at.col = d.at.col.saturating_sub(2).max(1);
    d
}

/// Why a shape cannot be read in a tab: `nums` its values as far as they are known, `text` its
/// last one when that is a text, `side` the icon's in its own units.
pub fn problem(shape: &str, nums: &[Option<f64>], text: Option<&str>, side: f64) -> Option<String> {
    let px = SIZE / side;
    let n = |i: usize| nums.get(i).copied().flatten();
    let shown = |v: f64| format!("{}", (v * px * 10.0).round() / 10.0);
    let small = |what: &str, v: f64| Some(format!("too small for a tab: {what} is {} px where the icon is {SIZE} px wide (make it {} or more)", shown(v), (1.0 / px * 10.0).ceil() / 10.0));
    let away = |x: (f64, f64), y: (f64, f64)| (x.1 <= 0.0 || y.1 <= 0.0 || x.0 >= side || y.0 >= side).then(|| format!("this {shape} is outside the icon, which goes from 0 to {side} each way"));
    match shape {
        "picture" => Some("a tab's icon is drawn from shapes, not from a picture's file".into()),
        "rect" => {
            for (i, what) in [(2, "this rect's width"), (3, "this rect's height")] {
                if let Some(v) = n(i).filter(|v| v * px < 1.0) {
                    return small(what, v);
                }
            }
            let (x, y, w, h) = (n(0)?, n(1)?, n(2)?, n(3)?);
            away((x, x + w), (y, y + h))
        }
        "circle" => {
            if let Some(r) = n(2).filter(|r| r * 2.0 * px < 1.0) {
                return small("this circle's diameter", r * 2.0);
            }
            let (x, y, r) = (n(0)?, n(1)?, n(2)?);
            away((x - r, x + r), (y - r, y + r))
        }
        "label" => {
            if 12.0 * px < 8.0 {
                return Some(format!("letters are 12 units high, {} px in a tab with this canvas: use `canvas 16 16`", shown(12.0)));
            }
            let text = text?.trim();
            if !text.chars().all(|c| written(c) || c.is_whitespace()) {
                return Some(format!("`{text}` is an emoji or another picture character: a tab's icon takes letters, digits and shapes, so draw it with shapes"));
            }
            let c = text.chars().filter(|c| !accent(*c)).count();
            if c > 2 {
                return Some(format!("a tab's icon has room for one or two characters, not {c}: the tab's name is beside it"));
            }
            away((n(0)?, n(0)? + 1.0), (n(1)? - 6.0, n(1)? + 6.0))
        }
        "path" => match crate::bind::path_commands(text?) {
            Value::List(c) if c.is_empty() => Some("this path draws nothing: `path \"M x y L x y Q cx cy x y C … Z\"`, in capitals".into()),
            _ => None,
        },
        _ => None,
    }
}

/// Why a bound icon cannot be drawn in a tab.
pub fn drawable(icon: &Node) -> Result<(), String> {
    let side = icon.width.unwrap_or(16.0);
    if icon.kids.is_empty() {
        return Err("the icon has no shapes".into());
    }
    if icon.kids.len() > MOST {
        return Err(format!("{} shapes: a tab's icon has room for {MOST} at most", icon.kids.len()));
    }
    for k in &icon.kids {
        let Shown::Shape { shape, geo, .. } = &k.shown else { continue };
        let nums: Vec<Option<f64>> = geo.iter().filter(|g| !matches!(g.0, "stroke" | "round" | "points" | "d" | "text" | "path")).map(|g| Some(crate::bind::as_num(&g.1))).collect();
        let text = geo.iter().find(|g| g.0 == "text").map(|g| g.1.display());
        if let Some(why) = problem(shape, &nums, text.as_deref(), side) {
            return Err(why);
        }
        if *shape == "path" && geo.iter().any(|g| g.0 == "d" && matches!(&g.1, Value::List(c) if c.is_empty())) {
            return Err("a path draws nothing".into());
        }
    }
    Ok(())
}
