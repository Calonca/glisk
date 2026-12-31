//! Reading a widget: lines and indentation, tokens, expressions, elements.
//! Every error carries the line and column where it was found.

use crate::json::Value;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Span {
    pub line: u32,
    pub col: u32,
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.col)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diag {
    pub at: Span,
    pub msg: String,
}

impl Diag {
    pub fn new(at: Span, msg: impl Into<String>) -> Diag {
        Diag { at, msg: msg.into() }
    }
}

// ---------------------------------------------------------------- tokens

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Word(String),
    Data(String),
    Num(f64),
    Str(Vec<StrPart>),
    Sym(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub enum StrPart {
    Lit(String),
    Code(Vec<(Tok, Span)>, Span),
}

const SYMS: [&str; 24] = ["{}", "==", "!=", "<=", ">=", "=>", "??", "<", ">", "=", "+", "-", "*", "/", "(", ")", "[", "]", ".", ",", "%", "{", "}", ":"];

fn tok_name(t: &Tok) -> String {
    match t {
        Tok::Word(w) => format!("`{w}`"),
        Tok::Data(w) => format!("`${w}`"),
        Tok::Num(n) => format!("`{}`", crate::json::fmt_num(*n)),
        Tok::Str(_) => "text in quotes".into(),
        Tok::Sym(s) => format!("`{s}`"),
    }
}

/// Splits one line's content (after the indentation) into tokens.
/// `chars` is the whole line; `start` is the index where content begins.
fn lex_line(chars: &[char], line: u32, start: usize, end_on_brace: bool) -> Result<(Vec<(Tok, Span)>, usize), Diag> {
    let mut out = Vec::new();
    let mut i = start;
    let at = |i: usize| Span { line, col: i as u32 + 1 };
    while i < chars.len() {
        let c = chars[i];
        if c == ' ' {
            i += 1;
            continue;
        }
        if c == '\t' {
            return Err(Diag::new(at(i), "a tab: use spaces"));
        }
        if end_on_brace && c == '}' {
            return Ok((out, i));
        }
        if c == '-' && chars.get(i + 1) == Some(&'-') && !end_on_brace {
            break; // a comment to the end of the line
        }
        let span = at(i);
        if c.is_ascii_digit() {
            let s = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                // a dot followed by a letter is a field access, not a decimal point
                if chars[i] == '.' && !chars.get(i + 1).is_some_and(|c| c.is_ascii_digit()) {
                    break;
                }
                i += 1;
            }
            let text: String = chars[s..i].iter().collect();
            let n = text.parse::<f64>().map_err(|_| Diag::new(span, format!("`{text}` is not a number")))?;
            out.push((Tok::Num(n), span));
            continue;
        }
        if c.is_alphabetic() || c == '_' || c == '$' {
            let data = c == '$';
            let s = if data { i + 1 } else { i };
            i = s;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let w: String = chars[s..i].iter().collect();
            if w.is_empty() {
                return Err(Diag::new(span, "`$` must be followed by the data's name, as in `$title`"));
            }
            out.push((if data { Tok::Data(w) } else { Tok::Word(w) }, span));
            continue;
        }
        if c == '"' {
            let (parts, next) = lex_string(chars, line, i)?;
            out.push((Tok::Str(parts), span));
            i = next;
            continue;
        }
        let rest: String = chars[i..chars.len().min(i + 2)].iter().collect();
        if let Some(sym) = SYMS.iter().find(|s| rest.starts_with(**s)) {
            out.push((Tok::Sym(sym), span));
            i += sym.len();
            continue;
        }
        return Err(Diag::new(span, format!("`{c}` is not part of the language")));
    }
    if end_on_brace {
        return Err(Diag::new(at(i), "`{` inside text is not closed with `}`"));
    }
    Ok((out, i))
}

/// Text in quotes, with `{expression}` inside. Returns the parts and the index after the closing quote.
fn lex_string(chars: &[char], line: u32, open: usize) -> Result<(Vec<StrPart>, usize), Diag> {
    let at = |i: usize| Span { line, col: i as u32 + 1 };
    let mut parts = Vec::new();
    let mut lit = String::new();
    let mut i = open + 1;
    loop {
        let Some(&c) = chars.get(i) else {
            return Err(Diag::new(at(open), "text is not closed with `\"`"));
        };
        match c {
            '"' => {
                if !lit.is_empty() || parts.is_empty() {
                    parts.push(StrPart::Lit(lit));
                }
                return Ok((parts, i + 1));
            }
            '\\' => {
                let e = chars.get(i + 1).copied();
                lit.push(match e {
                    Some('n') => '\n',
                    Some('t') => '\t',
                    Some('"') => '"',
                    Some('\\') => '\\',
                    Some('{') => '{',
                    Some('}') => '}',
                    _ => return Err(Diag::new(at(i), "unknown escape: use \\\" \\\\ \\n \\t \\{ \\}")),
                });
                i += 2;
            }
            '{' if chars.get(i + 1) == Some(&'{') => return Err(Diag::new(at(i), "`{` inside text starts a value (`{x.name}`); a brace itself is written \\{ (and \\})")),
            '{' => {
                if !lit.is_empty() {
                    parts.push(StrPart::Lit(std::mem::take(&mut lit)));
                }
                let (toks, close) = lex_line(chars, line, i + 1, true).map_err(|d| {
                    if d.msg.starts_with("text is not closed") {
                        Diag::new(at(i), "`{` inside text is not closed with `}`")
                    } else {
                        d
                    }
                })?;
                if toks.is_empty() {
                    return Err(Diag::new(at(i), "empty `{}` inside text"));
                }
                parts.push(StrPart::Code(toks, at(i + 1)));
                i = close + 1;
            }
            '}' => return Err(Diag::new(at(i), "a lone `}` inside text: write \\}")),
            c => {
                lit.push(c);
                i += 1;
            }
        }
    }
}

// ---------------------------------------------------------------- expressions

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub at: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    Num(f64),
    Bool(bool),
    Text(Vec<TextPart>),
    Data(String),
    Name(String),
    Field(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>), // then, condition, otherwise
    Call(String, Vec<Expr>),
    /// `{text: q, done: false}`: a record made here (its fields in the order written).
    Rec(Vec<(String, Expr)>),
    /// `[a, b]`: a list made here.
    List(Vec<Expr>),
    /// `c => …`: a list function's later argument with its item named (`it` stays the outer one).
    Fn(String, Box<Expr>),
    /// No value: what a style word's attribute is while its condition does not hold (`good if c`
    /// is `color=("good" if c else <nothing>)`). Made by the parser, never written.
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TextPart {
    Lit(String),
    Expr(Expr),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    /// `a ?? b`: a, unless it is missing (nothing); then b.
    Else,
}

impl BinOp {
    pub fn text(self) -> &'static str {
        use BinOp::*;
        match self {
            Add => "+",
            Sub => "-",
            Mul => "*",
            Div => "/",
            Rem => "%",
            Eq => "==",
            Ne => "!=",
            Lt => "<",
            Le => "<=",
            Gt => ">",
            Ge => ">=",
            And => "and",
            Or => "or",
            Else => "??",
        }
    }
}

/// Which syntax a widget is read in: the current one, or the older one
/// (read only to convert it). `raw`: as written, for printing it again (the style words kept,
/// classes not folded in, parts not resolved, a list's `rows` canvases left in place).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mode {
    pub legacy: bool,
    pub raw: bool,
}

thread_local! {
    static MODE: std::cell::Cell<Mode> = const { std::cell::Cell::new(Mode { legacy: false, raw: false }) };
    /// The states of the widget being read, with their first values (a hover sets one back).
    static FIRSTS: std::cell::RefCell<Vec<(String, Value)>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn mode() -> Mode {
    MODE.with(|m| m.get())
}
fn legacy() -> bool {
    mode().legacy
}

/// Runs `f` with the parser in `m`, then puts the mode back.
pub fn with_mode<T>(m: Mode, f: impl FnOnce() -> T) -> T {
    let was = MODE.with(|x| x.replace(m));
    let out = f();
    MODE.with(|x| x.set(was));
    out
}

/// The old syntax: the widget it means.
pub fn parse_legacy(src: &str) -> Result<Widget, Vec<Diag>> {
    with_mode(Mode { legacy: true, raw: false }, || parse(src))
}

/// The new syntax, whatever the default.
pub fn parse_new(src: &str) -> Result<Widget, Vec<Diag>> {
    with_mode(Mode { legacy: false, raw: false }, || parse(src))
}

thread_local! {
    /// The `fn`s of the widget being read, by name: calls to them are known (set while a widget
    /// is parsed, its header first).
    static USER_FNS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// `fn name(a, b) = expr`: a pure helper. Its body reads only its parameters (not states, data or
/// the host's values: pass them in, so what it depends on is its arguments), and calls only the
/// standard functions and the `fn`s above it (never itself).
#[derive(Clone, Debug, PartialEq)]
pub struct FnDef {
    pub name: String,
    pub params: Vec<String>,
    pub body: Expr,
    pub at: Span,
}

pub const FUNCTIONS: [&str; 60] = [
    "len", "sum", "max", "min", "round", "when", "past", "starts", "slice", "take", "skip", "reverse", "unique", "sort", "filter", "count", "index", "group",
    "flatten", "walk", "keys", "entries", "has", "split", "join", "ends", "contains", "lower", "upper", "trim", "string", "number", "replace", "substring", "pad", "date",
    "day", "clock", "weekday", "days", "map", "merge", "concat", "random", "local", "measure",
    "fit", "by", "floor", "ceil", "justify",
    "md_blocks", "md_doc", "get", "abs", "sqrt", "mark", "lanes", "fixed", "pack",
];

/// Whether a click mentions a name.
pub fn click_mentions(c: &Click, name: &str) -> bool {
    c.when.as_ref().is_some_and(|w| mentions_name(w, name))
        || c.set.iter().any(|s| mentions_name(&s.value, name) || s.key.as_ref().is_some_and(|k| mentions_name(k, name)))
        || match &c.then {
            Some(Action::Send(m)) => mentions_name(m, name),
            Some(Action::Run { args, .. }) => args.iter().any(|a| mentions_name(a, name)),
            None => false,
        }
}

/// The lists named with `as` (`list r in $rows as sel`), outermost first, with whether each is
/// inside a `for` or `list`.
pub fn selected_lists(root: &[Elem]) -> Vec<(&Elem, bool)> {
    fn walk<'a>(es: &'a [Elem], inside: bool, out: &mut Vec<(&'a Elem, bool)>) {
        for e in es {
            if let Kind::List { sel: Some(_), .. } = &e.kind {
                out.push((e, inside));
            }
            let deeper = inside || matches!(e.kind, Kind::For { .. } | Kind::List { .. });
            walk(&e.kids, deeper, out);
            if let Kind::If { otherwise, .. } = &e.kind {
                walk(otherwise, deeper, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, false, &mut out);
    out
}

/// The names an expression reads from outside it (not `it`, not a list function's item).
pub fn free_names(e: &Expr, out: &mut Vec<String>) {
    match &e.kind {
        ExprKind::Name(n) => {
            if n != "it" {
                out.push(n.clone());
            }
        }
        ExprKind::Num(_) | ExprKind::Bool(_) | ExprKind::Data(_) | ExprKind::Nothing => {}
        ExprKind::Text(parts) => parts.iter().for_each(|p| {
            if let TextPart::Expr(x) = p {
                free_names(x, out)
            }
        }),
        ExprKind::Field(b, _) | ExprKind::Neg(b) | ExprKind::Not(b) => free_names(b, out),
        ExprKind::Index(a, b) | ExprKind::Bin(_, a, b) => {
            free_names(a, out);
            free_names(b, out);
        }
        ExprKind::Cond(a, b, c) => [a, b, c].iter().for_each(|x| free_names(x, out)),
        ExprKind::Call(_, args) | ExprKind::List(args) => args.iter().for_each(|x| free_names(x, out)),
        ExprKind::Rec(fields) => fields.iter().for_each(|(_, x)| free_names(x, out)),
        ExprKind::Fn(n, body) => {
            let mut inner = Vec::new();
            free_names(body, &mut inner);
            out.extend(inner.into_iter().filter(|x| x != n));
        }
    }
}

/// Whether an expression mentions a name (outside text it builds).
pub fn mentions_name(e: &Expr, name: &str) -> bool {
    match &e.kind {
        ExprKind::Name(n) => n == name,
        ExprKind::Num(_) | ExprKind::Bool(_) | ExprKind::Data(_) | ExprKind::Nothing => false,
        ExprKind::Text(parts) => parts.iter().any(|p| matches!(p, TextPart::Expr(x) if mentions_name(x, name))),
        ExprKind::Field(b, _) | ExprKind::Neg(b) | ExprKind::Not(b) => mentions_name(b, name),
        ExprKind::Index(a, b) | ExprKind::Bin(_, a, b) => mentions_name(a, name) || mentions_name(b, name),
        ExprKind::Cond(a, b, c) => mentions_name(a, name) || mentions_name(b, name) || mentions_name(c, name),
        ExprKind::Call(_, args) | ExprKind::List(args) => args.iter().any(|x| mentions_name(x, name)),
        ExprKind::Rec(fields) => fields.iter().any(|(_, x)| mentions_name(x, name)),
        // a named item is the list function's item as `it` is
        ExprKind::Fn(n, body) => name == "it" || (n != name && mentions_name(body, name)),
    }
}

struct Toks<'a> {
    t: &'a [(Tok, Span)],
    i: usize,
    end: Span,
    /// Reading a click: an `if` without `else` is left for the click (`… if cond`).
    click_if: bool,
}

impl<'a> Toks<'a> {
    fn peek(&self) -> Option<&'a Tok> {
        self.t.get(self.i).map(|x| &x.0)
    }
    fn at(&self) -> Span {
        self.t.get(self.i).map_or(self.end, |x| x.1)
    }
    fn next(&mut self) -> Option<(&'a Tok, Span)> {
        let x = self.t.get(self.i)?;
        self.i += 1;
        Some((&x.0, x.1))
    }
    fn is_word(&self, w: &str) -> bool {
        matches!(self.peek(), Some(Tok::Word(x)) if x == w)
    }
    fn is_sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Sym(x)) if *x == s)
    }
    fn expect_sym(&mut self, s: &str, what: &str) -> Result<Span, Diag> {
        if self.is_sym(s) {
            Ok(self.next().unwrap().1)
        } else {
            Err(self.unexpected(what))
        }
    }
    fn unexpected(&self, wanted: &str) -> Diag {
        match self.peek() {
            Some(t) => Diag::new(self.at(), format!("{wanted}, found {}", tok_name(t))),
            None => Diag::new(self.end, format!("{wanted}, but the line ends")),
        }
    }

    // a if c else b   (lowest)
    fn expr(&mut self) -> Result<Expr, Diag> {
        let then = self.or_else()?;
        if self.is_word("if") {
            let back = self.i;
            self.next();
            let cond = self.or()?;
            if !self.is_word("else") {
                if self.click_if {
                    self.i = back;
                    return Ok(then);
                }
                return Err(self.unexpected("`else` is expected after `value if condition`"));
            }
            self.next();
            let other = self.expr()?;
            let at = then.at;
            return Ok(Expr { kind: ExprKind::Cond(Box::new(then), Box::new(cond), Box::new(other)), at });
        }
        Ok(then)
    }
    // a ?? b: a unless it is missing
    fn or_else(&mut self) -> Result<Expr, Diag> {
        let mut l = self.or()?;
        while self.is_sym("??") {
            self.next();
            let r = self.or()?;
            l = bin(BinOp::Else, l, r);
        }
        Ok(l)
    }
    fn or(&mut self) -> Result<Expr, Diag> {
        let mut l = self.and()?;
        while self.is_word("or") {
            self.next();
            let r = self.and()?;
            l = bin(BinOp::Or, l, r);
        }
        Ok(l)
    }
    fn and(&mut self) -> Result<Expr, Diag> {
        let mut l = self.not()?;
        while self.is_word("and") {
            self.next();
            let r = self.not()?;
            l = bin(BinOp::And, l, r);
        }
        Ok(l)
    }
    fn not(&mut self) -> Result<Expr, Diag> {
        if self.is_word("not") {
            let at = self.next().unwrap().1;
            let e = self.not()?;
            return Ok(Expr { kind: ExprKind::Not(Box::new(e)), at });
        }
        self.cmp()
    }
    fn cmp(&mut self) -> Result<Expr, Diag> {
        let l = self.add()?;
        let op = match self.peek() {
            Some(Tok::Sym("==")) => BinOp::Eq,
            Some(Tok::Sym("!=")) => BinOp::Ne,
            Some(Tok::Sym("<")) => BinOp::Lt,
            Some(Tok::Sym("<=")) => BinOp::Le,
            Some(Tok::Sym(">")) => BinOp::Gt,
            Some(Tok::Sym(">=")) => BinOp::Ge,
            Some(Tok::Sym("=")) => {
                return Err(Diag::new(self.at(), "`=` sets a state (in `on`); to compare, write `==`"));
            }
            _ => return Ok(l),
        };
        self.next();
        let r = self.add()?;
        Ok(bin(op, l, r))
    }
    fn add(&mut self) -> Result<Expr, Diag> {
        let mut l = self.mul()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Sym("+")) => BinOp::Add,
                Some(Tok::Sym("-")) => BinOp::Sub,
                _ => return Ok(l),
            };
            self.next();
            let r = self.mul()?;
            l = bin(op, l, r);
        }
    }
    fn mul(&mut self) -> Result<Expr, Diag> {
        let mut l = self.unary()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Sym("*")) => BinOp::Mul,
                Some(Tok::Sym("/")) => BinOp::Div,
                Some(Tok::Sym("%")) => BinOp::Rem,
                _ => return Ok(l),
            };
            self.next();
            let r = self.unary()?;
            l = bin(op, l, r);
        }
    }
    fn unary(&mut self) -> Result<Expr, Diag> {
        if self.is_sym("-") {
            let at = self.next().unwrap().1;
            let e = self.unary()?;
            return Ok(Expr { kind: ExprKind::Neg(Box::new(e)), at });
        }
        self.postfix()
    }
    fn postfix(&mut self) -> Result<Expr, Diag> {
        let mut e = self.atom()?;
        loop {
            if self.is_sym(".") {
                self.next();
                match self.next() {
                    Some((Tok::Word(f), _)) => {
                        let at = e.at;
                        e = Expr { kind: ExprKind::Field(Box::new(e), f.clone()), at };
                    }
                    _ => {
                        self.i -= 1;
                        return Err(self.unexpected("a field name is expected after `.`"));
                    }
                }
            } else if self.is_sym("[") {
                self.next();
                let idx = self.expr()?;
                self.expect_sym("]", "`]` is expected")?;
                let at = e.at;
                e = Expr { kind: ExprKind::Index(Box::new(e), Box::new(idx)), at };
            } else {
                return Ok(e);
            }
        }
    }
    fn atom(&mut self) -> Result<Expr, Diag> {
        let at = self.at();
        let Some((t, _)) = self.next() else {
            return Err(self.unexpected("a value is expected"));
        };
        let kind = match t {
            Tok::Num(n) => ExprKind::Num(*n),
            Tok::Data(d) => ExprKind::Data(d.clone()),
            Tok::Str(parts) => {
                let mut out = Vec::new();
                for p in parts {
                    match p {
                        StrPart::Lit(s) => out.push(TextPart::Lit(s.clone())),
                        StrPart::Code(toks, at) => {
                            let end = toks.last().map_or(*at, |t| t.1);
                            let mut sub = Toks { t: toks, i: 0, end, click_if: false };
                            let e = sub.expr()?;
                            if sub.peek().is_some() {
                                return Err(sub.unexpected("`}` is expected"));
                            }
                            out.push(TextPart::Expr(e));
                        }
                    }
                }
                ExprKind::Text(out)
            }
            Tok::Sym("(") => {
                let e = self.expr()?;
                self.expect_sym(")", "`)` is expected")?;
                return Ok(e);
            }
            Tok::Sym("{}") => ExprKind::Rec(Vec::new()),
            // a record: `{text: q, done: false}`
            Tok::Sym("{") => {
                let mut fields: Vec<(String, Expr)> = Vec::new();
                loop {
                    let name = match self.next() {
                        Some((Tok::Word(w), _)) if !is_keyword(w) => w.clone(),
                        _ => {
                            self.i -= 1;
                            return Err(self.unexpected("a field name is expected in a record, as in `{text: q, done: false}`"));
                        }
                    };
                    if fields.iter().any(|f| f.0 == name) {
                        return Err(Diag::new(at, format!("the field `{name}` is given twice")));
                    }
                    self.expect_sym(":", "`:` and the field's value are expected, as in `{done: false}`")?;
                    fields.push((name, self.expr()?));
                    if self.is_sym(",") {
                        self.next();
                        continue;
                    }
                    self.expect_sym("}", "`,` or `}` is expected (a record inside text in quotes is not possible: `}` ends the part in braces)")?;
                    break;
                }
                ExprKind::Rec(fields)
            }
            // a list: `[a, b]`
            Tok::Sym("[") => {
                let mut items = Vec::new();
                if !self.is_sym("]") {
                    loop {
                        items.push(self.expr()?);
                        if self.is_sym(",") {
                            self.next();
                            continue;
                        }
                        break;
                    }
                }
                self.expect_sym("]", "`,` or `]` is expected")?;
                ExprKind::List(items)
            }
            // a named item: `c => count(c.cards, it.done)`
            Tok::Word(w) if self.is_sym("=>") && !is_keyword(w) => {
                self.next();
                let body = self.expr()?;
                ExprKind::Fn(w.clone(), Box::new(body))
            }
            Tok::Word(w) if w == "true" => ExprKind::Bool(true),
            Tok::Word(w) if w == "false" => ExprKind::Bool(false),
            Tok::Word(w) if self.is_sym("(") => {
                // `tree_rows(tree, kids[, open])` and `make_date(y, m, d)`: the shapes of
                // `flatten` and `date` that make something else, named for it
                let renamed = match w.as_str() {
                    "tree_rows" if !legacy() => Some("flatten"),
                    "make_date" if !legacy() => Some("date"),
                    _ => None,
                };
                let w = &renamed.map_or(w.clone(), String::from);
                if !FUNCTIONS.contains(&w.as_str()) && !USER_FNS.with(|f| f.borrow().contains(w)) {
                    return Err(Diag::new(at, format!("no function `{w}`: there are {}", FUNCTIONS.join(", "))));
                }
                self.next();
                let mut args = Vec::new();
                if !self.is_sym(")") {
                    loop {
                        args.push(self.expr()?);
                        if self.is_sym(",") {
                            self.next();
                            continue;
                        }
                        break;
                    }
                }
                self.expect_sym(")", "`)` or `,` is expected")?;
                if !legacy() {
                    match (w.as_str(), renamed.is_some(), args.len()) {
                        ("flatten", false, 2 | 3) => return Err(Diag::new(at, "`flatten(tree, kids[, open])` is written `tree_rows(tree, kids[, open])` (`flatten(lists)` joins lists)")),
                        ("date", false, 3) => return Err(Diag::new(at, "`date(y, m, d)` is written `make_date(y, m, d)` (`date(text)` reads a date)")),
                        ("flatten", true, n) if n != 2 && n != 3 => return Err(Diag::new(at, "`tree_rows` takes a tree, its children (`it.children`) and maybe which are open: `tree_rows($tree, it.children, open[it.id])`")),
                        ("date", true, n) if n != 3 => return Err(Diag::new(at, "`make_date` takes a year, a month and a day: `make_date(2026, 12, 3)`")),
                        _ => {}
                    }
                }
                ExprKind::Call(w.clone(), args)
            }
            Tok::Word(w) if is_keyword(w) => {
                self.i -= 1;
                return Err(self.unexpected("a value is expected"));
            }
            Tok::Word(w) => ExprKind::Name(w.clone()),
            _ => {
                self.i -= 1;
                return Err(self.unexpected("a value is expected"));
            }
        };
        Ok(Expr { kind, at })
    }
}

/// Whether a value follows (not an element's word, a flag, a property or the end): `image p x y w
/// h` and `line $points` take a varying number of values.
fn starts_value(t: &Toks) -> bool {
    match t.peek() {
        Some(Tok::Num(_) | Tok::Data(_) | Tok::Str(_) | Tok::Sym("(") | Tok::Sym("[")) => true,
        Some(Tok::Word(w)) => {
            !["width", "height", "pan", "zoom", "pixels", "round", "hollow", "draw", "hover"].contains(&w.as_str()) && !is_keyword(w) && !STYLE_WORDS.contains(&w.as_str()) && !BEHAVIOUR_WORDS.contains(&w.as_str()) && !matches!(t.t.get(t.i + 1).map(|x| &x.0), Some(Tok::Sym("=")))
        }
        _ => false,
    }
}

fn is_keyword(w: &str) -> bool {
    matches!(w, "if" | "else" | "and" | "or" | "not" | "in" | "on" | "send" | "run" | "expand" | "copy") || (w == "set" && !legacy())
}

fn bin(op: BinOp, l: Expr, r: Expr) -> Expr {
    let at = l.at;
    Expr { kind: ExprKind::Bin(op, Box::new(l), Box::new(r)), at }
}

// ---------------------------------------------------------------- elements

/// The style words: shorthands the parser writes out as the CSS attributes they stand for (see
/// [`desugar`]); nothing after parsing knows them.
pub const STYLE_WORDS: [&str; 15] = ["strong", "muted", "big", "huge", "small", "good", "bad", "accent", "warn", "clip", "mono", "fill", "right", "strike", "tint"];

/// The words that say what an element does rather than how it looks, each on the elements that
/// have it: `md` (text), `scrolls` (text, row), `hollow` (dot, shapes), `rail` (dot), `fixed`
/// (shapes), `center` (label), `arrow` (line).
pub const BEHAVIOUR_WORDS: [&str; 8] = ["md", "scrolls", "hollow", "rail", "fixed", "center", "arrow", "primary"];

/// A behavioural word on an element: absent, written, or written with `if <cond>`.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Word {
    #[default]
    No,
    Yes,
    If(Expr),
}

impl Word {
    /// Written (maybe with a condition).
    pub fn written(&self) -> bool {
        !matches!(self, Word::No)
    }
    pub fn cond(&self) -> Option<&Expr> {
        if let Word::If(c) = self { Some(c) } else { None }
    }
}

/// What a click on a button or a list's row does: any of setting a state, then sending or running,
/// then opening the widget full screen, in that order.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Click {
    /// `on <state> = <value>[, <state> = <value>]`: sets the widget's own states; the program
    /// binds again.
    pub set: Vec<SetTo>,
    /// `send <text>` or `run <action> [value, ...]`.
    pub then: Option<Action>,
    /// `expand`: asks the host to show the widget full screen.
    pub expand: bool,
    /// `copy <value>`: the host puts the value's text on the clipboard.
    pub copy: Option<Expr>,
    /// `… if <cond>` at its end: the click is there only while the condition holds.
    pub when: Option<Expr>,
}

impl Click {
    pub fn is_empty(&self) -> bool {
        self.set.is_empty() && self.then.is_none() && !self.expand && self.copy.is_none()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SetTo {
    pub state: String,
    pub state_at: Span,
    /// `on open[a.id] = …`: sets one key of a map state (the key as text).
    pub key: Option<Expr>,
    pub value: Expr,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// `send <text>`: hands the text to the host, which gives it to the agent as if the person
    /// had typed it. The widget itself never runs anything.
    Send(Expr),
    /// `run <action> [value, ...]`: asks the host to run an action the widget's package declares,
    /// with the values as further arguments; `refresh` (built in) fetches the data again. The
    /// layout never holds a command.
    Run { action: String, at: Span, args: Vec<Expr> },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Text(Expr),
    Image(Expr),
    Row,
    Column,
    /// `bar x max m on pos = at`: a click on the bar, with `at` where (0 at its start, 1 at its end).
    Bar(Expr, Click),
    Chart { line: bool, values: Expr },
    Button { label: Expr, click: Click },
    Toggle { state: String, state_at: Span, label: Expr },
    /// `input "Filter…" into query [enter CLICK]`: a one-line text box bound to a text state;
    /// Enter does the click (with the state holding the text).
    /// `lines N`: a box of N lines (2 to 40) where Enter adds a line; with `enter`, Enter does the
    /// click and Shift+Enter adds a line, the box growing from 1 line to N with its text.
    Input { placeholder: Expr, state: String, state_at: Span, enter: Click, lines: Option<f64> },
    Chip(Expr),
    Icon(Expr),
    Dot,
    For { var: String, index: Option<String>, list: Expr },
    /// A list that scrolls: one row per item, all rows one height; a click on a row does `click`.
    /// `move CLICK`: what Up/Down do on the row they move to (by default the row's click).
    /// `as sel`: names the selected row's item for the widget's keys.
    /// `drag VALUE`: rows are dragged carrying VALUE; `drop CLICK`: what a drop on this list
    /// does, with `dragged` (the value) and `place` (the row it lands before).
    List { var: String, index: Option<String>, list: Expr, click: Click, moves: Click, sel: Option<String>, drag: Option<Expr>, drop: Click },
    /// `key "tab" "next file" CLICK`: a key that does what a click does, while the widget has
    /// the keyboard. Draws nothing; the host lists the labelled ones in its hint bar.
    Key { name: String, label: Option<String>, click: Click },
    /// `at TIME CLICK`: the click done once when the clock passes TIME (unix seconds, as `now`).
    At { time: Expr, click: Click },
    /// `when <cond> CLICK`: CLICK done once each time the condition becomes true.
    When { cond: Expr, click: Click },
    /// `use "diff-view"`: another library widget's elements here (resolved when parsed).
    Use(String),
    If { cond: Expr, otherwise: Vec<Elem> },
    /// `canvas width 400 height 240 [pan]`: shapes drawn in its own coordinates (W×H), the whole
    /// drawn as wide as it is given, keeping its aspect; `pan`: the person pans and zooms.
    Canvas,
    /// `stack [width N] [fill] [tint]`: its first child sets the box's size; the remaining
    /// children overlay it filling its bounds, with empty space letting clicks pass through.
    Stack,
    /// `popover <bool> [CLICK]`: its first line is what it hangs from; the lines after it float
    /// under that while the condition holds (a "more" menu), over what follows; a press outside
    /// them does CLICK (`on menu = false`).
    Popover { open: Expr, click: Click },
    /// A shape in a canvas: `rect x y w h`, `circle x y r`, `line x1 y1 x2 y2`, `path "M … Z"`,
    /// `poly $points` ({x, y} each), `label x y text`; a click like a button's.
    Shape { shape: &'static str, args: Vec<Expr>, click: Click },
    /// `let open = filter(items, not it.done)`: a value worked out once per bind, a name for the
    /// lines after it in its block (and their children). Draws nothing.
    Let { name: String, value: Expr },
    /// `diff dir=… range=… [file=…] [files=…] [side=…] [wrap=…] [all=…]` (or `base=… [head=…]`
    /// for `range=`): a git diff the host reads and draws itself (its files, hunks and keys).
    /// Bound as the values only: nothing here runs git.
    Diff { args: Vec<(String, Expr)> },
}

/// A `diff`'s attributes, in the order they are bound.
pub const DIFF_ATTRS: [&str; 9] = ["dir", "range", "base", "head", "file", "files", "side", "wrap", "all"];

/// The shapes a canvas holds, with how many values each takes before its properties.
/// (`image path x y w h` in a canvas is the shape `picture`, parsed with `image`.)
pub const SHAPES: [(&str, usize, &str); 6] = [
    ("rect", 4, "rect x y w h, as in `rect b.x b.y 40 20`"),
    ("circle", 3, "circle x y r, as in `circle s.x s.y 6`"),
    ("line", 4, "line x1 y1 x2 y2, as in `line 0 120 400 120`, or `line $points` through a list of {x, y}"),
    ("path", 1, "path \"M x y L x y Q cx cy x y C … Z\", as in `path \"M 10 10 L 50 80\"`"),
    ("poly", 1, "poly $points, a list of {x, y}"),
    ("label", 3, "label x y text, as in `label b.x b.y + 14 b.name`"),
];

impl Kind {
    pub fn name(&self) -> &'static str {
        match self {
            Kind::Text(_) => "text",
            Kind::Image(_) => "image",
            Kind::Row => "row",
            Kind::Column => "column",
            Kind::Stack => "stack",
            Kind::Bar(..) => "bar",
            Kind::Chart { .. } => "chart",
            Kind::Button { .. } => "button",
            Kind::Toggle { .. } => "toggle",
            Kind::Input { .. } => "input",
            Kind::Chip(_) => "chip",
            Kind::Icon(_) => "icon",
            Kind::Dot => "dot",
            Kind::For { .. } => "for",
            Kind::List { .. } => "list",
            Kind::Key { .. } => "key",
            Kind::At { .. } => "at",
            Kind::When { .. } => "when",
            Kind::Use(_) => "use",
            Kind::If { .. } => "if",
            Kind::Canvas => "canvas",
            Kind::Popover { .. } => "popover",
            Kind::Let { .. } => "let",
            Kind::Diff { .. } => "diff",
            Kind::Shape { shape, .. } => shape,
        }
    }
}

/// The actions the widget's buttons run, each with where it is named and how many values it passes.
pub fn actions(elems: &[Elem], out: &mut Vec<(String, Span, usize)>) {
    for e in elems {
        let clicks: Vec<&Click> = match &e.kind {
            Kind::Button { click, .. } | Kind::Key { click, .. } | Kind::At { click, .. } | Kind::When { click, .. } => vec![click],
            Kind::List { click, moves, drop, .. } => vec![click, moves, drop],
            Kind::Shape { click, .. } => vec![click],
            Kind::Bar(_, click) | Kind::Popover { click, .. } => vec![click],
            // an image's, a row's or a column's click
            _ if !e.props.link.is_empty() => vec![&e.props.link],
            _ => Vec::new(),
        };
        for click in clicks {
            if let Some(Action::Run { action, at, args }) = &click.then {
                out.push((action.clone(), *at, args.len()));
            }
        }
        actions(&e.kids, out);
        if let Kind::If { otherwise, .. } = &e.kind {
            actions(otherwise, out);
        }
    }
}

pub const ELEMENTS: [&str; 27] = ["text", "image", "row", "column", "stack", "bar", "chart", "button", "toggle", "chip", "icon", "dot", "for", "list", "key", "use", "if", "canvas", "popover", "diff", "markdown", "rect", "circle", "line", "path", "poly", "label"];

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Props {
    pub gap: Option<Expr>,
    pub width: Option<Expr>,
    pub height: Option<Expr>,
    pub max: Option<Expr>,
    /// `limit=N` on a bar: a line across it at N (of its max), a limit or an even pace.
    pub limit: Option<Expr>,
    /// `max N world` on a canvas: N in % of world scale (a unit a pixel), not of the fitted drawing.
    pub max_world: bool,
    pub selected: Option<Expr>,
    /// A list's row to scroll to the top whenever it changes.
    pub at: Option<Expr>,
    /// `wrap if <cond>`: wraps only while the condition holds.
    pub wrap_if: Option<Expr>,
    /// `wrap N`: a text wrapped to at most N lines, the last ending in "…".
    pub wrap_lines: Option<Expr>,
    /// A chip's icon: an icon name, or data giving one.
    pub icon: Option<Expr>,
    /// A text's code: the file name (or path) whose extension picks the language it is coloured as.
    pub code: Option<Expr>,
    /// A list's sideways scroll: its longest line in characters (0: none).
    pub scroll: Option<Expr>,
    /// `scroll W from X`: where the sideways scroll starts, once, when the list first shows (a
    /// timeline opens at today).
    pub scroll_from: Option<Expr>,
    /// `scroll W pan p`: a number state the host keeps to the sideways pan, in characters (a
    /// canvas behind the rows draws for what shows: `p` to `p + width / 7.2`).
    pub scroll_pan: Option<(String, Span)>,
    pub wrap: bool,
    /// A list that keeps to its end as rows arrive (a log, a chat), unless scrolled up.
    pub follow: bool,
    /// A list's `drag VALUE` and `drop CLICK` written among its other words (moved to the list).
    pub drag: Option<Expr>,
    pub drop: Click,
    /// A list's click and `move` written after its other words (`height 100 on pick = r.id`).
    pub list_click: Click,
    pub list_move: Click,
    /// A canvas's `draw CLICK`: what a line drawn with the pointer does, `at` its points.
    pub draw: Click,
    /// An `md` text's click: what a click on one of its links does, with `link` its url.
    pub link: Click,
    /// `hover over = t.id`: the state set while the pointer is over the element (a list: each
    /// row, with its item), set back to its first value when the pointer leaves. Following the
    /// pointer (`hover px = at.x, py = at.y`): several states, `at` where the pointer is.
    pub hover: Vec<(String, Span, Expr)>,
    /// A canvas the person pans and zooms.
    pub pan: bool,
    /// In a list's row (its template): a canvas there is as tall as the row (set after parsing).
    pub in_row: bool,
    /// `canvas width W rows`: drawn behind a list's rows, `y` counted in rows.
    pub rows: bool,
    /// `canvas W H layer="tab"`: the icon of the tab that shows the widget.
    pub tab: bool,
    /// A list's `rows` canvases, lifted out of its row template after parsing.
    pub behind: Vec<Elem>,
    /// `image … pan zoom z` (and `canvas … pan zoom z`): a number state the host keeps to the zoom
    /// in % (of the picture's pixels with `pixels`, else of the fitted picture or drawing), 0
    /// while fitted; the widget may set it.
    pub zoom: Option<(String, Span)>,
    /// `canvas … pan view v`: a map state the host keeps to the part in view, `{x, y, w, h}` in
    /// the canvas's units (shapes in view: `filter($dots, it.x >= v.x and it.x <= v.x + v.w)`).
    pub view: Option<(String, Span)>,
    /// `pixels W H`: a panning image's picture size, so 100% is known (a double click switches
    /// between fit and 100%).
    pub pixels: Option<(Expr, Expr)>,
    /// `end atend`: a list's true/false state the host keeps set to whether it is scrolled to
    /// its end (a "new messages" control).
    pub end: Option<(String, Span)>,
    /// `on_scroll: set a = ev.first, b = ev.last`: a list's number states the host keeps set to
    /// the first and the last row in view (`("first" | "last", state, where)`).
    pub seen: Vec<(String, String, Span)>,
    /// A rect's corner radius.
    pub round: Option<Expr>,
    /// The style words written, each with an optional condition (`good if $a < $b`), until
    /// [`desugar`] writes them out as attributes in `css` (empty after parsing).
    pub words: Vec<(&'static str, Option<Expr>, Span)>,
    /// `md`: a text read as inline markdown.
    pub md: Word,
    /// `scrolls`: a text in a list's row that moves with the list's sideways scroll (code), cut
    /// at its edge without "…"; a row that scrolls sideways.
    pub scrolls: Word,
    /// `hollow`: a dot or shape drawn as its outline.
    pub hollow: Word,
    /// `rail`: a dot joined to the rail dots of the rows before and after it by a line.
    pub rail: Word,
    /// `fixed`: a canvas label 12 px high, or a stroke in screen pixels, whatever the zoom.
    pub fixed: Word,
    /// `center`: a canvas label centred on its x.
    pub center: Word,
    /// `arrow`: a line ending in an arrowhead.
    pub arrow: Word,
    /// `primary`: a button drawn as the widget's main action (a filled plate).
    pub primary: Word,
    /// CSS properties written as attributes (`padding=8`), its `class`'s first (folded in by the
    /// parser), then its own.
    pub css: Vec<Attr>,
    /// `class=card`: a `style` set's name (its attributes are put in `css` by the parser).
    pub class: Option<(String, Span)>,
    /// The `on_<event>:` hooks written, until they are put in the element's clicks and states
    /// (empty after parsing).
    pub hooks: Vec<Hook>,
    /// An input's `value=s`, a chart's `kind=`, an input's `lines=`: read into the element
    /// (empty after parsing).
    pub value: Option<(String, Span)>,
    pub kind_line: Option<bool>,
    /// A `diff`'s attributes (`dir=`, `range=`, …), until they are put in its kind.
    pub diff: Vec<(String, Expr, Span)>,
    pub lines: Option<f64>,
}

/// `on_click: set a = 1 send "x"`: what an event does, `ev` its record.
#[derive(Clone, Debug, PartialEq)]
pub struct Hook {
    pub event: String,
    pub at: Span,
    pub click: Click,
}

/// A CSS property as an attribute: `padding=8`, `white-space="nowrap"`, `color=("good" if ok else "bad")`.
#[derive(Clone, Debug, PartialEq)]
pub struct Attr {
    pub name: String,
    pub value: Expr,
    pub at: Span,
}

/// The glisk design system's type ladder, as styles every widget has without declaring them:
/// `class=title_3`. Each is a size, a weight and a line height (px); `code` and `code_small` are
/// mono. Display: large_title 26/32, title 22/26, title_2 17/22, title_3 15/20 (all 500); text:
/// headline 13/16 600, body 13/16, label 13/16 500, callout 12/15, subheadline 11/14, caption
/// 10/13 500; mono: code 12/15, code_small 11/14.
pub const TYPE_STYLES: [(&str, f64, f64, f64, bool); 12] = [
    ("large_title", 26.0, 500.0, 32.0, false),
    ("title", 22.0, 500.0, 26.0, false),
    ("title_2", 17.0, 500.0, 22.0, false),
    ("title_3", 15.0, 500.0, 20.0, false),
    ("headline", 13.0, 600.0, 16.0, false),
    ("body", 13.0, 400.0, 16.0, false),
    ("label", 13.0, 500.0, 16.0, false),
    ("callout", 12.0, 400.0, 15.0, false),
    ("subheadline", 11.0, 400.0, 14.0, false),
    ("caption", 10.0, 500.0, 13.0, false),
    ("code", 12.0, 400.0, 15.0, true),
    ("code_small", 11.0, 400.0, 14.0, true),
];

fn type_styles() -> Vec<(&'static str, Vec<Attr>)> {
    let at = Span { line: 0, col: 0 };
    let num = |n: f64| Expr { kind: ExprKind::Num(n), at };
    let text = |t: String| Expr { kind: ExprKind::Text(vec![TextPart::Lit(t)]), at };
    TYPE_STYLES
        .iter()
        .map(|&(name, size, weight, line, mono)| {
            let mut attrs = vec![
                Attr { name: "font-size".into(), value: num(size), at },
                Attr { name: "font-weight".into(), value: num(weight), at },
                Attr { name: "line-height".into(), value: text(format!("{line}px")), at },
            ];
            if mono {
                attrs.push(Attr { name: "font-family".into(), value: text("mono".into()), at });
            }
            (name, attrs)
        })
        .collect()
}

/// `style card` at the top, its attributes on the lines under it.
#[derive(Clone, Debug, PartialEq)]
struct StyleSet {
    name: String,
    attrs: Vec<Attr>,
    at: Span,
    used: bool,
}

/// The name of an attribute starting at the token `t` reads next (`padding`, `font-size`: words
/// joined by `-`, then `=`), without reading it.
fn attr_ahead(t: &Toks) -> Option<String> {
    let mut i = t.i;
    let mut name = match t.t.get(i) {
        Some((Tok::Word(w), _)) => w.clone(),
        _ => return None,
    };
    i += 1;
    loop {
        match (t.t.get(i), t.t.get(i + 1)) {
            (Some((Tok::Sym("-"), _)), Some((Tok::Word(w), _))) => {
                name.push('-');
                name.push_str(w);
                i += 2;
            }
            (Some((Tok::Sym("="), _)), _) => return Some(name),
            _ => return None,
        }
    }
}

/// Reads one attribute (`attr_ahead` said one is next): its name, `=` and value. `class=NAME`
/// gives `Err(Ok(name))`.
fn parse_attr(t: &mut Toks) -> Result<Result<Attr, (String, Span)>, Diag> {
    let at = t.at();
    let name = attr_ahead(t).expect("an attribute");
    // the name's words and dashes, then `=`
    while !t.is_sym("=") {
        t.next();
    }
    t.next();
    if name == "class" {
        return match t.next() {
            Some((Tok::Word(w), wat)) => Ok(Err((w.clone(), wat))),
            Some((Tok::Str(parts), wat)) if parts.iter().all(|p| matches!(p, StrPart::Lit(_))) => {
                let n: String = parts.iter().map(|p| if let StrPart::Lit(s) = p { s.as_str() } else { "" }).collect();
                if n.trim().contains(' ') {
                    return Err(Diag::new(wat, "one class per element: `class=card` (put what the second adds in the first, or on the element)"));
                }
                Ok(Err((n.trim().to_string(), wat)))
            }
            _ => {
                t.i = t.i.saturating_sub(1);
                Err(t.unexpected("a style's name is expected after `class=`, as in `class=card`"))
            }
        };
    }
    if let Some((Tok::Word(w), wat)) = t.t.get(t.i) {
        if !matches!(w.as_str(), "true" | "false") {
            return Err(Diag::new(*wat, format!("`{w}`: a keyword is quoted (`{name}=\"{w}\"`), a value worked out goes in parentheses (`{name}=({w})`)")));
        }
    }
    // a number, text in quotes, or a value worked out in parentheses
    let value = t.unary()?;
    Ok(Ok(Attr { name, value, at }))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Elem {
    pub kind: Kind,
    pub at: Span,
    pub props: Props,
    pub kids: Vec<Elem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub name: String,
    pub first: Value,
    pub at: Span,
    /// `kept`: the host keeps its value across reloads of the widget (open folders).
    pub kept: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Widget {
    pub about: String,
    pub states: Vec<State>,
    /// `fn name(a, b) = expr` lines, in order (a part's after the widget's own).
    pub fns: Vec<FnDef>,
    /// `tick 1`: the host binds again every this many seconds, with its clock (`now`) moved on,
    /// without running the widget's commands: a clock, a stopwatch, a countdown.
    pub tick: Option<f64>,
    pub root: Vec<Elem>,
    /// `canvas 16 16 layer="tab"`: the icon of the tab that shows the widget, lifted out of `root`
    /// (hosts that draw no tabs never see it).
    pub tab: Option<Elem>,
}

/// Which properties each element takes.
fn allowed(kind: &str) -> &'static [&'static str] {
    match kind {
        "text" => &["width", "flags", "fill", "wrap", "right", "code", "scrolls", "strike", "md"],
        "image" => &["width", "height", "pan", "zoom", "pixels", "fill"],
        "row" => &["gap", "wrap", "width", "fill", "flags", "tint", "hover", "scrolls"],
        "column" => &["gap", "width", "fill", "flags", "tint", "hover"],
        "stack" => &["width", "fill", "flags", "tint", "hover"],
        "bar" => &["max", "width", "flags", "fill"],
        "chart" => &["max", "height", "width", "flags"],
        "chip" => &["icon", "flags"],
        "icon" => &["width", "flags"],
        "dot" => &["flags", "hollow", "rail"],
        "button" => &["selected", "fill", "primary"],
        "toggle" => &[],
        "input" => &["width", "fill"],
        "list" => &["selected", "height", "at", "scroll", "follow", "hover", "end", "drag", "drop"],
        "canvas" => &["width", "height", "pan", "hover", "fill", "rows", "zoom", "draw", "max", "view"],
        "rect" => &["flags", "hollow", "width", "round", "fixed"],
        "circle" | "path" | "poly" => &["flags", "hollow", "width", "fixed"],
        "line" => &["flags", "width", "fixed", "arrow"],
        "label" => &["flags", "fixed", "center"],
        "picture" => &[],
        "diff" => &["width", "height", "fill", "flags"],
        _ => &[],
    }
}

struct Line {
    indent: usize,
    toks: Vec<(Tok, Span)>,
    end: Span,
}

/// The line that starts a part appended to a widget: `== part "diff-view"`. Hosts that load a
/// widget append the library widgets it `use`s after it, each behind this line (see
/// [`own_source`]); the widget's own lines keep their numbers.
pub const PART_MARK: &str = "== part ";

/// A widget's own text, without the parts appended to it.
pub fn own_source(src: &str) -> &str {
    let mut at = 0;
    for line in src.split_inclusive('\n') {
        if line.starts_with(PART_MARK) {
            return src[..at].trim_end_matches('\n');
        }
        at += line.len();
    }
    src
}

/// The names a widget `use`s, in order, once each (for a host to append them).
pub fn uses(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in own_source(src).lines() {
        if let Some(rest) = line.trim_start().strip_prefix("use \"") {
            if let Some(name) = rest.trim_end().strip_suffix('"') {
                if !out.iter().any(|n| n == name) {
                    out.push(name.to_string());
                }
            }
        }
    }
    out
}

/// The parts appended to a widget: (name, first line, last line), lines 1-based.
pub fn part_ranges(src: &str) -> Vec<(String, u32, u32)> {
    let mut out: Vec<(String, u32, u32)> = Vec::new();
    let n = src.lines().count() as u32;
    for (i, line) in src.lines().enumerate() {
        if let Some(name) = line.strip_prefix(PART_MARK) {
            if let Some(last) = out.last_mut() {
                last.2 = i as u32;
            }
            out.push((name.trim().trim_matches('"').to_string(), i as u32 + 1, n));
        }
    }
    out
}

/// A diagnostic inside an appended part, said as the part's own line.
pub fn in_part(d: Diag, parts: &[(String, u32, u32)]) -> Diag {
    match parts.iter().find(|p| d.at.line > p.1 && d.at.line <= p.2) {
        Some((name, first, _)) => Diag { msg: format!("in `{name}`, its line {}: {}", d.at.line - first, d.msg), ..d },
        None => d,
    }
}

/// Parses a widget and the parts appended to it, and puts each part's elements where `use`
/// names it. A part's states join the widget's (a name declared in both is an error).
pub fn parse(src: &str) -> Result<Widget, Vec<Diag>> {
    if mode().raw {
        return parse_one(own_source(src));
    }
    let mut w = parse_parts(src)?;
    let (tabs, root): (Vec<Elem>, Vec<Elem>) = std::mem::take(&mut w.root).into_iter().partition(|e| matches!(e.kind, Kind::Canvas) && e.props.tab);
    w.root = root;
    let mut tabs = tabs.into_iter();
    w.tab = tabs.next();
    if let Some(second) = tabs.next() {
        return Err(vec![Diag::new(second.at, "a widget has one tab icon: this is a second `layer=\"tab\"`")]);
    }
    mark_rows(&mut w.root, false);
    Ok(w)
}

/// Marks the elements in a list's row template (`in_row`); a list's `rows` canvases go to its
/// `behind` (drawn behind its rows, not in each).
fn mark_rows(es: &mut [Elem], in_row: bool) {
    for e in es.iter_mut() {
        if matches!(e.kind, Kind::List { .. }) {
            let (behind, kids): (Vec<Elem>, Vec<Elem>) = std::mem::take(&mut e.kids).into_iter().partition(|k| matches!(k.kind, Kind::Canvas) && k.props.rows);
            e.kids = kids;
            e.props.behind = behind;
        }
        e.props.in_row = in_row;
        let inner = in_row || matches!(e.kind, Kind::List { .. });
        if let Kind::If { otherwise, .. } = &mut e.kind {
            mark_rows(otherwise, in_row);
        }
        mark_rows(&mut e.kids, inner);
    }
}

fn parse_parts(src: &str) -> Result<Widget, Vec<Diag>> {
    let parts = part_ranges(src);
    if parts.is_empty() {
        let w = parse_one(src)?;
        let mut missing = Vec::new();
        find_uses(&w.root, &mut missing);
        return match missing.first() {
            Some((name, at)) => Err(vec![Diag::new(*at, format!("no part `{name}` is here: a host appends the library widget `{name}` when it loads this widget from the library"))]),
            None => Ok(w),
        };
    }
    // each piece parsed alone, the other lines blanked, so its lines keep their numbers
    let blank = |from: u32, to: u32| -> String {
        src.lines().enumerate().map(|(i, l)| if (i as u32 + 1) >= from && (i as u32 + 1) <= to { l } else { "" }).collect::<Vec<_>>().join("\n")
    };
    let mut w = parse_one(&blank(1, parts[0].1 - 1))?;
    let mut found: Vec<(String, Widget)> = Vec::new();
    let mut diags = Vec::new();
    for (name, first, last) in &parts {
        match parse_one(&blank(first + 1, *last)) {
            Ok(p) => {
                let mut nested = Vec::new();
                find_uses(&p.root, &mut nested);
                if let Some((_, at)) = nested.first() {
                    diags.push(in_part(Diag::new(*at, "a part uses no other part"), &parts));
                }
                found.push((name.clone(), p));
            }
            Err(ds) => diags.extend(ds.into_iter().map(|d| in_part(d, &parts))),
        }
    }
    if !diags.is_empty() {
        return Err(diags);
    }
    let mut used = Vec::new();
    find_uses(&w.root, &mut used);
    for (name, at) in &used {
        let Some((_, p)) = found.iter().find(|f| &f.0 == name) else {
            return Err(vec![Diag::new(*at, format!("no part `{name}` is here: a host appends the library widget `{name}` when it loads this widget from the library"))]);
        };
        if w.states.iter().any(|s| p.states.iter().any(|x| x.name == s.name)) {
            return Err(vec![Diag::new(*at, format!("a state of `{name}` has the name of one declared here"))]);
        }
    }
    for (name, p) in &found {
        if used.iter().any(|u| &u.0 == name) {
            w.states.extend(p.states.iter().cloned());
            for f in &p.fns {
                if w.fns.iter().any(|x| x.name == f.name) {
                    let at = used.iter().find(|u| &u.0 == name).map_or(f.at, |u| u.1);
                    return Err(vec![Diag::new(at, format!("fn `{}` of `{name}` has the name of one declared here", f.name))]);
                }
                w.fns.push(f.clone());
            }
        }
    }
    fn splice(elems: Vec<Elem>, found: &[(String, Widget)]) -> Vec<Elem> {
        let mut out = Vec::new();
        for mut e in elems {
            if let Kind::Use(name) = &e.kind {
                if let Some((_, p)) = found.iter().find(|f| &f.0 == name) {
                    // (a part's tab icon is for the part shown alone)
                    out.extend(p.root.iter().filter(|e| !e.props.tab).cloned());
                }
                continue;
            }
            e.kids = splice(std::mem::take(&mut e.kids), found);
            out.push(e);
        }
        out
    }
    w.root = splice(std::mem::take(&mut w.root), &found);
    Ok(w)
}

fn find_uses(elems: &[Elem], out: &mut Vec<(String, Span)>) {
    for e in elems {
        if let Kind::Use(name) = &e.kind {
            out.push((name.clone(), e.at));
        }
        find_uses(&e.kids, out);
    }
}

fn parse_one(src: &str) -> Result<Widget, Vec<Diag>> {
    let mut diags = Vec::new();
    let mut lines = Vec::new();
    let mut about = Vec::new();
    let mut in_header = true;
    for (n, raw) in src.lines().enumerate() {
        let n = n as u32 + 1;
        let chars: Vec<char> = raw.chars().collect();
        let indent = chars.iter().take_while(|c| **c == ' ').count();
        let rest: String = chars[indent..].iter().collect();
        let rest = rest.trim_end();
        if rest.is_empty() {
            continue;
        }
        if let Some(c) = rest.strip_prefix("--") {
            if in_header {
                about.push(c.trim().to_string());
            }
            continue;
        }
        in_header = false;
        match lex_line(&chars, n, indent, false) {
            Ok((toks, _)) if toks.is_empty() => {}
            Ok((toks, _)) => lines.push(Line { indent, toks, end: Span { line: n, col: rest.chars().count() as u32 + indent as u32 + 1 } }),
            Err(d) => diags.push(d),
        }
    }
    let mut p = LineParser { lines, i: 0, diags, elifs: Vec::new() };
    let mut states = Vec::new();
    let mut tick = None;
    let mut styles: Vec<StyleSet> = Vec::new();
    let mut fns: Vec<FnDef> = Vec::new();
    USER_FNS.with(|f| f.borrow_mut().clear());
    while p.i < p.lines.len() && matches!(p.lines[p.i].toks[0].0, Tok::Word(ref w) if w == "state" || w == "tick" || w == "style" || w == "fn") {
        let line = &p.lines[p.i];
        if line.indent != 0 {
            break;
        }
        // `style card`, then its attributes on the indented lines under it
        if matches!(line.toks[0].0, Tok::Word(ref w) if w == "style") {
            let at = line.toks[0].1;
            let name = match line.toks.get(1..) {
                Some([(Tok::Word(n), _)]) if !is_keyword(n) => Some(n.clone()),
                _ => {
                    p.diags.push(Diag::new(at, "`style` is followed by a name, then its attributes on the lines under it: `style card` / `  padding=8`"));
                    None
                }
            };
            p.i += 1;
            let mut attrs: Vec<Attr> = Vec::new();
            while p.i < p.lines.len() && p.lines[p.i].indent > 0 {
                let line = &p.lines[p.i];
                let mut t = Toks { t: &line.toks, i: 0, end: line.end, click_if: false };
                while t.peek().is_some() {
                    if attr_ahead(&t).is_none() {
                        p.diags.push(t.unexpected("a style holds attributes, as in `padding=8` or `color=\"muted\"`"));
                        break;
                    }
                    match parse_attr(&mut t) {
                        Ok(Ok(a)) => {
                            if attrs.iter().any(|x| x.name == a.name) {
                                p.diags.push(Diag::new(a.at, format!("`{}` is given twice", a.name)));
                            }
                            attrs.push(a);
                        }
                        Ok(Err((_, cat))) => p.diags.push(Diag::new(cat, "a style is not built from another: write its attributes")),
                        Err(d) => {
                            p.diags.push(d);
                            break;
                        }
                    }
                }
                p.i += 1;
            }
            if let Some(name) = name {
                if attrs.is_empty() {
                    p.diags.push(Diag::new(at, format!("style `{name}` has no attributes: write them on the lines under it, indented")));
                }
                if styles.iter().any(|x| x.name == name) {
                    p.diags.push(Diag::new(at, format!("style `{name}` is declared twice")));
                }
                styles.push(StyleSet { name, attrs, at, used: false });
            }
            continue;
        }
        if matches!(line.toks[0].0, Tok::Word(ref w) if w == "fn") {
            match parse_fn(line, &fns) {
                Ok(f) => fns.push(f),
                Err(d) => p.diags.push(d),
            }
            p.i += 1;
            continue;
        }
        if matches!(line.toks[0].0, Tok::Word(ref w) if w == "tick") {
            let at = line.toks[0].1;
            match line.toks.get(1..) {
                Some([(Tok::Num(s), _)]) if *s >= 0.05 && *s <= 3600.0 && tick.is_none() => tick = Some(*s),
                _ if tick.is_some() => p.diags.push(Diag::new(at, "`tick` is given twice")),
                _ => p.diags.push(Diag::new(at, "`tick` is followed by seconds from 0.05 to 3600, as in `tick 1` or `tick 0.1`: how often the host binds again with its clock moved on")),
            }
            p.i += 1;
            continue;
        }
        match parse_state(line) {
            Ok(s) => {
                if states.iter().any(|x: &State| x.name == s.name) {
                    p.diags.push(Diag::new(s.at, format!("state `{}` is declared twice", s.name)));
                }
                states.push(s)
            }
            Err(d) => p.diags.push(d),
        }
        p.i += 1;
    }
    FIRSTS.with(|f| *f.borrow_mut() = states.iter().map(|s: &State| (s.name.clone(), s.first.clone())).collect());
    // the type ladder, built in (a widget's own style of the same name wins)
    for (name, attrs) in type_styles() {
        if !styles.iter().any(|x| x.name == name) {
            styles.push(StyleSet { name: name.to_string(), attrs, at: Span { line: 0, col: 0 }, used: true });
        }
    }
    let mut root = p.block(0);
    USER_FNS.with(|f| f.borrow_mut().clear());
    // a `class`'s attributes go first in the element's own: what the element says wins
    fn fold(elems: &mut [Elem], styles: &mut [StyleSet], diags: &mut Vec<Diag>) {
        for e in elems.iter_mut() {
            if let Some((name, at)) = e.props.class.clone() {
                match styles.iter_mut().find(|s| s.name == name) {
                    Some(st) => {
                        st.used = true;
                        let own = std::mem::take(&mut e.props.css);
                        let mut css: Vec<Attr> = st.attrs.iter().filter(|a| !own.iter().any(|o| o.name == a.name)).cloned().collect();
                        css.extend(own);
                        e.props.css = css;
                    }
                    None => {
                        let have: Vec<String> = styles.iter().map(|s| format!("`{}`", s.name)).collect();
                        diags.push(Diag::new(at, if have.is_empty() { format!("no style `{name}`: declare it at the top, as in `style {name}` with `  padding=8` under it") } else { format!("no style `{name}`: the styles are {}", have.join(", ")) }));
                    }
                }
            }
            fold(&mut e.kids, styles, diags);
            if let Kind::If { otherwise, .. } = &mut e.kind {
                fold(otherwise, styles, diags);
            }
        }
    }
    if mode().raw {
        styles.iter_mut().for_each(|s| s.used = true);
    } else {
        fold(&mut root, &mut styles, &mut p.diags);
    }
    for st in &styles {
        if !st.used {
            p.diags.push(Diag::new(st.at, format!("style `{}` is never used: give an element `class={}`", st.name, st.name)));
        }
    }
    if root.is_empty() && p.diags.is_empty() {
        p.diags.push(Diag::new(Span { line: 1, col: 1 }, "the widget is empty: write at least one element, as in `text $title`"));
    }
    if p.diags.is_empty() {
        Ok(Widget { about: about.join(" ").trim().to_string(), states, fns, tick, root, tab: None })
    } else {
        p.diags.sort_by_key(|d| d.at);
        p.diags.dedup();
        Err(p.diags)
    }
}

/// `fn name(a, b) = expr`, given the `fn`s above it.
fn parse_fn(line: &Line, before: &[FnDef]) -> Result<FnDef, Diag> {
    let mut t = Toks { t: &line.toks, i: 1, end: line.end, click_if: false };
    let shape = "`fn name(a, b) = expr`, as in `fn level_color(lv) = \"bad\" if lv == \"ERROR\" else \"muted\"`";
    let (name, at) = match t.next() {
        Some((Tok::Word(w), at)) if !is_keyword(w) => (w.clone(), at),
        _ => {
            t.i -= 1;
            return Err(t.unexpected(&format!("a name is expected after `fn`: {shape}")));
        }
    };
    if FUNCTIONS.contains(&name.as_str()) {
        return Err(Diag::new(at, format!("`{name}` is a standard function: give the fn another name")));
    }
    if before.iter().any(|f| f.name == name) {
        return Err(Diag::new(at, format!("fn `{name}` is declared twice")));
    }
    t.expect_sym("(", &format!("`(` and its parameters are expected: {shape}"))?;
    let mut params: Vec<String> = Vec::new();
    while !t.is_sym(")") {
        match t.next() {
            Some((Tok::Word(w), pat)) if !is_keyword(w) && w != "it" => {
                if params.contains(w) {
                    return Err(Diag::new(pat, format!("parameter `{w}` is named twice")));
                }
                params.push(w.clone());
            }
            _ => {
                t.i -= 1;
                return Err(t.unexpected(&format!("a parameter's name is expected: {shape}")));
            }
        }
        if t.is_sym(",") {
            t.next();
        } else if !t.is_sym(")") {
            return Err(t.unexpected("`,` or `)` is expected"));
        }
    }
    t.next();
    t.expect_sym("=", &format!("`=` and its value are expected: {shape}"))?;
    // (known while its body is read, so a call to itself is said as such; kept once it is read)
    USER_FNS.with(|u| u.borrow_mut().push(name.clone()));
    let body = t.expr().and_then(|b| if t.peek().is_some() { Err(t.unexpected("the line should end after the fn's value")) } else { Ok(b) });
    let body = match body {
        Ok(b) => b,
        Err(d) => {
            USER_FNS.with(|u| u.borrow_mut().pop());
            return Err(d);
        }
    };
    // calls only the fns above it: never itself, so it always ends
    fn calls(e: &Expr, out: &mut Vec<(String, Span)>) {
        match &e.kind {
            ExprKind::Call(n, args) => {
                out.push((n.clone(), e.at));
                args.iter().for_each(|a| calls(a, out));
            }
            ExprKind::Text(parts) => parts.iter().for_each(|p| {
                if let TextPart::Expr(x) = p {
                    calls(x, out)
                }
            }),
            ExprKind::Field(b, _) | ExprKind::Neg(b) | ExprKind::Not(b) | ExprKind::Fn(_, b) => calls(b, out),
            ExprKind::Index(a, b) | ExprKind::Bin(_, a, b) => {
                calls(a, out);
                calls(b, out);
            }
            ExprKind::Cond(a, b, c) => [a, b, c].iter().for_each(|x| calls(x, out)),
            ExprKind::List(xs) => xs.iter().for_each(|x| calls(x, out)),
            ExprKind::Rec(fs) => fs.iter().for_each(|(_, x)| calls(x, out)),
            ExprKind::Num(_) | ExprKind::Bool(_) | ExprKind::Data(_) | ExprKind::Name(_) | ExprKind::Nothing => {}
        }
    }
    let mut called = Vec::new();
    calls(&body, &mut called);
    if let Some((n, cat)) = called.iter().find(|(n, _)| *n == name) {
        USER_FNS.with(|u| u.borrow_mut().pop());
        return Err(Diag::new(*cat, format!("fn `{n}` calls itself: a fn calls only the standard functions and the fns above it")));
    }
    Ok(FnDef { name, params, body, at })
}

fn parse_state(line: &Line) -> Result<State, Diag> {
    let mut t = Toks { t: &line.toks, i: 1, end: line.end, click_if: false };
    let (name, at) = match t.next() {
        Some((Tok::Word(w), at)) if !is_keyword(w) => (w.clone(), at),
        _ => {
            t.i -= 1;
            return Err(t.unexpected("a name is expected after `state`, as in `state open = false`"));
        }
    };
    t.expect_sym("=", "`=` and a first value are expected, as in `state open = false`")?;
    let neg = if t.is_sym("-") {
        t.next();
        true
    } else {
        false
    };
    let first = match t.next() {
        Some((Tok::Num(n), _)) => Value::Num(if neg { -n } else { *n }),
        Some((Tok::Word(w), _)) if w == "true" && !neg => Value::Bool(true),
        Some((Tok::Word(w), _)) if w == "false" && !neg => Value::Bool(false),
        // a map from names to values: which folders are open, which rows are expanded
        Some((Tok::Sym("{}"), _)) if !neg => Value::Obj(Default::default()),
        // a list: rows added, a change log
        Some((Tok::Sym("["), _)) if !neg && t.is_sym("]") => {
            t.next();
            Value::List(Vec::new())
        }
        Some((Tok::Str(parts), _)) if !neg && parts.iter().all(|p| matches!(p, StrPart::Lit(_))) => {
            Value::Str(parts.iter().map(|p| if let StrPart::Lit(s) = p { s.as_str() } else { "" }).collect())
        }
        _ => {
            t.i = t.i.saturating_sub(1);
            return Err(t.unexpected("a state starts as a number, true/false, plain text, `{}` (a map: `set open[a.id] = true`) or `[]` (a list: `set added = added + [q]`)"));
        }
    };
    let kept = t.is_word("kept");
    if kept {
        t.next();
    }
    if t.peek().is_some() {
        return Err(t.unexpected("the line should end here (or `kept`: keep the state's value when the widget is shown again)"));
    }
    Ok(State { name, first, at, kept })
}

struct LineParser {
    lines: Vec<Line>,
    i: usize,
    diags: Vec<Diag>,
    /// The `if`s made from `else if` lines (where they start), so an `else` after one goes on to it.
    elifs: Vec<Span>,
}

impl LineParser {
    /// The elements at exactly `indent`, with their children.
    fn block(&mut self, indent: usize) -> Vec<Elem> {
        let mut out: Vec<Elem> = Vec::new();
        while self.i < self.lines.len() {
            let li = self.i;
            let ind = self.lines[li].indent;
            if ind < indent {
                break;
            }
            if ind > indent {
                let at = self.lines[li].toks[0].1;
                self.diags.push(Diag::new(at, "indented more than the line above allows: children go under an element"));
                self.i += 1;
                continue;
            }
            self.i += 1;
            let is_else = matches!(&self.lines[li].toks[0].0, Tok::Word(w) if w == "else");
            // `on_<event>: …` lines right under it: its hooks
            let mut hooks = Vec::new();
            while !legacy() && self.lines.get(self.i).is_some_and(|l| l.indent > indent && is_hook(&l.toks, 0)) {
                if hooks.first().is_some_and(|f: &usize| self.lines[*f].indent != self.lines[self.i].indent) {
                    self.diags.push(Diag::new(self.lines[self.i].toks[0].1, "an element's hooks line up under it"));
                }
                hooks.push(self.i);
                self.i += 1;
            }
            let kid_indent = self.lines.get(self.i).map(|l| l.indent).filter(|i| *i > indent);
            let kids = match kid_indent {
                Some(k) => self.block(k),
                None => Vec::new(),
            };
            if is_else {
                let at = self.lines[li].toks[0].1;
                // `else if <cond>`: an `if` as the else's one child; a later `else` or `else if`
                // goes on to it
                let chained = matches!(self.lines[li].toks.get(1), Some((Tok::Word(w), _)) if w == "if");
                if let Some(h) = hooks.first() {
                    self.diags.push(Diag::new(self.lines[*h].toks[0].1, "`else` has no hooks"));
                }
                let otherwise = if chained {
                    self.lines[li].toks.remove(0);
                    match self.element(li, kids, Vec::new()) {
                        Ok(e) => {
                            self.elifs.push(e.at);
                            vec![e]
                        }
                        Err(d) => {
                            self.diags.push(d);
                            continue;
                        }
                    }
                } else {
                    if self.lines[li].toks.len() > 1 {
                        self.diags.push(Diag::new(self.lines[li].toks[1].1, "`else` stands alone on its line, or is `else if <condition>`"));
                    }
                    if kids.is_empty() {
                        self.diags.push(Diag::new(at, "`else` needs children indented under it"));
                    }
                    kids
                };
                // on the last `if` of the chain (through its `else if`s)
                fn attach(e: &mut Elem, elifs: &[Span], other: Vec<Elem>) -> bool {
                    let Kind::If { otherwise: o, .. } = &mut e.kind else { return false };
                    if o.is_empty() {
                        *o = other;
                        return true;
                    }
                    let chained = o.len() == 1 && matches!(o[0].kind, Kind::If { .. }) && elifs.contains(&o[0].at);
                    chained && attach(&mut o[0], elifs, other)
                }
                if !out.last_mut().is_some_and(|e| attach(e, &self.elifs, otherwise)) {
                    self.diags.push(Diag::new(at, "`else` must follow an `if` at the same indentation"));
                }
                continue;
            }
            match self.element(li, kids, hooks) {
                Ok(e) => out.push(e),
                Err(d) => self.diags.push(d),
            }
        }
        out
    }

    /// The hooks on the lines `hooks` (each `on_<event>: …`), added to `props.hooks`.
    fn hook_lines(&self, hooks: &[usize], props: &mut Props) -> Result<(), Diag> {
        for &h in hooks {
            let line = &self.lines[h];
            let mut t = Toks { t: &line.toks, i: 0, end: line.end, click_if: false };
            props.hooks.push(parse_hook(&mut t)?);
            if t.peek().is_some() {
                return Err(t.unexpected("the hook's line should end here"));
            }
        }
        Ok(())
    }

    fn element(&mut self, li: usize, kids: Vec<Elem>, hooks: Vec<usize>) -> Result<Elem, Diag> {
        let new = !legacy();
        let mut canvas_size: Option<(Expr, Option<Expr>)> = None;
        let line = &self.lines[li];
        let mut t = Toks { t: &line.toks, i: 0, end: line.end, click_if: false };
        let (head, at) = match t.next() {
            Some((Tok::Word(w), at)) => (w.clone(), at),
            Some((Tok::Data(d), at)) => {
                return Err(Diag::new(at, format!("a line starts with an element, not data: write `text ${d}`")));
            }
            _ => {
                t.i = 0;
                return Err(t.unexpected("an element is expected"));
            }
        };
        if head == "state" || head == "tick" || head == "style" || head == "fn" {
            return Err(Diag::new(at, format!("`{head}` lines go at the top of the widget, before any element")));
        }
        let kind = match head.as_str() {
            "text" => Kind::Text(t.expr()?),
            "image" => {
                let path = t.expr()?;
                // `image p.file p.x p.y p.w p.h`: a picture in a canvas, a shape (`picture`)
                if new && starts_value(&t) {
                    return Err(t.unexpected("a picture in a canvas is `picture path x y w h`"));
                }
                if starts_value(&t) {
                    let mut args = vec![path];
                    for _ in 0..4 {
                        if t.peek().is_none() || matches!(t.peek(), Some(Tok::Word(w)) if is_keyword(w)) {
                            return Err(t.unexpected("an image in a canvas takes its place: image path x y w h, as in `image p.file p.x p.y 120 90`"));
                        }
                        args.push(t.expr()?);
                    }
                    Kind::Shape { shape: "picture", args, click: parse_click(&mut t)? }
                } else {
                    Kind::Image(path)
                }
            }
            "picture" if new => {
                let mut args = Vec::new();
                for _ in 0..5 {
                    if !starts_value(&t) {
                        return Err(t.unexpected("a picture takes its path and place: picture path x y w h, as in `picture p.file p.x p.y 120 90`"));
                    }
                    args.push(t.expr()?);
                }
                Kind::Shape { shape: "picture", args, click: Click::default() }
            }
            "row" => Kind::Row,
            "column" => Kind::Column,
            "stack" => Kind::Stack,
            "bar" if new => Kind::Bar(t.expr()?, Click::default()),
            "bar" => {
                let x = t.expr()?;
                Kind::Bar(x, parse_click(&mut t)?)
            }
            // `chart $xs kind="line"` (bars by default)
            "chart" if new => Kind::Chart { line: false, values: t.expr()? },
            "chart" => {
                let line = match t.next() {
                    Some((Tok::Word(w), _)) if w == "bars" => false,
                    Some((Tok::Word(w), _)) if w == "line" => true,
                    _ => {
                        t.i -= 1;
                        return Err(t.unexpected("`bars` or `line` is expected after `chart`"));
                    }
                };
                Kind::Chart { line, values: t.expr()? }
            }
            "button" if new => Kind::Button { label: t.expr()?, click: Click::default() },
            "button" => {
                let label = t.expr()?;
                let click = parse_click(&mut t)?;
                if click.is_empty() {
                    return Err(t.unexpected("a button needs `on <state> = <value>`, `send \"<message>\"`, `run <action>` or `expand`"));
                }
                Kind::Button { label, click }
            }
            "chip" => Kind::Chip(t.expr()?),
            // `canvas W H`: its units, across and down (a canvas behind a list's rows: `canvas W
            // layer="behind"`, its height the rows')
            "canvas" if new => {
                if !starts_value(&t) {
                    return Err(t.unexpected("a canvas takes its size in its own units: `canvas W H`, as in `canvas 400 240`"));
                }
                let w = t.expr()?;
                let h = if starts_value(&t) { Some(t.expr()?) } else { None };
                canvas_size = Some((w, h));
                Kind::Canvas
            }
            "canvas" => Kind::Canvas,
            "diff" if new => Kind::Diff { args: Vec::new() },
            // (its text, until its blocks are made of it below)
            "markdown" if new => Kind::Text(t.expr()?),
            "popover" if new => Kind::Popover { open: t.expr()?, click: Click::default() },
            "popover" => Kind::Popover { open: t.expr()?, click: parse_click(&mut t)? },
            "polyline" if new => Kind::Shape { shape: "line", args: vec![t.expr()?], click: Click::default() },
            "rect" | "circle" | "line" | "path" | "poly" | "label" => {
                let (shape, mut n, how) = SHAPES.iter().find(|s| s.0 == head).copied().unwrap();
                let mut args = Vec::new();
                // `line $points`: one value, a line through the points
                if shape == "line" && !new {
                    args.push(t.expr()?);
                    if !starts_value(&t) {
                        n = 1;
                    }
                }
                for _ in args.len()..n {
                    if t.peek().is_none() || matches!(t.peek(), Some(Tok::Word(w)) if allowed(shape).contains(&w.as_str()) || matches!(w.as_str(), "on" | "send" | "run")) || (new && !starts_value(&t)) {
                        let how = if new && shape == "line" { "line x1 y1 x2 y2, as in `line 0 120 400 120` (a line through a list of {x, y} is `polyline $points`)" } else { how };
                        return Err(t.unexpected(&format!("`{shape}` takes {n} values: {how} (a negative one in parentheses, `(-4)`)")));
                    }
                    args.push(t.expr()?);
                }
                let click = if new { Click::default() } else { parse_click(&mut t)? };
                Kind::Shape { shape, args, click }
            }
            "dot" => Kind::Dot,
            "icon" => Kind::Icon(icon_name(&mut t)?),
            "toggle" => {
                let (state, state_at) = match t.next() {
                    Some((Tok::Word(w), at)) => (w.clone(), at),
                    _ => {
                        t.i -= 1;
                        return Err(t.unexpected("a state's name is expected, as in `toggle open \"Details\"`"));
                    }
                };
                Kind::Toggle { state, state_at, label: t.expr()? }
            }
            "input" if new => Kind::Input { placeholder: t.expr()?, state: String::new(), state_at: at, enter: Click::default(), lines: None },
            "input" => {
                let placeholder = t.expr()?;
                if !t.is_word("into") {
                    return Err(t.unexpected("`into` and a text state are expected, as in `input \"Filter…\" into query`"));
                }
                t.next();
                let (state, state_at) = match t.next() {
                    Some((Tok::Word(w), at)) if !is_keyword(w) => (w.clone(), at),
                    _ => {
                        t.i -= 1;
                        return Err(t.unexpected("a text state's name is expected after `into`"));
                    }
                };
                let enter_of = |t: &mut Toks| -> Result<Click, Diag> {
                    if !t.is_word("enter") {
                        return Ok(Click::default());
                    }
                    t.next();
                    let c = parse_click(t)?;
                    if c.is_empty() {
                        return Err(t.unexpected("`enter` is followed by what Enter does: `on …`, `send …`, `run …` or `expand`"));
                    }
                    Ok(c)
                };
                let mut enter = enter_of(&mut t)?;
                let lines = if t.is_word("lines") {
                    t.next();
                    match t.next() {
                        Some((Tok::Num(n), _)) if (2.0..=40.0).contains(n) && n.fract() == 0.0 => Some(*n),
                        _ => {
                            t.i -= 1;
                            return Err(t.unexpected("`lines` is followed by how many lines the box shows, 2 to 40, as in `input \"Notes\" into body lines 8`"));
                        }
                    }
                } else {
                    None
                };
                // `enter` may also come after `lines`
                if enter.is_empty() && lines.is_some() {
                    enter = enter_of(&mut t)?;
                }
                Kind::Input { placeholder, state, state_at, enter, lines }
            }
            "let" => {
                let name = match t.next() {
                    Some((Tok::Word(w), _)) if !is_keyword(w) && !matches!(w.as_str(), "it" | "full" | "now" | "width" | "height" | "fps" | "loading" | "true" | "false") => w.clone(),
                    _ => {
                        t.i -= 1;
                        return Err(t.unexpected("a name is expected after `let`, as in `let open = filter($items, not it.done)`"));
                    }
                };
                t.expect_sym("=", "`=` and the value are expected, as in `let open = filter($items, not it.done)`")?;
                let value = t.expr()?;
                if t.peek().is_some() {
                    return Err(t.unexpected("the line should end after the value"));
                }
                Kind::Let { name, value }
            }
            "use" => {
                let name = match t.next() {
                    Some((Tok::Str(parts), _)) if parts.iter().all(|p| matches!(p, StrPart::Lit(_))) => parts.iter().map(|p| if let StrPart::Lit(s) = p { s.as_str() } else { "" }).collect::<String>(),
                    _ => {
                        t.i = t.i.saturating_sub(1);
                        return Err(t.unexpected("a library widget's name in quotes is expected, as in `use \"diff-view\"`"));
                    }
                };
                if t.peek().is_some() {
                    return Err(t.unexpected("the line should end here"));
                }
                if let Some(k) = kids.first() {
                    return Err(Diag::new(k.at, "`use` has no children"));
                }
                return Ok(Elem { kind: Kind::Use(name), at, props: Props::default(), kids });
            }
            "key" => {
                let lit = |t: &mut Toks, what: &str| -> Result<(String, Span), Diag> {
                    match t.next() {
                        Some((Tok::Str(parts), at)) if parts.iter().all(|p| matches!(p, StrPart::Lit(_))) => {
                            Ok((parts.iter().map(|p| if let StrPart::Lit(s) = p { s.as_str() } else { "" }).collect(), at))
                        }
                        _ => {
                            t.i = t.i.saturating_sub(1);
                            Err(t.unexpected(what))
                        }
                    }
                };
                let (name, name_at) = lit(&mut t, "a key in quotes is expected, as in `key \"tab\" \"next file\" set file = file + 1`")?;
                if let Err(why) = key_name_ok(&name) {
                    return Err(Diag::new(name_at, why));
                }
                let label = if matches!(t.peek(), Some(Tok::Str(_))) { Some(lit(&mut t, "a label in plain quotes is expected")?.0) } else { None };
                let click = parse_click(&mut t)?;
                if click.is_empty() {
                    return Err(t.unexpected("a key needs what it does: `set <state> = <value>`, `send`, `run` or `expand`"));
                }
                if t.peek().is_some() {
                    return Err(t.unexpected("the line should end here"));
                }
                if let Some(k) = kids.first() {
                    return Err(Diag::new(k.at, "`key` has no children"));
                }
                return Ok(Elem { kind: Kind::Key { name, label, click }, at, props: Props::default(), kids });
            }
            "at" => {
                // `at $track.ends on next = next + 1`: a time, then what is done when it passes
                let time = t.or()?;
                let click = parse_click(&mut t)?;
                if click.is_empty() {
                    return Err(t.unexpected("`at` needs what it does when the time passes: `set <state> = <value>`, `send` or `run`"));
                }
                if t.peek().is_some() {
                    return Err(t.unexpected("the line should end here"));
                }
                if let Some(k) = kids.first() {
                    return Err(Diag::new(k.at, "`at` has no children"));
                }
                return Ok(Elem { kind: Kind::At { time, click }, at, props: Props::default(), kids });
            }
            "when" => {
                // `when not atend on mark = len($lines)`: done once each time it becomes true
                let cond = t.or()?;
                let click = parse_click(&mut t)?;
                if click.is_empty() {
                    return Err(t.unexpected("`when` needs what it does when the condition becomes true: `set <state> = <value>`, `send` or `run`"));
                }
                if t.peek().is_some() {
                    return Err(t.unexpected("the line should end here"));
                }
                if let Some(k) = kids.first() {
                    return Err(Diag::new(k.at, "`when` has no children"));
                }
                return Ok(Elem { kind: Kind::When { cond, click }, at, props: Props::default(), kids });
            }
            "list" => {
                let (var, index, list) = loop_head(&mut t, "list")?;
                let sel = if t.is_word("as") {
                    t.next();
                    match t.next() {
                        Some((Tok::Word(w), _)) if !is_keyword(w) => Some(w.clone()),
                        _ => {
                            t.i -= 1;
                            return Err(t.unexpected("a name for the selected row's item is expected, as in `list r in $rows as sel`"));
                        }
                    }
                } else {
                    None
                };
                if new {
                    let mut props = parse_props(&mut t, "list")?;
                    self.hook_lines(&hooks, &mut props)?;
                    let mut kind = Kind::List { var, index, list, click: Click::default(), moves: Click::default(), sel, drag: props.drag.take(), drop: Click::default() };
                    lower_hooks(&mut kind, &mut props, "list", at)?;
                    if !mode().raw {
                        desugar(&mut props, "list")?;
                    }
                    if kids.is_empty() {
                        return Err(Diag::new(at, "`list` needs its row indented under it"));
                    }
                    return Ok(Elem { kind, at, props, kids });
                }
                let click = parse_click(&mut t)?;
                let moves = if t.is_word("move") {
                    t.next();
                    let m = parse_click(&mut t)?;
                    if m.is_empty() {
                        return Err(t.unexpected("`move` is followed by what Up/Down do on the row they reach, as in `move on cursor = r.id`"));
                    }
                    m
                } else {
                    Click::default()
                };
                let drag = if t.is_word("drag") {
                    t.next();
                    Some(t.expr()?)
                } else {
                    None
                };
                let drop = if t.is_word("drop") {
                    t.next();
                    let d = parse_click(&mut t)?;
                    if d.is_empty() {
                        return Err(t.unexpected("`drop` is followed by what a drop does, with `dragged` and `place`, as in `drop on col[dragged] = \"done\"`"));
                    }
                    d
                } else {
                    Click::default()
                };
                let mut props = parse_props(&mut t, "list")?;
                if !mode().raw {
                    desugar(&mut props, "list")?;
                }
                // (the click and `move` written after the other words)
                let click = match (click.is_empty(), std::mem::take(&mut props.list_click)) {
                    (_, c) if c.is_empty() => click,
                    (true, c) => c,
                    (false, _) => return Err(Diag::new(at, "a list takes one click")),
                };
                let moves = match (moves.is_empty(), std::mem::take(&mut props.list_move)) {
                    (_, m) if m.is_empty() => moves,
                    (true, m) => m,
                    (false, _) => return Err(Diag::new(at, "`move` is given twice")),
                };
                if kids.is_empty() {
                    return Err(Diag::new(at, "`list` needs its row indented under it"));
                }
                // `drag` and `drop` may come among the list's other words too
                let drag = match (drag, props.drag.take()) {
                    (Some(_), Some(_)) => return Err(Diag::new(at, "`drag` is given twice")),
                    (a, b) => a.or(b),
                };
                let drop = match (drop.is_empty(), std::mem::take(&mut props.drop)) {
                    (false, d) if !d.is_empty() => return Err(Diag::new(at, "`drop` is given twice")),
                    (true, d) => d,
                    (false, _) => drop,
                };
                return Ok(Elem { kind: Kind::List { var, index, list, click, moves, sel, drag, drop }, at, props, kids });
            }
            "for" => {
                let var = match t.next() {
                    Some((Tok::Word(w), _)) if !is_keyword(w) => w.clone(),
                    _ => {
                        t.i -= 1;
                        return Err(t.unexpected("a name is expected, as in `for item in $items`"));
                    }
                };
                let index = if t.is_sym(",") {
                    t.next();
                    match t.next() {
                        Some((Tok::Word(w), _)) if !is_keyword(w) => Some(w.clone()),
                        _ => {
                            t.i -= 1;
                            return Err(t.unexpected("a name for the index is expected, as in `for item, i in $items`"));
                        }
                    }
                } else {
                    None
                };
                if !t.is_word("in") {
                    return Err(t.unexpected("`in` is expected, as in `for item in $items`"));
                }
                t.next();
                let list = t.expr()?;
                if t.peek().is_some() {
                    return Err(t.unexpected("the line should end after the list"));
                }
                if kids.is_empty() {
                    return Err(Diag::new(at, "`for` needs children indented under it"));
                }
                return Ok(Elem { kind: Kind::For { var, index, list }, at, props: Props::default(), kids });
            }
            "if" => {
                let cond = t.expr()?;
                if t.peek().is_some() {
                    return Err(t.unexpected("the line should end after the condition"));
                }
                if kids.is_empty() {
                    return Err(Diag::new(at, "`if` needs children indented under it"));
                }
                return Ok(Elem { kind: Kind::If { cond, otherwise: Vec::new() }, at, props: Props::default(), kids });
            }
            other => {
                let near = ELEMENTS.iter().find(|e| close(e, other));
                let hint = near.map_or(String::new(), |n| format!(" (did you mean `{n}`?)"));
                return Err(Diag::new(at, format!("no element `{other}`{hint}: there are {}", ELEMENTS.join(", "))));
            }
        };
        let shape_head = match head.as_str() {
            "polyline" => "line",
            // a column of its blocks
            "markdown" => "column",
            h => h,
        };
        let mut props = parse_props(&mut t, shape_head)?;
        // a bar's click may come after its `max`
        let mut kind = kind;
        if new {
            self.hook_lines(&hooks, &mut props)?;
            if let Some((w, h)) = canvas_size {
                props.width = Some(w);
                props.height = h;
            }
            lower_hooks(&mut kind, &mut props, shape_head, at)?;
            if let Kind::Diff { args } = &mut kind {
                *args = std::mem::take(&mut props.diff).into_iter().map(|(n, x, _)| (n, x)).collect();
            }
        } else if let Kind::Bar(_, c) | Kind::Shape { click: c, .. } = &mut kind {
            if c.is_empty() {
                *c = parse_click(&mut t)?;
                let more = parse_props(&mut t, &head)?;
                props.words.extend(more.words);
                for (a, b) in [(&mut props.hollow, more.hollow), (&mut props.fixed, more.fixed), (&mut props.arrow, more.arrow), (&mut props.center, more.center)] {
                    if b.written() {
                        *a = b;
                    }
                }
                for a in more.css {
                    if props.css.iter().any(|x| x.name == a.name) {
                        return Err(Diag::new(a.at, format!("`{}` is given twice", a.name)));
                    }
                    props.css.push(a);
                }
                if more.max.is_some() {
                    props.max = more.max;
                    props.max_world = more.max_world;
                }
                if more.width.is_some() {
                    props.width = more.width;
                }
            }
        }
        if !mode().raw {
            desugar(&mut props, shape_head)?;
        }
        let takes_kids = matches!(head.as_str(), "row" | "column" | "stack" | "canvas" | "popover");
        if !takes_kids {
            if let Some(k) = kids.first() {
                return Err(Diag::new(k.at, format!("`{head}` has no children: only row, column, stack, popover, for, if and else do")));
            }
        }
        if let ("markdown", Kind::Text(body)) = (head.as_str(), &kind) {
            return markdown(body.clone(), at, props);
        }
        Ok(Elem { kind, at, props, kids })
    }
}

/// `markdown EXPR [on_click: …]`: a column of the elements its blocks are drawn as
/// (markdown.glisk: a `for` over `md_doc(EXPR)`, its texts `md`), so a host needs nothing more
/// to bind, measure or draw it. Its click is each text's links'; its other properties are the
/// column's.
fn markdown(body: Expr, at: Span, mut props: Props) -> Result<Elem, Diag> {
    /// The template's lines are numbered far past any widget's: an element's id is its line, and
    /// the template is many elements on one line of the widget.
    const FAR: u32 = 100_000;
    let mut lines = Vec::new();
    for (n, raw) in include_str!("markdown.glisk").lines().enumerate() {
        let n = at.line + FAR * (n as u32 + 1);
        let chars: Vec<char> = raw.chars().collect();
        let indent = chars.iter().take_while(|c| **c == ' ').count();
        let (toks, _) = lex_line(&chars, n, indent, false)?;
        lines.push(Line { indent, toks, end: Span { line: n, col: chars.len() as u32 + 1 } });
    }
    let mut p = LineParser { lines, i: 0, diags: Vec::new(), elifs: Vec::new() };
    let mut kids = p.block(0);
    if let Some(d) = p.diags.into_iter().next() {
        return Err(Diag::new(at, d.msg));
    }
    fn links(es: &mut [Elem], link: &Click) {
        for e in es {
            if e.props.md.written() {
                e.props.link = link.clone();
            }
            links(&mut e.kids, link);
            if let Kind::If { otherwise, .. } = &mut e.kind {
                links(otherwise, link);
            }
        }
    }
    let link = std::mem::take(&mut props.link);
    if !link.is_empty() {
        links(&mut kids, &link);
    }
    if let Some(Kind::For { list, .. }) = kids.first_mut().map(|e| &mut e.kind) {
        *list = Expr { at: body.at, kind: ExprKind::Call("md_doc".into(), vec![body]) };
    }
    // with a height: a list of its blocks, which scrolls (a long text in a popover)
    if let Some(i) = props.css.iter().position(|a| a.name == "height" && !matches!(a.value.kind, ExprKind::Text(_))) {
        props.height = Some(props.css.remove(i).value);
        if let Some(Elem { kind: Kind::For { var, index, list }, kids: rows, at: fat, .. }) = kids.pop().filter(|e| matches!(e.kind, Kind::For { .. })) {
            let item = Elem { kind: Kind::List { var, index, list, click: Click::default(), moves: Click::default(), sel: None, drag: None, drop: Click::default() }, at: fat, props, kids: rows };
            return Ok(item);
        }
        return Err(Diag::new(at, "markdown's template starts with its `for`"));
    }
    Ok(Elem { kind: Kind::Column, at, props, kids })
}

/// The keys a widget may declare: gpui's names, with `ctrl-`, `alt-` and `shift-` before them.
/// A printed character is written as typed (`G`, `]`), so other keyboard layouts work: never
/// `shift-` with one. `escape` declared (under an `if`: while it holds) comes before the host's
/// (closing full screen).
pub const KEY_NAMES: [&str; 24] = [
    "escape", "tab", "enter", "backspace", "delete", "space", "up", "down", "left", "right", "pageup", "pagedown", "home", "end",
    "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10",
];

/// A key a widget may declare. Declared keys act while the widget has the keyboard (in its pane
/// or full screen); `ctrl-f` is the host's (full screen on and off).
pub fn key_name_ok(name: &str) -> Result<(), String> {
    let mut rest = name;
    let mut mods = Vec::new();
    loop {
        let Some((m, r)) = ["ctrl-", "alt-", "shift-"].iter().find_map(|m| rest.strip_prefix(m).filter(|r| !r.is_empty()).map(|r| (*m, r))) else { break };
        if mods.contains(&m) {
            return Err(format!("`{name}`: `{m}` is given twice"));
        }
        mods.push(m);
        rest = r;
    }
    let printed = rest.chars().count() == 1 && !rest.chars().next().unwrap().is_whitespace();
    if printed && mods.contains(&"shift-") {
        return Err(format!("`{name}`: write the character as it is typed (`G`, `}}`), without `shift-`"));
    }
    if !printed && !KEY_NAMES.contains(&rest) {
        return Err(format!("`{rest}` is not a key: one character as typed (`n`, `]`, `G`), or {}; with ctrl-, alt- or shift- before it", KEY_NAMES.join(", ")));
    }
    if mods == ["ctrl-"] && ["f"].contains(&rest) {
        return Err("`ctrl-f` is the host's: it shows a widget full screen".into());
    }
    Ok(())
}

/// `name[, index] in <list>` after `for` or `list`.
fn loop_head(t: &mut Toks, head: &str) -> Result<(String, Option<String>, Expr), Diag> {
    let var = match t.next() {
        Some((Tok::Word(w), _)) if !is_keyword(w) => w.clone(),
        _ => {
            t.i -= 1;
            return Err(t.unexpected(&format!("a name is expected, as in `{head} item in $items`")));
        }
    };
    let index = if t.is_sym(",") {
        t.next();
        match t.next() {
            Some((Tok::Word(w), _)) if !is_keyword(w) => Some(w.clone()),
            _ => {
                t.i -= 1;
                return Err(t.unexpected(&format!("a name for the index is expected, as in `{head} item, i in $items`")));
            }
        }
    } else {
        None
    };
    if !t.is_word("in") {
        return Err(t.unexpected(&format!("`in` is expected, as in `{head} item in $items`")));
    }
    t.next();
    Ok((var, index, t.expr()?))
}

/// Any of `on <state> = <value>`, `send <text>` or `run <action> [values]`, and `expand`, in any order.
fn parse_click(t: &mut Toks) -> Result<Click, Diag> {
    let was = t.click_if;
    t.click_if = true;
    let c = click_parts(t);
    t.click_if = was;
    let mut c = c?;
    if !c.is_empty() && t.is_word("if") {
        t.next();
        c.when = Some(t.or()?);
    }
    Ok(c)
}

fn click_parts(t: &mut Toks) -> Result<Click, Diag> {
    let mut c = Click::default();
    let set_word = if legacy() { "on" } else { "set" };
    loop {
        let at = t.at();
        if !legacy() && t.is_word("on") && matches!(t.t.get(t.i + 1).map(|x| &x.0), Some(Tok::Word(_))) {
            return Err(Diag::new(at, "`on s = x` is written `set s = x`"));
        }
        if t.is_word(set_word) {
            if !c.set.is_empty() {
                return Err(Diag::new(at, format!("`{set_word}` is given twice: set several states in one, as `{set_word} a = 1, b = 2`")));
            }
            t.next();
            loop {
                let (state, state_at) = match t.next() {
                    Some((Tok::Word(w), at)) if !is_keyword(w) => (w.clone(), at),
                    _ => {
                        t.i -= 1;
                        return Err(t.unexpected(&format!("a state's name is expected after `{set_word}`")));
                    }
                };
                if c.set.iter().any(|s| s.state == state) {
                    return Err(Diag::new(state_at, format!("`{state}` is set twice in one click")));
                }
                let key = if t.is_sym("[") {
                    t.next();
                    let k = t.expr()?;
                    t.expect_sym("]", "`]` is expected after the key, as in `set open[a.id] = true`")?;
                    Some(k)
                } else {
                    None
                };
                t.expect_sym("=", "`=` is expected after the state's name")?;
                c.set.push(SetTo { state, state_at, key, value: t.expr()? });
                // `, name =` sets another state
                let more = t.is_sym(",") && matches!(t.t.get(t.i + 1).map(|x| &x.0), Some(Tok::Word(_))) && matches!(t.t.get(t.i + 2).map(|x| &x.0), Some(Tok::Sym("=" | "[")));
                if !more {
                    break;
                }
                t.next();
            }
        } else if t.is_word("send") || t.is_word("run") {
            if c.then.is_some() {
                return Err(Diag::new(at, "a click sends or runs one thing: `send` and `run` go once"));
            }
            let run = t.is_word("run");
            t.next();
            if run {
                let (action, at) = match t.peek() {
                    Some(Tok::Word(w)) if !is_keyword(w) => {
                        let w = w.clone();
                        (w, t.next().unwrap().1)
                    }
                    _ => return Err(t.unexpected("an action's name is expected after `run`, as in `run refresh` or `run stop a.id`")),
                };
                let mut args = Vec::new();
                let ends = |t: &Toks| match t.peek() {
                    None => true,
                    Some(Tok::Word(w)) => is_keyword(w) || w == "selected" || w == "height",
                    _ => false,
                };
                if !ends(t) {
                    args.push(t.expr()?);
                    while t.is_sym(",") {
                        t.next();
                        args.push(t.expr()?);
                    }
                }
                c.then = Some(Action::Run { action, at, args });
            } else {
                if t.peek().is_none() {
                    return Err(t.unexpected("a message is expected after `send`, as in `send \"refresh the numbers\"`"));
                }
                c.then = Some(Action::Send(t.expr()?));
            }
        } else if t.is_word("expand") {
            t.next();
            c.expand = true;
        } else if t.is_word("copy") {
            if c.copy.is_some() {
                return Err(Diag::new(at, "`copy` is given twice"));
            }
            t.next();
            if t.peek().is_none() {
                return Err(t.unexpected("a value is expected after `copy`, as in `copy r.path`: its text goes on the clipboard"));
            }
            c.copy = Some(t.expr()?);
        } else {
            return Ok(c);
        }
    }
}

/// An icon: a bare name from the set (`icon snow`), checked here, or a value from the data
/// (`icon f.icon`, `icon $kind`), checked when the data arrives.
fn icon_name(t: &mut Toks) -> Result<Expr, Diag> {
    if let Some(Tok::Word(w)) = t.peek() {
        let next_continues = matches!(t.t.get(t.i + 1).map(|x| &x.0), Some(Tok::Sym(".")) | Some(Tok::Sym("[")));
        if !next_continues && !is_keyword(w) && !matches!(w.as_str(), "true" | "false") {
            let at = t.at();
            if !crate::icons::exists(w) {
                let near = crate::icons::ICONS.iter().map(|i| i.0).find(|n| close(n, w));
                let hint = near.map_or(String::new(), |n| format!(" (did you mean `{n}`?)"));
                return Err(Diag::new(at, format!("no icon `{w}`{hint}: there are {}", crate::icons::names())));
            }
            let name = w.clone();
            t.next();
            return Ok(Expr { kind: ExprKind::Text(vec![TextPart::Lit(name)]), at });
        }
    }
    t.expr()
}

fn parse_props(t: &mut Toks, head: &str) -> Result<Props, Diag> {
    let ok = allowed(head);
    let mut props = Props::default();
    while let Some(tok) = t.peek() {
        let at = t.at();
        if !legacy() {
            // `on_<event>: …` ends the line (more hooks: on the lines under the element)
            if is_hook(t.t, t.i) {
                props.hooks.push(parse_hook(t)?);
                if t.peek().is_some() {
                    return Err(t.unexpected("a hook ends its line: further hooks go on the lines under the element"));
                }
                continue;
            }
            if let Some(name) = attr_ahead(t) {
                if glisk_attr(t, &name, head, &mut props)? {
                    continue;
                }
            }
            if let Tok::Word(w) = tok {
                // `sync-scroll`: a text moving with its list's sideways scroll
                if w == "sync" && matches!(t.t.get(t.i + 1).map(|x| &x.0), Some(Tok::Sym("-"))) && matches!(t.t.get(t.i + 2).map(|x| &x.0), Some(Tok::Word(x)) if x == "scroll") && !matches!(t.t.get(t.i + 3).map(|x| &x.0), Some(Tok::Sym("="))) {
                    if head != "text" {
                        return Err(Diag::new(at, format!("`sync-scroll` is a text's (in a list's row), not a {head}'s")));
                    }
                    t.i += 3;
                    if props.scrolls.written() {
                        return Err(Diag::new(at, "`sync-scroll` is given twice"));
                    }
                    props.scrolls = if t.is_word("if") {
                        t.next();
                        Word::If(t.or()?)
                    } else {
                        Word::Yes
                    };
                    continue;
                }
                if let Some(how) = old_word(w, head).filter(|_| attr_ahead(t).is_none()) {
                    return Err(Diag::new(at, how));
                }
            }
        }
        // a CSS property as an attribute: `padding=8`, `font-size=11`, `class=card`
        if attr_ahead(t).is_some() {
            match parse_attr(t)? {
                // `white-space="normal"` on a text (`wrap`), `flex-wrap="wrap"` on a row, either
                // maybe only while a condition holds; `overflow-x="auto"` on a row (`scrolls`)
                Ok(a) if wrap_attr(&a, head).is_some() => {
                    if props.wrap {
                        return Err(Diag::new(a.at, format!("`{}` is given twice", a.name)));
                    }
                    props.wrap = true;
                    props.wrap_if = wrap_attr(&a, head).unwrap();
                }
                Ok(a) if head == "row" && a.name == "overflow-x" && lit_of(&a.value) == Some("auto") => {
                    if props.scrolls.written() {
                        return Err(Diag::new(a.at, "`overflow-x` is given twice"));
                    }
                    props.scrolls = Word::Yes;
                }
                // `gap=`, `width=`, `height=` in pixels: the element's own gap and size, as `gap N`
                // (not a canvas's: its units; not a shape's), where the element takes one; elsewhere
                // it is CSS, checked as CSS
                Ok(a) if matches!(a.name.as_str(), "gap" | "width" | "height") && head != "canvas" && !SHAPES.iter().any(|s| s.0 == head) && allowed(head).contains(&a.name.as_str()) && !matches!(&a.value.kind, ExprKind::Text(_)) => {
                    let slot = match a.name.as_str() {
                        "gap" => &mut props.gap,
                        "width" => &mut props.width,
                        _ => &mut props.height,
                    };
                    if slot.is_some() {
                        return Err(Diag::new(a.at, format!("`{}` is given twice", a.name)));
                    }
                    *slot = Some(a.value);
                }
                Ok(a) => {
                    if props.css.iter().any(|x| x.name == a.name) {
                        return Err(Diag::new(a.at, format!("`{}` is given twice", a.name)));
                    }
                    props.css.push(a);
                }
                Err(class) => {
                    if props.class.is_some() {
                        return Err(Diag::new(class.1, "one class per element"));
                    }
                    props.class = Some(class);
                }
            }
            continue;
        }
        let Tok::Word(w) = tok else {
            return Err(t.unexpected("a property is expected"));
        };
        let w = w.clone();
        // an `md` text's click: what its links do (`link`, the url); an image's, a row's or a
        // column's click (a box clicked as a whole: a tab holding a text and a chip)
        if matches!(head, "text" | "image" | "row" | "column" | "stack") && matches!(w.as_str(), "on" | "send" | "run" | "expand" | "copy") {
            if !props.link.is_empty() {
                return Err(Diag::new(at, if head == "text" { "a text takes one click (what its links do)".to_string() } else { format!("a {head} takes one click") }));
            }
            props.link = parse_click(t)?;
            continue;
        }
        // a list's click and `move` may follow its other words too (any order)
        if head == "list" && matches!(w.as_str(), "on" | "send" | "run" | "expand" | "copy" | "move") {
            if w == "move" {
                t.next();
                if !props.list_move.is_empty() {
                    return Err(Diag::new(at, "`move` is given twice"));
                }
                props.list_move = parse_click(t)?;
                if props.list_move.is_empty() {
                    return Err(t.unexpected("`move` is followed by what Up/Down do on the row they reach, as in `move on cursor = r.id`"));
                }
            } else {
                if !props.list_click.is_empty() {
                    return Err(Diag::new(at, "a list takes one click"));
                }
                props.list_click = parse_click(t)?;
            }
            continue;
        }
        // a bar's or a shape's click may follow its properties
        if (head == "bar" || SHAPES.iter().any(|s| s.0 == head)) && matches!(w.as_str(), "on" | "send" | "run" | "expand") {
            break;
        }
        // `inset` on a row: the insets of a list's rows (6 px left, 16 right: the 6 and the scroll
        // bar's 10), so a header row over a list lines up with its columns; written as the
        // paddings it stands for, so every binder draws it
        if head == "row" && w == "inset" {
            t.next();
            for (name, v) in [("padding-left", 6.0), ("padding-right", 16.0)] {
                if !props.css.iter().any(|x| x.name == name) {
                    props.css.push(Attr { name: name.into(), value: Expr { kind: ExprKind::Num(v), at }, at });
                }
            }
            continue;
        }
        let style = STYLE_WORDS.iter().find(|x| **x == w).copied();
        let behaviour = BEHAVIOUR_WORDS.iter().find(|x| **x == w).copied();
        let flag = style.or(behaviour);
        let name = match flag {
            Some(f @ ("fill" | "right" | "tint" | "strike")) => f,
            Some(f) if behaviour.is_some() => f,
            Some(_) => "flags",
            None => w.as_str(),
        };
        if !ok.contains(&name) {
            let list: Vec<String> = ok.iter().map(|n| if *n == "flags" { "strong muted big huge small good bad warn accent clip mono".into() } else if legacy() { n.to_string() } else { new_name(n, head).to_string() }).filter(|n| !n.is_empty()).collect();
            let what = if list.is_empty() { format!("`{head}` takes no properties") } else { format!("`{head}` takes {}", list.join(", ")) };
            let known = flag.is_some() || matches!(w.as_str(), "gap" | "width" | "height" | "max" | "selected" | "wrap" | "icon" | "at" | "code" | "scroll" | "follow" | "hover" | "pan" | "rows" | "round" | "end" | "drag" | "drop");
            let all = ["strong", "muted", "big", "huge", "small", "good", "bad", "warn", "accent", "clip", "fill", "hollow", "mono", "right", "tint", "scrolls", "rail", "strike", "md", "icon", "gap", "width", "height", "max", "selected", "primary", "wrap", "at", "code", "scroll", "follow", "hover", "pan", "rows", "round", "end", "drag", "drop"];
            let hint = all.iter().find(|n| close(n, &w)).map_or(String::new(), |n| format!(" (did you mean `{n}`?)"));
            // `fill` on a list: what it means is already a list's own way
            if head == "list" && w == "fill" {
                return Err(Diag::new(at, "`fill` does not apply to a `list`: a list without `height` already takes the room left in its column (full screen, the pane's); leave `fill` out, or give it a height for a fixed one".to_string()));
            }
            return Err(Diag::new(at, if known { format!("`{w}` does not apply here: {what}") } else { format!("no property `{w}`{hint}: {what}") }));
        }
        t.next();
        if let Some(f) = flag {
            let cond = if t.is_word("if") {
                t.next();
                Some(t.or()?)
            } else {
                None
            };
            if let Some(f) = style {
                if props.words.iter().any(|x| x.0 == f) {
                    return Err(Diag::new(at, format!("`{f}` is given twice")));
                }
                props.words.push((f, cond, at));
                continue;
            }
            let slot = match f {
                "md" => &mut props.md,
                "scrolls" => &mut props.scrolls,
                "hollow" => &mut props.hollow,
                "rail" => &mut props.rail,
                "fixed" => &mut props.fixed,
                "center" => &mut props.center,
                "primary" => &mut props.primary,
                _ => &mut props.arrow,
            };
            if slot.written() {
                return Err(Diag::new(at, format!("`{f}` is given twice")));
            }
            *slot = cond.map_or(Word::Yes, Word::If);
            continue;
        }
        let slot = match w.as_str() {
            "wrap" => {
                props.wrap = true;
                // `wrap N` (a number, or one worked out in parentheses): at most N lines
                if matches!(t.peek(), Some(Tok::Num(_))) || t.is_sym("(") {
                    props.wrap_lines = Some(t.or()?);
                }
                if t.is_word("if") {
                    t.next();
                    props.wrap_if = Some(t.or()?);
                }
                continue;
            }
            "drag" => {
                if props.drag.is_some() {
                    return Err(Diag::new(at, "`drag` is given twice"));
                }
                props.drag = Some(t.expr()?);
                continue;
            }
            "draw" => {
                if !props.draw.is_empty() {
                    return Err(Diag::new(at, "`draw` is given twice"));
                }
                props.draw = parse_click(t)?;
                if props.draw.is_empty() {
                    return Err(t.unexpected("`draw` is followed by what a drawn line does, `at` its points, as in `draw on strokes = strokes + [at]`"));
                }
                continue;
            }
            "drop" => {
                if !props.drop.is_empty() {
                    return Err(Diag::new(at, "`drop` is given twice"));
                }
                props.drop = parse_click(t)?;
                if props.drop.is_empty() {
                    return Err(t.unexpected("`drop` is followed by what a drop does, with `dragged` and `place`, as in `drop on col[dragged] = \"done\"`"));
                }
                continue;
            }
            "follow" => {
                props.follow = true;
                continue;
            }
            "pan" => {
                props.pan = true;
                continue;
            }
            "zoom" => {
                if props.zoom.is_some() {
                    return Err(Diag::new(at, "`zoom` is given twice"));
                }
                props.zoom = match t.next() {
                    Some((Tok::Word(s), sat)) if !is_keyword(s) => Some((s.clone(), sat)),
                    _ => {
                        t.i -= 1;
                        return Err(t.unexpected("a number state's name is expected after `zoom`, as in `zoom z`: the zoom in %, 0 while fitted"));
                    }
                };
                continue;
            }
            "view" => {
                if props.view.is_some() {
                    return Err(Diag::new(at, "`view` is given twice"));
                }
                props.view = match t.next() {
                    Some((Tok::Word(s), sat)) if !is_keyword(s) => Some((s.clone(), sat)),
                    _ => {
                        t.i -= 1;
                        return Err(t.unexpected("a map state's name is expected after `view`, as in `view v` (`state v = {}`): the part in view, {x, y, w, h}"));
                    }
                };
                continue;
            }
            "pixels" => {
                if props.pixels.is_some() {
                    return Err(Diag::new(at, "`pixels` is given twice"));
                }
                let w = t.expr()?;
                props.pixels = Some((w, t.expr()?));
                continue;
            }
            "rows" => {
                props.rows = true;
                continue;
            }
            "end" => {
                if props.end.is_some() {
                    return Err(Diag::new(at, "`end` is given twice"));
                }
                props.end = match t.next() {
                    Some((Tok::Word(s), sat)) if !is_keyword(s) => Some((s.clone(), sat)),
                    _ => {
                        t.i -= 1;
                        return Err(t.unexpected("a true/false state's name is expected after `end`, as in `end atend`: the host keeps it true while the list is scrolled to its end"));
                    }
                };
                continue;
            }
            "hover" => {
                if !props.hover.is_empty() {
                    return Err(Diag::new(at, "`hover` is given twice"));
                }
                let state = match t.next() {
                    Some((Tok::Word(s), sat)) if !is_keyword(s) => (s.clone(), sat),
                    _ => {
                        t.i -= 1;
                        return Err(t.unexpected("a state's name is expected after `hover`, as in `hover over = t.id`"));
                    }
                };
                if !t.is_sym("=") {
                    return Err(t.unexpected("`=` is expected after the state's name, as in `hover over = t.id`"));
                }
                t.next();
                props.hover.push((state.0, state.1, t.expr()?));
                // `, py = at.y`: more states (following the pointer)
                loop {
                    let back = t.i;
                    if !t.is_sym(",") {
                        break;
                    }
                    t.next();
                    match t.next() {
                        Some((Tok::Word(s), sat)) if !is_keyword(s) && t.is_sym("=") => {
                            let s = (s.clone(), sat);
                            t.next();
                            props.hover.push((s.0, s.1, t.expr()?));
                        }
                        _ => {
                            t.i = back;
                            break;
                        }
                    }
                }
                continue;
            }
            "icon" => {
                if props.icon.is_some() {
                    return Err(Diag::new(at, "`icon` is given twice"));
                }
                props.icon = Some(icon_name(t)?);
                continue;
            }
            "gap" => &mut props.gap,
            "width" => &mut props.width,
            "height" => &mut props.height,
            "max" => &mut props.max,
            "selected" => &mut props.selected,
            "at" => &mut props.at,
            "code" => &mut props.code,
            "scroll" => &mut props.scroll,
            "round" => &mut props.round,
            _ => unreachable!(),
        };
        if slot.is_some() {
            return Err(Diag::new(at, format!("`{w}` is given twice")));
        }
        *slot = Some(t.expr()?);
        if w == "max" && t.is_word("world") {
            t.next();
            props.max_world = true;
        }
        if w == "scroll" && t.is_word("from") {
            t.next();
            props.scroll_from = Some(t.expr()?);
        }
        if w == "scroll" && t.is_word("pan") {
            t.next();
            props.scroll_pan = match t.next() {
                Some((Tok::Word(s), sat)) if !is_keyword(s) => Some((s.clone(), sat)),
                _ => {
                    t.i -= 1;
                    return Err(t.unexpected("a number state's name is expected after `scroll … pan`, as in `scroll 400 pan p`: how far it is panned, in characters"));
                }
            };
        }
    }
    Ok(props)
}

/// The text of a plain text value (`"auto"`), if it is one.
/// A property's name as the new syntax writes it (`allowed` names the parser's own fields).
fn new_name(n: &str, head: &str) -> &'static str {
    match n {
        "gap" => "gap=",
        "width" if head == "canvas" => "its width (`canvas W H`)",
        "height" if head == "canvas" => "its height",
        "width" if SHAPES.iter().any(|s| s.0 == head) => "stroke=",
        "width" => "width=",
        "height" => "height=",
        "wrap" if head == "row" => "flex-wrap=\"wrap\"",
        "wrap" => "white-space=\"normal\" (max-lines=N)",
        "scrolls" if head == "row" => "overflow-x=\"auto\"",
        "scrolls" => "sync-scroll",
        "code" => "code=",
        "max" if head == "canvas" => "max-zoom=",
        "max" => "max=",
        "selected" => "selected=",
        "icon" => "icon=",
        "at" => "scroll-to=",
        "scroll" => "scroll-width= (scroll-from=, pan=)",
        "round" => "radius=",
        "hover" => "on_hover / on_point",
        "end" => "on_scroll",
        "drag" => "drag=",
        "drop" => "on_drop",
        "draw" => "on_draw",
        "zoom" => "zoom= (on_view)",
        "view" => "on_view",
        "rows" => "layer=\"behind\"",
        "center" => "align=\"center\"",
        "fill" => "fill",
        "tint" => "tint",
        "right" => "right",
        "strike" => "strike",
        "md" => "md",
        "hollow" => "hollow",
        "rail" => "rail",
        "fixed" => "fixed",
        "arrow" => "arrow",
        "primary" => "primary",
        "pan" => "pan",
        "follow" => "follow",
        "pixels" => "pixels",
        _ => "",
    }
}

fn lit_of(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Text(parts) => match parts.as_slice() {
            [TextPart::Lit(s)] => Some(s.as_str()),
            [] => Some(""),
            _ => None,
        },
        _ => None,
    }
}

/// `white-space="normal"` on a text, `flex-wrap="wrap"` on a row: it wraps, `Some(None)`; written
/// `("normal" if c else "nowrap")`: while c holds, `Some(Some(c))`.
fn wrap_attr(a: &Attr, head: &str) -> Option<Option<Expr>> {
    let on = match (head, a.name.as_str()) {
        ("text", "white-space") => "normal",
        ("row", "flex-wrap") => "wrap",
        _ => return None,
    };
    if lit_of(&a.value) == Some(on) {
        return Some(None);
    }
    match &a.value.kind {
        ExprKind::Cond(yes, c, no) if lit_of(yes) == Some(on) && lit_of(no) == Some("nowrap") => Some(Some((**c).clone())),
        _ => None,
    }
}

/// Whether the tokens at `i` start a hook: `on_<event>:`.
fn is_hook(toks: &[(Tok, Span)], i: usize) -> bool {
    matches!(toks.get(i).map(|x| &x.0), Some(Tok::Word(w)) if w.starts_with("on_")) && matches!(toks.get(i + 1).map(|x| &x.0), Some(Tok::Sym(":")))
}

/// The events and which elements have them.
pub const EVENTS: [(&str, &str); 11] = [
    ("on_click", "button, row, column, stack, image, list, popover, an md text (`ev.url`) and shapes"),
    ("on_input", "input (`ev.value`)"),
    ("on_enter", "input (`ev.value`)"),
    ("on_move", "list"),
    ("on_hover", "row, column, stack and list (`ev.over`)"),
    ("on_point", "row, column, stack and canvas (`ev.x`, `ev.y`, `ev.over`)"),
    ("on_seek", "bar (`ev.at`)"),
    ("on_drop", "list with `drag=` (`ev.item`, `ev.index`)"),
    ("on_draw", "canvas (`ev.points`)"),
    ("on_view", "canvas and image (`ev.zoom`; `ev` itself: `{x, y, w, h}`)"),
    ("on_scroll", "list (`ev.at_end`, `ev.pan`, `ev.first`, `ev.last`)"),
];

/// `on_<event>: <pipeline>`.
fn parse_hook(t: &mut Toks) -> Result<Hook, Diag> {
    let (event, at) = match t.next() {
        Some((Tok::Word(w), at)) => (w.clone(), at),
        _ => unreachable!("is_hook said so"),
    };
    if !EVENTS.iter().any(|e| e.0 == event) {
        let near = EVENTS.iter().map(|e| e.0).find(|e| close(e, &event)).map_or(String::new(), |n| format!(" (did you mean `{n}`?)"));
        return Err(Diag::new(at, format!("no event `{event}`{near}: there are {}", EVENTS.iter().map(|e| e.0).collect::<Vec<_>>().join(", "))));
    }
    t.next();
    let click = parse_click(t)?;
    if click.is_empty() {
        return Err(t.unexpected(&format!("`{event}:` is followed by what it does: `set <state> = <value>`, `send`, `run`, `expand` or `copy`")));
    }
    Ok(Hook { event, at, click })
}

/// A word of the old syntax, and how the new one writes it.
fn old_word(w: &str, head: &str) -> Option<String> {
    Some(match w {
        "gap" | "width" | "height" if head == "canvas" => format!("a canvas's size is written after it: `canvas W H`"),
        "width" if matches!(head, "rect" | "circle" | "path" | "poly" | "line") => "a shape's stroke is `stroke=N`".into(),
        "gap" | "width" | "height" => format!("`{w} N` is written `{w}=N`"),
        "max" if head == "canvas" => "a canvas's `max N` is written `max-zoom=N`".into(),
        "max" => "`max N` is written `max=N`".into(),
        "selected" => "`selected <bool>` is written `selected=<bool>` (in parentheses when worked out: `selected=(pick == r.id)`)".into(),
        "wrap" if head == "row" => "a row's `wrap` is written `flex-wrap=\"wrap\"`".into(),
        "wrap" => "`wrap` is written `white-space=\"normal\"` (`wrap N`: with `max-lines=N`)".into(),
        "at" if head == "list" => "a list's `at N` is written `scroll-to=N`".into(),
        "code" => "`code X` is written `code=X`".into(),
        "icon" => "`icon X` is written `icon=X`".into(),
        "round" => "`round N` is written `radius=N`".into(),
        "lines" => "`lines N` is written `lines=N`".into(),
        "scroll" => "a list's `scroll N [from X] [pan p]` is written `scroll-width=N [scroll-from=X] [pan=p]`, with `on_scroll: set p = ev.pan`".into(),
        "end" => "`end s` is written `on_scroll: set s = ev.at_end`".into(),
        "drag" => "`drag X` is written `drag=X`".into(),
        "drop" => "`drop CLICK` is written `on_drop: …`, with `ev.item` and `ev.index`".into(),
        "move" => "`move CLICK` is written `on_move: …`".into(),
        "draw" => "`draw CLICK` is written `on_draw: …`, with `ev.points`".into(),
        "hover" => "`hover s = x` is written `on_hover: set s = (x if ev.over else <its first value>)`; following the pointer, `on_point` with `ev.x`, `ev.y`".into(),
        "zoom" => "`zoom z` is written `zoom=z` with `on_view: set z = ev.zoom`".into(),
        "view" => "`view v` is written `on_view: set v = ev`".into(),
        "rows" => "a canvas behind a list's rows is `canvas W layer=\"behind\"`".into(),
        "scrolls" if head == "row" => "a row's `scrolls` is written `overflow-x=\"auto\"`".into(),
        "scrolls" => "`scrolls` is written `sync-scroll`".into(),
        "center" => "`center` is written `align=\"center\"`".into(),
        "inset" => "`inset` is written `padding-left=6 padding-right=16`".into(),
        "into" => "`into s` is written `value=s` with `on_input: set s = ev.value`".into(),
        "enter" => "`enter CLICK` is written `on_enter: …`".into(),
        "on" | "send" | "run" | "expand" | "copy" => format!("a click is written `on_click: …` (`on s = x` is `set s = x`)"),
        _ => return None,
    })
}

/// The new syntax's attributes that are not CSS (`selected=`, `max=`, `zoom=z`, …): read into
/// the element's own slots. False when `name` is not one.
fn glisk_attr(t: &mut Toks, name: &str, head: &str, p: &mut Props) -> Result<bool, Diag> {
    // a diff's own attributes (its `wrap=` is a value, not the CSS of a text's or a row's)
    if head == "diff" && DIFF_ATTRS.contains(&name) {
        let at = t.at();
        while !t.is_sym("=") {
            t.next();
        }
        t.next();
        if p.diff.iter().any(|d| d.0 == name) {
            return Err(Diag::new(at, format!("`{name}` is given twice")));
        }
        let v = t.unary()?;
        p.diff.push((name.to_string(), v, at));
        return Ok(true);
    }
    let heads: &[&str] = match name {
        "selected" => &["button", "list"],
        "max" => &["bar", "chart"],
        "limit" => &["bar"],
        "max-zoom" | "layer" => &["canvas"],
        "zoom" => &["canvas", "image"],
        "scroll-to" | "scroll-width" | "scroll-from" | "drag" | "pan" => &["list"],
        "lines" | "value" => &["input"],
        "radius" => &["rect"],
        "stroke" => &["rect", "circle", "path", "poly", "line"],
        "code" | "max-lines" => &["text"],
        "icon" => &["chip"],
        "align" => &["label"],
        "kind" => &["chart"],
        _ => return Ok(false),
    };
    let at = t.at();
    if !heads.contains(&head) {
        return Err(Diag::new(at, format!("`{name}=` does not apply to a {head}: it is a {}'s", heads.join(", a "))));
    }
    while !t.is_sym("=") {
        t.next();
    }
    t.next();
    let twice = || Diag::new(at, format!("`{name}` is given twice"));
    let state = |t: &mut Toks, what: &str| -> Result<(String, Span), Diag> {
        match t.next() {
            Some((Tok::Word(s), sat)) if !is_keyword(s) => Ok((s.clone(), sat)),
            _ => {
                t.i -= 1;
                Err(t.unexpected(&format!("a state's name is expected after `{name}=`: {what}")))
            }
        }
    };
    match name {
        "zoom" | "pan" | "value" => {
            let what = match name {
                "zoom" => "a number state kept to the zoom in %, 0 while fitted (`zoom=z`)",
                "pan" => "a number state kept to how far the rows are panned sideways, in characters (`pan=p`)",
                _ => "the text state the box holds (`value=q`)",
            };
            let s = Some(state(t, what)?);
            let slot = match name {
                "zoom" => &mut p.zoom,
                "pan" => &mut p.scroll_pan,
                _ => &mut p.value,
            };
            if slot.is_some() {
                return Err(twice());
            }
            *slot = s;
        }
        "kind" | "layer" | "align" => {
            let v = t.unary()?;
            match (name, lit_of(&v)) {
                ("kind", Some(k @ ("line" | "bars"))) if p.kind_line.is_none() => p.kind_line = Some(k == "line"),
                ("layer", Some("behind")) if !p.rows && !p.tab => p.rows = true,
                ("layer", Some("tab")) if !p.rows && !p.tab => p.tab = true,
                ("align", Some("center")) if !p.center.written() => p.center = Word::Yes,
                ("align", None) if !p.center.written() => match &v.kind {
                    ExprKind::Cond(yes, c, no) if lit_of(yes) == Some("center") && lit_of(no) == Some("left") => p.center = Word::If((**c).clone()),
                    _ => return Err(Diag::new(at, "`align=` is \"center\" (or `(\"center\" if c else \"left\")`)")),
                },
                ("kind", _) if p.kind_line.is_none() => return Err(Diag::new(at, "`kind=` is \"bars\" or \"line\"")),
                ("layer", _) if !p.rows && !p.tab => return Err(Diag::new(at, "`layer=` is \"behind\" (drawn behind its list's rows) or \"tab\" (the icon of the widget's tab)")),
                ("align", _) => return Err(Diag::new(at, "`align=` is \"center\" (or `(\"center\" if c else \"left\")`)")),
                _ => return Err(twice()),
            }
        }
        "lines" => match t.next() {
            Some((Tok::Num(n), _)) if (2.0..=40.0).contains(n) && n.fract() == 0.0 && p.lines.is_none() => p.lines = Some(*n),
            Some((Tok::Num(_), _)) if p.lines.is_some() => return Err(twice()),
            _ => {
                t.i -= 1;
                return Err(t.unexpected("`lines=` is how many lines the box shows, 2 to 40, as in `lines=8`"));
            }
        },
        _ => {
            let v = if name == "icon" { icon_name(t)? } else { t.unary()? };
            let slot = match name {
                "selected" => &mut p.selected,
                "max" | "max-zoom" => &mut p.max,
                "limit" => &mut p.limit,
                "scroll-to" => &mut p.at,
                "scroll-width" => &mut p.scroll,
                "scroll-from" => &mut p.scroll_from,
                "drag" => &mut p.drag,
                "radius" => &mut p.round,
                "stroke" => &mut p.width,
                "code" => &mut p.code,
                "max-lines" => &mut p.wrap_lines,
                _ => &mut p.icon,
            };
            if slot.is_some() {
                return Err(twice());
            }
            *slot = Some(v);
            // `max-zoom=800 world`: in % of world scale (a unit a pixel), not of the fitted drawing
            if name == "max-zoom" && t.is_word("world") {
                t.next();
                p.max_world = true;
            }
        }
    }
    Ok(true)
}

/// Each `ev.<field>` in a click, as `f` gives it (`None`: `ev` itself); an error names the
/// fields there are.
fn sub_ev(c: &Click, f: &dyn Fn(Option<&str>) -> Option<ExprKind>, event: &str) -> Result<Click, Diag> {
    fn go(e: &Expr, f: &dyn Fn(Option<&str>) -> Option<ExprKind>, event: &str) -> Result<Expr, Diag> {
        let bad = |at: Span, what: &str| {
            let has = EVENTS.iter().find(|x| x.0 == event).map_or("", |x| x.1);
            Diag::new(at, format!("`{what}` is not known in `{event}` (it is on {has})"))
        };
        let b = |x: &Expr| go(x, f, event).map(Box::new);
        let kind = match &e.kind {
            ExprKind::Field(base, name) if matches!(&base.kind, ExprKind::Name(n) if n == "ev") => f(Some(name)).ok_or_else(|| bad(e.at, &format!("ev.{name}")))?,
            ExprKind::Name(n) if n == "ev" => f(None).ok_or_else(|| bad(e.at, "ev"))?,
            ExprKind::Num(_) | ExprKind::Bool(_) | ExprKind::Data(_) | ExprKind::Name(_) | ExprKind::Nothing => e.kind.clone(),
            ExprKind::Text(parts) => ExprKind::Text(parts.iter().map(|p| Ok(match p {
                TextPart::Expr(x) => TextPart::Expr(go(x, f, event)?),
                l => l.clone(),
            })).collect::<Result<_, Diag>>()?),
            ExprKind::Field(base, n) => ExprKind::Field(b(base)?, n.clone()),
            ExprKind::Index(a, i) => ExprKind::Index(b(a)?, b(i)?),
            ExprKind::Neg(x) => ExprKind::Neg(b(x)?),
            ExprKind::Not(x) => ExprKind::Not(b(x)?),
            ExprKind::Bin(op, l, r) => ExprKind::Bin(*op, b(l)?, b(r)?),
            ExprKind::Cond(a, c, o) => ExprKind::Cond(b(a)?, b(c)?, b(o)?),
            ExprKind::Call(n, args) => ExprKind::Call(n.clone(), args.iter().map(|a| go(a, f, event)).collect::<Result<_, _>>()?),
            ExprKind::Rec(fs) => ExprKind::Rec(fs.iter().map(|(k, x)| Ok((k.clone(), go(x, f, event)?))).collect::<Result<_, Diag>>()?),
            ExprKind::List(xs) => ExprKind::List(xs.iter().map(|x| go(x, f, event)).collect::<Result<_, _>>()?),
            ExprKind::Fn(n, body) => ExprKind::Fn(n.clone(), b(body)?),
        };
        Ok(Expr { kind, at: e.at })
    }
    let x = |e: &Expr| go(e, f, event);
    Ok(Click {
        set: c.set.iter().map(|s| Ok(SetTo { state: s.state.clone(), state_at: s.state_at, key: s.key.as_ref().map(x).transpose()?, value: x(&s.value)? })).collect::<Result<_, Diag>>()?,
        then: match &c.then {
            Some(Action::Send(m)) => Some(Action::Send(x(m)?)),
            Some(Action::Run { action, at, args }) => Some(Action::Run { action: action.clone(), at: *at, args: args.iter().map(x).collect::<Result<_, _>>()? }),
            None => None,
        },
        expand: c.expand,
        copy: c.copy.as_ref().map(x).transpose()?,
        when: c.when.as_ref().map(x).transpose()?,
    })
}

/// Whether an expression is `ev.<field>`.
fn is_ev(e: &Expr, field: Option<&str>) -> bool {
    match (&e.kind, field) {
        (ExprKind::Field(b, f), Some(want)) => f == want && matches!(&b.kind, ExprKind::Name(n) if n == "ev"),
        (ExprKind::Name(n), None) => n == "ev",
        _ => false,
    }
}

/// A state's first value written as a value (`0`, `""`, `{}`), to compare with what a hover sets back.
fn first_is(e: &Expr, v: &Value) -> bool {
    match (&e.kind, v) {
        (ExprKind::Num(a), Value::Num(b)) => a == b,
        (ExprKind::Neg(x), Value::Num(b)) => matches!(x.kind, ExprKind::Num(a) if -a == *b),
        (ExprKind::Bool(a), Value::Bool(b)) => a == b,
        (ExprKind::Text(_), Value::Str(b)) => lit_of(e) == Some(b.as_str()),
        (ExprKind::Rec(fs), Value::Obj(o)) => fs.is_empty() && o.is_empty(),
        (ExprKind::List(xs), Value::List(l)) => xs.is_empty() && l.is_empty(),
        _ => false,
    }
}

/// Puts each `on_<event>:` hook in the element's clicks and states (the binders' own shapes:
/// `ev.at` a bar's `at`, `ev.item` a drop's `dragged`, …).
fn lower_hooks(kind: &mut Kind, p: &mut Props, head: &str, at: Span) -> Result<(), Diag> {
    let only = |h: &Hook, what: &str| -> Result<(), Diag> {
        if h.click.then.is_some() || h.click.expand || h.click.copy.is_some() || h.click.when.is_some() {
            return Err(Diag::new(h.at, format!("`{}` only sets states: {what}", h.event)));
        }
        Ok(())
    };
    let name = |n: &str| Some(ExprKind::Name(n.into()));
    let none = |_: Option<&str>| None;
    let mut seen: Vec<String> = Vec::new();
    for h in std::mem::take(&mut p.hooks) {
        if seen.contains(&h.event) {
            return Err(Diag::new(h.at, format!("`{}` is given twice: one hook does all of it", h.event)));
        }
        seen.push(h.event.clone());
        let shape = SHAPES.iter().any(|s| s.0 == head) || head == "picture";
        let ev = h.event.as_str();
        let wrong = || Diag::new(h.at, format!("a {head} has no `{ev}`: `{ev}` is on {}", EVENTS.iter().find(|e| e.0 == ev).map_or("", |e| e.1)));
        let (is_list, is_canvas) = (matches!(kind, Kind::List { .. }), matches!(kind, Kind::Canvas));
        match (ev, &mut *kind) {
            ("on_click", Kind::Button { click, .. } | Kind::Popover { click, .. } | Kind::List { click, .. }) => *click = sub_ev(&h.click, &none, ev)?,
            ("on_click", Kind::Shape { click, .. }) if shape => *click = sub_ev(&h.click, &none, ev)?,
            ("on_click", Kind::Text(_)) => p.link = sub_ev(&h.click, &|f| if f == Some("url") { name("link") } else { None }, ev)?,
            ("on_click", Kind::Image(_) | Kind::Row | Kind::Column | Kind::Stack) => p.link = sub_ev(&h.click, &none, ev)?,
            ("on_move", Kind::List { moves, .. }) => *moves = sub_ev(&h.click, &none, ev)?,
            ("on_drop", Kind::List { drop, .. }) => {
                *drop = sub_ev(&h.click, &|f| match f {
                    Some("item") => name("dragged"),
                    Some("index") => name("place"),
                    _ => None,
                }, ev)?
            }
            ("on_seek", Kind::Bar(_, click)) => *click = sub_ev(&h.click, &|f| if f == Some("at") { name("at") } else { None }, ev)?,
            ("on_draw", Kind::Canvas) => p.draw = sub_ev(&h.click, &|f| if f == Some("points") { name("at") } else { None }, ev)?,
            ("on_input", Kind::Input { .. }) => {
                only(&h, "`on_input: set q = ev.value`, q the box's `value=`")?;
                let ok = matches!((h.click.set.as_slice(), &p.value), ([s], Some((v, _))) if &s.state == v && s.key.is_none() && is_ev(&s.value, Some("value")));
                if !ok {
                    return Err(Diag::new(h.at, "an input's `on_input` keeps its text in its state: `on_input: set q = ev.value`, q its `value=`"));
                }
            }
            ("on_enter", Kind::Input { enter, .. }) => {
                let Some((v, _)) = p.value.clone() else { return Err(Diag::new(h.at, "an input holds a text state: `value=q`")) };
                *enter = sub_ev(&h.click, &move |f| if f == Some("value") { Some(ExprKind::Name(v.clone())) } else { None }, ev)?;
            }
            ("on_hover" | "on_point", Kind::Row | Kind::Column | Kind::Stack | Kind::List { .. } | Kind::Canvas) if ev == "on_hover" || !is_list => {
                if ev == "on_hover" && is_canvas {
                    return Err(wrong());
                }
                only(&h, "each `set s = (x if ev.over else <its first value>)`")?;
                for s in &h.click.set {
                    let first = FIRSTS.with(|f| f.borrow().iter().find(|x| x.0 == s.state).map(|x| x.1.clone()));
                    if first.is_none() {
                        return Err(Diag::new(s.state_at, format!("no state `{}`: declare it at the top: `state {} = 0`", s.state, s.state)));
                    }
                    let ok = match (&s.value.kind, &first) {
                        (ExprKind::Cond(v, c, back), Some(first)) if is_ev(c, Some("over")) && first_is(back, first) && s.key.is_none() => Some(v),
                        _ => None,
                    };
                    let Some(v) = ok else {
                        return Err(Diag::new(s.state_at, format!("`{ev}` sets a state while the pointer is over the element, and back to its first value when it leaves: `set {} = (x if ev.over else <its first value>)`", s.state)));
                    };
                    let point = ev == "on_point";
                    let one = Click { set: vec![SetTo { state: s.state.clone(), state_at: s.state_at, key: None, value: (**v).clone() }], ..Click::default() };
                    let v = sub_ev(&one, &|f| match f {
                        Some(x @ ("x" | "y")) if point => Some(ExprKind::Field(Box::new(Expr { kind: ExprKind::Name("at".into()), at: s.state_at }), x.into())),
                        None if point => name("at"),
                        _ => None,
                    }, ev)?;
                    p.hover.push((s.state.clone(), s.state_at, v.set.into_iter().next().unwrap().value));
                }
            }
            ("on_view", Kind::Canvas | Kind::Image(_)) => {
                only(&h, "`set z = ev.zoom` (z its `zoom=`) and `set v = ev` (the part in view)")?;
                for s in &h.click.set {
                    if is_ev(&s.value, Some("zoom")) && s.key.is_none() && p.zoom.as_ref().is_some_and(|z| z.0 == s.state) {
                        continue;
                    }
                    if is_ev(&s.value, None) && s.key.is_none() && p.view.is_none() {
                        p.view = Some((s.state.clone(), s.state_at));
                        continue;
                    }
                    return Err(Diag::new(s.state_at, "`on_view` keeps states to the view: `set z = ev.zoom` with the element's `zoom=z`, or `set v = ev` (the part in view, {x, y, w, h})"));
                }
                if let Some((z, zat)) = &p.zoom {
                    if !h.click.set.iter().any(|s| &s.state == z) {
                        return Err(Diag::new(*zat, format!("`zoom={z}` goes with `on_view: set {z} = ev.zoom`")));
                    }
                }
            }
            ("on_scroll", Kind::List { .. }) => {
                only(&h, "`set s = ev.at_end` (whether it is at its end), `set p = ev.pan` (p its `pan=`) and `set a = ev.first`, `set b = ev.last` (the rows in view)")?;
                for s in &h.click.set {
                    if is_ev(&s.value, Some("at_end")) && s.key.is_none() && p.end.is_none() {
                        p.end = Some((s.state.clone(), s.state_at));
                        continue;
                    }
                    if is_ev(&s.value, Some("pan")) && s.key.is_none() && p.scroll_pan.as_ref().is_some_and(|x| x.0 == s.state) {
                        continue;
                    }
                    if let Some(f) = ["first", "last"].into_iter().find(|f| is_ev(&s.value, Some(f))) {
                        if s.key.is_none() && !p.seen.iter().any(|x| x.0 == f) {
                            p.seen.push((f.to_string(), s.state.clone(), s.state_at));
                            continue;
                        }
                    }
                    return Err(Diag::new(s.state_at, "`on_scroll` keeps states to the scroll: `set s = ev.at_end`, `set p = ev.pan` with the list's `pan=p`, or `set a = ev.first` and `set b = ev.last` (the first and last row in view)"));
                }
            }
            _ => return Err(wrong()),
        }
    }
    if let Some((pn, pat)) = &p.scroll_pan {
        if !matches!(kind, Kind::List { .. }) || !seen.iter().any(|e| e == "on_scroll") {
            return Err(Diag::new(*pat, format!("`pan={pn}` goes with `on_scroll: set {pn} = ev.pan`")));
        }
    }
    if let (Some((z, zat)), false) = (&p.zoom, seen.iter().any(|e| e == "on_view")) {
        return Err(Diag::new(*zat, format!("`zoom={z}` goes with `on_view: set {z} = ev.zoom`")));
    }
    // what the element's own words say, read into it
    match kind {
        Kind::Button { click, .. } if click.is_empty() => return Err(Diag::new(at, "a button needs `on_click:` and what it does: `set <state> = <value>`, `send \"<message>\"`, `run <action>` or `expand`")),
        Kind::Chart { line, .. } => *line = p.kind_line.take().unwrap_or(false),
        Kind::Input { state, state_at, lines, .. } => {
            let Some((v, vat)) = p.value.take() else { return Err(Diag::new(at, "an input holds a text state: `value=q` with `on_input: set q = ev.value`")) };
            if !seen.iter().any(|e| e == "on_input") {
                return Err(Diag::new(vat, format!("an input keeps its text in its state: add `on_input: set {v} = ev.value`")));
            }
            *state = v;
            *state_at = vat;
            *lines = p.lines.take();
        }
        _ => {}
    }
    if p.wrap_lines.is_some() && !p.wrap {
        return Err(Diag::new(p.wrap_lines.as_ref().unwrap().at, "`max-lines=` goes with `white-space=\"normal\"`"));
    }
    Ok(())
}

/// Writes the style words out as the CSS attributes they stand for, before the element's own
/// attributes (so a `class`'s give way to them, as to its own):
///
/// - `strong` → `font-weight=600`; `big` → `font-size=17 font-weight=600`; `huge` →
///   `font-size=24 font-weight=600`; `small` → `font-size=11` and `color="muted"` (when no other
///   word gives a colour, and its own `background-color` is not a solid colour); `mono` → `font-family="mono"` and `font-size=12` (when no other word
///   gives a size)
/// - `muted`, `good`, `bad`, `warn`, `accent` → `color="<word>"` (on a row, column or stack: the
///   tone of its `tint`)
/// - `clip` → `text-overflow="ellipsis"`; `fill` → `flex=1 min-width=0`; `right` → `text-align="right"`;
///   `strike` → `text-decoration="line-through"`
/// - `tint` → `background-color="<tone> 11%"` (`"fg 7%"` without a tone) and `border-radius=3`
///
/// When several words set one property the stronger wins: huge, big, small, mono for the size;
/// bad, good, warn, accent, muted, small for the colour. A word with `if <cond>` sets its
/// property while the condition holds (`good if a bad if b` is
/// `color=("bad" if b else "good" if a else <nothing>)`). An attribute the element does not draw
/// (`strong` on a bar) is left out, as it was never drawn.
pub fn desugar(props: &mut Props, head: &str) -> Result<(), Diag> {
    let words = std::mem::take(&mut props.words);
    if words.is_empty() {
        return Ok(());
    }
    // a word and an attribute that set the same property: said once
    for a in &props.css {
        if let Some((w, _, _)) = words.iter().find(|(w, _, _)| crate::css::word_sets(w).contains(&a.name.as_str()) || (a.name == "flex" && *w == "fill")) {
            return Err(Diag::new(a.at, format!("`{w}` already sets {}; drop one", a.name)));
        }
    }
    let at = words[0].2;
    let get = |w: &str| words.iter().find(|x| x.0 == w);
    let container = matches!(head, "row" | "column" | "stack");
    let lit = |s: &str| Expr { kind: ExprKind::Text(vec![TextPart::Lit(s.into())]), at };
    let num = |n: f64| Expr { kind: ExprKind::Num(n), at };
    let cond = |v: Expr, c: &Expr, other: Expr| Expr { kind: ExprKind::Cond(Box::new(v), Box::new(c.clone()), Box::new(other)), at };
    // the value of the first word in `order` that is written and holds; `last`: what holds when
    // none does (none: nothing)
    let pick_or = |order: &[(&str, Expr)], last: Option<Expr>| -> Option<Expr> {
        let written: Vec<(&Option<Expr>, &Expr)> = order.iter().filter_map(|(w, v)| get(w).map(|x| (&x.1, v))).collect();
        if written.is_empty() && last.is_none() {
            return None;
        }
        let mut out = last.unwrap_or(Expr { kind: ExprKind::Nothing, at });
        for (c, v) in written.into_iter().rev() {
            out = match c {
                Some(c) => cond(v.clone(), c, out),
                None => v.clone(),
            };
        }
        Some(out)
    };
    let pick = |order: &[(&str, Expr)]| pick_or(order, None);
    let mut out: Vec<(&str, Expr)> = Vec::new();
    if let Some(v) = pick(&[("strong", num(600.0)), ("big", num(600.0)), ("huge", num(600.0))]) {
        out.push(("font-weight", v));
    }
    if let Some(v) = pick(&[("huge", num(24.0)), ("big", num(17.0)), ("small", num(11.0)), ("mono", num(12.0))]) {
        out.push(("font-size", v));
    }
    if let Some(v) = pick(&[("mono", lit("mono"))]) {
        out.push(("font-family", v));
    }
    let tones = |strength: &str| -> Vec<(&'static str, Expr)> { ["bad", "good", "warn", "accent"].iter().map(|t| (*t, lit(&format!("{t}{strength}")))).collect() };
    if container {
        if let Some((_, tint, _)) = get("tint") {
            let mut v = pick_or(&tones(" 11%"), Some(lit("fg 7%"))).unwrap();
            let mut radius = num(3.0);
            if let Some(c) = tint {
                let nothing = Expr { kind: ExprKind::Nothing, at };
                v = cond(v, c, nothing.clone());
                radius = cond(radius, c, nothing);
            }
            out.push(("background-color", v));
            out.push(("border-radius", radius));
        }
    } else {
        let mut order = tones("");
        order.push(("muted", lit("muted")));
        // a small text on a solid colour (a calendar's event) keeps the colour every target gives
        // a text there, the background's, to be read
        fn solid(e: &Expr) -> bool {
            match &e.kind {
                ExprKind::Text(parts) => matches!(parts.as_slice(), [TextPart::Lit(c)] if ["accent", "good", "bad", "warn", "blue", "purple", "cyan", "fg"].contains(&c.as_str())),
                ExprKind::Cond(a, _, b) => solid(a) || solid(b),
                _ => false,
            }
        }
        if !props.css.iter().any(|a| a.name == "background-color" && solid(&a.value)) {
            order.push(("small", lit("muted")));
        }
        if let Some(v) = pick(&order) {
            out.push(("color", v));
        }
    }
    if let Some(v) = pick(&[("clip", lit("ellipsis"))]) {
        out.push(("text-overflow", v));
    }
    if let Some(v) = pick(&[("fill", num(1.0))]) {
        out.push(("flex", v));
        out.push(("min-width", pick(&[("fill", num(0.0))]).unwrap()));
    }
    if let Some(v) = pick(&[("right", lit("right"))]) {
        out.push(("text-align", v));
    }
    if let Some(v) = pick(&[("strike", lit("line-through"))]) {
        out.push(("text-decoration", v));
    }
    let mut css: Vec<Attr> = out.into_iter().filter(|(name, _)| crate::css::applies_to(name, head)).map(|(name, value)| Attr { name: name.into(), value, at }).collect();
    css.append(&mut props.css);
    props.css = css;
    Ok(())
}

/// Two words differ by one letter, a swap, or one is the start of the other.
fn close(a: &str, b: &str) -> bool {
    if b.len() >= 3 && (a.starts_with(b) || b.starts_with(a)) {
        return true;
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    // edit distance up to 1 (with a swap)
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        d[i][0] = i;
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
    d[a.len()][b.len()] <= 1
}
