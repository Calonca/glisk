//! Colouring a line of code as diff-js does (its syntax.js, ported): keywords, strings, numbers,
//! comments, calls, types and punctuation, for a handful of languages picked by the file's
//! extension. One line at a time, with nothing carried between lines, so a row is coloured
//! alone when it is bound (a block comment's middle lines are known by their leading `*`).
//! bind.js has the same, and the tests hold the two to the same runs.

/// A run's colour: what the host draws it in (diff-js's token kinds).
pub const TONES: [&str; 7] = ["comment", "string", "number", "keyword", "function", "type", "punctuation"];

struct Lang {
    kw: &'static str,
    line: Option<&'static str>,
    block: bool,
    quotes: &'static str,
    types: bool,
}

const C_LIKE: &str = "if else for while do switch case default break continue return goto sizeof struct union enum typedef static const extern inline void int char short long float double unsigned signed bool true false NULL";

const JS: Lang = Lang { kw: "const let var function return if else for while do switch case default break continue new delete typeof instanceof in of class extends super this import export from as async await yield try catch finally throw null undefined true false void static get set interface type enum implements private public protected readonly declare namespace keyof", line: Some("//"), block: true, quotes: "\"'`", types: true };
const RS: Lang = Lang { kw: "fn let mut const static if else match for while loop break continue return struct enum impl trait pub use mod crate self Self super as in where move ref async await dyn unsafe extern type true false Some None Ok Err", line: Some("//"), block: true, quotes: "\"", types: true };
const PY: Lang = Lang { kw: "def class return if elif else for while break continue pass import from as with try except finally raise lambda yield global nonlocal assert del in is not and or None True False async await self", line: Some("#"), block: false, quotes: "\"'", types: true };
const GO: Lang = Lang { kw: "func package import var const type struct interface map chan go defer select return if else for range switch case default break continue fallthrough goto nil true false", line: Some("//"), block: true, quotes: "\"'`", types: true };
const C: Lang = Lang { kw: "", line: Some("//"), block: true, quotes: "\"'", types: true };
const C_MORE: &str = "class public private protected virtual override namespace using template typename new delete this nullptr auto final package import extends implements throws throw try catch finally";
const SH: Lang = Lang { kw: "if then else elif fi for in do done while until case esac function return local export readonly set unset exit echo true false", line: Some("#"), block: false, quotes: "\"'", types: false };
const CSS: Lang = Lang { kw: "important media import from to", line: None, block: true, quotes: "\"'", types: false };
const DATA: Lang = Lang { kw: "true false null yes no", line: Some("#"), block: false, quotes: "\"'", types: false };

const CONSTANTS: &str = "true false null undefined None True False nil NULL nullptr Some Ok Err self this";
const PUNCT: &str = "{}[]()<>=+-*/%!&|^~?:;,.@#\\";
/// Longer lines are left plain (as diff-js does).
pub const MAX_LINE: usize = 2000;

fn language(path: &str) -> Option<&'static Lang> {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    if name == "makefile" || name == "dockerfile" {
        return Some(&SH);
    }
    // a file name's extension, or a language's name as a code fence gives it (```py, ```rust)
    let ext = name.rsplit_once('.').map_or(name.trim().to_string(), |p| p.1.to_string());
    Some(match ext.as_str() {
        "js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx" | "mts" | "javascript" | "typescript" => &JS,
        "rs" | "rust" => &RS,
        "py" | "python" => &PY,
        "go" | "golang" => &GO,
        "c" | "h" | "cc" | "cpp" | "hpp" | "cxx" | "java" | "kt" | "cs" | "swift" | "dart" | "c++" | "kotlin" | "csharp" => &C,
        "sh" | "bash" | "zsh" | "shell" | "console" => &SH,
        "css" | "scss" => &CSS,
        "json" | "toml" | "yaml" | "yml" | "ini" => &DATA,
        _ => return None,
    })
}

fn has_word(list: &str, w: &str) -> bool {
    list.split(' ').any(|x| x == w)
}

fn keyword(lang: &Lang, w: &str) -> bool {
    has_word(lang.kw, w) || (std::ptr::eq(lang, &C) && (has_word(C_LIKE, w) || has_word(C_MORE, w)))
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$' || c > '\x7f'
}

/// The runs of a line: (text, tone or "" for plain), neighbours of one tone merged and spaces
/// joined to what they follow. None: the language is not known (or the line is too long).
pub fn runs(text: &str, path: &str) -> Option<Vec<(String, &'static str)>> {
    let lang = language(path)?;
    let c: Vec<char> = text.chars().collect();
    if c.len() > MAX_LINE {
        return None;
    }
    let mut out: Vec<(String, &'static str)> = Vec::new();
    let mut add = |kind: &'static str, s: String| {
        if s.is_empty() {
            return;
        }
        if let Some(last) = out.last_mut() {
            if last.1 == kind || s.trim().is_empty() {
                last.0.push_str(&s);
                return;
            }
        }
        out.push((s, kind));
    };
    let t = text.trim_start();
    if lang.block && (t.starts_with("* ") || t == "*" || t.starts_with("*/")) {
        return Some(vec![(text.to_string(), "comment")]);
    }
    let n = c.len();
    let at = |i: usize, s: &str| s.chars().enumerate().all(|(k, ch)| c.get(i + k) == Some(&ch));
    let slice = |a: usize, b: usize| c[a..b].iter().collect::<String>();
    let mut i = 0;
    while i < n {
        let ch = c[i];
        if lang.line.is_some_and(|l| at(i, l)) {
            add("comment", slice(i, n));
            break;
        }
        if lang.block && ch == '/' && c.get(i + 1) == Some(&'*') {
            let mut stop = n;
            let mut k = i + 2;
            while k + 1 < n {
                if c[k] == '*' && c[k + 1] == '/' {
                    stop = k + 2;
                    break;
                }
                k += 1;
            }
            add("comment", slice(i, stop));
            i = stop;
            continue;
        }
        if lang.quotes.contains(ch) {
            let mut j = i + 1;
            while j < n && c[j] != ch {
                j += if c[j] == '\\' { 2 } else { 1 };
            }
            j = n.min(j + 1);
            add("string", slice(i, j));
            i = j;
            continue;
        }
        if ch.is_ascii_digit() {
            let mut j = i + 1;
            while j < n && (is_word(c[j]) || (c[j] == '.' && c.get(j + 1).is_some_and(|d| d.is_ascii_digit()))) {
                j += 1;
            }
            add("number", slice(i, j));
            i = j;
            continue;
        }
        if is_word(ch) {
            let mut j = i + 1;
            while j < n && is_word(c[j]) {
                j += 1;
            }
            let w = slice(i, j);
            let mut k = j;
            while c.get(k) == Some(&' ') {
                k += 1;
            }
            let wc: Vec<char> = w.chars().collect();
            let capital = wc.first().is_some_and(|x| x.is_ascii_uppercase()) && wc.get(1).is_some_and(|x| x.is_ascii_lowercase() || x.is_ascii_digit());
            let kind = if has_word(CONSTANTS, &w) {
                "number"
            } else if keyword(lang, &w) {
                "keyword"
            } else if c.get(k) == Some(&'(') {
                "function"
            } else if lang.types && capital {
                "type"
            } else {
                ""
            };
            add(kind, w);
            i = j;
            continue;
        }
        add(if PUNCT.contains(ch) { "punctuation" } else { "" }, ch.to_string());
        i += 1;
    }
    Some(out)
}
