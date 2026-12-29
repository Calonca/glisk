//! The web target: the shown tree as an HTML fragment with its own scoped style. Colours are CSS
//! variables (`--glisk-fg`, `--glisk-muted`, `--glisk-accent`, `--glisk-good`, `--glisk-bad`, `--glisk-warn`,
//! `--glisk-track`, `--glisk-border`, `--glisk-selected`; for the controls `--glisk-surface`,
//! `--glisk-hover`, `--glisk-edge`, `--glisk-solid`, `--glisk-on-solid`, `--glisk-popover`), so a
//! host page themes it by setting them on any ancestor. Without them they are the glisk design
//! system's Light and Dark colours (its controls, corners and Inter as Herdr's glisk mod draws
//! them), and follow the host's `color-scheme` (light unless
//! the page declares `color-scheme: dark` or `light dark`), never the system's alone: a light page
//! in a dark system keeps dark text. A widget with state also gets a script that binds again in
//! the page on each click, with the widget compiled (`glisk js`) and the Herdr mod's own rt.js (see
//! `page`).

use crate::bind::{Click, Node, Shown};
use crate::json::Value;
use std::fmt::Write;

pub const STYLE: &str = "\
.glisk{--g-fg:var(--glisk-fg,light-dark(oklch(15% 0 0),oklch(96% 0 0)));--g-muted:var(--glisk-muted,light-dark(oklch(46% 0 0),oklch(77% 0 0)));\
--g-accent:var(--glisk-accent,light-dark(oklch(33% 0 0),oklch(80% 0 0)));--g-good:var(--glisk-good,light-dark(oklch(50% .12 162),oklch(79% .14 162)));\
--g-bad:var(--glisk-bad,light-dark(oklch(53% .18 10),oklch(71% .155 8)));--g-warn:var(--glisk-warn,light-dark(oklch(55% .12 68),oklch(83% .12 78)));--g-track:var(--glisk-track,light-dark(oklch(89.5% 0 0),oklch(33% 0 0)));\
--g-blue:var(--glisk-blue,light-dark(oklch(51% .11 240),oklch(79% .095 236)));--g-purple:var(--glisk-purple,light-dark(oklch(51% .16 290),oklch(74% .125 290)));--g-cyan:var(--glisk-cyan,light-dark(oklch(50% .095 182),oklch(79% .13 182)));\
--g-border:var(--glisk-border,light-dark(oklch(93.5% 0 0),oklch(29% 0 0)));--g-selected:var(--glisk-selected,light-dark(oklch(33% 0 0/.1),oklch(80% 0 0/.13)));\
--g-surface:var(--glisk-surface,light-dark(oklch(100% 0 0),oklch(21.5% 0 0)));--g-hover:var(--glisk-hover,light-dark(oklch(97.8% 0 0),oklch(26% 0 0)));\
--g-edge:var(--glisk-edge,light-dark(oklch(59% 0 0),oklch(64% 0 0)));--g-solid:var(--glisk-solid,light-dark(oklch(23% 0 0),oklch(93% 0 0)));\
--g-on-solid:var(--glisk-on-solid,light-dark(oklch(100% 0 0),oklch(19% 0 0)));--g-popover:var(--glisk-popover,light-dark(oklch(100% 0 0),oklch(24% 0 0)));\
font:13px/1.4 Inter,\"Inter Variable\",system-ui,sans-serif;color:var(--g-fg)}
.glisk :focus-visible{outline:2px solid var(--g-fg);outline-offset:2px}
@media (prefers-reduced-motion:reduce){.glisk *{transition:none!important}}
.glisk *{box-sizing:border-box}
.glisk .r{display:flex;align-items:center;min-width:0}.glisk .r.sc{overflow-x:auto}.glisk .r.sc>*{flex:none}
.glisk .w{flex-wrap:wrap;align-items:flex-start}
.glisk .c{display:flex;flex-direction:column;min-width:0}
.glisk .st{position:relative;display:flex;flex-direction:column;min-width:0}.glisk .st>.fl{flex:1 1 auto}.glisk .st>.r.fl{align-items:stretch}
.glisk .st>:nth-child(n+2){position:absolute;inset:0;pointer-events:none}
.glisk .st>:nth-child(n+2) :is(button,input,textarea,a.lk,[data-set],[data-send],[data-run],[data-expand],[data-copy],[data-hv],[data-pt],[data-pan],[data-draw],[data-seek],[data-drag]){pointer-events:auto}
.glisk .t{white-space:nowrap;overflow:hidden;text-overflow:ellipsis;min-width:0}
.glisk .tw{white-space:pre-wrap;overflow-wrap:anywhere;min-width:0}.glisk .r>.t:not(.cl):not(.fl){flex-shrink:.001}
.glisk .mo{font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:12px}
.glisk .ls{display:flex;flex-direction:column;overflow:auto;min-height:0;min-width:0}
.glisk .c>.ls{flex:1 1 auto}
.glisk .it{display:flex;flex-direction:column;flex:none;min-width:0;padding:1px 6px;border-radius:6px;content-visibility:auto;contain-intrinsic-size:auto 20px}
.glisk img[data-set],.glisk img[data-send],.glisk img[data-run],.glisk img[data-expand]{cursor:pointer}
.glisk .it[data-set],.glisk .it[data-send],.glisk .it[data-run],.glisk .it[data-expand]{cursor:pointer}.glisk .r[data-set],.glisk .c[data-set],.glisk .st[data-set],.glisk .r[data-send],.glisk .c[data-send],.glisk .st[data-send],.glisk .r[data-run],.glisk .c[data-run],.glisk .st[data-run]{cursor:pointer}
.glisk .it[data-set]:hover,.glisk .it[data-send]:hover,.glisk .it[data-run]:hover,.glisk .it[data-expand]:hover{background:var(--g-hover)}
.glisk .it.on{background:var(--g-selected)}
.glisk .rt{text-align:right}.glisk .stk{text-decoration:line-through}
.glisk .ti{border-radius:3px}.glisk .ti-plain{background:var(--g-track)}
.glisk .ti-good{background:color-mix(in srgb,var(--g-good) 12%,transparent)}.glisk .ti-bad{background:color-mix(in srgb,var(--g-bad) 12%,transparent)}
.glisk .ti-warn{background:color-mix(in srgb,var(--g-warn) 12%,transparent)}.glisk .ti-acc{background:color-mix(in srgb,var(--g-accent) 12%,transparent)}
.glisk .s{font-weight:600}.glisk .m{color:var(--g-muted)}.glisk .big{font-size:17px}.glisk .sm{font-size:11px;color:var(--g-muted)}
.glisk .huge{font-size:24px;line-height:1.15;font-variant-numeric:tabular-nums;letter-spacing:-.01em}
.glisk .chip{display:inline-flex;align-items:center;gap:4px;height:20px;padding:0 7px;border:1px solid var(--g-border);border-radius:6px;color:var(--g-muted);font-size:12px;font-weight:500;white-space:nowrap;flex:0 1 auto;min-width:22px;overflow:hidden}.glisk .chip>span{min-width:0;overflow:hidden;text-overflow:ellipsis}.glisk .chip.ic{min-width:39px}.glisk .chip.good{padding:0 8px;border:none;color:var(--g-good);background:color-mix(in srgb,var(--g-good) 10%,transparent)}.glisk .chip.bad{padding:0 8px;border:none;color:var(--g-bad);background:color-mix(in srgb,var(--g-bad) 10%,transparent)}.glisk .chip.warn{padding:0 8px;border:none;color:var(--g-warn);background:color-mix(in srgb,var(--g-warn) 10%,transparent)}.glisk .chip.acc{padding:0 8px;border:none;color:var(--g-accent);background:color-mix(in srgb,var(--g-accent) 10%,transparent)}
.glisk .ip{position:relative;overflow:hidden;border-radius:6px;background:var(--g-track);cursor:grab;flex:1 1 auto;min-width:0;touch-action:none}.glisk .ip>img{position:absolute;left:0;top:0;width:100%;height:100%;object-fit:contain;transform-origin:0 0;pointer-events:none}
.glisk a.lk{color:var(--g-accent);text-decoration:underline;cursor:pointer}.glisk :is(.t,.tw) code{font-family:ui-monospace,monospace;font-size:.92em;border-radius:3px;background:color-mix(in srgb,currentColor 8%,transparent)}.glisk b{font-weight:600}.glisk .pop{position:relative;flex:none;display:flex;flex-direction:column}.glisk .pop>.pc{position:absolute;left:0;top:calc(100% + 4px);z-index:20;min-width:180px;max-width:min(360px,90vw);display:flex;flex-direction:column;gap:4px;padding:6px;border:1px solid var(--g-border);border-radius:12px;background:var(--g-popover);box-shadow:0 22px 55px rgba(0,0,0,.2)}.glisk mark{color:inherit;background:color-mix(in srgb,var(--g-accent) 25%,transparent);border-radius:2px}

.glisk .it:has(>svg.bh){position:relative}.glisk .it>svg.bh{position:absolute;top:0;height:100%;left:var(--ml);width:calc(100% - var(--ml) - var(--mr));overflow:hidden;pointer-events:none}
.glisk .ls[data-scroll] .it>svg.bh{left:calc(var(--ml) - var(--pan,0) * 7.2px);width:calc(var(--cw) * 7.2px);clip-path:inset(0 0 0 calc(var(--pan,0) * 7.2px))}.glisk .ls[data-scroll] .cv.rc>svg{right:auto;left:calc(var(--pan,0) * -7.2px);width:calc(var(--cw) * 7.2px)}.glisk .ls[data-scroll] .cv.rc{overflow:hidden}.glisk .it>svg.bh *{vector-effect:non-scaling-stroke}.glisk .it>svg.bh~*{position:relative}
.glisk .chip>svg{width:13px;height:13px;flex:none}.glisk svg.ic{flex:none;display:block}
.glisk .df{display:flex;flex-direction:column;gap:4px;min-width:0;overflow:auto;font-family:var(--g-mono,monospace);font-size:12px}.glisk .c>.df[data-fill]{flex:1 1 auto}.glisk .df table{border-collapse:collapse}.glisk .df td{padding:1px 8px 1px 0;white-space:nowrap}.glisk .df td.n{text-align:right;opacity:.7}
.glisk .cv{flex:none;width:100%;overflow:hidden;touch-action:none}.glisk .r>.cv{flex:1 1 0;min-width:0;width:auto}.glisk .cv svg{display:block;width:100%;height:auto}.glisk .cv[data-pan]{cursor:grab}.glisk .cv[data-draw]{cursor:crosshair}
.glisk .cv text{font-size:12px;dominant-baseline:middle}.glisk .cv text.fx{font-size:calc(var(--u,1) * 12px)}.glisk .cv [data-set],.glisk .cv [data-send],.glisk .cv [data-run],.glisk .cv [data-expand]{cursor:pointer}.glisk .cv.rc,.glisk .r>.cv.rc{position:relative;align-self:stretch;flex:none;min-height:18px}.glisk .cv.rc.fl{flex:1 1 0;min-width:0;width:auto}.glisk .cv.rc>svg{position:absolute;inset:0;display:block;width:100%;height:100%;overflow:visible}.glisk .cv.rc svg *{vector-effect:non-scaling-stroke}
.glisk .good{color:var(--g-good)}.glisk .bad{color:var(--g-bad)}.glisk .warn{color:var(--g-warn)}.glisk .acc{color:var(--g-accent)}
.glisk .fl{min-width:0}.glisk .r>.fl{flex:1 1 0}.glisk .c>.r.fl,.glisk .c>.c.fl,.glisk .c>.st.fl{flex:1 1 auto}.glisk .c>.r.fl{align-items:stretch}
.glisk .dot{display:block;flex:none;width:8px;height:8px;border-radius:50%;background:currentColor}
.glisk .dot.ho{background:none;border:1.5px solid currentColor}
.dgline{position:fixed;height:2px;border-radius:1px;background:var(--glisk-accent,#0969da);pointer-events:none;z-index:9999}
.dgghost{position:fixed;padding:2px 8px;border-radius:5px;font:12px system-ui,sans-serif;background:var(--glisk-popover,#fff);color:var(--glisk-foreground,#1f2328);border:1px solid var(--glisk-border,#d0d7de);pointer-events:none;z-index:9999;white-space:nowrap}
.glisk .it[data-drag]{cursor:grab;user-select:none}.glisk .b[data-seek]{cursor:pointer}
.glisk .rw{align-self:stretch;display:flex;flex-direction:column;align-items:center;flex:none;width:8px}
.glisk .rw::before,.glisk .rw::after{content:'';flex:1;width:2px}
.glisk .c>.r:has(>.rw)+.r:has(>.rw)>.rw::before,.glisk .ls>.it:has(>.r>.rw)+.it:has(>.r>.rw)>.r>.rw::before{background:var(--g-border)}
.glisk .c>.r:has(>.rw):has(+.r>.rw)>.rw::after{background:var(--g-border);margin-bottom:calc(-1*var(--gp,0px))}
.glisk .ls>.it:has(>.r>.rw):has(+.it>.r>.rw)>.r>.rw::after{background:var(--g-border);margin-bottom:-2px}
.glisk img{flex:none;display:block;object-fit:cover;border-radius:6px;background:var(--g-track)}
.glisk .b{position:relative;height:8px;border-radius:99px;background:var(--g-track);min-width:24px}.glisk .b[style*=width]{min-width:0}
.glisk .b>.lm{position:absolute;top:-3px;bottom:-3px;width:2px;margin-left:-1px;border-radius:1px;background:var(--g-fg)}.glisk .b>.lm.tk{top:-5px;bottom:-5px}
.glisk .b>i{display:block;height:100%;border-radius:inherit;background:var(--g-accent);transition:width 480ms cubic-bezier(.65,0,.35,1)}
.glisk .b.good>i{background:var(--g-good)}.glisk .b.bad>i{background:var(--g-bad)}.glisk .b.warn>i{background:var(--g-warn)}
.glisk .r>.b,.glisk .r>.ch{flex:1}
.glisk .ch{display:flex;align-items:flex-end;gap:2px;min-width:24px}
.glisk .ch>i{flex:1;border-radius:2px;background:var(--g-accent)}
.glisk svg.ch{display:block;color:var(--g-accent)}
.glisk button{font:inherit;font-weight:500;color:var(--g-fg);background:var(--g-surface);border:1px solid var(--g-border);border-radius:8px;padding:3px 10px;cursor:pointer;flex:none;max-width:100%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-variant-emoji:text}
.glisk button:hover{background:var(--g-hover)}
.glisk button.on{border-color:transparent;background:var(--g-selected)}.glisk button.pr{color:var(--g-on-solid);background:var(--g-solid);border-color:var(--g-solid)}.glisk button.pr:hover{background:var(--g-solid);opacity:.88}
.glisk button.tg{border:none;padding:0;display:flex;align-items:center;gap:6px;color:var(--g-fg);background:none;font-weight:400}
.glisk .tg>i{width:14px;height:14px;border-radius:4px;border:1px solid var(--g-edge);display:flex;align-items:center;justify-content:center}
.glisk .tg.on>i{background:var(--g-solid);border-color:var(--g-solid)}
.glisk .tg.on>i::after{content:'';width:6px;height:3px;border:solid var(--g-on-solid);border-width:0 0 1.5px 1.5px;transform:translateY(-1px) rotate(-45deg)}
.glisk .in{font:inherit;font-size:13px;height:28px;box-sizing:border-box;padding:0 8px;min-width:0;flex:1 1 160px;color:inherit;background:transparent;border:1px solid var(--g-edge);border-radius:8px;outline:none}.glisk .in:focus{border-color:var(--g-fg)}
.glisk textarea.in{flex:none;height:auto;padding:5px 8px;line-height:18px;resize:vertical}
.glisk .in:focus{border-color:var(--g-accent)}.glisk .in::placeholder{color:var(--g-muted)}
.glisk .sc{text-overflow:clip}.glisk .sbar{visibility:hidden;height:16px;overflow:hidden;flex:none}.glisk .sbar .r{align-items:stretch}
.glisk .trk{visibility:visible;display:block;position:relative;height:16px;cursor:pointer}.glisk .trk::before{content:'';position:absolute;left:0;right:0;top:6px;height:4px;border-radius:2px;background:var(--g-track)}
.glisk .trk>b{position:absolute;top:5px;height:6px;border-radius:3px;background:color-mix(in srgb,var(--g-fg) 35%,transparent)}.glisk .sp{display:inline-block;margin-left:calc(var(--pan,0) * -1ch)}
.glisk .y-comment{color:var(--glisk-syn-comment,var(--g-muted))}.glisk .y-punctuation{color:var(--glisk-syn-punctuation,var(--g-muted))}
.glisk .y-string{color:var(--glisk-syn-string,var(--g-good))}.glisk .y-number{color:var(--glisk-syn-number,var(--g-warn))}
.glisk .y-keyword{color:var(--glisk-syn-keyword,light-dark(#8250df,#d2a8ff))}.glisk .y-function{color:var(--glisk-syn-function,var(--g-accent))}
.glisk .y-type{color:var(--glisk-syn-type,light-dark(#1b7c83,#76e3ea))}
";

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            c => o.push(c),
        }
    }
    o
}

/// The page's classes for what its inline style does not say: a meaning colour's chip
/// background and bar fill, `fill`, `clip`, fixed-width letters, and the behavioural words.
/// `tone`: with the meaning colour (a tinted row's is its background's, in its style).
fn classes(n: &Node, tone: bool) -> String {
    let mut c = String::new();
    let mut add = |on: bool, cls: &str| {
        if on {
            c.push_str(cls);
        }
    };
    let w = n.words;
    if tone {
        match n.tone() {
            Some("good") => add(true, " good"),
            Some("bad") => add(true, " bad"),
            Some("warn") => add(true, " warn"),
            Some("accent") => add(true, " acc"),
            Some("muted") => add(true, " m"),
            _ => {}
        }
    }
    add(n.css_num("font-size") == Some(24.0), " huge");
    add(n.fills(), " fl");
    add(n.clips(), " cl");
    add(n.mono(), " mo");
    add(w.hollow, " ho");
    add(w.scrolls, " sc");
    add(w.rail, " rl");
    add(w.fixed, " fx");
    add(w.center, " ce");
    add(w.primary, " pr");
    c
}

/// A shape of a canvas in SVG: filled in its meaning colour (the accent by default), a line or
/// `hollow` one stroked (`width`, 1.5 by default); a label is text 12 high, its left end at x, its
/// middle at y.
fn shape_svg(n: &Node, shape: &str, geo: &[(&str, Value)], click: &Click, cls: &str, o: &mut String) {
    let g = |k: &str| geo.iter().find(|g| g.0 == k).map(|g| &g.1);
    let num = |k: &str| px(g(k).map_or(0.0, crate::bind::as_num));
    // `color=`: its own (a lane's); else its meaning colour, the accent by default
    let own = n.css.contains_key("color");
    let tone = if own || shape == "label" { "" } else { " acc" };
    let stroke = px(g("stroke").map_or(1.5, crate::bind::as_num));
    let paint = if shape == "line" || n.words.hollow {
        format!(" fill=\"none\" stroke=\"currentColor\" stroke-width=\"{stroke}\"")
    } else {
        " fill=\"currentColor\"".to_string()
    };
    // `fixed`: the stroke in screen pixels
    let paint = if n.words.fixed && shape != "label" { format!("{paint} vector-effect=\"non-scaling-stroke\"") } else { paint };
    let at = format!(" class=\"sh{cls}{tone}\" data-id=\"{}\"{}", esc(&n.id), click_attrs(click));
    // `arrow`: a head at the line's end (as render.js draws it), as wide as 4 strokes
    let head = |pts: &[(f64, f64)], o: &mut String| {
        if !n.words.arrow || pts.len() < 2 {
            return;
        }
        let ((x1, y1), (x2, y2)) = (pts[pts.len() - 2], pts[pts.len() - 1]);
        let (a, l) = ((y2 - y1).atan2(x2 - x1), (crate::bind::as_num(g("stroke").unwrap_or(&Value::Num(1.5))) * 4.0).max(6.0));
        let st = css_style(n);
        let st = if st.is_empty() { String::new() } else { format!(" style=\"{}\"", esc(&st)) };
        let _ = write!(o, "<polyline class=\"sh{cls}{tone}\"{st} points=\"{},{} {},{} {},{}\"{paint}/>", px(x2 + l * (a + 2.6).cos()), px(y2 + l * (a + 2.6).sin()), px(x2), px(y2), px(x2 + l * (a - 2.6).cos()), px(y2 + l * (a - 2.6).sin()));
    };
    let xy = |p: &Value| match p {
        Value::List(v) if v.len() == 2 => Some((crate::bind::as_num(&v[0]), crate::bind::as_num(&v[1]))),
        _ => None,
    };
    let _ = match shape {
        "rect" => {
            let r = g("round").map_or(String::new(), |r| format!(" rx=\"{}\"", px(crate::bind::as_num(r))));
            write!(o, "<rect{at} x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{r}{paint}/>", num("x"), num("y"), num("w"), num("h"))
        }
        "circle" => write!(o, "<circle{at} cx=\"{}\" cy=\"{}\" r=\"{}\"{paint}/>", num("x"), num("y"), num("r")),
        // `line $points`: through the points
        "line" if g("points").is_some() => {
            let pts: Vec<String> = match g("points") {
                Some(Value::List(ps)) => ps.iter().map(|p| match p {
                    Value::List(xy) if xy.len() == 2 => format!("{},{}", px(crate::bind::as_num(&xy[0])), px(crate::bind::as_num(&xy[1]))),
                    _ => String::new(),
                }).collect(),
                _ => Vec::new(),
            };
            let r = write!(o, "<polyline{at} points=\"{}\"{paint}/>", pts.join(" "));
            if let Some(Value::List(ps)) = g("points") {
                head(&ps.iter().filter_map(xy).collect::<Vec<_>>(), o);
            }
            r
        }
        "line" => {
            let r = write!(o, "<line{at} x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"{paint}/>", num("x1"), num("y1"), num("x2"), num("y2"));
            let v = |k: &str| g(k).map_or(0.0, crate::bind::as_num);
            head(&[(v("x1"), v("y1")), (v("x2"), v("y2"))], o);
            r
        }
        "path" => {
            let d: Vec<String> = match g("d") {
                Some(Value::List(cs)) => cs.iter().map(|c| match c {
                    Value::List(p) => p.iter().map(|v| if let Value::Num(x) = v { px(*x) } else { v.display() }).collect::<Vec<_>>().join(" "),
                    _ => String::new(),
                }).collect(),
                _ => Vec::new(),
            };
            write!(o, "<path{at} d=\"{}\"{paint}/>", esc(&d.join(" ")))
        }
        "poly" => {
            let pts: Vec<String> = match g("points") {
                Some(Value::List(ps)) => ps.iter().map(|p| match p {
                    Value::List(xy) if xy.len() == 2 => format!("{},{}", px(crate::bind::as_num(&xy[0])), px(crate::bind::as_num(&xy[1]))),
                    _ => String::new(),
                }).collect(),
                _ => Vec::new(),
            };
            write!(o, "<polygon{at} points=\"{}\"{paint}/>", pts.join(" "))
        }
        // `image p.file x y w h`: the picture fitted in its box
        "picture" => write!(o, "<image class=\"sh\" style=\"image-rendering:pixelated\" data-id=\"{}\"{} href=\"{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>", esc(&n.id), click_attrs(click), esc(&g("path").map(|t| t.display()).unwrap_or_default()), num("x"), num("y"), num("w"), num("h")),
        _ => write!(o, "<text{at} x=\"{}\" y=\"{}\" fill=\"currentColor\"{}>{}</text>", num("x"), num("y"), if n.words.center { " text-anchor=\"middle\"" } else { "" }, esc(&g("text").map(|t| t.display()).unwrap_or_default())),
    };
}

fn px(n: f64) -> String {
    crate::json::fmt_num(n)
}

/// The markup of the tree, without style or script.
pub fn body(n: &Node) -> String {
    let mut o = String::new();
    node(n, &mut o);
    // declared keys: hidden elements a key press clicks (KEY_SCRIPT), so a key does what a click does
    for k in &n.keys {
        let _ = write!(o, "<i hidden data-key=\"{}\" data-id=\"key-{}\"{}></i>", esc(&k.name), esc(&k.name), click_attrs(&k.click));
    }
    // `at TIME CLICK`: hidden elements the page clicks when the clock passes their time
    for (i, (at, c)) in n.timers.iter().enumerate() {
        let _ = write!(o, "<i hidden data-at=\"{}\" data-id=\"at-{i}\"{}></i>", px(*at), click_attrs(c));
    }
    // `when COND CLICK`: those that hold now; the page clicks one that did not hold before
    for (id, c) in &n.whens {
        let _ = write!(o, "<i hidden data-when=\"{}\"{}></i>", esc(id), click_attrs(c));
    }
    o
}

/// The part of a canvas behind a list's rows in row `i`'s band: its shapes there, stretched to
/// the row (strokes kept thin), inside the row's 6 px sides less the canvas's margins.
fn behind_band(b: &Node, i: usize) -> String {
    let w = px(b.width.unwrap_or(0.0));
    let (ml, mr) = (b.css_num("margin-left").unwrap_or(0.0) + 6.0, b.css_num("margin-right").unwrap_or(0.0) + 6.0);
    let mut o = format!("<svg class=\"bh\" viewBox=\"0 {i} {w} 1\" preserveAspectRatio=\"none\" style=\"--ml:{}px;--mr:{}px;--cw:{w}\">", px(ml), px(mr));
    for k in b.kids.iter().filter(|k| crate::layout::in_band(k, i as f64)) {
        node(k, &mut o);
    }
    o.push_str("</svg>");
    o
}

/// A run of a text: a code tone in its colour; `md` marks as their elements, a link as `a.lk`
/// with its click (the page's click listener does it).
fn run_html(r: &crate::md::Run) -> String {
    let mut h = esc(&r.text);
    if !r.tone.is_empty() {
        h = format!("<span class=\"y-{}\">{h}</span>", r.tone);
    }
    for (on, tag) in [(r.mono, "code"), (r.b, "b"), (r.i, "i"), (r.s, "s"), (r.mark, "mark")] {
        if on {
            h = format!("<{tag}>{h}</{tag}>");
        }
    }
    if let Some(l) = &r.link {
        let act = r.click.as_ref().map_or(String::new(), click_attrs);
        h = format!("<a class=\"lk\" data-link=\"{}\"{act}>{h}</a>", esc(l));
    }
    h
}

fn width_style(n: &Node) -> String {
    n.width.map_or(String::new(), |w| format!("width:{}px;flex:none;", px(w)))
}

fn set_attrs(state: &str, value: &Value) -> String {
    format!(" data-s=\"{}\" data-v=\"{}\"", esc(state), esc(&value.to_json_sorted()))
}

/// A click's attributes: `data-s`/`data-v` (set a state), `data-send`, `data-run`, `data-expand`.
fn click_attrs(c: &Click) -> String {
    let mut a = String::new();
    if !c.set.is_empty() {
        let sets = Value::List(c.set.iter().map(|(s, v)| Value::obj(vec![("state", Value::s(s)), ("value", v.clone())])).collect());
        let _ = write!(a, " data-set=\"{}\"", esc(&sets.to_json_sorted()));
    }
    if let Some(m) = &c.send {
        let _ = write!(a, " data-send=\"{}\"", esc(m));
    }
    if let Some((action, args)) = &c.run {
        let _ = write!(a, " data-run=\"{}\"", esc(&Value::obj(vec![("action", Value::s(action)), ("args", Value::List(args.iter().map(Value::s).collect()))]).to_json_sorted()));
    }
    if c.expand {
        a.push_str(" data-expand=\"\"");
    }
    if let Some(t) = &c.copy {
        let _ = write!(a, " data-copy=\"{}\"", esc(t));
    }
    a
}

/// A node's CSS attributes as a `style` (web.js `cssStyle` writes the same): px for lengths,
/// the theme's colours through the page's `--g-*` variables.
pub fn css_style(n: &Node) -> String {
    let mut st = String::new();
    let colour = |v: &str| -> String {
        // a shape's own colour, written out
        if crate::css::is_hex(v) {
            return v.to_string();
        }
        let (name, strength) = v.split_once(' ').map_or((v, None), |(a, b)| (a, Some(b)));
        let var = if name == "transparent" { "transparent".to_string() } else { format!("var(--g-{name})") };
        match strength {
            Some(p) if name != "transparent" => format!("color-mix(in srgb,{var} {p},transparent)"),
            _ => var,
        }
    };
    // a control's own padding (the page's style) and fixed height: CSS padding replaces the own
    // on the sides given, border adds to it, as the layouts do
    let own: Option<([f64; 4], f64)> = match n.shown {
        Shown::Button { .. } => Some(([3.0, 10.0, 3.0, 10.0], 24.0)),
        Shown::Chip { .. } => Some(([0.0, 8.0, 0.0, 8.0], 20.0)),
        Shown::Bar { .. } | Shown::Dot => Some(([0.0; 4], 8.0)),
        _ => None,
    };
    for (k, v) in &n.css {
        if own.is_some() && k.starts_with("padding") {
            continue;
        }
        let val = match (k.as_str(), v) {
            // the page's class (`mo`) gives the fixed-width font; sans is its own
            ("font-family", _) => continue,
            ("color" | "background-color" | "border-color", Value::Str(c)) => colour(c),
            ("opacity" | "flex" | "flex-grow" | "flex-shrink" | "font-weight" | "line-height", Value::Num(x)) => px(*x),
            (_, Value::Num(x)) => format!("{}px", px(*x)),
            (_, Value::Str(x)) => x.clone(),
            _ => continue,
        };
        let _ = write!(st, "{k}:{val};");
        if k == "width" {
            st.push_str("flex:none;");
        }
    }
    // a text on a solid meaning colour is drawn in the page's background colour, to be read
    if matches!(n.shown, Shown::Text { .. }) && !n.css.contains_key("color") && matches!(n.css.get("background-color"), Some(Value::Str(c)) if ["accent", "good", "bad", "warn", "blue", "purple", "cyan", "fg"].contains(&c.as_str())) {
        st.push_str("color:var(--glisk-bg,light-dark(#ffffff,#16181d));");
    }
    if let Some((pad, h)) = own {
        let (_, inner) = crate::layout::insets(n);
        let p = |side: &str, own: f64| n.css_num(&format!("padding-{side}")).or(n.css_num("padding")).unwrap_or(own);
        if n.css.keys().any(|k| k.starts_with("padding")) {
            let _ = write!(st, "padding:{}px {}px {}px {}px;", px(p("top", pad[0])), px(p("right", pad[1])), px(p("bottom", pad[2])), px(p("left", pad[3])));
        }
        if n.height.is_none() && inner.v() > 0.0 {
            let _ = write!(st, "height:{}px;", px(h + inner.v()));
        }
        if matches!(n.shown, Shown::Dot) && inner.h() > 0.0 {
            let _ = write!(st, "width:{}px;", px(8.0 + inner.h()));
        }
    }
    let bordered = n.css.keys().any(|k| k.starts_with("border-") && k.ends_with("width"));
    if bordered && !n.css.contains_key("border-style") {
        st.push_str("border-style:solid;");
    }
    if bordered && !n.css.contains_key("border-color") {
        st.push_str("border-color:var(--g-border);");
    }
    if let (Some(h), Shown::Text { .. } | Shown::Bar { .. } | Shown::Button { .. } | Shown::Toggle { .. } | Shown::Chip { .. } | Shown::Dot | Shown::Row { .. } | Shown::Column { .. } | Shown::Stack) = (n.height, &n.shown) {
        let _ = write!(st, "height:{}px;", px(h));
    }
    if let (Some(w), Shown::Button { .. } | Shown::Toggle { .. } | Shown::Chip { .. }) = (n.width, &n.shown) {
        let _ = write!(st, "width:{}px;flex:none;", px(w));
    }
    st
}

/// Puts `style` into the tag that carries `data-id="id"` (the first after `from`): ahead of a
/// style it has, or as its own.
pub fn put_style(o: &mut String, from: usize, id: &str, style: &str) {
    let key = format!("data-id=\"{id}\"");
    let Some(p) = o[from..].find(&key).map(|p| from + p) else { return };
    let start = o[..p].rfind('<').unwrap_or(p);
    let end = o[p..].find('>').map_or(o.len(), |e| p + e);
    match o[start..end].find(" style=\"") {
        Some(sp) => o.insert_str(start + sp + 8, style),
        None => o.insert_str(p + key.len(), &format!(" style=\"{style}\"")),
    }
}

fn node(n: &Node, o: &mut String) {
    let from = o.len();
    node_html(n, o);
    let st = css_style(n);
    if !st.is_empty() {
        put_style(o, from, &esc(&n.id), &st);
    }
}

fn node_html(n: &Node, o: &mut String) {
    let id = esc(&n.id);
    // a row's, column's or stack's colour is its tint's, in its style
    let cls = classes(n, !matches!(n.shown, Shown::Row { .. } | Shown::Column { .. } | Shown::Stack));
    let ws = width_style(n);
    // `hover`: the state and value the page sets while the pointer is over it
    let hv = match &n.hover {
        Some((s, v)) => format!(" data-hv=\"{}\"", esc(&Value::obj(vec![("state", Value::s(s)), ("value", v.clone())]).to_json_sorted())),
        // following the pointer: its states (the page binds with where it is)
        None if !n.point.is_empty() => format!(" data-pt=\"{}\"", esc(&Value::List(n.point.iter().map(Value::s).collect()).to_json_sorted())),
        None => String::new(),
    };
    match &n.shown {
        // what it hangs from, then (open) the rest floating under it; a press outside clicks the
        // hidden `.pout` (its click: `on menu = false`)
        Shown::Popover { open } => {
            let _ = write!(o, "<div class=\"pop{cls}\" data-id=\"{id}\"{}>", if *open { " data-open=\"\"" } else { "" });
            if let Some(k) = n.kids.first() {
                node(k, o);
            }
            if *open {
                // as wide as a child given a width, within the page
                o.push_str(if n.kids.iter().skip(1).any(|k| k.width.is_some()) { "<div class=\"pc\" style=\"max-width:90vw\">" } else { "<div class=\"pc\">" });
                n.kids.iter().skip(1).for_each(|k| node(k, o));
                o.push_str("</div>");
                if let Some(c) = &n.click {
                    let _ = write!(o, "<i hidden class=\"pout\"{}></i>", click_attrs(c));
                }
            }
            o.push_str("</div>");
        }
        // an SVG in the canvas's own space, as wide as its place; `pan`: the page pans and zooms it
        // in a list's row: as tall as the row, its shapes stretched to it (strokes kept thin)
        Shown::Canvas { row: true, .. } => {
            let (w, h) = (px(n.width.unwrap_or(0.0)), px(n.height.unwrap_or(0.0)));
            let ws = if n.fills() { String::new() } else { format!(" style=\"width:{}px\"", px(crate::layout::row_canvas_w(n))) };
            let _ = write!(o, "<div class=\"cv rc{cls}\" data-id=\"{id}\"{ws}><svg viewBox=\"0 0 {w} {h}\" preserveAspectRatio=\"none\" style=\"--cw:{w}\">");
            n.kids.iter().for_each(|k| node(k, o));
            o.push_str("</svg></div>");
        }
        Shown::Canvas { pan, zoom, .. } => {
            let (w, h) = (px(n.width.unwrap_or(0.0)), px(n.height.unwrap_or(0.0)));
            let mut zs = zoom.as_ref().map_or(String::new(), |(s, v)| format!(" data-zoom=\"{}\" data-zv=\"{}\"", esc(s), px(*v)));
            // `max` (the most it zooms, %), `view v` (the part in view, set as it rests)
            if let Shown::Canvas { max, world, view, .. } = &n.shown {
                if let Some(m) = max {
                    zs += &format!(" data-zmax=\"{}\"", px(*m));
                    // `max N world`: N % of a unit a pixel, so the cap depends on the drawn width
                    if *world {
                        zs += " data-zworld=\"\"";
                    }
                }
                if let Some(v) = view {
                    zs += &format!(" data-view=\"{}\"", esc(v));
                }
            }
            if !zs.is_empty() {
                zs += &format!(" data-w=\"{w}\" data-h=\"{h}\"");
            }
            let dw = if matches!(n.shown, Shown::Canvas { draws: true, .. }) { " data-draw=\"\"" } else { "" };
            let _ = write!(o, "<div class=\"cv{cls}\" data-id=\"{id}\"{}{zs}{dw}{hv}><svg viewBox=\"0 0 {w} {h}\" style=\"aspect-ratio:{w}/{h}\">", if *pan { " data-pan=\"\"" } else { "" });
            n.kids.iter().for_each(|k| node(k, o));
            o.push_str("</svg></div>");
        }
        Shown::Shape { shape, geo, click } => shape_svg(n, shape, geo, click, &cls, o),
        // a diff without git: what it compares, then a table of its files as given
        Shown::Diff { attrs } => {
            let get = |k: &str| attrs.iter().find(|a| a.0 == k).map(|a| a.1.display()).unwrap_or_default();
            let fill = if n.fills() || n.height.is_none() { " data-fill=\"\"" } else { "" };
            let h = n.height.map_or(String::new(), |h| format!("height:{}px;", px(h)));
            let _ = write!(o, "<div class=\"df{cls}\" data-id=\"{id}\" data-dir=\"{}\"{fill}{}><div class=\"dfh\">{}</div><table>", esc(&get("dir")), style(&format!("{ws}{h}")), esc(&glisk_core::diff::shown_summary(attrs)));
            let files = attrs.iter().find(|a| a.0 == "files").map(|a| glisk_core::diff::stat_files(&a.1)).unwrap_or_default();
            for (status, path, old, added, removed, binary) in files {
                let name = if old.is_empty() { path } else { format!("{old} → {path}") };
                let counts = if binary { "binary".to_string() } else { format!("+{} −{}", crate::json::fmt_num(added), crate::json::fmt_num(removed)) };
                let _ = write!(o, "<tr><td>{}</td><td>{}</td><td class=\"n\">{}</td></tr>", esc(&status), esc(&name), esc(&counts));
            }
            o.push_str("</table></div>");
        }
        Shown::Text { text, wrap } => {
            // code: each run in its tone; a text that scrolls sideways sits in a span the list moves
            let mut inner = match &n.runs {
                Some(runs) => runs.iter().map(run_html).collect::<String>(),
                None => esc(text),
            };
            if n.words.scrolls {
                inner = format!("<span class=\"sp\">{inner}</span>");
            }
            // `wrap N`: the browser keeps N lines, the last ending in "…"
            let ws = match n.lines {
                Some(l) if *wrap => format!("{ws}display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:{l};overflow:hidden;"),
                _ => ws.clone(),
            };
            let _ = write!(o, "<span class=\"{}{cls}\" data-id=\"{id}\"{}>{inner}</span>", if *wrap { "tw" } else { "t" }, style(&ws));
        }
        Shown::List => {
            // a list that takes drops keeps its height, empty too
            let h = n.height.map_or(String::new(), |h| format!(" style=\"{}:{}px\"", if n.drops { "height" } else { "max-height" }, px(h)));
            // a negative `at`: the last row (the value itself, so each new one scrolls again)
            let at = n.at.map_or(String::new(), |a| format!(" data-at=\"{}\"", a.trunc() as i64));
            let scroll = n.scroll.map_or(String::new(), |x| format!(" data-scroll=\"{}\"", px(x)));
            let mut follow = format!("{}{}", if n.follow { " data-follow=\"\"" } else { "" }, n.end.as_ref().map_or(String::new(), |(s, _)| format!(" data-end=\"{}\"", esc(s))));
            for f in ["first", "last"] {
                if let Some((_, s, _)) = n.seen.iter().find(|x| x.0 == f) {
                    let _ = write!(follow, " data-{f}=\"{}\"", esc(s));
                }
            }
            let drop = if n.drops { " data-drop=\"\"" } else { "" };
            let _ = write!(o, "<div class=\"ls{cls}\" data-id=\"{id}\"{h}{at}{scroll}{follow}{drop}>");
            for (i, k) in n.kids.iter().enumerate() {
                let from = o.len();
                node(k, o);
                // a canvas behind the rows: each row draws the shapes in its band (`y` i to i + 1)
                if let Some(end) = o[from..].find('>').filter(|_| !n.behind.is_empty()) {
                    let band = n.behind.iter().map(|b| behind_band(b, i)).collect::<String>();
                    o.insert_str(from + end + 1, &band);
                }
            }
            o.push_str("</div>");
        }
        Shown::Item { click, selected, .. } => {
            let drag = n.drag.as_ref().map_or(String::new(), |v| format!(" data-drag=\"{}\"", esc(&v.to_json_sorted())));
            let _ = write!(o, "<div class=\"it{}\" data-id=\"{id}\"{}{hv}{drag}>", if *selected { " on" } else { "" }, click_attrs(click));
            n.kids.iter().for_each(|k| node(k, o));
            o.push_str("</div>");
        }
        // `pan`: a box as wide as its place (or its width), the picture fitted in it; the page
        // pans and zooms it
        Shown::Image { path: p, pan: true, zoom, pixels, .. } => {
            let h = n.height.unwrap_or(crate::layout::PAN_IMAGE_H);
            let w = n.width.map_or(String::new(), |w| format!("width:{}px;flex:none;", px(w)));
            // `fill`: the room left in its column, at least its height (120 px without)
            let size = if n.fills() { format!("flex:1 1 auto;min-height:{}px;", px(n.height.unwrap_or(120.0))) } else { format!("height:{}px;", px(h)) };
            let zs = zoom.as_ref().map_or(String::new(), |(s, v)| format!(" data-zoom=\"{}\" data-zv=\"{}\"", esc(s), px(*v)));
            let ps = pixels.map_or(String::new(), |(a, b)| format!(" data-pw=\"{}\" data-ph=\"{}\"", px(a), px(b)));
            let _ = write!(o, "<div class=\"ip\" data-id=\"{id}\" data-pan=\"\"{zs}{ps} style=\"{size}{w}\"><img src=\"{}\" alt=\"\"></div>", esc(p));
        }
        Shown::Image { path: p, click, .. } => {
            let (w, h) = crate::bind::image_size(n.width, n.height);
            let act = click_attrs(click);
            let _ = write!(o, "<img data-id=\"{id}\" src=\"{}\" width=\"{}\" height=\"{}\" alt=\"\"{act}>", esc(p), px(w), px(h));
        }
        Shown::Row { gap, wrap } => {
            let ck = n.click.as_ref().map_or(String::new(), click_attrs);
            let _ = write!(o, "<div class=\"r{}{cls}\" data-id=\"{id}\" style=\"gap:{}px;{ws}\"{hv}{ck}>", if *wrap { " w" } else { "" }, px(*gap));
            n.kids.iter().for_each(|k| node(k, o));
            o.push_str("</div>");
        }
        Shown::Column { gap } => {
            let ck = n.click.as_ref().map_or(String::new(), click_attrs);
            let _ = write!(o, "<div class=\"c{cls}\" data-id=\"{id}\" style=\"gap:{}px;--gp:{}px;{ws}\"{hv}{ck}>", px(*gap), px(*gap));
            n.kids.iter().for_each(|k| node(k, o));
            o.push_str("</div>");
        }
        Shown::Stack => {
            let ck = n.click.as_ref().map_or(String::new(), click_attrs);
            let _ = write!(o, "<div class=\"st{cls}\" data-id=\"{id}\"{}{hv}{ck}>", style(&ws));
            n.kids.iter().for_each(|k| node(k, o));
            o.push_str("</div>");
        }
        Shown::Bar { value, max, limit, .. } => {
            let f = if *max > 0.0 { (value / max).clamp(0.0, 1.0) * 100.0 } else { 0.0 };
            let seek = if matches!(n.shown, Shown::Bar { seeks: true, .. }) { " data-seek=\"\"" } else { "" };
            // `limit=`: a line across it, past its edges (more on a thick bar)
            let lm = match limit {
                Some(l) if *max > 0.0 && l.is_finite() => format!("<span class=\"lm{}\" style=\"left:{:.1}%\"></span>", if n.height.unwrap_or(8.0) >= 10.0 { " tk" } else { "" }, (l / max).clamp(0.0, 1.0) * 100.0),
                _ => String::new(),
            };
            let _ = write!(o, "<div class=\"b{cls}\" data-id=\"{id}\"{}{seek}><i style=\"width:{:.1}%\"></i>{lm}</div>", style(&ws), f);
        }
        Shown::Chart { line, values, max } => {
            let h = n.height.unwrap_or(48.0);
            let m = if *max > 0.0 { *max } else { 1.0 };
            let y = |v: f64| 98.0 - (v.clamp(0.0, m) / m) * 96.0;
            if *line {
                let vs: Vec<f64> = if values.len() > 1 { values.clone() } else { vec![values.first().copied().unwrap_or(0.0); 2] };
                let pts: Vec<String> = vs.iter().enumerate().map(|(i, v)| format!("{:.2},{:.2}", i as f64 * 100.0 / (vs.len() - 1) as f64, y(*v))).collect();
                let _ = write!(
                    o,
                    "<svg class=\"ch{cls}\" data-id=\"{id}\" viewBox=\"0 0 100 100\" preserveAspectRatio=\"none\" style=\"height:{}px;{ws}\"><polyline points=\"{}\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" vector-effect=\"non-scaling-stroke\"/></svg>",
                    px(h),
                    pts.join(" ")
                );
            } else {
                let _ = write!(o, "<div class=\"ch{cls}\" data-id=\"{id}\" style=\"height:{}px;{ws}\">", px(h));
                for v in values {
                    let _ = write!(o, "<i style=\"height:{:.1}%\"></i>", (v.clamp(0.0, m) / m * 100.0).max(1.0));
                }
                o.push_str("</div>");
            }
        }
        Shown::Button { label, click, selected } => {
            let act = click_attrs(click);
            let _ = write!(o, "<button class=\"{}{cls}\" data-id=\"{id}\"{act}>{}</button>", if *selected { "on" } else { "" }, esc(label));
        }
        Shown::Chip { label, icon } => {
            let svg = icon.as_deref().and_then(|i| crate::icons::svg(i, None, "currentColor")).unwrap_or_default();
            let _ = write!(o, "<span class=\"chip{cls}{}\" data-id=\"{id}\">{svg}<span>{}</span></span>", if icon.is_some() { " ic" } else { "" }, esc(label));
        }
        Shown::Icon(i) => {
            let svg = crate::icons::svg(i, Some(n.width.unwrap_or(16.0)), "currentColor").unwrap_or_default();
            let _ = write!(o, "{}", svg.replacen("<svg ", &format!("<svg class=\"ic{cls}\" data-id=\"{id}\" "), 1));
        }
        Shown::Dot if n.words.rail => {
            let _ = write!(o, "<span class=\"rw\"><i class=\"dot{cls}\" data-id=\"{id}\"></i></span>");
        }
        Shown::Dot => {
            let _ = write!(o, "<i class=\"dot{cls}\" data-id=\"{id}\"></i>");
        }
        Shown::Input { placeholder, state, value, lines: Some(l), enter } => {
            // with `enter`: Enter does the click (Shift+Enter a line), the box as tall as its lines
            let (rows, sends) = if enter.is_empty() { (*l as usize, String::new()) } else { ((value.split('\n').count() as f64).clamp(1.0, *l) as usize, format!(" data-enter=\"\"{}", click_attrs(enter))) };
            let _ = write!(o, "<textarea class=\"in{cls}\" data-id=\"{id}\" data-s=\"{}\" rows=\"{rows}\" placeholder=\"{}\"{sends}{}>{}</textarea>", esc(state), esc(placeholder), style(&ws), esc(value));
        }
        Shown::Input { placeholder, state, value, enter, .. } => {
            let _ = write!(o, "<input class=\"in{cls}\" data-id=\"{id}\" data-s=\"{}\" value=\"{}\" placeholder=\"{}\"{}{}>", esc(state), esc(value), esc(placeholder), click_attrs(enter), style(&ws));
        }
        Shown::Toggle { label, state, on } => {
            let _ = write!(o, "<button class=\"tg{}{cls}\" data-id=\"{id}\"{}><i></i>{}</button>", if *on { " on" } else { "" }, set_attrs(state, &Value::Bool(!on)), esc(label));
        }
    }
}

fn style(s: &str) -> String {
    if s.is_empty() { String::new() } else { format!(" style=\"{s}\"") }
}

/// A module's text for one shared scope: its `import` lines and `export { … }` lists dropped, and
/// `export` before a function or constant.
pub fn strip_module(s: &str) -> String {
    s.lines()
        .filter(|l| !l.starts_with("import ") && !l.starts_with("export {"))
        .map(|l| l.strip_prefix("export ").unwrap_or(l))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The runtime and the web renderer, in one scope for the page's script: rt.js is the Herdr
/// mod's own, so the page binds exactly as Herdr does.
pub fn page_library() -> String {
    let m = |s: &str| strip_module(s);
    format!("{}\n{}", m(include_str!("../../../mod/rt.js")), m(include_str!("web.js")))
}

/// The widget compiled (`glisk js`), as `W` with its `bind` and `ir`, in the page's scope.
fn page_widget(checked: &crate::check::Checked) -> String {
    format!("const W=(()=>{{\n{}\nreturn {{bind,ir}}}})();", strip_module(&crate::codegen_js::module(checked, "./rt.js")))
}

/// The click handler: sets the states, binds again with the compiled widget and replaces the markup, keeping
/// lists' scroll positions (a list whose `at` changed brings that row to the top).
const SCRIPT: &str = r#"(()=>{const root=document.currentScript.parentElement,body=root.firstElementChild.nextElementSibling;
const spec=JSON.parse(root.querySelector('script[type="application/json"]').textContent);
LIBRARY
let boundAt=Date.now();
// the page's zone at a time, in seconds east of UTC (`local(t)`); the markup was made in UTC, so a
// widget that reads it is bound again at once
const zone=(t)=>-new Date(t*1000).getTimezoneOffset()*60;
// a click on a page bound over 250 ms ago: what it sets worked out now (`on started = now`), from
// the element as bound at this time
const findIn=(n,id)=>{if(n.id===id)return n;for(const k of n.kids??[]){const f=findIn(k,id);if(f)return f}return null};
root.addEventListener("click",(ev)=>{if(Date.now()-boundAt<250)return;const el=ev.target.closest?.("[data-id]");
if(!el||!root.contains(el)||!el.matches("[data-s],[data-set],[data-send],[data-run]"))return;let tree;
try{tree=W.bind(spec.data,states(W.ir,spec.state),{now:Date.now()/1000,zone,full:!!spec.full,width:root.clientWidth,height:root.clientHeight,split:false})}catch(e){return}
const f=findIn(tree,el.dataset.id);if(!f)return;const t=document.createElement("template");t.innerHTML=`<i${clickAttrs(f)}></i>`;const fresh=t.content.firstChild;
for(const a of ["data-s","data-v","data-set","data-send","data-run"])if(fresh.hasAttribute(a))el.setAttribute(a,fresh.getAttribute(a))},true);
// a list's selected row that changed (a key, a click elsewhere) brought into view, only if it is
// out of it: centred, or its top at the view's top when it is taller than the view (as Herdr's)
const reveal=(l,r)=>{const v=l.getBoundingClientRect(),b=r.getBoundingClientRect();if(b.top>=v.top-0.5&&b.bottom<=v.bottom+0.5)return;
l.scrollTop+=b.height>v.height?b.top-v.top:(b.top+b.bottom-v.top-v.bottom)/2};
// what each list's `at` names: its item's key (a diff's next file puts another row at the same
// place: that is a change too); unknown for the markup the page came with
let atWas={};const atKeys=(t)=>{const o={};const w=(n)=>{if(n.k==="list"&&n.at>=0&&n.itemKey)o[n.id]=n.itemKey(Math.trunc(n.at));(n.kids??[]).forEach(w)};w(t);return o};
const again=(extra)=>{boundAt=Date.now();let tree;try{tree=W.bind(spec.data,states(W.ir,spec.state),{now:Date.now()/1000,zone,full:!!spec.full,width:root.clientWidth,height:root.clientHeight,split:false,...extra})}catch(e){return console.warn("glisk:",e)}
const kept={};for(const l of body.querySelectorAll(".ls"))kept[l.dataset.id]=[l.scrollTop,l.dataset.at,l.scrollTop+l.clientHeight>=l.scrollHeight-2,l.querySelector(":scope>.it.on")?.dataset.id];
const f=document.activeElement,fi=f&&body.contains(f)&&(f.tagName==="INPUT"||f.tagName==="TEXTAREA")?[f.dataset.id,f.selectionStart,f.selectionEnd]:null;
const atNow=atKeys(tree);body.innerHTML=html(tree,spec.icons);root.gliskApplyPans?.();views();ipViews();
if(fi){const n=[...body.querySelectorAll("input,textarea")].find((e)=>e.dataset.id===fi[0]);if(n){n.focus();n.setSelectionRange(fi[1],fi[2])}}
for(const l of body.querySelectorAll(".ls")){const k=kept[l.dataset.id];if(k)l.scrollTop=k[0];if(l.dataset.follow!==undefined&&(!k||k[2]))l.scrollTop=l.scrollHeight;
const atMoved=l.dataset.at!=null&&(!k||k[1]!==l.dataset.at||(atWas[l.dataset.id]!==undefined&&atWas[l.dataset.id]!==atNow[l.dataset.id]));if(atMoved){if(k&&l.dataset.scroll!=null)root.gliskPanHome?.(l.dataset.id);if(+l.dataset.at<0)l.scrollTop=l.scrollHeight;else{const row=l.children[+l.dataset.at];if(row)row.scrollIntoView({block:"start"})}}
const sel=l.querySelector(":scope>.it.on");if(sel&&!atMoved&&(!k||k[3]!==sel.dataset.id))reveal(l,sel)}atWas=atNow;ends();watchFollow();if(!tmFiring)timersSoon();whensNow()};
// `when COND CLICK`: one that holds now and did not the bind before has its click done
const whHeld=new Set();const whensNow=()=>{const now=[...body.querySelectorAll("i[data-when]")].map((e)=>e.dataset.when);const fresh=now.filter((w)=>!whHeld.has(w));
whHeld.clear();now.forEach((w)=>whHeld.add(w));if(fresh.length)setTimeout(()=>{for(const w of fresh){const el=[...body.querySelectorAll("i[data-when]")].find((e)=>e.dataset.when===w);if(el)el.click()}},0)};
// a list with `end s`: the state kept set to whether it is scrolled to its end
// `at TIME CLICK`: each done once when the clock passes its time; one already past when first
// seen is not (a page opened later does not repeat it)
const tmSeen=new Map();let tmAt=null,tmT=0,tmFiring=false;
const tmKey=(el)=>el.dataset.id+"|"+el.dataset.at;
const timersSoon=()=>{const now=Date.now()/1000;let next=Infinity;for(const el of body.querySelectorAll("i[data-at]")){const k=tmKey(el);
if(!tmSeen.has(k))tmSeen.set(k,+el.dataset.at<=now?"past":"waits");if(tmSeen.get(k)==="waits")next=Math.min(next,+el.dataset.at)}
if(next===Infinity||next===tmAt)return;tmAt=next;clearTimeout(tmT);tmT=setTimeout(()=>{tmAt=null;const now=Date.now()/1000;
// bound now first, so what the click sets is worked out at this time (`started = now`)
tmFiring=true;again();tmFiring=false;
const due=[...body.querySelectorAll("i[data-at]")].find((el)=>tmSeen.get(tmKey(el))==="waits"&&+el.dataset.at<=now+0.01);
if(due){tmSeen.set(tmKey(due),"done");due.click()}timersSoon()},Math.max(1,Math.ceil((next-now)*1000)))};timersSoon();whensNow();if(spec.local)again();
// a followed list at its end stays there when its room changes (a box growing under it, a resize)
// (at its end at the height it had before: its scroll position is the same)
const fH=new Map();const fRO=new ResizeObserver((es)=>{for(const e of es){const l=e.target,was=fH.get(l.dataset.id)??l.clientHeight;
if(l.scrollTop+was>=l.scrollHeight-2)l.scrollTop=l.scrollHeight;fH.set(l.dataset.id,l.clientHeight)}});
const watchFollow=()=>{fRO.disconnect();for(const l of body.querySelectorAll(".ls[data-follow]"))fRO.observe(l)};watchFollow();
// `ev.first`, `ev.last`: the first and the last row in view (a row counts once more than a pixel of it shows)
const seen=(l)=>{const v=l.getBoundingClientRect(),rows=[...l.children].filter((r)=>r.tagName!=="I");let first=-1,last=-1;
rows.forEach((r,i)=>{const b=r.getBoundingClientRect();if(b.bottom>v.top+1&&b.top<v.bottom-1){if(first<0)first=i;last=i}});return first<0?null:{first,last}};
const ends=()=>{let changed=false;for(const l of body.querySelectorAll(".ls[data-end]")){const at=l.scrollTop+l.clientHeight>=l.scrollHeight-2;if(spec.state[l.dataset.end]!==at){spec.state[l.dataset.end]=at;changed=true}}
for(const l of body.querySelectorAll(".ls[data-first],.ls[data-last]")){const s=seen(l);if(!s)continue;for(const f of ["first","last"]){const st=l.dataset[f];if(st!==undefined&&spec.state[st]!==s[f]){spec.state[st]=s[f];changed=true}}}if(changed)again()};
root.addEventListener("scroll",(ev)=>{if(ev.target.matches?.(".ls[data-end],.ls[data-first],.ls[data-last]"))ends()},true);
const zSeq=new Map();
const sets=(el)=>{if(el.dataset.set)for(const s of JSON.parse(el.dataset.set)){spec.state[s.state]=s.value;zSeq.set(s.state,(zSeq.get(s.state)||0)+1)}else if(el.dataset.v!==undefined){spec.state[el.dataset.s]=JSON.parse(el.dataset.v);zSeq.set(el.dataset.s,(zSeq.get(el.dataset.s)||0)+1)}};
let shapeT=null;
root.addEventListener("click",(ev)=>{const el=ev.target.closest("[data-s],[data-set]");if(!el||!root.contains(el)||el.tagName==="INPUT"||el.tagName==="TEXTAREA")return;
// on a canvas with pan a double click fits: a shape's click waits out the double-click time
if(el.closest(".cv[data-pan]")){clearTimeout(shapeT);if(ev.detail<2)shapeT=setTimeout(()=>{sets(el);again()},350);return}
sets(el);again()});
// an input: typing sets its state (bound again, the caret kept); Enter does its click
root.addEventListener("input",(ev)=>{const el=ev.target;if((el.tagName!=="INPUT"&&el.tagName!=="TEXTAREA")||!el.dataset.s)return;spec.state[el.dataset.s]=el.value;again()});
root.addEventListener("keydown",(ev)=>{const el=ev.target;if((el.tagName!=="INPUT"&&el.tagName!=="TEXTAREA")||!el.dataset.s)return;
if(ev.key==="Escape"){el.blur();return}if(ev.key!=="Enter"||(el.tagName==="TEXTAREA"&&(el.dataset.enter===undefined||ev.shiftKey)))return;ev.preventDefault();
if(el.dataset.set){sets(el);again()}root.dispatchEvent(new CustomEvent("glisk-enter",{detail:el}))});
// a layout that reads `width` or `height`: bound with the page's size now and when it changes
if(W.ir.tick)setInterval(again,W.ir.tick*1000);
let dg=null,dgEnd=0;const dgLine=document.createElement("div"),dgGhost=document.createElement("div");
dgLine.className="dgline";dgGhost.className="dgghost";
const dgOver=(x,y)=>{const t=document.elementFromPoint(x,y);const l=t&&t.closest(".ls[data-drop]");if(!l||!root.contains(l))return null;
const rows=[...l.children].filter((r)=>r.classList.contains("it"));let p=rows.findIndex((r)=>{const b=r.getBoundingClientRect();return y<b.top+b.height/2});if(p<0)p=rows.length;return{l,p,rows}};
const dgStop=()=>{if(dg&&dg.on)dgEnd=Date.now();dg=null;dgLine.remove();dgGhost.remove()};
root.addEventListener("pointerdown",(ev)=>{const r=ev.target.closest(".it[data-drag]");if(!r||!root.contains(r)||ev.button!==0)return;dg={value:JSON.parse(r.dataset.drag),label:r.textContent.trim().slice(0,60),x0:ev.clientX,y0:ev.clientY,on:false}});
document.addEventListener("pointermove",(ev)=>{if(!dg)return;if(!dg.on&&Math.hypot(ev.clientX-dg.x0,ev.clientY-dg.y0)<4)return;
if(!dg.on){dg.on=true;dgGhost.textContent=dg.label;document.body.append(dgGhost)}dgGhost.style.left=ev.clientX+10+"px";dgGhost.style.top=ev.clientY+6+"px";
const o=dgOver(ev.clientX,ev.clientY);if(!o){dgLine.remove();return}const lb=o.l.getBoundingClientRect();const y=o.p<o.rows.length?o.rows[o.p].getBoundingClientRect().top:o.rows.length?o.rows[o.rows.length-1].getBoundingClientRect().bottom:lb.top;
dgLine.style.left=lb.left+"px";dgLine.style.width=lb.width+"px";dgLine.style.top=y-1+"px";document.body.append(dgLine)});
document.addEventListener("pointerup",(ev)=>{if(!dg)return;const on=dg.on,value=dg.value;dgStop();if(!on)return;const o=dgOver(ev.clientX,ev.clientY);if(!o)return;
again({drop:{list:o.l.dataset.id,dragged:value,place:o.p}});const d=body.querySelector(".ls i.dropped");if(d)d.click();else again()});
document.addEventListener("keydown",(ev)=>{if(ev.key==="Escape"&&dg)dgStop()});
root.addEventListener("click",(ev)=>{if(Date.now()-dgEnd<400&&!ev.target.classList.contains("dropped")){ev.stopImmediatePropagation();ev.preventDefault()}},true);
// a bar's click (`on pos = at`): pressed and dragged its states follow the pointer; on release
// its whole click (run, send) where it was let go
let sk=null;const skTo=(x,all)=>{const at=Math.max(0,Math.min(1,(x-sk.left)/sk.w));if(!all&&Math.abs(at-sk.at)*sk.w<1)return;sk.at=at;
again({seek:{id:sk.id,at}});const s=body.querySelector("i.sought");if(!s){again();return}if(all)s.click();else{sets(s);again()}};
root.addEventListener("pointerdown",(ev)=>{const b=ev.target.closest(".b[data-seek]");if(!b||!root.contains(b)||ev.button!==0)return;const r=b.getBoundingClientRect();if(!(r.width>0))return;
ev.preventDefault();sk={id:b.dataset.id,left:r.left,w:r.width,at:-1};skTo(ev.clientX,false)});
document.addEventListener("pointermove",(ev)=>{if(sk&&ev.buttons&1)skTo(ev.clientX,false)});
document.addEventListener("pointerup",(ev)=>{if(!sk)return;skTo(ev.clientX,true);sk=null});
// `draw CLICK` on a canvas: a press and drag draws a line (in the accent), its points in the
// canvas's units; let go, the widget is bound with them (`at`) and the click done
let dr=null;const drAt=(ev)=>{const m=dr.svg.getScreenCTM();if(!m)return null;const p=new DOMPoint(ev.clientX,ev.clientY).matrixTransform(m.inverse());return{x:Math.round(p.x*10)/10,y:Math.round(p.y*10)/10}};
root.addEventListener("pointerdown",(ev)=>{const c=ev.target.closest(".cv[data-draw]");if(!c||!root.contains(c)||ev.button!==0)return;ev.preventDefault();ev.stopPropagation();
const svg=c.querySelector("svg");const pl=document.createElementNS("http://www.w3.org/2000/svg","polyline");pl.setAttribute("class","acc");pl.setAttribute("fill","none");pl.setAttribute("stroke","currentColor");pl.setAttribute("stroke-width","2");svg.appendChild(pl);
dr={id:c.dataset.id,svg,pl,pts:[]};const p=drAt(ev);if(p)dr.pts.push(p)},true);
document.addEventListener("pointermove",(ev)=>{if(!dr||!(ev.buttons&1))return;const p=drAt(ev),l=dr.pts[dr.pts.length-1];if(!p||(l&&Math.hypot(p.x-l.x,p.y-l.y)<1))return;dr.pts.push(p);dr.pl.setAttribute("points",dr.pts.map((q)=>q.x+","+q.y).join(" "))});
document.addEventListener("pointerup",()=>{if(!dr)return;const d=dr;dr=null;d.pl.remove();if(d.pts.length<2)return;again({drawn:{id:d.id,points:d.pts}});const s=body.querySelector("i.drawn");if(!s){again();return}s.click()});
// a canvas with `pan`: dragged to pan, the wheel zooms about the pointer, a double click fits;
// its view kept by id as the page is bound again
const vw=new Map();const vb=(c)=>{const s=c.querySelector("svg");const b=s.getAttribute("viewBox").split(" ").map(Number);return{s,b}};
// `zoom z` (data-zoom, its value data-zv): the state kept to the zoom in % of the fitted drawing
// (0 fitted); set by the widget, the view zooms to it about its middle
const cz=new Map();
const cvTell=(c)=>{if(!c.dataset.zoom)return;const b=vb(c).b,k=+c.dataset.w/b[2],z=Math.abs(k-1)<0.005?0:Math.round(k*100);
const m=cz.get(c.dataset.id)||{};m.z=z;cz.set(c.dataset.id,m);if(spec.state[c.dataset.zoom]!==z){spec.state[c.dataset.zoom]=z;again()}};
const views=()=>{for(const c of body.querySelectorAll(".cv[data-pan]")){let v=vw.get(c.dataset.id);
if(c.dataset.zoom){const W=+c.dataset.w,H=+c.dataset.h,val=+c.dataset.zv,m=cz.get(c.dataset.id)||{z:0},seq=zSeq.get(c.dataset.zoom)||0;
if(val!==m.seen||seq!==(m.seq||0)){const diff=val!==m.z||(val===0&&v&&(Math.abs(v[0])>0.01||Math.abs(v[1])>0.01||Math.abs(v[2]-W)>0.01));
if(diff){const b=v||[0,0,W,H],maxK=c.dataset.zmax?Math.max(1,+c.dataset.zmax/100*(c.dataset.zworld!=null&&c.clientWidth>0?W/c.clientWidth:1)):40,k=val>0?Math.max(1,Math.min(maxK,val/100)):1,w=W/k,h=H/k;
v=val>0?[b[0]+b[2]/2-w/2,b[1]+b[3]/2-h/2,w,h]:[0,0,W,H];vw.set(c.dataset.id,v);m.z=val;cvView(c)}m.seen=val;m.seq=seq;cz.set(c.dataset.id,m)}}
if(v)c.querySelector("svg").setAttribute("viewBox",v.join(" "))}};
const setVb=(c,b)=>{const s=c.querySelector("svg");s.setAttribute("viewBox",b.join(" "));vw.set(c.dataset.id,b)};
// an image with `pan`: dragged it pans, the wheel zooms about the pointer (fit to 8×), a double
// click fits; its view kept by id and picture, never past the box's edges
var ivw=new Map();const ipKey=(b)=>b.dataset.id+"|"+b.querySelector("img").getAttribute("src");
const ipSet=(b,v)=>{const r=b.getBoundingClientRect();v={...v,x:Math.max(0,Math.min(r.width*v.k-r.width,v.x)),y:Math.max(0,Math.min(r.height*v.k-r.height,v.y))};ivw.set(ipKey(b),v);
b.querySelector("img").style.transform=`translate(${-v.x}px,${-v.y}px) scale(${v.k})`};
// `zoom z` (data-zoom, its value data-zv): the state kept to the zoom in % (0 fitted), of the
// picture's pixels with `pixels` (data-pw, data-ph); set by the widget, the view zooms to it
const ipFit=(b,r)=>b.dataset.pw?Math.min(r.width/+b.dataset.pw,r.height/+b.dataset.ph):1;
const ipMost=(b,r)=>b.dataset.pw?Math.max(1,8/ipFit(b,r)):8;
const ipTell=(b)=>{if(!b.dataset.zoom)return;const r=b.getBoundingClientRect(),v=ivw.get(ipKey(b));const z=v.k<=1.0001?0:Math.round(v.k*ipFit(b,r)*100);v.z=z;
if(spec.state[b.dataset.zoom]!==z){spec.state[b.dataset.zoom]=z;again()}};
function ipViews(){if(!ivw)return;for(const b of body.querySelectorAll(".ip[data-pan]")){let v=ivw.get(ipKey(b));
if(b.dataset.zoom){const r=b.getBoundingClientRect(),val=+b.dataset.zv;v=v||{x:0,y:0,k:1,z:0};
if(val!==v.seen){if(val!==v.z){const k=val>0?Math.max(1,Math.min(ipMost(b,r),val/100/ipFit(b,r))):1,cx=r.width/2,cy=r.height/2;v={k,z:val,x:(v.x+cx)*k/v.k-cx,y:(v.y+cy)*k/v.k-cy}}v={...v,seen:val}}}
if(v)ipSet(b,v)}}
let ip=null;
root.addEventListener("pointerdown",(ev)=>{const b=ev.target.closest(".ip[data-pan]");if(!b||!root.contains(b)||ev.button!==0)return;ev.preventDefault();ip={id:b.dataset.id,x:ev.clientX,y:ev.clientY,v:ivw.get(ipKey(b))||{x:0,y:0,k:1}}});
document.addEventListener("pointermove",(ev)=>{if(!ip)return;if(!(ev.buttons&1)){ip=null;return}const b=body.querySelector(`.ip[data-id="${CSS.escape(ip.id)}"]`);if(b)ipSet(b,{...ip.v,x:ip.v.x-(ev.clientX-ip.x),y:ip.v.y-(ev.clientY-ip.y)})});
document.addEventListener("pointerup",()=>{ip=null});
root.addEventListener("wheel",(ev)=>{const b=ev.target.closest(".ip[data-pan]");if(!b||!root.contains(b))return;ev.preventDefault();const r=b.getBoundingClientRect();const v=ivw.get(ipKey(b))||{x:0,y:0,k:1};
const px=ev.clientX-r.left,py=ev.clientY-r.top;const k=Math.max(1,Math.min(ipMost(b,r),v.k*Math.exp(-ev.deltaY*0.002)));ipSet(b,{...v,k,x:(v.x+px)*k/v.k-px,y:(v.y+py)*k/v.k-py});ipTell(b)},{passive:false});
// a double click fits; with `pixels`, from fitted it shows 100% about the pointer
root.addEventListener("dblclick",(ev)=>{const b=ev.target.closest(".ip[data-pan]");if(!b||!root.contains(b))return;const r=b.getBoundingClientRect(),v=ivw.get(ipKey(b))||{x:0,y:0,k:1};
const k=b.dataset.pw&&v.k<=1.0001?Math.max(1,Math.min(ipMost(b,r),1/ipFit(b,r))):1,px=ev.clientX-r.left,py=ev.clientY-r.top;
ipSet(b,k===1?{...v,k:1,x:0,y:0}:{...v,k,x:(v.x+px)*k/v.k-px,y:(v.y+py)*k/v.k-py});ipTell(b)});
let pn=null;
// the middle button pans too (a canvas that draws: its left button draws); `view v`: the part in
// view set once it rests
let cvT=null;const cvView=(c)=>{if(!c.dataset.view)return;clearTimeout(cvT);cvT=setTimeout(()=>{const b=vb(c).b,r=(x)=>Math.round(x*10)/10;const sw=c.querySelector("svg").getBoundingClientRect().width;spec.state[c.dataset.view]={x:r(b[0]),y:r(b[1]),w:r(b[2]),h:r(b[3]),scale:sw>0?Math.round(sw/b[2]*100):0};again()},150)};
root.addEventListener("pointerdown",(ev)=>{const c=ev.target.closest(".cv[data-pan]");if(!c||!root.contains(c)||(ev.button!==0&&ev.button!==1))return;if(ev.button===1)ev.preventDefault();const{s,b}=vb(c);pn={c,b,x:ev.clientX,y:ev.clientY,k:b[2]/s.getBoundingClientRect().width,on:ev.button===1}});
document.addEventListener("pointermove",(ev)=>{if(!pn)return;const dx=ev.clientX-pn.x,dy=ev.clientY-pn.y;if(!pn.on&&Math.hypot(dx,dy)<4)return;pn.on=true;setVb(pn.c,[pn.b[0]-dx*pn.k,pn.b[1]-dy*pn.k,pn.b[2],pn.b[3]])});
document.addEventListener("pointerup",()=>{if(pn&&pn.on){dgEnd=Date.now();cvView(pn.c)}pn=null});
root.addEventListener("wheel",(ev)=>{const c=ev.target.closest(".cv[data-pan]");if(!c||!root.contains(c))return;ev.preventDefault();const{s,b}=vb(c);const r=s.getBoundingClientRect();
// Shift+wheel or a sideways swipe pans; `max 800`: zoomed at most 8× the fitted drawing
if(ev.shiftKey||Math.abs(ev.deltaX)>Math.abs(ev.deltaY)){const k=b[2]/r.width;let dx=ev.deltaX,dy=ev.deltaY;if(ev.shiftKey&&!dx){dx=dy;dy=0}setVb(c,[b[0]+dx*k,b[1]+dy*k,b[2],b[3]]);cvView(c);return}
const fx=(ev.clientX-r.left)/r.width,fy=(ev.clientY-r.top)/r.height;let z=Math.exp(ev.deltaY*0.002);if(c.dataset.w){const W=+c.dataset.w,least=c.dataset.zmax?W/Math.max(1,+c.dataset.zmax/100*(c.dataset.zworld!=null&&c.clientWidth>0?W/c.clientWidth:1)):W/40;if(b[2]*z<least)z=least/b[2];if(b[2]*z>W)z=W/b[2]}const w=b[2]*z,h=b[3]*z;setVb(c,[b[0]+(b[2]-w)*fx,b[1]+(b[3]-h)*fy,w,h]);cvTell(c);cvView(c)},{passive:false});
root.addEventListener("dblclick",(ev)=>{const c=ev.target.closest(".cv[data-pan]");if(!c||!root.contains(c))return;clearTimeout(shapeT);vw.delete(c.dataset.id);
if(c.dataset.zoom){const m=cz.get(c.dataset.id)||{};m.z=0;cz.set(c.dataset.id,m);spec.state[c.dataset.zoom]=0}again();const nc=body.querySelector(`.cv[data-id="${CSS.escape(c.dataset.id)}"]`);if(nc)cvView(nc)});
// `hover px = at.x, py = at.y`: bound with where the pointer is (a canvas: its view's units; else
// 0 to 1 across), its states set, once a frame; back to their first values when it leaves
let ptAt=null,ptWant=null;const ptGo=()=>{const w=ptWant;ptWant=null;if(!w)return;again({point:w});const p=body.querySelector("i.pointed");if(p){sets(p);again()}};
root.addEventListener("pointermove",(ev)=>{const el=ev.target.closest("[data-pt]");if(!el||!root.contains(el)){ptOut();return}const r=el.getBoundingClientRect();if(!(r.width>0&&r.height>0))return;
let x=Math.max(0,Math.min(1,(ev.clientX-r.left)/r.width)),y=Math.max(0,Math.min(1,(ev.clientY-r.top)/r.height));const sv=el.classList.contains("cv")&&el.querySelector("svg");
if(sv){const b=sv.getAttribute("viewBox").split(" ").map(Number),q=sv.getBoundingClientRect();x=b[0]+(ev.clientX-q.left)/q.width*b[2];y=b[1]+(ev.clientY-q.top)/q.height*b[3]}
if(ptAt&&ptAt.id!==el.dataset.id)ptOut();ptAt={id:el.dataset.id,names:JSON.parse(el.dataset.pt)};const go=!ptWant;ptWant={id:el.dataset.id,x,y};if(go)setTimeout(ptGo,16)});
const ptOut=()=>{if(!ptAt)return;const names=ptAt.names;ptAt=null;ptWant=null;for(const s of names)spec.state[s]=first(s);again()};
root.addEventListener("pointerleave",()=>ptOut());
let hvAt=null;const first=(s)=>(W.ir.states.find((x)=>x.name===s)||{}).first??null;
root.addEventListener("pointerover",(ev)=>{const el=ev.target.closest("[data-hv]");const h=el&&root.contains(el)?el.dataset.hv:null;if(h===hvAt)return;
const was=hvAt?JSON.parse(hvAt):null;hvAt=h;if(was&&JSON.stringify(spec.state[was.state]??null)===JSON.stringify(was.value))spec.state[was.state]=first(was.state);
if(h){const n=JSON.parse(h);spec.state[n.state]=n.value}again()});
root.addEventListener("pointerleave",()=>{if(!hvAt)return;const was=JSON.parse(hvAt);hvAt=null;if(JSON.stringify(spec.state[was.state]??null)===JSON.stringify(was.value)){spec.state[was.state]=first(was.state);again()}});if(spec.sized){let w=-1,h=-1;new ResizeObserver(()=>{if(Math.abs(root.clientWidth-w)<1&&Math.abs(root.clientHeight-h)<1)return;w=root.clientWidth;h=root.clientHeight;again()}).observe(root)}})();"#;

/// A click that asks the host for something, as events from the widget's outer element that
/// bubble (and cross shadow roots): `glisk-send` with `detail = {message, id}`, `glisk-run` with
/// `detail = {action, args, id}` (run a declared action; `refresh`: fetch the data again), then
/// `glisk-expand` with `detail = {id}` (show the widget full screen). The page decides what to
/// do; nothing leaves the page by itself.
const SEND_SCRIPT: &str = r#"(()=>{const root=document.currentScript.parentElement;
// an open popover: a press outside it does its click (its hidden `.pout`), as does one on what it
// hangs from when nothing there is clicked
document.addEventListener("pointerdown",(ev)=>{for(const p of root.querySelectorAll(".pop[data-open]")){const f=p.firstElementChild,own="button,input,textarea,[data-set],[data-send],[data-run],[data-expand],[data-copy]";
if(!p.contains(ev.target)||(f.contains(ev.target)&&!f.matches(own)&&!f.querySelector(own)))p.querySelector(":scope>i.pout")?.click()}},true);
const fire=(name,detail)=>root.dispatchEvent(new CustomEvent(name,{bubbles:true,composed:true,detail}));
const act=(el)=>{const d=el.dataset,id=d.id;if(d.send!==undefined)fire("glisk-send",{message:d.send,id});
if(d.run!==undefined)fire("glisk-run",{...JSON.parse(d.run),id});if(d.expand!==undefined)fire("glisk-expand",{id});
if(d.copy!==undefined){navigator.clipboard?.writeText(d.copy).catch(()=>{});fire("glisk-copy",{text:d.copy,id})}};
// on a canvas with pan a double click fits: a shape's click waits out the double-click time
let later=null;root.addEventListener("dblclick",()=>clearTimeout(later));
root.addEventListener("click",(ev)=>{const el=ev.target.closest("[data-send],[data-run],[data-expand],[data-copy]");if(!el||!root.contains(el)||el.tagName==="INPUT"||el.tagName==="TEXTAREA")return;
if(el.closest(".cv[data-pan]")){clearTimeout(later);if(ev.detail<2)later=setTimeout(()=>act(el),350);return}act(el)});
// an input's Enter: the box as it was when pressed (bound with the text typed)
root.addEventListener("glisk-enter",(ev)=>act(ev.detail))})();"#;

/// A picture with no click of its own, nor of what it is in, is shown large when clicked: a dialog
/// over the page, the picture fitted; the wheel zooms about the pointer (fit to 8×), a drag pans,
/// a double click fits, Escape or a click beside it closes.
const LARGE_SCRIPT: &str = r#"(()=>{const root=document.currentScript.parentElement;
const mine=(t)=>{const i=t.closest?.("img");return i&&root.contains(i)&&!i.closest(".ip,dialog,button,a,[data-set],[data-send],[data-run],[data-expand],[data-copy]")?i:null};
root.addEventListener("pointerover",(ev)=>{const i=mine(ev.target);if(i)i.style.cursor="zoom-in"});
root.addEventListener("click",(ev)=>{const i=mine(ev.target);if(i)open(i)});
const open=(i)=>{const d=document.createElement("dialog"),g=new Image();
d.style.cssText="position:fixed;inset:0;width:100vw;height:100vh;max-width:none;max-height:none;margin:0;border:0;padding:0;overflow:hidden;background:rgb(0 0 0/.85);touch-action:none";
const nw=i.naturalWidth||i.width||1,nh=i.naturalHeight||i.height||1;let k=1,x=0,y=0,p=null,moved=false;
const put=()=>{const W=innerWidth,H=innerHeight,f=Math.min(W*.94/nw,H*.92/nh)*k,w=nw*f,h=nh*f;
x=w<=W?(W-w)/2:Math.max(W-w,Math.min(0,x));y=h<=H?(H-h)/2:Math.max(H-h,Math.min(0,y));
g.style.cssText=`position:absolute;max-width:none;border-radius:0;left:${x}px;top:${y}px;width:${w}px;height:${h}px;cursor:${k>1?"grab":"default"}`};
g.src=i.currentSrc||i.src;g.alt=i.alt;g.draggable=false;d.append(g);root.append(d);put();
d.addEventListener("wheel",(ev)=>{ev.preventDefault();const n=Math.max(1,Math.min(8,k*Math.exp(-ev.deltaY*.002)));x=ev.clientX-(ev.clientX-x)*n/k;y=ev.clientY-(ev.clientY-y)*n/k;k=n;put()},{passive:false});
d.addEventListener("pointerdown",(ev)=>{ev.stopPropagation();moved=false;if(ev.button===0){p={x:ev.clientX-x,y:ev.clientY-y,a:ev.clientX,b:ev.clientY};d.setPointerCapture(ev.pointerId)}});
d.addEventListener("pointermove",(ev)=>{if(!p)return;if(Math.hypot(ev.clientX-p.a,ev.clientY-p.b)>3)moved=true;x=ev.clientX-p.x;y=ev.clientY-p.y;put()});
d.addEventListener("pointerup",()=>{p=null});
d.addEventListener("click",(ev)=>{ev.stopPropagation();const r=g.getBoundingClientRect();if(!moved&&(ev.clientX<r.left||ev.clientX>r.right||ev.clientY<r.top||ev.clientY>r.bottom))d.close()});
d.addEventListener("dblclick",(ev)=>{ev.stopPropagation();k=1;put()});
d.addEventListener("keydown",(ev)=>ev.stopPropagation());
addEventListener("resize",put);d.addEventListener("close",()=>{removeEventListener("resize",put);d.remove()});d.showModal()}})();"#;

/// Sideways scroll of a list with `data-scroll` (its longest line in characters): shift+wheel or a
/// sideways swipe over it, and ←/→ while the widget has the focus (8 characters), move its texts
/// that scroll (`.sp`) by whole characters, as diff-js does; the offset is kept per list.
const PAN_SCRIPT: &str = r#"(()=>{const root=document.currentScript.parentElement,pans={};if(root.tabIndex<0)root.tabIndex=0;
const ch=(l)=>{const s=l.querySelector(".sp");return s?parseFloat(getComputedStyle(s).fontSize)*0.6:7.2};
const most=(l)=>{const t=l.querySelector(".sc,.cv.rc");return Math.max(0,+l.dataset.scroll-(t?Math.floor(t.clientWidth/ch(l)):0))};
// under the list, a bar under each text or row canvas that scrolls: its first such row, copied unseen, a track in each one's place
const bars=(l)=>{let b=l.nextElementSibling;if(b&&b.classList.contains("sbar"))return b;const row=[...l.children].find((r)=>r.querySelector(".sp,.cv.rc"));if(!row)return null;
b=row.cloneNode(true);b.className="sbar";b.removeAttribute("data-id");for(const e of b.querySelectorAll("[data-id]"))e.removeAttribute("data-id");
for(const t of b.querySelectorAll(".sc,.cv.rc"))t.innerHTML='<i class="trk"><b></b></i>';l.after(b);return b};
const apply=()=>{for(const l of root.querySelectorAll(".ls[data-scroll]")){const m=most(l),p=Math.min(pans[l.dataset.id]||0,m);l.style.setProperty("--pan",p);
const b=bars(l);if(!b)continue;b.style.display=m>0?"":"none";const share=Math.max(4,100*(1-m/+l.dataset.scroll));
for(const k of b.querySelectorAll(".trk>b")){k.style.width=share+"%";k.style.left=(m?p/m:0)*(100-share)+"%"}}};
let drag=null;const to=(ev)=>{const r=drag.t.getBoundingClientRect(),m=most(drag.l);pans[drag.l.dataset.id]=Math.round(Math.max(0,Math.min(1,(ev.clientX-r.left)/Math.max(1,r.width)))*m);apply()};
root.addEventListener("mousedown",(ev)=>{const t=ev.target.closest(".trk");if(!t||!root.contains(t))return;const b=t.closest(".sbar"),l=b.previousElementSibling;drag={t,l};ev.preventDefault();to(ev)});
window.addEventListener("mousemove",(ev)=>{if(drag)to(ev)});window.addEventListener("mouseup",()=>{drag=null});
root.gliskApplyPans=apply;apply();
// a list whose `at` moved: back at its first column (a diff's next file)
root.gliskPanHome=(id)=>{delete pans[id];apply()};
const move=(l,d)=>{pans[l.dataset.id]=Math.max(0,Math.min(most(l),(pans[l.dataset.id]||0)+d));apply()};
root.addEventListener("wheel",(ev)=>{const l=ev.target.closest(".ls[data-scroll]");if(!l||!root.contains(l))return;
const dx=ev.shiftKey&&!ev.deltaX?ev.deltaY:Math.abs(ev.deltaX)>Math.abs(ev.deltaY)?ev.deltaX:0;if(!dx)return;ev.preventDefault();move(l,dx/ch(l))},{passive:false});
root.addEventListener("keydown",(ev)=>{if(ev.target.closest("input,textarea")||(ev.key!=="ArrowLeft"&&ev.key!=="ArrowRight"))return;
const l=root.querySelector(".ls[data-scroll]");if(!l)return;ev.preventDefault();move(l,ev.key==="ArrowRight"?8:-8)})})();"#;

/// Keys while the widget has the focus (it is focusable): a declared key clicks its hidden
/// element. A printed character is matched as typed (`G`, `]`); named keys get `shift-` etc.
const KEY_SCRIPT: &str = r#"(()=>{const root=document.currentScript.parentElement;root.tabIndex=0;
const N={Escape:"escape",Tab:"tab",Enter:"enter",Backspace:"backspace",Delete:"delete"," ":"space",ArrowUp:"up",ArrowDown:"down",ArrowLeft:"left",ArrowRight:"right",PageUp:"pageup",PageDown:"pagedown",Home:"home",End:"end"};
root.addEventListener("keydown",(ev)=>{if(ev.target.closest("input,textarea"))return;let k=ev.key.length===1&&ev.key!==" "?ev.key:N[ev.key]||(/^F\d+$/.test(ev.key)?ev.key.toLowerCase():null);if(!k)return;
if(ev.key.length!==1&&ev.shiftKey)k="shift-"+k;if(ev.altKey)k="alt-"+k;if(ev.ctrlKey)k="ctrl-"+k;
const el=[...root.querySelectorAll("[data-key]")].find((e)=>e.dataset.key===k);if(!el)return;ev.preventDefault();el.click()})})();"#;

/// Whether a list in the tree keeps to its end.
/// Whether a canvas or image in the tree pans (the page's script does it).
fn pans(n: &Node) -> bool {
    matches!(n.shown, Shown::Canvas { pan: true, .. } | Shown::Image { pan: true, .. }) || n.kids.iter().any(pans)
}

/// Whether the tree has a canvas (its `fixed` labels are sized by FIXED_SCRIPT).
fn canvases(n: &Node) -> bool {
    matches!(n.shown, Shown::Canvas { .. }) || n.kids.iter().any(canvases)
}

// A canvas's `fixed` labels stay 12 px high: `--u` on its SVG is how many of its units a pixel is
// (kept as it is resized, panned or zoomed, or the page draws it again).
const FIXED_SCRIPT: &str = r#"(()=>{const root=document.currentScript.parentElement;const set=()=>{for(const s of root.querySelectorAll(".cv>svg")){if(!s.querySelector("text.fx"))continue;const b=s.viewBox.baseVal,w=s.clientWidth,h=s.clientHeight;if(b&&w>0&&h>0){const u=String(Math.max(b.width/w,b.height/h));if(s.style.getPropertyValue("--u")!==u)s.style.setProperty("--u",u)}}};set();new ResizeObserver(set).observe(root);new MutationObserver(set).observe(root,{subtree:true,childList:true,attributes:true,attributeFilter:["viewBox"]})})();"#;

fn follows(n: &Node) -> bool {
    n.follow || n.kids.iter().any(follows)
}

/// Whether a list in the tree scrolls sideways.
fn scrolls(n: &Node) -> bool {
    n.scroll.is_some() || n.kids.iter().any(scrolls)
}

/// Whether any click in the tree asks the host for something (a message, an action, full screen).
pub fn sends(n: &Node) -> bool {
    let asks = |c: &Click| c.send.is_some() || c.run.is_some() || c.expand || c.copy.is_some();
    matches!(&n.shown, Shown::Button { click, .. } | Shown::Item { click, .. } | Shown::Input { enter: click, .. } if asks(click)) || n.kids.iter().any(sends)
}

/// A self-contained fragment: style, markup, and for a widget with state the script, the widget's
/// text, its data and the state.
/// `full`: the widget is shown full screen, and stays so when it is bound again.
pub fn page(tree: &Node, checked: &crate::check::Checked, data: &Value, state: &Value, full: bool) -> String {
    // with state, or a layout that reads the page's size: the page binds again by itself
    // a widget that ticks binds again by itself too, each tick with the clock moved on
    // and one that reads the page's zone (`local`): its markup is in UTC until bound there
    let ir = crate::ir::widget(checked);
    let local = ir.to_json().contains("\"local\"");
    let has_state = !checked.widget.states.is_empty() || crate::bind::reads_size(checked) || checked.widget.tick.is_some() || pans(tree) || local;
    let mut o = String::from("<div class=\"glisk\">");
    let _ = write!(o, "<style>{STYLE}</style><div>{}</div>", body(tree));
    if has_state {
        // the icons it may draw after a click (all of them, when it draws any: data may name any)
        let icons = if draws_icons(&checked.widget.root) {
            Value::Obj(crate::icons::ICONS.iter().map(|i| (i.0.to_string(), Value::s(i.1))).collect())
        } else {
            Value::obj(vec![])
        };
        let spec = Value::obj(vec![("local", Value::Bool(local)), ("data", data.clone()), ("state", state.clone()), ("full", Value::Bool(full)), ("icons", icons), ("sized", Value::Bool(crate::bind::reads_size(checked)))]);
        // `</` inside the JSON must not end the script element
        let _ = write!(o, "<script type=\"application/json\">{}</script>", spec.to_json().replace("</", "<\\/"));
        let _ = write!(o, "<script>{}</script>", SCRIPT.replace("LIBRARY", &format!("{}\n{}", page_library(), page_widget(checked)).replace("</", "<\\/")));
    }
    // With state, a sending button may appear only after a click, so the (small) listener goes in.
    if sends(tree) || has_state || !tree.keys.is_empty() {
        let _ = write!(o, "<script>{SEND_SCRIPT}</script>");
    }
    if !tree.keys.is_empty() {
        let _ = write!(o, "<script>{KEY_SCRIPT}</script>");
    }
    if has_images(&checked.widget.root) {
        let _ = write!(o, "<script>{LARGE_SCRIPT}</script>");
    }
    if canvases(tree) {
        let _ = write!(o, "<script>{FIXED_SCRIPT}</script>");
    }
    if follows(tree) {
        // a list that follows starts at its end
        o.push_str("<script>(()=>{for(const l of document.currentScript.parentElement.querySelectorAll(\".ls[data-follow]\"))l.scrollTop=l.scrollHeight})();</script>");
    }
    if has_state || scrolls(tree) {
        let _ = write!(o, "<script>{PAN_SCRIPT}</script>");
    }
    o.push_str("</div>\n");
    o
}

fn draws_icons(es: &[crate::syntax::Elem]) -> bool {
    use crate::syntax::Kind;
    es.iter().any(|e| {
        matches!(e.kind, Kind::Icon(_) | Kind::Chip(_))
            || draws_icons(&e.kids)
            || match &e.kind {
                Kind::If { otherwise, .. } => draws_icons(otherwise),
                _ => false,
            }
    })
}

/// Whether a widget has an image that does not pan (clicked, it is shown large).
fn has_images(es: &[crate::syntax::Elem]) -> bool {
    use crate::syntax::Kind;
    es.iter().any(|e| {
        (matches!(e.kind, Kind::Image(_)) && !e.props.pan)
            || has_images(&e.kids)
            || match &e.kind {
                Kind::If { otherwise, .. } => has_images(otherwise),
                _ => false,
            }
    })
}

pub fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        o.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn text_is_escaped() {
        assert_eq!(esc("<a href=\"x\">&'"), "&lt;a href=&quot;x&quot;&gt;&amp;&#39;");
    }
}
