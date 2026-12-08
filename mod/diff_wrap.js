// The diff view's wrapping (ported from the diff-js mod): pure, no Herdr imports.
// Wrapping by width: how much room a line's characters take, and where to cut it.
//
// Widths are counted in cells, the advance of a plain (ASCII) character of the code font. The
// rest is drawn by whatever font has it, so its width is what the view measured (see
// Widths): a kanji is 1.67 cells wide and an emoji about 2.1 here, and nothing promises that.

const PLAIN = /^[\x20-\x7e]*$/;
// Drawn together with what is before them, or shaped by what is around them: their width alone
// says little, and they are drawn at whatever width the text engine gives them.
const SHAPED = /[\p{M}\p{Cf}\p{Cc}\p{Extended_Pictographic}\p{Emoji_Modifier}\p{Regional_Indicator}֐-ჿក-᢯יִ-﷿ﹰ-﻾]/u;
// Never cut off from what is before them.
const JOINED = /[\p{M}\p{Emoji_Modifier}‌‍⃣︀-️\u{e0020}-\u{e007f}]/u;
const FLAG = /\p{Regional_Indicator}/u;
// All as wide as each other in any font, and too many to measure each.
const IDEOGRAPH = /[、-〯ぁ-ゖァ-ヺー-ヾㄅ-ㆿ㐀-䶿一-鿿豈-﫿！-｠\u{20000}-\u{3fffd}]/u;
const HANGUL = /[가-힣]/u;
const EMOJI = 0x1f600;
const UNKNOWN = 3.4; // cells, until measured

// A character's { key (the one measured for it), shaped, joined, flag, emoji (asks for one) }.
const kinds = new Map();
export function kindOf(cp) {
  let k = kinds.get(cp);
  if (k) return k;
  const c = String.fromCodePoint(cp), shaped = SHAPED.test(c);
  k = {
    key: !shaped && IDEOGRAPH.test(c) ? 0x6f22 : !shaped && HANGUL.test(c) ? 0xd55c : cp,
    shaped, joined: JOINED.test(c), flag: FLAG.test(c), emoji: cp === 0xfe0f,
  };
  if (kinds.size > 20000) kinds.clear();
  kinds.set(cp, k);
  return k;
}
export const isPlain = (text) => PLAIN.test(text);

// How lines are wrapped, all that depends on: `room` (cells), `widths` (key → cells, a map that
// is never changed once here), `slack` (cells: the most a piece drawn at its own width is
// rounded up by). `missing` gathers the characters not measured yet.
export function makeFit(room, widths = new Map(), slack = 0) {
  // `known`: the cells of each character of one code unit, once asked for (0: not yet).
  const known = new Float32Array(0x10000).fill(1, 0x20, 0x7f);
  return { room, cols: Math.max(1, Math.floor(room + 1e-6)), widths, slack, missing: new Set(), known };
}

function cells(fit, cp) {
  const k = kindOf(cp);
  let w = fit.widths.get(k.key);
  if (w === undefined) { fit.missing.add(k.key); w = UNKNOWN; }
  if (k.emoji) {
    const e = fit.widths.get(EMOJI);
    if (e === undefined) fit.missing.add(EMOJI);
    w += e ?? UNKNOWN;
  }
  return k.shaped ? w + fit.slack : w;
}

// A text's width in cells where it is the sum of its characters', else null (a shaped one, or
// one not measured).
export function widthOf(fit, text) {
  if (isPlain(text)) return text.length;
  let n = 0;
  for (const c of text) {
    const cp = c.codePointAt(0);
    if (cp >= 0x20 && cp <= 0x7e) { n++; continue; }
    const k = kindOf(cp), w = k.shaped ? undefined : fit.widths.get(k.key);
    if (w === undefined) return null;
    n += w;
  }
  return n;
}

// A text cut where it changes between characters that have a width of their own and shaped ones.
export function segments(text) {
  if (isPlain(text)) return [text];
  const out = [];
  let from = 0, at = 0, was = null;
  for (const c of text) {
    const cp = c.codePointAt(0), shaped = cp > 0x7e || cp < 0x20 ? kindOf(cp).shaped : false;
    if (was !== null && shaped !== was) {
      // A mark goes with its letter, a keycap with its digit: those are drawn as one.
      const joined = shaped && kindOf(cp).joined;
      let cut = at;
      if (joined) cut -= at >= 2 && /[\udc00-\udfff]/.test(text[at - 1]) ? 2 : 1;
      if (cut > from) out.push(text.slice(from, cut));
      from = Math.max(from, cut);
    }
    was = shaped;
    at += c.length;
  }
  out.push(text.slice(from));
  return out.filter(Boolean);
}

// Whether the text may be cut before index `at`.
function mayCut(text, at) {
  const lo = text.charCodeAt(at);
  if (lo < 0x300) return text.charCodeAt(at - 1) !== 0x200d;
  if (lo >= 0xdc00 && lo <= 0xdfff) return false;
  if (text.charCodeAt(at - 1) === 0x200d) return false;
  const k = kindOf(text.codePointAt(at));
  if (k.joined) return false;
  if (k.flag) { // flags are pairs
    let n = 0;
    for (let j = at; j >= 2 && kindOf(text.codePointAt(j - 2)).flag; j -= 2) n++;
    return n % 2 === 0;
  }
  return true;
}

// Where the line of `text` starting at `start` ends when characters may be as wide as they like.
function wideEnd(text, start, fit) {
  const known = fit.known, room = fit.room + 1e-6, length = text.length;
  let at = start, used = 0;
  while (at < length) {
    const unit = text.charCodeAt(at);
    let w = known[unit], n = 1;
    if (w === 0) {
      if ((unit & 0xf800) === 0xd800) {
        const cp = text.codePointAt(at);
        if (cp > 0xffff) n = 2;
        w = cells(fit, cp);
      } else {
        // Never less than it is (a float of 32 bits may be): and never 0, which is "not yet".
        w = cells(fit, unit) + 1e-5;
        known[unit] = w;
      }
    }
    used += w;
    if (used > room) break;
    at += n;
  }
  if (at >= text.length) return text.length;
  // At least a character a line, and a whole one where there is room for it.
  const first = text.codePointAt(start) > 0xffff ? 2 : 1;
  at = Math.max(at, start + first);
  if (at >= text.length) return text.length;
  for (let k = at; k > start; k--) if (mayCut(text, k)) return k;
  return at;
}

// Where the row starting at `start` ends: after a space, "," or ";" in the last two thirds of
// what fits if there is one, else where no more fits.
function rowEnd(text, start, fit, plain) {
  const end = plain ? Math.min(text.length, start + fit.cols) : wideEnd(text, start, fit);
  if (end >= text.length) return text.length;
  for (let k = end, least = start + Math.floor((end - start) / 3); k > least; k--) {
    const unit = text.charCodeAt(k - 1);
    if ((unit === 0x20 || unit === 0x2c || unit === 0x3b) && (plain || mayCut(text, k))) return k;
  }
  return end;
}

// The rows of a line, [start, end][]. `fit` from makeFit, or a number of cells.
export function wrap(text, fit) {
  if (typeof fit === "number") fit = makeFit(fit);
  const plain = isPlain(text), out = [];
  let start = 0;
  do {
    const end = rowEnd(text, start, fit, plain);
    out.push([start, end]);
    start = end;
  } while (start < text.length);
  return out;
}

// How many they are.
export function wrappedLines(text, fit) {
  const plain = PLAIN.test(text);
  if (plain && text.length <= fit.cols) return 1;
  let n = 0, start = 0;
  do { start = rowEnd(text, start, fit, plain); n++; } while (start < text.length);
  return n;
}
