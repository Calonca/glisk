// The runtime of compiled glisk widgets (`glisk js`): what their code calls that is not
// written out in it. A compiled widget's `bind` gives the tree bind.js gives for its IR.
// It imports nothing: the binder's helpers (and the IR binder bind.js re-exports) live here.

export const IR_VERSION = 36;

// ---------------------------------------------------------------- values

export function fmtNum(n) {
  if (!Number.isFinite(n)) return "0";
  if (Number.isInteger(n) && Math.abs(n) < 1e15) return String(n === 0 ? 0 : n);
  const s = n.toFixed(2).replace(/0+$/, "").replace(/\.$/, "");
  return s === "-0" ? "0" : s;
}

export function jsonOf(v) {
  if (v === null || v === undefined) return "null";
  if (typeof v === "number") {
    if (!Number.isFinite(v)) return "null";
    return Number.isInteger(v) && Math.abs(v) < 1e15 ? String(v === 0 ? 0 : v) : String(v);
  }
  if (typeof v === "boolean" || typeof v === "string") return JSON.stringify(v);
  if (Array.isArray(v)) return `[${v.map(jsonOf).join(",")}]`;
  if (v instanceof WalkRow) v = plainObj(v);
  return `{${Object.keys(v).sort().map((k) => `${JSON.stringify(k)}:${jsonOf(v[k])}`).join(",")}}`;
}

export function display(v) {
  if (v === null || v === undefined) return "";
  if (typeof v === "boolean") return String(v);
  if (typeof v === "number") return fmtNum(v);
  if (typeof v === "string") return v;
  return jsonOf(v);
}

const NUM = /^[+-]?(?:(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?|inf|infinity|nan)$/i;
// A path's text (`M x y L x y Q cx cy x y C ax ay bx by x y Z`, absolute, numbers apart by spaces
// or commas; more numbers after a command repeat it, after M as L) as its commands, `[["M", x, y],
// …]`; empty when it is not one (as bind.rs path_commands)
export function pathCommands(d) {
  const arity = { M: 2, L: 2, Q: 4, C: 6, Z: 0 };
  const toks = d.replace(/,/g, " ").split(/\s+/).filter(Boolean).flatMap((t) => (/^[A-Za-z]/.test(t) && t.length > 1 ? [t[0], t.slice(1)] : [t]));
  const out = [];
  let cmd = null, nums = [];
  for (const t of toks) {
    if (/^[A-Za-z]$/.test(t)) {
      if (!(t in arity) || nums.length || (cmd == null && t !== "M")) return [];
      if (t === "Z") out.push(["Z"]);
      cmd = t;
      continue;
    }
    const x = Number(t);
    if (!/^[-+]?(\d+\.?\d*|\.\d+)([eE][-+]?\d+)?$/.test(t) || cmd == null || cmd === "Z") return [];
    nums.push(x);
    if (nums.length === arity[cmd]) {
      out.push([cmd, ...nums]);
      nums = [];
      if (cmd === "M") cmd = "L";
    }
  }
  return nums.length ? [] : out;
}

export function asNum(v) {
  if (typeof v === "number") return v;
  if (typeof v === "boolean") return v ? 1 : 0;
  if (typeof v === "string") {
    const s = v.trim();
    if (!NUM.test(s)) return 0;
    const l = s.toLowerCase().replace(/^[+-]/, "");
    const neg = s.startsWith("-");
    if (l === "inf" || l === "infinity") return neg ? -Infinity : Infinity;
    if (l === "nan") return NaN;
    return Number(s);
  }
  return 0;
}

export function truthy(v) {
  if (v === null || v === undefined) return false;
  if (typeof v === "boolean") return v;
  if (typeof v === "number") return v !== 0;
  if (typeof v === "string") return v.length > 0;
  if (Array.isArray(v)) return v.length > 0;
  return true;
}

export const isObj = (v) => v !== null && typeof v === "object" && !Array.isArray(v);

export function equal(a, b) {
  if (a === undefined) a = null;
  if (b === undefined) b = null;
  if (typeof a === "number" && typeof b === "number") return a === b || (Number.isNaN(a) && Number.isNaN(b) ? false : a === b);
  if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return a === b;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  if (Array.isArray(a)) return a.length === b.length && a.every((x, i) => equal(x, b[i]));
  if (a instanceof WalkRow) a = plainObj(a);
  if (b instanceof WalkRow) b = plainObj(b);
  const ka = Object.keys(a), kb = Object.keys(b);
  return ka.length === kb.length && ka.every((k) => Object.prototype.hasOwnProperty.call(b, k) && equal(a[k], b[k]));
}

// ---------------------------------------------------------------- time
export function past(t, now) {
  t = Math.abs(t) > 1e11 ? t / 1000 : t;
  return now != null && t < now;
}

const pad2 = (n) => String(n).padStart(2, "0");
const divE = (a, b) => Math.floor(a / b);
const remE = (a, b) => a - Math.floor(a / b) * b;

export function when(t, now) {
  t = Math.abs(t) > 1e11 ? t / 1000 : t;
  if (now == null) {
    const s = Math.floor(t);
    const days = divE(s, 86400), rest = remE(s, 86400);
    const z = days + 719468;
    const era = divE(z, 146097);
    const doe = z - era * 146097;
    const yoe = Math.trunc((doe - Math.trunc(doe / 1460) + Math.trunc(doe / 36524) - Math.trunc(doe / 146096)) / 365);
    const doy = doe - (365 * yoe + Math.trunc(yoe / 4) - Math.trunc(yoe / 100));
    const mp = Math.trunc((5 * doy + 2) / 153);
    const d = doy - Math.trunc((153 * mp + 2) / 5) + 1;
    const m = mp < 10 ? mp + 3 : mp - 9;
    const y = yoe + era * 400 + (m <= 2 ? 1 : 0);
    return `${y}-${pad2(m)}-${pad2(d)} ${pad2(Math.trunc(rest / 3600))}:${pad2(Math.trunc((rest % 3600) / 60))} UTC`;
  }
  const diff = t - now;
  const s = Math.round(Math.abs(diff));
  if (s < 60) return "now";
  const d = Math.trunc(s / 86400), h = Math.trunc((s % 86400) / 3600), m = Math.trunc((s % 3600) / 60);
  const span = d > 0 ? (h > 0 ? `${d} d ${h} h` : `${d} d`) : h > 0 ? (m > 0 ? `${h} h ${m} min` : `${h} h`) : `${m} min`;
  return diff > 0 ? `in ${span}` : `${span} ago`;
}

// ---------------------------------------------------------------- expressions

const roundAway = (x) => (x < 0 ? -Math.round(-x) : Math.round(x));

export function fold(nums, start, pick) {
  let a = start;
  for (const n of nums) if (!Number.isNaN(n)) a = Number.isNaN(a) ? n : pick(a, n);
  return a;
}

// The language's functions that take plain values (those that go over a list with `it` are in
// `call`), as src/bind.rs `funcs` has them: the tests hold the two to the same answers.
export const MAX_DEPTH = 64;

// Comparing texts letter by letter (code points), as Rust compares strings.
function cmpText(a, b) {
  // without surrogate pairs code units are in code point order: compared as they are
  if (!PAIRS.test(a) && !PAIRS.test(b)) return a < b ? -1 : a > b ? 1 : 0;
  const x = [...a], y = [...b];
  for (let i = 0; i < Math.min(x.length, y.length); i++) {
    const p = x[i].codePointAt(0), q = y[i].codePointAt(0);
    if (p !== q) return p < q ? -1 : 1;
  }
  return x.length - y.length === 0 ? 0 : x.length < y.length ? -1 : 1;
}

// Sorting: numbers first, by value; then the rest by their text.
export function order(a, b) {
  // a list of keys: by the first, then the next (`[it.kind != "object", lower(it.key)]`)
  if (Array.isArray(a) && Array.isArray(b)) {
    for (let i = 0; i < Math.min(a.length, b.length); i++) {
      const o = order(a[i], b[i]);
      if (o) return o;
    }
    return a.length === b.length ? 0 : a.length < b.length ? -1 : 1;
  }
  const na = typeof a === "number", nb = typeof b === "number";
  if (na && nb) return a < b ? -1 : a > b ? 1 : 0;
  if (na) return -1;
  if (nb) return 1;
  return cmpText(display(a), display(b));
}

export function numbers(name, n) {
  if (name === "sum") return n.reduce((a, b) => a + b, 0);
  if (name === "max") return n.length ? fold(n, -Infinity, Math.max) : 0;
  if (name === "min") return n.length ? fold(n, Infinity, Math.min) : 0;
  return 0;
}

const countOf = (v) => {
  const n = v === undefined ? 0 : asNum(v);
  return Number.isFinite(n) && n > 0 ? Math.trunc(n) : 0;
};
const RUST_SPACE = /^[\t\n\v\f\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]+|[\t\n\v\f\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]+$/g;
const secs = (t) => {
  t = Math.abs(t) > 1e11 ? t / 1000 : t;
  return Number.isFinite(t) ? Math.floor(t) : 0;
};

function daysFromCivil(y, m, d) {
  y = m <= 2 ? y - 1 : y;
  const era = divE(y, 400);
  const yoe = y - era * 400;
  const mp = (m + 9) % 12;
  const doy = Math.trunc((153 * mp + 2) / 5) + d - 1;
  const doe = yoe * 365 + Math.trunc(yoe / 4) - Math.trunc(yoe / 100) + doy;
  return era * 146097 + doe - 719468;
}

function parts(t) {
  const s = secs(t);
  const days = divE(s, 86400), rest = remE(s, 86400);
  const z = days + 719468;
  const era = divE(z, 146097);
  const doe = z - era * 146097;
  const yoe = Math.trunc((doe - Math.trunc(doe / 1460) + Math.trunc(doe / 36524) - Math.trunc(doe / 146096)) / 365);
  const doy = doe - (365 * yoe + Math.trunc(yoe / 4) - Math.trunc(yoe / 100));
  const mp = Math.trunc((5 * doy + 2) / 153);
  const d = doy - Math.trunc((153 * mp + 2) / 5) + 1;
  const m = mp < 10 ? mp + 3 : mp - 9;
  return [yoe + era * 400 + (m <= 2 ? 1 : 0), m, d, Math.trunc(rest / 3600), Math.trunc((rest % 3600) / 60)];
}

// An ISO date with an optional time and zone (without one, UTC), as unix seconds; else null.
export function parseDate(text) {
  const s = text.replace(RUST_SPACE, "");
  const m = /^(\d{4})-(\d{2})-(\d{2})(?:[Tt ](\d{2}):(\d{2})(?::(\d{2})(?:\.(\d+))?)?)?(Z|z|[+-]\d{2}(?::?\d{2})?)?$/.exec(s);
  if (!m) return null;
  const [y, mo, d] = [+m[1], +m[2], +m[3]];
  const h = +(m[4] ?? 0), mi = +(m[5] ?? 0), sec = +(m[6] ?? 0);
  if (mo < 1 || mo > 12 || d < 1 || d > 31 || h > 23 || mi > 59 || sec > 60) return null;
  let offset = 0;
  const z = m[8];
  if (z && z !== "Z" && z !== "z") {
    if (m[4] == null) return null;
    const sign = z[0] === "-" ? -1 : 1;
    const digits = z.slice(1).replace(":", "");
    offset = sign * (+digits.slice(0, 2) * 3600 + +(digits.slice(2) || 0) * 60);
  } else if (z && m[4] == null) return null;
  const frac = m[7] ? Number(`0.${m[7]}`) : 0;
  return daysFromCivil(y, mo, d) * 86400 + h * 3600 + mi * 60 + sec - offset + frac;
}

// Letters (code points) of a text, counted without making a list of them when it has no pairs.
const PAIRS = /[\uD800-\uDFFF]/;
const chars = (s) => (PAIRS.test(s) ? [...s].length : s.length);

export function plain(name, v, env) {
  const text = (i) => display(v[i]);
  const items = (i) => (Array.isArray(v[i]) ? v[i] : []);
  switch (name) {
    case "when":
      return when(asNum(v[0] ?? 0), env.now);
    case "past":
      return past(asNum(v[0] ?? 0), env.now);
    case "slice": {
      const l = items(0);
      const at = (i) => Math.min(Math.trunc(Math.max(0, asNum(v[i] ?? 0)) || 0), l.length);
      const a = at(1), b = at(2);
      return a < b ? l.slice(a, b) : [];
    }
    case "take":
      return items(0).slice(0, countOf(v[1]));
    case "skip":
      return items(0).slice(countOf(v[1]));
    case "reverse":
      return items(0).slice().reverse();
    case "count":
      return v.length === 1 ? items(0).length : undefined;
    case "has":
      return items(0).some((x) => same(x, v[1] ?? null));
    // a record with fields set or added: `merge(c, {done: true})`
    case "merge":
      return Object.assign({}, ...v.filter(isObj).map(plainObj));
    // lists joined: `concat(a, b, [c])`
    case "concat":
      return v.flatMap((x) => (Array.isArray(x) ? x : []));
    case "keys":
      return isObj(v[0]) ? Object.keys(plainObj(v[0])).sort(cmpText) : [];
    case "entries": {
      if (!isObj(v[0])) return [];
      const o = plainObj(v[0]);
      return Object.keys(o).sort(cmpText).map((k) => ({ key: k, value: o[k] }));
    }
    case "len":
      return Array.isArray(v[0]) ? v[0].length : typeof v[0] === "string" ? chars(v[0]) : 0;
    case "starts":
      return text(0).startsWith(text(1));
    case "ends":
      return text(0).endsWith(text(1));
    case "contains":
      return text(0).includes(text(1));
    case "lower":
      return text(0).toLowerCase();
    case "mark":
      return markText(text(0), text(1));
    case "upper":
      return text(0).toUpperCase();
    case "trim":
      return text(0).replace(RUST_SPACE, "");
    // null as "null", a list or record as its JSON (src/bind.rs the same)
    case "string":
      // (a number whole, as its JSON: 0.6180339887, not the 0.62 a text shows)
      return v[0] == null ? "null" : typeof v[0] === "object" || typeof v[0] === "number" ? jsonOf(v[0]) : text(0);
    case "number":
      return asNum(v[0] ?? 0);
    case "split": {
      const sep = text(1);
      return sep ? text(0).split(sep) : [...text(0)];
    }
    case "join":
      return items(0).map(display).join(text(1));
    case "replace":
      // a function as the replacement: `$&` in it stays as written
      if (!text(1)) return text(0);
      const to = text(2);
      return text(0).replaceAll(text(1), () => to);
    case "substring": {
      const s = text(0);
      // one letter per code unit (no pairs): sliced as it is, without making a list of letters
      if (!PAIRS.test(s)) {
        const at = (i, or) => (v.length > i ? Math.min(countOf(v[i]), s.length) : or);
        const a = at(1, 0), b = at(2, s.length);
        return a < b ? s.slice(a, b) : "";
      }
      const c = [...s];
      const at = (i, or) => (v.length > i ? Math.min(countOf(v[i]), c.length) : or);
      const a = at(1, 0), b = at(2, c.length);
      return a < b ? c.slice(a, b).join("") : "";
    }
    case "pad": {
      const s = text(0), fill = [...text(2)][0] ?? " ";
      return fill.repeat(Math.max(0, countOf(v[1]) - chars(s))) + s;
    }
    case "random": {
      // FNV-1a of its text (as UTF-8), from 0 to 1 (bind.rs the same)
      let h = 0x811c9dc5;
      const eat = (b) => (h = Math.imul(h ^ b, 0x01000193) >>> 0);
      for (const ch of display(v[0] ?? "")) {
        const c = ch.codePointAt(0);
        if (c < 0x80) eat(c);
        else if (c < 0x800) [0xc0 | (c >> 6), 0x80 | (c & 63)].forEach(eat);
        else if (c < 0x10000) [0xe0 | (c >> 12), 0x80 | ((c >> 6) & 63), 0x80 | (c & 63)].forEach(eat);
        else [0xf0 | (c >> 18), 0x80 | ((c >> 12) & 63), 0x80 | ((c >> 6) & 63), 0x80 | (c & 63)].forEach(eat);
      }
      return h / 4294967296;
    }
    case "md_doc":
      return mdDoc(display(v[0] ?? null));
    case "md_blocks": {
      const b = mdBlocks(Array.isArray(v[0]) ? v[0].map(display) : []);
      return truthy(v[1] ?? false) ? wholeBlocks(b) : b;
    }
    // a value by a walk row's path ("/rows/3/label"), null when missing (as bind.rs)
    case "get": {
      let x = v[0] ?? null;
      // a walk path (`/beds/0`), or a key or place without the slash (`get(c, 0)`)
      const path = display(v[1] ?? "");
      for (const raw of path === "" ? [] : (path.startsWith("/") ? path.slice(1) : path).split("/")) {
        const part = raw.replaceAll("~1", "/").replaceAll("~0", "~");
        x = Array.isArray(x) ? (/^[0-9]+$/.test(part) ? x[Number(part)] ?? null : null) : isObj(x) ? (Object.hasOwn(x, part) ? x[part] : null) : null;
      }
      return x;
    }
    case "abs":
      return Math.abs(asNum(v[0] ?? 0));
    case "sqrt":
      return Math.sqrt(Math.max(0, asNum(v[0] ?? 0)));
    case "floor":
      return Math.floor(asNum(v[0] ?? 0)) + 0;
    case "ceil":
      return Math.ceil(asNum(v[0] ?? 0)) + 0;
    // the number as text with `digits` decimals, rounded as `round` (src/bind.rs the same)
    case "fixed": {
      const d = Math.trunc(Math.min(6, Math.max(0, asNum(v[1] ?? 0) || 0)));
      const m = 10 ** d;
      const r = roundAway(asNum(v[0] ?? 0) * m) / m;
      return (r === 0 ? 0 : r).toFixed(d);
    }
    case "round": {
      const d = Math.trunc(Math.min(6, Math.max(0, asNum(v[1] ?? 0) || 0)));
      const m = 10 ** d;
      return roundAway(asNum(v[0] ?? 0) * m) / m;
    }
    case "date":
      // date(y, m, d): a day's start, past the ends going on (src/bind.rs the same)
      if (v.length === 3) return Date.UTC(Math.floor(asNum(v[0])), Math.floor(asNum(v[1])) - 1, Math.floor(asNum(v[2]))) / 1000;
      return parseDate(text(0)) ?? 0;
    case "days":
      return asNum(v[0] ?? 0) * 86400;
    case "day": {
      const [y, m, d] = parts(asNum(v[0] ?? 0));
      return `${String(y).padStart(4, "0")}-${pad2(m)}-${pad2(d)}`;
    }
    case "clock": {
      const p = parts(asNum(v[0] ?? 0));
      return `${pad2(p[3])}:${pad2(p[4])}`;
    }
    case "weekday":
      return remE(divE(secs(asNum(v[0] ?? 0)), 86400) + 3, 7) + 1;
    // a text's width in pixels, as the layout measures it (bind.rs the same)
    case "measure":
      return measureText(display(v[0] ?? ""), display(v[1] ?? ""));
    // how many of a list of widths fit in `room`, `gap` between them
    case "fit": {
      const room = asNum(v[1] ?? 0), gap = asNum(v[2] ?? 0);
      let used = 0, n = 0;
      for (const w of Array.isArray(v[0]) ? v[0] : []) {
        const add = asNum(w) + (n > 0 ? gap : 0);
        if (used + add > room + 0.001) break;
        used += add;
        n++;
      }
      return n;
    }
    // a time as the host's clock shows it: moved by its zone's offset then (env.zone(t), in
    // seconds east of UTC; without one, UTC as bind.rs)
    case "local": {
      const t = asNum(v[0] ?? 0);
      return t + (env.zone ? env.zone(t) : 0);
    }
  }
  return undefined;
}

const BIN = {
  "+": (x, y) => x + y,
  "-": (x, y) => x - y,
  "*": (x, y) => x * y,
  "/": (x, y) => (y === 0 ? 0 : x / y),
  "%": (x, y) => (y === 0 ? 0 : x % y),
  "<": (x, y) => x < y,
  "<=": (x, y) => x <= y,
  ">": (x, y) => x > y,
  ">=": (x, y) => x >= y,
};

// A scope: the data, the states, the host's env and the loop names (innermost last).
function evaluate(e, sc) {
  switch (e[0]) {
    case "nothing": // a style word's attribute while its condition does not hold
      return undefined;
    case "num":
    case "bool":
    case "list": // a value already worked out (a remembered list function's list), never in an IR
      return e[1];
    case "known": // an item's value already worked out, `it` its place (never in an IR)
      return e[1][sc.its[sc.its.length - 1]];
    case "text": {
      let s = "";
      for (const p of e[1]) s += typeof p === "string" ? p : display(evaluate(p, sc));
      return s;
    }
    case "data":
      sc.reads?.add("\0data");
      return sc.data?.[e[1]] ?? null;
    case "name": {
      if (e[1] === "it" && sc.its?.length) return sc.its[sc.its.length - 1];
      for (let i = sc.locals.length - 1; i >= 0; i--) {
        const L = sc.locals[i];
        if (L[0] !== e[1]) continue;
        if (L[3]) letNow(L);
        // a `let`'s value: what it read is read here (a row kept while it holds)
        if (L[2] && sc.reads) for (const n of L[2]) sc.reads.add(n);
        return L[1];
      }
      if (Object.prototype.hasOwnProperty.call(sc.states, e[1])) {
        sc.reads?.add(e[1]);
        return sc.states[e[1]];
      }
      // whether the host is still fetching the data the first time (empty is not "none yet")
      if (e[1] === "loading") {
        sc.reads?.add("\0loading");
        return !!sc.env.loading;
      }
      if (e[1] === "full") {
        sc.reads?.add("\0full");
        return !!sc.env.full;
      }
      // what the host tells: its clock and the widget's size
      if (e[1] === "now") {
        sc.reads?.add("\0now");
        return sc.env.now ?? null;
      }
      if (e[1] === "width") return sc.env.width ?? null;
      // the frames the host drew in the last second (render.js counts them; `tick 1` shows it)
      if (e[1] === "fps") {
        sc.reads?.add("\0now");
        return sc.env.fps ?? globalThis.gliskFps?.() ?? 0;
      }
      if (e[1] === "height") {
        sc.reads?.add("\0height");
        return sc.env.height ?? null;
      }
      return null;
    }
    case "field": {
      const b = evaluate(e[1], sc);
      return fieldOf(b, e[2]);
    }
    case "index": {
      const k = evaluate(e[2], sc);
      const b = evaluate(e[1], sc);
      if (Array.isArray(b)) {
        const i = asNum(k);
        return i >= 0 && Math.trunc(i) < b.length ? b[Math.trunc(i)] : null;
      }
      if (isObj(b)) return fieldOf(b, display(k));
      return null;
    }
    case "neg":
      return -asNum(evaluate(e[1], sc));
    case "not":
      return !truthy(evaluate(e[1], sc));
    case "bin": {
      const op = e[1];
      if (op === "and" || op === "or") {
        const a = truthy(evaluate(e[2], sc));
        const short = op === "and" ? !a : a;
        return short ? a : truthy(evaluate(e[3], sc));
      }
      return binOp(op, evaluate(e[2], sc), evaluate(e[3], sc));
    }
    case "rec": {
      const o = {};
      for (const [k, x] of e[1]) o[k] = evaluate(x, sc) ?? null;
      return o;
    }
    case "items":
      return e[1].map((x) => evaluate(x, sc) ?? null);
    case "cond":
      return truthy(evaluate(e[2], sc)) ? evaluate(e[1], sc) : evaluate(e[3], sc);
    case "ucall":
      return userCall(e[3].f, e[2], sc);
    case "call": {
      // a value of the item alone (`trim(substring(it, 20, 25))`), in a long list's step: kept
      // per list, so changing a toggle the condition also reads does not work it out again
      const pl = sc.place;
      if (pl && sc.its?.length === pl.depth && itOnly(e)) {
        let col = pl.cols.get(e);
        if (!col) pl.cols.set(e, (col = new Array(pl.n)));
        const v = col[pl.i];
        if (v !== undefined) return v;
        return (col[pl.i] = call(e[1], e[2], sc) ?? null);
      }
      return call(e[1], e[2], sc);
    }
    default:
      return null;
  }
}

// A two-sided operator but `and`/`or`: `??` gives the left unless it is missing, `+` on lists
// joins them.
export function binOp(op, a, b) {
  if (op === "==") return same(a, b);
  if (op === "!=") return !same(a, b);
  if (op === "??") return a ?? b ?? null;
  if (op === "+" && (Array.isArray(a) || Array.isArray(b))) return [...(Array.isArray(a) ? a : []), ...(Array.isArray(b) ? b : [])];
  // `+` with text on a side joins them as text (src/bind.rs the same)
  if (op === "+" && (typeof a === "string" || typeof b === "string")) return display(a) + display(b);
  return BIN[op](asNum(a), asNum(b));
}

// `==`: a missing value (a map state's absent key, a missing field) is nothing, so it equals the
// empty value of the other side (false, 0, "") as well as nothing
export function same(a, b) {
  if (a == null || b == null) {
    const x = a == null ? b : a;
    return x == null || x === false || x === 0 || x === "";
  }
  return equal(a, b);
}

// x with `it` the item: a list function's key or condition; `c => …` names it instead (and `it`
// stays the outer one's).
function withIt(item, x, sc) {
  if (x[0] === "fn") {
    sc.locals.push([x[1], item]);
    try {
      return evaluate(x[2], sc);
    } finally {
      sc.locals.pop();
    }
  }
  (sc.its ??= []).push(item);
  try {
    return evaluate(x, sc);
  } finally {
    sc.its.pop();
  }
}

function mentionsIt(x) {
  if (!Array.isArray(x)) return false;
  if (x[0] === "name") return x[1] === "it";
  // a named item is the list function's item as `it` is
  if (x[0] === "fn") return true;
  return x.some((p) => (Array.isArray(p) ? (typeof p[0] === "string" ? mentionsIt(p) : p.some(mentionsIt)) : false));
}

// A list function's result, kept per list (the same array: the same data) and per the values of
// the names its key or condition reads, so a filter over 10k lines is not done again on each
// bind (a toggle elsewhere, a row's click) nor twice in one. Kept for a few such values.
const LIST_FUNCTIONS = new Set(["filter", "count", "index", "sort", "unique", "group", "flatten", "sum", "max", "min", "by", "justify"]);
const remembered = new WeakMap(); // list -> Map(key -> result)
const callIds = new WeakMap();
let nextCallId = 0;
const freeNames = new WeakMap();
function namesIn(x, out = new Set()) {
  if (!Array.isArray(x)) return out;
  if (x[0] === "data") out.add("\0data");
  if (x[0] === "name") {
    if (x[1] !== "it") out.add(x[1]);
    return out;
  }
  if (x[0] === "fn") {
    // the item's own name is not a name from outside
    const inner = namesIn(x[2]);
    inner.delete(x[1]);
    for (const n of inner) out.add(n);
    return out;
  }
  for (const p of x) if (Array.isArray(p)) namesIn(p, out);
  return out;
}
// An expression's text, kept per expression: the same text written twice (a filter in `count`,
// `if` and `list`) is one key, so it is worked out once
const textIds = new Map();
const exprTexts = new WeakMap();
function exprText(e) {
  let t = exprTexts.get(e);
  if (t === undefined) exprTexts.set(e, (t = JSON.stringify(e)));
  return t;
}
// A value in a memo's key: a small one by what it holds; a big list or record (a let of 700
// records) by which object it is, as writing it out each bind costs more than the work it keeps
// (lets are kept by these keys too, so an unchanged one is the same object)
const objIds = new WeakMap();
let nextObjId = 1;
function keyOfValue(v) {
  if (v !== null && typeof v === "object" && (Array.isArray(v) ? v.length > 32 : Object.keys(v).length > 32)) {
    let id = objIds.get(v);
    if (id === undefined) objIds.set(v, (id = nextObjId++));
    return "\u0003" + id;
  }
  return jsonOf(v);
}

// A commit graph's lanes (bind.rs funcs::lanes, which says how)
export function lanesOf(ids, parents) {
  const active = [];
  let next = 0;
  const out = [];
  const at = (h) => active.findIndex((a) => a && a[0] === h);
  ids.forEach((id, n) => {
    const found = at(id);
    const free = active.findIndex((a) => !a);
    const col = found >= 0 ? found : free >= 0 ? free : active.length;
    const color = found >= 0 ? active[found][1] : next++;
    const lines = [], mid = col + 0.5;
    active.forEach((a, j) => {
      if (!a) return;
      if (a[0] === id) {
        lines.push({ x1: j + 0.5, y1: 0, x2: mid, y2: 0.5, color: a[1] });
        active[j] = null;
      } else lines.push({ x1: j + 0.5, y1: 0, x2: j + 0.5, y2: 1, color: a[1] });
    });
    while (active.length <= col) active.push(null);
    parents[n].forEach((p, i) => {
      const k = at(p);
      // (a first parent a lane to the left already waits for: this lane joins it and ends, as
      // git's `|/`)
      if (i === 0 && k >= 0 && k < col) lines.push({ x1: mid, y1: 0.5, x2: k + 0.5, y2: 1, color: active[k][1] });
      else if (i === 0) {
        active[col] = [p, color];
        lines.push({ x1: mid, y1: 0.5, x2: mid, y2: 1, color });
      } else if (k >= 0) lines.push({ x1: mid, y1: 0.5, x2: k + 0.5, y2: 1, color: active[k][1] });
      else {
        let f = active.findIndex((a) => !a);
        if (f < 0) f = active.push(null) - 1;
        active[f] = [p, next];
        lines.push({ x1: mid, y1: 0.5, x2: f + 0.5, y2: 1, color: next });
        next++;
      }
    });
    const used = Math.max(active.length, col + 1);
    while (active.length && !active[active.length - 1]) active.pop();
    out.push({ col, color, used, lines });
  });
  return out;
}

// The last list each `map` call (by its key) went over, and what it gave
const mapsBefore = new Map();
// Whether `b` starts with `a`'s items (texts and numbers the same, records holding the same)
function sameStart(a, b) {
  for (let i = 0; i < a.length; i++) {
    const x = a[i], y = b[i];
    if (x !== y && !(x !== null && typeof x === "object" && equal(x, y))) return false;
  }
  return true;
}

// A list's row: 6 px sides, and 10 px more on the right kept for the list's scroll bar (as
// layout.rs ROW_SIDES)
export const ROW_SIDES = 22;

// A `let` worked out on its first read: in its own scope (the names before it), its reads kept
function letNow(L) {
  const { x, at, sc } = L[3];
  L[3] = null;
  const reads = new Set();
  const s = { ...sc, locals: sc.locals.slice(0, at), its: [], reads };
  let v = null;
  try {
    v = evaluate(x, s) ?? null;
  } finally {
    L[1] = v;
    L[2] = reads;
  }
}

function rememberKey(args, sc, name = "") {
  let id = callIds.get(args);
  if (id === undefined) {
    const t = name + "\0" + exprText(args);
    id = textIds.get(t);
    if (id === undefined) textIds.set(t, (id = nextCallId++));
    callIds.set(args, id);
  }
  let names = freeNames.get(args);
  if (!names) freeNames.set(args, (names = [...namesIn(args.slice(1))]));
  let key = String(id);
  for (const n of names) {
    if (n === "\0data") sc.reads?.add("\0data");
    else key += "\0" + keyOfValue(evaluate(["name", n], sc) ?? null);
  }
  return key;
}

// A list function from its items' values worked out (keys[i] for l[i]), as callNow gives it;
// undefined for one not done here.
function finish(name, l, keys, args) {
  const n = args.length;
  if (name === "filter" && n === 2) {
    const out = [];
    for (let i = 0; i < l.length; i++) if (truthy(keys[i])) out.push(l[i]);
    return out;
  }
  if (name === "count" && n === 2) {
    let c = 0;
    for (let i = 0; i < l.length; i++) if (truthy(keys[i])) c++;
    return c;
  }
  if (name === "index" && n === 2) {
    for (let i = 0; i < l.length; i++) if (truthy(keys[i])) return i;
    return -1;
  }
  if (name === "sort" && (n === 2 || n === 3)) return sortBy(l, keys, args[2]?.[0] === "name" && args[2][1] === "desc");
  return undefined;
}

// Sorted by keys (keys[i] for items[i]): numbers first, by value; then the rest by their text
// (order), each worked out once; equal keys keep their order.
export function sortBy(items, keys, desc) {
  const n = items.length;
  // keys that are lists (`by [it.a, it.a - it.b]`): by the first, then the next, as `order`
  // (and bind.rs) compare them, not as their texts ("[10, 1]" before "[9, 1]")
  if (keys.some(Array.isArray)) {
    const at = Array.from(items.keys()).sort((a, b) => (desc ? order(keys[b], keys[a]) : order(keys[a], keys[b])) || a - b);
    return at.map((i) => items[i]);
  }
  // all texts without pairs or NUL: the engine's own sort on "text NUL place" (no comparator
  // called from here); for `desc` the place counts down, so after reversing equal keys keep order
  if (n > 1 && keys.every((k) => typeof k !== "number")) {
    const texts = keys.map(display);
    if (texts.every((t) => !PAIRS.test(t) && !t.includes("\0"))) {
      const w = String(n).length;
      const tagged = texts.map((t, i) => t + "\0" + String(desc ? n - 1 - i : i).padStart(w, "0"));
      tagged.sort();
      if (desc) tagged.reverse();
      return tagged.map((t) => {
        const i = Number(t.slice(t.lastIndexOf("\0") + 1));
        return items[desc ? n - 1 - i : i];
      });
    }
  }
  const isNum = keys.map((k) => typeof k === "number");
  const texts = keys.map((k, i) => (isNum[i] ? "" : display(k)));
  const plainText = texts.every((t) => !PAIRS.test(t));
  const cmp = (a, b) => {
    if (isNum[a] && isNum[b]) return keys[a] < keys[b] ? -1 : keys[a] > keys[b] ? 1 : 0;
    if (isNum[a]) return -1;
    if (isNum[b]) return 1;
    const x = texts[a], y = texts[b];
    return plainText ? (x < y ? -1 : x > y ? 1 : 0) : cmpText(x, y);
  };
  const at = Array.from(items.keys());
  at.sort((a, b) => (desc ? -cmp(a, b) : cmp(a, b)) || a - b);
  return at.map((i) => items[i]);
}

// Values of the item alone, per list and expression (see evaluate's "call").
const columns = new WeakMap();

// A list function's key or condition worked out over all the items at once: {s: one value for
// every item} or {c: a value per item}. A part that does not read the item is worked out once
// (so `show_debug and …` skips its right side for all items when false); a part of the item
// alone is kept per list and text (cols), so a toggle elsewhere does not work it out again.
// Gives what evaluating it per item gives (`and`/`or` work out both sides; nothing has effects).
const byColumnMemo = new WeakMap();
function byColumn(e) {
  let v = byColumnMemo.get(e);
  if (v !== undefined) return v;
  v = (() => {
    if (!Array.isArray(e)) return true;
    switch (e[0]) {
      case "num": case "bool": case "data": case "name": return true;
      case "text": return e[1].every((p) => typeof p === "string" || byColumn(p));
      case "field": case "neg": case "not": return byColumn(e[1]);
      case "index": return byColumn(e[1]) && byColumn(e[2]);
      case "bin": return byColumn(e[2]) && byColumn(e[3]);
      case "cond": return byColumn(e[1]) && byColumn(e[2]) && byColumn(e[3]);
      case "call":
        // a function over lists whose own items are `it` keeps the per-item way
        if ((LIST_FUNCTIONS.has(e[1]) || e[1] === "walk" || e[1] === "flatten" || e[1] === "map") && mentionsIt(e)) return false;
        return e[2].every(byColumn);
      default: return false;
    }
  })();
  byColumnMemo.set(e, v);
  return v;
}
const colAt = (c, i) => (c.c ? c.c[i] : c.s);
// Expressions cheap enough to compute directly per item: `fromEarlier` would spend more building
// a map of keys than reading a field or comparing it.
function isTrivialCol(e) {
  if (!Array.isArray(e)) return true;
  if (e[0] === "name" || e[0] === "num" || e[0] === "bool" || e[0] === "data") return true;
  if (e[0] === "field") return isTrivialCol(e[1]);
  if (e[0] === "not" || e[0] === "neg") return isTrivialCol(e[1]);
  if (e[0] === "bin" && (e[1] === "==" || e[1] === "!=" || e[1] === "<" || e[1] === "<=" || e[1] === ">" || e[1] === ">=" || e[1] === "and" || e[1] === "or")) {
    return isTrivialCol(e[2]) && isTrivialCol(e[3]);
  }
  return false;
}
function column(e, l, sc, cols) {
  if (!mentionsIt(e)) return { s: evaluate(e, sc) };
  // kept per list, text and the values of the other names it reads: a part a keystroke does not
  // touch (the level toggles beside a search) is not worked out again
  const free = freeOf(e);
  let key = exprText(e);
  for (const nm of free) key += "\0" + keyOfValue(evaluate(["name", nm], sc) ?? null);
  const kept = cols.get(key);
  if (kept) return kept;
  const c = (isTrivialCol(e) ? null : fromEarlier(e, key, l, sc, cols)) ?? columnNow(e, l, sc, cols);
  keep(cols, key, c);
  return c;
}
function keep(cols, key, c) {
  if (cols.size >= 64) cols.delete(cols.keys().next().value);
  cols.set(key, c);
}

// A list fetched again (a new array: `$log` read anew) is mostly the items it had: a part worked
// out for the list before is taken over for the items it still has (equal by value), and only the
// new or changed ones are worked out, as a list of their own.
const earlier = new WeakMap(); // cols -> {cols: the earlier list's, l: that list, at: Map | null}
const lastFor = new Map(); // a list's text (`$log`) -> the list last seen there
function linkEarlier(listExpr, l, cols) {
  const t = exprText(listExpr);
  const prev = lastFor.get(t);
  lastFor.set(t, l);
  if (lastFor.size > 256) lastFor.delete(lastFor.keys().next().value);
  if (!prev || prev === l) return;
  const pc = columns.get(prev);
  if (pc && pc.size) earlier.set(cols, { cols: pc, l: prev, at: null });
}
// an item's key for finding it in the earlier list: its own fields, a field holding an object by
// that object's identity (a JSON explorer's row holds its whole subtree: written out for every
// row of 20,000, the search lagged by seconds)
const idOfObj = (v) => {
  let id = objIds.get(v);
  if (id === undefined) objIds.set(v, (id = nextObjId++));
  return id;
};
const shallowKey = (x) => {
  const part = (v) => (v !== null && typeof v === "object" ? "\u0003" + idOfObj(v) : jsonOf(v));
  return Array.isArray(x) ? "[" + x.map(part).join(",") : "{" + Object.keys(x).map((k) => JSON.stringify(k) + ":" + part(x[k])).join(",");
};
// (kept per object: a list is matched as the new one, then again as the earlier one)
const keyOf = new WeakMap();
export const sameKey = (x) => {
  if (x === null || typeof x !== "object") return typeof x === "string" ? x : "\u0002" + jsonOf(x);
  // a walk's row: by what makes it (its fields' own keys would read its `dotted` and `preview`)
  if (x[WALK_KEY]) return x[WALK_KEY]();
  let k = keyOf.get(x);
  if (k === undefined) keyOf.set(x, (k = "\u0001" + shallowKey(x)));
  return k;
};
function fromEarlier(e, key, l, sc, cols) {
  const was = earlier.get(cols);
  const old = was?.cols.get(key);
  if (!old) return null;
  if (!old.c) return old;
  const n = l.length, wl = was.l;
  const out = new Array(n), unmatched = [];
  // detect a shifted window (rolling log dropping lines at the front)
  let shift = 0;
  if (n > 0 && wl.length > 0 && wl[0] !== l[0]) {
    const lim = Math.min(wl.length, 256);
    for (let d = 1; d < lim; d++) {
      if (wl[d] === l[0]) { shift = d; break; }
    }
  }
  for (let i = 0; i < n; i++) {
    const j = i + shift;
    if (j < wl.length && wl[j] === l[i] && old.c[j] !== undefined) out[i] = old.c[j];
    else unmatched.push(i);
  }
  if (!unmatched.length) return { c: out };
  // a few appended or changed items (e.g. a followed log adding 5 lines): compute them directly
  // instead of building a 10k-entry key map of the whole earlier list
  if (unmatched.length <= 64 || unmatched.length * 16 <= n) {
    const sub = columnNow(e, unmatched.map((i) => l[i]), sc, new Map());
    for (let k = 0; k < unmatched.length; k++) out[unmatched[k]] = colAt(sub, k);
    return { c: out };
  }
  const at = () => {
    if (!was.at) {
      was.at = new Map();
      for (let i = 0; i < wl.length; i++) {
        const k = sameKey(wl[i]);
        if (!was.at.has(k)) was.at.set(k, i);
      }
    }
    return was.at;
  };
  const missing = [];
  const mapAt = at();
  for (let k = 0; k < unmatched.length; k++) {
    const i = unmatched[k];
    const j = mapAt.get(sameKey(l[i]));
    if (j === undefined) missing.push(i);
    else out[i] = old.c[j];
  }
  if (missing.length > n / 2) return null;
  if (missing.length) {
    const sub = columnNow(e, missing.map((i) => l[i]), sc, new Map());
    for (let k = 0; k < missing.length; k++) out[missing[k]] = colAt(sub, k);
  }
  return { c: out };
}

// Columns to work out while the host is idle: warmUp(ms) does some, a chunk of items at a time
// sized to take about `ms` (never one whole long list in a frame); true while more are left.
let warm = [];
export function warmUp(ms) {
  const end = Date.now() + ms;
  while (warm.length && Date.now() < end) {
    const w = warm[0];
    const key = exprText(w.e);
    if (w.cols.has(key)) {
      warm.shift();
      continue;
    }
    w.out ??= new Array(w.l.length);
    w.at ??= 0;
    w.step ??= 256;
    const t = Date.now();
    const b = Math.min(w.l.length, w.at + w.step);
    const sub = columnNow(w.e, w.l.slice(w.at, b), w.sc, new Map());
    for (let i = w.at; i < b; i++) w.out[i] = colAt(sub, i - w.at);
    w.at = b;
    // the next chunk sized to about half the time asked (2× when quick, ½ when slow)
    const took = Date.now() - t;
    w.step = took < ms / 4 ? w.step * 2 : took > ms / 2 ? Math.max(16, w.step >> 1) : w.step;
    if (w.at >= w.l.length) {
      keep(w.cols, key, { c: w.out });
      warm.shift();
    }
  }
  if (warm.length > 64) warm = warm.slice(-64);
  return warm.length > 0;
}
const freeMemo = new WeakMap();
function freeOf(e) {
  let f = freeMemo.get(e);
  if (!f) freeMemo.set(e, (f = [...namesIn(e)].filter((n) => n !== "\0data")));
  return f;
}
function columnNow(e, l, sc, cols) {
  const n = l.length;
  const map = (f) => {
    const out = new Array(n);
    for (let i = 0; i < n; i++) out[i] = f(i);
    return { c: out };
  };
  switch (e[0]) {
    case "name":
      return { c: l };
    case "field": {
      const b = column(e[1], l, sc, cols);
      const f = e[2];
      return b.c ? map((i) => fieldOf(b.c[i], f)) : { s: fieldOf(b.s, f) };
    }
    case "index": {
      const k = column(e[2], l, sc, cols), b = column(e[1], l, sc, cols);
      // fast path: lookup by item key in a constant map state (e.g. `off[level]`)
      if (!b.c && k.c && isObj(b.s)) {
        const obj = b.s;
        if (Object.keys(obj).length === 0) return { s: null };
        const kc = k.c, out = new Array(n);
        for (let i = 0; i < n; i++) {
          const kv = kc[i];
          const kk = typeof kv === "string" ? kv : display(kv);
          out[i] = Object.prototype.hasOwnProperty.call(obj, kk) ? obj[kk] : null;
        }
        return { c: out };
      }
      return map((i) => {
        const x = colAt(b, i), key = colAt(k, i);
        if (Array.isArray(x)) {
          const j = asNum(key);
          return j >= 0 && Math.trunc(j) < x.length ? x[Math.trunc(j)] : null;
        }
        if (isObj(x)) {
          const kk = display(key);
          return Object.prototype.hasOwnProperty.call(x, kk) ? x[kk] : null;
        }
        return null;
      });
    }
    case "neg": {
      const a = column(e[1], l, sc, cols);
      return map((i) => -asNum(colAt(a, i)));
    }
    case "not": {
      const a = column(e[1], l, sc, cols);
      return map((i) => !truthy(colAt(a, i)));
    }
    case "text": {
      const ps = e[1].map((p) => (typeof p === "string" ? { s: p } : column(p, l, sc, cols)));
      return map((i) => {
        let t = "";
        for (let j = 0; j < ps.length; j++) {
          const p = colAt(ps[j], i);
          t += typeof e[1][j] === "string" ? p : display(p);
        }
        return t;
      });
    }
    case "bin": {
      const op = e[1];
      const a = column(e[2], l, sc, cols);
      if (op === "and" || op === "or") {
        if (!a.c) {
          const t = truthy(a.s);
          if (op === "and" ? !t : t) {
            // warm up item-only subexpressions (like `lower(it)`) in the skipped search branch
            // while idle so the first keystroke already has them
            const warmLater = (x) => {
              if (!Array.isArray(x) || typeof x[0] !== "string") return;
              if (itOnly(x) && !isTrivialCol(x)) {
                if (byColumn(x) && !cols.has(exprText(x))) warm.push({ e: x, l, sc, cols });
                return;
              }
              if (x[0] === "call") { for (const a of x[2]) warmLater(a); }
              else if (x[0] === "text") { for (const p of x[1]) if (Array.isArray(p)) warmLater(p); }
              else { for (let i = 1; i < x.length; i++) if (Array.isArray(x[i])) warmLater(x[i]); }
            };
            warmLater(e[3]);
            return { s: t };
          }
          const b = column(e[3], l, sc, cols);
          return b.c ? map((i) => truthy(b.c[i])) : { s: truthy(b.s) };
        }
        const b = column(e[3], l, sc, cols);
        return op === "and" ? map((i) => truthy(a.c[i]) && truthy(colAt(b, i))) : map((i) => truthy(a.c[i]) || truthy(colAt(b, i)));
      }
      const b = column(e[3], l, sc, cols);
      if (op === "==") return map((i) => same(colAt(a, i), colAt(b, i)));
      if (op === "!=") return map((i) => !same(colAt(a, i), colAt(b, i)));
      if (op === "??" || op === "+") return map((i) => binOp(op, colAt(a, i), colAt(b, i)));
      const f = BIN[op];
      return map((i) => f(asNum(colAt(a, i)), asNum(colAt(b, i))));
    }
    case "cond": {
      const c = column(e[2], l, sc, cols);
      if (!c.c) {
        // the branch not taken, when it reads only the item (another sort column): worked out
        // later, while the host is idle (warmUp), so choosing it is quick
        const later = (x) => {
          if (itOnly(x)) {
            if (byColumn(x) && !cols.has(exprText(x))) warm.push({ e: x, l, sc, cols });
          } else if (Array.isArray(x) && x[0] === "cond") {
            later(x[1]);
            later(x[3]);
          }
        };
        later(truthy(c.s) ? e[3] : e[1]);
        return column(truthy(c.s) ? e[1] : e[3], l, sc, cols);
      }
      const y = column(e[1], l, sc, cols), z = column(e[3], l, sc, cols);
      return map((i) => (truthy(c.c[i]) ? colAt(y, i) : colAt(z, i)));
    }
    case "call": {
      const args = e[2].map((a) => column(a, l, sc, cols));
      const name = e[1];
      // a search for one text in each item's: a loop of its own (an empty one holds for all)
      if ((name === "contains" || name === "starts" || name === "ends") && args.length === 2 && args[0].c && !args[1].c) {
        const t = display(args[1].s), c = args[0].c;
        if (t === "") return { s: true };
        const out = new Array(n);
        if (name === "contains") {
          const hk = exprText(e[2][0]);
          const prev = cols.lastContains?.get(hk);
          if (prev && prev.out.length === n && t.includes(prev.t)) {
            const p = prev.out;
            for (let i = 0; i < n; i++) out[i] = p[i] ? (typeof c[i] === "string" ? c[i] : display(c[i])).includes(t) : false;
          } else {
            for (let i = 0; i < n; i++) out[i] = (typeof c[i] === "string" ? c[i] : display(c[i])).includes(t);
          }
          (cols.lastContains ??= new Map()).set(hk, { t, out });
        } else if (name === "starts") {
          for (let i = 0; i < n; i++) out[i] = (typeof c[i] === "string" ? c[i] : display(c[i])).startsWith(t);
        } else {
          for (let i = 0; i < n; i++) out[i] = (typeof c[i] === "string" ? c[i] : display(c[i])).endsWith(t);
        }
        return { c: out };
      }
      if (args.length === 1 && args[0].c) {
        const c = args[0].c;
        if (name === "lower") {
          const out = new Array(n);
          for (let i = 0; i < n; i++) out[i] = (typeof c[i] === "string" ? c[i] : display(c[i])).toLowerCase();
          return { c: out };
        }
        if (name === "upper") {
          const out = new Array(n);
          for (let i = 0; i < n; i++) out[i] = (typeof c[i] === "string" ? c[i] : display(c[i])).toUpperCase();
          return { c: out };
        }
        if (name === "trim") {
          const out = new Array(n);
          for (let i = 0; i < n; i++) out[i] = (typeof c[i] === "string" ? c[i] : display(c[i])).replace(RUST_SPACE, "");
          return { c: out };
        }
        if (name === "string") {
          const out = new Array(n);
          for (let i = 0; i < n; i++) {
            const v = c[i];
            out[i] = v == null ? "null" : typeof v === "string" ? v : typeof v === "object" || typeof v === "number" ? jsonOf(v) : display(v);
          }
          return { c: out };
        }
      }
      if (name === "substring" && (args.length === 2 || args.length === 3) && args[0].c && !args[1].c && (args.length < 3 || !args[2].c)) {
        const c = args[0].c, from = countOf(args[1].s), hasTo = args.length === 3, to = hasTo ? countOf(args[2].s) : 0;
        const out = new Array(n);
        for (let i = 0; i < n; i++) {
          const s = typeof c[i] === "string" ? c[i] : display(c[i]);
          if (!PAIRS.test(s)) {
            const a = Math.min(from, s.length), b = hasTo ? Math.min(to, s.length) : s.length;
            out[i] = a < b ? s.slice(a, b) : "";
          } else {
            const cs = [...s];
            const a = Math.min(from, cs.length), b = hasTo ? Math.min(to, cs.length) : cs.length;
            out[i] = a < b ? cs.slice(a, b).join("") : "";
          }
        }
        return { c: out };
      }
      if (name === "when" || name === "past") sc.reads?.add("\0now");
      // one array for the values, refilled per item (plain keeps none of it)
      const k = args.length, vals = new Array(k), out = new Array(n);
      const cs = args.map((a) => a.c), ss = args.map((a) => a.s);
      for (let i = 0; i < n; i++) {
        for (let j = 0; j < k; j++) vals[j] = cs[j] ? cs[j][i] : ss[j];
        const p = plain(name, vals, sc.env);
        out[i] = p !== undefined ? p ?? null : numbers(name, vals.length === 1 && Array.isArray(vals[0]) ? vals[0].map(asNum) : vals.map(asNum));
      }
      return { c: out };
    }
  }
  // not by column (byColumn said so): item by item
  return map((i) => withIt(l[i], e, sc));
}
const itOnlyMemo = new WeakMap();
function itOnly(e) {
  let v = itOnlyMemo.get(e);
  if (v === undefined) itOnlyMemo.set(e, (v = mentionsIt(e) && namesIn(e).size === 0));
  return v;
}

// The list functions whose work is one value per item (its key or condition): worked out in
// steps, so a bind can stop when its time is spent and the next one go on.
const LATER = { later: true };
let deadline = 0;
// a walk stopped for time gave the rows it had: the tree is drawn, and bound again to go on
let partialBind = false;
function stepped(name, args) {
  const n = args.length;
  if (name === "filter" || name === "count" || name === "index" || name === "group") return n === 2;
  if (name === "sort") return n === 2 || n === 3;
  if (name === "unique") return n === 2;
  return (name === "sum" || name === "max" || name === "min") && n === 2 && mentionsIt(args[1]);
}

// A list's or object's members in short (a walk row's `preview`, as bind.rs `preview`)
function preview(x) {
  const short = (v) => {
    if (typeof v === "string") return chars(v) > 20 ? `"${[...v].slice(0, 20).join("")}…"` : `"${v}"`;
    if (Array.isArray(v)) return v.length ? "[…]" : "[]";
    if (isObj(v)) return Object.keys(v).length ? "{…}" : "{}";
    return v == null ? "null" : display(v);
  };
  const list = Array.isArray(x);
  const parts = list ? x.map(short) : Object.keys(x).sort(cmpText).map((k) => `${k}: ${short(x[k])}`);
  let s = list ? "[" : "{";
  for (let i = 0; i < parts.length; i++) {
    const piece = i > 0 ? `, ${parts[i]}` : parts[i];
    if (chars(s) + chars(piece) > 60) {
      s += i > 0 ? ", …" : "…";
      break;
    }
    s += piece;
  }
  return s + (list ? "]" : "}");
}

// walk(value[, open[, match[, order]]]) as rows (src/bind.rs `walk`), worked out with a stack
// of levels so it can stop when a bind's time is spent (LATER) and go on in the next bind from
// `st` (kept with the call): a walk of 5,000 rows never holds one bind up
const WALK_KEY = Symbol("walk row");
// walks going on over binds; `forgetUnfinished` drops them (a bind Herdr cut off may have stopped
// one mid-step: it starts again rather than going on from a state half changed)
const walking = new Set();
export function forgetUnfinished() {
  for (const w of walking) if (w.m.get(w.key) === w.e) w.m.delete(w.key);
  walking.clear();
  deadline = 0;
  partialBind = false;
}
// Compile a walk `open`/`match` (or list row condition) expression into a direct JS predicate
// over the row item, pre-evaluating constant subexpressions once.
function compileRowExpr(expr, sc, varName = "it", fallbackScope = null, fallbackPair = null) {
  const meta = { needsRow: false, needsPath: false };
  const isConst = (x) => !mentionsName(x, varName) && !exprText(x).includes('["fn"');
  const comp = (x) => {
    if (!Array.isArray(x)) return { k: true, v: x, f: () => x };
    if (isConst(x)) {
      const v = evaluate(x, sc);
      return { k: true, v, f: () => v };
    }
    switch (x[0]) {
      case "field":
        if (Array.isArray(x[1]) && x[1][0] === "name" && x[1][1] === varName) {
          const fld = x[2];
          if (fld === "path") meta.needsPath = true;
          if (fld === "dotted" || fld === "preview") meta.needsRow = true;
          return { f: (r) => fieldOf(r, fld) };
        }
        break;
      case "not": {
        const a = comp(x[1]);
        return { f: (r) => !truthy(a.f(r)) };
      }
      case "bin": {
        const op = x[1];
        if (op === "or") {
          const a = comp(x[2]);
          if (a.k) return truthy(a.v) ? { k: true, v: true, f: () => true } : comp(x[3]);
          const b = comp(x[3]);
          if (b.k && truthy(b.v)) return { k: true, v: true, f: () => true };
          if (b.k) return { f: (r) => truthy(a.f(r)) };
          return { f: (r) => truthy(a.f(r)) || truthy(b.f(r)) };
        }
        if (op === "and") {
          const a = comp(x[2]);
          if (a.k) return truthy(a.v) ? comp(x[3]) : { k: true, v: false, f: () => false };
          const b = comp(x[3]);
          if (b.k && !truthy(b.v)) return { k: true, v: false, f: () => false };
          if (b.k) return { f: (r) => truthy(a.f(r)) };
          return { f: (r) => truthy(a.f(r)) && truthy(b.f(r)) };
        }
        if (op === "==" || op === "!=") {
          const a = comp(x[2]), b = comp(x[3]), ne = op === "!=";
          if (b.k) {
            const bv = b.v;
            return { f: (r) => { const av = a.f(r); const eq = av === bv || same(av, bv); return ne ? !eq : eq; } };
          }
          if (a.k) {
            const av = a.v;
            return { f: (r) => { const bv = b.f(r); const eq = av === bv || same(av, bv); return ne ? !eq : eq; } };
          }
          return { f: (r) => { const eq = same(a.f(r), b.f(r)); return ne ? !eq : eq; } };
        }
        if (op === "<" || op === "<=" || op === ">" || op === ">=") {
          const a = comp(x[2]), b = comp(x[3]), fn = BIN[op];
          return { f: (r) => fn(asNum(a.f(r)), asNum(b.f(r))) };
        }
        break;
      }
      case "index": {
        const b = comp(x[1]), k = comp(x[2]);
        if (b.k && isObj(b.v)) {
          const obj = b.v;
          if (Object.keys(obj).length === 0) return { k: true, v: null, f: () => null };
          return {
            f: (r) => {
              const kv = k.f(r);
              return fieldOf(obj, typeof kv === "string" ? kv : display(kv));
            },
          };
        }
        break;
      }
      case "call": {
        const nm = x[1], ca = x[2];
        if (ca.length === 1) {
          if (nm === "lower") { const a = comp(ca[0]); return { f: (r) => { const v = a.f(r); return (typeof v === "string" ? v : display(v)).toLowerCase(); } }; }
          if (nm === "upper") { const a = comp(ca[0]); return { f: (r) => { const v = a.f(r); return (typeof v === "string" ? v : display(v)).toUpperCase(); } }; }
          if (nm === "trim") { const a = comp(ca[0]); return { f: (r) => { const v = a.f(r); return (typeof v === "string" ? v : display(v)).replace(RUST_SPACE, ""); } }; }
          if (nm === "string") { const a = comp(ca[0]); return { f: (r) => { const v = a.f(r); return v == null ? "null" : typeof v === "string" ? v : typeof v === "object" || typeof v === "number" ? jsonOf(v) : display(v); } }; }
          if (nm === "len") { const a = comp(ca[0]); return { f: (r) => { const v = a.f(r); return Array.isArray(v) ? v.length : typeof v === "string" ? chars(v) : 0; } }; }
        }
        if (ca.length === 2 && (nm === "contains" || nm === "starts" || nm === "ends")) {
          const b = comp(ca[1]);
          if (b.k) {
            const needle = display(b.v);
            if (needle === "") return { k: true, v: true, f: () => true };
            const a = comp(ca[0]);
            if (nm === "contains") return { f: (r) => { const v = a.f(r); return (typeof v === "string" ? v : display(v)).includes(needle); } };
            if (nm === "starts") return { f: (r) => { const v = a.f(r); return (typeof v === "string" ? v : display(v)).startsWith(needle); } };
            return { f: (r) => { const v = a.f(r); return (typeof v === "string" ? v : display(v)).endsWith(needle); } };
          }
        }
        break;
      }
    }
    meta.needsRow = true;
    meta.needsPath = true;
    if (varName === "it") return { f: (r) => withIt(r, x, sc) };
    return { f: (r) => { fallbackPair[1] = r; return evaluate(x, fallbackScope); } };
  };
  const compiled = comp(expr);
  return { fn: compiled.f, ...meta };
}
const escapePart = (k) => (k.indexOf("~") < 0 && k.indexOf("/") < 0 ? k : k.replaceAll("~", "~0").replaceAll("/", "~1"));
const dottedPiece = (base, key, part) => (typeof key === "number" ? `${base}[${part}]` : !/^[A-Za-z_][A-Za-z0-9_]*$/.test(key) ? `${base}["${key.replaceAll("\\", "\\\\").replaceAll('"', '\\"')}"]` : base ? `${base}.${key}` : key);
const dottedOfHolder = (h) => (!h ? "" : h.row ? h.row.dotted : dottedPiece(dottedOfHolder(h.parent), h.key, h.part));
const S_PART = Symbol("part"), S_VAL = Symbol("val"), S_DOT = Symbol("dot"), S_ISC = Symbol("isc"), S_DD = Symbol("dd"), S_PR = Symbol("pr");
class WalkRow {
  constructor(key, part, here, path, depth, kind, value, kids, x, dotHolder, isC) {
    this.key = key;
    this.path = here;
    this.parent = path;
    this.depth = depth;
    this.kind = kind;
    this.value = value;
    this.kids = kids;
    this.open = false;
    this.hit = false;
    this[S_PART] = part;
    this[S_VAL] = x;
    this[S_DOT] = dotHolder;
    this[S_ISC] = isC;
  }
  [WALK_KEY]() {
    return `\u0004${this.path}\u0001${this.open}\u0001${this.hit}\u0001${this.kids}\u0001${typeof this.value}:${this.value}`;
  }
  get dotted() {
    let d = this[S_DD];
    if (d === undefined) this[S_DD] = d = dottedPiece(dottedOfHolder(this[S_DOT]), this.key, this[S_PART]);
    return d;
  }
  get preview() {
    if (!this[S_ISC]) return undefined;
    let p = this[S_PR];
    if (p === undefined) this[S_PR] = p = preview(this[S_VAL]);
    return p;
  }
}
const plainObj = (v) => (v instanceof WalkRow ? (v[S_ISC] ? { ...v, dotted: v.dotted, preview: v.preview } : { ...v, dotted: v.dotted }) : v);
export const fieldOf = (b, f) => {
  if (!isObj(b)) return null;
  if (b instanceof WalkRow) {
    if (f === "dotted") return b.dotted;
    if (f === "preview") return b[S_ISC] ? b.preview : null;
  }
  return Object.prototype.hasOwnProperty.call(b, f) ? b[f] : null;
};
function makeWalkRow(key, part, here, path, depth, kind, value, kids, x, dotHolder, isContainer) {
  return new WalkRow(key, part, here, path, depth, kind, value, kids, x, dotHolder, isContainer);
}
function walkRows(args, sc, st) {
  const n = args.length;
  // a match of `true` (written, or worked out without `it`: `q == ""`) is no search
  // (or an `or` with such a side: `q == "" or contains(…it…)` while q is empty, as bind.rs)
  const trueWithoutIt = (x) => ((x?.[0] === "bool" || x?.[0] === "known") && x[1] === true) || (x?.[0] === "bin" && x[1] === "or" && (trueWithoutIt(x[2]) || trueWithoutIt(x[3]))) || (!mentionsName(x, "it") && !exprText(x).includes('["fn"') && evaluate(x, sc) === true);
  const all = n >= 3 && trueWithoutIt(args[2]);
  const search = n >= 3 && !all, opened = n >= 2 && (n === 2 || all);
  const compiledMatch = search ? compileRowExpr(args[2], sc) : null;
  const compiledOpen = !search && opened ? compileRowExpr(args[1], sc) : null;
  const matchFn = compiledMatch?.fn;
  const openFn = compiledOpen?.fn;
  const needsRow = !!compiledMatch?.needsRow;
  const needsPath = !!compiledMatch?.needsPath;
  const ordered = n === 4;
  return walkCore(st, () => (args[0] ? evaluate(args[0], sc) : null), search, opened, matchFn, openFn, needsRow, needsPath, ordered, ordered ? (r) => withIt(r, args[3], sc) : null);
}

// The walk itself, its match, open and order worked out by the functions given (bind.js's from
// the IR, a compiled widget's its own): `st` how far it got, `value()` what is walked.
export function walkCore(st, value, search, opened, matchFn, openFn, needsRow, needsPath, ordered, orderFn) {

  // Frame for streaming traversal (when `n !== 4`: no custom sort order) — avoids allocating
  // row objects and `Object.defineProperty` descriptors for pruned or non-matching nodes.
  const streamFrame = (v, xKeys, path, depth, dotHolder, parent) => {
    const isArr = Array.isArray(v);
    const keys = isArr ? null : (xKeys ?? (isObj(v) ? Object.keys(v) : []));
    const len = isArr ? v.length : keys.length;
    return { v, isArr, keys, len, i: 0, path, depth, dotHolder, parent, any: false };
  };
  // Sorted level (when `n === 4`: custom `order` expression)
  const sortedFrame = (v, path, depth, dotHolder, parent) => {
    const keep = search ? st.keep : null;
    const members = [];
    if (Array.isArray(v)) {
      for (let i = 0; i < v.length; i++) {
        const part = String(i), here = `${path}/${part}`;
        if (keep && !keep.has(here)) continue;
        members.push([i, part, here, v[i]]);
      }
    } else if (isObj(v)) {
      const ks = Object.keys(v);
      for (let i = 0; i < ks.length; i++) {
        const k = ks[i], part = escapePart(k), here = `${path}/${part}`;
        if (keep && !keep.has(here)) continue;
        members.push([k, part, here, v[k]]);
      }
    }
    let rows = members.map(([key, part, here, x]) => {
      const list = Array.isArray(x), obj = !list && isObj(x);
      const kind = list ? "list" : obj ? "object" : typeof x === "string" ? "text" : typeof x === "number" ? "number" : typeof x === "boolean" ? "bool" : "null";
      const kids = list ? x.length : obj ? Object.keys(x).length : 0;
      const row = makeWalkRow(key, part, here, path, depth, kind, list || obj ? null : x ?? null, kids, x, dotHolder, list || obj);
      return [row, x, kids, here, { row }];
    });
    const keyed = rows.map((r) => [orderFn(r[0]), r]);
    keyed.sort((p, q) => order(p[0], q[0]));
    rows = keyed.map((p) => p[1]);
    return { rows, i: 0, depth, parent, any: false };
  };

  if (!st.stack) {
    st.out = [];
    const v = value();
    st.stack = [ordered ? sortedFrame(v, "", 0, null, null) : streamFrame(v, null, "", 0, null, null)];
  }
  const { out, stack } = st;
  const keep = search ? st.keep : null;
  const scratch = { key: null, path: "", parent: "", depth: 0, kind: "", value: null, kids: 0 };
  let count = 0;

  if (ordered) {
    while (stack.length) {
      if ((++count & 63) === 0 && deadline && Date.now() > deadline) throw LATER;
      const f = stack[stack.length - 1];
      if (f.i >= f.rows.length) {
        stack.pop();
        const p = f.parent;
        if (p) {
          if (p.hit || f.any) {
            p.row.open = f.any;
            stack[stack.length - 1].any = true;
          } else out.length = p.at;
        }
        continue;
      }
      const [row, x, kids, here, dotHolder] = f.rows[f.i++];
      if (search) {
        const hit = truthy(matchFn(row));
        row.hit = hit;
        const at = out.length;
        out.push(row);
        if (kids > 0 && f.depth < MAX_DEPTH) stack.push(sortedFrame(x, here, f.depth + 1, dotHolder, { row, hit, at }));
        else if (hit) {
          row.open = false;
          f.any = true;
        } else out.length = at;
        continue;
      }
      row.open = !opened || truthy(openFn(row));
      row.hit = false;
      out.push(row);
      f.any = true;
      if (row.open && kids > 0 && f.depth < MAX_DEPTH) stack.push(sortedFrame(x, here, f.depth + 1, dotHolder, null));
    }
    return out;
  }

  while (stack.length) {
    if ((++count & 63) === 0 && deadline && Date.now() > deadline) throw LATER;
    const f = stack[stack.length - 1];
    if (f.i >= f.len) {
      stack.pop();
      // under a search: the row over this level stays when it matched or a row under it did
      const p = f.parent;
      if (p) {
        if (p.hit || f.any) {
          const row = p.row ?? makeWalkRow(p.key, p.part, p.here, p.path, p.depth, p.kind, null, p.kids, p.x, p.parentDot, true);
          row.open = f.any;
          row.hit = p.hit;
          p.dotHolder.row = row;
          out[p.at] = row;
          stack[stack.length - 1].any = true;
        } else out.length = p.at;
      }
      continue;
    }
    const idx = f.i++;
    const key = f.isArr ? idx : f.keys[idx];
    let part = null, here = null;
    if (keep) {
      part = f.isArr ? String(idx) : escapePart(key);
      here = `${f.path}/${part}`;
      if (!keep.has(here)) continue;
    }
    const x = f.v[key];
    const list = Array.isArray(x);
    const obj = !list && isObj(x);
    const xKeys = obj ? Object.keys(x) : null;
    const kids = list ? x.length : obj ? xKeys.length : 0;
    const kind = list ? "list" : obj ? "object" : typeof x === "string" ? "text" : typeof x === "number" ? "number" : typeof x === "boolean" ? "bool" : "null";
    if (search) {
      let row = null;
      let hit;
      if (needsRow) {
        if (part === null) { part = f.isArr ? String(idx) : escapePart(key); here = `${f.path}/${part}`; }
        row = makeWalkRow(key, part, here, f.path, f.depth, kind, list || obj ? null : x ?? null, kids, x, f.dotHolder, list || obj);
        hit = truthy(matchFn(row));
      } else {
        scratch.key = key;
        if (needsPath) {
          if (part === null) { part = f.isArr ? String(idx) : escapePart(key); here = `${f.path}/${part}`; }
          scratch.path = here;
        }
        scratch.parent = f.path;
        scratch.depth = f.depth;
        scratch.kind = kind;
        scratch.value = list || obj ? null : x ?? null;
        scratch.kids = kids;
        hit = truthy(matchFn(scratch));
      }
      if (kids > 0 && f.depth < MAX_DEPTH) {
        if (part === null) { part = f.isArr ? String(idx) : escapePart(key); here = `${f.path}/${part}`; }
        const at = out.length;
        out.push(row);
        const childDot = { row, parent: f.dotHolder, key, part };
        stack.push(streamFrame(x, xKeys, here, f.depth + 1, childDot, { row, key, part, here, path: f.path, depth: f.depth, kind, kids, x, parentDot: f.dotHolder, dotHolder: childDot, hit, at }));
      } else if (hit) {
        if (part === null) { part = f.isArr ? String(idx) : escapePart(key); here = `${f.path}/${part}`; }
        if (!row) row = makeWalkRow(key, part, here, f.path, f.depth, kind, list || obj ? null : x ?? null, kids, x, f.dotHolder, list || obj);
        row.open = false;
        row.hit = true;
        out.push(row);
        f.any = true;
      }
      continue;
    }
    if (part === null) { part = f.isArr ? String(idx) : escapePart(key); here = `${f.path}/${part}`; }
    const row = makeWalkRow(key, part, here, f.path, f.depth, kind, list || obj ? null : x ?? null, kids, x, f.dotHolder, list || obj);
    row.open = !opened || truthy(openFn(row));
    row.hit = false;
    out.push(row);
    f.any = true;
    if (row.open && kids > 0 && f.depth < MAX_DEPTH) stack.push(streamFrame(x, xKeys, here, f.depth + 1, { row }, null));
  }
  return out;
}

// A walk's match as a narrowing search: or/and of `contains(…it…, needle)` and parts without
// `it`; their values now (null when the match is any other form)
function narrowingOf(expr, sc) {
  const needles = [], fixed = [];
  const ok = (x) => {
    if (!mentionsName(x, "it")) {
      fixed.push(jsonOf(evaluate(x, sc)));
      return true;
    }
    if (x?.[0] === "bin" && (x[1] === "or" || x[1] === "and")) return ok(x[2]) && ok(x[3]);
    // a part of the item alone (`it.kind == "text"`): the same for both searches
    if (!JSON.stringify(x).includes('["fn"') && [...namesIn(x)].every((n) => n === "it")) return true;
    if (x?.[0] === "call" && x[1] === "contains" && x[2]?.length === 2 && !mentionsName(x[2][1], "it")) {
      needles.push(display(evaluate(x[2][1], sc)));
      return true;
    }
    return false;
  };
  return ok(expr) ? { text: JSON.stringify(expr), needles, fixed } : null;
}
// whether a search matches only what an earlier one did: each needle holds the earlier one
// (contains(x, "sc") implies contains(x, "s")), the rest the same
function narrows(was, now) {
  return was.needles.length === now.needles.length && was.fixed.length === now.fixed.length && was.fixed.every((f, i) => f === now.fixed[i]) && was.needles.every((n, i) => now.needles[i].includes(n));
}

// A call to one of the widget's `fn`s (`["ucall", name, args, {f}]`, linked by `linkFns`): its
// body worked out with only its parameters in scope, the arguments' values (no data, states, loop
// names or `it` from the caller).
function userCall(f, args, sc) {
  const locals = f.params.map((p, i) => [p, evaluate(args[i], sc) ?? null]);
  return evaluate(f.body, { data: {}, states: {}, env: sc.env, locals, loops: [], keys: [], timers: [], whens: [], cache: null, reads: null, its: [] });
}
// Marks each call to a `fn` in the IR as one (once per IR): the fn rides along out of sight of
// the walkers that read an expression's names or text.
const linkedIrs = new WeakSet();
function linkFns(ir) {
  if (!ir?.fns?.length || linkedIrs.has(ir)) return;
  linkedIrs.add(ir);
  const byName = new Map();
  const link = (x) => {
    if (!x || typeof x !== "object") return;
    if (Array.isArray(x)) {
      if (x[0] === "call" && byName.has(x[1])) {
        x[0] = "ucall";
        x[3] = Object.defineProperty({}, "f", { value: byName.get(x[1]), enumerable: false });
      }
      x.forEach(link);
    } else Object.values(x).forEach(link);
  };
  for (const f of ir.fns) {
    link(f.body);
    byName.set(f.name, f);
  }
  link(ir.root);
}

function call(name, args, sc) {
  // walk's rows, kept per value walked (the same object: the same data) and the values its
  // `open` reads: the same array each bind, so a filter over them goes on where it stopped
  if (name === "walk" && args.length >= 1) {
    const v = evaluate(args[0], sc);
    if (v && typeof v === "object") {
      const key = rememberKey(args, sc);
      let m = remembered.get(v);
      if (!m) remembered.set(v, (m = new Map()));
      let e = m.get(key);
      if (e && !e.st) return e.value;
      if (!e) {
        // (a big document's walks kept fewer: each search typed is one, 20,000 rows each)
        while (m.size >= (m.big ? 3 : 16)) m.delete(m.keys().next().value);
        m.set(key, (e = { st: {} }));
        walking.add({ m, key, e });
      }
      // a search whose query only grew since the last (each `contains`'s needle holds the last
      // one, the rest the same): the rows the last kept are all it can keep (typing "score" walks
      // 20,000 rows for "s" only)
      const narrow = args.length >= 3 ? narrowingOf(args[2], sc) : null;
      const last = narrow && m.lastSearch;
      if (!e.st.stack && last && last.text === narrow.text && narrows(last, narrow)) e.st.keep = last.keep;
      // walked over several binds when it takes long: `st` is how far it got
      let value;
      try {
        value = walkRows([["list", v], ...args.slice(1)], sc, e.st);
      } catch (err) {
        if (err !== LATER || !e.st.stack) throw err;
        // its time spent: the rows decided so far, drawn now (the last query's rows gone at
        // once, not left under the new one for a second); the bind finishes with the rest of the
        // widget, `unfinished` but `drawable`, and the next goes on with the walk
        const undecided = Math.min(e.st.out.length, ...e.st.stack.map((f) => f.parent?.at ?? Infinity));
        partialBind = true;
        deadline = 0;
        return e.st.out.slice(0, undecided);
      }
      delete e.st;
      for (const w of walking) if (w.e === e) walking.delete(w);
      e.value = value;
      if (value.length > 2000) m.big = true;
      if (narrow) m.lastSearch = { ...narrow, keep: new Set(value.map((r) => r.path)) };
      return value;
    }
  }
  // `map` over a long list kept per list and the values it reads (a table parsed from 700 lines
  // once, not on every click)
  if ((name === "map" && args.length === 2) || (name === "lanes" && args.length === 3)) {
    const l = args[0] ? evaluate(args[0], sc) : null;
    if (Array.isArray(l) && l.length >= 64) {
      const key = rememberKey(args, sc, name);
      let m = remembered.get(l);
      if (!m) remembered.set(l, (m = new Map()));
      const e = m.get(key);
      if (e) return e.value;
      if (m.size >= 16) m.delete(m.keys().next().value);
      // a list that only grew (a log read again with lines added): the new items mapped onto
      // what the last one gave
      const last = name === "map" ? mapsBefore.get(key) : null;
      let value;
      if (last && l.length >= last.src.length && sameStart(last.src, l)) value = last.value.concat(callNow(name, [["list", l.slice(last.src.length)], ...args.slice(1)], sc));
      else value = callNow(name, [["list", l], ...args.slice(1)], sc);
      m.set(key, { value });
      if (name === "map") {
        mapsBefore.delete(key);
        mapsBefore.set(key, { src: l, value });
        if (mapsBefore.size > 64) mapsBefore.delete(mapsBefore.keys().next().value);
      }
      return value;
    }
  }
  if (LIST_FUNCTIONS.has(name) && args.length >= 2) {
    const l = args[0] ? evaluate(args[0], sc) : null;
    if (Array.isArray(l) && l.length >= 64) {
      const key = rememberKey(args, sc, name);
      let m = remembered.get(l);
      if (!m) remembered.set(l, (m = new Map()));
      let e = m.get(key);
      if (e && !e.partial) return e.value;
      if (!e) {
        if (m.size >= 16) m.delete(m.keys().next().value);
        if (!stepped(name, args)) {
          const value = callNow(name, [["list", l], ...args.slice(1)], sc);
          m.set(key, { value });
          return value;
        }
        m.set(key, (e = { partial: true, i: 0, keys: new Array(l.length) }));
      }
      let cols = columns.get(l);
      if (!cols) {
        columns.set(l, (cols = new Map()));
        linkEarlier(args[0], l, cols);
      }
      // the key or condition worked out over the whole list at once, when it can be
      if (e.i === 0 && byColumn(args[1])) {
        const c = column(args[1], l, sc, cols);
        e.keys = c.c ?? new Array(l.length).fill(c.s);
        e.i = l.length;
      }
      const was = sc.place;
      const place = (sc.place = { cols, n: l.length, i: 0, depth: (sc.its?.length ?? 0) + 1 });
      try {
        for (; e.i < l.length; e.i++) {
          place.i = e.i;
          e.keys[e.i] = withIt(l[e.i], args[1], sc);
          if ((e.i & 127) === 127 && deadline && Date.now() > deadline) {
            e.i++;
            throw LATER;
          }
        }
      } finally {
        sc.place = was;
      }
      let value = finish(name, l, e.keys, args);
      if (value !== undefined) {
        m.set(key, { value });
        return value;
      }
      // the same function over the items' places, each item's value already known
      const at = Array.from(l.keys());
      const r = callNow(name, [["list", at], ["known", e.keys], ...args.slice(2)], sc);
      if (name === "filter" || name === "sort" || name === "unique") value = r.map((i) => l[i]);
      else if (name === "group") value = r.map((g) => ({ ...g, items: g.items.map((i) => l[i]) }));
      else value = r;
      m.set(key, { value });
      return value;
    }
  }
  return callNow(name, args, sc);
}

function callNow(name, args, sc) {
  if (name === "when" || name === "past") sc.reads?.add("\0now");
  const list = (i) => {
    const v = args[i] ? evaluate(args[i], sc) : null;
    return Array.isArray(v) ? v : [];
  };
  const n = args.length;
  // the list functions: their later arguments are worked out for each item, as `it`
  if (name === "filter" && n === 2) return list(0).filter((x) => truthy(withIt(x, args[1], sc)));
  if (name === "map" && n === 2) return list(0).map((x) => withIt(x, args[1], sc) ?? null);
  if (name === "count" && n === 2) return list(0).filter((x) => truthy(withIt(x, args[1], sc))).length;
  if (name === "index" && n === 2) return list(0).findIndex((x) => truthy(withIt(x, args[1], sc)));
  if (name === "sort" && (n === 2 || n === 3)) {
    const desc = args[2]?.[0] === "name" && args[2][1] === "desc";
    const items = list(0);
    return sortBy(items, items.map((x) => withIt(x, args[1], sc)), desc);
  }
  if (name === "unique" && (n === 1 || n === 2)) {
    const seen = new Set();
    return list(0).filter((x) => {
      const k = jsonOf(n === 2 ? withIt(x, args[1], sc) : x);
      if (seen.has(k)) return false;
      seen.add(k);
      return true;
    });
  }
  // intervals packed in lanes, a row per item in order (as bind.rs funcs::pack): each in the
  // lowest lane free at its start; `lanes` all use, `of` its group of overlapping ones uses
  if (name === "pack" && n === 3) {
    const items = list(0);
    const spans = items.map((x) => {
      const s = asNum(withIt(x, args[1], sc));
      return [s, Math.max(s, asNum(withIt(x, args[2], sc)))];
    });
    const order = spans.map((_, i) => i).sort((a, b) => spans[a][0] - spans[b][0] || a - b);
    const lane = new Array(items.length).fill(0), of = new Array(items.length).fill(1), ends = [];
    let group = [], groupEnd = -Infinity, groupLanes = 0, lanes = 0;
    for (const i of order) {
      const [s, e] = spans[i];
      if (s >= groupEnd && group.length) {
        for (const j of group) of[j] = groupLanes;
        group = [];
        groupLanes = 0;
      }
      let l = ends.findIndex((x) => x <= s);
      if (l < 0) l = ends.length;
      ends[l] = e;
      lane[i] = l;
      group.push(i);
      groupEnd = group.length === 1 ? e : Math.max(groupEnd, e);
      groupLanes = Math.max(groupLanes, l + 1);
      lanes = Math.max(lanes, l + 1);
    }
    for (const j of group) of[j] = groupLanes;
    return items.map((item, i) => ({ item, lane: lane[i], lanes, of: of[i] }));
  }
  // a commit graph's lanes, a row per commit (as bind.rs funcs::lanes)
  if (name === "lanes" && n === 3) {
    const items = list(0);
    const ids = items.map((x) => display(withIt(x, args[1], sc)));
    const parents = items.map((x) => {
      const v = withIt(x, args[2], sc);
      return Array.isArray(v) ? v.map(display).filter((p) => p !== "") : v == null ? [] : display(v).split(/\s+/).filter(Boolean);
    });
    const rows = lanesOf(ids, parents);
    const width = Math.max(1, ...rows.map((r) => r.used));
    return items.map((item, i) => ({ item, col: rows[i].col, color: rows[i].color, width, lines: rows[i].lines }));
  }
  // rows of pictures as wide as the room (as bind.rs justify)
  if (name === "justify" && n === 5) {
    const items = list(0);
    const ratios = items.map((x) => {
      const r = asNum(withIt(x, args[1], sc));
      return Number.isFinite(r) && r > 0 ? r : 1;
    });
    const room = Math.max(1, asNum(evaluate(args[2], sc))), height = Math.max(1, asNum(evaluate(args[3], sc))), gap = Math.max(0, asNum(evaluate(args[4], sc)));
    const rows = [];
    let start = 0;
    while (start < items.length) {
      let end = start, sum = 0, h = height, full = false;
      while (end < items.length) {
        sum += ratios[end];
        end++;
        const fit = (room - gap * (end - start - 1)) / sum;
        if (fit <= height) {
          h = Math.max(1, Math.floor(fit));
          full = true;
          break;
        }
      }
      const inner = room - gap * (end - start - 1);
      const cells = [];
      let used = 0;
      for (let i = start; i < end; i++) {
        const w = full && i === end - 1 ? Math.max(1, inner - used) : Math.max(1, Math.floor(ratios[i] * h));
        used += w;
        cells.push({ item: items[i], w, h });
      }
      rows.push({ items: cells, h });
      start = end;
    }
    return rows;
  }
  // a lookup: each item under its key's text (the first of a key; bind.rs the same)
  if (name === "by" && n === 2) {
    const m = {};
    for (const x of list(0)) {
      const k = display(withIt(x, args[1], sc));
      if (!Object.hasOwn(m, k)) m[k] = x;
    }
    return m;
  }
  if (name === "group" && n === 2) {
    const groups = [], at = new Map();
    for (const x of list(0)) {
      const k = withIt(x, args[1], sc), j = jsonOf(k);
      if (!at.has(j)) {
        at.set(j, groups.length);
        groups.push({ key: k, count: 0, items: [] });
      }
      const g = groups[at.get(j)];
      g.items.push(x);
      g.count++;
    }
    return groups;
  }
  // walk(value[, open[, match]]): a row per member of any JSON value, at every depth; with
  // `match` only the rows it holds for and their ancestors, open (src/bind.rs `walk`)
  // a match of `true` is no search (`open` used); a fourth: each level's order (`it` a row)
  if (name === "walk" && n >= 1 && n <= 4) return walkRows(args, sc, {});
  // a list of lists as one list (bind.rs the same)
  if (name === "flatten" && n === 1) return list(0).flatMap((x) => (Array.isArray(x) ? x : [x]));
  if (name === "flatten" && (n === 2 || n === 3)) {
    const out = [];
    const walk = (nodes, depth) => {
      for (const node of nodes) {
        const k = withIt(node, args[1], sc);
        const kids = Array.isArray(k) ? k : [];
        const open = n < 3 || truthy(withIt(node, args[2], sc));
        out.push({ ...(isObj(node) ? node : { value: node }), depth, kids: kids.length, open });
        if (open && depth < MAX_DEPTH) walk(kids, depth + 1);
      }
    };
    walk(list(0), 0);
    return out;
  }
  if ((name === "sum" || name === "max" || name === "min") && n === 2 && (mentionsIt(args[1]) || args[1][0] === "known")) return numbers(name, list(0).map((x) => asNum(withIt(x, args[1], sc))));
  const vals = args.map((a) => evaluate(a, sc));
  const p = plain(name, vals, sc.env);
  if (p !== undefined) return p;
  return numbers(name, vals.length === 1 && Array.isArray(vals[0]) ? vals[0].map(asNum) : vals.map(asNum));
}

const num = (x, sc) => (x == null ? undefined : asNum(evaluate(x, sc)));

// ---------------------------------------------------------------- code colouring
// diff-js's tokenizer (src/highlight.rs has the same): one line at a time, nothing carried
// between lines; runs of [text, tone], tone "" for plain.

const words = (s) => new Set(s.split(" "));
const C_LIKE = "if else for while do switch case default break continue return goto sizeof struct union enum typedef static const extern inline void int char short long float double unsigned signed bool true false NULL";
const LANGS = {
  js: { kw: words("const let var function return if else for while do switch case default break continue new delete typeof instanceof in of class extends super this import export from as async await yield try catch finally throw null undefined true false void static get set interface type enum implements private public protected readonly declare namespace keyof"), line: "//", block: true, quotes: "\"'`", types: true },
  rs: { kw: words("fn let mut const static if else match for while loop break continue return struct enum impl trait pub use mod crate self Self super as in where move ref async await dyn unsafe extern type true false Some None Ok Err"), line: "//", block: true, quotes: "\"", types: true },
  py: { kw: words("def class return if elif else for while break continue pass import from as with try except finally raise lambda yield global nonlocal assert del in is not and or None True False async await self"), line: "#", block: false, quotes: "\"'", types: true },
  go: { kw: words("func package import var const type struct interface map chan go defer select return if else for range switch case default break continue fallthrough goto nil true false"), line: "//", block: true, quotes: "\"'`", types: true },
  c: { kw: words(C_LIKE + " class public private protected virtual override namespace using template typename new delete this nullptr auto final package import extends implements throws throw try catch finally"), line: "//", block: true, quotes: "\"'", types: true },
  sh: { kw: words("if then else elif fi for in do done while until case esac function return local export readonly set unset exit echo true false"), line: "#", block: false, quotes: "\"'", types: false },
  css: { kw: words("important media import from to"), line: null, block: true, quotes: "\"'", types: false },
  data: { kw: words("true false null yes no"), line: "#", block: false, quotes: "\"'", types: false },
};
const EXT = {
  js: "js", mjs: "js", cjs: "js", jsx: "js", ts: "js", tsx: "js", mts: "js", rs: "rs", py: "py", go: "go",
  c: "c", h: "c", cc: "c", cpp: "c", hpp: "c", cxx: "c", java: "c", kt: "c", cs: "c", swift: "c", dart: "c",
  sh: "sh", bash: "sh", zsh: "sh", css: "css", scss: "css", json: "data", toml: "data", yaml: "data", yml: "data", ini: "data",
  javascript: "js", typescript: "js", rust: "rs", python: "py", golang: "go", "c++": "c", kotlin: "c", csharp: "c", shell: "sh", console: "sh",
};
const CONSTANTS = words("true false null undefined None True False nil NULL nullptr Some Ok Err self this");
const PUNCT = "{}[]()<>=+-*/%!&|^~?:;,.@#\\";
const MAX_LINE = 2000;

function languageOf(path) {
  const name = path.slice(path.lastIndexOf("/") + 1).toLowerCase();
  if (name === "makefile" || name === "dockerfile") return LANGS.sh;
  // a file name's extension, or a language's name as a code fence gives it (```py, ```rust)
  const dot = name.lastIndexOf(".");
  const ext = dot >= 0 ? name.slice(dot + 1) : name.replace(RUST_SPACE, "");
  return Object.hasOwn(EXT, ext) ? LANGS[EXT[ext]] ?? null : null;
}

const isAsciiDigit = (c) => c >= "0" && c <= "9";
const isWordChar = (c) => (c >= "a" && c <= "z") || (c >= "A" && c <= "Z") || isAsciiDigit(c) || c === "_" || c === "$" || c.codePointAt(0) > 0x7f;
const isBlank = (s) => s.replace(RUST_SPACE, "") === "";
const LEAD_SPACE = new RegExp(RUST_SPACE.source.split("|")[0]);

// A line's coloured runs [{text, tone?}], or null (no known language, or too long).
// set while a row is bound only to be measured: colours do not change a line's height
let measuringRow = false;
export function highlight(text, path) {
  if (measuringRow) return null;
  const lang = languageOf(path);
  if (!lang) return null;
  const c = [...text];
  if (c.length > MAX_LINE) return null;
  const out = [];
  const add = (kind, s) => {
    if (!s) return;
    const last = out[out.length - 1];
    if (last && (last[1] === kind || isBlank(s))) last[0] += s;
    else out.push([s, kind]);
  };
  const t = text.replace(LEAD_SPACE, "");
  if (lang.block && (t.startsWith("* ") || t === "*" || t.startsWith("*/"))) return [{ text, tone: "comment" }];
  const n = c.length;
  const at = (i, s) => [...s].every((ch, k) => c[i + k] === ch);
  const slice = (a, b) => c.slice(a, b).join("");
  let i = 0;
  while (i < n) {
    const ch = c[i];
    if (lang.line && at(i, lang.line)) {
      add("comment", slice(i, n));
      break;
    }
    if (lang.block && ch === "/" && c[i + 1] === "*") {
      let stop = n;
      for (let k = i + 2; k + 1 < n; k++)
        if (c[k] === "*" && c[k + 1] === "/") {
          stop = k + 2;
          break;
        }
      add("comment", slice(i, stop));
      i = stop;
      continue;
    }
    if (lang.quotes.includes(ch)) {
      let j = i + 1;
      while (j < n && c[j] !== ch) j += c[j] === "\\" ? 2 : 1;
      j = Math.min(n, j + 1);
      add("string", slice(i, j));
      i = j;
      continue;
    }
    if (isAsciiDigit(ch)) {
      let j = i + 1;
      while (j < n && (isWordChar(c[j]) || (c[j] === "." && isAsciiDigit(c[j + 1] ?? "")))) j++;
      add("number", slice(i, j));
      i = j;
      continue;
    }
    if (isWordChar(ch)) {
      let j = i + 1;
      while (j < n && isWordChar(c[j])) j++;
      const w = slice(i, j);
      let k = j;
      while (c[k] === " ") k++;
      const capital = w[0] >= "A" && w[0] <= "Z" && w.length > 1 && ((w[1] >= "a" && w[1] <= "z") || isAsciiDigit(w[1]));
      const kind = CONSTANTS.has(w) ? "number" : lang.kw.has(w) ? "keyword" : c[k] === "(" ? "function" : lang.types && capital ? "type" : "";
      add(kind, w);
      i = j;
      continue;
    }
    add(PUNCT.includes(ch) ? "punctuation" : "", ch);
    i++;
  }
  return out.map(([text, tone]) => (tone ? { text, tone } : { text }));
}

// Inline markdown in one text (`text line md`), as md.rs reads it: `**bold**`, `*italic*` or
// `_italic_`, `code`, `~~strike~~`, `[label](url)`; a mark opens only where it closes later, `\`
// keeps a mark literal. Runs [{text, b?, i?, mono?, s?, link?}].
const MD_ESCAPES = "\\`*_~[]()=";

// mark(text, q): the text as Markdown that shows it as it is, each match of q (any case) between
// `==` marks (src/md.rs `mark` the same)
function markText(text, q) {
  const t = [...text], qs = [...q];
  const esc = (cs) => cs.map((c) => (MD_ESCAPES.includes(c) ? "\\" + c : c)).join("");
  if (!qs.length) return esc(t);
  const low = (c) => c.toLowerCase();
  let out = "", i = 0, from = 0;
  while (i + qs.length <= t.length) {
    if (qs.every((c, j) => low(t[i + j]) === low(c))) {
      out += esc(t.slice(from, i)) + "==" + esc(t.slice(i, i + qs.length)) + "==";
      i += qs.length;
      from = i;
    } else i++;
  }
  return out + esc(t.slice(from));
}
// `md_blocks(lines, true)`: a code block or a table as one block (as md.rs whole_blocks)
function wholeBlocks(bs) {
  const out = [];
  for (const b of bs) {
    const last = out[out.length - 1];
    if (last && last.kind === b.kind && b.kind === "code" && last.lang === b.lang) {
      last.lines.push(b.text);
      continue;
    }
    if (last && last.kind === b.kind && b.kind === "table") {
      last.rows.push({ cells: b.cells, header: b.header });
      continue;
    }
    if (b.kind === "code") out.push({ ...b, lines: [b.text] });
    else if (b.kind === "table") out.push({ ...b, rows: [{ cells: b.cells, header: b.header }] });
    else out.push(b);
  }
  for (const b of out) if (b.kind === "table") b.cols = tableCols(b.rows);
  return out;
}
// a table's columns, each {width, least} in pixels: as wide as its widest cell is drawn, and the
// least it gives way to by wrapping (as md.rs `table_cols`)
const COL_MOST = 480, COL_SHORT = 130, COL_LEAST = [80, 240];
function tableCols(rows) {
  const cols = [];
  for (const r of rows)
    r.cells.forEach((c, i) => {
      let all = 0, word = 0, longest = 0;
      for (const run of mdRuns(c))
        for (const ch of run.text) {
          // (code in a text is drawn a little wider than the layout has it)
          const w = lettersWidth(ch, 13, !!run.mono, r.header || !!run.b) * (run.mono ? 1.06 : 1);
          all += w;
          word = ch === " " ? 0 : word + w;
          longest = Math.max(longest, word);
        }
      const px = (w) => Math.ceil(w / 0.96) + 1;
      const width = Math.min(px(all), COL_MOST);
      const least = width <= COL_SHORT ? width : Math.min(width, Math.max(COL_LEAST[0], Math.min(COL_LEAST[1], px(longest))));
      const col = (cols[i] ??= { width: 0, least: 0 });
      col.width = Math.max(col.width, width);
      col.least = Math.max(col.least, least);
    });
  return cols;
}

// A fence's info (a ``` line; one with more backticks in it is code in a paragraph).
const fenceOf = (t) => (t.startsWith("```") && !t.slice(3).includes("`") ? t.slice(3) : null);

// `md_doc(text)`: a Markdown text's blocks, as `markdown` draws them (as md.rs doc)
function mdDoc(text) {
  const lines = text.split("\n").map((l) => (l.endsWith("\r") ? l.slice(0, -1) : l));
  const trim = (s) => s.replace(RUST_SPACE, "");
  const whole = (ls) => wholeBlocks(mdBlocks(ls));
  let open = -1;
  lines.forEach((l, i) => {
    if (fenceOf(trim(l)) !== null) open = open >= 0 ? -1 : i;
  });
  const all = open < 0 ? whole(lines) : [...whole(lines.slice(0, open)), { kind: "para", text: trim(lines[open]), level: 0, literal: true }, ...whole(lines.slice(open + 1))];
  const out = [];
  // a quote's empty line parts its paragraphs
  let parted = false;
  for (const b of all) {
    const last = out[out.length - 1];
    if (b.kind === "quote" && b.text === "") {
      parted = true;
      continue;
    }
    if (b.kind === "blank" && (!last || last.kind === "blank")) continue;
    const cut = parted;
    parted = false;
    const on = last && (b.kind === "para" ? ["para", "list", "task", "quote"].includes(last.kind) : b.kind === "quote" && last.kind === "quote");
    if (on && !cut && !b.literal && !last.literal) last.text = `${last.text} ${b.text}`;
    else out.push(b);
  }
  if (out[out.length - 1]?.kind === "blank") out.pop();
  return out;
}

// `md_blocks(lines)`: a Markdown text's lines as rows (as md.rs blocks)
function mdBlocks(lines) {
  const out = [];
  const isSep = (t) => t.startsWith("|") && t.length > 2 && /^[|\-: ]+$/.test(t);
  const trim = (s) => s.replace(RUST_SPACE, "");
  let fence = null;
  for (let i = 0; i < lines.length; i++) {
    const l = lines[i], t = trim(l);
    if (fenceOf(t) !== null) {
      fence = fence !== null ? null : trim(t.slice(3));
      continue;
    }
    if (fence !== null) {
      out.push({ kind: "code", text: l, level: 0, lang: fence });
      continue;
    }
    const indent = l.length - l.replace(/^ +/, "").length;
    let r, m;
    if (t === "") r = { kind: "blank", text: "", level: 0 };
    else if (isSep(t)) continue;
    else if (t.startsWith("|")) {
      let inner = t.replace(/^\|+/, "");
      if (inner.endsWith("|")) inner = inner.slice(0, -1);
      r = { kind: "table", text: t, level: 0, cells: inner.split("|").map(trim), header: isSep(trim(lines[i + 1] ?? "")) };
      // each column's alignment, from the table's `|:--|:-:|--:|` line (as md.rs)
      let first = i;
      while (first > 0 && trim(lines[first - 1]).startsWith("|")) first--;
      let sep = null;
      for (let j = first; j < lines.length && trim(lines[j]).startsWith("|"); j++) if (isSep(trim(lines[j]))) { sep = trim(lines[j]); break; }
      let si = sep ? sep.replace(/^\|+/, "") : "";
      if (si.endsWith("|")) si = si.slice(0, -1);
      r.align = sep ? si.split("|").map((c) => { c = trim(c); return c.startsWith(":") && c.endsWith(":") && c.length > 1 ? "center" : c.endsWith(":") ? "right" : "left"; }) : [];
    } else if ((m = /^(#{1,6}) /.exec(t))) r = { kind: "heading", text: trim(t.slice(m[1].length + 1)), level: m[1].length };
    else if (t === "---" || t === "***" || t === "___") r = { kind: "rule", text: "", level: 0 };
    else if (t.startsWith(">")) r = { kind: "quote", text: trim(t.slice(1)), level: 0 };
    else if (/^[-*+] /.test(t)) {
      const item = t.slice(2), level = Math.floor(indent / 2), lower = item.slice(0, 3).toLowerCase();
      if (lower === "[ ]" || lower === "[x]") r = { kind: "task", text: trim(item.slice(3)), level, done: lower === "[x]" };
      else r = { kind: "list", text: item, level };
    } else if ((m = /^([0-9]+)\. /.exec(t))) r = { kind: "list", text: t.slice(m[0].length), level: Math.floor(indent / 2), number: Number(m[1]) };
    else r = { kind: "para", text: t, level: 0 };
    out.push(r);
  }
  return out;
}

export function mdRuns(s) {
  const c = [...s], n = c.length;
  const at = (i, m) => [...m].every((ch, k) => c[i + k] === ch);
  const later = (from, m) => {
    for (let j = from; j < n; j++) {
      if (c[j] === "\\") {
        j++;
        continue;
      }
      if (at(j, m)) return j;
    }
    return -1;
  };
  const alnum = (i) => i >= 0 && i < n && /[\p{L}\p{N}]/u.test(c[i]);
  const out = [];
  let cur = { text: "" };
  const marks = (r) => {
    const o = {};
    for (const k of ["b", "i", "mono", "s", "mark", "link"]) if (r[k] !== undefined) o[k] = r[k];
    return o;
  };
  const flush = () => {
    if (cur.text) {
      out.push(cur);
      cur = { ...marks(cur), text: "" };
    }
  };
  let b = false, it = null, st = false, mk = false, i = 0;
  while (i < n) {
    const ch = c[i];
    if (ch === "\\" && i + 1 < n && MD_ESCAPES.includes(c[i + 1])) {
      cur.text += c[i + 1];
      i += 2;
      continue;
    }
    if (ch === "`") {
      // as many backticks as opened it close it; not closed, they are letters
      const ticks = (from) => {
        let k = from;
        while (k < n && c[k] === "`") k++;
        return k - from;
      };
      const k = ticks(i);
      let j = i + k;
      while (j < n) {
        const m = ticks(j);
        if (m === k) break;
        j += m || 1;
      }
      if (j < n) {
        flush();
        out.push({ ...marks(cur), text: c.slice(i + k, j).join(""), mono: true });
        i = j + k;
      } else {
        cur.text += "`".repeat(k);
        i += k;
      }
      continue;
    }
    if (ch === "[") {
      let k = i + 1;
      while (k < n && c[k] !== "]" && c[k] !== "[") k++;
      if (k < n && c[k] === "]" && c[k + 1] === "(") {
        let e = k + 2;
        while (e < n && c[e] !== ")") e++;
        if (e < n) {
          flush();
          const label = c.slice(i + 1, k).join(""), url = c.slice(k + 2, e).join("");
          out.push({ ...marks(cur), text: label || url, link: url.trim() });
          i = e + 1;
          continue;
        }
      }
    }
    let toggled = false;
    if (at(i, "**") && (b || later(i + 2, "**") >= 0)) {
      flush();
      b = !b;
      i += 2;
      toggled = true;
    } else if (at(i, "~~") && (st || later(i + 2, "~~") >= 0)) {
      flush();
      st = !st;
      i += 2;
      toggled = true;
    } else if (at(i, "==") && (mk || later(i + 2, "==") >= 0)) {
      flush();
      mk = !mk;
      i += 2;
      toggled = true;
    } else if (at(i, "**") || at(i, "~~") || at(i, "==")) {
      // a double mark that does not close later: its letters as they are
      cur.text += ch + ch;
      i += 2;
      continue;
    } else if (ch === "*" || ch === "_") {
      const closes = it === ch && (ch === "*" || !alnum(i + 1));
      const opens = it === null && (ch === "*" || !alnum(i - 1)) && !(i + 1 < n && /\s/.test(c[i + 1])) && later(i + 1, ch) >= 0;
      if (closes || opens) {
        flush();
        it = closes ? null : ch;
        i += 1;
        toggled = true;
      }
    }
    if (toggled) {
      cur = { text: cur.text };
      if (b) cur.b = true;
      if (it !== null) cur.i = true;
      if (st) cur.s = true;
      if (mk) cur.mark = true;
      continue;
    }
    cur.text += ch;
    i += 1;
  }
  flush();
  return out;
}

// A text's runs cut as its text was (`split`: the text with line breaks put in).
function recutRuns(runs, split) {
  const out = runs.map((r) => ({ ...r, text: "" }));
  const src = runs.flatMap((r, i) => [...r.text].map((ch) => [i, ch]));
  let at = 0, last = 0;
  for (const ch of split) {
    // a letter of the runs, or a line break in place of a space: it takes the space's place
    if (at < src.length && (src[at][1] === ch || (ch === "\n" && src[at][1] === " "))) {
      out[src[at][0]].text += ch;
      last = src[at][0];
      at++;
    } else out[last].text += ch; // a line break put in (or a cut text's "…")
  }
  return out.filter((r) => r.text);
}

// ---------------------------------------------------------------- binding

function clickOf(c, sc) {
  const out = {};
  // `… if cond`: no click while it does not hold
  if (c?.if != null && !truthy(evaluate(c.if, sc))) return out;
  if (c?.set?.length)
    out.set = c.set.map(([state, x, key]) => {
      const v = evaluate(x, sc);
      if (key === undefined) return { state, value: v };
      // one key of a map state: the whole map with that key set
      const was = sc.states[state];
      return { state, value: { ...(isObj(was) ? was : {}), [display(evaluate(key, sc))]: v } };
    });
  if (c?.send) out.send = display(evaluate(c.send, sc));
  if (c?.run) out.run = { action: c.run[0], args: c.run[1].map((a) => display(evaluate(a, sc))) };
  if (c?.expand) out.expand = true;
  if (c?.copy) out.copy = display(evaluate(c.copy, sc));
  return out;
}

export const clickEmpty = (c) => !(c?.set?.length || c?.send || c?.run || c?.expand || c?.copy);

function idOf(kind, e, loops) {
  let s = `${kind}@${e.line}`;
  for (const i of loops) s += `#${i}`;
  return s;
}

function itemsOf(x, sc) {
  const v = evaluate(x, sc);
  return Array.isArray(v) ? v : [];
}

// Binds the widget: the shown tree, as `glisk herdr` prints it, with lists' rows bound lazily.
// A host that reads the widget and its data again on every fetch (each second) hands new objects
// that hold the same: the ones seen before are used instead, so the rows, canvases and row heights
// kept by them stay (else every row binds and is measured again each second, and the view jumps)
const dataSeen = [];
// `x` with its parts equal to `old`'s replaced by them; a list's items matched in place, or shifted
// when lines came off its front (a log's tail)
// (within `shareUntil`: past it the rest is left as it came, so a 7 MB diff that changed never
// holds a bind up until QuickJS stops it)
let shareUntil = Infinity, shareSteps = 0;
function shared(x, old, depth) {
  if (x === old || x === null || old === null || typeof x !== "object" || typeof old !== "object") return x;
  if (++shareSteps % 256 === 0 && Date.now() > shareUntil) return x;
  if (Array.isArray(x) !== Array.isArray(old) || depth > 3) return equal(x, old) ? old : x;
  if (Array.isArray(x)) {
    if (!x.length || !old.length) return x;
    // where x's first item is in old: at 0, or a few lines on (64 tried)
    let d = 0;
    while (d < Math.min(64, old.length) && !equal(x[0], old[d])) d++;
    if (d === Math.min(64, old.length)) d = 0;
    let all = x.length === old.length && d === 0;
    const out = new Array(x.length);
    for (let i = 0; i < x.length; i++) {
      const o = old[i + d];
      out[i] = o === undefined ? x[i] : shared(x[i], o, depth + 1);
      if (out[i] !== o) all = false;
    }
    return all ? old : out;
  }
  let all = Object.keys(x).length === Object.keys(old).length, out = {};
  for (const k of Object.keys(x)) {
    out[k] = Object.prototype.hasOwnProperty.call(old, k) ? shared(x[k], old[k], depth + 1) : x[k];
    if (out[k] !== old[k]) all = false;
  }
  return all ? old : out;
}

// (IRs kept apart from data: data new every refresh, a chat's typed reply four times a second,
// pushed the IR out of the list after eight, and the next bind lost every row's height)
const irsSeen = [];
// the last data's top-level values as JSON text, by key (compared as text: walking a 61,000-row
// diff in JavaScript to find it the same took QuickJS past its limit)
let lastTexts = null;
const textsOf = (x) => {
  if (lastTexts?.of === x) return lastTexts.texts;
  const texts = new Map();
  for (const k of Object.keys(x)) texts.set(k, JSON.stringify(x[k]) ?? "");
  return texts;
};
export function sameAsBefore(x, inputsSeen = dataSeen) {
  if (x === null || typeof x !== "object") return x;
  for (const s of inputsSeen) if (s === x) return x;
  if (inputsSeen === dataSeen && isObj(x) && isObj(inputsSeen[0])) {
    // data: each key read the same as the last data's is that data's value; the others share
    // what they can with it, for 40 ms at most
    const was = inputsSeen[0], wasTexts = textsOf(was), texts = textsOf(x), out = {};
    let all = Object.keys(was).length === texts.size;
    shareUntil = Date.now() + 40;
    try {
      for (const [k, t] of texts) {
        const same = Object.prototype.hasOwnProperty.call(was, k) && wasTexts.get(k) === t;
        out[k] = same ? was[k] : Object.prototype.hasOwnProperty.call(was, k) ? shared(x[k], was[k], 1) : x[k];
        if (!same) all = false;
      }
    } finally {
      shareUntil = Infinity;
    }
    if (all) {
      lastTexts = { of: was, texts: wasTexts };
      return was;
    }
    lastTexts = { of: out, texts };
    inputsSeen.unshift(out);
    if (inputsSeen.length > 8) inputsSeen.pop();
    return out;
  }
  for (const s of inputsSeen) if (equal(s, x)) return s;
  // new data: its parts equal to the last data's are that data's (a log of 10,000 lines with one
  // more: its 10,000 items are the ones bound a second ago, their keys and results kept)
  if (inputsSeen !== irsSeen && inputsSeen.length && isObj(x) && isObj(inputsSeen[0])) x = shared(x, inputsSeen[0], 0);
  inputsSeen.unshift(x);
  if (inputsSeen.length > 8) inputsSeen.pop();
  return x;
}

export function bind(ir, data, st, env = {}) {
  if ((ir?.glisk_ir ?? 0) > IR_VERSION) throw new Error(`this widget needs a newer glisk mod (IR ${ir.glisk_ir}; this one reads ${IR_VERSION})`);
  ir = sameAsBefore(ir, irsSeen);
  data = sameAsBefore(data);
  // rows kept from the last binds of this IR, reused when nothing they read changed
  let cache = rowCaches.get(ir);
  if (!cache) rowCaches.set(ir, (cache = new Map()));
  linkFns(ir);
  const sc = { data: data ?? {}, states: st ?? {}, env, locals: [], loops: [], keys: [], timers: [], whens: [], cache, reads: null };
  const kids = [];
  // with a budget, list functions over long lists stop when this bind has worked `work` ms (40),
  // keeping how far they got: the tree is then `unfinished`, and binding again goes on
  // (set for every bind: one Herdr cut off never reached its `finally`, and its deadline, long
  // past, stopped the next binds' walks at once, their few rows taken as the whole answer)
  deadline = env.budget ? Date.now() + (env.work ?? 40) : 0;
  partialBind = false;
  try {
    // the widget's own `let`s first: a selected row's list (`as sel`) may be one
    for (const e of ir.root) if (e.k === "let") elem(e, sc, kids);
    sc.sels = selectedRows(ir.root, sc);
    for (const e of ir.root) if (e.k !== "let") elem(e, sc, kids);
  } catch (err) {
    if (err !== LATER) throw err;
    return { id: "root", k: "column", gap: 4, unfinished: true, kids: [{ id: "unfinished", k: "text", text: "Working…", css: { color: "muted" } }] };
  } finally {
    deadline = 0;
  }
  for (const k of kids) defaultBars(k);
  let root = kids.length === 1 ? kids[0] : { id: "root", k: "column", gap: 4, kids };
  if (partialBind) {
    partialBind = false;
    root = kids.length === 1 ? { ...kids[0] } : root;
    root.unfinished = true;
    root.drawable = true;
  }
  // a list without `height` takes the room left wherever the host gives a height (full screen,
  // or a small form of a set height), so the columns holding one fill
  if (env.full || env.height != null) fillToLists(root);
  if (sc.keys.length) root.keys = sc.keys;
  if (sc.timers.length) root.timers = sc.timers;
  if (sc.whens.length) root.whens = sc.whens;
  assignNav(root);
  // `split: false` (a web page: the browser wraps): `width` is only told to the layout
  if (env.width != null && env.split !== false) splitWrapped(root, env.width, env.budget);
  if (wraps(root)) root.wraps = true;
  if (readsSize(ir)) root.sized = true;
  const h = hints(root);
  if (h.length) root.hints = h;
  return root;
}

// A block's elements: a `let` in it holds for the rest of the block.
function block(kids, sc, out) {
  const m = sc.locals.length;
  for (const k of kids ?? []) elem(k, sc, out);
  sc.locals.length = m;
}

// A canvas outside loops: its node kept from the last bind while what it read holds (a `tick 1`
// caption over 3,000 shapes does not bind them again, and the host keeps their paths)
const keptCanvases = new WeakMap(); // the bind's row cache -> Map(place -> {node, width, reads})
function elem(e, sc, out) {
  if (e.k === "canvas" && !sc.loops.length && !sc.env.drawn && !sc.env.point && !sc.env.drop && sc.cache) {
    let m = keptCanvases.get(sc.cache);
    if (!m) keptCanvases.set(sc.cache, (m = new Map()));
    const key = `${e.line}:${e.col}`;
    const entry = m.get(key);
    // its locals must be the same values too (a `let` it reads records its own reads)
    if (entry && entry.locals === sc.locals.length && stillHolds(entry, sc, sc.env.width)) {
      out.push(entry.node);
      return;
    }
    const was = sc.reads;
    const reads = (sc.reads = new Set());
    // the zoom's state is put in the node as it is
    if (e.props?.zoom) reads.add(e.props.zoom);
    const at = out.length;
    try {
      elemNow(e, sc, out);
    } finally {
      sc.reads = was;
      if (was) for (const r of reads) was.add(r);
    }
    if (out.length === at + 1) m.set(key, { node: out[at], width: sc.env.width, reads: readsOf(reads, sc), locals: sc.locals.length });
    return;
  }
  elemNow(e, sc, out);
}

function elemNow(e, sc, out) {
  const p = e.props ?? {};
  let n;
  switch (e.k) {
    // a name for the rest of the block, with what its value read
    // a name for the rest of the block, worked out when first read (a sort by the column not
    // chosen is never done), in the scope it was written in, with what its value read
    case "let": {
      sc.locals.push([e.name, undefined, null, { x: e.x, at: sc.locals.length, sc }]);
      return;
    }
    case "for": {
      const items = itemsOf(e.list, sc);
      const start = out.length;
      items.forEach((item, i) => {
        sc.locals.push([e.var, item]);
        if (e.index) sc.locals.push([e.index, i]);
        sc.loops.push(i);
        block(e.kids, sc, out);
        sc.loops.pop();
        sc.locals.pop();
        if (e.index) sc.locals.pop();
      });
      finishBars(out.slice(start));
      return;
    }
    case "if": {
      block(truthy(evaluate(e.cond, sc)) ? e.kids : e.else, sc, out);
      return;
    }
    case "at": {
      // `at TIME CLICK`: a time that is no number is no time, nothing waits
      const at = asNum(evaluate(e.x, sc));
      if (Number.isFinite(at)) sc.timers.push({ at, ...clickOf(e.click, sc) });
      return;
    }
    case "when":
      // `when COND CLICK`: held now, by id; the host does the click when it did not hold before
      if (truthy(evaluate(e.x, sc))) sc.whens.push({ id: `when@${e.line}:${e.col}`, ...clickOf(e.click, sc) });
      return;
    case "key": {
      if (!sc.keys.some((k) => k.key === e.name)) {
        const k = { key: e.name };
        if (e.label != null) k.label = e.label;
        // the selected rows (`as sel`); a key that reads one while none is selected does nothing
        const sels = sc.sels ?? new Map();
        const missing = [...sels].some(([name, v]) => v === undefined && mentionsName(e.click, name));
        const ks = { ...sc, locals: [...sc.locals, ...[...sels].filter(([, v]) => v !== undefined).map(([name, v]) => [name, v.item])] };
        if (!missing) Object.assign(k, clickOf(e.click, ks));
        sc.keys.push(k);
      }
      return;
    }
    case "list":
      out.push(listNode(e, sc));
      return;
    case "text": {
      n = { k: "text", text: display(evaluate(e.x, sc)) };
      if (p.wrap && (p.wrap_if == null || evaluate(p.wrap_if, sc) === true)) n.wrap = true;
      // `wrap N`: at most N lines
      if (n.wrap && p.wrap_lines != null) {
        const most = num(p.wrap_lines, sc);
        if (most !== undefined) n.lines = Math.trunc(most >= 1 ? most : 1);
      }
      // code: coloured runs, from the language its file name's extension names
      if (p.code != null) {
        const runs = highlight(n.text, display(evaluate(p.code, sc)));
        if (runs) n.runs = runs;
      } else if ((p.flags ?? []).some(([f, c]) => f === "md" && (c == null || truthy(evaluate(c, sc))))) {
        // `md`: marked runs, the text their letters, a link's click bound with its url as `link`
        const runs = mdRuns(n.text);
        for (const r of runs) {
          if (r.link == null || !e.click) continue;
          Object.assign(r, clickOf(e.click, { ...sc, locals: [...sc.locals, ["link", r.link]] }));
        }
        n.text = runs.map((r) => r.text).join("");
        n.runs = runs;
      }
      break;
    }
    case "image":
      n = { k: "image", path: display(evaluate(e.x, sc)) };
      if (e.pan) n.pan = true;
      // `zoom z`: the state the host keeps to the zoom in % (0 fitted); `pixels W H`
      if (p.zoom) n.zoom = { state: p.zoom, value: asNum(sc.states[p.zoom]) };
      if (p.pixels) {
        const pw = asNum(evaluate(p.pixels[0], sc)), ph = asNum(evaluate(p.pixels[1], sc));
        if (pw > 0 && ph > 0) n.pixels = [pw, ph];
      }
      // an image that is clicked (a gallery's thumbnail)
      if (e.click && !clickEmpty(e.click)) Object.assign(n, clickOf(e.click, sc));
      break;
    case "row": {
      n = { k: "row", gap: num(p.gap, sc) ?? 8 };
      if (p.wrap && (p.wrap_if == null || evaluate(p.wrap_if, sc) === true)) n.wrap = true;
      // a box clicked as a whole (a tab holding a text and a chip)
      if (e.click && !clickEmpty(e.click)) Object.assign(n, clickOf(e.click, sc));
      break;
    }
    case "column":
      n = { k: "column", gap: num(p.gap, sc) ?? 4 };
      if (e.click && !clickEmpty(e.click)) Object.assign(n, clickOf(e.click, sc));
      break;
    // first child sizes the stack; the rest overlay its full bounds
    case "stack":
      n = { k: "stack" };
      if (e.click && !clickEmpty(e.click)) Object.assign(n, clickOf(e.click, sc));
      break;
    // what it hangs from, then (open) the rest floating under it; its click: a press outside
    case "popover":
      n = { k: "popover", open: truthy(evaluate(e.x, sc)) };
      if (e.click && !clickEmpty(e.click)) Object.assign(n, clickOf(e.click, sc));
      break;
    case "bar":
      n = { k: "bar", value: asNum(evaluate(e.x, sc)), max: num(p.max, sc) ?? NaN };
      if (p.limit != null) n.limit = num(p.limit, sc);
      break;
    case "chart": {
      const v = evaluate(e.values, sc);
      const values = Array.isArray(v) ? v.map(asNum) : [];
      n = { k: "chart", line: !!e.stroke, values, max: num(p.max, sc) ?? fold(values, 0, Math.max) };
      break;
    }
    case "button":
      n = { k: "button", label: display(evaluate(e.label, sc)), ...clickOf(e.click, sc), selected: p.selected != null && truthy(evaluate(p.selected, sc)) };
      break;
    case "chip": {
      n = { k: "chip", label: display(evaluate(e.x, sc)) };
      const icon = p.icon != null ? display(evaluate(p.icon, sc)) : "";
      if (icon) n.icon = icon;
      break;
    }
    case "icon":
      n = { k: "icon", icon: display(evaluate(e.x, sc)) };
      break;
    case "dot":
      n = { k: "dot" };
      break;
    case "input": {
      // a one-line text box: its text is the state's; Enter does `enter` (bound with that text)
      n = { k: "input", placeholder: display(evaluate(e.placeholder, sc)), state: e.state, value: display(sc.states[e.state] ?? "") };
      // `lines N`: a box of N lines, where Enter adds a line
      if (e.lines) n.lines = e.lines;
      if (!clickEmpty(e.enter)) n.enter = clickOf(e.enter, sc);
      break;
    }
    case "diff":
      // a git diff the host reads and draws: only the values it was given (nothing runs here)
      n = { k: "diff" };
      for (const [name, x] of e.args ?? []) {
        const v = evaluate(x, sc);
        n[name] = name === "files" ? lst(v) : name === "side" || name === "wrap" || name === "all" ? truthy(v) : display(v);
      }
      break;
    case "canvas":
      // shapes drawn in its own space (its width × height); `pan`: the person pans and zooms
      n = { k: "canvas" };
      if (e.pan) n.pan = true;
      // `zoom z`: the state the host keeps to its zoom in % (0 fitted); `max 800`: at most 8×
      if (p.zoom) n.zoom = { state: p.zoom, value: asNum(sc.states[p.zoom]) };
      // (`max 800 world`: 8× world scale, a unit a pixel, not 8× the fitted drawing)
      if (p.max != null) {
        n.zoomMax = num(p.max, sc);
        if (p.max_world) n.zoomWorld = true;
      }
      // `view v`: the state the host keeps to the part in view, {x, y, w, h} in its units
      if (p.view) n.view = { state: p.view };
      // in a list's row: as tall as the row
      if (e.row) n.row = true;
      break;
    case "rect":
    case "circle":
    case "line":
    case "path":
    case "poly":
    case "label":
    case "picture": {
      const v = e.args.map((a) => evaluate(a, sc));
      // `line $points`: one value, a line through the points
      const through = e.k === "line" && e.args.length === 1;
      const names = through ? [] : { rect: ["x", "y", "w", "h"], circle: ["x", "y", "r"], line: ["x1", "y1", "x2", "y2"], label: ["x", "y"], picture: ["", "x", "y", "w", "h"] }[e.k] ?? [];
      n = { k: e.k };
      // `image p.file x y w h` in a canvas: a picture
      if (e.k === "picture") n.path = display(v[0]);
      names.forEach((k, i) => k && (n[k] = asNum(v[i])));
      if (e.k === "path") n.d = pathCommands(display(v[0]));
      if (e.k === "poly" || through) n.points = Array.isArray(v[0]) ? v[0].map((pt) => (pt && typeof pt === "object" && !Array.isArray(pt) ? [asNum(pt.x), asNum(pt.y)] : [0, 0])) : [];
      if (e.k === "label") n.text = display(v[2]);
      if (e.k === "rect" && p.round != null) n.round = num(p.round, sc);
      // `width` on a shape is its stroke's
      if (p.width != null) n.stroke = num(p.width, sc);
      if (e.click && !clickEmpty(e.click)) Object.assign(n, clickOf(e.click, sc));
      break;
    }
    case "toggle": {
      const on = truthy(sc.states[e.state]);
      n = { k: "toggle", label: display(evaluate(e.label, sc)), on, set: { state: e.state, value: !on } };
      break;
    }
    default:
      return;
  }
  n.id = idOf(e.k, e, sc.loops);
  // `hover s = x`: the host sets s to x while the pointer is over it, back to s's first value after
  // following the pointer (`hover px = at.x, py = at.y`): the states it sets (`point`); bound for
  // one (env.point: {id, x, y}) it has them set where the pointer is as `pointed`, a click
  if (p.hover && followsPointer(p.hover)) {
    n.point = p.hover.filter((_, i) => i % 2 === 0);
  } else if (p.hover) n.hover = { state: p.hover[0], value: evaluate(p.hover[1], sc) ?? null };
  // a bar's click (`on pos = at`): bound for one (env.seek: {id, at}) it has it as `sought`,
  // which the host then does
  if (n.point) {
    const pt = sc.env.point;
    if (pt && pt.id === n.id) {
      const s2 = { ...sc, locals: [...sc.locals, ["at", { x: pt.x, y: pt.y }]] };
      n.pointed = { set: n.point.map((state, i) => ({ state, value: evaluate(p.hover[2 * i + 1], s2) ?? null })) };
    }
  }
  // `draw CLICK` on a canvas: bound for a line just drawn (env.drawn: {id, points: [{x, y}]}) it
  // has the click as `drawn`, `at` the points, which the host then does
  if (n.k === "canvas" && p.draw && !clickEmpty(p.draw)) {
    n.draws = true;
    const d = sc.env.drawn;
    if (d && d.id === n.id) n.drawn = clickOf(p.draw, { ...sc, locals: [...sc.locals, ["at", d.points]] });
  }
  if (n.k === "bar" && e.click && !clickEmpty(e.click)) {
    n.seek = true;
    const s = sc.env.seek;
    if (s && s.id === n.id) n.sought = clickOf(e.click, { ...sc, locals: [...sc.locals, ["at", s.at]] });
  }
  // the behavioural words that hold (`md` made the runs)
  for (const [f, c] of p.flags ?? []) if (f !== "md" && (c == null || truthy(evaluate(c, sc)))) n[f] = true;
  const w = n.stroke !== undefined || ["rect", "circle", "line", "path", "poly", "label", "picture"].includes(n.k) ? undefined : num(p.width, sc), h = num(p.height, sc);
  if (w !== undefined) n.w = w;
  if (h !== undefined) n.h = h;
  applyCss(n, p, sc);
  if (n.k === "bar" && Number.isNaN(n.max)) n.autoMax = `${e.line}:${e.col}`;
  if (e.kids?.length) {
    const kids = [];
    // a closed popover: only what it hangs from
    block(n.k === "popover" && !n.open ? e.kids.slice(0, 1) : e.kids, sc, kids);
    if (kids.length) n.kids = kids;
  }
  captionWidth(n);
  out.push(n);
}

const rowCaches = new WeakMap();

// Whether a row kept from an earlier bind still holds: the same item at the same index, the
// same width, and every state (and the data, `full`, the clock) it read unchanged.
function stillHolds(entry, sc, width) {
  if (entry.width !== width) return false;
  for (const [name, v] of entry.reads) {
    if (name === "\0data") {
      if (v !== sc.data) return false;
    } else if (name === "\0full") {
      if (v !== !!sc.env.full) return false;
    } else if (name === "\0loading") {
      if (v !== !!sc.env.loading) return false;
    } else if (name === "\0now") return false;
    else if (name === "\0height") {
      if (v !== (sc.env.height ?? null)) return false;
    }
    else if (!equal(v, sc.states[name])) return false;
  }
  return true;
}

export function readsOf(set, sc) {
  return [...set].map((name) => [name, name === "\0data" ? sc.data : name === "\0full" ? !!sc.env.full : name === "\0loading" ? !!sc.env.loading : name === "\0height" ? sc.env.height ?? null : sc.states[name]]);
}

// The names a row's template makes (its loop names): an expression without them is the same for
// every row.
function localNames(e, out = new Set()) {
  if (e.var) out.add(e.var);
  if (e.index) out.add(e.index);
  if (e.k === "let") out.add(e.name);
  for (const k of [...(e.kids ?? []), ...(e.else ?? [])]) localNames(k, out);
  return out;
}

function mentions(x, names) {
  if (!Array.isArray(x)) return false;
  if (x[0] === "name" && names.has(x[1])) return true;
  return x.some((p) => (Array.isArray(p) ? (typeof p[0] === "string" ? mentions(p, names) : p.some((q) => mentions(q, names))) : false));
}

// The `wrap if` conditions of a template's wrapped texts, when none depends on the row; else null.
function rowFreeWraps(e, names, out = []) {
  for (const k of [...(e.kids ?? []), ...(e.else ?? [])]) {
    // a canvas taking the room its row leaves: known from the rows
    if (k.k === "canvas" && k.row && fillsIr(k)) return null;
    if (k.k === "text" && k.props?.wrap) {
      if (k.props.wrap_if == null || mentions(k.props.wrap_if, names)) return null;
      out.push(k.props.wrap_if);
    }
    if (rowFreeWraps(k, names, out) === null) return null;
  }
  return out;
}

// A list: its rows are bound when first asked for, each with the loop names it had.
// The item of each `list … as sel`'s selected row (the first whose `selected` holds), by name:
// {item}, or undefined when no row is selected. Lists inside `for` or `list` are not named.
// Fast selection lookup shared by `selectedRows` and `list.selectedIndex()`: handles common
// `state == item`, `state == item.field`, `state == index` without per-row scope allocations.
function findSelectedIndex(items, sel, varName, idxName, sc) {
  const n = items.length;
  if (!n || sel == null) return -1;
  if (Array.isArray(sel) && sel[0] === "bin" && sel[1] === "==") {
    const hasVar = (x) => mentionsName(x, varName) || (idxName != null && mentionsName(x, idxName));
    const lVar = hasVar(sel[2]), rVar = hasVar(sel[3]);
    if (lVar !== rVar) {
      const cExpr = lVar ? sel[3] : sel[2], vExpr = lVar ? sel[2] : sel[3];
      const want = evaluate(cExpr, sc);
      if (Array.isArray(vExpr) && vExpr[0] === "name" && vExpr[1] === varName) {
        for (let i = 0; i < n; i++) if (items[i] === want || same(items[i], want)) return i;
        return -1;
      }
      if (idxName != null && Array.isArray(vExpr) && vExpr[0] === "name" && vExpr[1] === idxName) {
        const j = typeof want === "number" ? want : NaN;
        if (Number.isInteger(j) && j >= 0 && j < n) return j;
        for (let i = 0; i < n; i++) if (same(i, want)) return i;
        return -1;
      }
      if (Array.isArray(vExpr) && vExpr[0] === "field" && Array.isArray(vExpr[1]) && vExpr[1][0] === "name" && vExpr[1][1] === varName) {
        const f = vExpr[2];
        for (let i = 0; i < n; i++) {
          const v = fieldOf(items[i], f);
          if (v === want || same(v, want)) return i;
        }
        return -1;
      }
    }
  }
  const vPair = [varName, null];
  const locals = sc.locals.slice();
  locals.push(vPair);
  const iPair = idxName ? [idxName, 0] : null;
  if (iPair) locals.push(iPair);
  const s = { ...sc, locals };
  for (let i = 0; i < n; i++) {
    vPair[1] = items[i];
    if (iPair) iPair[1] = i;
    if (truthy(evaluate(sel, s))) return i;
  }
  return -1;
}

function selectedRows(root, sc) {
  const out = new Map();
  // an `if` whose condition reads only states, data and the widget's own lets: only the branch
  // shown is looked in (the other's lists are named, never worked out: a search's walk under an
  // `else` is not run while it is hidden)
  const decided = (x) => [...namesIn(x)].every((n) => n === "\0data" || Object.prototype.hasOwnProperty.call(sc.states, n) || sc.locals.some((L) => L[0] === n));
  const walk = (es, inside) => {
    for (const e of es ?? []) {
      if (e.k === "if" && !inside && decided(e.cond)) {
        const on = truthy(evaluate(e.cond, sc));
        walk(on ? e.kids : e.else, false);
        walk(on ? e.else : e.kids, true);
        continue;
      }
      if (e.k === "list" && e.as != null) {
        if (!out.has(e.as)) out.set(e.as, undefined);
        const sel = e.props?.selected;
        if (!inside && sel != null) {
          const items = itemsOf(e.list, sc);
          const idx = findSelectedIndex(items, sel, e.var, e.index, sc);
          if (idx >= 0) out.set(e.as, { item: items[idx] });
        }
      }
      const deeper = inside || e.k === "for" || e.k === "list";
      walk(e.kids, deeper);
      walk(e.else, deeper);
    }
  };
  walk(root, false);
  return out;
}

// Whether an IR expression or click mentions a name (`["name", n]`).
function mentionsName(x, name) {
  if (!x || typeof x !== "object") return false;
  if (Array.isArray(x)) return (x[0] === "name" && x[1] === name) || x.some((y) => mentionsName(y, name));
  return Object.values(x).some((y) => mentionsName(y, name));
}

// The same values, each the same (a state set anew is new; the data is the same object while it
// reads the same: never walked, a 7 MB diff compared on every row held QuickJS up)
const sameVals = (a, b) => !!a && !!b && a.length === b.length && a.every((v, j) => v === b[j]);

// A list's row heights kept across binds (both binders): by item and place, with the widths and
// `hdeps`, the values what sizes a row reads had (not its colours, clicks or selection: a Tab
// that only moves a diff's accent measures nothing again); and its whole sizes for the same
// items, a few kept (the files a diff shows one at a time, gone back to). Without hdeps, none.
function heightStore(cache, key, items, width, hdeps) {
  if (!hdeps) return null;
  let heights = cache.get(`${key}#hs`);
  if (!heights) cache.set(`${key}#hs`, (heights = new WeakMap()));
  let all = cache.get(`${key}#sizes`);
  if (!all) cache.set(`${key}#sizes`, (all = []));
  const obj = (x) => x !== null && typeof x === "object";
  return {
    get(i, lw) {
      const w = obj(items[i]) ? heights.get(items[i])?.get(i) : null;
      return w && w.lw === lw && w.width === width && sameVals(w.hdeps, hdeps) ? w.h : null;
    },
    set(i, lw, h) {
      if (!obj(items[i])) return;
      let m = heights.get(items[i]);
      if (!m) heights.set(items[i], (m = new Map()));
      m.set(i, { h, lw, width, hdeps });
    },
    sizes: (lw) => all.find((c) => c.lw === lw && c.width === width && sameVals(c.hdeps, hdeps) && c.items.length === items.length && c.items.every((x, j) => x === items[j]))?.sizes ?? null,
    keep(lw, sizes) {
      all.unshift({ items, lw, width, hdeps, sizes });
      if (all.length > 4) all.pop();
    },
  };
}

// What sizes a list's rows reads, from its template (as codegen_js.rs `reads_of` with layout):
// its texts, conditions, widths and the like, not its clicks, selection, hover or colours
function layoutNames(es, out = new Set()) {
  const SKIP = new Set(["kids", "else", "props", "click", "move", "drop", "behind", "k", "line", "col"]);
  for (const e of es ?? []) {
    for (const [k, v] of Object.entries(e)) if (!SKIP.has(k) && Array.isArray(v)) namesIn(v, out);
    for (const [k, v] of Object.entries(e.props ?? {})) {
      if (k === "selected" || k === "hover" || k === "draw" || k === "link") continue;
      if (k === "css") {
        for (const [name, x] of v) if (name !== "color" && name !== "background-color") namesIn(x, out);
      } else if (Array.isArray(v)) namesIn(v, out);
    }
    layoutNames(e.kids, out);
    layoutNames(e.behind, out);
    layoutNames(e.else, out);
  }
  return out;
}

function listNode(e, sc) {
  const p = e.props ?? {};
  const items = itemsOf(e.list, sc);
  const id = idOf("list", e, sc.loops);
  const locals = sc.locals.slice(), loops = sc.loops.slice();
  const made = new Map();
  const splitAt = new Map(); // row -> the list width its kept height was for
  let splitAll = null; // every row's, when all its sizes were kept
  // a row's height kept: the row, bound now or when drawn, split at the width it was measured at
  const keptHeight = (i, lw, h) => {
    splitAt.set(i, lw);
    if (made.has(i)) splitRow(made.get(i), lw);
    return h;
  };
  const rowScope = (i) => {
    const s = { ...sc, locals: locals.slice(), loops: [...loops, i] };
    s.locals.push([e.var, items[i]]);
    if (e.index) s.locals.push([e.index, i]);
    return s;
  };
  // bars without `max` share their scale across all the rows: then all rows are bound at once
  const eager = hasAutoBar(e.kids ?? []);
  const list = {
    id,
    k: "list",
    count: items.length,
    lazy: true,
    clicked: items.length > 0 && !clickEmpty(e.click),
    rowId: (i) => idOf("item", e, [...loops, i]),
    // the item's own key (a host keeps "the selected row" by it: rows added above move its place)
    itemKey: (i) => (i >= 0 && i < items.length ? sameKey(items[i]) : null),
    // whether row i is bound already (a host may draw a row it has not bound yet as a gap)
    isMade: (i) => made.has(i) || (eager && !!list.all),
    row(i) {
      if (i < 0 || i >= items.length) return null;
      let r = made.get(i);
      if (!r) {
        if (eager && !list.all) {
          list.all = items.map((_, j) => bindRow(j));
          finishBars(list.all);
          list.all.forEach((x, j) => made.set(j, x));
          return made.get(i);
        }
        r = bindRow(i);
        made.set(i, r);
        // (its height kept from an earlier bind, this row not measured: split as that one was)
        const lw = splitAt.get(i) ?? splitAll;
        if (lw != null) splitRow(r, lw);
      }
      return r;
    },
    // which row is selected, from `selected` alone (no row is built)
    selectedIndex() {
      if (p.selected == null) return -1;
      if (list.sel === undefined) list.sel = findSelectedIndex(items, p.selected, e.var, e.index, { ...sc, locals });
      return list.sel;
    },
    // a row's click, without building the row
    clickAt: (i) => (i >= 0 && i < items.length ? clickOf(e.click, rowScope(i)) : null),
    // what Up/Down do on a row (`move`, else its click)
    moveAt: (i) => (i >= 0 && i < items.length ? clickOf(e.move ?? e.click, rowScope(i)) : null),
    sizes: null,
    hasWrap: hasWrapText(e.kids ?? [], (cond) => {
      const own = rowNames(e);
      return [...namesIn(cond)].some((n) => own.has(n)) ? undefined : truthy(evaluate(cond, sc));
    }),
    // rows of their own heights: an `if` that depends on the row, or a `for`, stacked in a column
    // (a long text shown under its key once opened): measured as wrapped rows are
    varies: variesRows(e.kids ?? [], (cond) => {
      const own = rowNames(e);
      return [...namesIn(cond)].some((n) => own.has(n)) ? undefined : truthy(evaluate(cond, sc));
    }, true),
    template: e,
  };
  // `drop`: the list takes drops; bound for one (env.drop: {list, dragged, place}) it has the
  // drop's click as `dropped`, which the host then does
  if (e.drop) {
    list.drop = true;
    const d = sc.env.drop;
    if (d && d.list === id) list.dropped = clickOf(e.drop, { ...sc, locals: [...sc.locals, ["dragged", d.dragged], ["place", d.place]] });
  }
  // the rows this template made in earlier binds, by item (objects only) then index
  const key = `${e.line}:${e.col}:${loops.join(",")}`;
  let kept = sc.cache.get(key);
  if (!kept) sc.cache.set(key, (kept = new WeakMap()));
  // and by index alone (the items read anew are new objects: a row made the same is found here)
  let keptAt = sc.cache.get(`${key}@`);
  if (!keptAt) sc.cache.set(`${key}@`, (keptAt = new Map()));
  const width = sc.env.width;
  // row i as its template makes it, and the scope it read (its reads noted)
  function makeRow(i) {
    const s = rowScope(i);
    s.reads = new Set();
    const row = { id: idOf("item", e, s.loops), k: "item", ...clickOf(e.click, s), selected: p.selected != null && truthy(evaluate(p.selected, s)) };
    if (e.move) row.move = clickOf(e.move, s);
    if (p.hover) row.hover = { state: p.hover[0], value: evaluate(p.hover[1], s) ?? null };
    if (e.drag) row.drag = evaluate(e.drag, s) ?? null;
    const kids = [];
    block(e.kids, s, kids);
    if (kids.length) row.kids = kids;
    return [row, s];
  }
  function bindRow(i) {
    const item = items[i];
    const keepable = item !== null && typeof item === "object" && !eager;
    if (keepable) {
      const entry = kept.get(item)?.get(i);
      if (entry && stillHolds(entry, sc, width)) {
        list.reused = (list.reused ?? 0) + 1;
        return entry.row;
      }
    }
    const [row, s] = makeRow(i);
    if (keepable) {
      let byIndex = kept.get(item);
      if (!byIndex) kept.set(item, (byIndex = new Map()));
      // made again as it was (it read a list made anew, the same around it: a chat's day line
      // reading the message before): the row kept, its lines and height with it
      const sig = JSON.stringify(row), old = byIndex.get(i) ?? keptAt.get(i);
      // (not a row holding a list: its rows are functions, left out of the signature)
      if (old && old.width === width && old.sig === sig && !sig.includes('"k":"list"')) {
        old.reads = readsOf(s.reads, sc);
        byIndex.set(i, old);
        list.reused = (list.reused ?? 0) + 1;
        return old.row;
      }
      const entry = { row, width, sig, reads: readsOf(s.reads, sc) };
      byIndex.set(i, entry);
      keptAt.set(i, entry);
    }
    return row;
  }
  // a row's height at this width, once measured, is kept with it
  // rows whose height only the branches of some `if`s change (no wrapped text, no `for` down the
  // row): one row measured per way those `if`s go, found without binding the row (a JSON
  // explorer's 20,000 rows, a long text opened under one of them)
  const conds = list.varies ? varyingConds(e.kids ?? [], (cond) => {
    const own = rowNames(e);
    return [...namesIn(cond)].some((n) => own.has(n)) ? undefined : truthy(evaluate(cond, sc));
  }, true, letNames(e)) : null;
  const bySig = conds ? new Map() : null;
  const sigV = bySig ? [e.var, null] : null;
  const sigI = bySig && e.index ? [e.index, 0] : null;
  const sigScope = bySig ? { ...sc, locals: [...locals, sigV, ...(sigI ? [sigI] : [])] } : null;
  const compileConds = (cs) => cs.forEach((c) => {
    c.fn = !e.index || !mentionsName(c.cond, e.index) ? compileRowExpr(c.cond, sigScope, e.var, sigScope, sigV).fn : (r) => evaluate(c.cond, sigScope);
    compileConds(c.then);
    compileConds(c.else);
  });
  if (bySig) compileConds(conds);
  // the heights its items had when last measured (at this width): a new list starts from them,
  // so it is as tall as before while its rows are measured again
  let lastHeights = sc.cache.get(`${key}#h`);
  if (!lastHeights) sc.cache.set(`${key}#h`, (lastHeights = new WeakMap()));
  // (an item new here takes the height last measured at its place: a reply moved from the
  // typing row into the transcript is as tall as that row was, not one line, so a list scrolled
  // up does not jump while it is measured)
  let lastAt = sc.cache.get(`${key}#at`);
  if (!lastAt) sc.cache.set(`${key}#at`, (lastAt = { width, hs: [] }));
  // what sizes a row reads, from outside it (the data, states): its height holds while these do
  const store = (() => {
    const own = rowNames(e), vals = [];
    for (const n of layoutNames(e.kids)) {
      if (own.has(n)) continue;
      if (n === "now" || n === "fps") return null;
      vals.push(n === "\0data" ? sc.data : evaluate(["name", n], sc));
    }
    return heightStore(sc.cache, key, items, width, vals);
  })();
  list.guess = (i) => {
    const item = items[i];
    const was = item !== null && typeof item === "object" ? lastHeights.get(item) : null;
    if (was && was.width === width) return was.h;
    return lastAt.width === width ? lastAt.hs[i] ?? null : null;
  };
  list.sizeOf = (i, measure, lw) => {
    const item = items[i];
    // a row whose height only the `if`s make: that of the row measured for the way they go, no
    // row bound (a branch taken that holds what has a height of its own, wrapped text, a loop:
    // this row is measured itself)
    let sig = null;
    if (bySig) {
      sigV[1] = item;
      if (sigI) sigI[1] = i;
      const way = sigOf(conds, (c) => truthy(c.fn(item)));
      if (way) {
        sig = way.join("");
        if (bySig.has(sig)) return bySig.get(sig);
      }
    }
    // its height measured before, while what sizes it reads was the same: no row bound (a chat's
    // rows read anew each second were all measured again, the list a third short meanwhile: a
    // followed list jumped up and stopped following; a diff's 30,000 lines on each Tab)
    const was = store?.get(i, lw);
    if (was != null) return keptHeight(i, lw, was);
    const h = measure();
    if (sig != null) bySig.set(sig, h);
    if (item !== null && typeof item === "object") lastHeights.set(item, { width, h });
    if (lastAt.width !== width) lastAt = { width, hs: [] };
    lastAt.hs[i] = h;
    sc.cache.set(`${key}#at`, lastAt);
    store?.set(i, lw, h);
    // (the row measure() bound for it is not kept: bound again when drawn, split as measured)
    return keptHeight(i, lw, h);
  };
  // a row to measure: the one bound already, else one made for it alone (not kept, no colours)
  list.rowToMeasure = (i) => (eager || made.has(i) ? list.row(i) : i >= 0 && i < items.length ? alone(() => makeRow(i)[0]) : null);
  if (store) keptSizesOn(list, store, (lw) => {
    splitAll = lw;
    for (const r of made.values()) splitRow(r, lw);
  });
  // whether rows wrap, known without binding any when each wrapped text's `wrap if` depends on
  // nothing in the row: all false, none wraps
  const free = rowFreeWraps(e, localNames(e));
  // (or that rows can: one is true, so the rows that reach that text wrap)
  if (free && items.length) {
    const s0 = rowScope(0);
    list.wrapsMemo = free.some((c) => evaluate(c, s0) === true);
  }
  const h = num(p.height, sc);
  if (h !== undefined) list.h = h;
  const at = num(p.at, sc);
  if (at !== undefined) list.at = at;
  const scroll = num(p.scroll, sc);
  if (scroll > 0) list.scroll = scroll;
  // `scroll W from X`: where the sideways scroll starts (the host applies it once)
  const from = num(p.scroll_from, sc);
  if (scroll > 0 && from !== undefined) list.scrollFrom = from;
  // `scroll W pan p`: the state the host keeps to the pan (bind.rs the same)
  if (scroll > 0 && p.scroll_pan) list.panState = { state: p.scroll_pan, value: asNum(sc.states[p.scroll_pan] ?? 0) };
  if (p.follow) list.follow = true;
  // `end s`: the host keeps the state set to whether the list is at its end (its value now)
  if (p.end) list.end = { state: p.end, on: truthy(sc.states[p.end]) };
  // `ev.first`, `ev.last`: the host keeps the states set to the rows in view (their values now)
  if (p.seen) list.seen = Object.fromEntries(Object.entries(p.seen).map(([f, s]) => [f, { state: s, value: asNum(sc.states[s] ?? 0) }]));
  applyCss(list, p, sc);
  // canvases behind the rows (`rows`: `y` counts rows), bound outside them
  if (e.behind?.length) {
    const out = [];
    for (const b of e.behind) elem(b, sc, out);
    list.behind = out;
    list.hasWrap = true;
  }
  if (items.length) list.rowh = Math.round(rowHeight(list.row(0)));
  return list;
}

// The CSS attributes, bound (as bind.rs apply_css): numbers kept in their range, a value of the
// wrong sort left out; those that are the node's own fields set there (as their words would).
function applyCss(n, p, sc) {
  if (!p.css) return;
  for (const [name, x] of p.css) {
    const v = cssValue(name, evaluate(x, sc));
    if (v === undefined) continue;
    const rest = cssField(n, name, v);
    if (rest !== undefined) (n.css ??= {})[name] = rest;
  }
}
export function cssValue(name, v) {
  if (typeof v === "string") return v;
  if (typeof v !== "number" || Number.isNaN(v)) return undefined;
  const clamp = (x, lo, hi) => Math.min(hi, Math.max(lo, x));
  switch (name) {
    case "opacity": return clamp(v, 0, 1);
    case "font-size": return clamp(v, 8, 40);
    case "font-weight": return clamp(Math.round(v / 100) * 100, 400, 700);
    case "line-height": return clamp(v, 0.1, 4);
    case "flex": case "flex-grow": return clamp(v, 0, 100);
    default: return clamp(v, 0, 100000);
  }
}
export function cssField(n, name, v) {
  const s = typeof v === "string" ? v : "", x = typeof v === "number" ? v : undefined;
  switch (name) {
    case "flex-direction":
      if (n.k === "row" && s === "column") {
        n.k = "column";
        delete n.wrap;
      } else if (n.k === "column" && s === "row") n.k = "row";
      return undefined;
    case "flex-wrap":
      if (n.k === "row") {
        if (s === "wrap") n.wrap = true;
        else delete n.wrap;
      }
      return undefined;
    case "gap":
      if ((n.k === "row" || n.k === "column") && x !== undefined) n.gap = x;
      return undefined;
    case "column-gap":
    case "row-gap":
      if ((name === "column-gap" ? n.k === "row" : n.k === "column") && x !== undefined) {
        n.gap = x;
        return undefined;
      }
      return v;
    case "width":
    case "height":
      if (x === undefined) return v;
      n[name === "width" ? "w" : "h"] = x;
      return undefined;
    case "white-space":
      if (n.k === "text") {
        if (s === "normal") n.wrap = true;
        else delete n.wrap;
      }
      return undefined;
  }
  return v;
}

function hasAutoBar(es) {
  return es.some((e) => (e.k === "bar" && e.props?.max == null) || hasAutoBar(e.kids ?? []) || hasAutoBar(e.else ?? []));
}

// `fixed(cond)`: an `if`'s condition when it does not depend on the row (true/false), else
// undefined: only the branch it takes is looked at (a wrapped text shown only while searching
// does not make 10,000 rows be bound to see if one wraps)
// Whether rows made from these elements can differ in height by what they hold: a `for`, or an
// `if` that depends on the row, among elements stacked one under another (`vertical`).
function variesRows(es, fixed, vertical) {
  return es.some((e) => {
    if (e.k === "if") {
      const c = fixed(e.cond);
      if (c !== undefined) return variesRows((c ? e.kids : e.else) ?? [], fixed, vertical);
      if (vertical) return true;
      // in a row, a branch that may hold something taller than a line of text (a chip)
      if (tallerThanText(e.kids ?? []) || tallerThanText(e.else ?? [])) return true;
    }
    if (e.k === "for" && (vertical || tallerThanText(e.kids ?? []))) return true;
    // a height from the row (a justified gallery's row of pictures, `height (c.h)`)
    if (e.props?.height != null && typeof e.props.height === "object" && fixed(e.props.height) === undefined) return true;
    const v = e.k === "row" ? false : e.k === "column" || e.k === "stack" ? true : vertical;
    return variesRows(e.kids ?? [], fixed, v) || variesRows(e.else ?? [], fixed, v);
  });
}

// Whether these elements hold one taller than a line of text: a row with chips beside its text is
// taller than one without (a commit graph's rows with a tag; bind.rs taller_than_text)
function tallerThanText(es) {
  return es.some((e) => ["chip", "button", "toggle", "input", "image", "column", "stack"].includes(e.k) || tallerThanText(e.kids ?? []) || tallerThanText(e.else ?? []));
}

// The conditions of the `if`s down a row that change its height, when only they do (no `for`
// down it, no height from the row, no condition reading a `let` of the row); else null
function varyingConds(es, fixed, vertical, lets, out = []) {
  for (const e of es) {
    if (e.k === "if") {
      const c = fixed(e.cond);
      if (c !== undefined) {
        if (!varyingConds((c ? e.kids : e.else) ?? [], fixed, vertical, lets, out)) return null;
        continue;
      }
      // (in a column or in a row: a branch may hold a chip, taller than a line of text)
      if ([...namesIn(e.cond)].some((n) => lets.has(n))) return null;
      // the `if`s in each branch too (an `else if` chain: a diff's file bar, hunk and line), so
      // a row is known by the way each goes; a branch whose height its row alone makes is deep
      const sub = (b) => varyingConds(b ?? [], fixed, vertical, lets, []);
      const t = sub(e.kids), o = sub(e.else);
      out.push({ cond: e.cond, deepThen: t === null || hasWrapText(e.kids ?? [], fixed), deepElse: o === null || hasWrapText(e.else ?? [], fixed), then: t ?? [], else: o ?? [] });
      continue;
    }
    // wrapped text outside the `if`s that vary: each row measured
    if (wrapsText(e, fixed)) return null;
    if (e.k === "for" && vertical) return null;
    if (e.props?.height != null && typeof e.props.height === "object" && fixed(e.props.height) === undefined) return null;
    const v = e.k === "row" ? false : e.k === "column" || e.k === "stack" ? true : vertical;
    if (!varyingConds(e.kids ?? [], fixed, v, lets, out) || !varyingConds(e.else ?? [], fixed, v, lets, out)) return null;
  }
  return out;
}
// a text that wraps: `wrap`, and its `wrap if` true or reading the row (false: one line)
const wrapsText = (e, fixed) => e.k === "text" && !!e.props?.wrap && (e.props.wrap_if == null || fixed(e.props.wrap_if) !== false);
// A row's way down the `if`s of varyingConds ("1" then, "0" else, each), or null when a branch it
// takes is deep (the row measured itself). `test(c)`: whether c holds for the row.
function sigOf(cs, test, out = []) {
  for (const c of cs) {
    const w = !!test(c);
    out.push(w ? "1" : "0");
    if (w ? c.deepThen : c.deepElse) return null;
    if (sigOf(w ? c.then : c.else, test, out) === null) return null;
  }
  return out;
}
// the `let`s in a list's row template
function letNames(e) {
  const out = new Set();
  const walk = (es) => (es ?? []).forEach((x) => {
    if (x.k === "let") out.add(x.name);
    walk(x.kids);
    walk(x.else);
  });
  walk(e.kids);
  return out;
}

function hasWrapText(es, fixed = () => undefined) {
  const fills = fillsIr;
  return es.some((e) => {
    if (e.k === "if") {
      const c = fixed(e.cond);
      if (c !== undefined) return hasWrapText((c ? e.kids : e.else) ?? [], fixed);
    }
    return wrapsText(e, fixed) || (e.k === "canvas" && e.row && fills(e)) || hasWrapText(e.kids ?? [], fixed) || hasWrapText(e.else ?? [], fixed);
  });
}

// The names a list's row gives (its item, index, `as` and the lets in its template).
function rowNames(e) {
  const out = new Set([e.var, e.index, e.as].filter(Boolean));
  const walk = (es) => (es ?? []).forEach((x) => {
    if (x.k === "let") out.add(x.name);
    if (x.var) out.add(x.var);
    if (x.index) out.add(x.index);
    walk(x.kids);
    walk(x.else);
  });
  walk(e.kids);
  return out;
}

// Whether the layout reads `width` or `height` (not a state of that name): the host then binds
// again when the widget's size changes.
function readsSize(ir) {
  const names = new Set(["width", "height"].filter((n) => !(ir.states ?? []).some((s) => s.name === n)));
  const walk = (x) => {
    if (Array.isArray(x)) {
      if (x[0] === "name" && typeof x[1] === "string") return names.has(x[1]);
      return x.some(walk);
    }
    if (x && typeof x === "object") return Object.entries(x).some(([k, v]) => k !== "k" && walk(v));
    return false;
  };
  return names.size > 0 && walk(ir.root);
}

// A list's rows: all of them (a plain tree's `kids`, or each lazy row).
export function rowsOf(n) {
  if (!n.lazy) return n.kids ?? [];
  return Array.from({ length: n.count }, (_, i) => n.row(i));
}

function kidsOf(n) {
  return n.lazy ? rowsOf(n) : n.kids ?? [];
}

export function finishBars(nodes) {
  const m = new Map();
  const collect = (n) => {
    if (n.autoMax && n.k === "bar") m.set(n.autoMax, Math.max(m.get(n.autoMax) ?? 0, n.value));
    if (!n.lazy) (n.kids ?? []).forEach(collect);
  };
  const apply = (n) => {
    if (n.autoMax && n.k === "bar") {
      n.max = m.get(n.autoMax);
      delete n.autoMax;
    }
    if (!n.lazy) (n.kids ?? []).forEach(apply);
  };
  nodes.forEach(collect);
  nodes.forEach(apply);
}

export function defaultBars(n) {
  if (n.autoMax && n.k === "bar") {
    n.max = 100;
    delete n.autoMax;
  }
  if (!n.lazy) (n.kids ?? []).forEach(defaultBars);
}

function imageSize(w, h) {
  if (w != null && h != null) return [w, h];
  if (w != null) return [w, Math.round(w * 0.75)];
  if (h != null) return [Math.round((h * 4) / 3), h];
  return [120, 90];
}

export function captionWidth(n) {
  if (n.w != null || n.k !== "column") return;
  let fixed = null;
  for (const k of n.kids ?? []) {
    const w = k.k === "image" ? (k.pan && k.w == null ? null : imageSize(k.w, k.h)[0]) : k.k === "text" || k.k === "canvas" ? null : k.w ?? null;
    if (w != null) fixed = fixed == null ? w : Math.max(fixed, w);
  }
  const hasText = (n.kids ?? []).some((k) => k.k === "text" && k.w == null);
  // (a column that also holds a list is a view, not a captioned picture)
  if (fixed != null && hasText && !(n.kids ?? []).some((k) => k.k === "list")) n.w = fixed;
}

// a list without `height`, or an element holding one (not inside another list)
const openList = (n) => (n.k === "list" ? n.h == null : n.k === "diff" ? has(n, "fill") || n.h == null : (n.k === "canvas" && !n.row) || (n.k === "image" && n.pan) ? has(n, "fill") || (n.kids ?? []).some(openList) : (n.kids ?? []).some(openList));

export function fillToLists(n) {
  const hasList = (x) => (x.k === "list" ? x.h == null : x.k === "diff" ? has(x, "fill") || x.h == null : ((x.k === "canvas" && !x.row) || (x.k === "image" && x.pan)) && has(x, "fill") ? true : (x.kids ?? []).some(hasList));
  if (n.k === "list") return;
  const column = n.k === "column" || n.k === "stack";
  for (const k of n.kids ?? []) {
    if (column && k.k !== "list" && hasList(k) && !has(k, "fill")) k.css = { ...(k.css ?? {}), flex: 1, "min-width": 0 };
    fillToLists(k);
  }
}

function listsIn(n, out = []) {
  if (n.k === "list") out.push(n);
  else (n.kids ?? []).forEach((k) => listsIn(k, out));
  return out;
}

export function assignNav(root) {
  const all = listsIn(root);
  const clicked = (l) => (l.lazy ? l.clicked : (l.kids ?? []).some((r) => !clickEmpty(r)));
  const select = all.findIndex(clicked);
  let page = all.findIndex((l) => !clicked(l));
  if (page < 0) page = select;
  if (select >= 0) (all[select].nav ??= []).push("select");
  if (page >= 0) (all[page].nav ??= []).push("page");
}

export function wraps(n) {
  // a wrapped text, or a canvas taking the room its row leaves (its width in pixels)
  const wrapping = (x) => (x.k === "text" && x.wrap) || (x.k === "canvas" && x.row && has(x, "fill")) || kidsOf(x).some(wrapping);
  if (n.k === "list") {
    // a canvas behind its rows takes its width in pixels too
    if (n.behind?.length) return true;
    if (n.lazy) {
      // rows of their own heights (an `if` or `for` in a column): measured
      if (n.varies) return true;
      if (!n.hasWrap) return false;
      // row by row, until one wraps; a long list is taken to wrap (binding its 30,000 rows to
      // find none that does would hold the bind up: its rows are measured over later frames)
      if (n.wrapsMemo === undefined) {
        n.wrapsMemo = n.count > 256;
        for (let i = 0; i < n.count && !n.wrapsMemo; i++) n.wrapsMemo = wrapping(n.row(i));
      }
      return n.wrapsMemo;
    }
    return (n.kids ?? []).some(wrapping);
  }
  // a text kept to N lines is cut to them wherever it is (gpui has no line clamp)
  return (n.k === "text" && n.wrap && n.lines != null) || (n.kids ?? []).some(wraps);
}

export function hints(root) {
  const shown = (name) => name.replaceAll("shift-tab", "⇧tab").replaceAll("ctrl-", "ctrl ").replaceAll("alt-", "alt ").replaceAll("pageup", "pgup").replaceAll("pagedown", "pgdn").replaceAll("down", "↓").replaceAll("up", "↑");
  const out = [];
  for (const k of root.keys ?? []) {
    if (k.label == null) continue;
    const h = out.find((x) => x.label === k.label);
    if (h) h.keys = `${h.keys} ${shown(k.key)}`;
    else out.push({ keys: shown(k.key), label: k.label });
  }
  const navs = listsIn(root).flatMap((l) => l.nav ?? []);
  if (navs.includes("select")) out.push({ keys: "↑↓", label: "move" });
  if (navs.includes("page")) out.push({ keys: "pgup pgdn", label: "page" });
  // a diff's own keys (the host's), but those the widget declares (as bind.rs DIFF_HINTS)
  if (hasDiff(root)) {
    for (const [keys, glyph, label] of DIFF_HINTS) {
      if ((root.keys ?? []).some((k) => keys.split(" ").includes(k.key)) || out.some((h) => h.label === label)) continue;
      out.push({ keys: glyph, label });
    }
  }
  return out;
}

export const DIFF_HINTS = [["tab", "tab", "next file"], ["up down", "↑↓", "files"], ["a", "a", "all files"], ["s", "s", "side by side"], ["w", "w", "wrap"], ["]", "]", "next hunk"]];
export const hasDiff = (n) => n.k === "diff" || (n.kids ?? []).some(hasDiff);

// ---------------------------------------------------------------- the reference layout (parts)
// Text is measured at a fixed width per character, as src/layout.rs does: enough to split
// wrapped texts in rows and give each row its height.
// What a bound node's style says (as bind.rs `Node::fills`, `bold`, …): `fill` is `flex` over 0
// with `min-width=0`; `clip` a `text-overflow`; `mono` `font-family="mono"`; `strong` bold. The
// behavioural words are the node's own (`scrolls`).
function has(n, f) {
  const c = n.css ?? {};
  switch (f) {
    case "fill": return ((typeof c.flex === "number" ? c.flex : c["flex-grow"]) ?? 0) > 0 && c["min-width"] === 0;
    case "clip": return c["text-overflow"] != null;
    case "mono": return c["font-family"] === "mono";
    case "strong": return (cssNum(n, "font-weight") ?? 0) >= 600;
    default: return !!n[f];
  }
}
// The same for a widget's element (its IR): `fill` written (or `flex` with `min-width=0`).
function fillsIr(e) {
  const c = e.props?.css ?? [];
  return c.some(([k]) => k === "flex" || k === "flex-grow") && c.some(([k, v]) => k === "min-width" && v[0] === "num" && v[1] === 0);
}

const cssNum = (n, k) => (typeof n.css?.[k] === "number" ? n.css[k] : undefined);
function fontSize(n) {
  const c = cssNum(n, "font-size");
  if (c !== undefined) return c;
  return has(n, "mono") ? 12 : 13;
}
// a line's height: `line-height` (a multiplier, or "20px"), else 1.4 times the font size
function lineHeight(n) {
  const v = n.css?.["line-height"];
  if (typeof v === "number") return Math.round(fontSize(n) * v);
  if (typeof v === "string") return parseFloat(v) || 18;
  return Math.round(fontSize(n) * 1.4);
}
// a letter's width in the font's size (em), measured on what Herdr draws (as layout.rs `em`)
const NARROW = new Set("iljtfrI.,:;'!|"), WIDE = new Set("mwMW");
// (kept per letter: the Unicode tests are slow in Herdr's engine, and a long text wraps letter by letter)
const emKept = new Map();
function em(c) {
  let v = emKept.get(c);
  if (v === undefined) emKept.set(c, (v = emOf(c)));
  return v;
}
function emOf(c) {
  // a line break is the space it replaced (a text split into its lines averages as it did whole)
  if (c === " " || c === "\n") return 0.206;
  if (NARROW.has(c)) return 0.283;
  if (WIDE.has(c)) return 0.875;
  if (c >= "0" && c <= "9") return 0.573;
  const code = c.codePointAt(0);
  if (code >= 0x1f000) return 1.25;
  if (code >= 0x2e80) return 1.0;
  if (/\p{Uppercase}/u.test(c)) return 0.656;
  if (/\p{Lowercase}/u.test(c) || code > 0x7f) return 0.579;
  return 0.436;
}
// what a text is estimated to take, unrounded: 8% over what Herdr draws, bold 7% wider;
// fixed-width letters 0.6 of the size
// A letter's width in a fixed-width font (em): 0.6, but wide (CJK) and emoji letters come from
// another font, as wide as `em` has them (as layout.rs `mono_em`).
const monoEm = (c) => (c.codePointAt(0) >= 0x2e80 ? em(c) : 0.6);
export function lettersWidth(s, size, mono, bold) {
  if (mono) {
    let sum = 0;
    for (const c of s) sum += monoEm(c);
    return sum * size;
  }
  let sum = 0;
  for (const c of s) sum += em(c);
  return sum * size * 1.08 * (bold ? 1.07 : 1.0);
}
// `measure(text, style)`: as layout.rs measure (style's words: small, big, huge, mono, strong)
function measureText(s, style) {
  const has = (w) => style.split(/\s+/).includes(w);
  const mono = has("mono");
  const size = has("huge") ? 24 : has("big") ? 17 : has("small") ? 11 : mono ? 12 : 13;
  return Math.ceil(lettersWidth(s, size, mono, has("strong")));
}
function lettersOf(s, n) {
  const mono = has(n, "mono");
  const bold = has(n, "strong");
  const size = fontSize(n);
  // `md` runs in bold or code: each run as it is drawn (the text whole or split into lines)
  if (n.runs?.some((r) => r.b || r.mono) && n.runs.reduce((a, r) => a + charCount(r.text), 0) === charCount(s)) {
    return n.runs.reduce((a, r) => a + lettersWidth(r.text, size, mono || !!r.mono, bold || !!r.b), 0);
  }
  return lettersWidth(s, size, mono, bold);
}
// a hover that follows the pointer: `at` named in its values ([STATE, EXPR, …])
function followsPointer(h) {
  const names = (x) => Array.isArray(x) && ((x[0] === "name" && x[1] === "at") || x.some(names));
  return h.some((x, i) => i % 2 === 1 && names(x));
}

// a letter's width in `s` on average (what a line of it holds is counted in letters; a line
// break counts as the space it replaced, so a text split into its lines averages as it did whole)
function perChar(s, n) {
  const count = charCount(s);
  return count === 0 ? lettersOf("n", n) : lettersOf(s, n) / count;
}

// A box's sides from CSS (as layout.rs `sides`), and its margin and its border with padding.
function sides(n, all, side) {
  const a = cssNum(n, all) ?? 0;
  const s = (k) => cssNum(n, side(k)) ?? a;
  return { t: s("top"), r: s("right"), b: s("bottom"), l: s("left") };
}
const NONE = { t: 0, r: 0, b: 0, l: 0 };
// (kept by the CSS they come from: a long list's rows are placed twice each as they are measured)
const insetsOf = new WeakMap();
export function insets(n) {
  if (!n.css) return [NONE, NONE];
  const key = n.k === "button" || n.k === "chip" ? null : n.css;
  const was = key && insetsOf.get(key);
  if (was) return was;
  const v = insetsNow(n);
  if (key) insetsOf.set(key, v);
  return v;
}
function insetsNow(n) {
  const m = sides(n, "margin", (s) => `margin-${s}`);
  const b = sides(n, "border-width", (s) => `border-${s}-width`);
  const p = sides(n, "padding", (s) => `padding-${s}`);
  // a button's or chip's padding replaces its own on the sides given (its own is in its width)
  const own = n.k === "button" ? 10 : n.k === "chip" ? 8 : 0;
  if (own) {
    const given = (s) => n.css.padding != null || n.css[`padding-${s}`] != null;
    if (given("left")) p.l -= own;
    if (given("right")) p.r -= own;
  }
  return [m, { t: b.t + p.t, r: b.r + p.r, b: b.b + p.b, l: b.l + p.l }];
}
const hOf = (s) => s.l + s.r, vOf = (s) => s.t + s.b;
// a width from CSS: px, or a part of the parent's ("50%")
function cssLen(n, k, parent) {
  const v = n.css?.[k];
  if (typeof v === "number") return v;
  if (typeof v === "string" && v.endsWith("%")) return Math.floor((parent * parseFloat(v)) / 100);
  return undefined;
}
const grow = (n) => cssNum(n, "flex") ?? cssNum(n, "flex-grow");
const charCount = chars;
// `drawn(s, n)`: a host's measure of a text as drawn (rowButtonAt), else the estimate
let drawn = null;
const textWidth = (s, n) => drawn?.(s, n) ?? Math.ceil(lettersOf(s, n));
const chipTextWidth = (s) => Math.ceil(lettersWidth(s, 12, false, false));

export function wrapLines(s, w) {
  const out = [];
  for (const para of s.split("\n")) {
    let line = "";
    for (const word of para.split(" ")) {
      const need = charCount(line) + (line ? 1 : 0) + charCount(word);
      if (line && need > w) {
        out.push(line);
        line = "";
      }
      if (line) line += " ";
      line += word;
      while (charCount(line) > w && w > 0) {
        const cs = [...line];
        out.push(cs.slice(0, w).join(""));
        line = cs.slice(w).join("");
      }
    }
    out.push(line);
  }
  return out;
}

// A text's lines at `w` pixels, word by word as each line measures (as layout.rs `wrap_px`): a
// line of wide letters is not cut. Kept 4 % short of `w` (the host's font is not the table).
// Mono text by its columns (all letters alike).
function wrapPx(s, n, w) {
  if (has(n, "mono")) return wrapLines(s, Math.max(1, Math.floor(w / perChar(s, n))));
  const room = w * 0.96;
  // `md` runs in bold or code: each letter as wide as its run draws it
  if (n.runs?.some((r) => r.b || r.mono) && n.runs.map((r) => r.text).join("") === s) {
    return wrapLetters(s, n.runs.flatMap((r) => [...r.text].map((ch) => lettersWidth(ch, fontSizeOf(n), !!r.mono, boldOf(n) || !!r.b))), room);
  }
  const wide = (x) => lettersWidth(x, fontSizeOf(n), false, boldOf(n));
  const fits = (x) => wide(x) <= room;
  const space = wide(" ");
  const out = [];
  for (const para of s.split("\n")) {
    // (the line's width added up word by word: measured whole for each word, a long paragraph
    // took Herdr past its time)
    let line = "", lineW = 0;
    for (const word of para.split(" ")) {
      const wordW = wide(word);
      if (line && lineW + space + wordW > room) {
        out.push(line);
        line = "";
      }
      lineW = line ? lineW + space + wordW : wordW;
      line = line ? `${line} ${word}` : word;
      // a word longer than the line: cut where it no longer fits
      while (lineW > room) {
        const cs = [...line];
        let k = 1;
        while (k < cs.length && fits(cs.slice(0, k + 1).join(""))) k++;
        if (k >= cs.length) break;
        out.push(cs.slice(0, k).join(""));
        line = cs.slice(k).join("");
        lineW = wide(line);
      }
    }
    out.push(line);
  }
  return out;
}
// A text's lines, each letter of the width given (as layout.rs wrap_letters)
function wrapLetters(s, widths, room) {
  const cs = [...s], sums = [0], out = [];
  for (const w of widths) sums.push(sums[sums.length - 1] + w);
  const fits = (a, b) => sums[b] - sums[a] <= room;
  const text = (a, b) => cs.slice(a, b).join("");
  let a = 0, b = 0, i = 0;
  for (;;) {
    let j = i;
    while (j < cs.length && cs[j] !== " " && cs[j] !== "\n") j++;
    if (b > a && !fits(a, j)) {
      out.push(text(a, b));
      a = i;
    } else if (b === a) a = i;
    b = j;
    // a word longer than the line: cut where it no longer fits
    while (!fits(a, b)) {
      let k = 1;
      while (a + k < b && fits(a, a + k + 1)) k++;
      if (a + k >= b) break;
      out.push(text(a, a + k));
      a += k;
    }
    if (j === cs.length || cs[j] === "\n") {
      out.push(text(a, b));
      a = b = j + 1;
    }
    if (j === cs.length) return out;
    i = j + 1;
  }
}
const fontSizeOf = fontSize;
const boldOf = (n) => has(n, "strong");

const wrappedLines = (s, n, w) => {
  const lines = wrapPx(s, n, w).length;
  return n.lines != null ? Math.min(lines, Math.max(1, n.lines)) : lines;
};
// a wrapped text's lines kept to `most` (`wrap N`), the last one kept ending in "…" (as text.rs)
function atMost(lines, most, w) {
  if (most == null || lines.length <= most) return lines;
  lines = lines.slice(0, Math.max(1, most));
  const kept = [...lines[lines.length - 1]].slice(0, Math.max(1, w) - 1).join("");
  lines[lines.length - 1] = `${kept.trimEnd()}…`;
  return lines;
}
const BAR_MIN = 40, DOT = 8;

// The width an element wants (margins in), and whether it stretches (as layout.rs `intrinsic`).
function intrinsic(n) {
  let [w, fills] = intrinsicContent(n);
  if (!n.css) return [w, fills];
  const [m, inner] = insets(n);
  const g = grow(n);
  if (g !== undefined) fills = g > 0;
  if (n.w == null && !fills) w += hOf(inner);
  const lo = cssNum(n, "min-width"), hi = cssNum(n, "max-width");
  if (lo !== undefined) w = Math.max(w, lo);
  if (hi !== undefined) w = Math.min(w, hi);
  return [w + hOf(m), fills];
}
// what a child wants in a parent `parent` wide: a part of the parent resolved
function want(k, parent) {
  const r = intrinsic(k);
  if (typeof k.css?.width !== "string") return r;
  return [(cssLen(k, "width", parent) ?? 0) + hOf(insets(k)[0]), false];
}
// a row's children's widths (as layout.rs `row_widths`): what fills shares what is left by its
// weight, kept within its min-width/max-width, at least 40 px unless its min-width says less
function rowWidths(n, w, gap) {
  const ks = n.kids ?? [];
  const kids = ks.map((k) => want(k, w));
  const fixed = kids.filter((k) => !k[1]).reduce((a, k) => a + k[0], 0);
  const gaps = gap * Math.max(0, kids.length - 1);
  const bound = (k, which) => {
    // a `fill`'s `min-width=0` is what makes it one: it still keeps 40 px while there is room
    if (which === "min-width" && has(k, "fill")) return undefined;
    const x = cssLen(k, which, w);
    return x === undefined ? undefined : x + hOf(insets(k)[0]);
  };
  const weight = (k) => Math.max(0, grow(k) ?? 1);
  const frozen = ks.map(() => undefined);
  const unitNow = () => {
    const taken = frozen.reduce((a, f) => a + (f ?? 0), 0);
    const wsum = ks.reduce((a, c, i) => a + (kids[i][1] && frozen[i] === undefined ? weight(c) : 0), 0);
    return wsum > 0 ? (w - fixed - gaps - taken) / wsum : null;
  };
  for (let round = 0; round <= ks.length; round++) {
    const unit = unitNow();
    if (unit === null) break;
    let changed = false;
    ks.forEach((c, i) => {
      if (!kids[i][1] || frozen[i] !== undefined) return;
      const size = unit * weight(c), hi = bound(c, "max-width"), lo = bound(c, "min-width");
      if (hi !== undefined && size > hi) {
        frozen[i] = hi;
        changed = true;
      } else if (lo !== undefined && size < lo) {
        frozen[i] = lo;
        changed = true;
      }
    });
    if (!changed) break;
  }
  const unit = unitNow() ?? 0;
  const widths = ks.map((c, i) => (!kids[i][1] ? kids[i][0] : frozen[i] !== undefined ? frozen[i] : Math.max(unit * weight(c), bound(c, "min-width") ?? BAR_MIN)));
  // a row that scrolls sideways keeps its children's widths: what is past its edge is scrolled to
  if (!has(n, "scrolls")) shrink(ks, widths, w - gaps);
  // a canvas in it: how much of it shows, from its left edge (in a list that scrolls sideways it
  // is as wide as all it draws, the rest past the row's edge: its labels are cut at what shows)
  ks.forEach((c, i) => {
    if (c.k !== "canvas") return;
    let x = ks.length > 1 ? (gaps / (ks.length - 1)) * i : 0;
    for (let j = 0; j < i; j++) x += widths[j];
    c.vw = Math.max(0, Math.round(w - x));
  });
  return widths;
}

// A row whose children need more than its `room`: its texts give way (as layout.rs `shrink`):
// `fill` texts first, down to nothing, then `clip` texts by their widths.
function shrink(ks, widths, room) {
  const textWithout = (k, f) => k.k === "text" && !k.wrap && has(k, f) && k.w == null && k.css?.width == null && (k.css?.["min-width"] == null || has(k, "fill"));
  let over = widths.reduce((a, x) => a + x, 0) - room;
  ks.forEach((k, i) => {
    if (over > 0 && textWithout(k, "fill")) {
      const take = Math.min(widths[i], over);
      widths[i] -= take;
      over -= take;
    }
  });
  // clip texts and chips give way together, each in proportion to its width (`flex-shrink=0`
  // keeps one whole); a chip keeps room for "…" and its icon
  const keeps = (k) => k.css?.["flex-shrink"] === 0;
  const chip = (k) => k.k === "chip" && k.w == null && k.css?.width == null && !keeps(k);
  const clip = (k) => (textWithout(k, "clip") && !has(k, "fill") && !keeps(k)) || chip(k);
  const basis = ks.reduce((a, k, i) => a + (clip(k) ? widths[i] : 0), 0);
  if (over > 0 && basis > 0) {
    const part = Math.min(over / basis, 1);
    ks.forEach((k, i) => {
      if (clip(k)) {
        widths[i] -= widths[i] * part;
        if (k.k === "chip") widths[i] = Math.max(widths[i], chipMin(!!k.icon));
      }
    });
  }
}

// the narrowest a chip is drawn: its padding, "…" and its icon (as layout.rs chip_min)
export const chipMin = (icon) => (icon ? 39 : 22);

function intrinsicContent(n) {
  // a canvas's width is its drawing's: it is drawn as wide as its place, keeping its aspect; in
  // a list's row 12 px a unit (`fill`: the room its row leaves), as tall as the row
  if (n.k === "canvas" && n.row && !has(n, "fill")) return [rowCanvasW(n), false];
  if (has(n, "fill") || n.k === "canvas") return [BAR_MIN, true];
  if (n.w != null) return [n.w, false];
  switch (n.k) {
    case "text":
      return n.wrap ? [BAR_MIN, true] : [textWidth(n.text, n), false];
    case "image":
      // an image that pans spans its place, as a canvas does (unless it has a width)
      return n.pan ? [BAR_MIN, true] : [imageSize(n.w, n.h)[0], false];
    case "bar":
    case "chart":
      return [BAR_MIN, true];
    // a diff spans its column (its own panes, scrolled)
    case "diff":
      return [320, true];
    case "button":
      return [textWidth(n.label, n) + 20, false];
    case "toggle":
      return [textWidth(n.label, n) + 22, false];
    case "input":
      return [n.w ?? 160, n.w == null];
    case "chip":
      return [chipTextWidth(n.label) + 16 + (n.icon ? 17 : 0), false];
    case "icon":
      return [n.w ?? 16, false];
    case "dot":
      return [DOT, false];
    case "list":
    case "item": {
      const rows = n.k === "list" && n.lazy ? (n.count ? [n.row(0)] : []) : n.kids ?? [];
      return [rows.reduce((a, k) => Math.max(a, intrinsic(k)[0]), 0) + (n.k === "list" ? ROW_SIDES : 0), true];
    }
    case "column":
      return (n.kids ?? []).map(intrinsic).reduce(([w, f], [kw, kf]) => [Math.max(w, kw), f || kf], [0, false]);
    // first child sizes the stack (as layout.rs)
    case "stack":
      return n.kids?.length ? intrinsic(n.kids[0]) : [0, false];
    // as wide as what it hangs from (as layout.rs)
    case "popover":
      return n.kids?.length ? intrinsic(n.kids[0]) : [0, false];
    case "row": {
      // a row that scrolls sideways spans its column, as a list does
      if (!n.wrap && has(n, "scrolls")) return [BAR_MIN, true];
      const kids = (n.kids ?? []).map(intrinsic);
      if (n.wrap) return [kids.reduce((a, k) => Math.max(a, k[0]), 0), true];
      return [kids.reduce((a, k) => a + k[0], 0) + n.gap * Math.max(0, kids.length - 1), kids.some((k) => k[1])];
    }
  }
  return [0, false];
}

// Places n with width w at y; returns its height. `widths` (a Map) gets each element's width.
// The button of a list's row (an `item`) at `x` across the row's content, `width` wide, as the
// reference layout places it, or null: a host whose rows take one click (gpui's virtual list)
// finds with it which of a row's buttons was pressed. `measure(s, n)`: the width of a text or
// button label as the host draws it (undefined: not known), which the estimates would miss.
// The button or clicked image of a list's row at x (and y, from the row's top, when given): a
// virtual list's rows hold no handlers, so the list's click finds it (a gallery's grid of
// thumbnails in one row: rows of pictures in a column).
const asks = (n) => !!(n.set?.length || n.run || n.send != null || n.expand || n.copy != null);
export function rowButtonAt(item, width, x, measure = null, y = null) {
  const widths = new Map();
  drawn = measure;
  boxes = new Map();
  let placed;
  try {
    place(item, 0, width, Infinity, widths);
    placed = boxes;
  } finally {
    drawn = null;
    boxes = null;
  }
  let hit = null;
  const inY = (n) => {
    if (y == null) return true;
    const b = placed.get(n.id);
    return !b || (y >= b.y && y < b.y + b.h);
  };
  const walk = (n, x0, w) => {
    if (hit) return;
    // a text's link with a click (`md … on url = link`): the run under the press
    if (n.k === "text" && n.runs?.some(linkClicked)) {
      if (x >= x0 && x < x0 + w && inY(n)) hit = linkAt(n, x - x0, y == null ? 0 : y - (placed.get(n.id)?.y ?? 0), measure);
      return;
    }
    // (an image without a click is shown large by the host, unless the row itself is clicked)
    if (n.k === "button" || (n.k === "image" && (asks(n) || !asks(item)))) {
      if (x >= x0 && x < x0 + w && inY(n)) hit = n;
      return;
    }
    if (!inY(n)) return;
    let cx = x0, lineY = null;
    for (const k of n.kids ?? []) {
      const kw = widths.get(k.id) ?? w;
      // a wrapping row: a child placed lower than the last starts a line at the left
      if (n.k === "row" && n.wrap) {
        const ky = placed.get(k.id)?.y;
        if (lineY != null && ky != null && ky > lineY) cx = x0;
        lineY = ky ?? lineY;
      }
      walk(k, cx, kw);
      if (n.k === "row") cx += kw + (n.gap ?? 0);
    }
  };
  walk(item, 0, width);
  return hit;
}
const linkClicked = (r) => r.link != null && (r.set?.length || r.run || r.send != null || r.expand);
// The link run of a text at x, y from its box's top, or null: its lines (a text in a row comes
// split into them) as tall as the host draws them, its runs side by side as they measure
// (`measure`: the host's width of a line as drawn; the runs' estimates are scaled to it)
function linkAt(n, x, y, measure = null) {
  const mono = has(n, "mono"), bold = has(n, "strong");
  const size = fontSize(n);
  const line = Math.max(0, Math.floor(y / Math.round(size * 1.4)));
  const lineText = String(n.text).split("\n")[line] ?? "";
  const est = lettersWidth(lineText, size, mono, bold), real = measure?.(lineText, n);
  const kx = real > 0 && est > 0 ? real / est : 1;
  let at = 0, cx = 0;
  for (const r of n.runs) {
    const parts = String(r.text).split("\n");
    for (let j = 0; j < parts.length; j++) {
      if (j > 0) {
        at++;
        cx = 0;
      }
      const w = lettersWidth(parts[j], size, mono || !!r.mono, bold || !!r.b) * kx;
      if (at === line && x >= cx && x < cx + w) return linkClicked(r) ? r : null;
      cx += w;
    }
    if (at > line) return null;
  }
  return null;
}

// where `place` puts each element (id -> {y, h}), while rowButtonAt asks
let boxes = null;

let inItem = 0; // how many list rows `place` is inside
// A text box's height: one line, or `lines`; a box of lines that sends with Enter grows from one
// line with its text's lines, up to `lines` (as layout.rs input_height)
export const inputHeight = (n) => (!n.lines ? 28 : (n.enter ? Math.min(n.lines, Math.max(1, String(n.value ?? "").split("\n").length)) : n.lines) * 18 + 12);

// A canvas in a list's row without `fill`: 12 px a unit of its width (as layout.rs row_canvas_w)
export const rowCanvasW = (n) => Math.round((n.w ?? 0) * 12);

// A canvas drawn `w` wide: its height keeps its drawing's aspect (as layout.rs canvas_height)
export const canvasHeight = (n, w) => (n.w > 0 && n.h != null ? Math.round((w * n.h) / n.w) : 0);

// Places n in a slot w wide at y (its margins in it); returns the height it takes, margins in
// (as layout.rs `place`). `widths` gets each element's box width (its border's edge).
const FIXED_H = new Set(["text", "bar", "button", "toggle", "chip", "dot", "row", "column", "stack", "input"]);
function place(n, y, w, screenH, widths) {
  if (!n.css) {
    widths?.set(n.id, w);
    // (a height set as a field, `row height=44` with no other CSS left: as layout.rs)
    let h = placeContent(n, y, w, screenH, widths);
    if (n.h != null && FIXED_H.has(n.k)) h = n.h;
    if (boxes && widths) boxes.set(n.id, { y, h });
    return h;
  }
  const [m, inner] = insets(n);
  const bw = Math.max(0, w - hOf(m));
  widths?.set(n.id, bw);
  // (a list that takes the room left stops at this box's bottom padding, border and margin: layout.rs)
  let h = placeContent(n, y + m.t + inner.t, Math.max(0, bw - hOf(inner)), screenH - m.b - inner.b, widths) + vOf(inner);
  if (n.h != null && FIXED_H.has(n.k)) h = n.h;
  const lo = cssNum(n, "min-height"), hi = cssNum(n, "max-height");
  if (lo !== undefined) h = Math.max(h, lo);
  if (hi !== undefined) h = Math.min(h, hi);
  if (boxes && widths) boxes.set(n.id, { y: y + m.t, h });
  return h + vOf(m);
}

function placeContent(n, y, w, screenH, widths) {
  switch (n.k) {
    case "diff":
      // the room left in its column (full screen), else its height (320 px without): layout.rs
      if ((has(n, "fill") || n.h == null) && Number.isFinite(screenH)) return Math.floor(Math.max(screenH - y, 200));
      return n.h ?? 320;
    case "canvas":
      // in a list's row: as tall as the row (it adds nothing to it)
      if (n.row) return 0;
      // `fill`: the room left in its column, at least its aspect's height or 120 px (as layout.rs)
      if (has(n, "fill") && Number.isFinite(screenH)) return Math.floor(Math.max(screenH - y, Math.min(canvasHeight(n, w), 120)));
      return canvasHeight(n, w);
    case "text":
      return n.wrap ? lineHeight(n) * wrappedLines((unsplit && wholeText.get(n)) || n.text, n, w) : lineHeight(n);
    case "image":
      // `fill` (panned): the room left in its column, at least its height (120 px without)
      if (n.pan && has(n, "fill") && Number.isFinite(screenH)) return Math.floor(Math.max(screenH - y, n.h ?? 120));
      return n.pan ? n.h ?? 240 : imageSize(n.w, n.h)[1];
    case "bar":
      return 8;
    case "chart":
      return n.h ?? 48;
    case "button":
      // the design system's one control height, in a list's row too
      return 24;
    case "toggle":
      return 20;
    case "input":
      return inputHeight(n);
    case "chip":
      return 20;
    case "icon":
      return n.w ?? 16;
    case "dot":
      return DOT;
    case "list": {
      const count = n.lazy ? n.count : (n.kids ?? []).length;
      const first = n.lazy ? (count ? n.row(0) : null) : n.kids?.[0];
      // (a row's content: inside its sides and the bar's gutter, as layout.rs)
      const rowH = first ? place(first, 0, Math.max(0, w - ROW_SIDES), Infinity, null) : 0;
      const room = n.h ?? Math.max(screenH - y, rowH);
      // a list that takes drops keeps its height, empty too: there is room to drop on
      return n.drop && n.h != null ? room : Math.min(rowH * count, room);
    }
    case "item": {
      let cy = y;
      inItem++;
      try {
        for (const k of n.kids ?? []) {
          const [kw, kf] = want(k, w);
          cy += place(k, cy, kf ? w : Math.min(kw, w), screenH, widths);
        }
      } finally {
        inItem--;
      }
      return cy - y;
    }
    // first child sets the stack's size; the rest overlay its full bounds (as layout.rs)
    case "stack": {
      const h = n.kids?.length ? place(n.kids[0], y, w, screenH, widths) : 0;
      for (const k of (n.kids ?? []).slice(1)) place(k, y, w, screenH, widths);
      return h;
    }
    // as tall as what it hangs from; the rest floats over what follows, placed under it (as layout.rs)
    case "popover": {
      const h = n.kids?.length ? place(n.kids[0], y, w, screenH, widths) : 0;
      let cy = y + h + 4;
      // (at its own width when it has one: a long text read in it)
      for (const k of (n.kids ?? []).slice(1)) cy += place(k, cy, k.w ?? w, Infinity, widths);
      return h;
    }
    case "column": {
      let cy = y;
      (n.kids ?? []).forEach((k, i) => {
        if (i > 0) cy += n.gap;
        const [kw, kf] = want(k, w);
        const align = k.css?.["align-self"] ?? n.css?.["align-items"] ?? "start";
        // a row or column with no alignment set spans its column, as gpui and the page stretch it
        const unset = k.css?.["align-self"] == null && n.css?.["align-items"] == null;
        const stretch = align === "stretch" || (unset && (k.k === "row" || k.k === "column" || k.k === "stack"));
        let x = kf || (stretch && k.w == null && k.css?.width == null) ? w : kw;
        if ((k.k === "text" || k.k === "list") && k.w == null) x = Math.min(x, w);
        // a list without `height` takes the room left: what comes after it keeps its own (as layout.rs)
        const after = openList(k) ? (n.kids ?? []).slice(i + 1).reduce((a, s) => a + n.gap + place(s, 0, w, Infinity, null), 0) : 0;
        cy += place(k, cy, x, screenH - after, widths);
      });
      return cy - y;
    }
    case "row": {
      const ks = n.kids ?? [];
      if (n.wrap) {
        const kids = ks.map((k) => want(k, w));
        // between lines: `row-gap`, else the gap
        const lineGap = cssNum(n, "row-gap") ?? n.gap;
        let cx = 0, cy = y, lineH = 0;
        ks.forEach((k, i) => {
          const [kw0, kf] = kids[i];
          const kw = kf ? Math.max(kw0, BAR_MIN) : kw0;
          if (cx > 0 && cx + kw > w) {
            cx = 0;
            cy += lineH + lineGap;
            lineH = 0;
          }
          lineH = Math.max(lineH, place(k, cy, kw, screenH, widths));
          cx += kw + n.gap;
        });
        return cy + lineH - y;
      }
      const kws = rowWidths(n, w, n.gap);
      let rowH = 0;
      const hs = ks.map((k, i) => {
        const h = place(k, y, kws[i], screenH, widths);
        rowH = Math.max(rowH, h);
        return h;
      });
      // where each child is, for a press (rowButtonAt): centred on the row's line, a row of its
      // own height (`row height=44`) centring them in it (as layout.rs and Herdr)
      if (boxes) {
        const lineH = n.h != null ? Math.max(rowH, n.h - vOf(insets(n)[1])) : rowH;
        ks.forEach((k, i) => {
          // (in a list's row, a row without its own height has them at the top, as Herdr draws it)
          // (at the top only when a child may take several lines: a wrapped text, a column)
          const tall = ks.some((c) => c.k === "column" || c.k === "stack" || (c.k === "text" && c.wrap));
          const a = String(k.css?.["align-self"] ?? n.css?.["align-items"] ?? (has(n, "fill") || (n.h == null && tall) ? "start" : "center"));
          if (a === "center" && hs[i] < lineH) place(k, y + Math.round((lineH - hs[i]) / 2), kws[i], screenH, widths);
        });
      }
      // a row that scrolls sideways has its bar's room under it when its children are wider than
      // it (12 px, as layout.rs SCROLL_BAR and Herdr: a message with a code block was 12 px short,
      // then measured, each refresh); one they fit in has none (`over`: false, Herdr draws no band)
      if (!n.wrap && has(n, "scrolls")) {
        const used = kws.reduce((a, b) => a + b, 0) + n.gap * Math.max(0, ks.length - 1);
        n.over = used > w + 0.5;
        if (n.over) rowH += 12;
      }
      return rowH;
    }
  }
  return 0;
}

// a list's one-line row height: its texts unsplit (a row kept from an earlier bind at this width
// may have been split into its lines already), as layout.rs measures it before splitting
const wholeText = new WeakMap();
let unsplit = false;
export function rowHeight(n) {
  unsplit = true;
  try {
    return place(n, 0, 100000, Infinity, null);
  } finally {
    unsplit = false;
  }
}

// Splits the wrapped texts in lists' rows into lines at the width each gets when the widget is
// `screenW` wide, and gives the list each row's height (`sizes`), as src/layout.rs does.
// `budget` (ms): measuring stops when it is spent, the rows from `at` first; the rest keep the
// one-line height and the root gets `measure(ms)`, which goes on and says when all are done (a
// host calls it on its next frames; JavaScript engines in hosts cut off long work).
export function splitWrapped(root, screenW, budget) {
  if (!wraps(root)) return;
  const pending = [];
  const widths = new Map();
  const [iw, fills] = intrinsic(root);
  place(root, 0, fills ? screenW : iw, 1, widths);
  const walk = (n) => {
    if (n.k === "list") {
      const lw = widths.get(n.id);
      // (a list of one-line rows, the files beside a diff: nothing to measure)
      if (lw == null || !n.lazy || !wraps(n)) return;
      // a canvas behind the rows: as wide as a row's content (inside its 6 px sides) less its
      // margins, in pixels
      for (const b of n.behind ?? []) b.pw = Math.max(0, Math.round(lw - ROW_SIDES - (cssNum(b, "margin-left") ?? 0) - (cssNum(b, "margin-right") ?? 0)));
      const had = n.keptSizes?.(lw);
      if (had) {
        n.sizes = had.slice();
        oneHeight(n);
        return;
      }
      n.sizes = new Array(n.count);
      for (let i = 0; i < n.count; i++) n.sizes[i] = n.guess?.(i) ?? n.rowh ?? 18;
      // (an empty list, at -1 or not, has no row to start from)
      const start = Math.max(0, (n.at ?? 0) < 0 ? n.count - 1 : Math.min(n.count - 1, Math.trunc(n.at ?? 0)));
      // the rows from `at` (on screen first), then those before it
      // a followed list (`follow`, a chat): from its end back, the rows it shows (a reply just
      // added is measured before it is drawn, not drawn one line high and cut)
      const order = n.follow ? function* () {
        for (let i = n.count - 1; i >= 0; i--) yield i;
      } : function* () {
        for (let i = start; i < n.count; i++) yield i;
        for (let i = 0; i < start; i++) yield i;
      };
      const it = order();
      n.measure = (ms) => {
        const until = ms == null ? Infinity : Date.now() + ms;
        for (let r = it.next(); !r.done; r = it.next()) {
          const i = r.value;
          n.sizes[i] = n.sizeOf(i, () => {
            return splitRow(n.rowToMeasure ? n.rowToMeasure(i) : n.row(i), lw);
          }, lw);
          if (Date.now() >= until) {
            n.version = (n.version ?? 0) + 1;
            return false;
          }
        }
        n.version = (n.version ?? 0) + 1;
        n.measure = null;
        n.keepSizes?.(lw, n.sizes.slice());
        oneHeight(n);
        return true;
      };
      pending.push(n);
      return;
    }
    // a text kept to N lines, outside a list: cut to them at its width
    if (n.k === "text" && n.wrap && n.lines != null) splitText(n, widths);
    (n.kids ?? []).forEach(walk);
  };
  walk(root);
  // measures more of each list's rows, within `ms`; true once every row is measured
  const more = (ms) => {
    const until = ms == null ? null : Date.now() + ms;
    for (const l of pending) if (l.measure && !l.measure(until == null ? null : Math.max(1, until - Date.now()))) return false;
    return true;
  };
  if (!more(budget)) root.measure = more;
}

// A list's whole sizes kept (heightStore): splitWrapped takes them for the same rows; `useAll(lw)`
// has its rows split at that width as they are bound
function keptSizesOn(list, store, useAll) {
  list.keptSizes = (lw) => {
    const had = store.sizes(lw);
    if (had) useAll(lw);
    return had;
  };
  list.keepSizes = (lw, sizes) => store.keep(lw, sizes);
}

// A row made only to be measured (not drawn): no colours worked out
function alone(make) {
  measuringRow = true;
  try {
    return make();
  } finally {
    measuringRow = false;
  }
}

// A list of rows that do not wrap, measured all one line high (a diff without wrap, its `if`s
// for the file bars, hunks and lines): no `sizes`, the host draws rows of one height (Herdr gets
// one number, not 30,000, and measures none as drawn)
function oneHeight(n) {
  if (n.hasWrap || n.behind?.length || !n.sizes.length) return;
  const h = n.rowh;
  for (const x of n.sizes) if (x !== h) return;
  n.sizes = null;
}

// A list's row split into its lines at the list's width `lw` (its wrapped texts, as measured);
// its height
const WIDE_MONO = /[\u2e80-\uffff]/;
let textsSplit = false;
function splitRow(row, lw) {
  const w = new Map();
  const h = place(row, 0, lw - ROW_SIDES, Infinity, w);
  textsSplit = false;
  splitText(row, w);
  // (no text cut into lines: as placed, not placed again; most lines of code fit)
  return Math.round(textsSplit ? place(row, 0, lw - ROW_SIDES, Infinity, null) : h);
}

function splitText(n, widths) {
  // a canvas in the row: its width in pixels (the host draws its shapes to it)
  if (n.k === "canvas" && n.row) {
    const w = widths.get(n.id);
    if (w != null) n.pw = Math.round(w);
    return;
  }
  if (n.k === "text" && n.wrap && !n.split) {
    wholeText.set(n, n.text);
    const was = n.text;
    const width = widths.get(n.id);
    if (width == null) return;
    // the text's own width: inside its padding and border
    const cols = Math.max(1, Math.floor((width - hOf(insets(n)[1])) / perChar(n.text, n)));
    // mono: the room in the font's size (em), so a line holds what fits by width
    const roomEm = (width - hOf(insets(n)[1])) / fontSize(n);
    if (has(n, "mono")) {
      n.text = n.text
        .split("\n")
        .flatMap((line) => {
          // (a line of narrow letters that fits: itself, as the loop below gives it)
          if (line.length * 0.6 <= roomEm + 1e-9 && !WIDE_MONO.test(line)) return [line];
          const chars = [...line];
          const out = [];
          let at = 0;
          while (at < chars.length || out.length === 0) {
            // as many letters as fit the room by their widths (wide ones take more), at least one
            let end = Math.min(at + 1, chars.length);
            let used = at < chars.length ? monoEm(chars[at]) : 0;
            while (end < chars.length && used + monoEm(chars[end]) <= roomEm + 1e-9) {
              used += monoEm(chars[end]);
              end++;
            }
            // at a space in the line's second half, so words stay whole
            if (end < chars.length) {
              for (let i = end - 1; i >= at + Math.floor((end - at) / 2); i--) {
                if (chars[i] === " ") {
                  end = i + 1;
                  break;
                }
              }
            }
            out.push(chars.slice(at, end).join(""));
            at = end;
          }
          return out;
        })
    } else n.text = wrapPx(n.text, n, width - hOf(insets(n)[1]));
    n.text = atMost(n.text, n.lines, cols).join("\n");
    // a code's runs are cut where its text was (other text is rewrapped: its runs go)
    if (n.runs) {
      if (has(n, "mono") || n.runs.some((r) => r.b || r.i || r.mono || r.s || r.mark || r.link != null)) n.runs = recutRuns(n.runs, n.text);
      else delete n.runs;
    }
    n.split = true;
    if (n.text !== was) textsSplit = true;
  }
  for (const k of n.kids ?? []) splitText(k, widths);
}

// ---------------------------------------------------------------- values

export const lst = (v) => (Array.isArray(v) ? v : []);

// `b[k]`: a list's item by place, a record's member by its key's text
export function at_(b, k) {
  if (Array.isArray(b)) {
    const i = asNum(k);
    return i >= 0 && Math.trunc(i) < b.length ? b[Math.trunc(i)] : null;
  }
  if (isObj(b)) return fieldOf(b, display(k));
  return null;
}

// a map state with one key set (`set open[a.id] = true`)
export const keyOf_ = (was, k, v) => ({ ...(isObj(was) ? was : {}), [display(k)]: v });

// a list of {x, y} as points
export const points_ = (v) => (Array.isArray(v) ? v.map((p) => (p && typeof p === "object" && !Array.isArray(p) ? [asNum(p.x), asNum(p.y)] : [0, 0])) : []);

// one CSS attribute, bound (bind.js applyCss)
export function css1(n, name, x) {
  const v = cssValue(name, x);
  if (v === undefined) return;
  const rest = cssField(n, name, v);
  if (rest !== undefined) (n.css ??= {})[name] = rest;
}

// ---------------------------------------------------------------- list functions
// (bind.js callNow, with the item's expression a function)

export const cfilter = (l, f) => lst(l).filter((x) => truthy(f(x)));
export const cmap = (l, f) => lst(l).map((x) => f(x) ?? null);
export function csort(l, f, desc) {
  const items = lst(l);
  return sortBy(items, items.map(f), desc);
}
export const cnums = (name, l, f) => numbers(name, lst(l).map((x) => asNum(f(x))));

export function cplain(name, vals, env) {
  const p = plain(name, vals, env);
  if (p !== undefined) return p;
  return numbers(name, vals.length === 1 && Array.isArray(vals[0]) ? vals[0].map(asNum) : vals.map(asNum));
}

// flatten(tree, kids[, open]): a row per node, at every depth
export function ctree(l, kids, open) {
  const out = [];
  const walk = (nodes, depth) => {
    for (const node of nodes) {
      const k = kids(node);
      const ks = Array.isArray(k) ? k : [];
      const o = open == null || truthy(open(node));
      out.push({ ...(isObj(node) ? node : { value: node }), depth, kids: ks.length, open: o });
      if (o && depth < MAX_DEPTH) walk(ks, depth + 1);
    }
  };
  walk(lst(l), 0);
  return out;
}

// walk(value[, open[, match[, order]]]); `all`: the match is true without the item (no search)
export function cwalk(v, n, open, all, match, order) {
  const search = n >= 3 && !all, opened = n >= 2 && (n === 2 || all);
  return walkCore({}, () => v, search, opened, search ? match : null, !search && opened ? open : null, true, true, n === 4, n === 4 ? order : null);
}

export function cother(name, l, fs, rest = []) {
  const items = lst(l);
  const [f, g] = fs;
  switch (name) {
    case "count":
      return items.filter((x) => truthy(f(x))).length;
    case "index":
      return items.findIndex((x) => truthy(f(x)));
    case "flatten":
      return items.flatMap((x) => (Array.isArray(x) ? x : [x]));
    case "unique": {
      const seen = new Set();
      return items.filter((x) => {
        const k = jsonOf(f ? f(x) : x);
        if (seen.has(k)) return false;
        seen.add(k);
        return true;
      });
    }
    case "by": {
      const m = {};
      for (const x of items) {
        const k = display(f(x));
        if (!Object.hasOwn(m, k)) m[k] = x;
      }
      return m;
    }
    case "group": {
      const groups = [], at = new Map();
      for (const x of items) {
        const k = f(x), j = jsonOf(k);
        if (!at.has(j)) {
          at.set(j, groups.length);
          groups.push({ key: k, count: 0, items: [] });
        }
        const gr = groups[at.get(j)];
        gr.items.push(x);
        gr.count++;
      }
      return groups;
    }
    case "pack": {
      const spans = items.map((x) => {
        const s = asNum(f(x));
        return [s, Math.max(s, asNum(g(x)))];
      });
      const ord = spans.map((_, i) => i).sort((a, b) => spans[a][0] - spans[b][0] || a - b);
      const lane = new Array(items.length).fill(0), of = new Array(items.length).fill(1), ends = [];
      let group = [], groupEnd = -Infinity, groupLanes = 0, lanes = 0;
      for (const i of ord) {
        const [s, e] = spans[i];
        if (s >= groupEnd && group.length) {
          for (const j of group) of[j] = groupLanes;
          group = [];
          groupLanes = 0;
        }
        let ln = ends.findIndex((x) => x <= s);
        if (ln < 0) ln = ends.length;
        ends[ln] = e;
        lane[i] = ln;
        group.push(i);
        groupEnd = group.length === 1 ? e : Math.max(groupEnd, e);
        groupLanes = Math.max(groupLanes, ln + 1);
        lanes = Math.max(lanes, ln + 1);
      }
      for (const j of group) of[j] = groupLanes;
      return items.map((item, i) => ({ item, lane: lane[i], lanes, of: of[i] }));
    }
    case "lanes": {
      const ids = items.map((x) => display(f(x)));
      const parents = items.map((x) => {
        const v = g(x);
        return Array.isArray(v) ? v.map(display).filter((p) => p !== "") : v == null ? [] : display(v).split(/\s+/).filter(Boolean);
      });
      const rows = lanesOf(ids, parents);
      const width = Math.max(1, ...rows.map((r) => r.used));
      return items.map((item, i) => ({ item, col: rows[i].col, color: rows[i].color, width, lines: rows[i].lines }));
    }
    case "justify": {
      const ratios = items.map((x) => {
        const r = asNum(f(x));
        return Number.isFinite(r) && r > 0 ? r : 1;
      });
      const room = Math.max(1, asNum(rest[0])), height = Math.max(1, asNum(rest[1])), gap = Math.max(0, asNum(rest[2]));
      const rows = [];
      let start = 0;
      while (start < items.length) {
        let end = start, sum = 0, h = height, full = false;
        while (end < items.length) {
          sum += ratios[end];
          end++;
          const fit = (room - gap * (end - start - 1)) / sum;
          if (fit <= height) {
            h = Math.max(1, Math.floor(fit));
            full = true;
            break;
          }
        }
        const inner = room - gap * (end - start - 1);
        const cells = [];
        let used = 0;
        for (let i = start; i < end; i++) {
          const w = full && i === end - 1 ? Math.max(1, inner - used) : Math.max(1, Math.floor(ratios[i] * h));
          used += w;
          cells.push({ item: items[i], w, h });
        }
        rows.push({ items: cells, h });
        start = end;
      }
      return rows;
    }
  }
  return null;
}

// ---------------------------------------------------------------- lists

// A list whose rows are bound when first asked for (bind.js listNode), from the compiled
// widget's closures: `row(item, i)` the row, `click`/`move`/`sel` its click, Up/Down and
// whether it is selected, `deps()` the values around it the row reads (null: the clock, never
// the same).
export function listOf(s) {
  const items = s.items, E = s.E, width = E.width;
  const made = new Map();
  const splitAt = new Map(); // row -> the list width its kept height was for
  let splitAll = null; // every row's, when all its sizes were kept
  // a row's height kept: the row, bound now or when drawn, split at the width it was measured at
  const keptHeight = (i, lw, h) => {
    splitAt.set(i, lw);
    if (made.has(i)) splitRow(made.get(i), lw);
    return h;
  };
  const eager = s.eager;
  const list = {
    id: s.id,
    k: "list",
    count: items.length,
    lazy: true,
    clicked: items.length > 0 && s.clicked,
    rowId: (i) => `${s.rowId}#${i}`,
    itemKey: (i) => (i >= 0 && i < items.length ? sameKey(items[i]) : null),
    isMade: (i) => made.has(i) || (eager && !!list.all),
    row(i) {
      if (i < 0 || i >= items.length) return null;
      let r = made.get(i);
      if (!r) {
        if (eager && !list.all) {
          list.all = items.map((_, j) => bindRow(j));
          finishBars(list.all);
          list.all.forEach((x, j) => made.set(j, x));
          return made.get(i);
        }
        r = bindRow(i);
        made.set(i, r);
        // (its height kept from an earlier bind, this row not measured: split as that one was)
        const lw = splitAt.get(i) ?? splitAll;
        if (lw != null) splitRow(r, lw);
      }
      return r;
    },
    selectedIndex() {
      if (!s.sel) return -1;
      if (list.sel === undefined) {
        list.sel = -1;
        for (let i = 0; i < items.length; i++)
          if (s.sel(items[i], i)) {
            list.sel = i;
            break;
          }
      }
      return list.sel;
    },
    clickAt: (i) => (i >= 0 && i < items.length ? s.click(items[i], i) : null),
    moveAt: (i) => (i >= 0 && i < items.length ? s.move(items[i], i) : null),
    sizes: null,
    hasWrap: s.hasWrap,
    varies: s.varies,
  };
  if (s.drop) {
    list.drop = true;
    const d = E.drop;
    if (d && d.list === s.id) list.dropped = s.dropped(d);
  }
  const key = s.key, cache = s.cache;
  let kept = cache.get(key);
  if (!kept) cache.set(key, (kept = new WeakMap()));
  let keptAt = cache.get(`${key}@`);
  if (!keptAt) cache.set(`${key}@`, (keptAt = new Map()));
  const deps = s.deps ? s.deps() : null;
  const holds = (entry) => entry.width === width && sameVals(entry.deps, deps);
  // what its size reads (not its colours, clicks or selection): its height holds while these do
  const store = heightStore(cache, key, items, width, s.hdeps ? s.hdeps() : null);
  function bindRow(i) {
    const item = items[i];
    const keepable = item !== null && typeof item === "object" && !eager;
    if (keepable) {
      const entry = kept.get(item)?.get(i);
      if (entry && holds(entry)) {
        list.reused = (list.reused ?? 0) + 1;
        return entry.row;
      }
    }
    const row = s.row(item, i);
    if (keepable) {
      let byIndex = kept.get(item);
      if (!byIndex) kept.set(item, (byIndex = new Map()));
      const sig = JSON.stringify(row), old = byIndex.get(i) ?? keptAt.get(i);
      if (old && old.width === width && old.sig === sig && !sig.includes('"k":"list"')) {
        old.deps = deps;
        byIndex.set(i, old);
        list.reused = (list.reused ?? 0) + 1;
        return old.row;
      }
      const entry = { row, width, sig, deps };
      byIndex.set(i, entry);
      keptAt.set(i, entry);
    }
    return row;
  }
  let lastHeights = cache.get(`${key}#h`);
  if (!lastHeights) cache.set(`${key}#h`, (lastHeights = new WeakMap()));
  let lastAt = cache.get(`${key}#at`);
  if (!lastAt) cache.set(`${key}#at`, (lastAt = { width, hs: [] }));
  list.guess = (i) => {
    const item = items[i];
    const was = item !== null && typeof item === "object" ? lastHeights.get(item) : null;
    if (was && was.width === width) return was.h;
    return lastAt.width === width ? lastAt.hs[i] ?? null : null;
  };
  // the heights its rows were measured at, by item and place (with the widths and what sizes a
  // row read then)
  // rows whose height only some `if`s change: one row measured per way they go
  const conds = list.varies ? s.conds() : null;
  const bySig = conds ? new Map() : null;
  list.sizeOf = (i, measure, lw) => {
    const item = items[i];
    let sig = null;
    if (bySig) {
      const way = sigOf(conds, (c) => c.cond(item, i));
      if (way) {
        sig = way.join("");
        if (bySig.has(sig)) return bySig.get(sig);
      }
    }
    // its height measured before, while what sizes it reads was the same: no row bound (a diff's
    // 30,000 lines on each Tab, which only moves the accent)
    const was = store?.get(i, lw);
    if (was != null) return keptHeight(i, lw, was);
    const h = measure();
    if (sig != null) bySig.set(sig, h);
    if (item !== null && typeof item === "object") lastHeights.set(item, { width, h });
    if (lastAt.width !== width) lastAt = { width, hs: [] };
    lastAt.hs[i] = h;
    cache.set(`${key}#at`, lastAt);
    store?.set(i, lw, h);
    // (the row measure() bound for it is not kept: bound again when drawn, split as measured)
    return keptHeight(i, lw, h);
  };
  // A row to measure: the one bound already, else one made for it alone (not kept: a diff's
  // 30,000 highlighted lines held with their signatures ran QuickJS out of memory)
  list.rowToMeasure = (i) => (eager || made.has(i) ? list.row(i) : i >= 0 && i < items.length ? alone(() => s.row(items[i], i)) : null);
  if (store) keptSizesOn(list, store, (lw) => {
    splitAll = lw;
    for (const r of made.values()) splitRow(r, lw);
  });
  if (s.wrapsFree && items.length) list.wrapsMemo = s.wrapsFree();
  if (s.h !== undefined) list.h = s.h;
  if (s.at !== undefined) list.at = s.at;
  if (s.scroll > 0) {
    list.scroll = s.scroll;
    if (s.scrollFrom !== undefined) list.scrollFrom = s.scrollFrom;
    if (s.panState) list.panState = s.panState;
  }
  if (s.follow) list.follow = true;
  if (s.end) list.end = s.end;
  if (s.seen) list.seen = s.seen;
  if (s.css) s.css(list);
  if (s.behind) {
    list.behind = s.behind;
    list.hasWrap = true;
  }
  if (items.length) list.rowh = Math.round(rowHeight(list.row(0)));
  return list;
}

// ---------------------------------------------------------------- the tree

// The bound widget's root (bind.js `bind` after its elements): one element is the root, more
// stand in a column; keys, timers, `when`s; lists' navigation; wrapped texts split at the width.
export function finishRoot(kids, keys, timers, whens, env, sized) {
  for (const k of kids) defaultBars(k);
  const root = kids.length === 1 ? kids[0] : { id: "root", k: "column", gap: 4, kids };
  if (env.full || env.height != null) fillToLists(root);
  if (keys.length) root.keys = keys;
  if (timers.length) root.timers = timers;
  if (whens.length) root.whens = whens;
  assignNav(root);
  if (env.width != null && env.split !== false) splitWrapped(root, env.width, env.budget);
  if (wraps(root)) root.wraps = true;
  if (sized) root.sized = true;
  const h = hints(root);
  if (h.length) root.hints = h;
  return root;
}

// ---------------------------------------------------------------- remembered across binds

// A list function's value at one place in the widget, remembered by its list (the same array:
// the same data, kept by sameAsBefore) and the values its other arguments read; a few kept.
export function memo_(slot, l, deps, f) {
  if (!(l && typeof l === "object") || (Array.isArray(l) && l.length < 64)) return f(l);
  for (const e of slot) if (e.l === l && e.d.length === deps.length && e.d.every((v, j) => v === deps[j] || equal(v, deps[j]))) return e.v;
  const v = f(l);
  slot.unshift({ l, d: deps, v });
  if (slot.length > 4) slot.pop();
  return v;
}

// A call that reads only the item (`lower(it)`): its value per item, a text by its letters, a
// record or list by itself (the same object: the same data).
export const column_ = () => ({ t: new Map(), o: new WeakMap() });
export function col_(c, it, f) {
  if (typeof it === "string") {
    let v = c.t.get(it);
    if (v === undefined) {
      if (c.t.size > 200000) c.t.clear();
      c.t.set(it, (v = f() ?? null));
    }
    return v;
  }
  if (it !== null && typeof it === "object") {
    let v = c.o.get(it);
    if (v === undefined) c.o.set(it, (v = f() ?? null));
    return v;
  }
  return f();
}

// A canvas outside loops: its nodes kept while the values it reads hold and the width is the
// same (not when the host binds for a drawing, a pointer or a drop on it).
export function keep_(slot, deps, E, f) {
  const live = !E.drawn && !E.point && !E.drop;
  if (live && deps && slot.v && slot.w === E.width && slot.d.length === deps.length && slot.d.every((v, j) => v === deps[j] || equal(v, deps[j]))) return slot.v;
  const v = f();
  if (live && deps && v.length === 1) Object.assign(slot, { v, d: deps, w: E.width });
  return v;
}

// the varying conditions of a row's parts, one list (null: some part's rows are each measured)
export const conds_ = (...parts) => (parts.some((p) => p === null) ? null : parts.flat());

// ---------------------------------------------------------------- states (was bind.js)

const kindOf = (v) => (v === null || v === undefined ? "null" : Array.isArray(v) ? "list" : typeof v);

// The states' values: the first values, overridden by `given` where it names a state with a value
// of the same kind.
// The values of the states the widget keeps (`state open = {} kept`): what a host stores, per
// widget and its parameters, and gives back to `states` when it shows the widget again.
export function keptStates(ir, st) {
  const out = {};
  for (const s of ir.states ?? []) if (s.kept && st?.[s.name] !== undefined) out[s.name] = st[s.name];
  return out;
}

export function states(ir, given = {}) {
  const out = {};
  for (const s of ir.states ?? []) {
    const g = given?.[s.name];
    out[s.name] = g !== undefined && kindOf(g) === kindOf(s.first) ? g : s.first;
  }
  return out;
}

// The plain tree with every list's rows as `kids`, as `glisk herdr` prints it.
export function materialize(n) {
  const out = {};
  for (const [k, v] of Object.entries(n)) {
    // (a diff's `all` is its own value; a list's is its rows, made)
    if (k === "all" && n.k === "diff") {
      out[k] = v;
      continue;
    }
    if (typeof v === "function" || ["lazy", "isMade", "wantsMore", "count", "clicked", "sizes", "hasWrap", "varies", "template", "sel", "all", "wrapsMemo", "autoMax", "split", "vw", "reused", "measure", "version", "over"].includes(k)) continue;
    out[k] = v;
  }
  if (n.lazy) {
    const rows = rowsOf(n).map((r, i) => (n.sizes ? { ...materialize(r), h: n.sizes[i] } : materialize(r)));
    if (rows.length) out.kids = rows;
  } else if (n.kids) out.kids = n.kids.map(materialize);
  return out;
}

// Whether a shape of a canvas behind a list's rows reaches row `i`'s band (as layout.rs in_band)
export function inBand(k, i) {
  let lo, hi;
  if (k.k === "rect") [lo, hi] = [k.y, k.y + k.h];
  else if (k.k === "circle") [lo, hi] = [k.y - k.r, k.y + k.r];
  else if (k.k === "line" && !k.points) [lo, hi] = [Math.min(k.y1, k.y2), Math.max(k.y1, k.y2)];
  else if (k.k === "label") [lo, hi] = [k.y - 0.5, k.y + 0.5];
  else if (k.k === "picture") [lo, hi] = [k.y, k.y + k.h];
  else return true;
  return lo <= i + 1 && hi >= i;
}
