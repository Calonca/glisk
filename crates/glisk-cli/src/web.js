// The web target in the page: a shown tree (from rt.js) as the markup src/html.rs `body` makes,
// so a page binds and draws again without the program. Put into the page by `glisk html` with
// rt.js; the tests check it gives what html.rs gives.


function esc(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
}

// The part of a canvas behind a list's rows in row `i`'s band (as html.rs behind_band)
function behindBand(b, i, icons) {
  const w = px(b.w ?? 0);
  const ml = (typeof b.css?.["margin-left"] === "number" ? b.css["margin-left"] : 0) + 6, mr = (typeof b.css?.["margin-right"] === "number" ? b.css["margin-right"] : 0) + 6;
  return `<svg class="bh" viewBox="0 ${i} ${w} 1" preserveAspectRatio="none" style="--ml:${px(ml)}px;--mr:${px(mr)}px;--cw:${w}">${(b.kids ?? []).filter((k) => inBand(k, i)).map((k) => node(k, icons)).join("")}</svg>`;
}

// A run of a text (as html.rs run_html): a code tone in its colour; `md` marks as their elements,
// a link as `a.lk` with its click
function runHtml(r) {
  let h = esc(r.text);
  if (r.tone) h = `<span class="y-${r.tone}">${h}</span>`;
  for (const [on, tag] of [[r.mono, "code"], [r.b, "b"], [r.i, "i"], [r.s, "s"], [r.mark, "mark"]]) if (on) h = `<${tag}>${h}</${tag}>`;
  if (r.link != null) h = `<a class="lk" data-link="${esc(r.link)}"${clickAttrs(r)}>${h}</a>`;
  return h;
}

// The page's classes for what its inline style does not say (as html.rs `classes`): a meaning
// colour's chip background and bar fill, `fill`, `clip`, fixed-width letters, the behavioural words.
function classes(n, tone) {
  const c = n.css ?? {};
  const fills = ((typeof c.flex === "number" ? c.flex : c["flex-grow"]) ?? 0) > 0 && c["min-width"] === 0;
  let out = tone ? ({ good: " good", bad: " bad", warn: " warn", accent: " acc", muted: " m" }[c.color] ?? "") : "";
  for (const [on, cls] of [[c["font-size"] === 24, " huge"], [fills, " fl"], [c["text-overflow"] != null, " cl"], [c["font-family"] === "mono", " mo"], [n.hollow, " ho"], [n.scrolls, " sc"], [n.rail, " rl"], [n.fixed, " fx"], [n.center, " ce"], [n.primary, " pr"]]) if (on) out += cls;
  return out;
}
const px = (n) => fmtNum(n);

function clickAttrs(n) {
  let a = "";
  if (n.set?.length) a += ` data-set="${esc(jsonOf(n.set.map((s) => ({ state: s.state, value: s.value }))))}"`;
  if (n.send != null) a += ` data-send="${esc(n.send)}"`;
  if (n.run) a += ` data-run="${esc(jsonOf({ action: n.run.action, args: n.run.args }))}"`;
  if (n.expand) a += ' data-expand=""';
  if (n.copy != null) a += ` data-copy="${esc(n.copy)}"`;
  return a;
}

const style = (s) => (s ? ` style="${s}"` : "");

function imageSize(w, h) {
  if (w != null && h != null) return [w, h];
  if (w != null) return [w, Math.round(w * 0.75)];
  if (h != null) return [Math.round((h * 4) / 3), h];
  return [120, 90];
}

// the markup each row node made, kept while rt.js reuses the node
const rowHtml = new WeakMap();

// A node's CSS attributes as a `style` (as html.rs `css_style`).
function cssStyle(n) {
  const c = n.css ?? {};
  let st = "";
  const colour = (v) => {
    // a shape's own colour, written out
    if (/^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/.test(v)) return v;
    const sp = v.indexOf(" ");
    const [name, strength] = sp < 0 ? [v, null] : [v.slice(0, sp), v.slice(sp + 1)];
    const vr = name === "transparent" ? "transparent" : `var(--g-${name})`;
    return strength != null && name !== "transparent" ? `color-mix(in srgb,${vr} ${strength},transparent)` : vr;
  };
  // a text on a solid meaning colour is drawn in the page's background colour, to be read (after the
  // attributes, as html.rs)
  const onSolid = n.k === "text" && c.color == null && ["accent", "good", "bad", "warn", "blue", "purple", "cyan", "fg"].includes(c["background-color"]);
  // a control's own padding (the page's style) and fixed height, which CSS padding and border add to
  const own = { button: [[3, 10, 3, 10], 24], chip: [[0, 8, 0, 8], 20], bar: [[0, 0, 0, 0], 8], dot: [[0, 0, 0, 0], 8] }[n.k];
  for (const k of Object.keys(c).sort()) {
    if (own && k.startsWith("padding")) continue;
    // the page's class (`mo`) gives the fixed-width font; sans is its own
    if (k === "font-family") continue;
    const v = c[k];
    let val;
    if ((k === "color" || k === "background-color" || k === "border-color") && typeof v === "string") val = colour(v);
    else if (["opacity", "flex", "flex-grow", "flex-shrink", "font-weight", "line-height"].includes(k) && typeof v === "number") val = px(v);
    else if (typeof v === "number") val = `${px(v)}px`;
    else if (typeof v === "string") val = v;
    else continue;
    st += `${k}:${val};`;
    if (k === "width") st += "flex:none;";
  }
  if (onSolid) st += "color:var(--glisk-bg,light-dark(#ffffff,#16181d));";
  if (own) {
    const num = (k) => (typeof c[k] === "number" ? c[k] : undefined);
    // CSS padding replaces the control's own on the sides given (as html.rs)
    const p = (side, base) => num(`padding-${side}`) ?? num("padding") ?? base;
    if (Object.keys(c).some((k) => k.startsWith("padding"))) st += `padding:${px(p("top", own[0][0]))}px ${px(p("right", own[0][1]))}px ${px(p("bottom", own[0][2]))}px ${px(p("left", own[0][3]))}px;`;
    const [, inner] = insets(n);
    if (n.h == null && inner.t + inner.b > 0) st += `height:${px(own[1] + inner.t + inner.b)}px;`;
    if (n.k === "dot" && inner.l + inner.r > 0) st += `width:${px(8 + inner.l + inner.r)}px;`;
  }
  const bordered = Object.keys(c).some((k) => k.startsWith("border-") && k.endsWith("width"));
  if (bordered && c["border-style"] == null) st += "border-style:solid;";
  if (bordered && c["border-color"] == null) st += "border-color:var(--g-border);";
  if (n.h != null && ["text", "bar", "button", "toggle", "chip", "dot", "row", "column", "stack"].includes(n.k)) st += `height:${px(n.h)}px;`;
  if (n.w != null && ["button", "toggle", "chip"].includes(n.k)) st += `width:${px(n.w)}px;flex:none;`;
  return st;
}
// puts `style` into the tag that carries data-id="id" (as html.rs `put_style`)
function putStyle(o, id, style) {
  const key = `data-id="${id}"`;
  const p = o.indexOf(key);
  if (p < 0) return o;
  const start = o.lastIndexOf("<", p);
  const endAt = o.indexOf(">", p);
  const end = endAt < 0 ? o.length : endAt;
  const sp = o.slice(start, end).indexOf(' style="');
  if (sp >= 0) return o.slice(0, start + sp + 8) + style + o.slice(start + sp + 8);
  return o.slice(0, p + key.length) + ` style="${style}"` + o.slice(p + key.length);
}

function node(n, icons) {
  const o = nodeHtml(n, icons);
  const st = cssStyle(n);
  return st ? putStyle(o, esc(n.id), st) : o;
}

function nodeHtml(n, icons) {
  const id = esc(n.id);
  // a row's, column's or stack's colour is its tint's, in its style
  const cls = classes(n, !(n.k === "row" || n.k === "column" || n.k === "stack"));
  const fills = cls.includes(" fl");
  const ws = n.w != null ? `width:${px(n.w)}px;flex:none;` : "";
  const kids = () => (n.kids ?? []).map((k) => node(k, icons)).join("");
  // `hover`: the state and value the page sets while the pointer is over it
  // following the pointer: its states (`data-pt`); bound for one place, its sets as a hidden element
  const hv = n.hover ? ` data-hv="${esc(jsonOf(n.hover))}"` : n.point ? ` data-pt="${esc(jsonOf(n.point))}"` : "";
  const pointed = n.pointed ? `<i class="pointed" hidden${clickAttrs(n.pointed)}></i>` : "";
  switch (n.k) {
    case "text": {
      // code: each run in its tone; a text that scrolls sideways sits in a span the list moves
      let inner = n.runs ? n.runs.map(runHtml).join("") : esc(n.text);
      if (n.scrolls) inner = `<span class="sp">${inner}</span>`;
      // `wrap N`: the browser keeps N lines, the last ending in "…"
      const lw = n.wrap && n.lines ? `${ws}display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:${n.lines};overflow:hidden;` : ws;
      return `<span class="${n.wrap ? "tw" : "t"}${cls}" data-id="${id}"${style(lw)}>${inner}</span>`;
    }
    case "list": {
      // a list that takes drops keeps its height, empty too
      const h = n.h != null ? ` style="${n.drop ? "height" : "max-height"}:${px(n.h)}px"` : "";
      const at = n.at != null ? ` data-at="${Math.trunc(n.at)}"` : "";
      const scroll = (n.scroll != null ? ` data-scroll="${px(n.scroll)}"` : "") + (n.follow ? ' data-follow=""' : "") + (n.end ? ` data-end="${esc(n.end.state)}"` : "") + ["first", "last"].filter((f) => n.seen?.[f]).map((f) => ` data-${f}="${esc(n.seen[f].state)}"`).join("");
      let rows = "";
      const count = n.lazy ? n.count : (n.kids ?? []).length;
      for (let i = 0; i < count; i++) {
        const r = n.lazy ? n.row(i) : n.kids[i];
        let m = rowHtml.get(r);
        if (m === undefined) rowHtml.set(r, (m = node(r, icons)));
        // a canvas behind the rows: each row draws the shapes in its band (`y` i to i + 1)
        if (n.behind?.length) {
          const end = m.indexOf(">") + 1;
          m = m.slice(0, end) + n.behind.map((b) => behindBand(b, i, icons)).join("") + m.slice(end);
        }
        rows += m;
      }
      // `drop`: the list takes drops; bound for one, the drop's click as a hidden element the page clicks
      const drop = n.drop ? ` data-drop=""` : "";
      const dropped = n.dropped ? `<i class="dropped" hidden${clickAttrs(n.dropped)}></i>` : "";
      return `<div class="ls${cls}" data-id="${id}"${h}${at}${scroll}${drop}>${rows}${dropped}</div>`;
    }
    case "diff": {
      // a diff without git (as html.rs): what it compares, then a table of its files as given
      const get = (k) => (n[k] == null ? "" : display(n[k]));
      const what = get("range") || (get("head") ? `${get("base")}..${get("head")}` : `${get("base")} (working tree)`);
      const files = (Array.isArray(n.files) ? n.files : []).filter((f) => f && display(f.path ?? "") !== "");
      const num = (x) => (typeof x === "number" ? x : 0);
      let head = `± ${what}`;
      if (files.length) head += ` · ${files.length} file${files.length === 1 ? "" : "s"} +${fmtNum(files.reduce((a, f) => a + num(f.added), 0))} −${fmtNum(files.reduce((a, f) => a + num(f.removed), 0))}`;
      const rows = files.map((f) => {
        const old = f.old_path == null ? "" : display(f.old_path);
        const name = old ? `${old} → ${display(f.path)}` : display(f.path);
        const counts = f.binary === true ? "binary" : `+${fmtNum(num(f.added))} −${fmtNum(num(f.removed))}`;
        return `<tr><td>${esc(display(f.status ?? "") || "M")}</td><td>${esc(name)}</td><td class="n">${esc(counts)}</td></tr>`;
      }).join("");
      const fill = fills || n.h == null ? ' data-fill=""' : "";
      return `<div class="df${cls}" data-id="${id}" data-dir="${esc(get("dir"))}"${fill}${style(`${ws}${n.h != null ? `height:${px(n.h)}px;` : ""}`)}><div class="dfh">${esc(head)}</div><table>${rows}</table></div>`;
    }
    case "item":
      return `<div class="it${n.selected ? " on" : ""}" data-id="${id}"${clickAttrs(n)}${hv}${n.drag !== undefined ? ` data-drag="${esc(jsonOf(n.drag))}"` : ""}>${kids()}</div>`;
    case "image": {
      // `pan`: a box as wide as its place (or its width), the picture fitted in it; the page pans
      // and zooms it
      if (n.pan) return `<div class="ip" data-id="${id}" data-pan=""${n.zoom ? ` data-zoom="${esc(n.zoom.state)}" data-zv="${px(n.zoom.value)}"` : ""}${n.pixels ? ` data-pw="${px(n.pixels[0])}" data-ph="${px(n.pixels[1])}"` : ""} style="${(n.css?.flex ?? n.css?.["flex-grow"] ?? 0) > 0 && n.css?.["min-width"] === 0 ? `flex:1 1 auto;min-height:${px(n.h ?? 120)}px;` : `height:${px(n.h ?? 240)}px;`}${n.w != null ? `width:${px(n.w)}px;flex:none;` : ""}"><img src="${esc(n.path)}" alt=""></div>`;
      const [w, h] = imageSize(n.w, n.h);
      return `<img data-id="${id}" src="${esc(n.path)}" width="${px(w)}" height="${px(h)}" alt=""${clickAttrs(n)}>`;
    }
    case "popover": {
      // what it hangs from, then (open) the rest floating under it (as html.rs)
      const [first, ...rest] = n.kids ?? [];
      const inner = rest.map((k) => node(k, icons)).join("");
      const out = clickAttrs(n);
      return `<div class="pop${cls}" data-id="${id}"${n.open ? ' data-open=""' : ""}>${first ? node(first, icons) : ""}${n.open ? `<div class="pc"${rest.some((k) => k.w != null) ? ' style="max-width:90vw"' : ""}>${inner}</div>${out ? `<i hidden class="pout"${out}></i>` : ""}` : ""}</div>`;
    }
    case "row":
      return `<div class="r${n.wrap ? " w" : ""}${cls}" data-id="${id}" style="gap:${px(n.gap)}px;${ws}"${hv}${clickAttrs(n)}>${kids()}${pointed}</div>`;
    case "column":
      return `<div class="c${cls}" data-id="${id}" style="gap:${px(n.gap)}px;--gp:${px(n.gap)}px;${ws}"${hv}${clickAttrs(n)}>${kids()}${pointed}</div>`;
    case "stack":
      return `<div class="st${cls}" data-id="${id}"${style(ws)}${hv}${clickAttrs(n)}>${kids()}${pointed}</div>`;
    case "bar": {
      const f = n.max > 0 ? Math.min(1, Math.max(0, n.value / n.max)) * 100 : 0;
      // a click on it: bound for one, its click as a hidden element the page clicks
      const seek = n.seek ? ` data-seek=""` : "";
      const sought = n.sought ? `<i class="sought" hidden${clickAttrs(n.sought)}></i>` : "";
      // `limit=`: a line across it, past its edges (more on a thick bar)
      const lm = n.limit != null && n.max > 0 && Number.isFinite(n.limit) ? `<span class="lm${(n.h ?? 8) >= 10 ? " tk" : ""}" style="left:${(Math.min(1, Math.max(0, n.limit / n.max)) * 100).toFixed(1)}%"></span>` : "";
      return `<div class="b${cls}" data-id="${id}"${style(ws)}${seek}><i style="width:${f.toFixed(1)}%"></i>${lm}${sought}</div>`;
    }
    case "chart": {
      const h = n.h ?? 48;
      const m = n.max > 0 ? n.max : 1;
      const y = (v) => 98 - (Math.min(m, Math.max(0, v)) / m) * 96;
      if (n.line) {
        const vs = n.values.length > 1 ? n.values : [n.values[0] ?? 0, n.values[0] ?? 0];
        const pts = vs.map((v, i) => `${((i * 100) / (vs.length - 1)).toFixed(2)},${y(v).toFixed(2)}`);
        return `<svg class="ch${cls}" data-id="${id}" viewBox="0 0 100 100" preserveAspectRatio="none" style="height:${px(h)}px;${ws}"><polyline points="${pts.join(" ")}" fill="none" stroke="currentColor" stroke-width="2" vector-effect="non-scaling-stroke"/></svg>`;
      }
      const bars = n.values.map((v) => `<i style="height:${Math.max(1, (Math.min(m, Math.max(0, v)) / m) * 100).toFixed(1)}%"></i>`).join("");
      return `<div class="ch${cls}" data-id="${id}" style="height:${px(h)}px;${ws}">${bars}</div>`;
    }
    case "button":
      return `<button class="${n.selected ? "on" : ""}${cls}" data-id="${id}"${clickAttrs(n)}>${esc(n.label)}</button>`;
    case "chip":
      return `<span class="chip${cls}${n.icon ? " ic" : ""}" data-id="${id}">${n.icon ? svg(icons, n.icon, null) : ""}<span>${esc(n.label)}</span></span>`;
    case "icon":
      return svg(icons, n.icon, n.w ?? 16).replace("<svg ", `<svg class="ic${cls}" data-id="${id}" `);
    case "dot":
      // a rail dot sits between the pieces of its line (the page's style finds its neighbours)
      if (n.rail) return `<span class="rw"><i class="dot${cls}" data-id="${id}"></i></span>`;
      return `<i class="dot${cls}" data-id="${id}"></i>`;
    case "input":
      // with `enter`: Enter does the click (Shift+Enter a line), the box as tall as its lines
      if (n.lines) {
        const rows = n.enter ? Math.min(n.lines, Math.max(1, String(n.value).split("\n").length)) : n.lines;
        return `<textarea class="in${cls}" data-id="${id}" data-s="${esc(n.state)}" rows="${rows}" placeholder="${esc(n.placeholder)}"${n.enter ? ` data-enter=""${clickAttrs(n.enter)}` : ""}${style(ws)}>${esc(n.value)}</textarea>`;
      }
      return `<input class="in${cls}" data-id="${id}" data-s="${esc(n.state)}" value="${esc(n.value)}" placeholder="${esc(n.placeholder)}"${clickAttrs(n.enter ?? {})}${style(ws)}>`;
    case "canvas": {
      // an SVG in the canvas's own space, as wide as its place; `pan`: the page pans and zooms it
      const w = px(n.w ?? 0), h = px(n.h ?? 0);
      // in a list's row: as tall as the row, its shapes stretched to it (strokes kept thin)
      if (n.row) return `<div class="cv rc${cls}" data-id="${id}"${fills ? "" : ` style="width:${px(Math.round((n.w ?? 0) * 12))}px"`}><svg viewBox="0 0 ${w} ${h}" preserveAspectRatio="none" style="--cw:${w}">${kids()}</svg></div>`;
      // `draw`: drawn on (data-draw); `drawn`: the click of a line just drawn, for the page to do
      const drawn = n.drawn ? `<i class="drawn" hidden${clickAttrs(n.drawn)}></i>` : "";
      return `<div class="cv${cls}" data-id="${id}"${n.pan ? ' data-pan=""' : ""}${n.zoom ? ` data-zoom="${esc(n.zoom.state)}" data-zv="${px(n.zoom.value)}"` : ""}${n.zoomMax != null ? ` data-zmax="${px(n.zoomMax)}"${n.zoomWorld ? ' data-zworld=""' : ""}` : ""}${n.view ? ` data-view="${esc(n.view.state)}"` : ""}${n.zoom || n.zoomMax != null || n.view ? ` data-w="${w}" data-h="${h}"` : ""}${n.draws ? ' data-draw=""' : ""}${hv}><svg viewBox="0 0 ${w} ${h}" style="aspect-ratio:${w}/${h}">${kids()}</svg>${pointed}${drawn}</div>`;
    }
    case "rect":
    case "circle":
    case "line":
    case "path":
    case "poly":
    case "label":
    case "picture": {
      // filled in its meaning colour (the accent by default); a line or `hollow` one stroked
      // `color=`: its own (a lane's); else its meaning colour, the accent by default
      const own = n.css?.color != null;
      const tone = own || n.k === "label" ? "" : " acc";
      let paint = n.k === "line" || n.hollow ? ` fill="none" stroke="currentColor" stroke-width="${px(n.stroke ?? 1.5)}"` : ' fill="currentColor"';
      // `fixed`: the stroke in screen pixels
      if (n.fixed && n.k !== "label") paint += ' vector-effect="non-scaling-stroke"';
      const at = ` class="sh${cls}${tone}" data-id="${id}"${clickAttrs(n)}`;
      // `arrow`: a head at the line's end, as wide as 4 strokes (as html.rs)
      const head = (pts) => {
        if (!n.arrow || pts.length < 2) return "";
        const [x1, y1] = pts[pts.length - 2], [x2, y2] = pts[pts.length - 1];
        const a = Math.atan2(y2 - y1, x2 - x1), l = Math.max(6, (n.stroke ?? 1.5) * 4);
        return `<polyline class="sh${cls}${tone}"${style(esc(cssStyle(n)))} points="${px(x2 + l * Math.cos(a + 2.6))},${px(y2 + l * Math.sin(a + 2.6))} ${px(x2)},${px(y2)} ${px(x2 + l * Math.cos(a - 2.6))},${px(y2 + l * Math.sin(a - 2.6))}"${paint}/>`;
      };
      const g = (k) => px(Number(n[k] ?? 0));
      switch (n.k) {
        case "rect":
          return `<rect${at} x="${g("x")}" y="${g("y")}" width="${g("w")}" height="${g("h")}"${n.round != null ? ` rx="${px(n.round)}"` : ""}${paint}/>`;
        case "circle":
          return `<circle${at} cx="${g("x")}" cy="${g("y")}" r="${g("r")}"${paint}/>`;
        case "line":
          if (n.points) return `<polyline${at} points="${n.points.map((p) => `${px(p[0])},${px(p[1])}`).join(" ")}"${paint}/>${head(n.points.map((p) => [Number(p[0]), Number(p[1])]))}`;
          return `<line${at} x1="${g("x1")}" y1="${g("y1")}" x2="${g("x2")}" y2="${g("y2")}"${paint}/>${head([[Number(n.x1 ?? 0), Number(n.y1 ?? 0)], [Number(n.x2 ?? 0), Number(n.y2 ?? 0)]])}`;
        case "path":
          return `<path${at} d="${esc((n.d ?? []).map((c) => c.map((v) => (typeof v === "number" ? px(v) : v)).join(" ")).join(" "))}"${paint}/>`;
        case "poly":
          return `<polygon${at} points="${(n.points ?? []).map((p) => `${px(p[0])},${px(p[1])}`).join(" ")}"${paint}/>`;
        case "picture":
          return `<image class="sh" style="image-rendering:pixelated" data-id="${id}"${clickAttrs(n)} href="${esc(n.path ?? "")}" x="${g("x")}" y="${g("y")}" width="${g("w")}" height="${g("h")}"/>`;
        default:
          return `<text${at} x="${g("x")}" y="${g("y")}" fill="currentColor"${n.center ? ' text-anchor="middle"' : ""}>${esc(n.text ?? "")}</text>`;
      }
    }
    case "toggle":
      return `<button class="tg${n.on ? " on" : ""}${cls}" data-id="${id}" data-s="${esc(n.set.state)}" data-v="${esc(jsonOf(!n.on))}"><i></i>${esc(n.label)}</button>`;
  }
  return "";
}

function svg(icons, name, size) {
  const d = icons?.[name];
  if (d == null) return "";
  const sz = size != null ? ` width="${px(size)}" height="${px(size)}"` : "";
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"${sz} fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="${d}"/></svg>`;
}

// The markup of the tree, then its declared keys as hidden elements a key press clicks.
export function html(tree, icons) {
  let o = node(tree, icons);
  for (const k of tree.keys ?? []) o += `<i hidden data-key="${esc(k.key)}" data-id="key-${esc(k.key)}"${clickAttrs(k)}></i>`;
  // `at TIME CLICK`: hidden elements the page clicks when the clock passes their time
  (tree.timers ?? []).forEach((t, i) => (o += `<i hidden data-at="${px(t.at)}" data-id="at-${i}"${clickAttrs(t)}></i>`));
  (tree.whens ?? []).forEach((w) => (o += `<i hidden data-when="${esc(w.id)}"${clickAttrs(w)}></i>`));
  return o;
}
