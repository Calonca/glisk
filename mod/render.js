// Draws a glisk shown tree (the JSON from `glisk herdr`) with gpui, in the theme's colours.
// It holds no data and no layout rules of its own beyond the tree: a target only draws.
//
//   renderTree(tree, { onSet(state, value, cx), onSend(message, id, cx), onRun(action, args, id, cx),
//                      onExpand(id, cx) -> show the widget full screen,
//                      onUserScroll(cx) -> a list scrolled by its scroll bar (its end to note),
//                      full: true when shown full screen (the tree fills its container's height),
//                      listHandle(id) -> a VirtualListScrollHandle the host keeps per list id,
//                      busy(id) -> true while that button's action runs (drawn pressed, no click),
//                      image(path) -> path for image(),
//                      viewer: the mod that shows a clicked picture large ("glisk"; main.js),
//                      onViewerClose(cx) -> restore focus once that picture dialog closes,
//                      icon(name) -> path for svg(), default mods/glisk/icons/<name>.svg,
//                      pans: a Map kept per widget: its lists' sideways scroll, shared (optional),
//                      room: true when the small form has a height of its own to fill (a pane) })
//
// A button, or a list's row (`item`), carries one or more of `set: {state, value}` (the widget's
// own state: bind again), `send: "text"` (give the text to the agent as if the person typed it;
// the host decides how) or `run: {action, args}` (run the action the widget's package declares,
// with args appended; `refresh`, built in: run the widget's source again), and `expand: true`
// (show it full screen). They are done in that order; `send` and `run` never come together.
//
// An `input` ({state, placeholder, value, enter?}) is a native text box the host keeps across
// renders: call syncInputs(tree, inputs, opts) after each bind (not in render: an InputState is
// made outside it), with a Map the host keeps; renderTree then draws them from opts.inputs. Typing
// calls opts.onInput(state, text, cx) (set the state, bind again); Enter calls
// opts.onEnter(id, cx): bind with the new state, then do that input's `enter` (clickNode).
// While a box has the keyboard (inputs.focused) the widget's own keys are left to it.
//
// A list node from bind.js (the host binding in its own process) is lazy: `count`, `row(i)`,
// `rowId(i)`, `clickAt(i)`, `selectedIndex()`, `sizes` instead of `kids`; one from `glisk herdr`
// has its rows as `kids`. Both are drawn and keyed alike.
//
// A `list` scrolls and builds only the rows in view (gpui's v_virtual_list, every row `rowh`
// tall: the compiler's row height, exact because texts in rows take the line height it
// measures). Its rows are clicked as a whole (one handler for the list). A list scrolls from
// code through opts.listHandle(id) (a VirtualListScrollHandle; gpui's uniform_list ignores one).
//
// Keys: `handleKey(tree, event, opts, cx, { full })` does a key's job (the root's declared
// `keys`, then the defaults of the lists' `nav`) and says whether it took it; `syncLists(tree,
// opts)` scrolls each list whose `at` changed. Both use opts.listHandle. The host decides when
// the widget has the keyboard and draws `tree.hints` as its hint bar (full screen).
//
// Kept free of any view state so another mod (facts) can import it and draw a fact's UI.

import { div, image, svg, PathBuilder, View } from "gpui-kit";
import { v_flex, h_flex, Scrollbar, v_virtual_list, InputState, Input, TextareaState, Textarea, Popup } from "gpui-base";
import { theme, settings, fonts, openOverlay, shared } from "herdr";
import { fillToLists, rowButtonAt, inputHeight, insets, inBand, ROW_SIDES, lettersWidth } from "./rt.js";
import { findDiff } from "./diff_view.js";
export { DiffView, DiffCtrl, isDiffNode, findDiff } from "./diff_view.js";

// The look, from the glisk design system (its sizes and corners from Cydonia's bezel kit, its
// colour roles and motion from Arc UI), drawn in the theme's colours, whose roles match the
// system's: surface (a button), popover (a menu), hover, selected (a chosen row or segment),
// border (a hairline), muted (secondary text), dim (a control's edge), solid (a checked box).
// Corners by what they round:
const RADIUS = { check: 4, control: 6, button: 8, panel: 10, surface: 12 };
// a bar's fill moves to a new value over the system's "considered" duration
const CONSIDERED_MS = 480;
// a control's label (a button's) is set at the system's label weight
const LABEL_WEIGHT = 500;
// The theme as the system uses it: its accent is neutral (a light grey on a dark theme, a dark
// one on a light theme: the foreground at 80%), so a bar, a link or a selection takes no hue and
// colour is left to the meanings (good, warn, bad) and their stamps
const look = (t) => ({ ...t, accent: alpha(t.foreground, "cc") });
// The system's text face, Inter, where the machine has it; else the look's own (its ui_font)
let bodyFace;
const textFace = () => (bodyFace ??= (typeof fonts === "function" ? fonts() ?? [] : []).includes("Inter") ? "Inter" : "");

// The widths texts and button labels in rows with buttons are drawn at, by font and text, so a
// press finds the button where it is drawn (rowButtonAt), not where the estimate puts it. They
// are measured in an invisible layer beside the tree, once each.
const drawnWidths = new Map();
const toMeasure = new Map();
// A node's style as its CSS says it (the compiler writes the style words out: `strong` is
// font-weight 600, `fill` flex 1 with min-width 0, `clip` a text-overflow, `mono` its family).
const cssOf = (n) => n?.css ?? {};
const monoOf = (n) => cssOf(n)["font-family"] === "mono";
const sizeOf = (n) => (typeof cssOf(n)["font-size"] === "number" ? cssOf(n)["font-size"] : monoOf(n) ? 12 : 13);
const boldOf = (n) => (cssOf(n)["font-weight"] ?? 0) >= 600;
const fills = (n) => {
  const c = cssOf(n);
  return ((typeof c.flex === "number" ? c.flex : c["flex-grow"]) ?? 0) > 0 && c["min-width"] === 0;
};
const clips = (n) => cssOf(n)["text-overflow"] != null;
const fontKey = (n, s) => `${monoOf(n) ? "m" : ""}${sizeOf(n)}${boldOf(n) ? "b" : ""}\0${s}`;
// a text node's or a button's label key, for what is drawn of it as one line
// a button's label, at the label weight
const labelKey = (s) => `L${fontKey(null, s)}`;
const measureKey = (n) => (n.k === "text" && !n.wrap && !n.runs ? fontKey(n, String(n.text)) : n.k === "button" ? labelKey(String(n.label)) : null);
// a text whose links have a click: its lines are measured so a press finds the link (linkAt)
const linkText = (n) => n.k === "text" && n.runs?.some((r) => r.link != null && (r.set?.length || r.run || r.send != null || r.expand));
function hasButton(n) {
  return n.k === "button" || linkText(n) || (n.kids ?? []).some(hasButton);
}
function wantMeasures(row) {
  if (toMeasure.size + drawnWidths.size > 4000 || !hasButton(row)) return;
  const walk = (n) => {
    const k = measureKey(n);
    if (k && !drawnWidths.has(k) && !toMeasure.has(k)) toMeasure.set(k, n.k === "button" ? { k: "text", text: n.label } : n);
    if (linkText(n)) {
      for (const l of String(n.text).split("\n")) {
        const lk = fontKey(n, l);
        if (!drawnWidths.has(lk) && !toMeasure.has(lk)) toMeasure.set(lk, { k: "text", text: l, css: n.css });
      }
    }
    (n.kids ?? []).forEach(walk);
  };
  walk(row);
}
function measureLayer(t, zoom) {
  if (!toMeasure.size) return null;
  let i = 0;
  const kids = [];
  for (const [key, n] of toMeasure) {
    if (i++ >= 400) break;
    // (a button's label at its weight: labelKey)
    kids.push(h_flex().id(`gm-${key}`).flex_none().child(textEl(String(n.text), n, t, false, true).flex_none().when(key.startsWith("L"), (e) => e.font_weight(LABEL_WEIGHT)))
      .on_size_change((s) => {
        drawnWidths.set(key, s.width / zoom);
        toMeasure.delete(key);
      }));
  }
  return v_flex().items_start().absolute().top(0).left(0).invisible().children(kids);
}
const measured = (s, n) => {
  const k = n.k === "button" ? labelKey(String(s)) : n.k === "text" ? fontKey(n, String(s)) : null;
  const w = k == null ? undefined : drawnWidths.get(k);
  // a button is its label, 10 px each side and a 1 px border; the layout counts 20
  return w == null ? undefined : n.k === "button" ? w + 2 : w;
};

// A node's colour: `color` (on a bar, dot, icon, chart or chip: its fill; on a text, its colour,
// set while that node is drawn), else the theme's foreground.
function tone(n, t) {
  if (fillOver) return fillOver;
  const c = cssOf(n).color;
  return c ? themeColour(c, t) : t.foreground;
}

const alpha = (c, a) => (c ?? "#808080").slice(0, 7) + a;

// A theme colour by its glisk name ("good", "good 12%": faint), as html.rs's `--g-*`.
function themeColour(v, t) {
  // a shape's own colour, written out (#rgb as #rrggbb)
  if (/^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/.test(String(v))) {
    const h = String(v).slice(1);
    return "#" + (h.length === 3 ? [...h].map((c) => c + c).join("") : h).toLowerCase();
  }
  const [name, strength] = String(v).split(" ");
  const c = { fg: t.foreground, muted: t.muted, accent: t.accent, good: t.ansi2, bad: t.ansi1, warn: t.ansi3, blue: t.ansi4, purple: t.ansi5, cyan: t.ansi6, border: t.border, track: t.raised, selected: t.selected, transparent: "#00000000" }[name] ?? t.foreground;
  if (!strength || name === "transparent") return c;
  const a = Math.round((Math.max(0, Math.min(100, parseFloat(strength))) / 100) * 255);
  return alpha(c, a.toString(16).padStart(2, "0"));
}
let fillOver = null;

// A control's own padding and fixed height, which CSS padding and border add to (the layouts
// put them round the control's own size).
const OWN = { button: { pad: [0, 10, 0, 10], h: () => 24 }, chip: { pad: [0, 8, 0, 8], h: () => 20 }, bar: { pad: [0, 0, 0, 0], h: () => 8 }, dot: { pad: [0, 0, 0, 0], h: () => 8, w: 8 } };

// A node's CSS attributes, drawn on its element (as bind.js lays them out).
function applyCss(el, n, t, parent, opts) {
  const c = n.css;
  const own = OWN[n.k];
  const num = (k) => (typeof c[k] === "number" ? c[k] : undefined);
  const len = (k) => (typeof c[k] === "number" ? c[k] : typeof c[k] === "string" && c[k].endsWith("%") ? c[k] : undefined);
  // a side of 0 is left alone (it is the default): a big view has thousands of these
  let any = false;
  const side = (all, f, set, zero = false) => {
    const a = num(all);
    for (const s of ["top", "right", "bottom", "left"]) {
      const v = num(f(s)) ?? a;
      if (v !== undefined && (v !== 0 || zero)) {
        el = set(s, v);
        any = true;
      }
    }
  };
  const at = { top: 0, right: 1, bottom: 2, left: 3 };
  // a control's padding replaces its own on the sides given
  side("padding", (s) => `padding-${s}`, (s, v) => el[{ top: "pt", right: "pr", bottom: "pb", left: "pl" }[s]](v), !!own);
  // a control's fixed height grows by what CSS puts above and below it
  if (own && n.h == null) {
    const [, inner] = insets(n);
    if (inner.t + inner.b > 0) el = el.h(own.h(opts ?? {}) + inner.t + inner.b);
    if (own.w && inner.l + inner.r > 0) el = el.w(own.w + inner.l + inner.r);
  }
  side("margin", (s) => `margin-${s}`, (s, v) => el[{ top: "mt", right: "mr", bottom: "mb", left: "ml" }[s]](v));
  any = false;
  // (a control's own border: `border-width=0` takes it off, as its padding)
  side("border-width", (s) => `border-${s}-width`, (s, v) => el[{ top: "border_t", right: "border_r", bottom: "border_b", left: "border_l" }[s]](v), !!own);
  // a border's colour only where one is drawn
  if (any) el = el.border_color(c["border-color"] ? themeColour(c["border-color"], t) : t.border);
  if (c["border-style"] === "dashed") el = el.border_dashed();
  if (num("border-radius") !== undefined) el = el.rounded(c["border-radius"]);
  if (c["background-color"]) el = el.bg(themeColour(c["background-color"], t));
  if (num("opacity") !== undefined) el = el.opacity(c.opacity);
  if (c.overflow === "hidden") el = el.overflow_hidden();
  // sizes: a part of the parent ("50%") or px
  if (typeof c.width === "string") el = el.flex_none().w(c.width);
  if (n.w != null && (n.k === "button" || n.k === "chip" || n.k === "toggle")) el = el.flex_none().w(n.w);
  if (n.h != null && ["text", "bar", "button", "toggle", "chip", "dot", "row", "column", "stack"].includes(n.k)) el = el.h(n.h);
  // a `fill` (flex with min-width 0) is laid out by its kind and parent (nodeEl), as it was
  const fill = fills(n);
  for (const [k, f] of [["min-width", "min_w"], ["max-width", "max_w"], ["min-height", "min_h"], ["max-height", "max_h"]]) {
    const v = len(k);
    if (v !== undefined && !(fill && k === "min-width")) el = el[f](v);
  }
  const g = num("flex") ?? num("flex-grow");
  if (g !== undefined && !fill) el = g > 0 ? el.flex_grow(g).flex_shrink(1).flex_basis(0) : el.flex_none();
  const place = { start: "start", center: "center", end: "end", stretch: "stretch" };
  if (place[c["align-self"]]) el = el[`self_${place[c["align-self"]]}`]();
  if (place[c["align-items"]]) el = el[`items_${place[c["align-items"]]}`]();
  const just = { start: "justify_start", center: "justify_center", end: "justify_end", "space-between": "justify_between", "space-around": "justify_around", "space-evenly": "justify_evenly" }[c["justify-content"]];
  if (just) el = el[just]();
  // text
  if (num("font-size") !== undefined) el = el.text_size(c["font-size"]);
  if (num("font-weight") !== undefined) el = el.font_weight(c["font-weight"]);
  if (c["font-style"] === "italic") el = el.italic();
  if (typeof c["line-height"] === "number") el = el.line_height(c["line-height"]);
  else if (typeof c["line-height"] === "string") el = el.line_height(c["line-height"]);
  const align = { left: "text_left", center: "text_center", right: "text_right" }[c["text-align"]];
  if (align) el = el[align]();
  if (c["text-decoration"] === "underline") el = el.underline();
  else if (c["text-decoration"] === "line-through") el = el.line_through();
  if (c.color && !["bar", "dot", "icon", "chart", "chip"].includes(n.k)) el = el.text_color(themeColour(c.color, t));
  // a text on a solid meaning colour (a calendar's event) is drawn in the background's colour, to
  // be read; a faint one ("blue 30%") keeps its own
  else if (n.k === "text" && /^(accent|good|bad|warn|blue|purple|cyan|fg)$/.test(String(c["background-color"] ?? ""))) el = el.text_color(t.background);
  return el;
}

function runColor(r, st, t) {
  const a = (i) => t[`ansi${i}`];
  return { comment: t.dim, string: a(2), number: a(3), keyword: a(5), function: a(4), type: a(6), punctuation: t.muted }[r.tone] ?? tone(st, t);
}

// Runs from character `from` on (a text scrolled sideways), as diff-js cuts its code.
function runsFrom(runs, from) {
  if (!from) return runs;
  const out = [];
  let skip = from;
  for (const r of runs) {
    const c = [...r.text];
    if (skip >= c.length) {
      skip -= c.length;
      continue;
    }
    out.push({ ...r, text: c.slice(skip).join("") });
    skip = 0;
  }
  return out;
}

// A run drawn: a code tone's colour; `md` marks (bold, italic, code, strike); a link in the accent,
// underlined, its click done (`at`: {id, opts}, the text's; none in a list's row)
// Bold and italic: Herdr's UI font (Geist) ships one Regular face, and gpui draws a variable font
// at its default weight, so a weight changes nothing. Bold is drawn as the text again 0.6 px to its
// right (as a synthetic bold), italic in a sans that has an italic face
const ITALIC_FONT = "Adwaita Sans";
const bolden = (e, text) => e.relative().child(div().absolute().top(0).left(0.6).size_full().child(text));
const isMd = (runs) => runs?.some((r) => r.b || r.i || r.mono || r.s || r.mark || r.link != null);
function runEl(r, text, st, t, at, key) {
  let e = div().flex_none().whitespace_nowrap().text_color(r.link != null ? t.accent : runColor(r, st, t));
  // `==marked==`: a search's match, on the accent's faint fill (under the text), a little shorter
  // than its line (as tall, marks on lines one under the other met at 1.4x and became one band)
  if (r.mark) e = e.relative().child(div().absolute().left(0).right(0).top(2).bottom(2).rounded(2).bg(alpha(t.accent, "40")));
  e = e.child(text);
  if (r.b) e = bolden(e.font_semibold(), text);
  if (r.i) e = e.font_family(ITALIC_FONT).italic();
  // code in a text: on a faint fill (a code line's own runs have a tone, not `mono`)
  if (r.mono) e = e.font_family(monoFont()).rounded(3).bg(alpha(t.foreground, "14"));
  if (r.s) e = e.line_through();
  if (r.link != null) {
    e = e.underline();
    if (at && (r.set?.length || r.send != null || r.run || r.expand)) e = e.id(`${at.id}-lk${key}`).cursor_pointer().on_click((_e, cx) => click(r, at.opts, cx));
  }
  return e;
}

// Single-line multi-run text (`md` / highlighted) clipped to `maxW`: when the next run would get
// less room than an ellipsis (~2× "…") and the text overflows `maxW`, drop the tail and put "…"
// on the preceding run so GPUI's `.truncate()` draws one crisp ellipsis instead of clipping a
// narrow sliver of the next run without an ellipsis. Stops measuring as soon as `maxW` is crossed
// so 5,000-character stress lines with hundreds of matches stay O(visible width).
function fitRuns(runs, maxW, size, mono, bold) {
  if (!maxW || !(maxW > 0) || runs.length < 2) return runs;
  const ell = Math.max(10, lettersWidth("…", size, mono, bold));
  const need = Math.max(18, ell * 2);
  const rwOf = (r) => {
    const s = String(r.text ?? "");
    return lettersWidth(s.length > 400 ? s.slice(0, 400) : s, size, mono || !!r.mono, bold || !!r.b);
  };
  let used = 0;
  for (let i = 0; i < runs.length; i++) {
    const r = runs[i], rw = rwOf(r), rem = maxW - used;
    if (i > 0 && rem < need) {
      let tail = rw;
      for (let j = i + 1; j < runs.length && used + tail <= maxW - 2; j++) tail += rwOf(runs[j]);
      if (used + tail > maxW - 2 || rw > rem) {
        const prev = runs[i - 1];
        return [...runs.slice(0, i - 1), { ...prev, text: String(prev.text ?? "") + "…" }];
      }
    }
    if (used + rw > maxW) {
      if (i + 1 < runs.length) {
        return [...runs.slice(0, i), { ...r, text: String(r.text ?? "") + "…" }];
      }
      return runs.slice(0, i + 1);
    }
    used += rw;
  }
  return runs;
}

function hasMultiRuns(n) {
  if (!n) return false;
  if (n.k === "text") return (n.runs?.length ?? 0) > 1 && !n.wrap && n.scrolls !== true;
  if (n.k === "row" || n.k === "column" || n.k === "stack") return (n.kids ?? []).some(hasMultiRuns);
  return false;
}
function estChildW(k) {
  if (k.k === "canvas" && k.row) return k.pw ?? Math.round((k.w > 0 ? k.w : 1) * 12);
  if (k.w != null) return k.w;
  const c = k.css;
  const [m, inn] = insets(k);
  const side = m.l + m.r + inn.l + inn.r;
  if (typeof c?.width === "number") return c.width + m.l + m.r;
  if (k.k === "text") {
    return Math.ceil(lettersWidth(String(k.text ?? ""), sizeOf(k), monoOf(k), boldOf(k))) + side;
  }
  if (k.k === "button") return Math.ceil(lettersWidth(String(k.text ?? ""), 13, false, false)) + 22 + side;
  if (k.k === "chip") return Math.ceil(lettersWidth(String(k.text ?? ""), 11, false, false)) + 16 + side;
  if (k.k === "dot") return 12 + side;
  if (k.k === "icon") return (k.size ?? 14) + side;
  return 0;
}
function rowChildWidths(n, boxW) {
  const kids = n.kids ?? [];
  if (!kids.length) return null;
  const [, inn] = insets(n);
  const avail = Math.max(0, boxW - inn.l - inn.r - (n.gap ?? 0) * Math.max(0, kids.length - 1));
  let fixed = 0, flexSum = 0;
  const flexes = kids.map((k) => {
    const g = k.css?.flex ?? k.css?.["flex-grow"];
    return typeof g === "number" && g > 0 ? g : 0;
  });
  const ests = kids.map((k, i) => {
    if (flexes[i] > 0) {
      flexSum += flexes[i];
      return 0;
    }
    const w = estChildW(k);
    fixed += w;
    return w;
  });
  const rem = Math.max(0, avail - fixed);
  return kids.map((k, i) => (flexes[i] > 0 ? (rem * flexes[i]) / flexSum : (k.w != null && k.k !== "canvas" ? k.w : Math.min(ests[i] || avail, avail))));
}

// GPUI's whitespace_nowrap()/truncate() still breaks on explicit newlines, overflowing fixed-height
// rows. Match HTML (`white-space: nowrap`) and terminal (`text.rs`) by flattening line breaks to spaces.
const oneLine = (x) => String(x ?? "").replace(/\r\n|\r|\n/g, " ");

// A row's child that may take several lines: a column, a wrapped text, or a row (of no height of
// its own) holding one.
const tallKid = (k) => k.k === "column" || (k.k === "text" && k.wrap) || (k.k === "row" && k.h == null && (k.kids ?? []).some(tallKid));

// `st`: the node whose style it has (its CSS; `scrolls`). `maxW`: the width a one-line `md` text
// is cut at (fitRuns), 0 when not known.
function textEl(s, st, t, wrap = false, exact = false, runs = null, at = null, maxW = 0) {
  const mono = monoOf(st), size = sizeOf(st), bold = boldOf(st), right = cssOf(st)["text-align"] === "right";
  if (!wrap) {
    s = oneLine(s);
    if (runs?.some((r) => /[\r\n]/.test(String(r.text ?? "")))) runs = runs.map((r) => ({ ...r, text: oneLine(r.text) }));
  }
  let el = div().min_w(0).text_size(size).text_color(tone(st, t));
  // `md` wrapped: its runs' words side by side, wrapping between words
  if (runs && wrap && isMd(runs)) {
    const pieces = [];
    // (a very long word, a URL, in parts: it wraps inside rather than past the edge)
    const words = (x) => String(x).split(/(?<= )/).flatMap((w) => (w.length > 30 ? [...w].reduce((o, ch, k) => (k % 8 ? (o[o.length - 1] += ch) : o.push(ch), o), []) : [w]));
    const strike = cssOf(st)["text-decoration"] === "line-through";
    runs.forEach((r, i) => words(r.text).forEach((w, j) => w && pieces.push(runEl({ ...r, b: r.b || bold, s: r.s || strike }, w, st, t, at, `${i}-${j}`))));
    el = el.flex().flex_row().flex_wrap().children(pieces);
    if (exact) el = el.line_height(`${Math.round(size * 1.4)}px`);
    if (right) el = el.justify_end();
    else if (cssOf(st)["text-align"] === "center") el = el.justify_center();
    return el;
  }
  // (`md` without marks, wrapped: a text like any other)
  if (wrap && runs && runs.every((r) => !r.tone)) runs = null;
  // code: one line of coloured runs, cut at its edge (no "…", as diff-js); `md` on one line too
  // cut at its edge, the later runs giving way first, the one cut ending in "…" (as one text)
  // (no runs left, panned past its end: a space, so the line keeps its height)
  if (runs && st?.scrolls) el = el.flex().flex_row().overflow_hidden().whitespace_nowrap().children(runs.length ? runs.map((r, i) => runEl(r, r.text, st, t, at, i)) : [div().child(" ")]);
  else if (runs) {
    // (bold is drawn run by run: the font's weight changes nothing)
    if (bold && runs.every((r) => !r.tone)) runs = runs.map((r) => ({ ...r, b: true }));
    let shown = fitRuns(runs, maxW, size, mono, bold);
    // Cap deeply nested run chains (e.g. a 5,000-char line with hundreds of search matches when
    // maxW is not yet measured): fold any tail past 64 runs into one plain run so GPUI never
    // lays out hundreds of nested flex containers on one line.
    if (shown.length > 64) {
      shown = [...shown.slice(0, 64), { text: shown.slice(64).map((r) => r.text ?? "").join("") }];
    }
    // Iterative bottom-up chain (no recursion, so hundreds of runs can never overflow the stack):
    // each run sits beside the rest, which gives way first, and the run cut ends in "…".
    let chain = null;
    for (let i = shown.length - 1; i >= 0; i--) {
      const e = runEl(shown[i], shown[i].text, st, t, at, i).min_w(0).truncate().flex_shrink(1);
      const box = h_flex().min_w(0).overflow_hidden().child(e);
      chain = chain ? box.child(chain.flex_1().min_w(0)) : box;
    }
    const align = cssOf(st)["text-align"];
    el = el.flex().flex_row().overflow_hidden().whitespace_nowrap();
    if (right) el = el.justify_end();
    else if (align === "center") el = el.justify_center();
    el = el.child(!chain ? div().child(" ") : right || align === "center" ? chain.min_w(0) : chain.flex_1().min_w(0));
  }
  else el = el.child(s);
  // in a list's rows, lines are as tall as the compiler measures them, so `rowh` is exact
  if (exact) el = el.line_height(`${Math.round(size * 1.4)}px`);
  el = runs ? el : wrap ? el.whitespace_normal() : st?.scrolls ? el.overflow_hidden().whitespace_nowrap() : el.truncate();
  if (mono) el = el.font_family(monoFont());
  if (boldOf(st)) el = runs ? el.font_semibold() : bolden(el.font_semibold(), s);
  if (right) el = el.text_right();
  if (cssOf(st)["text-decoration"] === "line-through") el = el.line_through();
  return el;
}

// A wrapped code's runs, one list per line (its runs hold the line breaks).
function linesOf(runs) {
  const lines = [[]];
  for (const r of runs) {
    String(r.text).split("\n").forEach((part, i) => {
      if (i > 0) lines.push([]);
      if (part) lines[lines.length - 1].push({ ...r, text: part });
    });
  }
  return lines;
}

// --- sideways scroll -----------------------------------------------------------------------
// A list with `scroll` (its longest line in characters) moves its rows' `scrolls` texts by
// whole characters, as diff-js pans its code: shift+wheel or a sideways swipe over it, ←/→
// full screen (8), or its bar. The offset is kept per list, by its scroll handle.
const CHAR = 12 * 0.6;

// What render.js keeps between draws for elements, by their ids, is kept per form (one showing of
// a widget: a fact, a pin, a pane), so the same widget shown twice keeps two of each: opts.form,
// an object the host keeps per form (one shared here without it). Kept: lists' sideways pans and
// their room (without a handle), hovers sent, the last press on a list, a sideways-bar drag,
// canvases' measured widths, their views (unless opts.views) and the press on them, when a drag
// ended. A drag between lists carries its form: it lands only in that form.
const loneForm = {};
function formOf(opts) {
  const f = opts?.form ?? loneForm;
  f.pansById ??= new Map();
  f.sideRoomById ??= new Map();
  f.hovered ??= new Map();
  f.canvasW ??= new Map();
  f.views ??= new Map();
  f.dragEnded ??= 0;
  return f;
}
const pans = new WeakMap();
const panKey = (list, opts) => opts.listHandle?.(list.id);
// With opts.pans (a Map the host keeps per widget), the pan is the widget's: its lists share it,
// so switching between a diff's single and side-by-side lists keeps it, as diff-js does.
function panOf(list, opts) {
  // `scroll W from X`: a list not panned yet starts at X, and goes to X again whenever X changes
  // (a gantt switched from days to weeks keeps its date in view); while X stays, a pan the
  // person made stays
  // (kept as given and held to the most it can move when read: the room is not measured yet)
  // (X noted per list: lists sharing a pan with different Xs do not move it back and forth)
  const froms = (formOf(opts).panFroms ??= new Map()), fk = `${opts.pans ? "pan" : ""}|${list.id}`;
  if (list.scrollFrom !== undefined && hasPan(list, opts) && froms.has(fk) && froms.get(fk) !== list.scrollFrom) forgetPan(list, opts);
  if (list.scrollFrom !== undefined) froms.set(fk, list.scrollFrom);
  if (list.scrollFrom !== undefined && !hasPan(list, opts)) {
    const v = Math.max(0, list.scrollFrom), k = panKey(list, opts);
    if (opts.pans) opts.pans.set("pan", v);
    else if (k) pans.set(k, v);
    else formOf(opts).pansById.set(list.id, v);
  }
  if (opts.pans) return Math.min(opts.pans.get("pan") ?? 0, panMost(list, opts));
  const k = panKey(list, opts);
  return Math.min((k ? pans.get(k) : formOf(opts).pansById.get(list.id)) ?? 0, panMost(list, opts));
}
// The pan forgotten: read again, it starts at the list's `from` (else 0).
function forgetPan(list, opts) {
  if (opts.pans) return opts.pans.delete("pan");
  const k = panKey(list, opts);
  if (k) pans.delete(k);
  formOf(opts).pansById.delete(list.id);
}
function hasPan(list, opts) {
  if (opts.pans) return opts.pans.has("pan");
  const k = panKey(list, opts);
  return k ? pans.has(k) : formOf(opts).pansById.has(list.id);
}
// The most it moves: its longest line less what shows (each scrolling text's share of the width
// less a gutter guess; the host may pass a better one as opts.scrollRoom(list)).
// Once drawn, the bars under the code measure it (sideRoom, by the list's handle).
const sideRoom = new WeakMap();
function roomOf(list, opts) {
  const k = panKey(list, opts);
  const w = k ? sideRoom.get(k) : formOf(opts).sideRoomById.get(list.id);
  if (w) return Math.floor(w / CHAR);
  const vw = opts.listHandle?.(list.id)?.viewport_size?.().width ?? 600;
  return Math.floor(((vw - 16) / (list.scrollsPerRow || 1) - 56) / CHAR);
}
function panMost(list, opts) {
  const room = opts.scrollRoom?.(list) ?? roomOf(list, opts);
  return Math.max(0, Math.floor(list.scroll - Math.max(8, room)));
}
function setPan(list, opts, v, cx = null) {
  const p = Math.max(0, Math.min(panMost(list, opts), v));
  const k = panKey(list, opts);
  if (opts.pans) opts.pans.set("pan", p);
  else if (k) pans.set(k, p);
  else formOf(opts).pansById.set(list.id, p);
  // `scroll … pan p`: the state follows, in whole characters (a canvas behind draws for it), and
  // those of the lists sharing the pan (←/→ pan the first list, a gantt's header without one:
  // its pinned label waited for the next click)
  if (!cx) return;
  const lists = opts.pans ? [list, ...(formOf(opts).panLists ?? []).filter((l) => l !== list)] : [list];
  const set = new Set();
  for (const l of lists) {
    if (!l.panState || set.has(l.panState.state)) continue;
    set.add(l.panState.state);
    const at = Math.round(panOf(l, opts));
    if (at !== l.panState.value) opts.onSet?.(l.panState.state, at, cx);
  }
}

// The text boxes of a tree, kept in `inputs` (Map id -> {input, sent}) across binds. A box's text
// is set from the tree only when the tree's value is not what the box last sent (an `enter` that
// clears it, a state set elsewhere), so typing ahead of a rebind is never undone.
export function syncInputs(tree, inputs, opts, cx = null) {
  const walk = (n) => {
    if (n.k === "input") {
      let e = inputs.get(n.id);
      if (!e) {
        // `lines`: a box of that many lines; with `enter`, Enter does the click and Shift+Enter
        // adds a line
        // (no placeholder of its own: the box draws it, ending in "…" where it does not fit)
        const input = n.lines ? TextareaState.new({ placeholder: "", value: n.value, rows: n.lines }) : InputState.new({ placeholder: "", value: n.value });
        // `bound`: the value the trees gave it last; a tree still showing it (a slow bind not done,
        // the old tree shown) leaves what was typed since alone
        // `echo`: the values it sent (typed), which a tree may still bring back after more typing
        e = { input, sent: n.value, bound: n.value, lines: n.lines, echo: new Set() };
        input.on("change", (_e, cx) => {
          e.sent = input.value();
          if (e.echo.size > 200) e.echo.clear();
          e.echo.add(e.sent);
          opts.onInput?.(n.state, e.sent, cx);
        });
        // (Enter's click may clear the box: whatever the next tree gives, it takes)
        if (!n.lines) input.on("submit", (_e, cx) => { e.bound = undefined; e.echo.clear(); e.atEnter = input.value(); opts.onEnter?.(n.id, cx); });
        // the box of lines has put Enter's line break in before it says `submit`: taken out
        // again (the one before the cursor), the state set to the rest, then the click done
        if (n.lines && n.enter) input.on("submit", (ev, cx) => {
          if (ev?.shift) return;
          let v = input.value();
          const at = input.selected_range?.()?.start ?? v.length;
          if (at > 0 && v[at - 1] === "\n") v = v.slice(0, at - 1) + v.slice(at);
          else if (v.endsWith("\n")) v = v.slice(0, -1);
          input.set_value(v);
          e.sent = v;
          e.bound = undefined;
          e.echo.clear();
          e.atEnter = v;
          opts.onInput?.(n.state, v, cx);
          opts.onEnter?.(n.id, cx);
        });
        input.on("focus", (_e, cx) => { inputs.focused = n.id; formOf(opts).listFocus = null; cx.notify(); });
        input.on("blur", (_e, cx) => { if (inputs.focused === n.id) inputs.focused = null; cx.notify(); });
        inputs.set(n.id, e);
      } else if (n.value !== e.bound) {
        // the widget set it (a click clearing it, Enter): the box takes it; a value it typed
        // itself coming back late is not one
        e.bound = n.value;
        const was = e.atEnter, now = e.input.value();
        e.atEnter = undefined;
        if (e.echo.has(n.value)) {
          // (an echo: the box is ahead of it)
        } else if (was !== undefined && now !== was && now.startsWith(was)) {
          // Enter's new value arriving after keys typed since: those keys go after it, as if it
          // had come first ("xy", Enter, "z" before the box was cleared: "z")
          const v = n.value + now.slice(was.length);
          e.echo.clear();
          e.sent = v;
          e.input.set_value(v);
          if (v !== n.value && cx) opts.onInput?.(n.state, v, cx);
        } else if (n.value !== e.input.value()) {
          e.echo.clear();
          e.sent = n.value;
          e.input.set_value(n.value);
        }
      }
    }
    if (n.k !== "list") (n.kids ?? []).forEach(walk);
  };
  walk(tree);
}

// The node with this id (not inside lists' rows), or null.
export function findNode(tree, id) {
  if (tree.id === id) return tree;
  if (tree.k === "list") return null;
  for (const k of tree.kids ?? []) {
    const f = findNode(k, id);
    if (f) return f;
  }
  return null;
}

// Does a click (a button's, a row's, an input's `enter`), as below.
export const clickNode = (n, opts, cx) => click(n, opts, cx);

// `hover`: the state a thing sets while the pointer is over it (opts.onHover(state, value), and
// value undefined when it leaves, with the value it had set: the host sets the state's first
// value if the state still holds that one, as the next thing's enter may come first). Only
// changes are sent.
function hoverTo(key, h, value, opts, cx) {
  const hovered = formOf(opts).hovered; // list or element id -> the value sent
  const was = hovered.get(key);
  const now = value === undefined ? undefined : JSON.stringify(value);
  if (was === now) return;
  if (now === undefined) hovered.delete(key);
  else hovered.set(key, now);
  opts.onHover?.(h.state, value, cx, was === undefined ? undefined : JSON.parse(was));
}
function hovering(el, n, opts) {
  if (n.point && !opts.inRow) {
    // its size as drawn (a move's event carries no bounds: a column's pointer states never moved),
    // in the same pixels as the pointer's place in it
    const sizes = (formOf(opts).pointSizes ??= new Map());
    const w = (e) => e.bounds?.width || sizes.get(n.id)?.width || 0, h = (e) => e.bounds?.height || sizes.get(n.id)?.height || 0;
    el = el.on_size_change((size) => sizes.set(n.id, { width: size.width, height: size.height }));
    return pointing(el.id(`${n.id}-hv`), n, opts, (e) => (w(e) > 0 && h(e) > 0 ? { x: clamp01(e.local_position.x / w(e)), y: clamp01(e.local_position.y / h(e)) } : null));
  }
  if (!n.hover || opts.inRow) return el;
  return el.id(`${n.id}-hv`).on_hover((on, cx) => hoverTo(n.id, n.hover, on ? n.hover.value : undefined, opts, cx));
}
// `hover px = at.x, py = at.y`: the states follow the pointer while it moves over the element
// (`toAt`: where, from the event), back to their first values when it leaves
const clamp01 = (v) => Math.max(0, Math.min(1, v));
// The pointer in the root's padding (12 px; the host's, outside the widget), next to an element
// with pointer states: as at the nearest point of its edge (a cat's eyes followed the pointer
// only from 14 px in from the pane's edge)
const edgeMoves = new WeakMap(); // node -> its window move handler (a canvas's pan calls it first)
const HOST_PAD = 12;
// (a canvas's own wheel or release redraws it, and gpui then says the pointer left it while it is
// still there: that leave is not taken for this long; a move outside says it left)
const pointHold = new Map(); // node id -> until when
// (1 s: after a double click's two redraws the leave came later than 250 ms; a move outside the
// element still says it left at once, `edgePoint`)
const POINT_HOLD = 1000;
const pointIn = new Set(); // node ids the pointer was last seen over
// (node ids the pointer points at through the padding: gpui's leave, which may come after the
// move that got there, is not taken; a cat's eyes went back to the middle)
const pointEdge = new Set();
const pointLocal = new Map(); // node id -> the pointer's last local position over it
function edgePoint(n, opts, toAt) {
  let inEdge = false;
  return (e, cx) => {
    const lp = e.local_position, b = e.bounds, rr = formOf(opts).rootRect;
    if (lp && b && pointIn.has(n.id) && (lp.x < 0 || lp.y < 0 || lp.x > b.width || lp.y > b.height)) {
      pointIn.delete(n.id);
      // (gpui's own leave is not taken while held: this move says it)
      if (!rr || Date.now() < (pointHold.get(n.id) ?? 0)) opts.onPointLeave?.(n.id, n.point, cx);
    }
    if (!lp || !b || !rr) return;
    const P = HOST_PAD * zoomNow();
    // (the right and bottom edges are outside, as gpui's hover has them: it said the pointer left)
    const inside = lp.x >= 0 && lp.y >= 0 && lp.x < b.width && lp.y < b.height;
    const px = e.position.x - rr.x, py = e.position.y - rr.y;
    const inPad = px >= 0 && py >= 0 && px <= rr.w && py <= rr.h && (px <= P || py <= P || px >= rr.w - P || py >= rr.h - P);
    // (the widget's only element with pointer states, a cat in the middle of its pane: the whole
    // band is its, at the nearest point of its edge)
    const only = (formOf(opts).pointers?.size ?? 0) <= 1;
    const near = only || (lp.x >= -P - 1 && lp.y >= -P - 1 && lp.x <= b.width + P + 1 && lp.y <= b.height + P + 1);
    if (inside || !inPad || !near) {
      if (inEdge && !inside) opts.onPointLeave?.(n.id, n.point, cx);
      inEdge = false;
      pointEdge.delete(n.id);
      return;
    }
    inEdge = true;
    pointEdge.add(n.id);
    const a = toAt({ ...e, local_position: { x: Math.max(0, Math.min(b.width, lp.x)), y: Math.max(0, Math.min(b.height, lp.y)) } });
    if (a) opts.onPoint?.(n.id, a, cx);
  };
}
function pointing(el, n, opts, toAt) {
  const edge = edgePoint(n, opts, toAt);
  edgeMoves.set(n, edge);
  (formOf(opts).pointers ??= new Set()).add(n.id);
  el = el.on_window_mouse_move((e, cx) => edge(e, cx));
  return el.on_mouse_move((e, cx) => {
    if (!e.local_position) return;
    pointIn.add(n.id);
    pointLocal.set(n.id, e.local_position);
    const a = toAt(e);
    if (a) opts.onPoint?.(n.id, a, cx);
  }).on_hover((on, cx) => {
    if (on || Date.now() < (pointHold.get(n.id) ?? 0)) return;
    pointIn.delete(n.id);
    if (pointEdge.has(n.id)) return;
    opts.onPointLeave?.(n.id, n.point, cx);
  });
}

// A list's rows with `hover`: gpui takes no handler inside a row, so the list works out the row
// under the pointer from its y and the rows' tops.
// The same list wrapper takes a drag's moves and its drop (`drop`): where it would land is the
// row boundary nearest the pointer.
function rowHovering(el, n, opts) {
  const first = count(n) ? rowOf(n, 0) : null;
  const h = first?.hover;
  // (any list: drawn again when the pointer leaves it, so no row keeps the hover fill it had
  // when the pointer went out over nothing that draws)
  if (!h && !n.drop) return el.id(`${n.id}-hv`).on_hover((on, cx) => { if (!on) cx.notify(); });
  const contentY = (e) => {
    const z = Number(settings()?.zoom) > 0 ? Number(settings().zoom) : 1;
    return e.local_position.y / z + (opts.listHandle?.(n.id)?.offset?.().y ?? 0);
  };
  const placeAt = (y) => {
    const rows = count(n), t = rowTops(n);
    if (!rows) return 0;
    const i = rowAt(n, y);
    return Math.min(rows, y > (t[i] + t[i + 1]) / 2 ? i + 1 : i);
  };
  el = el.id(`${n.id}-hv`)
    .on_mouse_move((e, cx) => {
      const y = contentY(e);
      if (h) {
        const i = rowAt(n, y);
        const r = i < count(n) && y < (rowTops(n)[count(n)] ?? Infinity) ? rowOf(n, i) : null;
        hoverTo(n.id, h, r?.hover ? r.hover.value : undefined, opts, cx);
      }
      if (n.drop && drag?.on && drag.form === formOf(opts)) {
        const place = placeAt(y);
        if (drag.over?.list !== n.id || drag.over.place !== place) {
          // (the gap opens over DROP_GAP_MS, a frame at a time)
          const t0 = Date.now();
          drag.over = { list: n.id, place, t0 };
          cx.notify();
          const step = (cx) => {
            if (drag?.over?.t0 !== t0) return;
            cx.notify();
            if (Date.now() - t0 < DROP_GAP_MS) cx.timer.after(16, step);
          };
          cx.timer?.after(16, step);
        }
      }
    })
    .on_hover((on, cx) => {
      if (!on && h) hoverTo(n.id, h, undefined, opts, cx);
      if (!on && drag?.over?.list === n.id) drag.over = null;
      if (!on) cx.notify();
    });
  if (n.drop) {
    el = el.on_mouse_up("left", (e, cx) => {
      if (!drag?.on || drag.form !== formOf(opts)) return;
      const d = drag;
      endDrag();
      opts.onDrop?.(n.id, d.value, placeAt(contentY(e)), cx);
      cx.notify();
    });
    // where it would land: a line between the rows
    if (drag?.on && drag.form === formOf(opts) && drag.over?.list === n.id) {
      const off = opts.listHandle?.(n.id)?.offset?.().y ?? 0;
      const y = (rowTops(n)[drag.over.place] ?? 0) - off + dropGap() / 2;
      // (as wide as the rows' cards: inside a row's 6 px sides and its scroll bar's gutter, and a
      // card's own margins)
      const card = count(n) ? rowOf(n, 0)?.kids?.[0] : null;
      const mg = (side) => { const v = card?.css?.[`margin-${side}`] ?? card?.css?.margin; return typeof v === "number" ? v : 0; };
      el = el.child(div().absolute().left(6 + mg("left")).right(ROW_SIDES - 6 + mg("right")).top(Math.max(0, y - 1)).h(2).rounded(1).bg(look(theme()).accent));
    }
  }
  return el;
}

// A drag (`drag` on a list's rows): pressed on a row, it starts once the pointer has gone 4 px,
// follows on the window's moves (dragRoot), lands on a list with `drop`, ends on release anywhere
// or Escape. A click right after a drag is not the row's.
let drag = null; // {form, from, value, label, x0, y0, on, x, y, h, over: {list, place, t0}}
// the gap where a dragged row would land: its height, opened over DROP_GAP_MS (eased out)
const DROP_GAP_MS = 150;
function dropGap() {
  if (!drag?.over) return 0;
  const k = Math.min(1, (Date.now() - (drag.over.t0 ?? 0)) / DROP_GAP_MS);
  return Math.round(Math.max(18, drag.h || 0) * (1 - (1 - k) ** 3));
}
function endDrag() {
  if (drag?.on) drag.form.dragEnded = Date.now();
  drag = null;
}
// a drag going on in this form (opts), for its Escape
export const dragging = (opts) => !!drag?.on && drag.form === formOf(opts);
export function cancelDrag() {
  endDrag();
}
const firstText = (n) => (n.k === "text" ? String(n.text) : (n.kids ?? []).map(firstText).find((s) => s) ?? "");
// The widget's root: follows a drag over the whole widget and draws its label by the pointer.
export function dragRoot(root, opts) {
  root = root.relative()
    .on_window_mouse_move((e, cx) => {
      // (where the widget's root is in the window: its padding is pointed through, `edgePoint`)
      if (e.local_position && e.bounds) formOf(opts).rootRect = { x: e.position.x - e.local_position.x, y: e.position.y - e.local_position.y, w: e.bounds.width, h: e.bounds.height };
      if (!drag || drag.form !== formOf(opts)) return;
      if (!e.pressed_button) {
        endDrag();
        return cx.notify();
      }
      const z = Number(settings()?.zoom) > 0 ? Number(settings().zoom) : 1;
      if (!drag.on && Math.hypot(e.position.x - drag.x0, e.position.y - drag.y0) < 4 * z) return;
      drag.on = true;
      drag.x = e.local_position.x / z;
      drag.y = e.local_position.y / z;
      cx.notify();
    })
    .on_mouse_up("left", (_e, cx) => {
      if (!drag || drag.form !== formOf(opts)) return;
      endDrag();
      cx.notify();
    });
  return root;
}
// The dragged row's label by the pointer, added after the widget (drawn over it: the drop line
// was drawn over it), or null.
export function dragPreview(opts) {
  if (!drag?.on || drag.form !== formOf(opts)) return null;
  const t = theme();
  return div().absolute().left(drag.x + 10).top(drag.y + 6).px(8).py(2).rounded(RADIUS.control).bg(t.popover).border(1).border_color(t.border)
    .text_size(12).text_color(t.foreground).child(drag.label || "…");
}

// Where the last press on a list was (its id, x across it, its width), for rowButtonAt.

// What a click on a button or a list's row does, in order: set, then run or send, then expand.
function click(n, opts, cx) {
  // what it sets worked out now when the tree shown was bound a while ago (`started = now`)
  const f = opts.fresh?.(n);
  if (f && f !== n) n = { ...n, set: f.set, run: f.run, send: f.send };
  // record explicit widget state writes so a "fit" button (`on z = 0`) still resets a canvas
  // panned while already at fit (`z == 0`)
  const resets = (formOf(opts).zoomResets ??= new Map());
  for (const s of n.set ?? []) resets.set(s.state, (resets.get(s.state) ?? 0) + 1);
  // its states at once when the host can (one bind), else one by one
  if ((n.set?.length ?? 0) > 1 && opts.onSets) opts.onSets(n.set, cx);
  else for (const s of n.set ?? []) opts.onSet?.(s.state, s.value, cx);
  if (n.run) opts.onRun?.(n.run.action, n.run.args, n.id, cx);
  else if (n.send != null) opts.onSend?.(n.send, n.id, cx);
  if (n.expand) opts.onExpand?.(n.id, cx);
  // `copy`: its text on the clipboard
  if (n.copy != null) cx.write_to_clipboard?.(String(n.copy));
}

// a row or column clicked as a whole (a tab holding a text and a chip, a calendar day):
// hover fills the box's background when it has none of its own, never dimming its children
// with opacity (which darkened solid event bars inside a clicked calendar cell)
function boxClick(el, n, opts, t) {
  if (!clickable(n) || opts.inRow) return el;
  const bg = n.css?.["background-color"];
  const hasBg = bg && bg !== "transparent";
  return el.id(`${n.id}-click`).cursor_pointer().when(!hasBg, (e) => e.hover((s) => s.bg(t.hover))).on_click((_e, cx) => {
    if (!opts.busy?.(n.id)) click(n, opts, cx);
  });
}

const clickable = (n) => !!(n && (n.set || n.run || n.send != null || n.expand || n.copy != null));
// whether something in it does something when pressed (a button, a clicked row, a text box)
const takesPress = (n) => !!n && (clickable(n) || n.k === "input" || (n.kids ?? []).some(takesPress));

// A list's rows, lazy (bind.js) or given (`kids`).
const count = (l) => (l.lazy ? l.count : (l.kids ?? []).length);
const rowOf = (l, i) => (l.lazy ? l.row(i) : l.kids?.[i]);
const rowKey = (l, i) => (l.lazy ? l.rowId(i) : l.kids[i].id);
const rowClick = (l, i) => (l.lazy ? l.clickAt(i) : l.kids?.[i]);
// what Up/Down do on a row: the list's `move` when it has one, else the row's click
const rowMove = (l, i) => (l.lazy ? (l.moveAt ?? l.clickAt)(i) : (l.kids?.[i]?.move ?? l.kids?.[i]));
const selectedRow = (l) => (l.lazy ? l.selectedIndex() : (l.kids ?? []).findIndex((r) => r.selected));

// How long a list's rows may take to bind (ROW_BUDGET_MS) and build in total (ROW_HARD_MS) in one
// virtual-list layout callback so QuickJS never hits its interrupt limit under load
const ROW_BUDGET_MS = 15;
const ROW_HARD_MS = 24;

// "more" when a list in the tree drew rows it had not bound yet (the view asks for another
// frame), true when one has been that slow before (rows scrolled to may need it), else false.
// The frames drawn in the last second (`fps` in a widget): each renderTree is a frame.
const frameTimes = [];
globalThis.gliskFps = () => {
  const t = Date.now();
  while (frameTimes.length && t - frameTimes[0] > 1000) frameTimes.shift();
  return frameTimes.length;
};

export function rowsWanted(n) {
  // (a canvas too: its paths built over several frames)
  if (n.k === "list" || n.k === "canvas") return n.wantsMore ? "more" : !!n.slow;
  let any = false;
  for (const k of n.kids ?? []) {
    const w = rowsWanted(k);
    if (w === "more") return w;
    any ||= w;
  }
  return any;
}

// The settings read once a render (asking the host for them per text is slow in a big view)
let settingsNow = null;
const settingsOf = () => (settingsNow ??= settings() ?? {});
const monoFont = () => String(settingsOf().font_family || "JetBrains Mono");

export function renderTree(tree, opts = {}) {
  settingsNow = null;
  frameTimes.push(Date.now());
  if (frameTimes.length > 600) frameTimes.splice(0, frameTimes.length - 600);
  const t = look(theme());
  // `room`: the host gives the small form a height of its own (a pane it fills), so its lists
  // without `h` take the room their columns leave, as full screen (bind does this for `full`)
  if (opts.room && !opts.full) fillToLists(tree);
  // the rows a press may land on, measured as drawn (the first of each list's rows; the rest as
  // they are shown)
  // (rows bound already: binding them here would take the frame's time in a big view)
  const pre = (n) => {
    if (n.k === "list") {
      for (let i = 0; i < Math.min(count(n), 100); i++) if (!n.lazy || !n.isMade || n.isMade(i)) wantMeasures(rowOf(n, i));
    } else (n.kids ?? []).forEach(pre);
  };
  pre(tree);
  // when several lists share one horizontal pan (a timeline's header list above its body), only
  // the last scrolling list draws the shared horizontal scrollbar track
  let lastScrollId = null;
  if (opts.pans) {
    const findScroll = (n) => {
      if (n.k === "list" && n.scroll) lastScrollId = n.id;
      else (n.kids ?? []).forEach(findScroll);
    };
    findScroll(tree);
  }
  const rootW = opts.width > 0 ? opts.width : formOf(opts).rootRect ? Math.max(0, formOf(opts).rootRect.w / zoomNow() - 24) : 0;
  const rootOpts = lastScrollId || rootW > 0 ? { ...opts, ...(lastScrollId ? { lastScrollId } : {}), ...(rootW > 0 ? { boxW: rootW } : {}) } : opts;
  let el = node(tree, t, rootOpts);
  const layer = measureLayer(t, Number(settings()?.zoom) > 0 ? Number(settings().zoom) : 1);
  if (layer) el = el.child(layer);
  // (its texts, and the measures of them, in the system's face; mono texts name their own)
  if (textFace()) el = el.font_family(textFace());
  // `full`: shown full screen, the tree takes all of its container's height, so a `fill` row and
  // a list without `h` have room to fill
  return opts.full || opts.room ? el.flex_1().min_h(0).w_full() : el;
}

// Rail dots (`dot rail`): a unit (a column's child, a list's row) holds one when it is the dot, or
// a row with the dot among its own children (in a list: the row of the item). `rails` gives each
// such dot whether the unit before and after it hold one too, the gap to the next, and in a list
// the row's height.
const rails = new WeakMap();
function railDot(u) {
  if (!u) return null;
  if (u.k === "dot") return u.rail ? u : null;
  if (u.k === "item") return u.kids?.length === 1 ? railDot(u.kids[0]) : null;
  if (u.k === "row") return (u.kids ?? []).find((k) => k.k === "dot" && k.rail) ?? null;
  return null;
}
function markRails(units, gap) {
  const dots = units.map(railDot);
  dots.forEach((d, i) => d && rails.set(d, { up: !!dots[i - 1], down: !!dots[i + 1], gap }));
}

function node(n, t, opts, parent = "column") {
  if (!n.css) {
    // a width or height set as a field with no CSS left (`row height=44`): its own, as applyCss
    // gives it (else a row's children are centred in their own height, not the row's)
    let el = nodeEl(n, t, opts, parent);
    if (n.w != null && (n.k === "button" || n.k === "chip" || n.k === "toggle")) el = el.flex_none().w(n.w);
    if (n.h != null && ["text", "bar", "button", "toggle", "chip", "dot", "row", "column", "stack"].includes(n.k)) el = el.h(n.h);
    return el;
  }
  const was = fillOver;
  // (a text's too: its `md` runs and the lines of a wrapped text each set their own colour, and
  // did not take the one set on the text)
  fillOver = n.css.color && ["bar", "dot", "icon", "chart", "chip", "text"].includes(n.k) ? themeColour(n.css.color, t) : null;
  try {
    return applyCss(nodeEl(n, t, opts, parent), n, t, parent, opts);
  } finally {
    fillOver = was;
  }
}

function nodeEl(n, t, opts, parent = "column") {
  // (what is in a clicked box or list row, or hangs a menu: a picture there leaves the click to it)
  if (clickable(n) && !opts.inClick && ["row", "column", "stack", "popover", "item"].includes(n.k)) opts = { ...opts, inClick: true };
  const kids = () => (n.kids ?? []).map((k) => node(k, t, opts, n.k));
  // a bar or chart without a width stretches along its row, or across its column
  const fill = (e) => (n.w ? e.flex_none().w(n.w) : parent === "row" ? e.flex_1() : e.w_full());
  let el;
  switch (n.k) {
    case "text": {
      // in a list's rows a wrapped text comes split into its lines (the compiler did it at the
      // width the host gave), so the row's height `h` is exact: each line is drawn as it is
      if (n.wrap && opts.inRow) {
        const lines = n.runs ? linesOf(n.runs) : [];
        el = v_flex().min_w(0).children(String(n.text).split("\n").map((l, i) => textEl(l || " ", n, t, false, true, lines[i]?.length ? lines[i] : null)));
      } else {
        // a text that scrolls sideways starts at the list's offset, in whole characters
        const from = n.scrolls && opts.pan ? opts.pan : 0;
        // (a line panned past its end keeps its height: an empty text has none)
        const text = from ? [...String(n.text)].slice(from).join("") || " " : n.text;
        const maxW = n.w ?? (typeof n.css?.width === "number" ? n.css.width : opts.boxW ?? 0);
        el = textEl(text, n, t, !!n.wrap, !!opts.inRow, n.runs ? runsFrom(n.runs, from) : null, opts.inRow ? null : { id: n.id, opts }, maxW);
        // `wrap N` comes cut to its lines (bound at the window's width); until then, at most N tall
        if (n.wrap && n.lines && !String(n.text).includes("\n")) el = el.max_h(n.lines * Math.round(sizeOf(n) * 1.4)).overflow_hidden();
      }
      break;
    }
    case "list": {
      // only the rows in view are built; no handler inside a row: one for the list
      const total = count(n);
      const rowh = n.rowh || 18;
      const pan = n.scroll ? Math.floor(panOf(n, opts)) : 0;
      // `sideways`: the list scrolls sideways, its canvases a character a unit, panned with it
      const listW = (formOf(opts).listW?.get(n.id) ?? (opts.boxW || 0)) - ROW_SIDES;
      const rowOpts = { ...opts, inRow: true, rowh, pan, sideways: !!n.scroll, boxW: listW > 0 ? listW : undefined };
      // rows split to the host's width have their own height (`sizes`, or each row's `h`); a row
      // measured as drawn (the layer below) has that height instead of the estimate
      const drawnH = n.sizes ? drawnRows(opts, n.id) : null;
      if (drawnH?.size) useDrawn(n, drawnH, opts.listHandle?.(n.id));
      const sizes = n.sizes ? (n.measure && n.shownSizes) || n.sizes : !n.lazy && n.kids?.some((r) => r.h) ? n.kids.map((r) => r.h ?? rowh) : rowh;
      const uniform = Array.isArray(sizes) ? uniformSize(sizes) : sizes;
      // the rows built, by key, for a click
      const built = new Map(), builtAt = new Map();
      // Herdr takes at most 10,000 sizes: a longer list of rows of their own heights is drawn
      // as items of `k` rows each (scrolling to a row goes to its item: `itemOf`); uniform
      // lists pass one number directly (k = 1, no 10,000-element array across the FFI boundary)
      const k = uniform > 0 ? 1 : groupOf(n, sizes);
      const items = Math.ceil(total / k);
      const itemSizes = uniform > 0 ? uniform : k === 1 ? sizes : Array.from({ length: items }, (_, j) => {
        let h = 0;
        for (let i = j * k; i < Math.min(total, (j + 1) * k); i++) h += sizes[i];
        return h;
      });
      const list = v_virtual_list(n.id, items, itemSizes, (j) => (k === 1 ? rowKey(n, j) : `${rowKey(n, j * k)}+${k}`), (range0) => {
        const range = k === 1 ? range0 : { start: range0.start * k, end: Math.min(total, range0.end * k) };
        // (the first item alone, scrolled out of view: drawn only for the list to measure its
        // width; its rows' sideways bars, with no area laid out, are left out: "drives nothing")
        const y0 = opts.listHandle?.(n.id)?.offset?.().y ?? 0;
        const rOpts = range0.start === 0 && range0.end === 1 && items > 1 && y0 > (rowTops(n)[k] ?? Infinity) ? { ...rowOpts, measuring: true } : rowOpts;
        const out = [];
        // rows not bound yet are bound while the frame has time (a row of a hundred elements is
        // slow to bind in Herdr's script engine); the rest are gaps of their height for now, and
        // the view asks for another frame (`wantsMore`)
        const t0 = Date.now();
        n.wantsMore = false;
        // the rows last drawn, by key: a row with no time to bind is drawn as it was (a selection
        // moved: one frame of it as before, not a blank band mid-list)
        const lastRows = (formOf(opts).lastRows ??= new Map());
        const was = lastRows.get(n.id) ?? new Map(), now = new Map();
        lastRows.set(n.id, now);
        for (let i = range.start; i < range.end; i++) {
          const elapsed = i > range.start ? Date.now() - t0 : 0;
          const unbound = n.lazy && n.isMade && !n.isMade(i);
          if ((unbound && elapsed > ROW_BUDGET_MS) || elapsed > ROW_HARD_MS) {
            n.wantsMore = n.slow = true;
            const old = elapsed <= ROW_HARD_MS ? was.get(rowKey(n, i)) : null;
            if (old) {
              now.set(rowKey(n, i), old);
              out.push(node(n.sizes ? { ...old, h: n.sizes[i] } : old, t, rOpts, "list"));
            } else out.push(div().h(Array.isArray(sizes) ? sizes[i] : rowh));
            continue;
          }
          const r = rowOf(n, i);
          now.set(rowKey(n, i), r);
          built.set(r.id, r);
          builtAt.set(r.id, i);
          wantMeasures(r);
          const d = railDot(r);
          if (d) rails.set(d, { up: i > 0 && !!railDot(rowOf(n, i - 1)), down: i + 1 < total && !!railDot(rowOf(n, i + 1)), gap: 0, h: n.sizes?.[i] ?? r.h ?? rowh });
          const rowEl = node(n.sizes ? { ...r, h: n.sizes[i] } : r, t, rOpts, "list");
          // a drag over the list: the rows from where it would land move down, a gap opening
          const g = i >= (drag?.over?.place ?? Infinity) && drag?.over?.list === n.id && drag.on && drag.form === formOf(opts) ? dropGap() : 0;
          out.push(g > 0 ? div().relative().top(g).child(rowEl) : rowEl);
        }
        // canvases behind the rows: one layer for the rows from the first in view down, under
        // the first one's content (a band per row made a path per row of every line crossing it:
        // 33 rows of a timeline's elbows took 25 ms, and a slow frame drew no rows at all)
        if (n.behind?.length && out.length && range.start < total) {
          const layers = n.behind.map((b) => behindLayer(b, n, range.start, t, n.scroll ? pan : null));
          out[0] = div().relative().children(layers).child(out[0]);
        }
        if (k === 1) return out;
        // the rows in items of k
        const grouped = [];
        for (let j = range0.start; j < range0.end; j++) grouped.push(v_flex().w_full().children(out.slice((j - range0.start) * k, (j - range0.start + 1) * k)));
        return grouped;
      });
      const handle = opts.listHandle?.(n.id);
      const tracked = (handle ? list.track_scroll(handle) : list).size_full().on_item_click((key0, cx) => {
        const lp = formOf(opts).lastPress;
        const p = lp?.list === n.id ? lp : null;
        // an item of k rows: the row under the press
        let key = key0;
        if (k > 1) {
          const i = p && handle ? rowAt(n, p.y + handle.offset().y) : null;
          const r = i != null ? rowOf(n, i) : null;
          key = r && built.has(r.id) ? r.id : [...built.keys()].find((id) => `${rowKey(n, builtAt.get(id))}+${k}` === key0);
        }
        const r = built.get(key) ?? (n.kids ?? []).find((x) => x.id === key);
        if (!r || Date.now() - formOf(opts).dragEnded < 400) return;
        // the keys go to the list last clicked (a board's columns: each its own list)
        formOf(opts).lastList = n.id;
        if (formOf(opts).listFocus !== n.id) formOf(opts).listFocus = null;
        // a press on one of the row's buttons is that button's click, not the row's
        // y from the row's top: the press in the list, scrolled, less the rows above
        const at = builtAt.get(key);
        const top = at != null && handle ? rowTops(n)[at] - handle.offset().y : null;
        const b = p ? rowButtonAt(r, p.width - ROW_SIDES, p.x - 6, measured, top != null ? p.y - top : null) : null;
        if (b) {
          if (b.k === "image" && !clickable(b)) showLarge(b, opts, cx);
          else if (clickable(b) && !opts.busy?.(b.id)) click(b, opts, cx);
          return;
        }
        if (clickable(r) && !opts.busy?.(r.id)) click(r, opts, cx);
      });
      const layer = n.sizes ? rowLayer(n, t, rowOpts, opts) : null;
      // reached by Tab: ringed while it takes ↑↓ and Enter
      const ring = formOf(opts).listFocus === n.id ? [div().absolute().inset_0().rounded(RADIUS.button).border(2).border_color(t.accent)] : [];
      // (a followed list fills its room, its last row on its bottom edge: kept to whole rows, it
      // left up to a row's height empty under the last, 50 px at 1.4x in a log)
      // the scroll bar once the list has a size (paired on its first frame it drove nothing, and
      // no bar showed until the list was scrolled)
      const sized = (handle?.viewport_size?.().height ?? 0) > 0;
      el = rowHovering(div().relative().w_full().min_w(0).children(layer ? [layer, tracked] : [tracked]).children(ring).when(sized, (e) => e.child(Scrollbar.vertical(n.id).absolute().inset_0())), n, opts)
        // a followed list at its end stays there when its room changes (a box growing under it,
        // the window resized): once laid out at the new size, it is scrolled to its end again
        .on_size_change((s, cx) => {
          const lw = s.width / zoomNow();
          const lws = (formOf(opts).listW ??= new Map());
          let redraw = !sized;
          if (lw > 0 && Math.abs((lws.get(n.id) ?? 0) - lw) >= 1) {
            lws.set(n.id, lw);
            redraw = true;
          }
          // (laid out: drawn again with its scroll bar and measured row width)
          if (redraw) cx.notify();
          if (!n.follow) return;
          // (its end noted before the wheel turned since: not taken, the person scrolled)
          if (!handle || followEnds.get(handle) === false || followMoves.get(handle) !== userMoves) return;
          const moved = userMoves;
          toEnd(handle);
          cx.timer?.after(16, (cx) => { if (moved === userMoves) toEnd(handle); cx.notify(); });
        })
        // its scroll bar's thumb dragged (the list moved while the button is held): the person's
        // own move, as the wheel's; a followed list is no longer pulled back to its end, and
        // where it ends is noted (`end s`: "New messages ↓")
        // (where it was is kept at every move, so the drag's first move counts too: it pulled
        // back once; and a press on the bar's strip counts before any move)
        .when(!!handle, (e) => e.on_window_mouse_move((ev, cx) => {
          const y = handle.offset?.().y ?? 0, was = heldAt.get(handle);
          heldAt.set(handle, y);
          if (ev.pressed_button !== "left" || was === undefined || Math.abs(was - y) < 0.5) return;
          dragMoved.add(handle);
          userMoved();
          opts.onUserScroll?.(cx);
        }).on_window_mouse_up("left", (_ev, cx) => {
          if (dragMoved.delete(handle)) opts.onUserScroll?.(cx);
        }))
        .on_mouse_down("left", (e) => {
          const z = Number(settings()?.zoom) > 0 ? Number(settings().zoom) : 1;
          if (handle && e.local_position && e.bounds && e.local_position.x >= e.bounds.width - BAR_STRIP * z) {
            heldAt.set(handle, handle.offset?.().y ?? 0);
            userMoved();
          }
          if (e.local_position && e.bounds) formOf(opts).lastPress = { list: n.id, x: e.local_position.x / z, y: e.local_position.y / z, width: e.bounds.width / z, at: Date.now() };
          // a row with `drag`: a drag may start from here
          if (e.local_position) {
            const y = e.local_position.y / z + (opts.listHandle?.(n.id)?.offset?.().y ?? 0);
            const i = rowAt(n, y);
            const r = i < count(n) && y < (rowTops(n)[count(n)] ?? Infinity) ? rowOf(n, i) : null;
            drag = r && r.drag !== undefined ? { form: formOf(opts), from: n.id, value: r.drag, label: firstText(r), x0: e.position.x, y0: e.position.y, on: false, over: null, h: (rowTops(n)[i + 1] ?? 0) - (rowTops(n)[i] ?? 0) } : null;
          }
        });
      let bars = 0; // the sideways bars' height, under the rows
      if (n.scroll) {
        el = el.on_scroll_wheel((e, cx) => {
          const m = e.modifiers ?? {}, d = e.delta ?? {};
          const z = Number(settings()?.zoom) > 0 ? Number(settings().zoom) : 1;
          const x = (Number(d.x) || 0) / z, y = (Number(d.y) || 0) / z;
          const dx = m.shift && !x ? y : Math.abs(x) > Math.abs(y) ? x : 0;
          if (!dx) return;
          setPan(n, opts, panOf(n, opts) - dx / CHAR, cx);
          cx.stop_propagation();
          cx.notify();
        });
        // the bars under the list are laid out as its first row with code is
        if (!n.scrollRow)
          for (let i = 0; i < Math.min(total, 200); i++) {
            const r = rowOf(n, i), k = countScrolls(r);
            if (k) {
              n.scrollRow = r;
              n.scrollsPerRow = k;
              break;
            }
          }
        const most = panMost(n, opts);
        const showBar = !opts.lastScrollId || opts.lastScrollId === n.id;
        if (showBar && most > 0 && n.scrollRow) bars = 16;
        if (bars) el = v_flex().w_full().min_w(0).flex_1().min_h(0).child(el.flex_1().min_h(0)).child(sideBars(n, opts, most, t));
      }
      // with `h`: at most that tall; without: the room its column leaves (full screen, or a small
      // form the host gives a height), else (a card as tall as what it holds: a pin, a fact whose
      // text is not measured yet) its rows' height, as there is no room to fill: flex_1 would be 0
      // a list that takes drops keeps its height, empty too: there is room to drop on
      if (n.h) {
        const h = (n.drop ? n.h : Math.min(n.h, rowTops(n)[total])) + bars;
        // (where the form has a height of its own, in a column with less room left than that, it is
        // as tall as the room, at least 3 rows: past the pane's edge its last rows never showed)
        if ((opts.full || opts.room) && parent !== "row") return el.flex_initial().h(h).min_h(Math.min(h, 3 * rowh + bars));
        return el.flex_none().h(h);
      }
      if (!opts.full && !opts.room) return el.flex_none().h(rowTops(n)[total] + bars);
      return el.flex_1().min_h(0);
    }
    case "item": {
      const busy = !!opts.busy?.(n.id);
      // a row that is one card the widget draws (a border or a background of its own): the hover
      // and selection fill that card, not a band wider than it
      const only = n.kids?.length === 1 ? n.kids[0] : null;
      const card = !!only && ["column", "row"].includes(only.k) && !!only.css && Object.keys(only.css).some((k) => k === "background-color" || /^border(-(top|right|bottom|left))?-width$/.test(k));
      if (card) {
        const sel = n.selected || busy;
        const kidOpts = { ...opts, rowH: n.h ?? opts.rowh, behind: undefined, onSelected: !!n.selected };
        let c = node(only, t, kidOpts, n.k);
        c = c.id(`${n.id}-card`).when(clickable(n) && !sel, (e) => e.hover((s) => s.bg(t.hover))).when(sel, (e) => e.bg(busy ? t.hover : t.selected));
        return v_flex().id(`${n.id}-row`).min_w(0).px(6).mr(ROW_SIDES - 12).when(!!opts.rowh, (e) => e.h(n.h ?? opts.rowh))
          .when(clickable(n), (e) => e.cursor_pointer())
          .when(!!opts.behind, (e) => e.relative().children(opts.behind.map((b) => behindBand(b, opts.band, n.h ?? opts.rowh ?? 18, t, opts.sideways ? opts.pan : null))))
          .child(c);
      }
      // (right of it the list's scroll bar: its gutter, ROW_SIDES)
      return v_flex().id(`${n.id}-row`).min_w(0).px(6).mr(ROW_SIDES - 12).rounded(RADIUS.control).overflow_hidden().when(!!opts.rowh, (e) => e.h(n.h ?? opts.rowh))
        // a row with a click shows it: the pointer, and the theme's hover fill under it
        .when(clickable(n), (e) => e.cursor_pointer())
        .when(clickable(n) && !n.selected && !busy, (e) => e.hover((s) => s.bg(t.hover)))
        .when(n.selected || busy, (e) => e.bg(busy ? t.hover : t.selected))
        // a canvas behind the list's rows: this row's band of it, under the row's content
        .when(!!opts.behind, (e) => e.relative().children(opts.behind.map((b) => behindBand(b, opts.band, n.h ?? opts.rowh ?? 18, t, opts.sideways ? opts.pan : null))))
        // a canvas in the row is as tall as the row
        .children((n.kids ?? []).map((k) => node(k, t, { ...opts, rowH: n.h ?? opts.rowh, behind: undefined, onSelected: !!n.selected }, n.k)));
    }
    case "image": {
      if (n.pan && !opts.inRow) return imagePanEl(n, opts, t, parent === "row");
      const w = n.w ?? (n.h ? Math.round((n.h * 4) / 3) : 120);
      const h = n.h ?? (n.w ? Math.round(n.w * 0.75) : 90);
      const path = opts.image ? opts.image(n.path) : n.path;
      el = div().flex_none().w(w).h(h).rounded(RADIUS.control).overflow_hidden().bg(t.raised).child(image(path).w(w).h(h));
      // clicked (a thumbnail): in a list's row the list's handler finds it (rowButtonAt)
      if (clickable(n) && !opts.busy?.(n.id)) {
        el = el.cursor_pointer().hover((s) => s.opacity(0.85));
        if (!opts.inRow) el = el.id(n.id).on_click((_e, cx) => click(n, opts, cx));
      } else if (!clickable(n) && !opts.inClick) {
        // no click of its own, nor of what it is in: a click shows it large
        el = el.cursor_pointer().hover((s) => s.opacity(0.85));
        if (!opts.inRow) el = el.id(n.id).on_click((_e, cx) => showLarge(n, opts, cx));
      }
      return el;
    }
    case "row":
      // in a list's rows: at the top, so line numbers stay beside a wrapped line's first line
      // at most its container's width, so what is in it shrinks (a long tab's label: "…")
      // `scrolls`: sideways, its children kept at their widths
      if (n.scrolls && !n.wrap) {
        // `scrolls`: sideways, its children kept at their widths, with a bar to drag (a wheel
        // that only goes up and down cannot move it)
        // 12 px under its children for its bar, which would cover the last line (layout.rs SCROLL_BAR)
        // in a list's row (no handlers there): a native sideways area with its bar; elsewhere
        // the panned row (a plain wheel left to what is around it)
        if (opts.inRow) {
          // (children that fit, as bind.js placed them: no bar and no room for one, an empty band
          // under a chat's code block)
          // (both axes, though nothing in it goes up and down: an area of the x axis alone also takes
          // an up and down wheel as sideways, while the list scrolls by the same turn)
          const area = h_flex().id(`${n.id}-x`).gap(n.gap).w_full().min_w(0).when(n.over !== false, (e) => e.pb(SCROLL_BAR)).overflow_scroll().items_center().children(sideKids(n, kids()));
          // (no bar on a row drawn only to be measured: it has the bar's room, and a bar of its own
          // would pair with nothing: "drives nothing")
          el = div().relative().w_full().min_w(0).child(area).when(n.over !== false && !opts.measuring, (e) => e.child(Scrollbar.horizontal(`${n.id}-x`).absolute().inset_0()));
        } else el = hovering(panRow(n, sideKids(n, kids()), opts, t), n, opts);
        break;
      }
      const rowWs = opts.boxW > 0 && !n.wrap && hasMultiRuns(n) ? rowChildWidths(n, opts.boxW) : null;
      const rowKids = rowWs ? (n.kids ?? []).map((k, i) => node(k, t, { ...opts, boxW: rowWs[i] }, n.k)) : kids();
      el = h_flex().gap(n.gap).min_w(0).max_w_full().children(rowKids);
      // a `tint` row (a faint meaning colour, its corners rounded 3) is a band across its
      // container (a code block's line): panned sideways past a short line's end, its background stays
      if (/ \d+%$/.test(String(cssOf(n)["background-color"] ?? "")) && cssOf(n)["border-radius"] === 3) el = el.w_full();
      // (a row of its own height in a list's row, `row height=44`: its children in its middle, so
      // a row's hover or selected band is around them, not hanging under them)
      // (in a list's row at the top only when a child may take several lines, a wrapped text, a
      // column or a row holding one (the two halves of a side by side line): a chip beside small
      // text is centred on it)
      el = opts.inRow && n.h == null && (n.kids ?? []).some(tallKid) ? el.items_start() : el.items_center();
      // (its lines packed at the top, as the layouts and the page have them: a row that fills a
      // pane spread them over its height)
      if (n.wrap) el = el.flex_wrap().items_start().content_start();
      el = boxClick(hovering(el, n, opts), n, opts, t);
      break;
    // what it hangs from, then (open) the rest floating under it in a layer over the window; a
    // press outside them does its click. A left press on what it hangs from is left to its own
    // click (`set menu = not menu`): closed here on the press, that click opened it again
    case "popover": {
      const [first, ...rest] = (n.kids ?? []).map((k) => node(k, t, opts, "column"));
      let trigger = div().flex_none().child(first ?? div());
      if (n.open && rest.length) trigger = trigger.on_mouse_down_out((e, cx) => pressedOut("trigger", e, cx));
      const ownClick = takesPress(n.kids?.[0]);
      // each of the two says when a press is outside it: outside both, the second one does the click
      let last = null;
      const pressedOut = (part, e, cx) => {
        const { x, y } = e.position;
        const outside = ownClick && e.button === "left" ? last && last.part !== part && last.x === x && last.y === y : part === "box";
        last = outside ? null : { part, x, y };
        if (outside && clickable(n)) click(n, opts, cx);
      };
      el = Popup.new(n.id, trigger).anchor("top_left");
      // as wide as what it hangs from (as the layout), not stretched across its column
      if (n.open && rest.length) {
        // (as wide as a child given a width: a long text to read, else at most 360)
        const wide = (n.kids ?? []).slice(1).some((k) => k.w != null);
        const box = v_flex().gap(4).p(6).mt(4).min_w(180).when(!wide, (e) => e.max_w(360)).rounded(RADIUS.surface).border_1().border_color(t.border).bg(t.popover ?? t.background).shadow_lg().children(rest)
          .on_mouse_down_out((e, cx) => pressedOut("box", e, cx));
        el = el.content(box);
      }
      el = h_flex().flex_none().child(el);
      break;
    }
    case "column": {
      markRails(n.kids ?? [], n.gap ?? 0);
      const [, cinn] = insets(n);
      const colW = n.w ?? (typeof n.css?.width === "number" ? n.css.width : opts.boxW > 0 ? Math.max(0, opts.boxW - cinn.l - cinn.r) : undefined);
      const colOpts = colW !== opts.boxW || ((n.kids?.length ?? 0) > 1 && opts.rowH)
        ? { ...opts, boxW: colW, rowH: (n.kids?.length ?? 0) > 1 && opts.rowH ? undefined : opts.rowH }
        : opts;
      // stacked lines: a row's canvas on one of them is a line high, not the list row's height
      // (an opened row's lines under its key)
      el = boxClick(hovering(v_flex().gap(n.gap).min_w(0).children((n.kids ?? []).map((k) => node(k, t, colOpts, n.k))), n, opts), n, opts, t);
      break;
    }
    // first child sizes the box; remaining children overlay its full bounds, empty space lets
    // clicks pass through to the layer beneath while clickable children in overlays still act
    case "stack": {
      const layers = (n.kids ?? []).map((k, i) => {
        const c = node(k, t, { ...opts, rowH: i === 0 ? opts.rowH : undefined }, "column");
        return i === 0 ? c : div().absolute().inset_0().flex().flex_col().min_w(0).min_h(0).child(c);
      });
      el = boxClick(hovering(v_flex().relative().min_w(0).children(layers), n, opts), n, opts, t);
      break;
    }
    case "bar": {
      const f = n.max > 0 ? Math.max(0, Math.min(1, n.value / n.max)) : 0;
      // a bar of a given width is that wide, however narrow (a short task in a timeline)
      // a pill however thick (`height=14`: the system's meter), its fill a pill inside it
      el = h_flex().relative().h(8).when(!n.w, (e) => e.min_w(24)).rounded_full().bg(t.raised)
        // (its fill moves to a new value, in place: no bounce, as the system's meter)
        .child(div().id(`${n.id}-fill`).flex_none().h_full().rounded_full().w(`${Math.round(f * 1000) / 10}%`).transition("width", { duration: CONSIDERED_MS, easing: "ease-in-out" }).bg(tone(n, t) === t.foreground ? t.accent : tone(n, t)));
      // `limit=`: a 2 px line in the foreground across it at that value, past its edges (5 px on a
      // thick bar, 3 on a thin one), as the system's meter marks a limit
      if (n.limit != null && n.max > 0 && Number.isFinite(n.limit)) {
        const at = Math.max(0, Math.min(1, n.limit / n.max)), over = (n.h ?? 8) >= 10 ? 5 : 3;
        el = el.child(div().absolute().top(-over).bottom(-over).w(2).ml(-1).rounded(1).left(`${Math.round(at * 1000) / 10}%`).bg(t.foreground));
      }
      // a click on it (`on pos = at`): where, from 0 at its start to 1 at its end. Pressed and
      // dragged, its states follow the pointer; its run or send is done once, on release
      if (n.seek && !opts.inRow) {
        const at = (x) => Math.max(0, Math.min(1, (x - seekDrag.x) / seekDrag.width));
        const mine = () => seekDrag?.id === n.id && seekDrag.form === formOf(opts);
        el = el.id(n.id).cursor_pointer().on_mouse_down("left", (e, cx) => {
          const w = e.bounds?.width ?? 0;
          if (!(w > 0) || !e.local_position) return;
          cx.stop_propagation();
          seekDrag = { form: formOf(opts), id: n.id, x: e.bounds.x, width: w, at: Math.max(0, Math.min(1, e.local_position.x / w)) };
          opts.onSeek?.(n.id, seekDrag.at, cx, true);
        }).on_window_mouse_move((e, cx) => {
          if (!mine() || e.pressed_button !== "left" || !e.position) return;
          const a = at(e.position.x);
          // a pixel's move at least, so a long bar does not bind on every event
          if (Math.abs(a - seekDrag.at) * seekDrag.width < 1) return;
          seekDrag.at = a;
          opts.onSeek?.(n.id, a, cx, true);
        }).on_window_mouse_up("left", (_e, cx) => {
          if (!mine()) return;
          const a = seekDrag.at;
          seekDrag = null;
          opts.onSeek?.(n.id, a, cx, false);
        });
      }
      return fill(el);
    }
    case "diff": {
      // a git diff the host keeps as a view of its own (diffViews): it reads git and draws its
      // files and lines itself; without one (a host that cannot run git), what it was given
      const own = opts.diffView?.(n);
      const box = (e) => (fills(n) || n.h == null ? e.flex_1().min_h(0) : e.h(n.h));
      if (own) return box(v_flex().w_full().min_w(0)).child(own);
      return box(v_flex().w_full().min_w(0).gap(4)).child(diffFallback(n, t));
    }
    case "canvas": {
      // a big canvas the host keeps as a view of its own (canvasViews): drawn again only when it
      // changes or is panned, not each time the rest of the widget is (a caption's tick, a hover)
      const own = parent !== "row" && !n.row ? opts.canvasView?.(n) : null;
      if (own) {
        return v_flex().w_full().min_w(0).when(fills(n), (e) => e.flex_1().min_h(0)).child(own);
      }
      return canvasEl(n, opts, t, parent === "row");
    }
    case "chart": {
      const h = n.h ?? 48;
      const max = n.max > 0 ? n.max : 1;
      const col = tone(n, t) === t.foreground ? t.accent : tone(n, t);
      if (n.line) {
        // a stroke through the values, in percent of its own box, so it follows the box's width
        const vs = n.values.length > 1 ? n.values : [n.values[0] ?? 0, n.values[0] ?? 0];
        const y = (v) => `${(100 - (Math.max(0, Math.min(v, max)) / max) * 96 - 2).toFixed(2)}%`;
        const x = (i) => `${((i / (vs.length - 1)) * 100).toFixed(2)}%`;
        let p = PathBuilder.stroke(2).move_to(x(0), y(vs[0]));
        for (let i = 1; i < vs.length; i++) p = p.line_to(x(i), y(vs[i]));
        el = globalThis.window.paint_path(p.build(), col).h(h).min_w(24);
      } else {
        el = h_flex().h(h).items_end().gap(2).min_w(24).children(n.values.map((v) =>
          div().flex_1().h(Math.max(1, Math.round((h * Math.max(0, Math.min(v, max))) / max))).rounded(2).bg(col)));
      }
      return fill(el);
    }
    case "button": {
      const busy = !!opts.busy?.(n.id);
      // at most its container's width: a longer label ends in "…" rather than leaving the pane
      // 24 tall, as the layout has it (a row of buttons in a list is that high)
      // in a row it keeps its size and the texts beside it shrink first; elsewhere a long label
      // ends in "…" within its container
      // (`primary`: the widget's main action, the system's ink plate; otherwise the secondary button: a surface plate with a hairline, its label in the
      // foreground at the label weight; chosen, it is a selected segment: the selection's fill)
      el = h_flex().id(n.id).items_center().h(24).flex_grow(0).flex_shrink(parent === "row" ? 0 : 1).max_w_full().min_w(0).px(10).rounded(RADIUS.button).when(!busy, (e) => e.cursor_pointer()).border(1).border_color(n.primary ? t.solid : n.selected || busy ? t.selected : t.border)
        .text_size(13).font_weight(LABEL_WEIGHT).text_color(n.primary ? t.solid_foreground : t.foreground)
        .bg(n.primary ? t.solid : n.selected || busy ? t.selected : t.surface ?? t.raised)
        // a button given a width (a checkbox, a round play button) has its label in the middle
        .when(n.w != null || n.css?.width != null || GLYPH_ICONS[String(n.label).trim()], (e) => e.justify_center())
        // a player's glyph (⏮ ▶ ⏭: drawn as colour emoji by the font) as its icon
        .child(GLYPH_ICONS[String(n.label).trim()] ? svg(iconPath(GLYPH_ICONS[String(n.label).trim()], opts)).size(14).flex_none().text_color(n.css?.color ? themeColour(n.css.color, t) : /^(accent|good|bad|warn|blue|purple|cyan)$/.test(String(n.css?.["background-color"] ?? "")) ? t.background : t.foreground) : div().min_w(0).truncate().child(oneLine(n.label)));
      // `fill`: takes the room its row leaves, its label in the middle
      if (fills(n) && parent === "row") el = el.flex_1().flex_basis(0).flex_shrink(1).justify_center();
      if (busy) return el;
      // in a list's row the list's own handler finds it (rowButtonAt): gpui takes no handler
      // made while drawing a row
      const hoverBg = n.primary ? alpha(t.solid, "e0") : t.hover;
      if (opts.inRow) return el.hover((s) => s.bg(hoverBg));
      return el.hover((s) => s.bg(hoverBg)).on_click((_e, cx) => click(n, opts, cx));
    }
    case "chip": {
      const col = tone(n, t);
      // in a short row a chip gives way with "…", down to "…" and its icon, but only once the
      // `clip` and `fill` texts beside it have given all they can (a branch name stays whole
      // while the subject next to it shortens), and before other texts (a date, initials:
      // 0.001); `flex-shrink=0` keeps it whole
      const keeps = n.css?.["flex-shrink"] === 0 || parent !== "row";
      // a meaning (good, warn, bad, accent): its colour on a tint of it, as the web draws it
      const meant = ["good", "warn", "bad", "accent"].includes(cssOf(n).color);
      // (on a selected row a plain chip takes the background's colour: t.raised is close to the
      // selection's, and the chip vanished into it)
      // (the system's chips: with a meaning a status stamp, the word in its colour on a tenth of
      // it; without, an outlined tag, the word secondary in a hairline that takes a pixel of
      // its padding on each side)
      el = h_flex().gap(4).items_center().h(20).rounded(RADIUS.control).text_size(12).font_weight(LABEL_WEIGHT)
        .when(meant, (e) => e.px(8).bg(alpha(col, "1a")).text_color(col))
        .when(!meant, (e) => e.px(7).border(1).border_color(t.border).text_color(cssOf(n).color ? col : t.muted))
        .when(keeps, (e) => e.flex_none()).when(!keeps, (e) => e.flex_grow(0).flex_shrink(0.01).min_w(n.icon ? 39 : 22).overflow_hidden());
      // `text-align`: its label in the middle or at the end of a chip given a width
      const ta = n.css?.["text-align"];
      if (ta === "center") el = el.justify_center();
      else if (ta === "right" || ta === "end") el = el.justify_end();
      if (n.icon) el = el.child(svg(iconPath(n.icon, opts)).size(13).flex_none().text_color(col));
      return el.child(div().min_w(0).truncate().child(oneLine(n.label)));
    }
    case "icon":
      return svg(iconPath(n.icon, opts)).size(n.w ?? 16).flex_none().text_color(tone(n, t));
    case "dot": {
      const col = tone(n, t);
      el = div().flex_none().size(8).rounded_full();
      el = n.hollow ? el.border(1).border_color(col) : el.bg(col);
      const rail = rails.get(n);
      if (!rail) return el;
      // the dot between two pieces of line that fill its unit's height above and below it (the
      // lower one on through the column's gap), so the line is unbroken from dot to dot
      const piece = (on) => div().flex_1().min_h(0).w(2).when(on, (e) => e.bg(t.border));
      // in a list's row: the row's height (it does not stretch there)
      return v_flex().flex_none().self_stretch().when(!!rail.h, (e) => e.h(rail.h)).w(8).items_center()
        .child(piece(rail.up)).child(el).child(piece(rail.down).when(rail.down && rail.gap > 0, (e) => e.mb(-rail.gap)));
    }
    case "input": {
      // the host's native text box (syncInputs); until it has one, an empty frame of its size
      const e = opts.inputs?.get(n.id);
      const box = e ? (e.lines ? Textarea.new(e.input) : Input.new(e.input)) : div().child(div().text_color(t.muted).child(n.value || n.placeholder));
      // a press stays with the box (the host's own focus would take the keyboard back)
      // the placeholder over an empty box, cut with "…" (gpui's own was cut mid-letter at 1.4x)
      const empty = e && n.placeholder && !e.input.value();
      const hint = empty ? div().absolute().top(0).left(0).right(0).h(n.lines ? 28 : inputHeight(n)).px(9).flex().items_center().min_w(0).text_size(13).text_color(t.muted).child(div().min_w(0).truncate().child(oneLine(n.placeholder))) : null;
      el = div().id(n.id).relative().min_w(0).on_mouse_down("left", (_e, cx) => cx.stop_propagation())
        // as tall as the layouts have it: a box of lines that sends grows with its lines
        .child(box.w_full().h(inputHeight(n)).px(8).when(!!n.lines, (b) => b.py(5)).min_w(0).rounded(RADIUS.button).border(1).border_color(opts.inputs?.focused === n.id ? t.foreground : t.dim ?? t.border).text_size(13).when(!!n.lines, (b) => b.line_height("18px")).text_color(t.foreground))
        .children(hint ? [hint] : []);
      if (!n.w) el = parent === "row" ? el.flex_1().flex_basis(0) : el.w_full();
      break;
    }
    case "toggle":
      el = h_flex().id(n.id).flex_none().gap(6).items_center().px(4).mx(-4).rounded(RADIUS.control).cursor_pointer().hover((s) => s.bg(t.hover))
        .on_click((_e, cx) => opts.onSet?.(n.set.state, n.set.value, cx))
        // (the system's checkbox: an edge that holds 3:1 off, the solid fill with its tick on)
        .child(div().size(14).flex_none().rounded(RADIUS.check).border(1).border_color(n.on ? t.solid ?? t.accent : t.dim ?? t.border).flex().items_center().justify_center()
          .when(n.on, (e) => e.bg(t.solid ?? t.accent).child(svg(iconPath("check", opts)).size(10).text_color(t.solid_foreground ?? t.background))))
        .child(textEl(n.label, n, t));
      return el;
    default:
      return div().text_color(t.muted).child(`(${n.k})`);
  }
  if (n.w) el = el.flex_none().w(n.w);
  // a text of its own width in a row too narrow for it (150% text): gives way last, ending in
  // "…", not cut mid-letter at the pane's edge
  if (n.w && n.k === "text" && parent === "row") el = el.flex_shrink(0.001).min_w(0);
  // in a row, a text neither `clip` nor `fill` gives way last: fill texts, then clip texts and
  // chips first (as the layouts), and only then is it cut
  if (n.k === "text" && parent === "row" && !n.wrap && !clips(n) && !fills(n) && !n.w) el = el.flex_shrink(0.001);
  if (n.css?.["flex-shrink"] === 0) el = el.flex_shrink_0();
  // `fill`: takes the room its row leaves (a text in it is cut with "…" by textEl's truncate)
  if (fills(n) && parent === "row") el = el.flex_1().flex_basis(0).min_w(0);
  // `fill` on a row or column in a column: takes the height left (full screen); a row's panes
  // then span it, so a list in them has a definite height
  // in a column, what holds nothing that gives way (a list without `height`, a filling canvas)
  // keeps its height: the list above takes what is left (a detail under a commit list kept its
  // hash and author only, its own list of 120 squeezed away)
  if (parent === "column" && !fills(n) && !elastic(n)) el = el.flex_shrink_0();
  if (fills(n) && parent === "column" && (n.k === "row" || n.k === "column" || n.k === "stack")) {
    // one holding a list or a filling canvas gives it a definite height (it may shrink); else it
    // grows from its content and never shrinks under it (a calendar's weeks beside a list)
    const holds = (x) => x.k === "list" || (x.k === "canvas" && !x.row && fills(x)) || (x.kids ?? []).some(holds);
    el = holds(n) ? el.flex_1().min_h(0) : el.flex_grow(1).flex_shrink(0);
    if (n.k === "row") el = el.items_stretch();
  }
  return el;
}

// whether something in it takes the room left, and gives way (a list without a height, a canvas
// `fill`)
function elastic(x) {
  return (x.k === "list" && x.h == null) || (x.k === "canvas" && !x.row && fills(x)) || (x.k !== "list" && (x.kids ?? []).some(elastic));
}

const scrollsEl = (n) => !!n.scrolls || (n.k === "canvas" && !!n.row);
function countScrolls(n) {
  return scrollsEl(n) ? 1 : (n.kids ?? []).reduce((a, k) => a + countScrolls(k), 0);
}

// The sideways bars under a list that scrolls: one under each of a row's texts that scroll (side
// by side: under each half's code), laid out as that row is, so each starts after its gutter. All
// move the one pan, as diff-js's halves move together. A press moves there; a drag follows the
// pointer anywhere in the window until the button is let go.
let sideDrag = null; // {form, id, x, width}
let seekDrag = null; // a bar pressed: {form, id, x, width, at}
function sideBars(list, opts, most, t) {
  return div().w_full().flex_none().child(barLine(list.scrollRow, list, opts, most, t, null));
}

function barLine(n, list, opts, most, t, parent) {
  let el;
  if (scrollsEl(n)) el = sideTrack(list, opts, most, t);
  else if (n.k === "row") {
    // several texts that scroll side by side (a timeline's days): one track over all of them
    const kids = n.kids ?? [];
    const scrolling = kids.map((k) => countScrolls(k) > 0);
    const first = scrolling.indexOf(true), last = scrolling.lastIndexOf(true);
    const parts = first >= 0 && last > first
      ? [...kids.slice(0, first).map((k) => barLine(k, list, opts, most, t, "row")), sideTrack(list, opts, most, t).flex_1().min_w(0), ...kids.slice(last + 1).map((k) => barLine(k, list, opts, most, t, "row"))]
      : kids.map((k) => barLine(k, list, opts, most, t, "row"));
    el = h_flex().gap(n.gap).min_w(0).max_w_full().children(parts);
  }
  else if (n.k === "item" || n.k === "column") {
    // the part of the row that holds the code
    const k = (n.kids ?? []).find((k) => countScrolls(k) > 0);
    el = div().w_full().min_w(0).when(n.k === "item", (e) => e.px(6).pr(6 + ROW_SIDES - 12)).child(k ? barLine(k, list, opts, most, t, "column") : div());
  } else if (n.k === "text" && !n.w && !fills(n)) el = textEl(n.text, n, t).invisible(); // as wide as it is
  else el = div().h(16);
  if (n.k === "canvas" && n.row) {
    if (fills(n) && parent === "row") el = el.flex_1().flex_basis(0).min_w(0);
    else el = el.flex_none().w(n.pw ?? Math.round((n.w ?? 1) * 12));
  } else if (n.w) el = el.flex_none().w(n.w);
  else if (fills(n) && parent === "row") el = el.flex_1().flex_basis(0).min_w(0);
  return el;
}

// A canvas: its shapes painted in its own space (n.w × n.h units), drawn as wide as its place and
// as tall as its aspect makes it. A click goes to the top shape with a click under the pointer.
// `pan`: dragged to pan, the wheel zooms about the pointer, a double click fits; the view is
// kept per canvas (opts.views, a Map the host keeps, else here).
let canvasPress = null; // {form, id, x, y, view, moved, at}
let canvasDraw = null; // a line being drawn on a canvas (`draw`): {form, id, x, y, at, k, pts}
const DOUBLE_CLICK_MS = 350;
const SHAPES = new Set(["rect", "circle", "line", "path", "poly", "label", "picture"]);
const zoomOf = () => (Number(settings()?.zoom) > 0 ? Number(settings().zoom) : 1);

// `image … pan`: a box as wide as its place (or its width), the picture fitted in it; dragged it
// pans, the wheel zooms about the pointer (fit to 8×), a double click fits. The view is kept by
// id and path, so the next picture starts fitted; the picture never leaves the box's edges.
let imagePress = null;
// the room under a `row scrolls` for its bar (layout.rs SCROLL_BAR)
const SCROLL_BAR = 12;
// a `row scrolls` bar being dragged: {form, id, x, width}
let rowBarDrag = null;

// A `row scrolls`' children: at their widths, but one with a `flex` (a table) as wide as the room,
// within its `min-width` and `max-width`.
const flexes = (k) => (k.css?.flex ?? k.css?.["flex-grow"] ?? 0) > 0;
const sideKids = (n, els) => els.map((el, i) => (flexes(n.kids[i]) ? el : el.flex_none()));

// `row scrolls`: its children at their widths, panned sideways by Shift+wheel, a sideways swipe
// or its bar (dragged or clicked). A plain wheel is left to what is around it (the page, a list):
// a native sideways area takes it once nothing in it scrolls up and down (a board's column
// without overflow moved the board). Its pan, its room and its content's width kept per form.
function panRow(n, kids, opts, t) {
  const form = formOf(opts);
  const pans = form.rowPans ?? (form.rowPans = new Map());
  const st = pans.get(n.id) ?? { x: 0, room: 0, wide: 0 };
  pans.set(n.id, st);
  const most = Math.max(0, st.wide - st.room);
  if (st.x > most) st.x = most;
  const z = () => zoomOf();
  // holding lists (a board's columns): as tall as it is given, its children stretched down it so
  // each list has a height to show rows in (else they were centred, no rows drawn)
  const tall = elastic(n);
  let inner = h_flex().flex_none().gap(n.gap).ml(-st.x).children(kids);
  // (what flexes in it has this row's room to share; its `min-width` keeps it wider)
  if (n.kids?.some(flexes)) inner = inner.min_w("100%").max_w(Math.max(st.room, n.kids.reduce((a, k) => a + (k.w ?? k.css?.["min-width"] ?? 0), n.gap * (n.kids.length - 1))));
  inner = (tall ? inner.items_stretch() : inner.items_center())
    .on_size_change((size, cx) => {
      const w = size.width / z();
      if (Math.abs(w - st.wide) > 0.5) {
        st.wide = w;
        cx.notify();
      }
    });
  // (no room for the bar when its children fit, as bind.js placed them: `over` false)
  let el = h_flex().relative().w_full().min_w(0).overflow_hidden().when(n.over !== false, (e) => e.pb(SCROLL_BAR)).child(inner);
  el = (tall ? el.items_stretch().flex_1().min_h(0) : el.items_start())
    .on_size_change((size, cx) => {
      const w = size.width / z();
      if (Math.abs(w - st.room) > 0.5) {
        st.room = w;
        cx.notify();
      }
    })
    .on_scroll_wheel((e, cx) => {
      const m = e.modifiers ?? {};
      let dx = e.delta_lines ? e.delta_lines.x * 40 : Number(e.delta?.x) || 0;
      let dy = e.delta_lines ? e.delta_lines.y * 40 : Number(e.delta?.y) || 0;
      if (m.shift && !dx) [dx, dy] = [dy, 0];
      if (!(Math.abs(dx) > Math.abs(dy)) || most <= 0) return;
      const x = Math.max(0, Math.min(most, st.x - dx / z()));
      if (x === st.x) return;
      st.x = x;
      cx.stop_propagation();
      cx.notify();
    });
  if (most > 0) {
    const share = st.room / st.wide, thumb = Math.max(share * 100, 4), at = st.x / most;
    const go = (px, d, cx) => {
      st.x = Math.round(Math.max(0, Math.min(1, (px - d.x) / Math.max(1, d.width))) * most);
      cx.notify();
    };
    el = el.child(div().absolute().left(0).right(0).bottom(0).h(SCROLL_BAR).cursor_pointer()
      .on_mouse_down("left", (e, cx) => {
        if (!e.bounds) return;
        rowBarDrag = { form, id: n.id, x: e.bounds.x, width: e.bounds.width };
        go(e.position.x, rowBarDrag, cx);
        cx.stop_propagation();
      })
      .on_window_mouse_move((e, cx) => { if (rowBarDrag?.id === n.id && rowBarDrag.form === form && e.pressed_button === "left") go(e.position.x, rowBarDrag, cx); })
      .on_window_mouse_up("left", () => { if (rowBarDrag?.id === n.id) rowBarDrag = null; })
      .child(div().absolute().top(4).h(4).w_full().rounded(2).bg(alpha(t.foreground, "10")))
      .child(div().absolute().top(3).h(6).rounded(3).bg(alpha(t.foreground, "55")).left(`${at * (100 - thumb)}%`).w(`${thumb}%`)));
  }
  return el;
}

// A picture clicked, shown large: a dialog over Herdr's window (Escape or a press beside the
// picture closes it) with the glisk mod in it (main.js, `picture`), which draws it as
// `image … pan`. Any host of render.js opens the same one: the picture's path is under Herdr's
// own folder already, copied there by the host, from another machine too.
let openLarge = null;
function showLarge(n, opts, cx) {
  const id = openOverlay({ mod: opts.viewer ?? "glisk", kind: "dialog", frame: "none", width: 0.94, height: 0.92, props: { picture: opts.image ? opts.image(n.path) : n.path } });
  openLarge = id;
  const onClose = opts.onViewerClose;
  if (!onClose || !cx) return;
  cx.spawn(async (cx) => {
    try {
      for (;;) {
        await cx.sleep(30);
        if (openLarge !== id) return;
        if (shared("glisk:picture:closed") === id) {
          openLarge = null;
          onClose(cx);
          return;
        }
      }
    } catch (_) {}
  });
}
// A picture under Herdr's folder shown large, as a clicked one (opts: viewer, onViewerClose):
// for what draws its own pictures (a diff's).
export function showPicture(path, opts, cx) {
  showLarge({ path }, { viewer: opts?.viewer, onViewerClose: opts?.onViewerClose }, cx);
}
// The dialog's view of a picture `w` × `h` pixels big: fitted, with a press beside it given to
// `onBeside`.
export function pictureView(path, [w, h], opts) {
  return imagePanEl({ k: "image", id: "picture", path, pan: true, pixels: [w, h], css: { flex: 1, "min-width": 0 } }, opts, look(theme()), false);
}

function imagePanEl(n, opts, t, inRow) {
  const form = formOf(opts), boxW = form.canvasW;
  const views = opts.views ?? form.views;
  const path = opts.image ? opts.image(n.path) : n.path;
  const key = `${n.id}|${n.path}`;
  // `fill` in a column: as tall as the room left there (measured as drawn)
  const fillsHeight = !inRow && fills(n);
  const W = n.w ?? boxW.get(n.id) ?? 0, H = (fillsHeight && form.canvasH?.get(n.id)) || n.h || 240;
  // the picture's scale when fitted (`pixels W H`: of its own pixels, so 100% is known), and the
  // most it zooms: 8× its pixels (or 8× fitted)
  const fit = n.pixels && W > 0 ? Math.min(W / n.pixels[0], H / n.pixels[1]) : 1;
  const most = n.pixels ? Math.max(1, 8 / fit) : 8;
  const pct = (k) => (k <= 1.0001 ? 0 : Math.round(k * fit * 100));
  // the picture's size fitted (`pixels`: its own shape; else the box's), at a zoom: in the middle
  // along a side where it is smaller than the box, else from its offset, kept so it covers the
  // box (it never leaves the view)
  const pw0 = n.pixels && W > 0 ? n.pixels[0] * fit : W, ph0 = n.pixels && W > 0 ? n.pixels[1] * fit : H;
  const clampV = (v) => ({ ...v, x: pw0 * v.k <= W ? 0 : Math.max(0, Math.min(pw0 * v.k - W, v.x)), y: ph0 * v.k <= H ? 0 : Math.max(0, Math.min(ph0 * v.k - H, v.y)) });
  const leftOf = (v) => (pw0 * v.k < W ? (W - pw0 * v.k) / 2 : -v.x), topOf = (v) => (ph0 * v.k < H ? (H - ph0 * v.k) / 2 : -v.y);
  // zoomed to k about a point of the box: that point of the picture stays under it
  const about = (v, k, px, py) => clampV({ ...v, k, x: ((px - leftOf(v)) / v.k) * k - px, y: ((py - topOf(v)) / v.k) * k - py });
  let view = views.get(key) || { x: 0, y: 0, k: 1, z: 0 };
  // `zoom z`: when the state's value moves to one the host did not set (a "100%" button, 0 to
  // fit), the view zooms to it about the middle (`seen`: the value last drawn, so a frame drawn
  // before the widget is bound again keeps the host's own zoom)
  if (n.zoom && W > 0 && n.zoom.value !== view.seen) {
    const v = n.zoom.value;
    if (v !== view.z) {
      const k = v > 0 ? Math.max(1, Math.min(most, v / 100 / fit)) : 1;
      view = { ...about(view, k, W / 2, H / 2), z: v };
    }
    view = { ...view, seen: v };
    views.set(key, view);
  }
  // a new view: kept, and with `zoom` its state set to it (once the handler runs)
  const setView = (v, cx) => {
    const z = pct(v.k);
    views.set(key, { ...v, z, seen: views.get(key)?.seen ?? view.seen });
    if (n.zoom && z !== n.zoom.value) opts.onSet?.(n.zoom.state, z, cx);
  };
  let el = div().id(n.id).relative().when(fillsHeight, (e) => e.flex_1().min_h(n.h ?? 120)).when(!fillsHeight, (e) => e.h(H)).overflow_hidden().when(!opts.onBeside, (e) => e.rounded(4).bg(t.raised)).cursor_pointer()
    .when(n.w != null, (e) => e.flex_none().w(n.w)).when(n.w == null && inRow, (e) => e.flex_1().min_w(0)).when(n.w == null && !inRow, (e) => e.w_full())
    .on_size_change((size, cx) => {
      const w = size.width / zoomOf(), h = size.height / zoomOf();
      const tall = fillsHeight && Math.abs((form.canvasH?.get(n.id) ?? 0) - h) > 0.5;
      if (tall) (form.canvasH ??= new Map()).set(n.id, h);
      if (Math.abs((boxW.get(n.id) ?? 0) - w) > 0.5 || tall) {
        boxW.set(n.id, w);
        cx.notify();
      }
    });
  if (W > 0) el = el.child(image(path).absolute().left(leftOf(view)).top(topOf(view)).w(pw0 * view.k).h(ph0 * view.k));
  return el.on_mouse_down("left", (e, cx) => {
    if (opts.onBeside && e.local_position && W > 0) {
      const x = e.local_position.x / zoomOf() - leftOf(view), y = e.local_position.y / zoomOf() - topOf(view);
      if (x < 0 || y < 0 || x > pw0 * view.k || y > ph0 * view.k) return opts.onBeside(cx);
    }
    if (e.click_count === 2) {
      imagePress = null;
      // a double click fits; with `pixels`, from fitted it shows 100% about the pointer
      const k = n.pixels && view.k <= 1.0001 ? Math.max(1, Math.min(most, 1 / fit)) : 1;
      const z = zoomOf(), px = e.local_position ? e.local_position.x / z : W / 2, py = e.local_position ? e.local_position.y / z : H / 2;
      setView(k === 1 ? { k: 1, x: 0, y: 0 } : about(view, k, px, py), cx);
      return cx.notify();
    }
    imagePress = { form, id: n.id, x: e.position.x, y: e.position.y, view };
  }).on_window_mouse_move((e, cx) => {
    const p = imagePress;
    if (!p || p.id !== n.id || p.form !== form) return;
    if (!e.pressed_button) return (imagePress = null);
    const z = zoomOf();
    views.set(key, clampV({ ...p.view, x: p.view.x - (e.position.x - p.x) / z, y: p.view.y - (e.position.y - p.y) / z }));
    cx.notify();
  }).on_window_mouse_up("left", () => {
    if (imagePress?.id === n.id) imagePress = null;
  }).on_scroll_wheel((e, cx) => {
    if (!e.local_position || !(W > 0)) return;
    const z = zoomOf(), px = e.local_position.x / z, py = e.local_position.y / z;
    const step = e.delta_lines ? e.delta_lines.y * 0.15 : (e.delta?.y ?? 0) * 0.005;
    // the view now (a wheel turn after another, before the widget is bound again)
    const now = views.get(key) || view;
    const k = Math.max(1, Math.min(most, now.k * Math.exp(step)));
    // the point under the pointer stays there
    setView(about(now, k, px, py), cx);
    cx.notify();
  });
}

// A label in a row canvas or band: cut with "…" at the canvas's right edge; panned past its left
// edge while some of it would still show, it stays at that edge (a timeline's bar name stays
// readable instead of cut mid-letter), and goes once all of it would be out of view; a short
// one (under 4 letters) goes as soon as it would be cut
function rowLabel(k, x, y, bw, c) {
  const text = oneLine(k.text);
  const wide = lettersWidth(text, 11, false, false);
  // `center`: centred on x (a scale's day number over its column), else from x; it stays with
  // what it names when panned past the left edge, cut there (pinned to the edge, a bar's name
  // floated away from its bar), and is cut with "…" at the right edge
  const at = !!k.center ? x - wide / 2 : x;
  // (cut at the left to less than three letters: gone, a stray "2" of a date)
  if (at + wide <= (at < 0 ? 20 : 0) || at >= bw) return div();
  // a short one (a day number) that would be cut at the right edge goes: no "1" of an "11", and
  // no room for "…" in it either; a longer one ends in "…"
  if (at + wide > bw + 0.5 && [...text].length < 4) return div();
  // (at the right edge too: less than four letters before the "…" would show, it goes)
  if (at + wide > bw + 0.5 && lettersWidth([...text].slice(0, 4).join("") + "…", 11, false, false) > bw - at) return div();
  // cut at the left edge: a short one goes, a longer one keeps its end, after "…" (not "nder")
  if (at < -0.5) {
    if ([...text].length < 4) return div();
    let tail = [...text];
    while (tail.length && lettersWidth("…" + tail.join(""), 11, false, false) > at + wide) tail.shift();
    // (cut at both edges: "…e…" says nothing; it goes)
    if (tail.length < 4 || lettersWidth("…" + tail.join(""), 11, false, false) > bw + 0.5) return div();
    return div().absolute().left(0).top(y - 8).max_w(Math.max(11, bw)).whitespace_nowrap().truncate().text_size(11).text_color(c).child("…" + tail.join(""));
  }
  return div().absolute().left(at).top(y - 8).max_w(Math.max(11, bw - at)).whitespace_nowrap().truncate().text_size(11).text_color(c).child(text);
}

// Row `i`'s band of a canvas behind a list's rows (`y` from i to i + 1, stretched to the row's
// height `h`), inside the row's 6 px sides less its margins; strokes kept thin
// (`pan`: the list scrolls sideways, panned this many characters: a unit is a character, 7.2 px)
function behindBand(b, i, h, t, pan = null) {
  const W = b.w > 0 ? b.w : 1, bw = b.pw ?? 0;
  const ml = (typeof b.css?.["margin-left"] === "number" ? b.css["margin-left"] : 0) + 6;
  let el = div().absolute().top(0).left(ml).w(bw).h(h).overflow_hidden();
  if (!(bw > 0)) return el;
  const sx = pan == null ? bw / W : CHAR, sy = h, dx = pan == null ? 0 : pan * CHAR;
  const X = (x) => x * sx - dx, Y = (y) => (y - i) * sy;
  for (const k of (b.kids ?? []).filter((k) => SHAPES.has(k.k) && inBand(k, i))) {
    const c = shapeColour(k, t);
    if (k.k === "label") {
      // cut with "…" at the canvas's edge
      el = el.child(rowLabel(k, X(k.x), Y(k.y), bw, c));
      continue;
    }
    const p = shapePath(k, X, Y, 1, sx, sy);
    if (p) el = el.child(globalThis.window.paint_path(p.build(), c).absolute().top(0).left(0).size_full());
  }
  return el;
}

// A canvas behind a list's rows, from row `start` down (`y` counts rows, each row stretched to its
// height), inside the rows' 6 px sides less its margins; strokes kept thin
// (`pan`: the list scrolls sideways, panned this many characters: a unit is a character, 7.2 px)
function behindLayer(b, list, start, t, pan = null) {
  const W = b.w > 0 ? b.w : 1, bw = b.pw ?? 0;
  const ml = (typeof b.css?.["margin-left"] === "number" ? b.css["margin-left"] : 0) + 6;
  // gpui snaps each virtual list row to whole physical pixels (18 at 1.4x is 25 px, not 25.2):
  // snap the cumulative row tops the same way so behind-row arrows stay aligned at every zoom
  const z = zoomNow();
  const snap = (h) => (z !== 1 ? Math.round(h * z) / z : h);
  const tops = rowTops(list), n = tops.length - 1;
  const stops = new Array(n + 1);
  stops[0] = 0;
  for (let i = 0; i < n; i++) stops[i + 1] = stops[i] + snap(tops[i + 1] - tops[i]);
  const top0 = stops[start] ?? 0;
  let el = div().absolute().top(0).left(ml).w(bw).h(Math.max(0, (stops[n] ?? 0) - top0)).overflow_hidden();
  if (!(bw > 0) || n <= 0) return el;
  const sx = pan == null ? bw / W : CHAR, dx = pan == null ? 0 : pan * CHAR;
  const X = (x) => x * sx - dx;
  const Y = (y) => {
    const i = Math.max(0, Math.min(n - 1, Math.floor(y)));
    return stops[i] + (y - i) * (stops[i + 1] - stops[i]) - top0;
  };
  const rowh = snap(list.rowh || 18);
  for (const k of b.kids ?? []) {
    if (!SHAPES.has(k.k)) continue;
    const c = shapeColour(k, t);
    if (k.k === "label") {
      el = el.child(rowLabel(k, X(k.x), Y(k.y), bw, c));
      continue;
    }
    const p = shapePath(k, X, Y, 1, sx, rowh);
    if (p) el = el.child(globalThis.window.paint_path(p.build(), c).absolute().top(0).left(0).size_full());
  }
  return el;
}

// A canvas in a list's row: as tall as the row, as wide as laid out (`pw`, else 12 px a unit), its
// shapes stretched to it with strokes kept thin; no handlers (the row is clicked as a whole)
// Built Path cache for row canvases (e.g. JSON tree guide lines, git lanes): identical shape
// geometries reuse their built Path instead of invoking PathBuilder.build() hundreds of times/frame.
const rowPathCache = new Map();
function rowShapeKey(k, sx, sy, dx) {
  // (its behavioural words, as the shape's path depends on them)
  const f = `${k.hollow === true ? "h" : ""}${k.fixed === true ? "f" : ""}${k.arrow === true ? "a" : ""}${k.center === true ? "c" : ""}`;
  const st = k.stroke ?? "";
  if (k.k === "line") {
    const pts = k.points ? k.points.map((p) => `${p[0]},${p[1]}`).join(";") : `${k.x1},${k.y1},${k.x2},${k.y2}`;
    return `l|${sx}|${sy}|${dx}|${st}|${f}|${pts}`;
  }
  if (k.k === "rect") return `r|${sx}|${sy}|${dx}|${st}|${f}|${k.x},${k.y},${k.w},${k.h},${k.r ?? ""}`;
  if (k.k === "circle") return `c|${sx}|${sy}|${dx}|${st}|${f}|${k.x},${k.y},${k.r}`;
  if (k.k === "arc") return `a|${sx}|${sy}|${dx}|${st}|${f}|${k.x},${k.y},${k.r},${k.from},${k.to}`;
  return null;
}
function rowCanvasEl(n, opts, t) {
  const W = n.w > 0 ? n.w : 1, H = n.h > 0 ? n.h : 1;
  const bw = n.pw ?? Math.round(W * 12), bh = opts.rowH ?? 18;
  // in a list that scrolls sideways: a unit is a character (7.2 px), panned with its texts
  const sx = opts.sideways ? CHAR : bw / W, sy = bh / H, dx = opts.sideways ? (opts.pan ?? 0) * CHAR : 0;
  const X = (x) => x * sx - dx, Y = (y) => y * sy;
  let el = div().relative().flex_none().w(bw).h(bh).overflow_hidden();
  // (in a list that scrolls sideways: at the edge of what shows, `vw`, not of all it draws)
  const edge = opts.sideways && n.vw != null ? Math.min(bw, n.vw) : bw;
  for (const k of n.kids ?? []) {
    if (!SHAPES.has(k.k)) continue;
    const c = shapeColour(k, t);
    if (k.k === "label") {
      // cut with "…" at the canvas's edge
      el = el.child(rowLabel(k, X(k.x), Y(k.y), edge, c));
      continue;
    }
    const key = rowShapeKey(k, sx, sy, dx);
    let built = key ? rowPathCache.get(key) : undefined;
    if (built === undefined) {
      const p = shapePath(k, X, Y, 1, sx, sy);
      built = p ? p.build() : null;
      if (key) {
        if (rowPathCache.size >= 512) rowPathCache.clear();
        rowPathCache.set(key, built);
      }
    }
    if (built) el = el.child(globalThis.window.paint_path(built, c).absolute().top(0).left(0).size_full());
  }
  return el;
}

// A diff without a view of its own: what it compares, then the files it was given.
function diffFallback(n, t) {
  const files = Array.isArray(n.files) ? n.files : [];
  const what = n.range || (n.head ? `${n.base}..${n.head}` : `${n.base ?? ""} (working tree)`);
  const color = (s) => ({ A: t.ansi2, D: t.ansi1, R: t.ansi4, C: t.ansi4 })[s] ?? t.ansi3;
  const row = (f) => h_flex().gap(8).text_size(12).font_family(monoFont())
    .child(div().w(12).text_color(color(f.status)).child(String(f.status ?? "M")))
    .child(div().flex_1().min_w(0).truncate().child(f.old_path ? `${f.old_path} → ${f.path}` : String(f.path ?? "")))
    .child(div().text_color(t.muted).child(f.binary ? "binary" : `+${f.added ?? 0} −${f.removed ?? 0}`));
  return v_flex().gap(2).child(div().text_size(12).text_color(t.muted).child(`± ${what}`)).children(files.slice(0, 200).map(row));
}

// a canvas's paths as built, by its node (see canvasEl)
const canvasPaths = new WeakMap();
// A canvas as a view of its own (props: {n, opts}): its frames asked of itself, so building its
// paths over several frames draws it again, not the whole widget.
export class CanvasView extends View {
  init(props, cx) {
    this.p = props;
    this.cx = cx;
  }
  update(props) {
    this.p = props;
  }
  render() {
    const { n, opts } = this.p;
    n.later = (fn) => this.cx.timer.after(20, (cx) => { fn(); cx.notify(); });
    // (its frames are the widget's too, for `fps`)
    frameTimes.push(Date.now());
    // (canvasEl asks for frames while it has paths to build; none once built)
    return canvasEl(n, opts, look(theme()), false, this.cx);
  }
}
// whether a canvas is kept as a view of its own: over 300 shapes (each drawn path costs a frame
// time: 3,000 circles took 40 ms whenever the caption over them ticked)
export function ownCanvas(n) {
  return n.k === "canvas" && !n.row && (n.kids?.length ?? 0) > 300;
}

function canvasEl(n, opts, t, inRow, viewCx = null) {
  if (n.row) return rowCanvasEl(n, opts, t);
  const W = n.w > 0 ? n.w : 1, H = n.h > 0 ? n.h : 1;
  const form = formOf(opts), canvasW = form.canvasW;
  const views = opts.views ?? form.views;
  const dw = canvasW.get(n.id) ?? 0;
  // `fill`: as tall as the room left in its column (measured as drawn), the drawing fitted in it
  // and centred; else as tall as its aspect makes it
  const fillsHeight = !inRow && fills(n);
  const aspectH = dw ? Math.round((dw * H) / W) : 0;
  const boxH = fillsHeight ? form.canvasH?.get(n.id) ?? aspectH : aspectH;
  const s0 = fillsHeight && boxH > 0 ? Math.min(dw / W, boxH / H) : dw / W;
  const ox = fillsHeight ? (dw - W * s0) / 2 : 0, oy = fillsHeight ? (boxH - H * s0) / 2 : 0;
  // (`max N world`: N % of a unit a pixel; the fitted drawing is at s0 pixels a unit)
  const maxK = n.zoomMax > 0 ? Math.max(1, n.zoomWorld && s0 > 0 ? n.zoomMax / 100 / s0 : n.zoomMax / 100) : 40;
  let view = (n.pan && views.get(n.id)) || { x: 0, y: 0, k: 1 };
  // `zoom z`: when the state moves to a value the host did not set (a "fit" or "200%" button,
  // including `on z = 0` after panning while already at fit), the view updates and refreshes `view v`
  const seq = n.zoom ? (form.zoomResets?.get(n.zoom.state) ?? 0) : 0;
  let stateMoved = false;
  if (n.pan && n.zoom && dw > 0 && (n.zoom.value !== view.seen || seq !== (view.seq ?? 0))) {
    const v = n.zoom.value;
    const diff = v !== (view.z ?? 0) || (v === 0 && (Math.abs(view.x) > 0.01 || Math.abs(view.y) > 0.01 || Math.abs(view.k - 1) > 0.005));
    if (diff) {
      const k = v > 0 ? Math.max(1, Math.min(maxK, v / 100)) : 1;
      const cxu = view.x + W / view.k / 2, cyu = view.y + H / view.k / 2;
      view = v > 0 ? { x: cxu - W / k / 2, y: cyu - H / k / 2, k, z: v } : { x: 0, y: 0, k: 1, z: 0 };
      stateMoved = true;
    }
    view = { ...view, seen: v, seq };
    views.set(n.id, view);
  }
  const scheduleView = (v, cx, delay = 150) => {
    if (!n.view || !cx?.timer) return;
    const token = (form.viewTokens ??= new Map()).set(n.id, {}).get(n.id);
    cx.timer.after(delay, (cx) => {
      if (form.viewTokens.get(n.id) !== token) return;
      const ps = s0 * v.k, r = (x) => Math.round(x * 10) / 10;
      if (!(ps > 0)) return;
      opts.onSet?.(n.view.state, { x: r(v.x - ox / ps), y: r(v.y - oy / ps), w: r(dw / ps), h: r(boxH / ps), scale: Math.round(ps * 100) }, cx);
    });
  };
  const scheduleZoom = (z, cx, delay = 0) => {
    if (!n.zoom) return;
    if (delay <= 0 || !cx?.timer) {
      (form.zoomTokens ??= new Map()).set(n.id, {});
      if (z !== n.zoom.value) opts.onSet?.(n.zoom.state, z, cx);
      return;
    }
    const token = (form.zoomTokens ??= new Map()).set(n.id, {}).get(n.id);
    cx.timer.after(delay, (cx) => {
      if (form.zoomTokens.get(n.id) !== token) return;
      const curZ = views.get(n.id)?.z ?? z;
      if (curZ !== n.zoom.value) opts.onSet?.(n.zoom.state, curZ, cx);
    });
  };
  if (stateMoved) scheduleView(view, viewCx ?? opts.cx, 20);
  // a view the person made: kept, and its zoom put in the state (`zoom z`)
  const setView = (v, cx, zoomDelay = 0) => {
    const z = Math.abs(v.k - 1) < 0.005 ? 0 : Math.round(v.k * 100);
    views.set(n.id, { ...v, z, seen: views.get(n.id)?.seen ?? view.seen, seq: views.get(n.id)?.seq ?? view.seq });
    scheduleZoom(z, cx, zoomDelay);
    // the pointer, still where it was, is now over another point (a double click's fit, a
    // zoom, a pan): its `hover` states told so once the view rests, not at its next move (told
    // on each step, a wheel pan bound the widget again every 50 ms: 26 fps, not 37)
    if (n.point && pointIn.has(n.id) && cx?.timer) {
      const token = (form.pointTokens ??= new Map()).set(n.id, {}).get(n.id);
      cx.timer.after(120, (cx) => {
        const lp = pointLocal.get(n.id), v = views.get(n.id), ps = s0 * (v?.k ?? 0);
        if (form.pointTokens.get(n.id) !== token || !lp || !v || !pointIn.has(n.id) || !(ps > 0)) return;
        const zz = zoomOf();
        opts.onPoint?.(n.id, { x: (lp.x / zz - ox) / ps + v.x, y: (lp.y / zz - oy) / ps + v.y }, cx);
      });
    }
    // `view v`: the part in view, in the canvas's units, set once the view rests (each set binds
    // the widget again)
    scheduleView(v, cx, 150);
  };
  const s = s0 * view.k; // pixels per unit
  const X = (x) => (x - view.x) * s + ox, Y = (y) => (y - view.y) * s + oy;
  const shapes = (n.kids ?? []).filter((k) => SHAPES.has(k.k));
  // as wide as its place: the rest of a row, else its column's width
  let el = div().id(n.id).relative().when(inRow, (e) => e.flex_1().min_w(0)).when(!inRow, (e) => e.w_full())
    .when(fillsHeight && !viewCx, (e) => e.flex_1().min_h(Math.min(aspectH, 120))).when(fillsHeight && !!viewCx, (e) => e.size_full()).when(!fillsHeight, (e) => e.flex_none().h(aspectH)).overflow_hidden()
    .on_size_change((size, cx) => {
      const w = size.width / zoomOf(), h = size.height / zoomOf();
      let changed = Math.abs((canvasW.get(n.id) ?? 0) - w) > 0.5;
      if (changed) canvasW.set(n.id, w);
      if (fillsHeight && Math.abs((form.canvasH?.get(n.id) ?? 0) - h) > 0.5) {
        (form.canvasH ??= new Map()).set(n.id, h);
        changed = true;
      }
      if (changed) cx.notify();
    });
  if (dw > 0) {
    // shapes of one paint (colour, filled or stroked and how wide) go in one path: a canvas of
    // thousands draws as a few elements. Up to 300 shapes, a run of one paint is a path (the order
    // kept); over that, each paint is one path per frame's share, in the order of its first shape.
    // A shape out of the view is left out. The paths are kept while the view is the same (a
    // canvas bound again is new); a frame builds them for 20 ms at most, the next frames go on.
    const dh = boxH;
    const vkey = `${dw}|${dh}|${view.x}|${view.y}|${view.k}|${t.accent}`;
    let cache = canvasPaths.get(n);
    // over 300 shapes: built once a zoom, over the view and a view's width and height around it
    // (moved, not built again, while a pan stays in that), and kept across binds while the shapes
    // are the same (a pointer's hover or a caption's tick binds again: 3,000 circles built again
    // each time ran at 3 fps)
    const big = shapes.length > 300;
    let zooming = false;
    // a frame's building is what its drawing leaves of about 36 ms (drawing thousands of shapes
    // takes 30: with 10 of building on top, a frame went past the host's 50 ms and was cut off)
    const buildMs = Math.max(2, Math.min(10, 36 - (form.canvasDrawMs?.get(n.id) ?? 0)));
    const renderT0 = Date.now();
    if (big) {
      const zkey = `${dw}|${dh}|${view.k}|${ox}|${oy}|${t.accent}`;
      const lasts = (form.bigCanvas ??= new Map());
      let lastWhole = null;
      if (!cache) {
        const sig = shapesSig(shapes), last = lasts.get(n.id);
        lastWhole = last?.cache?.drawnS ? last.cache : last?.cache?.prev ?? null;
        cache = last && last.sig === sig ? last.cache : null;
        lasts.set(n.id, { sig, cache: null });
      }
      const near = cache && cache.zkey === zkey && Math.abs((view.x - cache.bx) * s) < dw * BIG_MARGIN * 0.9 && Math.abs((view.y - cache.by) * s) < dh * BIG_MARGIN * 0.9;
      // (zooming: the build there is kept, drawn scaled, and none is started until the zoom rests)
      zooming = !!cache && (form.zoomingUntil?.get(n.id) ?? 0) > Date.now() && !!(cache.drawnS || cache.prev?.drawnS);
      // (the last whole one kept, drawn as it was until this one is whole — even across grid
      // step changes at z = 200/500 — so rapid zoom frames never drop labels, pictures, or strokes)
      if (!near && !zooming) {
        const whole = cache?.drawnS ? cache : cache?.prev ?? lastWhole;
        cache = { zkey, bx: view.x, by: view.y, s, i: 0, parts: [], prev: whole ?? null };
      }
      canvasPaths.set(n, cache);
      lasts.get(n.id).cache = cache;
    } else if (!cache || cache.key !== vkey) canvasPaths.set(n, (cache = { key: vkey, i: 0, parts: [] }));
    // where a big canvas's paths are built: the view and BIG_MARGIN of a view around it (all of
    // it is handed to the host each frame: 3 × 3 views of 3,000 circles took 50 ms a frame, the
    // host's limit for a render)
    const PX = big ? (x) => (x - cache.bx) * s + ox + BIG_MARGIN * dw : X, PY = big ? (y) => (y - cache.by) * s + oy + BIG_MARGIN * dh : Y;
    const pw = big ? (1 + 2 * BIG_MARGIN) * dw : dw, ph = big ? (1 + 2 * BIG_MARGIN) * dh : dh;
    // up to 300 shapes: a path a shape, kept by the shape and the view across binds (a cat's
    // pupils following the pointer bind it again on each move: only they are built again; all
    // of them each time took 45 ms at 520 px and Herdr cut the frame off)
    let small = false;
    if (shapes.length <= 300 && !cache.done) {
      small = true;
      const memo = (form.shapeMemo ??= new Map());
      let m = memo.get(n.id);
      if (!m || m.vkey !== vkey) memo.set(n.id, (m = { vkey, paths: new Map() }));
      const next = new Map(), t0 = Date.now();
      cache.parts = [];
      let i = 0;
      for (; i < shapes.length; i++) {
        const k = shapes[i], c = shapeColour(k, t);
        if (k.k === "label" || k.k === "picture") {
          cache.parts.push({ label: k, c });
          continue;
        }
        const key = `${JSON.stringify(k)}|${c}`;
        let p = next.get(key) ?? m.paths.get(key);
        if (p === undefined) {
          // its time spent: what is built drawn now (in order), the rest on the next frames
          if (Date.now() - t0 > 12) break;
          const box = shapeBox(k, X, Y, s, dw, dh);
          const b = box === false ? null : shapePath(k, X, Y, s, s, s, null);
          p = b ? b.build() : null;
        }
        next.set(key, p);
        if (p) cache.parts.push({ path: p, c });
      }
      if (i >= shapes.length) {
        // (the kept paths of shapes no longer drawn are let go)
        m.paths = next;
        cache.done = true;
      } else for (const [key, p] of next) m.paths.set(key, p);
    }
    if (small) {
      cache.i = shapes.length;
      n.wantsMore = !cache.done;
      n.drawnAt = Date.now();
      if (n.wantsMore) {
        n.slow = true;
        canvasFrames(n);
      }
    } else if (cache.i < shapes.length && !zooming) {
      // the drawing order is kept: a shape joins the open path of its paint only when nothing
      // drawn after that path, nor anything in it, overlaps its box (boxes kept by 16 px cell),
      // so overlapping shapes never share a path (no holes) and a shape over another stays over it
      const paintOf = (k, c) => `${c}|${k.k === "line" || k.hollow === true ? `${k.stroke ?? 1.5}${k.fixed === true ? "px" : ""}` : "f"}`;
      // In `big` mode, `open` is closed at the end of each frame, so only filled shapes opened
      // in *this* frame can share a path and need overlap checks (stroked lines never hole each
      // other, and shapes from earlier frames are already closed). Keeping `grid` per-frame in
      // `big` mode avoids scanning thousands of closed shapes and 70+ full-span grid lines.
      const grid = big ? new Map() : (cache.grid ??= new Map());
      const cols = Math.ceil((pw + 2) / 16) + 1;
      const cells = (b) => {
        const out = [];
        const cx0 = Math.max(0, Math.floor(b[0] / 16)), cx1 = Math.min(cols - 1, Math.floor(b[2] / 16));
        const cy0 = Math.max(0, Math.floor(b[1] / 16)), cy1 = Math.max(cy0, Math.min(Math.ceil((ph + 2) / 16), Math.floor(b[3] / 16)));
        for (let y = cy0; y <= cy1; y++) for (let x = cx0; x <= cx1; x++) out.push(y * cols + x);
        return out;
      };
      const open = new Map();
      let i = cache.i;
      for (; i < shapes.length; i++) {
        if ((i & 7) === 7 && Date.now() - renderT0 > (big ? buildMs : 16)) break;
        const k = shapes[i];
        const c = shapeColour(k, t);
        const box = shapeBox(k, PX, PY, s, pw, ph);
        if (box === false) continue; // out of view
        const bb = box ?? [0, 0, pw, ph];
        const isLine = k.k === "line";
        const covered = big && (isLine || k.k === "label" || k.k === "picture") ? null : cells(bb);
        let at;
        if (k.k === "label" || k.k === "picture") {
          at = cache.parts.length;
          cache.parts.push({ label: k, c });
        } else {
          const key = paintOf(k, c);
          // the parts drawn that truly overlap it (boxes kept by cell)
          let last = -1;
          const over = big && !isLine ? new Set() : null;
          // (two circles: overlapping only when their centres are nearer than their radii, not
          // their boxes: fewer paths)
          const circ = k.k === "circle" && k.hollow !== true ? [PX(k.x), PY(k.y), k.r * s] : null;
          if (covered) for (const cell of covered) {
            for (const q of grid.get(cell) ?? []) {
              if (!(q[0] < bb[2] && q[2] > bb[0] && q[1] < bb[3] && q[3] > bb[1])) continue;
              if (circ && q[5] && Math.hypot(circ[0] - q[5][0], circ[1] - q[5][1]) >= circ[2] + q[5][2] + 1) continue;
              if (q[4] > last) last = q[4];
              if (over) over.add(q[4]);
            }
          }
          let g;
          if (big) {
            // over 300 shapes: the first path of its paint it overlaps nothing in (paths fill
            // even-odd: two overlapping shapes in one would leave a hole), the order between
            // paints let go: 3,000 circles of six colours as ~50 paths, not 170 (each path drawn
            // costs 0.2 ms a frame)
            const gs = open.get(key) ?? [];
            open.set(key, gs);
            g = isLine ? gs[0] : gs.find((x) => !over.has(x.at));
            if (!g) {
              // (in % of its box: drawn scaled while a zoom goes on, see pctPath)
              const hollow = isLine || k.hollow === true;
              g = { at: cache.parts.length, c, b: pctPath(hollow ? PathBuilder.stroke(strokeOf(k, s)) : PathBuilder.fill(), pw, ph) };
              cache.parts.push({ path: null, c });
              gs.push(g);
            }
          } else {
            g = open.get(key);
            if (!g || g.at <= last) {
              // the path it replaces is closed now
              if (g) cache.parts[g.at].path = g.b ? g.b.build() : null;
              g = { at: cache.parts.length, c, b: null };
              cache.parts.push({ path: null, c });
              open.set(key, g);
            }
          }
          const p = shapePath(k, PX, PY, s, s, s, g.b);
          if (p) g.b = p;
          at = g.at;
        }
        if (covered) {
          const entry = [bb[0], bb[1], bb[2], bb[3], at, big && k.k === "circle" && k.hollow !== true ? [PX(k.x), PY(k.y), k.r * s] : null];
          for (const cell of covered) {
            const l = grid.get(cell);
            if (l) l.push(entry);
            else grid.set(cell, [entry]);
          }
        }
      }
      // the paths opened this frame are closed: the next frame's shapes go after them
      for (const v of open.values()) for (const g of Array.isArray(v) ? v : [v]) cache.parts[g.at].path = g.b ? g.b.build() : null;
      cache.i = i;
    }
    if (!small && cache.i >= shapes.length && !cache.drawnS) {
      // (whole: how it was drawn, for while the next one is built)
      cache.drawnS = s;
      cache.drawnView = { ...view };
      cache.prev = null;
    }
    if (!small) {
      n.wantsMore = cache.i < shapes.length && !zooming;
      n.drawnAt = Date.now();
      if (n.wantsMore) {
        n.slow = true;
        canvasFrames(n);
      }
    }
    // what is drawn: this build, or while it is not whole the last whole one, as it was drawn
    const shown = big && cache.i < shapes.length && cache.prev?.drawnS ? cache.prev : cache;
    // (a big canvas's build drawn where the view is now: its box, the view and its margin at its scale,
    // moved and scaled; its labels and pictures at the view's own)
    const sv = big ? view : shown === cache ? view : shown.drawnView, ss = big ? s : shown === cache ? s : shown.drawnS;
    const SX = (x) => (x - sv.x) * ss + ox, SY = (y) => (y - sv.y) * ss + oy;
    const r = big ? s / (shown.s ?? s) : 1;
    const drawT0 = Date.now();
    for (const part of shown.parts) {
      if (part.path === null) continue;
      if (part.path) {
        const pe = globalThis.window.paint_path(part.path, part.c).absolute();
        el = el.child(big ? pe.left((shown.bx - view.x) * s - (ox + BIG_MARGIN * dw) * r + ox).top((shown.by - view.y) * s - (oy + BIG_MARGIN * dh) * r + oy).w((1 + 2 * BIG_MARGIN) * dw * r).h((1 + 2 * BIG_MARGIN) * dh * r) : pe.top(0).left(0).size_full());
        continue;
      }
      // a `fixed` label is 12 px whatever the zoom
      const k = part.label, size = !!k.fixed ? 12 : 12 * ss;
      if (k.k === "picture") {
        // `image p.file x y w h`: the picture fitted in its box
        const x = SX(k.x), y = SY(k.y), w = k.w * ss, h = k.h * ss;
        if (!(w > 0 && h > 0) || x > dw || y > dh || x + w < 0 || y + h < 0) continue;
        const path = opts.image ? opts.image(k.path) : k.path;
        el = el.child(div().absolute().left(x).top(y).w(w).h(h).child(image(path).w(w).h(h)));
        continue;
      }
      if (SY(k.y) - size > dh || SY(k.y) + size < 0) continue;
      // `center`: centred on x; else from x; cut with "…" at either canvas edge (never mid-letter)
      const lx = SX(k.x), ly = SY(k.y) - size * 0.65, txt = oneLine(k.text);
      const wide = lettersWidth(txt, size, false, false);
      const centered = !!k.center;
      const at = centered ? lx - wide / 2 : lx;
      if (at + wide <= 0 || at >= dw) continue;
      if (centered && at >= 0 && at + wide <= dw) {
        el = el.child(h_flex().absolute().left(lx - 400).w(800).top(ly).justify_center().text_size(size).whitespace_nowrap().text_color(part.c).child(txt));
      } else if (at < 0 && at + wide > dw) {
        el = el.child(div().absolute().left(0).top(ly).w(dw).when(centered, (e) => e.text_center()).whitespace_nowrap().truncate().text_size(size).text_color(part.c).child(txt));
      } else if (at < 0) {
        let tail = [...txt];
        while (tail.length && lettersWidth("…" + tail.join(""), size, false, false) > at + wide) tail.shift();
        if (tail.length < 3 || lettersWidth("…" + tail.join(""), size, false, false) > dw + 0.5) continue;
        el = el.child(div().absolute().left(0).top(ly).max_w(Math.max(size, dw)).whitespace_nowrap().truncate().text_size(size).text_color(part.c).child("…" + tail.join("")));
      } else {
        if (at + wide > dw + 0.5 && dw - at < size * 2) continue;
        el = el.child(div().absolute().left(at).top(ly).max_w(dw - at).whitespace_nowrap().truncate().text_size(size).text_color(part.c).child(txt));
      }
    }
    (form.canvasDrawMs ??= new Map()).set(n.id, Date.now() - drawT0);
    // the line being drawn (`draw`), in the accent
    const live = canvasDraw?.id === n.id && canvasDraw.form === form ? canvasDraw.pts : null;
    if (live?.length > 1) el = el.child(globalThis.window.paint_path(PathBuilder.stroke(Math.max(1, 2 * s0)).add_polygon(live.map((q) => [X(q.x), Y(q.y)]), false).build(), t.accent).absolute().top(0).left(0).size_full());
  }
  const point = (e) => {
    const z = zoomOf();
    return { x: (e.local_position.x / z - ox) / s + view.x, y: (e.local_position.y / z - oy) / s + view.y };
  };
  const clickable = shapes.some((k) => k.set?.length || k.send != null || k.run || k.expand);
  if (clickable) el = el.cursor_pointer();
  // `hover px = at.x, py = at.y`: where the pointer is, in the canvas's units (its view's)
  if (n.point && !inRow) el = pointing(el, n, opts, (e) => (s > 0 ? point(e) : null));
  el = el.on_mouse_down("left", (e, cx) => {
    if (!e.local_position || !(s > 0)) return;
    pointHold.set(n.id, Date.now() + POINT_HOLD);
    if (n.pan && e.click_count === 2) {
      // a double click fits: the shape click its first press made waiting is dropped
      setView({ x: 0, y: 0, k: 1 }, cx);
      form.shapeClick = null;
      canvasPress = null;
      return cx.notify();
    }
    // `draw`: a press starts a line (a drag draws, it does not pan)
    if (n.draws) {
      canvasDraw = { form, id: n.id, x: e.position.x, y: e.position.y, at: point(e), k: s * zoomOf(), pts: [point(e)] };
      return;
    }
    canvasPress = { form, id: n.id, x: e.position.x, y: e.position.y, view, moved: false, at: point(e) };
  })
    // the middle button pans a canvas with `pan`, one that draws too (its left button draws)
    .when(!!n.pan, (e) => e.on_mouse_down("middle", (ev) => {
      if (!ev.position || !(s > 0)) return;
      canvasPress = { form, id: n.id, x: ev.position.x, y: ev.position.y, view, moved: true, at: point(ev) };
    }).on_mouse_up("middle", () => {
      if (canvasPress?.id === n.id) canvasPress = null;
    }))
    .on_mouse_up("left", (_e, cx) => {
      pointHold.set(n.id, Date.now() + POINT_HOLD);
      const p = canvasPress;
      if (!p || p.id !== n.id || p.form !== form) return;
      canvasPress = null;
      if (p.moved) return;
      for (let i = shapes.length - 1; i >= 0; i--) {
        const k = shapes[i];
        if (!(k.set?.length || k.send != null || k.run || k.expand)) continue;
        if (hits(k, p.at.x, p.at.y, 4 / s)) {
          if (!n.pan) {
            click(k, opts, cx);
            return;
          }
          // with `pan` a double click fits, so a shape's click waits out the double-click time
          const token = {};
          form.shapeClick = token;
          cx.timer.after(DOUBLE_CLICK_MS, (cx) => {
            if (form.shapeClick !== token) return;
            form.shapeClick = null;
            click(k, opts, cx);
            cx.notify();
          });
          return;
        }
      }
    });
  let drawMove = null;
  if (n.draws) {
    // the line ends when the button is let go: the widget is bound with its points (`at`)
    const end = (cx) => {
      const d = canvasDraw;
      if (!d || d.id !== n.id || d.form !== form) return;
      canvasDraw = null;
      if (d.pts.length > 1) opts.onDraw?.(n.id, d.pts.map((q) => ({ x: Math.round(q.x * 10) / 10, y: Math.round(q.y * 10) / 10 })), cx);
      cx.notify();
    };
    // (one window move handler for the element: a second replaces the first, so with `pan` the
    // pan's handler calls this one first)
    drawMove = (e, cx) => {
      const d = canvasDraw;
      if (!d || d.id !== n.id || d.form !== form) return false;
      if (!e.pressed_button) {
        end(cx);
        return true;
      }
      const q = { x: d.at.x + (e.position.x - d.x) / d.k, y: d.at.y + (e.position.y - d.y) / d.k };
      const last = d.pts[d.pts.length - 1];
      // a point every 2 pixels or more
      if (Math.hypot(q.x - last.x, q.y - last.y) * d.k < 2) return true;
      d.pts.push(q);
      cx.notify();
      return true;
    };
    el = el.on_window_mouse_up("left", (_e, cx) => {
      if (canvasDraw?.id === n.id) pointHold.set(n.id, Date.now() + POINT_HOLD);
      end(cx);
    });
    if (!n.pan) el = el.on_window_mouse_move((e, cx) => {
      edgeMoves.get(n)?.(e, cx);
      drawMove(e, cx);
    });
  }
  if (n.pan) {
    el = el.on_window_mouse_move((e, cx) => {
      edgeMoves.get(n)?.(e, cx);
      if (drawMove?.(e, cx)) return;
      const p = canvasPress;
      if (!p || p.id !== n.id || p.form !== form) return;
      if (!e.pressed_button) {
        canvasPress = null;
        return;
      }
      const dx = e.position.x - p.x, dy = e.position.y - p.y;
      if (!p.moved && Math.hypot(dx, dy) < 4 * zoomOf()) return;
      p.moved = true;
      const ps = s0 * p.view.k * zoomOf();
      setView({ ...p.view, x: p.view.x - dx / ps, y: p.view.y - dy / ps }, cx);
      cx.notify();
    })
      .on_scroll_wheel((e, cx) => {
        pointHold.set(n.id, Date.now() + POINT_HOLD);
        if (!e.local_position || !(s > 0)) return;
        // Coalesce rapid wheel pan and Ctrl+wheel zoom ticks per frame (16 ms) so fast zoom bursts
        // combine into one view update instead of queueing dozens of binds and hitting QuickJS's
        // interrupt budget.
        const m = e.modifiers ?? {}, z0 = zoomOf();
        const pending = (form.wheelPending ??= new Map());
        let p = pending.get(n.id);
        if (!p) pending.set(n.id, (p = { dx: 0, dy: 0, step: 0, lx: 0, ly: 0, scheduled: false }));
        if (!(m.control || m.platform)) {
          let dx = (e.delta_lines ? e.delta_lines.x * 40 : Number(e.delta?.x) || 0) / z0;
          let dy = (e.delta_lines ? e.delta_lines.y * 40 : Number(e.delta?.y) || 0) / z0;
          if (m.shift && !dx) [dx, dy] = [dy, 0];
          p.dx += dx;
          p.dy += dy;
        } else {
          // a wheel's line zooms by 15 %, a trackpad's pixels smoothly; `zoom z max 800`: at most 8×
          p.step += e.delta_lines ? e.delta_lines.y * 0.15 : (e.delta?.y ?? 0) * 0.005;
          p.lx = e.local_position.x;
          p.ly = e.local_position.y;
        }
        cx.stop_propagation();
        if (p.scheduled) return;
        p.scheduled = true;
        const flush = (cx) => {
          const dx = p.dx, dy = p.dy, step = p.step, lx = p.lx, ly = p.ly;
          p.dx = p.dy = p.step = 0;
          p.scheduled = false;
          const cur = views.get(n.id) ?? view;
          let next = cur;
          const cs0 = s0 * cur.k;
          if ((dx || dy) && cs0 > 0) next = { ...next, x: next.x - dx / cs0, y: next.y - dy / cs0 };
          if (step && cs0 > 0) {
            const zz = zoomOf(), cs = s0 * next.k;
            const at = { x: (lx / zz - ox) / cs + next.x, y: (ly / zz - oy) / cs + next.y };
            const k = Math.max(1, Math.min(maxK, next.k * Math.exp(step)));
            const ns = s0 * k;
            next = { x: at.x - (lx / zz - ox) / ns, y: at.y - (ly / zz - oy) / ns, k };
          }
          if (Math.abs(next.x - cur.x) < 1e-4 && Math.abs(next.y - cur.y) < 1e-4 && Math.abs(next.k - cur.k) < 1e-4) return;
          // (`zoom z` set once the zoom rests, as `view v`: each set binds the widget again, 50 ms)
          setView(next, cx, 150);
          // zooming: a big canvas draws its paths as built, scaled, and builds them anew once the
          // zoom rests (each step built 3,000 shapes again: 11 fps)
          if (step && shapes.length > 300) {
            (form.zoomingUntil ??= new Map()).set(n.id, Date.now() + ZOOM_REST);
            cx.timer?.after(ZOOM_REST + 10, (cx) => cx.notify());
          }
          cx.notify();
        };
        if (cx.timer) cx.timer.after(16, flush);
        else flush(cx);
      });
  }
  return el;
}

// Fast O(N) fingerprint of a canvas's shapes (avoids JSON.stringify on 3,000 shapes per zoom tick).
function shapesSig(shapes) {
  let h = shapes.length | 0;
  const mix = (v) => { h = Math.imul(h ^ (v | 0), 0x01000193); };
  const mixStr = (s) => {
    if (!s) return;
    mix(s.length);
    for (let j = 0; j < s.length; j++) mix(s.charCodeAt(j));
  };
  for (let i = 0; i < shapes.length; i++) {
    const k = shapes[i];
    mixStr(k.k);
    if (k.x !== undefined) mix(Math.round(k.x * 16));
    if (k.y !== undefined) mix(Math.round(k.y * 16));
    if (k.r !== undefined) mix(Math.round(k.r * 16));
    if (k.w !== undefined) mix(Math.round(k.w * 16));
    if (k.h !== undefined) mix(Math.round(k.h * 16));
    if (k.x1 !== undefined) mix(Math.round(k.x1 * 16));
    if (k.y1 !== undefined) mix(Math.round(k.y1 * 16));
    if (k.x2 !== undefined) mix(Math.round(k.x2 * 16));
    if (k.y2 !== undefined) mix(Math.round(k.y2 * 16));
    if (k.stroke !== undefined) mix(Math.round(k.stroke * 16));
    if (k.text !== undefined) mixStr(String(k.text));
    if (k.path !== undefined) mixStr(String(k.path));
    if (k.css?.color !== undefined) mixStr(String(k.css.color));
    mix((k.hollow === true ? 1 : 0) | (k.fixed === true ? 2 : 0) | (k.arrow === true ? 4 : 0) | (k.center === true ? 8 : 0));
    if (k.points?.length) {
      mix(k.points.length);
      for (let j = 0; j < k.points.length; j++) {
        mix(Math.round(k.points[j][0] * 16));
        mix(Math.round(k.points[j][1] * 16));
      }
    }
  }
  return `${shapes.length}:${h >>> 0}`;
}

function shapeColour(k, t) {
  // `color=`: its own (a lane's)
  if (k.css?.color) return themeColour(k.css.color, t);
  return k.k === "label" ? t.foreground : t.accent;
}

// The shape as a path in pixels: filled, or stroked for a line and a `hollow` shape.
// `sx`, `sy`: a canvas in a list's row is stretched (its strokes `s`, 1: in pixels)
// `into`: a builder of the same paint to add the shape to (shapes drawn as one path)
// a stroke is never thinner than a pixel (a 1.5 unit grid line on a 4000 unit canvas fitted)
// `fixed`: the width in screen pixels whatever the zoom
const strokeOf = (k, s) => Math.max(1, (k.stroke ?? 1.5) * (k.fixed === true ? 1 : s));
// a big canvas's paths are built over its view and this much of a view each side
const BIG_MARGIN = 0.5;
// how long after a canvas's last wheel zoom step it is taken to rest
const ZOOM_REST = 150;
// A path builder whose points (pixels in a w × h box) are given as % of the box: the path drawn
// in a box of another size is scaled with it (gpui-shell resolves % against the element's box,
// an arc's radii against its size). Its strokes keep their width.
function pctPath(b, w, h) {
  // (written out with decimals, never as 1e-7 or 1e+21: the host reads those as no number, and
  // a deep zoom stopped drawing with "move_to coordinate must be a finite … percentage string")
  const pc = (v) => `${Number.isFinite(v) ? Math.max(-1e9, Math.min(1e9, v)).toFixed(4) : 0}%`;
  const fx = (v) => pc((v * 100) / w), fy = (v) => pc((v * 100) / h);
  const o = {
    move_to: (x, y) => ((b = b.move_to(fx(x), fy(y))), o),
    line_to: (x, y) => ((b = b.line_to(fx(x), fy(y))), o),
    curve_to: (x, y, cx, cy) => ((b = b.curve_to(fx(x), fy(y), fx(cx), fy(cy))), o),
    cubic_bezier_to: (x, y, ax, ay, bx, by) => ((b = b.cubic_bezier_to(fx(x), fy(y), fx(ax), fy(ay), fx(bx), fy(by))), o),
    arc_to: (rx, ry, rot, large, sweep, x, y) => ((b = b.arc_to(fx(rx), fy(ry), rot, large, sweep, fx(x), fy(y))), o),
    add_polygon: (pts, closed) => ((b = b.add_polygon(pts.map(([x, y]) => [fx(x), fy(y)]), closed)), o),
    close: () => ((b = b.close()), o),
    build: () => b.build(),
  };
  return o;
}

function shapePath(k, X, Y, s, sx = s, sy = s, into = null) {
  const hollow = k.k === "line" || k.hollow === true;
  const sw = strokeOf(k, s);
  const b = into ?? (hollow ? PathBuilder.stroke(sw) : PathBuilder.fill());
  switch (k.k) {
    case "rect": {
      const x = X(k.x), y = Y(k.y), w = k.w * sx, h = k.h * sy;
      if (!(w > 0 && h > 0)) return null;
      const r = Math.min((k.round ?? 0) * Math.min(sx, sy), w / 2, h / 2);
      if (!(r > 0)) return b.add_polygon([[x, y], [x + w, y], [x + w, y + h], [x, y + h]], true);
      return b.move_to(x + r, y).line_to(x + w - r, y).arc_to(r, r, 0, false, true, x + w, y + r).line_to(x + w, y + h - r).arc_to(r, r, 0, false, true, x + w - r, y + h)
        .line_to(x + r, y + h).arc_to(r, r, 0, false, true, x, y + h - r).line_to(x, y + r).arc_to(r, r, 0, false, true, x + r, y).close();
    }
    case "circle": {
      // round in a stretched canvas too (a row's: 12 px a unit across, the row's height down),
      // its radius in the across unit (a commit graph's dots)
      const x = X(k.x), y = Y(k.y), r = k.r * sx, q = r;
      if (!(r > 0 && q > 0)) return null;
      // (three arcs of a third: each command is handed to the host on every frame, and 3,000
      // circles of four quarter arcs took 30 ms a frame; two half arcs are ambiguous, and when
      // rounding made the radius a hair more than half the chord each took the flatter arc: a
      // zoomed circle drawn as a lens)
      const c = q * 0.8660254037844386;
      return b.move_to(x + r, y).arc_to(r, q, 0, false, true, x - r / 2, y + c).arc_to(r, q, 0, false, true, x - r / 2, y - c).arc_to(r, q, 0, false, true, x + r, y).close();
    }
    case "line": {
      // `line $points`: through the points
      const pts = k.points ? k.points.map(([x, y]) => [X(x), Y(y)]) : [[X(k.x1), Y(k.y1)], [X(k.x2), Y(k.y2)]];
      if (pts.length < 2) return null;
      let p = b.add_polygon(pts, false);
      // `arrow`: a head at the end, its two sides as long as 4 strokes (6 px at least)
      if (!!k.arrow) {
        const [x1, y1] = pts[pts.length - 2], [x2, y2] = pts[pts.length - 1];
        const a = Math.atan2(y2 - y1, x2 - x1), l = Math.max(6, sw * 4);
        p = p.move_to(x2 + l * Math.cos(a + 2.6), y2 + l * Math.sin(a + 2.6)).line_to(x2, y2).line_to(x2 + l * Math.cos(a - 2.6), y2 + l * Math.sin(a - 2.6));
      }
      return p;
    }
    case "poly":
      return (k.points ?? []).length > 1 ? b.add_polygon(k.points.map(([x, y]) => [X(x), Y(y)]), true) : null;
    case "path": {
      const d = k.d ?? [];
      if (!d.length) return null;
      let p = b;
      for (const c of d) {
        if (c[0] === "M") p = p.move_to(X(c[1]), Y(c[2]));
        else if (c[0] === "L") p = p.line_to(X(c[1]), Y(c[2]));
        else if (c[0] === "Q") p = p.curve_to(X(c[3]), Y(c[4]), X(c[1]), Y(c[2]));
        else if (c[0] === "C") p = p.cubic_bezier_to(X(c[5]), Y(c[6]), X(c[1]), Y(c[2]), X(c[3]), Y(c[4]));
        else if (c[0] === "Z") p = p.close();
      }
      return p;
    }
  }
  return null;
}

// A shape's box in pixels [x0, y0, x1, y1] (its stroke and a pixel around it), false when it is
// out of the view (dw × dh), null when it is not known (a path or polygon: drawn, the whole view)
function shapeBox(k, X, Y, s, dw, dh) {
  let b = null;
  if (k.k === "circle") b = [X(k.x - k.r), Y(k.y - k.r), X(k.x + k.r), Y(k.y + k.r)];
  else if (k.k === "rect" || k.k === "picture") b = [X(k.x), Y(k.y), X(k.x + k.w), Y(k.y + k.h)];
  else if (k.k === "line" && k.points) {
    if (!k.points.length) return false;
    const xs = k.points.map((q) => q[0]), ys = k.points.map((q) => q[1]);
    b = [X(Math.min(...xs)), Y(Math.min(...ys)), X(Math.max(...xs)), Y(Math.max(...ys))];
  } else if (k.k === "line") b = [X(Math.min(k.x1, k.x2)), Y(Math.min(k.y1, k.y2)), X(Math.max(k.x1, k.x2)), Y(Math.max(k.y1, k.y2))];
  else if (k.k === "label") {
    const size = !!k.fixed ? 12 : 12 * s, w = String(k.text ?? "").length * size * 0.7;
    const x0 = !!k.center ? X(k.x) - w / 2 : X(k.x);
    b = [x0, Y(k.y) - size, x0 + w, Y(k.y) + size];
  } else return null;
  const m = (k.stroke ?? 1.5) * s + 1;
  b = [b[0] - m, b[1] - m, b[2] + m, b[3] + m];
  return b[2] >= 0 && b[3] >= 0 && b[0] <= dw && b[1] <= dh ? b : false;
}

// Is (x, y), in the canvas's units, on the shape? `tol` units of slack for lines and edges.
function hits(k, x, y, tol) {
  const seg = (ax, ay, bx, by) => {
    const dx = bx - ax, dy = by - ay, l = dx * dx + dy * dy;
    const u = l > 0 ? Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / l)) : 0;
    return Math.hypot(x - ax - u * dx, y - ay - u * dy);
  };
  const inside = (pts) => {
    let on = false;
    for (let i = 0, j = pts.length - 1; i < pts.length; j = i++) {
      const [xi, yi] = pts[i], [xj, yj] = pts[j];
      if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) on = !on;
    }
    return on;
  };
  const near = (pts, closed) => pts.some((p, i) => (i + 1 < pts.length || closed) && seg(p[0], p[1], ...pts[(i + 1) % pts.length]) <= tol + (k.stroke ?? 1.5) / 2);
  switch (k.k) {
    case "rect":
    case "picture":
      return x >= k.x - tol && x <= k.x + k.w + tol && y >= k.y - tol && y <= k.y + k.h + tol;
    case "circle":
      return Math.hypot(x - k.x, y - k.y) <= k.r + tol;
    case "line":
      if (k.points) return near(k.points, false);
      return seg(k.x1, k.y1, k.x2, k.y2) <= tol + (k.stroke ?? 1.5) / 2;
    case "label":
      return x >= k.x - tol && x <= k.x + String(k.text ?? "").length * 7 + tol && y >= k.y - 8 - tol && y <= k.y + 8 + tol;
    case "poly": {
      const pts = k.points ?? [];
      return inside(pts) || near(pts, true);
    }
    case "path": {
      // the path flattened: curves by 12 steps
      const pts = [];
      let cur = [0, 0];
      for (const c of k.d ?? []) {
        if (c[0] === "M" || c[0] === "L") pts.push((cur = [c[1], c[2]]));
        else if (c[0] === "Q" || c[0] === "C") {
          const p0 = cur, ctl = c[0] === "Q" ? [[c[1], c[2]]] : [[c[1], c[2]], [c[3], c[4]]], end = c[0] === "Q" ? [c[3], c[4]] : [c[5], c[6]];
          for (let i = 1; i <= 12; i++) {
            const u = i / 12, v = 1 - u;
            if (ctl.length === 1) pts.push([v * v * p0[0] + 2 * v * u * ctl[0][0] + u * u * end[0], v * v * p0[1] + 2 * v * u * ctl[0][1] + u * u * end[1]]);
            else pts.push([v * v * v * p0[0] + 3 * v * v * u * ctl[0][0] + 3 * v * u * u * ctl[1][0] + u * u * u * end[0], v * v * v * p0[1] + 3 * v * v * u * ctl[0][1] + 3 * v * u * u * ctl[1][1] + u * u * u * end[1]]);
          }
          cur = end;
        }
      }
      return (!!!k.hollow && inside(pts)) || near(pts, false);
    }
  }
  return false;
}

function sideTrack(list, opts, most, t) {
  const pan = panOf(list, opts), k = panKey(list, opts);
  const share = Math.max(0, Math.min(1, 1 - most / list.scroll)), thumb = Math.max(share * 100, 4), at = Math.min(1, pan / Math.max(1, most));
  const go = (x, d, cx) => {
    setPan(list, opts, Math.round(Math.max(0, Math.min(1, (x - d.x) / Math.max(1, d.width))) * panMost(list, opts)), cx);
    cx.notify();
  };
  return div().relative().h(16).min_w(0).cursor_pointer()
    .on_size_change((size) => {
      const z = Number(settings()?.zoom) > 0 ? Number(settings().zoom) : 1;
      if (k) sideRoom.set(k, size.width / z);
      else formOf(opts).sideRoomById.set(list.id, size.width / z);
    })
    .on_mouse_down("left", (e, cx) => {
      if (!e.bounds) return;
      sideDrag = { form: formOf(opts), id: list.id, x: e.bounds.x, width: e.bounds.width };
      go(e.position.x, sideDrag, cx);
      cx.stop_propagation();
    })
    .on_window_mouse_move((e, cx) => { if (sideDrag?.id === list.id && sideDrag.form === formOf(opts) && e.pressed_button === "left") go(e.position.x, sideDrag, cx); })
    .on_window_mouse_up("left", () => { sideDrag = null; })
    .child(div().absolute().top(6).h(4).w_full().rounded(2).bg(alpha(t.foreground, "10")))
    .child(div().absolute().top(5).h(6).rounded(3).bg(alpha(t.foreground, "55")).left(`${at * (100 - thumb)}%`).w(`${thumb}%`));
}

// The characters a player's buttons are written with, and the icons drawn for them
const GLYPH_ICONS = { "▶": "play", "►": "play", "⏵": "play", "▶️": "play", "⏸": "pause", "❚❚": "pause", "⏸️": "pause", "||": "pause", "⏮": "prev", "⏮️": "prev", "⏪": "prev", "|◀": "prev", "⏭": "next", "⏭️": "next", "⏩": "next", "▶|": "next", "⇄": "shuffle", "🔀": "shuffle", "↻": "repeat", "🔁": "repeat", "⟳": "repeat" };
function iconPath(name, opts) {
  return opts.icon ? opts.icon(name) : `mods/glisk/icons/${name}.svg`;
}

// --- keys ----------------------------------------------------------------------------------

// A key as the widget's `keys` name it: a printed character as typed ("G", "]"); else gpui's
// name ("tab", "pageup") with ctrl-, alt-, shift- before it.
export function keyName(e) {
  const m = e.modifiers ?? {};
  if (m.platform || m.function) return null;
  const ch = e.key_char;
  if (ch && ch.length === 1 && ch !== " " && !m.control && !m.alt) return ch;
  let k = e.key === " " ? "space" : e.key;
  if (m.shift) k = `shift-${k}`;
  if (m.alt) k = `alt-${k}`;
  if (m.control) k = `ctrl-${k}`;
  return k;
}

function sideList(tree) {
  if (tree.k === "list") return tree.scroll ? tree : null;
  for (const k of tree.kids ?? []) {
    const l = sideList(k);
    if (l) return l;
  }
  return null;
}

// Tab and Shift+Tab: the text boxes and the lists whose rows are clicked, in the tree's order
// (not inside lists' rows). A list Tab reaches takes ↑↓ and Enter, ringed while it has them.
export function tabTo(tree, opts, inputs, dir, cx) {
  const stops = [];
  const walk = (n) => {
    if (n.k === "input") stops.push({ id: n.id, input: true });
    if (n.k === "list") {
      if (n.lazy ? n.clicked : (n.kids ?? []).some(clickable)) stops.push({ id: n.id, input: false });
      return;
    }
    (n.kids ?? []).forEach(walk);
  };
  if (tree) walk(tree);
  if (!stops.length) return false;
  const form = formOf(opts);
  const cur = stops.findIndex((s) => s.id === (inputs.focused ?? form.listFocus));
  const to = stops[cur < 0 ? (dir > 0 ? 0 : stops.length - 1) : (cur + dir + stops.length) % stops.length];
  if (to.input) {
    form.listFocus = null;
    // (after the key's handling: focused during it, the keyboard stayed where it was)
    cx.timer.after(1, (cx) => {
      inputs.get(to.id)?.input.focus();
      cx.notify();
    });
  } else {
    if (inputs.focused) inputs.get(inputs.focused)?.input.blur();
    form.listFocus = form.lastList = to.id;
  }
  cx.notify();
  return to;
}

function navLists(tree, opts) {
  const out = {};
  const last = formOf(opts).lastList;
  let clicked = null;
  const walk = (n) => {
    if (n.k === "list") for (const v of n.nav ?? []) out[v] ??= n;
    if (n.k === "list" && n.id === last) clicked = n;
    (n.kids ?? []).forEach(walk);
  };
  walk(tree);
  // the list last clicked, while it is shown, takes ↑↓ when its rows are clicked; it takes the
  // paging keys only from another list of clicked rows (a board's columns): a list whose rows are
  // not clicked (the diff beside its file tree) keeps them
  const rowsClicked = (l) => (l.lazy ? l.clicked : (l.kids ?? []).some(clickable));
  if (clicked) {
    if (!out.page || rowsClicked(out.page)) out.page = clicked;
    if (rowsClicked(clicked)) out.select = clicked;
  }
  return out;
}

// What a key does, if anything: true when it was taken. Full screen the widget has all keys:
// the declared keys, then the defaults (↑↓ j k move the select list's row and do its click
// without expand; PgUp PgDn Home End g G page the page list). Small form: only ↑↓, PgUp, PgDn,
// Home and End (the host passes the rest to its message line). Esc and Ctrl+F are the host's.
export function handleKey(tree, e, opts, cx, { full = false } = {}) {
  const name = keyName(e);
  if (!name || !tree) return false;
  // declared keys act wherever the widget has the keyboard; the lists' own keys too, with the
  // letters (j, k, g, G) and ←/→ only full screen
  const declared = (tree.keys ?? []).find((k) => k.key === name);
  if (declared) {
    click(declared, opts, cx);
    return true;
  }
  // then a diff's own keys (its files, pages, toggles): only its view is drawn again
  const diff = findDiff(tree);
  if (diff && opts.diffCtrl?.(diff.id)?.handleKey(name, e, { full })) return true;
  if (!full && !["up", "down", "pageup", "pagedown", "home", "end"].includes(name)) return false;
  const { select, page } = navLists(tree, opts);
  const step = { up: -1, down: 1, ...(full ? { k: -1, j: 1 } : {}) }[name];
  if (select && step) {
    // moving skips rows whose click does what the selected row's does (a folder row that opens
    // its first file), and rows that are not clicked
    const n = count(select);
    const at = selectedRow(select);
    const was = at >= 0 ? rowMove(select, at) : null;
    const same = (r) => was && JSON.stringify([r.set, r.run, r.send]) === JSON.stringify([was.set, was.run, was.send]);
    let next = at < 0 ? (step > 0 ? 0 : n - 1) : at + step;
    while (next >= 0 && next < n && (!clickable(rowMove(select, next)) || same(rowMove(select, next)))) next += step;
    if (next >= 0 && next < n && !opts.busy?.(rowKey(select, next))) {
      click({ ...rowMove(select, next), expand: false }, opts, cx);
      reveal(select, next, opts, cx);
    }
    return true;
  }
  // Home/End and PageUp/PageDown in a list with a selection that is also the list they page (no
  // list of rows not clicked beside it) move the selection, as ↑/↓ do: to the first or last row,
  // or a screen's rows on (a log's End selects its last line, not only scrolls)
  const jump = ["pageup", "pagedown", "home", "end", ...(full ? ["g", "G"] : [])];
  if (select && select === page && jump.includes(name)) {
    const n = count(select);
    if (!n) return true;
    const at = selectedRow(select);
    const h = opts.listHandle?.(select.id);
    const shown = h ? inView(select, h).shown : 10;
    const pg = Math.max(1, shown - 1);
    const dir = name === "home" || name === "g" || name === "pageup" ? -1 : 1;
    let next = name === "home" || name === "g" ? 0 : name === "end" || name === "G" ? n - 1 : Math.max(0, Math.min(n - 1, (at < 0 ? 0 : at) + dir * pg));
    // (a row not clicked is passed over, toward the way it went, then back)
    const ok = (i) => i >= 0 && i < n && clickable(rowMove(select, i));
    let i = next;
    while (i >= 0 && i < n && !ok(i)) i += name === "home" || name === "g" ? 1 : name === "end" || name === "G" ? -1 : dir;
    if (!ok(i)) for (i = next; i >= 0 && i < n && !ok(i); i -= dir);
    if (ok(i) && i !== at && !opts.busy?.(rowKey(select, i))) {
      click({ ...rowMove(select, i), expand: false }, opts, cx);
      reveal(select, i, opts, cx);
    }
    return true;
  }
  // ←/→ full screen: the first list that scrolls sideways moves 8 characters (diff-js)
  if (full && (name === "left" || name === "right")) {
    const side = sideList(tree);
    if (side) {
      setPan(side, opts, panOf(side, opts) + (name === "right" ? 8 : -8), cx);
      return true;
    }
  }
  const paging = ["pageup", "pagedown", "home", "end", ...(full ? ["g", "G"] : [])];
  if (page && paging.includes(name)) {
    const h = opts.listHandle?.(page.id);
    if (!h) return true;
    const rows = count(page);
    const { first, shown } = inView(page, h);
    if (name === "home" || name === "g") h.scroll_to_item(0, "top");
    else if (name === "end" || name === "G") {
      followEnds.set(h, true);
      followMoves.set(h, userMoves);
      toEnd(h);
    }
    else {
      // as diff-js pages: the middle row moves a page, kept in the middle ("top" only reveals)
      const pg = Math.max(1, shown - 3), mid = first + Math.floor(shown / 2);
      h.scroll_to_item(itemOf(page, Math.max(0, Math.min(rows - 1, name === "pageup" ? mid - pg : mid + pg))), "center");
    }
    return true;
  }
  return false;
}

// Herdr's virtual list takes at most 10,000 sizes: a list of more rows of their own heights is
// drawn as items of k rows (k = 1 otherwise, including when all sizes are equal). `itemOf`: the
// item a row is in.
const MAX_SIZES = 10000;
function uniformSize(sizes) {
  if (!Array.isArray(sizes) || !sizes.length) return 0;
  const h0 = sizes[0];
  for (let i = 1; i < sizes.length; i++) if (Math.abs(sizes[i] - h0) >= 0.5) return 0;
  return h0;
}
function groupOf(list, sizes) {
  const n = count(list);
  if (!Array.isArray(sizes) || n <= MAX_SIZES) return 1;
  return uniformSize(sizes) > 0 ? 1 : Math.ceil(n / MAX_SIZES);
}
function itemOf(list, i) {
  const sizes = list.sizes ?? (!list.lazy && list.kids?.some((r) => r.h) ? list.kids : null);
  return Math.floor(i / groupOf(list, sizes));
}

// Where each row of a list starts (and, last, where the list ends), kept per tree node.
const tops = new WeakMap();
// They are where gpui puts them, as its scroll offset counts: each item (a row, or k rows: see
// groupOf) in whole device pixels, 52 at 1.4x is 73 px, so 52.14 (summed over 10,000 rows of a
// log at 1.4x they were 1,400 px past their sum, and a click picked the row above).
function rowTops(list) {
  // sizes measured since (bind.js measures long lists over several frames) start them again
  const z = zoomNow();
  let t = tops.get(list);
  if (t && (t.version !== (list.version ?? 0) || t.z !== z)) t = null;
  if (!t) {
    const rowh = list.rowh || 18;
    const n = count(list);
    const sizes = list.sizes ? (list.measure && list.shownSizes) || list.sizes : null;
    const size = (i) => (sizes ? sizes[i] : list.lazy ? rowh : list.kids[i].h ?? rowh);
    const k = groupOf(list, sizes ?? (!list.lazy && list.kids?.some((r) => r.h) ? list.kids.map((r) => r.h ?? rowh) : null));
    const px = (v) => Math.round(v * z) / z;
    t = [];
    let top = 0;
    for (let j = 0; j < n; j += k) {
      let within = 0;
      for (let i = j; i < Math.min(n, j + k); i++) {
        t.push(top + (within > 0 ? px(within) : 0));
        within += size(i);
      }
      top += px(within);
    }
    t.push(top);
    t.version = list.version ?? 0;
    t.z = z;
    tops.set(list, t);
  }
  return t;
}

// The row at a y offset in a list.
function rowAt(list, y) {
  const t = rowTops(list);
  let lo = 0, hi = t.length - 2;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (t[mid] <= y) lo = mid;
    else hi = mid - 1;
  }
  return Math.max(0, lo);
}

// The first row on screen and how many fit, from the handle (before the first layout: 0, 10).
function inView(list, h) {
  const height = h.viewport_size().height, y = h.offset().y;
  if (!(height > 0)) return { first: 0, shown: 10 };
  const first = rowAt(list, y);
  return { first, shown: Math.max(1, rowAt(list, y + height - 1) - first) };
}

// Puts row i exactly at the top of the list. scroll_to_item(i, "top") moves a row to the nearer
// edge, so it is exact only for a row above the view: a row below is first brought just past
// the top (its later rows to the bottom edge), and on the next frame to the top. `later(fn)` runs
// fn after a frame (the host's timer); a row the list's end keeps lower shows the end.
function toTop(list, h, i, later, waited = false) {
  // a negative `at`: the last row, the list scrolled to its end
  if (i < 0) {
    // (now at its end: rows a refresh adds next keep it there, "N new lines ↓" clicked as a
    // line came in stopped one short and stayed)
    followEnds.set(h, true);
    followMoves.set(h, userMoves);
    toEnd(h);
    later?.(() => toEnd(h));
    return;
  }
  const t = rowTops(list), rows = count(list), vh = h.viewport_size().height;
  i = Math.max(0, Math.min(rows - 1, i));
  // a list not laid out yet (just made: side by side turned on) has no size: after a frame
  if (!(vh > 0)) return later && !waited ? later(() => toTop(list, h, i, later, true)) : h.scroll_to_item(itemOf(list, i), "top");
  if (t[i] <= h.offset().y + 0.5) return h.scroll_to_item(itemOf(list, i), "top");
  if (t[rows] - t[i] <= vh) return toEnd(h);
  // the first row that ends below where the view's bottom will be
  const below = Math.min(rows - 1, rowAt(list, t[i] + vh) + 1);
  h.scroll_to_item(itemOf(list, below), "top");
  if (later) later(() => h.scroll_to_item(itemOf(list, i), "top"));
}

// Keeps row i of a list on screen (only scrolls when it is not).
function reveal(list, i, opts, cx = null) {
  const h = opts.listHandle?.(list.id);
  if (!h) return;
  const t = rowTops(list), top = h.offset().y, height = h.viewport_size().height;
  if (!(t[i] < top || t[i + 1] > top + height)) return;
  // a row taller than the view: its top shown (centred, its own key went off screen), so its top
  // in view is left as it is; else centred, which puts its top above the view, and then its top
  // brought to the view's top (gpui's "top" brings a row below up only to its bottom)
  if (t[i + 1] - t[i] > height) {
    if (t[i] >= top && t[i] + 30 <= top + height) return;
    h.scroll_to_item(itemOf(list, i), "center");
    cx?.timer?.after(16, (cx) => { h.scroll_to_item(itemOf(list, i), "top"); cx.notify(); });
    return;
  }
  h.scroll_to_item(itemOf(list, i), "center");
}

// After each new tree: a list whose `at` changed scrolls that row to the top (`later(fn)`: run
// fn after the next frame, for the second step of toTop). `again`: after an
// action gave data or filled a part (another commit's diff), every `at` is applied anew, so the
// new rows start where `at` says even if it did not change. A periodic refresh is not that.
const atShown = new WeakMap();
// what a list's `at` names: the row's place, and its item where the binder keys items (a diff's
// next file, its rows a new slice, puts another row at the same place: it scrolls as a change)
const atMark = (n) => (n.at >= 0 && n.itemKey ? `${n.at}\u0000${n.itemKey(Math.trunc(n.at))}` : n.at);
// the selected row each list's view was last brought to
const selShown = new WeakMap();
const selAt = new WeakMap(); // a list's handle -> the place of the selected row it last showed
// `follow`: a list kept at its end. Before a new tree is drawn, a list that was at its end (or is
// new) and now has a different number of rows is scrolled to its new end; one the user scrolled
// up stays where it is.
const followed = new WeakMap(); // handle -> rows when last drawn

// The heights list rows of wrapped text were drawn at, by list and row key (kept by the host's form
// across binds): they take the place of the estimate, so rows neither gap nor clip.
const zoomNow = () => (Number(settings()?.zoom) > 0 ? Number(settings().zoom) : 1);
function drawnRows(opts, listId) {
  const f = formOf(opts);
  f.rowHeights ??= new Map();
  let m = f.rowHeights.get(listId);
  if (!m) f.rowHeights.set(listId, (m = new Map()));
  return m;
}
// The measured heights put in a list's `sizes` (its row tops follow). Each was measured for an
// estimate: a row whose estimate changed since (its text, the width) is measured again.
const estimates = new WeakMap(); // list -> its estimated sizes, before measured ones replace them
const estOf = (list) => {
  let e = estimates.get(list);
  if (!e) estimates.set(list, (e = list.sizes.slice()));
  return e;
};
const measuredFor = (list, drawn, i) => {
  const d = drawn.get(rowKey(list, i));
  return d && d[0] === estOf(list)[i] ? d[1] : null;
};
// Scrolled into the list and still (no wheel, key or drag since the last frame), a row above
// the view keeps its height until the person moves: it changing moved the rows in view (a chat
// scrolled up drifted down by itself as rows above were measured). At the list's end, the end
// keeps it.
function useDrawn(list, drawn, h) {
  // rows still being split (after a bind): their estimates are not final, and `sizes` is not
  // changed; but a row whose size is still the estimate it was drawn for is shown as drawn
  // (`shownSizes`): at 1.4x the rows above a chat scrolled up took their estimates again until
  // measuring ended, and the view hopped a few pixels and back as a message came
  if (list.measure) {
    const s = list.sizes.slice(), was = list.shownSizes;
    let ch = false;
    for (const [key, d] of drawn) {
      const i = d[2];
      if (i != null && i < s.length && d[0] === s[i] && d[1] !== s[i] && rowKey(list, i) === key) {
        s[i] = d[1];
        ch = true;
      }
    }
    list.shownSizes = ch ? s : null;
    if (ch !== !!was || (ch && s.some((v, i) => v !== was[i]))) list.version = (list.version ?? 0) + 1;
    return;
  }
  const ver = drawn._ver ?? 0, still = list._drawnMoves === userMoves;
  list._drawnMoves = userMoves;
  if (list._drawnVer === ver) return;
  const y = h?.offset?.().y ?? 0, view = h?.viewport_size?.().height ?? 0, all = h?.content_size?.().height ?? 0;
  const hold = still && y > 0 && !(list.follow && y + view >= all - 2);
  const top = hold ? rowAt(list, y) : 0;
  const est = estOf(list);
  let changed = false, held = false;
  for (const [key, d] of drawn) {
    const i = d[2];
    if (i != null && i < list.sizes.length && rowKey(list, i) === key && d[0] === est[i] && d[1] !== list.sizes[i]) {
      if (i < top) {
        held = true;
        continue;
      }
      list.sizes[i] = d[1];
      changed = true;
    }
  }
  // (one held is looked at again on the next frame)
  if (!held) list._drawnVer = ver;
  if (changed) list.version = (list.version ?? 0) + 1;
}
// An invisible layer over a list, as wide, drawing the rows near its view not yet measured (a
// few each frame) at their own height: each reports it. Row handlers are not allowed in the list.
function rowLayer(list, t, rowOpts, opts) {
  const drawn = drawnRows(opts, list.id);
  const h = opts.listHandle?.(list.id);
  const total = count(list);
  if (!total || list.measure) return null;
  const est = estOf(list);
  const y = h?.offset?.().y ?? 0, vh = h?.viewport_size?.().height || 600;
  const first = Math.max(0, rowAt(list, Math.max(0, y)) - 3), last = Math.min(total - 1, rowAt(list, y + vh) + 3);
  const want = [];
  for (let i = first; i <= last && want.length < 12; i++) if (measuredFor(list, drawn, i) == null) want.push(i);
  // a list kept at its end: its last rows too
  if (list.follow) for (let i = total - 1; i >= Math.max(0, total - 4) && want.length < 16; i--) if (measuredFor(list, drawn, i) == null && !want.includes(i)) want.push(i);
  if (!want.length) return null;
  return v_flex().id(`gm-rows-${list.id}`).absolute().top(0).left(0).w_full().invisible().children(want.map((i) => {
    const key = rowKey(list, i), r = rowOf(list, i);
    return div().id(`gm-row-${key}`).w_full().flex_none().child(node({ ...r, h: undefined }, t, { ...rowOpts, rowh: 0 }, "list"))
      .on_size_change((s, cx) => rowDrawn(list, i, key, est[i], s.height / zoomNow(), opts, cx));
  }));
}
function rowDrawn(list, i, key, est, h, opts, cx) {
  // (drawn as tall as its estimate is, in whole device pixels: the estimate, 52 at 1.4x drawn 73 px
  // is not 53: rows of one height stay so, and a long list is not drawn in items of several)
  const z = zoomNow();
  h = Math.abs(h * z - Math.round(est * z)) < 0.6 ? est : Math.ceil(h - 0.01);
  const drawn = drawnRows(opts, list.id), was = drawn.get(key);
  if (!(h > 0) || (was && was[0] === est && was[1] === h && was[2] === i)) return;
  if (globalThis.GLISK_ROWS_DEBUG) console.log(`glisk: DEBUG row ${key} estimated ${est} drawn ${h}`);
  drawn.set(key, [est, h, i]);
  drawn._ver = (drawn._ver ?? 0) + 1;
  // a followed list at its end stays there as its rows take their drawn heights
  const hd = opts.listHandle?.(list.id);
  // (at its end as noted with no wheel, key or drag since: rows shown by a fast wheel and
  // measured before its end was noted again pulled it back)
  const noted = hd ? followMoves.get(hd) : undefined;
  const end = list.follow && hd && followEnds.get(hd) !== false && (noted === undefined || noted === userMoves), moved = userMoves;
  // (at once, so the frame drawn with the new height is at the end already, and again once laid out)
  if (end) toEnd(hd);
  cx.notify?.();
  cx.timer?.after(16, (cx) => { if (end && moved === userMoves) toEnd(hd); cx.notify(); });
}
const followEnds = new WeakMap(); // handle -> whether it was at its end when last seen
const heldAt = new WeakMap(); // handle -> its offset at the pointer's last move
const dragMoved = new WeakSet(); // handles moved by a drag of their bar not yet let go
const BAR_STRIP = 14; // the width at a list's right edge its scroll bar takes a press in
// the wheel turned or a key pressed: a followed list's scroll to its end planned before is
// dropped (it would pull back a list just scrolled up)
export let userMoves = 0;
const followMoves = new WeakMap(); // handle -> userMoves when its end was noted
export function userMoved() {
  userMoves++;
  // a scroll to the end asked for and not yet taken (it is taken at the list's next layout, after
  // this wheel step had moved it: a burst of the wheel while a reply grew was undone): dropped,
  // by asking for an item past the last, which leaves the list where it is
  for (const h of endsAsked) try { h.scroll_to_item(2 ** 31 - 1); } catch {}
  endsAsked.clear();
}
// A followed list scrolled to its end (at its next layout)
export function toEnd(h) {
  h.scroll_to_bottom();
  endsAsked.add(h);
}
const endsAsked = new Set();

// Notes for each followed list whether it is at its end now (after a draw, a scroll, a key), so a
// change of its room keeps one that was at its end there.
export function noteFollowEnds(tree, opts) {
  const walk = (n) => {
    if (n.k === "list" && n.follow) {
      const h = opts.listHandle?.(n.id);
      if (h) {
        const y = h.offset?.().y ?? 0, view = h.viewport_size?.().height ?? 0, all = h.content_size?.().height ?? 0;
        followEnds.set(h, all <= view + 2 || y + view >= all - 2);
        followMoves.set(h, userMoves);
      }
    }
    (n.kids ?? []).forEach(walk);
  };
  if (tree) walk(tree);
}
function follow(n, h, later) {
  const rows = count(n), was = followed.get(h);
  followed.set(h, rows);
  // at its end when last seen (and not moved by the wheel or a key since): kept there whatever
  // changed, a row added or the last one grown (a reply being written), its room smaller (a
  // button shown under it); else as it is now
  let atEnd = true;
  if (was !== undefined) {
    const seen = followEnds.get(h);
    if (seen !== undefined && followMoves.get(h) === userMoves) atEnd = seen;
    // a key or the wheel since, and no row added: where it took the list stands (Home in a log
    // selects its first line: the view goes there, not back to the end)
    else if (was === rows) atEnd = false;
    else {
      const y = h.offset?.().y ?? 0, view = h.viewport_size?.().height ?? 0, all = h.content_size?.().height ?? 0;
      atEnd = y + view >= all - 2;
    }
  }
  if (!atEnd) return;
  toEnd(h);
  // and once the new rows are laid out (unless the person scrolled meanwhile: a refresh landing
  // as the wheel turned pulled the list back to its end)
  const moved = userMoves;
  later?.(() => { if (moved === userMoves) toEnd(h); });
}

// The lists with `end s` whose "at its end" differs from their state, and those with `ev.first`
// / `ev.last` whose rows in view differ from theirs: [{state, value}] to set (the host sets them
// after drawing and after a scroll).
export function listEnds(tree, opts) {
  const out = [];
  const walk = (n) => {
    if (n.k === "list" && n.end) {
      const h = opts.listHandle?.(n.id);
      if (h) {
        const y = h.offset?.().y ?? 0, view = h.viewport_size?.().height ?? 0, all = h.content_size?.().height ?? 0;
        const at = all <= view + 2 || y + view >= all - 2;
        if (at !== n.end.on) out.push({ state: n.end.state, value: at });
      }
    }
    if (n.k === "list" && n.seen) {
      const h = opts.listHandle?.(n.id), rows = count(n);
      const view = h?.viewport_size?.().height ?? 0;
      if (h && rows > 0 && view > 0) {
        // (a row counts once more than a pixel of it shows)
        const t = rowTops(n), y = h.offset?.().y ?? 0;
        let first = 0;
        while (first < rows - 1 && t[first + 1] <= y + 1) first++;
        let last = first;
        while (last < rows - 1 && t[last + 1] < y + view - 1) last++;
        for (const [f, v] of [["first", first], ["last", last]]) {
          const s = n.seen[f];
          if (s && s.value !== v) out.push({ state: s.state, value: v });
        }
      }
    }
    (n.kids ?? []).forEach(walk);
  };
  if (tree) walk(tree);
  return out;
}

// The followed lists (`follow`) that are at their end now: their handles. A host that changes
// row heights afterwards (rows measured over the next frames) scrolls these to their end again,
// so the list ends at its last row as drawn, not as estimated.
export function followedAtEnd(tree, opts) {
  const out = [];
  const walk = (n) => {
    if (n.k === "list" && n.follow) {
      const h = opts.listHandle?.(n.id);
      if (h) {
        const y = h.offset?.().y ?? 0, view = h.viewport_size?.().height ?? 0, all = h.content_size?.().height ?? 0;
        if (y + view >= all - 2) out.push(h);
      }
    }
    (n.kids ?? []).forEach(walk);
  };
  if (tree) walk(tree);
  return out;
}

// A canvas whose paths took more than a frame's time asks for frames until they are all built
// (any host: `later(fn)` runs fn on a later frame and draws again); started again by the canvas
// when a pan or zoom has new paths to build.
function canvasFrames(n) {
  if (n.looping || !n.later) return;
  n.looping = true;
  const t0 = Date.now();
  const step = () => {
    // stops when built, or when this node is no longer drawn (a new tree replaced it)
    if ((n.wantsMore || n.drawnAt === undefined) && Date.now() - (n.drawnAt ?? t0) < 1000) n.later(step);
    else n.looping = false;
  };
  n.later(step);
}

export function syncLists(tree, opts, { again = false, later } = {}) {
  // (the lists with `pan p`, for a pan moved by another list sharing it)
  const panLists = (formOf(opts).panLists = []);
  const walk = (n) => {
    if (n.k === "list" && n.scroll && n.panState) panLists.push(n);
    // a `from` that changed (a gantt switched to weeks) moves the shared pan before anything is
    // drawn: a list above it (the header) drew the old pan until the person panned
    if (n.k === "list" && n.scroll && n.scrollFrom !== undefined) panOf(n, opts);
    // `scroll … pan p` where the pan is not what p says (opened at `from`): p set to it
    if (n.k === "list" && n.panState && later) {
      const at = Math.round(panOf(n, opts));
      if (at !== n.panState.value) later((cx) => cx && opts.onSet?.(n.panState.state, at, cx));
    }
    if (n.k === "canvas" && later) {
      if (!ownCanvas(n)) n.later = later;
      canvasFrames(n);
    }
    if (n.k === "list" && n.follow) {
      const h = opts.listHandle?.(n.id);
      if (h) follow(n, h, later);
    }
    // a list whose selected row changed (a declared key, End, a click elsewhere): that row is
    // brought into view (only if out of it)
    // (a followed list or one with `at` too: Home in a log; not when its `at` moved it now)
    if (n.k === "list") {
      const h = opts.listHandle?.(n.id);
      const i = h ? selectedRow(n) : -1;
      const atMoves = n.at != null && (again || atShown.get(h) !== atMark(n));
      // (by the row's key: rows opened above it move its place, not the selection)
      const key = i < 0 ? null : n.itemKey ? n.itemKey(i) : rowKey(n, i);
      // (and its place: an item that reads a pan state, a gantt's label position, is new on each
      // pan, and the list went back to its selected row at the top)
      const was = h ? selShown.get(h) : undefined;
      const moved = h && i >= 0 && was !== key && !(was != null && selAt.get(h) === i);
      if (h && i >= 0) selShown.set(h, key), selAt.set(h, i);
      if (h && atMoves) selShown.set(h, key);
      // (not a row just clicked in this list: it was in view, and a panel the click opened under a
      // list kept at its end moved a row clicked high above the view; centred again, the list
      // left its end)
      else if (moved && !(formOf(opts).lastPress?.list === n.id && Date.now() - (formOf(opts).lastPress?.at ?? 0) < 1000)) {
        if (later) later((cx) => reveal(n, i, opts, cx));
        else reveal(n, i, opts);
      }
    }
    if (n.k === "list" && n.at != null) {
      const h = opts.listHandle?.(n.id);
      // (a followed list starts at its end: its `at` is used once it changes, "New messages")
      if (h && n.follow && !atShown.has(h)) atShown.set(h, atMark(n));
      if (h && (again || atShown.get(h) !== atMark(n))) {
        const shown = atShown.has(h);
        atShown.set(h, atMark(n));
        toTop(n, h, n.at, later);
        // and pans back to its start (`scroll … from X`, else 0): a diff's next file shows its
        // first column, not the one the last file was panned to (not a list shown now for the
        // first time: side by side turned on keeps the pan the lists share)
        if (n.scroll && shown) {
          forgetPan(n, opts);
          if (n.panState && later) {
            const at = Math.round(panOf(n, opts));
            if (at !== n.panState.value) later((cx) => cx && opts.onSet?.(n.panState.state, at, cx));
          }
        }
      }
    }
    (n.kids ?? []).forEach(walk);
  };
  if (tree) walk(tree);
}
