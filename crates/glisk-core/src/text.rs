//! The terminal target: the shown tree as lines of text. 8 px is one column.

use crate::bind::{Click, Node, Shown};

const COL: f64 = 8.0;

fn width(s: &str) -> usize {
    s.chars().count()
}

fn fit(s: &str, w: usize) -> String {
    let n = width(s);
    if n <= w {
        format!("{s}{}", " ".repeat(w - n))
    } else if w == 0 {
        String::new()
    } else {
        let t: String = s.chars().take(w - 1).collect();
        format!("{t}…")
    }
}

/// Renders the tree for a terminal `cols` wide. `color` adds ANSI emphasis.
pub fn render(root: &Node, cols: usize, color: bool) -> String {
    let lines = block(root, cols, color);
    let mut out = String::new();
    for l in lines {
        out.push_str(l.trim_end());
        out.push('\n');
    }
    out
}

fn paint(s: String, n: &Node, color: bool) -> String {
    if !color {
        return s;
    }
    let mut codes = Vec::new();
    if n.bold() {
        codes.push("1");
    }
    match n.tone().and_then(|t| t.split(' ').next()) {
        Some("muted") => codes.push("2"),
        Some("good") => codes.push("32"),
        Some("bad") => codes.push("31"),
        Some("accent") => codes.push("36"),
        Some("warn") => codes.push("33"),
        _ => {}
    }
    if n.css_str("text-decoration") == Some("line-through") {
        codes.push("9");
    }
    if codes.is_empty() {
        s
    } else {
        format!("\x1b[{}m{s}\x1b[0m", codes.join(";"))
    }
}

/// The columns a leaf wants, or None when it stretches.
fn want(n: &Node) -> Option<usize> {
    if n.fills() || matches!(n.shown, Shown::Canvas { .. }) {
        return None;
    }
    if matches!(n.shown, Shown::Shape { .. }) {
        return Some(0);
    }
    if let Some(w) = n.width {
        return Some((w / COL).round().max(1.0) as usize);
    }
    match &n.shown {
        Shown::Text { wrap: true, .. } => None,
        Shown::Text { text, .. } => Some(width(text)),
        Shown::Image { path: p, .. } => Some(width(&image_label(p))),
        Shown::Bar { .. } | Shown::Canvas { .. } | Shown::Shape { .. } | Shown::Diff { .. } => None,
        Shown::Chart { values, .. } => Some(values.len().max(1)),
        Shown::Button { label, click, .. } => Some(width(&button_label(label, click)) + 2),
        Shown::Toggle { label, .. } => Some(width(label) + 4),
        Shown::Input { .. } => None,
        Shown::Chip { label, icon } => Some(width(label) + 2 + if icon.is_some() { 2 } else { 0 }),
        Shown::Icon(_) | Shown::Dot => Some(1),
        Shown::Column { .. } | Shown::Stack | Shown::List | Shown::Item { .. } | Shown::Popover { .. } => {
            let ws: Vec<_> = n.kids.iter().map(want).collect();
            if ws.iter().any(|w| w.is_none()) { None } else { ws.into_iter().flatten().max() }
        }
        Shown::Row { gap, wrap } => {
            if *wrap {
                return None;
            }
            let ws: Vec<_> = n.kids.iter().map(want).collect();
            if ws.iter().any(|w| w.is_none()) {
                return None;
            }
            Some(ws.into_iter().flatten().sum::<usize>() + gap_cols(*gap) * n.kids.len().saturating_sub(1))
        }
    }
}

/// A button that sends shows what it sends: `Refresh → "refresh the usage numbers"`; one that
/// runs, the action; one that opens full screen, `⤢`.
fn button_label(label: &str, click: &Click) -> String {
    let mut s = label.to_string();
    if let Some(m) = &click.send {
        s.push_str(&format!(" → \"{m}\""));
    }
    match &click.run {
        Some((action, args)) if action == "refresh" && args.is_empty() => s.push_str(" ↻"),
        Some((action, args)) => s.push_str(&format!(" ▸ {action}{}", args.iter().map(|a| format!(" {a}")).collect::<String>())),
        None => {}
    }
    if click.expand {
        s.push_str(" ⤢");
    }
    s
}

/// Words over lines of `w` columns; a `\n` starts a new line, a word longer than a line is cut.
/// A wrapped text's lines kept to `most` (`wrap N`): the last one kept ends in "…" (within `w`
/// letters) when lines were left out. bind.js's `atMost` is the same.
pub(crate) fn at_most(mut lines: Vec<String>, most: Option<usize>, w: usize) -> Vec<String> {
    let Some(most) = most.filter(|m| lines.len() > *m) else { return lines };
    lines.truncate(most.max(1));
    if let Some(last) = lines.last_mut() {
        let kept: String = last.chars().take(w.max(1) - 1).collect();
        *last = format!("{}…", kept.trim_end());
    }
    lines
}

pub(crate) fn wrap_lines(s: &str, w: usize) -> Vec<String> {
    let mut out = Vec::new();
    for para in s.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let need = width(&line) + usize::from(!line.is_empty()) + width(word);
            if !line.is_empty() && need > w {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
            while width(&line) > w && w > 0 {
                let head: String = line.chars().take(w).collect();
                out.push(head);
                line = line.chars().skip(w).collect();
            }
        }
        out.push(line);
    }
    out
}

fn gap_cols(gap: f64) -> usize {
    ((gap / COL).round() as usize).max(1)
}

fn image_label(p: &str) -> String {
    let name = p.rsplit('/').next().unwrap_or(p);
    format!("[image {name}]")
}

/// Renders `n` into lines of exactly `w` columns.
/// Whether a unit (a column's child, a list's row) holds a rail dot: it is one, or a row with one
/// among its own children, or a list's row made of such a row.
fn rail_unit(n: &Node) -> bool {
    let rail = |k: &Node| matches!(k.shown, Shown::Dot) && k.words.rail;
    match &n.shown {
        Shown::Dot => rail(n),
        Shown::Row { .. } => n.kids.iter().any(rail),
        Shown::Item { .. } => n.kids.len() == 1 && rail_unit(&n.kids[0]),
        _ => false,
    }
}

/// The column of the first dot (● ○) in a unit's lines, past colour codes: (line, column).
fn dot_at(lines: &[String]) -> Option<(usize, usize)> {
    for (li, l) in lines.iter().enumerate() {
        let (mut col, mut esc) = (0, false);
        for ch in l.chars() {
            match ch {
                '\x1b' => esc = true,
                'm' if esc => esc = false,
                _ if esc => {}
                '●' | '○' => return Some((li, col)),
                _ => col += 1,
            }
        }
    }
    None
}

/// `│` at a visible column of a line, where it has a space.
fn put_bar(line: &mut String, at: usize) {
    let (mut col, mut esc) = (0, false);
    for (i, ch) in line.char_indices() {
        match ch {
            '\x1b' => esc = true,
            'm' if esc => esc = false,
            _ if esc => {}
            _ => {
                if col == at {
                    if ch == ' ' {
                        line.replace_range(i..i + 1, "│");
                    }
                    return;
                }
                col += 1;
            }
        }
    }
}

/// Joins the rail dots of consecutive units with `│` above and below each dot; gives, per unit,
/// the dot's column when the line goes on below it (for the gap after it).
fn join_rails(parts: &mut [Vec<String>], rails: &[bool]) -> Vec<Option<usize>> {
    let mut down = vec![None; parts.len()];
    for i in 0..parts.len() {
        if !rails[i] {
            continue;
        }
        let Some((li, col)) = dot_at(&parts[i]) else { continue };
        let up = i > 0 && rails[i - 1];
        let on = i + 1 < parts.len() && rails[i + 1];
        for (j, l) in parts[i].iter_mut().enumerate() {
            if (j < li && up) || (j > li && on) {
                put_bar(l, col);
            }
        }
        if on {
            down[i] = Some(col);
        }
    }
    down
}

fn flat(s: &str) -> String {
    s.replace("\r\n", " ").replace(['\n', '\r'], " ")
}

fn block(n: &Node, w: usize, color: bool) -> Vec<String> {
    // one line: a value's line breaks are spaces (a list row stays one row tall)
    let one = |s: String| vec![paint(fit(&flat(&s), w), n, color)];
    match &n.shown {
        Shown::Text { text, wrap: true } => at_most(wrap_lines(text, w), n.lines, w).into_iter().map(|l| paint(fit(&l, w), n, color)).collect(),
        Shown::Text { text, .. } if n.right() && width(&flat(text)) < w => one(format!("{}{text}", " ".repeat(w - width(&flat(text))))),
        Shown::Text { text, .. } => one(text.clone()),
        Shown::List => {
            // rows that are clicked get a gutter, `›` on the selected one
            let gutter = n.kids.iter().any(|k| matches!(&k.shown, Shown::Item { click, .. } if !click.is_empty()));
            let most = n.height.map(|h| ((h / 18.0).floor() as usize).max(1));
            let mut parts = Vec::new();
            let mut more = None;
            for (i, k) in n.kids.iter().enumerate() {
                if most.is_some_and(|m| i + 1 >= m && n.kids.len() > m) {
                    more = Some(fit(&format!("… {} more", n.kids.len() - i), w));
                    break;
                }
                let selected = matches!(k.shown, Shown::Item { selected: true, .. });
                if gutter {
                    let mark = if selected { "› " } else { "  " };
                    parts.push(block(k, w.saturating_sub(2), color).into_iter().map(|l| format!("{mark}{l}")).collect());
                } else {
                    parts.push(block(k, w, color));
                }
            }
            let rails: Vec<bool> = n.kids.iter().take(parts.len()).map(rail_unit).collect();
            join_rails(&mut parts, &rails);
            let mut out: Vec<String> = parts.into_iter().flatten().collect();
            out.extend(more);
            out
        }
        Shown::Item { .. } => n.kids.iter().flat_map(|k| block(k, w, color)).collect(),
        // a drawing in text: how many shapes, and its labels
        Shown::Canvas { .. } => {
            let labels: Vec<String> = n.kids.iter().filter_map(|k| match &k.shown {
                Shown::Shape { shape: "label", geo, .. } => geo.iter().find(|g| g.0 == "text").map(|g| g.1.display()),
                _ => None,
            }).collect();
            one(format!("▧ drawing, {} shapes{}{}", n.kids.len(), if labels.is_empty() { "" } else { ": " }, labels.join(", ")))
        }
        Shown::Shape { .. } => Vec::new(),
        // a diff without git: what it compares, then its files as given, aligned
        Shown::Diff { attrs } => {
            let mut out = vec![paint(fit(&crate::diff::shown_summary(attrs), w), n, color)];
            let files = attrs.iter().find(|a| a.0 == "files").map(|a| crate::diff::stat_files(&a.1)).unwrap_or_default();
            let counts: Vec<String> = files.iter().map(|f| if f.5 { "binary".to_string() } else { format!("+{} −{}", crate::json::fmt_num(f.3), crate::json::fmt_num(f.4)) }).collect();
            let cw = counts.iter().map(|c| width(c)).max().unwrap_or(0);
            for (f, c) in files.iter().zip(&counts) {
                let name = if f.2.is_empty() { f.1.clone() } else { format!("{} → {}", f.2, f.1) };
                let room = w.saturating_sub(width(&f.0) + cw + 4);
                let name = fit(&name, room);
                let pad = room.saturating_sub(width(&name));
                out.push(paint(fit(&format!("{}  {name}{}  {}{c}", f.0, " ".repeat(pad), " ".repeat(cw - width(c))), w), n, color));
            }
            out
        }
        Shown::Image { path: p, .. } => one(image_label(p)),
        Shown::Bar { value, max, .. } => {
            let frac = if *max > 0.0 { (value / max).clamp(0.0, 1.0) } else { 0.0 };
            let eighths = (frac * w as f64 * 8.0).round() as usize;
            let mut s = "█".repeat(eighths / 8);
            const PART: [&str; 8] = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];
            s.push_str(PART[eighths % 8]);
            let rest = w.saturating_sub(width(&s));
            s.push_str(&"·".repeat(rest));
            vec![paint(s, n, color)]
        }
        Shown::Chart { values, max, .. } => {
            const LEVELS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
            let s: String = values
                .iter()
                .map(|v| if *max > 0.0 { LEVELS[((v / max).clamp(0.0, 1.0) * 7.0).round() as usize] } else { LEVELS[0] })
                .collect();
            one(s)
        }
        Shown::Button { label, selected, click } => {
            let l = button_label(label, click);
            one(if *selected { format!("[{l}]") } else { format!(" {l} ") })
        }
        Shown::Toggle { label, on, .. } => one(format!("[{}] {label}", if *on { "x" } else { " " })),
        Shown::Input { placeholder, value, .. } => {
            let shown = if value.is_empty() { if color { format!("\x1b[2m{placeholder}\x1b[0m") } else { placeholder.clone() } } else { value.clone() };
            one(format!("[{shown}]"))
        }
        Shown::Chip { label, icon } => one(match icon {
            Some(i) => format!("({} {label})", crate::icons::glyph(i)),
            None => format!("({label})"),
        }),
        Shown::Icon(i) => one(crate::icons::glyph(i).to_string()),
        Shown::Dot => one(if n.words.hollow { "○" } else { "●" }.to_string()),
        // the CLI draws an open popover's content or a stack's layers in order
        Shown::Popover { .. } | Shown::Stack => n.kids.iter().flat_map(|k| block(k, w, color)).collect(),
        Shown::Column { gap } => {
            let mut parts: Vec<Vec<String>> = n.kids.iter().map(|k| block(k, w, color)).collect();
            let rails: Vec<bool> = n.kids.iter().map(rail_unit).collect();
            let down = join_rails(&mut parts, &rails);
            let mut out = Vec::new();
            for (i, p) in parts.into_iter().enumerate() {
                if i > 0 && *gap >= 12.0 {
                    let mut g = " ".repeat(w);
                    if let Some(c) = down[i - 1] {
                        put_bar(&mut g, c);
                    }
                    out.push(g);
                }
                out.extend(p);
            }
            out
        }
        Shown::Row { gap, wrap } => {
            let g = gap_cols(*gap);
            let wants: Vec<Option<usize>> = n.kids.iter().map(want).collect();
            let mut widths: Vec<usize> = if *wrap {
                wants.iter().map(|x| x.unwrap_or(10).min(w)).collect()
            } else {
                let fixed: usize = wants.iter().flatten().sum::<usize>() + g * n.kids.len().saturating_sub(1);
                let nfill = wants.iter().filter(|x| x.is_none()).count();
                // bars stop at 40 columns; a `fill` child takes all that is left
                let cap = if n.kids.iter().any(|k| k.fills()) { usize::MAX } else { 40 };
                let share = if nfill > 0 { (w.saturating_sub(fixed) / nfill).clamp(5, cap.max(5)) } else { 0 };
                wants.iter().map(|x| x.unwrap_or(share)).collect()
            };
            // pack into lines (one line unless wrapping)
            let mut lines: Vec<Vec<usize>> = vec![Vec::new()];
            let mut used = 0;
            for (i, kw) in widths.iter_mut().enumerate() {
                let need = *kw + if lines.last().unwrap().is_empty() { 0 } else { g };
                if *wrap && !lines.last().unwrap().is_empty() && used + need > w {
                    lines.push(Vec::new());
                    used = 0;
                }
                used += *kw + if lines.last().unwrap().is_empty() { 0 } else { g };
                lines.last_mut().unwrap().push(i);
            }
            let mut out = Vec::new();
            for (li, idx) in lines.iter().enumerate() {
                if li > 0 && *gap >= 12.0 {
                    out.push(" ".repeat(w));
                }
                let blocks: Vec<Vec<String>> = idx.iter().map(|&i| block(&n.kids[i], widths[i], color)).collect();
                let h = blocks.iter().map(|b| b.len()).max().unwrap_or(0);
                for row in 0..h {
                    let mut s = String::new();
                    for (j, &i) in idx.iter().enumerate() {
                        if j > 0 {
                            s.push_str(&" ".repeat(g));
                        }
                        match blocks[j].get(row) {
                            Some(x) => s.push_str(x),
                            None => s.push_str(&" ".repeat(widths[i])),
                        }
                    }
                    // pad or cut to w, counting only visible characters
                    let visible = strip_ansi(&s);
                    if width(&visible) < w {
                        s.push_str(&" ".repeat(w - width(&visible)));
                    }
                    out.push(s);
                }
            }
            out
        }
    }
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut esc = false;
    for c in s.chars() {
        if esc {
            if c == 'm' {
                esc = false;
            }
        } else if c == '\x1b' {
            esc = true;
        } else {
            out.push(c);
        }
    }
    out
}
