//! Tests for the parser, the checker and the data validator.

use glisk::json::{parse as json, Value};
use glisk::{compile, prepare, Problem};

fn errors(src: &str) -> Vec<String> {
    match compile(src) {
        Ok(_) => Vec::new(),
        Err(ds) => ds.iter().map(|d| format!("{}:{} {}", d.at.line, d.at.col, d.msg)).collect(),
    }
}

fn first_error(src: &str) -> String {
    errors(src).into_iter().next().unwrap_or_else(|| panic!("no error for:\n{src}"))
}

fn shape(src: &str) -> String {
    compile(src).unwrap_or_else(|e| panic!("{e:?}")).shape.describe()
}

#[test]
fn the_library_widgets_check() {
    for f in ["bar-chart", "picture-grid", "before-after", "option-preview", "trend-line", "home-listings", "numbers-with-actions", "agent-status", "usage-limits", "usage-numbers", "pull-request", "diff-view", "diff"] {
        let mut src = std::fs::read_to_string(format!("../../library/{f}.glisk")).unwrap();
        // the parts it uses, appended as a host does
        for part in glisk::syntax::uses(&src.clone()) {
            src.push_str(&format!("\n== part \"{part}\"\n{}", std::fs::read_to_string(format!("../../library/{part}.glisk")).unwrap()));
        }
        let data = json(&std::fs::read_to_string(format!("../../library/{f}.json")).unwrap()).unwrap();
        if let Err(p) = prepare(&src, &data, &Value::Null) {
            panic!("{f}: {}", p.lines(f));
        }
    }
}

#[test]
fn form_is_inferred_from_use() {
    let s = shape("column\n  text $title\n  for i in $items\n    text i.label\n    bar i.value\n  image $cover\n");
    assert_eq!(s, "cover: text\nitems: a list of records\n  label: text or a number\n  value: a number\ntitle: text or a number\n");
    // narrowing: shown as text first, then used as a number
    assert_eq!(shape("column\n  text $n\n  bar $n\n"), "n: a number\n");
    assert_eq!(shape("chart $points kind=\"line\"\n"), "points: a list of numbers\n");
    assert_eq!(shape("text \"{len($xs)} items\"\n"), "xs: a list\n");
    assert_eq!(shape("state i = 0\nimage $pics[i].path\n"), "pics: a list of records\n  path: text\n");
}

#[test]
fn conflicting_uses_name_both_places() {
    let e = first_error("column\n  for x in $a\n    text x\n  bar $a\n");
    assert_eq!(e, "4:7 `$a` is used here as a number but as a list at 2:12");
    let e = first_error("column\n  image $p\n  bar $p\n");
    assert!(e.starts_with("3:7 `$p` is used here as a number but as text at 2:9"), "{e}");
}

#[test]
fn errors_have_line_and_column() {
    assert_eq!(first_error("column\n  imge $p\n"), "2:3 no element `imge` (did you mean `image`?): there are text, image, row, column, stack, bar, chart, button, toggle, chip, icon, dot, for, list, key, use, if, canvas, popover, diff, markdown, rect, circle, line, path, poly, label");
    assert!(first_error("text $a strng\n").starts_with("1:9 no property `strng` (did you mean `strong`?)"));
    assert!(first_error("text $a gap 4\n").starts_with("1:9 `gap N` is written `gap=N`"));
    assert!(first_error("text $a gap=4\n").starts_with("1:9 `gap` is for rows and columns, not `text`"), "{}", first_error("text $a gap=4\n"));
    assert_eq!(first_error("text title\n"), "1:6 unknown name `title`: data is written `$title`");
    assert_eq!(first_error("text \"abc\n"), "1:6 text is not closed with `\"`");
    assert_eq!(first_error("text \"a {$b\"\n"), "1:9 `{` inside text is not closed with `}`");
    assert_eq!(first_error("text $\n"), "1:6 `$` must be followed by the data's name, as in `$title`");
    assert_eq!(first_error("column\n\ttext $a\n"), "2:1 a tab: use spaces");
    assert_eq!(first_error("bar $a +\n"), "1:9 a value is expected, but the line ends");
    assert_eq!(first_error("if $a = 1\n  text $b\n"), "1:7 `=` sets a state (in `on`); to compare, write `==`");
    assert_eq!(first_error("text foo($a)\n"), "1:6 no function `foo`: there are len, sum, max, min, round, when, past, starts, slice, take, skip, reverse, unique, sort, filter, count, index, group, flatten, walk, keys, entries, has, split, join, ends, contains, lower, upper, trim, string, number, replace, substring, pad, date, day, clock, weekday, days, map, merge, concat, random, local, measure, fit, by, floor, ceil, justify, md_blocks, md_doc, get, abs, sqrt, mark, lanes, fixed, pack");
}

#[test]
fn structure_errors() {
    assert_eq!(first_error("text $a\n  text $b\n"), "2:3 `text` has no children: only row, column, stack, popover, for, if and else do");
    assert_eq!(first_error("column\n  text $a\n    text $b\n"), "3:5 `text` has no children: only row, column, stack, popover, for, if and else do");
    assert_eq!(first_error("column\n    text $a\n  text $b\n"), "3:3 indented more than the line above allows: children go under an element");
    assert_eq!(first_error("for x in $xs\n"), "1:1 `for` needs children indented under it");
    assert_eq!(first_error("column\n  else\n    text $a\n"), "2:3 `else` must follow an `if` at the same indentation");
    assert_eq!(first_error("column\n  text $a\nstate s = 1\n"), "3:1 `state` lines go at the top of the widget, before any element");
    assert_eq!(first_error(""), "1:1 the widget is empty: write at least one element, as in `text $title`");
    assert_eq!(first_error("-- only a comment\n"), "1:1 the widget is empty: write at least one element, as in `text $title`");
}

#[test]
fn list_functions_and_maps_are_checked() {
    let ok = |src: &str| assert!(errors(src).is_empty(), "{src}: {:?}", errors(src));
    ok("for j in sort(filter($jobs, it.cpu > 2), it.name, desc)\n  text j.name\n");
    ok("for g in group($jobs, it.state)\n  text \"{g.key} {g.count}\"\n  for j in g.items\n    text j.name\n");
    ok("state open = {}\nlist r in tree_rows($tree, it.children, open[it.id]) on_click: set open[r.id] = not open[r.id]\n  text r.id\n");
    ok("for e in entries($env)\n  text \"{e.key}={e.value}\"\n");
    ok("text \"{width} {height} {day(now)} {weekday(date($d))}\"\n");
    // the form they give the data
    assert_eq!(shape("for j in sort($jobs, it.cpu)\n  text j.name\n"), "jobs: a list of records\n  cpu: text or a number\n  name: text or a number\n");
    assert_eq!(shape("text sum($jobs, it.cpu)\n"), "jobs: a list of records\n  cpu: a number\n");
    assert!(first_error("text it.name\n").contains("`it` is the item inside a list function"));
    assert!(first_error("for it in $xs\n  text it\n").contains("name the loop otherwise"));
    assert!(first_error("for j in sort($jobs, it.cpu, up)\n  text j.name\n").contains("`desc` (largest first) or `asc`"));
    assert!(first_error("text filter($jobs)\n").contains("`filter` is written filter(list, condition with it)"));
    assert!(first_error("for g in group($jobs, it.state)\n  text g.name\n").contains("`.name`: this record has key, items and count"));
    assert!(first_error("state n = 0\nbutton \"a\" on_click: set n[1] = 2\n").contains("sets a key of a map state"));
    assert!(first_error("state open = {}\nbutton \"a\" on_click: set open = 2\n").contains("is a map"));
    // the map's key and value, in the tree a click carries
    let data = json(r#"{"xs":[{"id":"a"}]}"#).unwrap();
    let tree = prepare("state open = {}\nfor x in $xs\n  button x.id selected=open[x.id] on_click: set open[x.id] = not open[x.id]\n", &data, &json(r#"{"open":{"b":true}}"#).unwrap()).unwrap().tree.to_value().to_json_sorted();
    assert!(tree.contains(r#""set":[{"state":"open","value":{"a":true,"b":true}}]"#), "{tree}");
}

#[test]
fn state_errors() {
    assert_eq!(first_error("button \"a\" on_click: set open = 1\n"), "1:26 no state `open`: declare it at the top: `state open = 0`");
    assert_eq!(first_error("state n = 0\ntoggle n \"x\"\n"), "2:8 a toggle needs a true/false state; `n` is a number (declared at 1:7)");
    assert_eq!(first_error("state n = 0\nbutton \"a\" on_click: set n = true\n"), "2:30 a number is needed here, but this is true/false");
    assert_eq!(first_error("state n = 0\ntext $a\n"), "1:7 state `n` is never used");
    assert_eq!(first_error("state n = 0\nstate n = 1\nbutton \"a\" on_click: set n = 1\n"), "2:7 state `n` is declared twice");
    assert_eq!(first_error("state n = $a\ntext $a\n"), "1:11 a state starts as a number, true/false, plain text, `{}` (a map: `set open[a.id] = true`) or `[]` (a list: `set added = added + [q]`), found `$a`");
}

#[test]
fn several_errors_are_reported_at_once() {
    let es = errors("column\n  imge $a\n  text $b strng\n  bar\n");
    assert_eq!(es.len(), 3, "{es:?}");
}

#[test]
fn expressions_parse_with_precedence() {
    let src = "text \"{1 + 2 * 3} {(1 + 2) * 3} {10 - 4 - 3} {round(7 / 2)} {max(2, 9, 4)} {sum($v)} {not true or 1 < 2}\"\n";
    let data = json(r#"{"v":[1,2,3.5]}"#).unwrap();
    let r = prepare(src, &data, &Value::Null).unwrap();
    assert_eq!(glisk::bind::Shown::Text { text: "7 9 3 4 9 6.5 true".into(), wrap: false }, r.tree.shown);
    let r = prepare("text \"a\" if $x > 1 else \"b\"\n", &json(r#"{"x":2}"#).unwrap(), &Value::Null).unwrap();
    assert_eq!(glisk::bind::Shown::Text { text: "a".into(), wrap: false }, r.tree.shown);
    // a style word with a condition, after a ternary-free value: its attribute while it holds
    let r = prepare("text $x good if $x > 1 bad if $x <= 1\n", &json(r#"{"x":0}"#).unwrap(), &Value::Null).unwrap();
    assert_eq!(r.tree.tone(), Some("bad"));
    let r = prepare("text $x good if $x > 1 strong\n", &json(r#"{"x":0}"#).unwrap(), &Value::Null).unwrap();
    assert_eq!((r.tree.tone(), r.tree.bold()), (None, true));
}

#[test]
fn text_escapes_and_interpolation() {
    let r = prepare("text \"\\{literal\\} \\\"q\\\" {$n} ms\"\n", &json(r#"{"n":2.5}"#).unwrap(), &Value::Null).unwrap();
    assert_eq!(glisk::bind::Shown::Text { text: "{literal} \"q\" 2.5 ms".into(), wrap: false }, r.tree.shown);
}

#[test]
fn data_is_validated_with_places() {
    let src = "column\n  for i in $items\n    text i.label\n    bar i.value\n";
    let bad = json(r#"{"items":[{"label":"a","value":1},{"label":"b","value":"x"},{"value":2}]}"#).unwrap();
    match prepare(src, &bad, &Value::Null) {
        Err(Problem::Data(es)) => assert_eq!(
            es,
            vec![
                "data: `items[1].value` should be a number (used at 4:9), got text \"x\"".to_string(),
                "data: `items[2].label` is missing (text or a number, used at 3:10)".to_string(),
            ]
        ),
        other => panic!("{:?}", other.err()),
    }
    match prepare(src, &json("[]").unwrap(), &Value::Null) {
        Err(Problem::Data(es)) => assert_eq!(es, vec!["the data must be a record ({...}), not a list".to_string()]),
        other => panic!("{:?}", other.err()),
    }
}

#[test]
fn bars_in_a_loop_share_one_scale() {
    let src = std::fs::read_to_string("../../library/bar-chart.glisk").unwrap();
    let data = json(&std::fs::read_to_string("../../library/bar-chart.json").unwrap()).unwrap();
    let tree = prepare(&src, &data, &Value::Null).unwrap().tree.to_value();
    let bar = |row: usize| tree.get("kids").and_then(|k| if let Value::List(k) = k { k.get(row)?.get("kids").cloned() } else { None });
    let Some(Value::List(kids)) = bar(1) else { panic!() };
    assert_eq!(kids[1].get("max"), Some(&Value::Num(41.0)));
}

#[test]
fn state_changes_what_is_shown() {
    let src = std::fs::read_to_string("../../library/option-preview.glisk").unwrap();
    let data = json(&std::fs::read_to_string("../../library/option-preview.json").unwrap()).unwrap();
    let r = prepare(&src, &data, &json(r#"{"shown":1}"#).unwrap()).unwrap();
    let v = r.tree.to_value().to_json();
    assert!(v.contains("roomy.png") && !v.contains("compact.png"), "{v}");
    // a state of the wrong kind falls back to its first value
    let r = prepare(&src, &data, &json(r#"{"shown":"x"}"#).unwrap()).unwrap();
    assert!(r.tree.to_value().to_json().contains("compact.png"));
}

#[test]
fn hostile_input_does_not_panic() {
    // 300 nested elements go deeper than a debug build's default test stack: give it room
    std::thread::Builder::new().stack_size(64 << 20).spawn(hostile_input).unwrap().join().unwrap();
}

fn hostile_input() {
    let long = format!("text \"{}\"\n", "x".repeat(100_000));
    assert!(compile(&long).is_ok());
    let deep: String = (0..300).map(|i| format!("{}column\n", "  ".repeat(i))).collect::<String>() + &"  ".repeat(300) + "text $a\n";
    assert!(compile(&deep).is_ok());
    let parens = format!("text {}1{}\n", "(".repeat(50), ")".repeat(50));
    assert!(compile(&parens).is_ok());
    for s in ["\"", "{", "}", "$", "text \"{", "text \"{}\"", "text [", "for", "for x", "for x in", "button", "button \"a\" on", "button \"a\" send", "button send send", "chart", "chart pie $x", "state", "state x", "state x =", "else"] {
        let _ = compile(s);
    }
}

#[test]
fn a_cut_text_names_its_data_unless_it_may_be_cut() {
    let data = json(r#"{"pics":[{"c":"short"},{"c":"a caption much too long for its picture"}]}"#).unwrap();
    let src = |flag: &str| format!("row\n  for p in $pics\n    column\n      image \"x.png\" width=60\n      text p.c {flag}\n");
    let issues = |src: &str| glisk::layout::layout(&prepare(src, &data, &Value::Null).unwrap().tree, 600.0, 300.0).issues;
    let i = issues(&src(""));
    assert_eq!(i.len(), 1, "{i:?}");
    assert!(i[0].starts_with("text@5#1 (pics[1].c \"a caption much too long for its picture\") is cut"), "{}", i[0]);
    assert!(issues(&src("clip")).is_empty());
}

#[test]
fn chips_and_icons() {
    assert!(first_error("icon snowflake\n").starts_with("1:6 no icon `snowflake` (did you mean `snow`?): there are home, pin, euro"), "{}", first_error("icon snowflake\n"));
    assert!(first_error("chip \"a\" icon=sno\n").starts_with("1:15 no icon `sno` (did you mean `snow`?)"));
    assert_eq!(shape("column\n  for f in $fs\n    chip f.label icon=f.icon\n  text $n huge\n"), "fs: a list of records\n  icon: text\n  label: text or a number\nn: text or a number\n");
    // an icon named by the data is checked when the data arrives
    let src = "for f in $fs\n  chip f.label icon=f.icon\n";
    match prepare(src, &json(r#"{"fs":[{"label":"x","icon":"snow"},{"label":"y","icon":"igloo"}]}"#).unwrap(), &Value::Null) {
        Err(Problem::Data(es)) => assert!(es[0].starts_with("data: no icon `igloo` (for chip@2#1): there are"), "{es:?}"),
        other => panic!("{:?}", other.err()),
    }
}

#[test]
fn buttons_that_send_a_message() {
    // the message is a text like any other: data and state in it are part of the form
    let src = "state i = 0\ncolumn\n  button \"Refresh\" on_click: send \"refresh the usage numbers\"\n  button \"Open\" selected=(i == 0) on_click: send \"open listing {$homes[i].id}\"\n";
    assert_eq!(shape(src), "homes: a list of records\n  id: text or a number\n");
    let r = prepare(src, &json(r#"{"homes":[{"id":"x1"}]}"#).unwrap(), &Value::Null).unwrap();
    let v = r.tree.to_value().to_json();
    assert!(v.contains(r#""send":"refresh the usage numbers""#) && v.contains(r#""send":"open listing x1""#) && !v.contains(r#""set""#), "{v}");
    // syntax
    assert_eq!(first_error("button \"Go\" on_click: send\n"), "1:27 a message is expected after `send`, as in `send \"refresh the numbers\"`, but the line ends");
    assert_eq!(first_error("button \"Go\"\n"), "1:1 a button needs `on_click:` and what it does: `set <state> = <value>`, `send \"<message>\"`, `run <action>` or `expand`");
    // a click may also set a state, but only a declared one
    assert!(first_error("button \"Go\" on_click: set a = 1 send \"x\"\n").starts_with("1:27 no state `a`"));
    assert!(first_error("button \"Go\" on_click: send [1]\n").contains("1:28"), "{}", first_error("button \"Go\" on_click: send [1]\n"));
    // a state used only inside a message counts as used
    assert!(errors("state n = 1\nbutton \"Go\" on_click: send \"take {n}\"\n").is_empty());
    // a message that comes out empty is a data problem
    match prepare("button \"Go\" on_click: send $m\n", &json(r#"{"m":"  "}"#).unwrap(), &Value::Null) {
        Err(Problem::Data(es)) => assert_eq!(es, vec!["data: button@1 would send an empty message".to_string()]),
        other => panic!("{:?}", other.err()),
    }
}

#[test]
fn strike_is_a_text_word() {
    let ok = "for t in $todo\n  text t.name strike if t.done\n";
    assert!(errors(ok).is_empty(), "{:?}", errors(ok));
    let ir = glisk::ir::widget(&glisk::compile(ok).unwrap()).to_json();
    assert!(ir.contains("line-through"), "{ir}");
    assert!(first_error("chip \"a\" strike\n").contains("does not apply here"));
    assert!(first_error("text \"a\" strike text-decoration=\"underline\"\n").contains("drop one"));
}

#[test]
fn wrap_keeps_to_n_lines() {
    let ok = "state n = 2\ntext $t white-space=\"normal\" max-lines=2\ntext $t white-space=(\"normal\" if n > 0 else \"nowrap\") max-lines=(n + 1)\n";
    assert!(errors(ok).is_empty(), "{:?}", errors(ok));
    assert!(first_error("row flex-wrap=\"wrap\" max-lines=2\n  text \"a\"\n").contains("a text's"));
    assert!(first_error("text \"a\" white-space=\"normal\" max-lines=\"x\"\n").contains("number"));
    // cut to its lines at the width, the last ending in "…"; its box that many lines tall
    let data = json(r#"{"t":"frost tonight on the north beds so cover the seedlings before dark and check the lids"}"#).unwrap();
    let r = glisk::prepare_env("text $t white-space=\"normal\" max-lines=2\n", &data, &Value::Null, glisk::bind::Env { width: Some(200.0), ..Default::default() }).unwrap();
    let v = r.tree.to_value().to_json();
    assert!(v.contains(r#""lines":2"#) && v.contains("…") && v.matches("\\n").count() == 1, "{v}");
}

#[test]
fn canvas_in_a_row() {
    // a canvas in a list's row: as tall as the row, 12 px a unit (`fill`: the room left)
    let data = json(r#"{"xs":[{"n":"a","v":3}]}"#).unwrap();
    let src = "list x in $xs\n  row gap=6\n    canvas 4 1\n      circle 0.5 0.5 0.3\n    text x.n\n    canvas 10 1 fill\n      rect 0 0.2 x.v 0.6\n";
    assert!(glisk::compile(src).is_ok());
    let r = glisk::prepare_env(src, &data, &Value::Null, glisk::bind::Env { width: Some(300.0), ..Default::default() }).unwrap();
    let v = r.tree.to_value().to_json();
    assert!(v.contains(r#""pw":48"#) && v.contains(r#""row":true"#), "{v}");
    let ir = glisk::ir::widget(&glisk::compile(src).unwrap()).to_json();
    assert!(ir.contains(r#""row":true"#), "{ir}");
    assert!(first_error("list x in $xs\n  canvas 4 1 pan\n    circle 1 1 1\n").contains("pans in a list's row"));
    assert!(first_error("state p = 0\nlist x in $xs\n  canvas 4 1\n    circle 1 1 1 on_click: set p = 1\n").contains("shape's click in a list's row"));
}

#[test]
fn canvas_behind_rows() {
    // `canvas width W rows` under a list: drawn behind its rows, `y` in rows, outside the row scope
    let data = json(r#"{"xs":[{"s":1},{"s":3}],"deps":[{"a":0,"b":1}]}"#).unwrap();
    let src = "list x, i in $xs\n  text \"{i}\"\n  canvas 10 layer=\"behind\" margin-left=20\n    for d in $deps\n      line 1 d.a + 0.5 4 d.b + 0.5\n";
    let r = glisk::prepare_env(src, &data, &Value::Null, glisk::bind::Env { width: Some(300.0), ..Default::default() }).unwrap();
    let v = r.tree.to_value().to_json();
    assert!(v.contains(r#""behind":[{"#) && v.contains(r#""pw":"#), "{v}");
    let page = glisk::html::page(&r.tree, &r.checked, &data, &Value::Null, false);
    assert_eq!(page.matches("class=\"bh\"").count(), 2, "one band a row");
    assert!(first_error("list x in $xs\n  text x\n  canvas 10 layer=\"behind\"\n    line 1 x 2 x\n").contains("x"));
    assert!(first_error("canvas 10 layer=\"behind\"\n  line 1 1 2 2\n").contains("right under the `list` line"));
    assert!(first_error("list x in $xs\n  text x\n  canvas 10 3 layer=\"behind\"\n    line 1 1 2 2\n").contains("drop `height`"));
}

#[test]
fn md_reads_inline_marks() {
    // `md`: runs with marks, the text their letters; a link's click has `link`
    let data = json(r#"{"l":"Cover **the beds**, see [guide](https://example.org)"}"#).unwrap();
    let r = glisk::prepare("state url = \"\"\ntext $l md on_click: set url = ev.url\n", &data, &Value::Null).unwrap();
    let v = r.tree.to_value().to_json();
    assert!(v.contains(r#""text":"Cover the beds, see guide""#), "{v}");
    assert!(v.contains(r#""b":true"#) && v.contains(r#""link":"https://example.org""#) && v.contains(r#""value":"https://example.org""#), "{v}");
    assert!(first_error("state u = \"\"\ntext \"a\" on_click: set u = \"x\"\n").contains("mark it `md`"));
    // in a list's row too: the list's click finds the link under the press (rowButtonAt)
    assert!(errors("state u = \"\"\nlist x in $xs\n  text x md on_click: set u = ev.url\n").is_empty());
    assert!(first_error("text \"a\" md on_click: set u = linx\n").contains("linx") || first_error("text \"a\" md on_click: set u = linx\n").contains("u"));
    // a bold run is measured bold: wider than the same letters plain
    let w = |src: &str| glisk::layout::layout(&prepare(src, &json("{}").unwrap(), &Value::Null).unwrap().tree, 600.0, 200.0).boxes.iter().find(|b| b.id == "text@1").unwrap().w;
    assert!(w("text \"**frost tonight on the beds**\" md\n") > w("text \"frost tonight on the beds\"\n"));
}

#[test]
fn else_if_chains() {
    let src = "if $a\n  text \"a\"\nelse if $b\n  text \"b\"\nelse if $c\n  text \"c\"\nelse\n  text \"d\"\n";
    assert!(compile(src).is_ok());
    for (bad, why) in [
        ("if $a\n  text \"a\"\nelse\n  text \"b\"\nelse if $c\n  text \"c\"\n", "`else` must follow an `if`"),
        ("text \"x\"\nelse if $c\n  text \"c\"\n", "`else` must follow an `if`"),
        ("if $a\n  text \"a\"\nelse now\n  text \"b\"\n", "or is `else if <condition>`"),
    ] {
        let e = compile(bad).err().unwrap_or_else(|| panic!("{bad} compiled"));
        assert!(format!("{e:?}").contains(why), "{bad}: {e:?}");
    }
    // a list either way, in a `let`
    assert!(compile("let rows = reverse($a) if $d else $a\nlist r in rows\n  text r.name\n").is_ok());
}

#[test]
fn when_watches_a_condition() {
    for (bad, why) in [
        ("state n = 0\nwhen n > 2\n", "`when` needs what it does"),
        ("state n = 0\nfor x in $a\n  when n > 2 set n = 0\n", "a `when` goes outside `for` and `list`"),
    ] {
        let e = compile(bad).err().unwrap_or_else(|| panic!("{bad} compiled"));
        assert!(format!("{e:?}").contains(why), "{bad}: {e:?}");
    }
    assert!(compile("state n = 0\nstate m = 0\nwhen n > 2 set m = m + 1\ntext \"{m}\"\n").is_ok());
}

#[test]
fn image_zoom_is_a_number_state() {
    for (bad, why) in [
        ("state z = \"a\"\nimage \"x.png\" pan zoom=z on_view: set z = ev.zoom\n", "`zoom=` keeps a number state"),
        ("image \"x.png\" pan zoom=q on_view: set q = ev.zoom\n", "no state `q`"),
        ("state z = 0\nimage \"x.png\" zoom=z on_view: set z = ev.zoom\n", "go with `pan`"),
    ] {
        let e = compile(bad).err().unwrap_or_else(|| panic!("{bad} compiled"));
        assert!(format!("{e:?}").contains(why), "{bad}: {e:?}");
    }
    assert!(compile("state z = 0\nimage $p pan pixels 300 200 zoom=z on_view: set z = ev.zoom\n").is_ok());
}

#[test]
fn image_pans() {
    // `pan` on an image: as wide as its place, 240 tall unless given; not in a list's row
    let data = json(r#"{"p":"beds.png","ps":["a.png"]}"#).unwrap();
    let l = glisk::layout::layout(&prepare("image $p pan\n", &data, &Value::Null).unwrap().tree, 300.0, 400.0);
    assert!(l.boxes.iter().any(|b| b.id == "image@1" && b.w == 300.0 && b.h == 240.0), "{}", glisk::layout::tree_text(&l));
    assert!(first_error("list p in $ps\n  image p pan\n").contains("a drag there scrolls the list"));
    let ir = glisk::ir::widget(&glisk::compile("image $p pan\n").unwrap()).to_json();
    assert!(ir.contains(r#""pan":true"#), "{ir}");
}

#[test]
fn hover_follows_the_pointer() {
    // `at` in a hover: {x, y} where the pointer is, several number states set
    assert!(glisk::compile("state px = 0\nstate py = 0\ncanvas 100 60 on_point: set px = (ev.x if ev.over else 0), py = (ev.y if ev.over else 0)\n  circle px py 3\n").is_ok());
    assert!(glisk::compile("state lean = 0\nrow on_point: set lean = (ev.x if ev.over else 0)\n  text \"{lean}\"\n").is_ok());
    assert!(first_error("state px = \"\"\nrow on_point: set px = (ev.z if ev.over else \"\")\n  text \"a\"\n").contains("`ev.z`"));
    assert!(first_error("state px = 0\nstate py = 0\nrow on_hover: set px = (1 if ev.over else 0), py = (2 if ev.over else 0)\n  text \"a\"\n").contains("unless it follows the pointer"));
    assert!(first_error("state px = 0\nlist x in $xs on_point: set px = (ev.x if ev.over else 0)\n  text x\n").contains("a list has no `on_point`"));
    assert!(first_error("state px = 0\ntext \"a\" on_point: set px = (ev.x if ev.over else 0)\n").contains("a text has no `on_point`"));
    let ir = glisk::ir::widget(&glisk::compile("state px = 0\nrow on_point: set px = (ev.x if ev.over else 0)\n  text \"a\"\n").unwrap()).to_json();
    assert!(ir.contains(r#""hover":["px",["field",["name","at"],"x"]]"#), "{ir}");
    let r = glisk::prepare("state px = 0\nrow on_point: set px = (ev.x if ev.over else 0)\n  text \"a\"\n", &json("{}").unwrap(), &Value::Null).unwrap();
    assert!(r.tree.to_value().to_json().contains(r#""point":["px"]"#));
}

#[test]
fn at_a_time_is_checked() {
    let ok = "state n = 0\nstate t0 = 0\nat t0 + 30 set n = n + 1, t0 = now\nif n > 0\n  at t0 + 5 send \"done\"\ntext \"{n}\"\n";
    assert!(errors(ok).is_empty(), "{:?}", errors(ok));
    let r = glisk::prepare_env(ok, &json("{}").unwrap(), &Value::Null, glisk::bind::Env { now: Some(100.0), ..Default::default() }).unwrap();
    let v = r.tree.to_value().to_json();
    assert!(v.contains(r#""timers":[{"at":30,"set":"#) && v.contains(r#""value":100"#), "{v}");
    assert!(first_error("state n = 0\nfor x in $xs\n  at x.t set n = 1\n").contains("outside `for`"));
    assert!(first_error("state n = 0\nat \"later\" set n = 1\n").contains("number"));
    assert!(first_error("at 30\n").contains("needs what it does"));
}

#[test]
fn drag_in_a_list_inside_for() {
    // a board: each column a list of its cards, rows dragged between them carrying a record
    let ok = "state col = {}\nstate pick = \"\"\nrow\n  for k in $columns\n    list c in filter($cards, (col[it.id] ?? it.col) == k.id) drag={id: c.id, from: k.id} height=100 selected=(pick == c.id)\n      on_click: set pick = c.id\n      on_drop: set col[ev.item.id] = k.id\n      text c.title\n";
    assert!(errors(ok).is_empty(), "{:?}", errors(ok));
    // `drag`/`drop` among the list's other words; `dragged` typed as the drag value
    assert!(errors("state n = 0\nlist c in $cards drag=c.n height=100 on_drop: set n = ev.item + 1\n  text c.t\n").is_empty());
    assert!(first_error("state n = 0\nlist c in $cards drag=c.n on_drop: set n = c.n\n  text c.t\n").contains("`ev.item`"));
    assert!(first_error("state n = 0\nlist c in $cards drag=c.n height=9 drag=c.n\n  text c.t\n").contains("twice"));
}

#[test]
fn layouts_fit_as_drawn() {
    let data = json("{}").unwrap();
    let boxes = |src: &str, w: f64| {
        let l = glisk::layout::layout(&prepare(src, &data, &Value::Null).unwrap().tree, w, 400.0);
        l.boxes.iter().map(|b| (b.id.clone(), b.w)).collect::<std::collections::HashMap<_, _>>()
    };
    // a row or column with no alignment spans its column (gpui and the page stretch it), so a
    // part of the width inside is of the column's
    let b = boxes("column
  bar 0.5
  row flex-direction=\"column\"\n    text \"Frost tonight\" width=\"50%\"\n", 300.0);
    assert_eq!((b["row@3"], b["text@4"]), (300.0, 150.0), "{b:?}");
    let b = boxes("column align-items=\"start\"\n  bar 0.5\n  row\n    text \"Frost\"\n", 300.0);
    assert!(b["row@3"] < 100.0, "{b:?}");
    // clipped texts beside `fill` spacers shrink to their row (spacers first), not past its edge
    let src = "column\n  row gap=0\n    text \"\" fill\n    text \"src/garden/frost_watch.rs and more\" mono small clip\n    text \"beds/north/notes_on_the_cold.md here\" mono small clip\n    text \"\" fill\n";
    let l = glisk::layout::layout(&prepare(src, &data, &Value::Null).unwrap().tree, 325.0, 400.0);
    assert!(l.issues.is_empty(), "{:?}", l.issues);
    // a row that scrolls sideways spans its column and keeps its children's widths: past its edge
    // is scrolled to, not reported
    let src = "column\n  row overflow-x=\"auto\" gap=10\n    column width=200\n      text \"To sow\"\n    column width=200\n      text \"Growing\"\n    column width=200\n      text \"Done\"\n";
    let l = glisk::layout::layout(&prepare(src, &data, &Value::Null).unwrap().tree, 300.0, 400.0);
    assert!(l.issues.is_empty(), "{:?}", l.issues);
    assert!(l.boxes.iter().any(|b| b.id == "row@2" && b.w == 300.0) && l.boxes.iter().filter(|b| b.id.starts_with("column@") && b.w == 200.0).count() == 3, "{}", glisk::layout::tree_text(&l));
    assert!(first_error("row overflow-x=\"auto\" flex-wrap=\"wrap\"\n  text \"a\"\n").contains("does not scroll"));
    // a list without `height` takes the room left in its column: what comes after it fits
    let src = "state q = \"\"\ncolumn gap=6\n  text \"Notes\"\n  list m in $msgs\n    text m\n  input \"Add\" value=q on_input: set q = ev.value\n";
    let msgs = json(&format!(r#"{{"msgs":[{}]}}"#, (0..40).map(|i| format!("\"note {i}\"")).collect::<Vec<_>>().join(","))).unwrap();
    let l = glisk::layout::layout(&prepare(src, &msgs, &Value::Null).unwrap().tree, 600.0, 700.0);
    assert!(l.issues.is_empty() && l.height <= 700.0, "{:?} {}", l.issues, glisk::layout::tree_text(&l));
    // chips give way with "…" in a short row (a branch name never pushes the date out), down to
    // "…"; `flex-shrink=0` keeps one whole
    let chips = "row gap=4\n  chip \"feature/frost-alarm-for-the-north-beds\"\n  chip \"v1.2\" flex-shrink=0\n  text \"Cover the beds\" clip fill\n  text \"10 months\" muted small\n";
    let l = glisk::layout::layout(&prepare(chips, &data, &Value::Null).unwrap().tree, 260.0, 400.0);
    // (the `fill` text gives way first, down to nothing: reported as squeezed, not as cut)
    assert!(l.issues.iter().all(|i| i.contains("squeezed")), "{:?}", l.issues);
    let w = |id: &str| l.boxes.iter().find(|b| b.id == id).map_or(0.0, |b| b.w);
    assert!(w("chip@2") < 200.0 && w("chip@2") >= 22.0 && w("chip@3") > 30.0, "{}", glisk::layout::tree_text(&l));
    // a list's row of wrapped text is as tall as the lines it was split into (a split text is
    // measured as it was whole: no line wraps again)
    let words = ["frost", "bed", "cover", "the", "north", "seedlings", "water", "mint", "before", "dark", "lids", "cold"];
    let msgs: Vec<String> = (0..40).map(|i| (0..(3 + i * 7 % 50)).map(|j| words[(i * 5 + j * 3) % words.len()]).collect::<Vec<_>>().join(" ")).collect();
    let data = json(&format!(r#"{{"msgs":[{}]}}"#, msgs.iter().map(|m| format!("\"{m}\"")).collect::<Vec<_>>().join(","))).unwrap();
    for w in [240.0, 336.0, 500.0] {
        let r = glisk::prepare_env("list m in $msgs\n  text m white-space=\"normal\"\n", &data, &Value::Null, glisk::bind::Env { width: Some(w), ..Default::default() }).unwrap();
        let v = r.tree.to_value();
        let list = |v: Option<&Value>| match v {
            Some(Value::List(l)) => l.clone(),
            _ => Vec::new(),
        };
        let items = list(v.get("kids"));
        assert!(!items.is_empty());
        for item in &items {
            let kids = list(item.get("kids"));
            let text = kids[0].get("text").and_then(|t| t.str()).unwrap_or("");
            let h = item.get("h").and_then(|h| h.num()).unwrap_or(0.0);
            assert_eq!(h, (text.split('\n').count() * 18) as f64, "at {w}: {text:?}");
        }
    }
    // a text's width: never under what Herdr draws (measured), and close to it
    for (s, drawn) in [("Frost tonight: 3 beds at risk, 12 plants uncovered", 286.0), ("THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG", 322.0), ("Mmm, Wow: MWMW mwmw WWW mmm", 244.0), ("illicit little lilies fill it all, if I tilt", 171.0), ("1234567890 0987654321 2026-11-29", 224.0)] {
        let b = boxes(&format!("column align-items=\"start\"\n  text \"{s}\"\n"), 900.0);
        let w = b["text@2"];
        assert!(w >= drawn && w <= drawn * 1.12, "{s}: {w} for {drawn} drawn");
    }
}

#[test]
fn fill_warn_and_dot() {
    // `fill` takes what the row leaves, so the last text sits at the right edge at any width
    let src = "row gap=8\n  dot warn hollow if $idle\n  text $name fill\n  text $state small\n";
    let data = json(r#"{"idle":true,"name":"a name much too long for a narrow pane","state":"needs you"}"#).unwrap();
    let r = prepare(src, &data, &Value::Null).unwrap();
    let v = r.tree.to_value().to_json();
    assert!(v.contains(r#"{"css":{"color":"warn"},"hollow":true,"id":"dot@2","k":"dot"}"#), "{v}");
    for w in [240.0, 600.0] {
        let l = glisk::layout::layout(&r.tree, w, 100.0);
        assert!(l.issues.is_empty(), "{:?}", l.issues); // a filling text is cut, not reported
        let last = l.boxes.last().unwrap();
        assert_eq!((last.x + last.w).round(), w, "{}", glisk::layout::tree_text(&l));
    }
    // where each word may go
    assert!(first_error("text \"a\" hollow\n").starts_with("1:10 `hollow` does not apply here: `text` takes width=, strong"));
    assert!(first_error("dot fill\n").starts_with("1:5 `fill` does not apply here: `dot` takes strong"));
    assert!(errors("column fill\n  row fill\n    text \"x\" warn fill\n").is_empty());
    assert!(first_error("dot $x\n").starts_with("1:5 a property is expected"));
}

#[test]
fn commands_split_without_a_shell() {
    use glisk::library::{show_command, split_command};
    let w = |s: &str| split_command(s).unwrap();
    assert_eq!(w("cat ~/.local/state/x.json"), ["cat", "~/.local/state/x.json"]);
    assert_eq!(w(r#"hc get "my term" --json"#), ["hc", "get", "my term", "--json"]);
    assert_eq!(w(r#"jq '.a | .b' f\ g.json"#), ["jq", ".a | .b", "f g.json"]);
    assert_eq!(w("echo ''"), ["echo", ""]);
    // what a shell would do is refused, never passed on as text
    for bad in ["a | b", "a && b", "a; b", "a > f", "a < f", "a $(b)", "a `b`", "a $HOME", "ls *.json", "a ?", r#"echo "$x""#, "a &", "", "   ", "'open", r#""open"#] {
        assert!(split_command(bad).is_err(), "{bad:?} was accepted: {:?}", split_command(bad));
    }
    // shown and split again, the words come back the same
    for words in [vec!["sh", "-c", "sleep 1 & wait"], vec!["a", "it's", "", "$x", "b\\c", "*"]] {
        let words: Vec<String> = words.into_iter().map(String::from).collect();
        assert_eq!(split_command(&show_command(&words)).unwrap(), words, "{}", show_command(&words));
    }
}

#[test]
fn packages_are_read_strictly() {
    use glisk::library::{Package, Source};
    let p = |s: &str| Package::from_value(&json(s).unwrap());
    assert_eq!(p(r#"{"host":"agents"}"#).unwrap().source, Some(Source::Host("agents".into())));
    let named = p(r#"{"every":5,"run":{"a":["hc","ls","--json"]},"actions":{}}"#).unwrap();
    assert_eq!(named.every, Some(5.0));
    assert_eq!(named.source, Some(Source::Named(vec![("a".into(), glisk::library::Command::json(vec!["hc".into(), "ls".into(), "--json".into()]))])));
    assert_eq!(p(r#"{"run":["cat","f"],"every":60}"#).unwrap().to_value().to_json(), r#"{"every":60,"run":["cat","f"]}"#);
    for (bad, why) in [
        (r#"{"host":"weather"}"#, "no host source `weather`"),
        (r#"{"host":"agents","run":["a"]}"#, "not both"),
        (r#"{"run":"cat f"}"#, "a list of words"),
        (r#"{"run":[]}"#, "a list of words"),
        (r#"{"run":["cat",1]}"#, "every word is a text"),
        (r#"{"run":["cat"],"every":0}"#, "at least 0.25"),
        (r#"{}"#, "needs `host`, `run` or `actions`"),
        (r#"{"every":5,"actions":{"a":{"run":["x"]}}}"#, "`every` goes with `run`"),
        (r#"{"actions":{"refresh":{"run":["x"]}}}"#, "built in"),
        (r#"{"actions":{"Stop":{"run":["x"]}}}"#, "lower case"),
        (r#"{"actions":{"stop":{"run":"x"}}}"#, "a list of words"),
        (r#"{"actions":{"stop":{"run":["x"],"data":1}}}"#, "true or false"),
    ] {
        let e = p(bad).unwrap_err();
        assert!(e.contains(why), "{bad}: {e}");
    }
}

#[test]
fn when_says_a_time_from_now() {
    use glisk::bind::when;
    let now = Some(1_000_000.0);
    assert_eq!(when(1_000_000.0 + 2.0 * 3600.0 + 5.0 * 60.0, now), "in 2 h 5 min");
    assert_eq!(when(1_000_000.0 - 12.0 * 60.0, now), "12 min ago");
    assert_eq!(when(1_000_000.0 + 4.0 * 86400.0 + 3600.0 * 4.0 + 59.0, now), "in 4 d 4 h");
    assert_eq!(when(1_000_000.0 + 30.0, now), "now");
    assert_eq!(when(1_000_000_000.0 * 1000.0 + 3_600_000.0, Some(1_000_000_000.0)), "in 1 h"); // milliseconds
    assert_eq!(when(1_795_821_000.0, None), "2026-11-27 23:10 UTC");
    // a number is needed, and it gives text
    assert_eq!(shape("text \"resets {when($t)}\"\n"), "t: a number\n");
    assert!(first_error("text when($t, 1)\n").contains("`when` is written when(unix time)"));
    let r = glisk::prepare_at("text \"resets {when($t)}\"\n", &json(r#"{"t":7200}"#).unwrap(), &Value::Null, Some(0.0)).unwrap();
    assert!(r.tree.to_value().to_json().contains("resets in 2 h"));
}

#[test]
fn buttons_that_run_an_action() {
    use glisk::library::{Act, Package};
    let src = "state i = 0\ncolumn\n  button \"Refresh\" on_click: run refresh\n  for a in $jobs\n    button \"Stop\" selected=(i == 0) on_click: run stop a.id, \"now\"\n";
    // a run's values go as they are (a record as its JSON), so any value fits
    assert_eq!(shape(src), "jobs: a list of records\n  id: anything\n");
    let r = prepare(src, &json(r#"{"jobs":[{"id":"t12"}]}"#).unwrap(), &Value::Null).unwrap();
    let v = r.tree.to_value().to_json();
    assert!(v.contains(r#""run":{"action":"refresh","args":[]}"#) && v.contains(r#""run":{"action":"stop","args":["t12","now"]},"selected":true"#), "{v}");
    let mut used = Vec::new();
    glisk::syntax::actions(&compile(src).unwrap().widget.root, &mut used);
    assert_eq!(used.iter().map(|u| (u.0.as_str(), u.1.line, u.1.col, u.2)).collect::<Vec<_>>(), [("refresh", 3, 34), ("stop", 5, 51)].map(|(a, l, c)| (a, l, c, if a == "stop" { 2 } else { 0 })));
    // syntax and checks
    assert!(first_error("button \"R\" on_click: run\n").starts_with("1:25 an action's name is expected after `run`"));
    assert!(first_error("button \"R\" on_click: run refresh 1\n").starts_with("1:26 `refresh` takes no values"));
    assert!(first_error("button \"R\" on_click: run stop $a,\n").starts_with("1:34 a value is expected"));
    assert!(first_error("button \"R\" on_click: run stop send \"x\"\n").starts_with("1:31 a click sends or runs one thing"));
    // the package keeps what a button runs
    let p = Package::from_value(&json(r#"{"actions":{"stop":{"run":["queue","cancel"]},"list":{"run":["ls"],"data":true}}}"#).unwrap()).unwrap();
    assert_eq!(p.source, None);
    assert_eq!(p.action("stop"), Some(&Act::plain(vec!["queue".into(), "cancel".into()])));
    assert!(p.action("list").unwrap().data);
    assert_eq!(p.to_value().to_json(), r#"{"actions":{"list":{"data":true,"run":["ls"]},"stop":{"run":["queue","cancel"]}}}"#);
}

#[test]
fn a_window_that_is_over_shows_empty() {
    use glisk::bind::past;
    assert!(past(99.0, Some(100.0)) && !past(100.0, Some(100.0)) && !past(101.0, Some(100.0)));
    assert!(past(199_000_000_000.0, Some(200_000_000.0)) && !past(201_000_000_000.0, Some(200_000_000.0))); // milliseconds
    assert!(!past(0.0, None)); // no clock: nothing is known to be over
    assert_eq!(shape("text \"over\" if past($t) else \"open\"\n"), "t: a number\n");
    assert!(first_error("text past($t, 2)\n").contains("`past` is written past(unix time)"));
    // the two usage widgets, before and after the five-hour window's reset
    let data = json(r#"{"five_hour":{"resets_at":1000000,"used_percentage":63},"seven_day":{"resets_at":2000000,"used_percentage":18}}"#).unwrap();
    for name in ["usage-limits", "usage-numbers"] {
        let src = std::fs::read_to_string(format!("../../library/{name}.glisk")).unwrap();
        let tree = |now: f64| glisk::prepare_at(&src, &data, &Value::Null, Some(now)).unwrap().tree.to_value().to_json();
        let open = tree(1_000_000.0 - 3600.0);
        assert!(open.contains("63%") && open.contains("resets in 1 h") && !open.contains("new window"), "{name}: {open}");
        let over = tree(1_000_000.0 + 7.0 * 3600.0);
        assert!(over.contains(r#""text":"0%""#) && over.contains("new window on next use") && !over.contains("ago"), "{name}: {over}");
        assert!(over.contains("resets in") && over.contains("18%"), "{name}: the weekly window is still open: {over}");
        let week = tree(2_000_000.0 + 60.0);
        assert!(week.contains("new week started") && !week.contains("18%"), "{name}: {week}");
        if name == "usage-limits" {
            assert!(over.contains(r#""k":"bar","max":100,"value":0"#), "{name}: {over}");
        }
    }
}

#[test]
fn parameters_fill_words_and_never_become_options() {
    use glisk::library::{fill_word, Package};
    let vals: std::collections::BTreeMap<String, String> = [("dir", "/r"), ("base", "main"), ("bad", "--upload-pack=x"), ("branch", "fix")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    assert_eq!(fill_word("{dir}", &vals).unwrap(), "/r");
    assert_eq!(fill_word("origin/{base}..{branch}", &vals).unwrap(), "origin/main..fix");
    assert_eq!(fill_word("@{{u}}", &vals).unwrap(), "@{u}");
    assert_eq!(fill_word("--head={branch}", &vals).unwrap(), "--head=fix"); // an option the package itself wrote
    // a value may not turn a word into an option, whole or at the start
    assert!(fill_word("{bad}", &vals).unwrap_err().contains("may not become an option"));
    assert!(fill_word("{bad}..x", &vals).unwrap_err().contains("may not become an option"));
    assert!(fill_word("{nope}", &vals).unwrap_err().contains("no value for the parameter `nope`"));
    // reading a package: every {name} is declared, values are checked
    let p = |s: &str| Package::from_value(&json(s).unwrap());
    let ok = p(r#"{"params":{"dir":"the repository folder","base":{"about":"compared with","default":"main"}},"run":{"run":["git","log","{base}"],"cwd":"{dir}","read":"lines"}}"#).unwrap();
    assert_eq!(ok.values(&[("dir".into(), "/r".into())]).unwrap().get("base").unwrap(), "main");
    assert!(ok.values(&[]).unwrap_err().contains("the parameter `dir` is needed (the repository folder)"));
    assert!(ok.values(&[("dir".into(), "/r".into()), ("x".into(), "1".into())]).unwrap_err().contains("no parameter `x`: it takes base, dir"));
    assert_eq!(Package::from_value(&ok.to_value()).unwrap(), ok);
    for (bad, why) in [
        (r#"{"run":["git","{dri}"],"params":{"dir":"d"}}"#, "run: no parameter `dri`: it declares dir"),
        (r#"{"run":["git","@{u}"]}"#, "no parameter `u`: it declares none"),
        (r#"{"run":["git","{"]}"#, "a `{` starts a parameter"),
        (r#"{"run":["git","}"]}"#, "a lone `}`"),
        (r#"{"run":{"run":["x"],"cwd":"{d}"}}"#, "no parameter `d`"),
        (r#"{"params":{"dir":""},"run":["x"]}"#, "say what it is"),
        (r#"{"params":{"Dir":"d"},"run":["x"]}"#, "lower case"),
        (r#"{"params":{"log":"d"},"run":{"log":["x"]}}"#, "a command and a parameter both give `log`"),
    ] {
        let e = p(bad).unwrap_err();
        assert!(e.contains(why), "{bad}: {e}");
    }
}

#[test]
fn command_output_is_read_as_declared() {
    use glisk::library::{Command, Read};
    let c = |read: Read| Command { run: vec!["x".into()], read, cwd: None, or: None, stdin: None };
    assert_eq!(c(Read::Text).read_output(b"a\nb\n").unwrap(), Value::s("a\nb"));
    assert_eq!(c(Read::Lines).read_output(b"+a\n-b\r\n\n").unwrap().to_json(), r#"["+a","-b",""]"#);
    assert_eq!(c(Read::Lines).read_output(b"").unwrap().to_json(), "[]");
    // the last column takes the rest of the line, tabs and all
    let cols = c(Read::Columns(vec![("hash".into(), false), ("time".into(), true), ("subject".into(), false)]));
    assert_eq!(cols.read_output(b"0123456\t1700000000\tFix\tthe tab\n").unwrap().to_json(), r#"[{"hash":"0123456","subject":"Fix\tthe tab","time":1700000000}]"#);
    // a short hash of digits stays text; a number column that is not one is an error
    assert_eq!(cols.read_output(b"0123456\t5\tx\n").unwrap().to_json(), r#"[{"hash":"0123456","subject":"x","time":5}]"#);
    assert_eq!(cols.read_output(b"abc\n").unwrap_err(), "`x` line 1: column `time` is not a number: \"\"");
}

#[test]
fn plans_and_builds_for_a_host() {
    use glisk::library::{Outcome, Output, Package};
    let p = Package::from_value(&json(r#"{"params":{"dir":"d","branch":"b"},
        "run":{"commits":{"run":["git","log","--format=%h%x09%s","{branch}"],"cwd":"{dir}","read":"columns","columns":["hash","subject"]},
               "diff":{"run":["git","show","{branch}"],"cwd":"{dir}","read":"lines"}},
        "actions":{"show":{"run":["git","show"],"cwd":"{dir}","read":"lines","into":"diff"},
                   "create":{"steps":[["git","push","origin","{branch}"],{"run":["gh","pr","create","--head","{branch}"],"cwd":"{dir}","read":"text"}],"answer":true},
                   "later":{"answer":true}}}"#).unwrap()).unwrap();
    let vals = p.values(&[("dir".into(), "/r".into()), ("branch".into(), "fix".into())]).unwrap();
    let plan = p.plan_source(&vals).unwrap();
    let shown: Vec<String> = plan.iter().map(|(k, c)| glisk::library::planned_value(k.as_deref(), c).to_json()).collect();
    assert_eq!(shown, [r#"{"argv":["git","log","--format=%h%x09%s","fix"],"cwd":"/r","key":"commits"}"#, r#"{"argv":["git","show","fix"],"cwd":"/r","key":"diff"}"#]);
    let out = |code: i32, s: &str| Output { code, stdout: s.as_bytes().to_vec(), stderr: if code == 0 { String::new() } else { "fatal: bad revision\n".into() } };
    let d = p.build_source(&vals, &[out(0, "a1\tFix\n"), out(0, "+x\n")], None).unwrap();
    assert_eq!(d.to_json(), r#"{"branch":"fix","commits":[{"hash":"a1","subject":"Fix"}],"diff":["+x"],"dir":"/r"}"#);
    // a refresh keeps the part an action filled
    let prev = json(r#"{"diff":["-picked"]}"#).unwrap();
    assert!(p.build_source(&vals, &[out(0, "a1\tFix\n"), out(0, "+tip\n")], Some(&prev)).unwrap().to_json().contains(r#""diff":["-picked"]"#));
    assert_eq!(p.build_source(&vals, &[out(0, ""), out(128, "")], None).unwrap_err(), "`git show fix` failed (exit code 128): fatal: bad revision");
    // `or`: a source command's data when it fails, so the layout can say what is missing
    let q = Package::from_value(&json(r#"{"run":{"base":{"run":["git","rev-parse","--verify","x^{{commit}}"],"read":"text","or":""},"log":{"run":["git","log"],"read":"lines","or":[]}}}"#).unwrap()).unwrap();
    assert_eq!(q.plan_source(&Default::default()).unwrap()[0].1.run[3], "x^{commit}");
    assert_eq!(q.build_source(&Default::default(), &[out(128, ""), out(128, "")], None).unwrap().to_json(), r#"{"base":"","log":[]}"#);
    assert_eq!(Package::from_value(&q.to_value()).unwrap(), q);
    assert!(Package::from_value(&json(r#"{"actions":{"a":{"run":["x"],"or":[]}}}"#).unwrap()).unwrap_err().contains("`or` goes with the source's commands"));
    // JSON lines: one value per line, blank lines skipped, a bad line kept as an error with its number
    let j = Package::from_value(&json(r#"{"run":{"log":{"run":["cat","log"],"read":"jsonl"}}}"#).unwrap()).unwrap();
    assert_eq!(j.build_source(&Default::default(), &[out(0, "{\"level\":\"warn\",\"msg\":\"frost\"}\n\n[1,2]\n{oops\n\"tail\"")], None).unwrap().to_json(), r#"{"log":[{"level":"warn","msg":"frost"},[1,2],{"error":"a key in quotes is expected","line":4},"tail"]}"#);
    assert_eq!(Package::from_value(&j.to_value()).unwrap(), j);
    // records: each ends with a NUL (`git log -z`), so the last column keeps its lines and tabs
    let rc = Package::from_value(&json(r#"{"run":{"log":{"run":["git","log","-z"],"read":"records","columns":["hash","body"]}}}"#).unwrap()).unwrap();
    assert_eq!(rc.build_source(&Default::default(), &[out(0, "a1\tline one\n\tand two\n\0\nb2\t\0")], None).unwrap().to_json(), r#"{"log":[{"body":"line one\n\tand two","hash":"a1"},{"body":"","hash":"b2"}]}"#);
    assert_eq!(Package::from_value(&rc.to_value()).unwrap(), rc);
    // an action: the button's values go after the last step's words
    assert_eq!(p.plan_action("show", &["a1".into()], &vals).unwrap()[0].run, ["git", "show", "a1"]);
    assert!(p.plan_action("show", &["--output=/tmp/x".into()], &vals).unwrap_err().contains("may not become an option"));
    assert_eq!(p.build_action("show", &["a1".into()], &vals, &[out(0, "+a\n")]).unwrap(), Outcome::Into("diff".into(), json(r#"["+a"]"#).unwrap()));
    // steps stop at the first failure, which is reported with its command
    assert_eq!(p.build_action("create", &[], &vals, &[out(1, "")]).unwrap_err(), "`git push origin fix` failed (exit code 1): fatal: bad revision");
    assert_eq!(p.build_action("create", &[], &vals, &[out(0, ""), out(0, "https://example.org/pr/7\n")]).unwrap(), Outcome::Printed("https://example.org/pr/7".into()));
    // an answer that runs nothing
    assert!(p.plan_action("later", &[], &vals).unwrap().is_empty());
    assert_eq!(p.build_action("later", &[], &vals, &[]).unwrap(), Outcome::Printed(String::new()));
    assert_eq!(Package::from_value(&p.to_value()).unwrap(), p);
    for (bad, why) in [
        (r#"{"actions":{"a":{"run":["x"],"steps":[["y"]]}}}"#, "`run` or `steps`, not both"),
        (r#"{"actions":{"a":{}}}"#, "only an answer may run nothing"),
        (r#"{"actions":{"a":{"run":["x"],"data":true,"into":"d"}}}"#, "not both"),
        (r#"{"actions":{"a":{"answer":true,"into":"d"}}}"#, "it runs none"),
        (r#"{"actions":{"a":{"steps":[["x"],["y"]],"read":"text"}}}"#, "go in each step"),
        (r#"{"run":{"run":["x"],"read":"csv"}}"#, "json, jsonl, text, lines, columns, records, diff, diff-stat or paths"),
        (r#"{"run":{"run":["x"],"read":"columns"}}"#, "needs \"columns\""),
        (r#"{"run":{"run":["x"],"read":"columns","columns":["a b"]}}"#, "is not a name"),
    ] {
        let e = Package::from_value(&json(bad).unwrap()).unwrap_err();
        assert!(e.contains(why), "{bad}: {e}");
    }
}

#[test]
fn lists_scroll_and_their_rows_are_clicked() {
    let src = "state picked = 0\nlist c, i in $commits height=200 selected=(picked == i) on_click: set picked = i run show c.hash expand\n  row\n    text c.subject fill\n    text c.hash mono muted\n";
    assert_eq!(shape(src), "commits: a list of records\n  hash: text or a number\n  subject: text or a number\n");
    let data = json(r#"{"commits":[{"hash":"a1","subject":"Fix"},{"hash":"b2","subject":"Add"}]}"#).unwrap();
    let r = prepare(src, &data, &json(r#"{"picked":1}"#).unwrap()).unwrap();
    let v = r.tree.to_value().to_json();
    assert!(v.contains(r#""id":"list@2","k":"list","kids":[{"expand":true,"id":"item@2#0","k":"item","kids":[{"gap":8,"id":"row@3#0""#) && v.ends_with(r#""nav":["select","page"],"rowh":18}"#), "{v}");
    assert!(v.contains(r#""run":{"action":"show","args":["b2"]},"selected":true,"set":[{"state":"picked","value":1}]"#), "{v}");
    assert!(v.contains(r#""css":{"color":"muted","font-family":"mono","font-size":12}"#), "{v}");
    let mut used = Vec::new();
    glisk::syntax::actions(&compile(src).unwrap().widget.root, &mut used);
    assert_eq!(used[0].0, "show");
    // a row is one line, clicked as a whole
    // `as sel`: outside loops, with `selected`, and a name after it
    assert!(first_error("state c = \"\"\nfor g in $a\n  list r in g.items as sel selected=(c == r)\n    text r\n").contains("outside `for` and `list`"));
    assert!(first_error("list r in $a as sel\n  text r\nkey \"x\" send sel\n").contains("give the list `selected`"));
    assert!(first_error("list r in $a as\n  text r\n").contains("a name for the selected row's item"));
    assert!(first_error("state c = \"\"\nlist r in $a selected=(c == r)\n  text r\nkey \"x\" send sel\n").contains("sel"));
    // a button in a row is its own click; a toggle is not (its state is the widget's)
    assert!(first_error("state s = false\nlist c in $a\n  toggle s \"x\"\n").starts_with("3:3 a toggle in a list's row"));
    assert!(first_error("state m = {}\nlist c in $a on_move: set m = 1\n  text c\n").contains("is a map"));
    assert!(first_error("list c in $a\n").starts_with("1:1 `list` needs its row"));
    assert!(first_error("list c in 3\n  text c\n").starts_with("1:11 "), "{}", first_error("list c in 3\n  text c\n"));
    assert!(first_error("state s = 0\nbutton \"x\" on_click: run a set s = 1 run b\n").starts_with("2:38 a click sends or runs one thing"), "{}", first_error("state s = 0\nbutton \"x\" on_click: run a set s = 1 run b\n"));
    assert!(first_error("state s = 0\nbutton \"x\" on_click: set s = 1 set s = 2\n").starts_with("2:32 `set` is given twice"), "{}", first_error("state s = 0\nbutton \"x\" on_click: set s = 1 set s = 2\n"));
}

#[test]
fn full_screen_wrapped_text_and_how_a_text_starts() {
    let src = "column\n  if full\n    for l in $lines\n      text l mono good if starts(l, \"+\") bad if starts(l, \"-\")\n  else\n    text $body white-space=\"normal\"\n    button \"Open\" on_click: expand\n";
    let data = json(r#"{"lines":["+a","-b"," c"],"body":"one two\nthree"}"#).unwrap();
    let small = glisk::prepare(src, &data, &Value::Null).unwrap().tree.to_value().to_json();
    assert!(small.contains(r#""text":"one two\nthree","wrap":true"#) && small.contains(r#""expand":true,"id":"button@7","k":"button","label":"Open""#), "{small}");
    let full = glisk::prepare_env(src, &data, &Value::Null, glisk::bind::Env { now: None, full: true, width: None, height: None }).unwrap().tree.to_value().to_json();
    assert!(full.contains(r#"{"css":{"color":"good","font-family":"mono","font-size":12},"id":"text@4#0""#) && full.contains(r#"{"css":{"color":"bad","font-family":"mono","font-size":12},"id":"text@4#1""#) && full.contains(r#"{"css":{"font-family":"mono","font-size":12},"id":"text@4#2""#), "{full}");
    assert!(first_error("state full = false\ntext \"x\"\n").contains("`full` is given by the host"));
    assert!(first_error("text starts($a)\n").contains("`starts` is written starts(text, part)"));
    assert!(first_error("button \"x\"\n").contains("or `expand`"));
    assert!(first_error("button \"x\" on x = 1\n").contains("`on_click: …`"));
    // wrapped text takes lines in the terminal and in the layout
    let t = glisk::Terminal { color: false };
    use glisk::Target;
    let r = glisk::prepare("text $body white-space=\"normal\"\n", &json(r#"{"body":"aaa bbb ccc ddd"}"#).unwrap(), &Value::Null).unwrap();
    assert_eq!(t.render(&r.tree, 80.0, 100.0), "aaa bbb\nccc ddd\n");
    // a one-line text, button or chip keeps a value's line breaks on its one line
    let one = glisk::prepare("text $body\nchip $body\n", &json(r#"{"body":"two\nlines\r\nhere"}"#).unwrap(), &Value::Null).unwrap();
    assert_eq!(t.render(&one.tree, 200.0, 100.0), "two lines here\n(two lines here)\n");
    let l = glisk::layout::layout(&r.tree, 60.0, 100.0);
    assert!(l.issues.is_empty() && l.height >= 18.0 * 2.0, "{:?} {}", l.issues, l.height);
}

#[test]
fn a_unified_diff_is_read_into_files_and_rows() {
    let diff = "commit header line\n\ndiff --git a/src/a.rs b/src/a.rs\nindex 1..2 100644\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -10,3 +10,4 @@ fn main() {\n keep\n-old\n+new\n+more\n\\ No newline at end of file\ndiff --git a/new.txt b/new.txt\nnew file mode 100644\n--- /dev/null\n+++ b/new.txt\n@@ -0,0 +1 @@\n+x\ndiff --git a/old name.md b/new name.md\nsimilarity index 90%\nrename from old name.md\nrename to new name.md\ndiff --git a/gone b/gone\ndeleted file mode 100644\nBinary files a/gone and /dev/null differ\n";
    let v = glisk::diff::parse(diff);
    let files = v.get("files").unwrap().to_json();
    // in the file list's order: folders first, then files by name (as diff-js lists them)
    assert_eq!(files, r#"[{"added":2,"dir":"src/","end":8,"longest":4,"name":"a.rs","old_path":"","path":"src/a.rs","removed":1,"row":0,"split_end":7,"split_row":0,"status":"M","stop":0},{"added":0,"dir":"","end":11,"longest":0,"name":"gone","old_path":"","path":"gone","removed":0,"row":8,"split_end":10,"split_row":7,"status":"D","stop":2},{"added":0,"dir":"","end":13,"longest":0,"name":"new name.md","old_path":"old name.md","path":"new name.md","removed":0,"row":11,"split_end":12,"split_row":10,"status":"R","stop":3},{"added":1,"dir":"","end":17,"longest":1,"name":"new.txt","old_path":"","path":"new.txt","removed":0,"row":13,"split_end":16,"split_row":12,"status":"A","stop":4}]"#);
    let rows: Vec<String> = match v.get("rows").unwrap() {
        Value::List(r) => r.iter().map(|r| format!("{} {} {} {}", r.get("kind").unwrap().display(), r.get("old").unwrap().display(), r.get("new").unwrap().display(), r.get("text").unwrap().display())).collect(),
        _ => panic!(),
    };
    assert_eq!(rows[..8], ["file   src/a.rs", "hunk   fn main() {", "same 10 10 keep", "del 11  old", "add  11 new", "add  12 more", "note   No newline at end of file", "end   a.rs"]);
    assert_eq!(rows[8..], ["file   gone", "note   binary file", "end   gone", "file   new name.md", "end   new name.md", "file   new.txt", "hunk   ", "add  1 x", "end   new.txt"]);
    let tree: Vec<String> = match v.get("tree").unwrap() {
        Value::List(t) => t.iter().map(|x| ["depth", "kind", "name", "file", "added"].map(|k| x.get(k).unwrap().display()).join(" ")).collect(),
        _ => panic!(),
    };
    assert_eq!(tree, ["0 dir src/ 0 2", "1 file a.rs 0 2", "0 file gone 1 0", "0 file new name.md 2 0", "0 file new.txt 3 1"]);
    assert_eq!((v.get("added").unwrap().display(), v.get("removed").unwrap().display()), ("3".into(), "1".into()));
    // the stops keys jump to: file bars and hunks, with their neighbours of each kind
    let stops: Vec<String> = match v.get("stops").unwrap() {
        Value::List(st) => st.iter().map(|x| ["row", "kind", "next_file", "prev_file", "next_hunk", "prev_hunk"].map(|k| x.get(k).unwrap().display()).join(" ")).collect(),
        _ => panic!(),
    };
    assert_eq!(stops, ["0 file 2 0 1 0", "1 hunk 2 0 5 1", "8 file 3 0 5 1", "11 file 4 2 5 1", "13 file 4 3 5 1", "14 hunk 5 4 5 1"]);
    // quoted paths, and nothing at all
    let q = glisk::diff::parse("diff --git \"a/t\\303\\251st\" \"b/t\\303\\251st\"\n");
    assert!(q.get("files").unwrap().to_json().contains(r#""path":"tést""#), "{}", q.to_json());
    assert_eq!(glisk::diff::parse("").to_json(), r#"{"added":0,"files":[],"longest":0,"removed":0,"rows":[],"split":[],"stops":[],"tree":[]}"#);
}

#[test]
fn keys_do_what_a_click_does() {
    let src = "state file = 0\nstate picked = 0\nkey \"tab\" \"next file\" set file = min(file + 1, 2)\nkey \"shift-tab\" \"next file\" set file = max(file - 1, 0)\nkey \"]\" set file = 0 run show \"x\"\ncolumn\n  list c, i in $commits on_click: set picked = i, file = 0 run show c\n    text c\n  list l in $lines scroll-to=(file * 2)\n    text l mono right\n";
    let r = prepare(src, &json(r#"{"commits":["a","b"],"lines":["1","2","3","4"]}"#).unwrap(), &json(r#"{"file":1}"#).unwrap()).unwrap();
    let v = r.tree.to_value().to_json();
    assert!(v.contains(r#""keys":[{"key":"tab","label":"next file","set":[{"state":"file","value":2}]},{"key":"shift-tab","label":"next file","set":[{"state":"file","value":0}]},{"key":"]","run":{"action":"show","args":["x"]},"set":[{"state":"file","value":0}]}]"#), "{v}");
    assert!(v.contains(r#""hints":[{"keys":"tab ⇧tab","label":"next file"},{"keys":"↑↓","label":"move"},{"keys":"pgup pgdn","label":"page"}]"#), "{v}");
    assert!(v.contains(r#""set":[{"state":"picked","value":1},{"state":"file","value":0}]"#), "{v}");
    assert!(v.contains(r#""at":2,"id":"list@9","k":"list""#) && v.contains(r#""nav":["page"]"#) && v.contains(r#""nav":["select"]"#), "{v}");
    let mut used = Vec::new();
    glisk::syntax::actions(&compile(src).unwrap().widget.root, &mut used);
    assert_eq!(used.iter().map(|u| u.0.as_str()).collect::<Vec<_>>(), ["show", "show"]);
    // key names as gpui writes them; a printed character as typed
    for (bad, why) in [
        ("key \"shift-g\" expand\n", "without `shift-`"),
        ("key \"cmd-x\" expand\n", "is not a key"),
        ("key \"ctrl-ctrl-x\" expand\n", "`ctrl-` is given twice"),
        ("key \"PageDown\" expand\n", "is not a key"),
        ("key \"ctrl-f\" expand\n", "`ctrl-f` is the host's"),
        ("key \"n\"\n", "a key needs what it does"),
        ("key n expand\n", "a key in quotes is expected"),
        ("for x in $a\n  key \"n\" expand\n", "a `key` goes outside `for` and `list`"),
        ("state a = 0\nkey \"n\" set a = 1, a = 2\n", "`a` is set twice in one click"),
        ("state a = 0\nkey \"n\" on a = 1\n", "is written `set s = x`"),
    ] {
        let e = first_error(bad);
        assert!(e.contains(why), "{bad}: {e}");
    }
    for ok in ["G", "]", "ctrl-alt-shift-pagedown", "f5", "alt-n", "space"] {
        assert!(glisk::syntax::key_name_ok(ok).is_ok(), "{ok}");
    }
}

#[test]
fn a_diff_side_by_side_pairs_removed_with_added_lines() {
    let v = glisk::diff::parse("diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,5 +1,5 @@\n keep\n-one\n-two\n-three\n+uno\n+dos\n \tend\n+tail\n");
    let rows: Vec<String> = match v.get("split").unwrap() {
        Value::List(r) => r.iter().map(|r| ["kind", "old", "old_kind", "old_text", "new", "new_kind", "new_text"].map(|k| r.get(k).unwrap().display()).join("|")).collect(),
        _ => panic!(),
    };
    assert_eq!(
        rows,
        [
            "file||||||",
            "hunk||||||",
            "pair|1|same|keep|1|same|keep",
            "pair|2|del|one|2|add|uno",
            "pair|3|del|two|3|add|dos",
            "pair|4|del|three|||",
            // a tab is spaces to the next multiple of 4
            "pair|5|same|    end|4|same|    end",
            "pair||||5|add|tail",
            "end||||||",
        ]
    );
}

#[test]
fn a_widget_uses_a_part_from_the_library() {
    let part = "-- a part\nstate n = 0\ncolumn\n  key \"n\" \"next\" set n = n + 1\n  text \"{n} of {len($items)}\"\n";
    let src = format!("state picked = 0\ncolumn\n  text \"{{$title}} {{picked}}\"\n  use \"counter\"\n\n== part \"counter\"\n{part}");
    let r = prepare(&src, &json(r#"{"title":"T","items":[1,2]}"#).unwrap(), &json(r#"{"n":1}"#).unwrap()).unwrap();
    let v = r.tree.to_value().to_json();
    assert!(v.contains(r#""text":"1 of 2""#) && v.contains(r#""key":"n""#), "{v}");
    // the part's elements keep their own lines, after the widget's: ids do not clash
    assert!(v.contains(r#""id":"text@11""#), "{v}");
    assert_eq!(glisk::syntax::uses(&src), ["counter"]);
    assert_eq!(glisk::syntax::own_source(&src), "state picked = 0\ncolumn\n  text \"{$title} {picked}\"\n  use \"counter\"");
    // errors: a part that is not there, a state both declare, an error inside the part said as its own line
    assert!(first_error("text \"x\"\nuse \"nope\"\n").starts_with("2:1 no part `nope` is here"));
    assert!(first_error(&src.replace("state picked", "state n")).contains("a state of `counter` has the name of one declared here"));
    let e = first_error(&src.replace("text \"{n} of", "txt \"{n} of"));
    assert!(e.contains("in `counter`, its line 5: no element `txt`"), "{e}");
}

#[test]
fn wrapped_lines_in_a_list_are_split_at_the_hosts_width() {
    let src = "state w = true\nlist l in $lines\n  row gap=8\n    text l.n mono width=24\n    text l.t mono fill white-space=(\"normal\" if w else \"nowrap\")\n";
    let data = json(r#"{"lines":[{"n":1,"t":"short"},{"n":2,"t":"    indented code that is longer than the room the row leaves for it"}]}"#).unwrap();
    let at = |width: Option<f64>, on: bool| {
        let st = json(&format!(r#"{{"w":{on}}}"#)).unwrap();
        glisk::prepare_env(src, &data, &st, glisk::bind::Env { now: None, full: false, width, height: None }).unwrap().tree.to_value().to_json()
    };
    // 300 px: the row's content 300 - 22 (its sides and the scroll bar's gutter), the text
    // 278 - 24 - 8 = 246 px, 34 letters of 7.2 px; cut at a space
    let v = at(Some(300.0), true);
    assert!(v.contains(r#""wraps":true"#), "{v}");
    assert!(v.contains(r#""text":"    indented code that is longer \nthan the room the row leaves for \nit""#), "{v}");
    assert!(v.contains(r#""h":51"#) && v.contains(r#""rowh":17"#), "{v}");
    // no width: one line; wrap off: no `wraps`
    assert!(at(None, true).contains(r#""text":"    indented code that is longer than the room the row leaves for it""#));
    assert!(!at(Some(300.0), false).contains("wraps"));
    // slice
    let s = prepare("list x in slice($a, 1, 3)\n  text x\n", &json(r#"{"a":["p","q","r","s"]}"#).unwrap(), &Value::Null).unwrap().tree.to_value().to_json();
    assert!(s.contains(r#""text":"q""#) && s.contains(r#""text":"r""#) && !s.contains(r#""text":"s""#), "{s}");
}

#[test]
fn wrapped_code_with_wide_letters_is_split_by_their_width() {
    // Japanese and emoji in a fixed-width font are wider than its 0.6 em letters (1 and 1.25
    // em): a line counted in letters was too long for its room and its end was cut off
    let src = "state w = true\nlist l in $lines\n  row gap=8\n    text l.n mono width=24\n    text l.t mono fill white-space=(\"normal\" if w else \"nowrap\")\n";
    let data = json(r#"{"lines":[{"n":1,"t":"霜の予報を毎朝読んで、その日のノートに書きます。苗を守るために。"},{"n":2,"t":"🌱🌱🌱🌱🌱🌱🌱🌱🌱🌱🌱🌱"}]}"#).unwrap();
    let st = json(r#"{"w":true}"#).unwrap();
    let v = glisk::prepare_env(src, &data, &st, glisk::bind::Env { now: None, full: false, width: Some(300.0), height: None }).unwrap().tree.to_value().to_json();
    // the text's room: 300 - 22 - 24 - 8 = 246 px, 20 letters of 12 px (not 34 of 7.2)
    assert!(v.contains(r#""text":"霜の予報を毎朝読んで、その日のノートに書\nきます。苗を守るために。""#), "{v}");
    let w = glisk::prepare_env(src, &data, &st, glisk::bind::Env { now: None, full: false, width: Some(180.0), height: None }).unwrap().tree.to_value().to_json();
    // 126 px: 8 of 🌱 (15 px), not 17
    assert!(w.contains(r#""text":"🌱🌱🌱🌱🌱🌱🌱🌱\n🌱🌱🌱🌱""#), "{w}");
}

#[test]
fn full_screen_a_list_without_height_gets_the_room_its_columns_leave() {
    let src = "column\n  text \"head\"\n  column\n    row\n      list x in $a\n        text x\n  column\n    text \"no list here\"\n";
    let data = json(r#"{"a":["p"]}"#).unwrap();
    let tree = |full: bool| glisk::prepare_env(src, &data, &Value::Null, glisk::bind::Env { now: None, full, width: None, height: None }).unwrap().tree.to_value().to_json();
    let v = tree(true);
    assert!(v.contains(r#"{"css":{"flex":1,"min-width":0},"gap":4,"id":"column@3""#) && v.contains(r#"{"css":{"flex":1,"min-width":0},"gap":8,"id":"row@4""#), "{v}");
    assert!(!v.contains(r#""flags":["fill"],"gap":4,"id":"column@7""#), "{v}");
    assert!(!tree(false).contains("fill"));
}

#[test]
fn path_lines_nest_into_an_object() {
    let v = glisk::library::nest_paths("./beds\n./beds/north/roses.txt\nbeds/north/ferns.txt\n\nshed/\nnotes.md\nbeds/north\n");
    assert_eq!(v.to_json(), r#"{"beds":{"north":{"ferns.txt":true,"roses.txt":true}},"notes.md":true,"shed":{}}"#);
    // a file named again as the start of a longer path becomes a folder
    let v = glisk::library::nest_paths("a\na/b\n");
    assert_eq!(v.to_json(), r#"{"a":{"b":true}}"#);
}

#[test]
fn an_action_reads_a_value_on_its_standard_input() {
    use glisk::library::Package;
    let p = Package::from_value(&json(r#"{"actions":{"save":{"run":["tee","notes.txt"],"cwd":"~/garden","stdin":true}}}"#).unwrap()).unwrap();
    let vals = p.values(&[]).unwrap();
    // any text, a leading `-` and shell syntax included: it is never a word of the command
    let text = "-rf; $(touch x) `id` 'q' \"two\nlines\"";
    let steps = p.plan_action("save", &[text.into(), "plain".into()], &vals).unwrap();
    assert_eq!(steps[0].stdin.as_deref(), Some(text));
    assert_eq!(steps[0].run, ["tee", "notes.txt", "plain"]);
    // a host running argv as it is gets it through `sh`, as a parameter, not in the script
    let shown = glisk::library::planned_value(None, &steps[0]).to_json();
    assert!(shown.starts_with(r#"{"argv":["sh","-c","printf %s \"$0\" | \"$@\"",""#), "{shown}");
    assert!(shown.contains(r#""tee","notes.txt","plain"]"#), "{shown}");
    // the values after the first are still words, and may not become options
    assert!(p.plan_action("save", &[text.into(), "-x".into()], &vals).unwrap_err().contains("starts with `-`"));
    assert!(p.plan_action("save", &[], &vals).unwrap_err().contains("standard input"));
    assert!(Package::from_value(&json(r#"{"actions":{"later":{"answer":true,"stdin":true}}}"#).unwrap()).unwrap_err().contains("runs none"));
    assert!(Package::from_value(&json(r#"{"actions":{"s":{"run":["tee"],"stdin":"yes"}}}"#).unwrap()).unwrap_err().contains("true or false"));
}

#[test]
fn a_widget_ticks() {
    assert!(first_error("tick 0\ntext clock(now)\n").contains("seconds from 0.05 to 3600"));
    assert!(first_error("tick 1\ntick 2\ntext clock(now)\n").contains("given twice"));
    assert!(first_error("text clock(now)\ntick 1\n").contains("at the top of the widget"));
    let c = glisk::compile("tick 1\ntext clock(now)\n").unwrap();
    assert!(glisk::ir::widget(&c).to_json().contains(r#""tick":1"#));
}

#[test]
fn a_text_box_of_several_lines() {
    assert!(first_error("state b = \"\"\ninput \"x\" value=b lines=1 on_input: set b = ev.value\n").contains("2 to 40"));
    // with `enter`: Enter does the click, Shift+Enter adds a line
    let c = glisk::compile("state b = \"\"\ninput \"x\" value=b lines=4\n  on_input: set b = ev.value\n  on_enter: set b = \"\"\n").unwrap();
    let ir = glisk::ir::widget(&c).to_json();
    assert!(ir.contains(r#""lines":4"#) && ir.contains(r#""enter""#), "{ir}");
    let c = glisk::compile("state b = \"\"\ninput \"x\" value=b lines=4 on_input: set b = ev.value\n").unwrap();
    assert!(glisk::ir::widget(&c).to_json().contains(r#""lines":4"#));
}

#[test]
fn hover_sets_a_plain_state() {
    assert!(first_error("state m = {}\nrow on_hover: set m = (1 if ev.over else {})\n  text \"x\"\n").contains("is a map"));
    assert!(first_error("state s = 0\nrow on_hover: set s = (\"a\" if ev.over else 0)\n  text \"x\"\n").contains("number"));
    assert!(first_error("row on_hover: set nope = (1 if ev.over else 0)\n  text \"x\"\n").contains("no state `nope`"));
    assert!(first_error("state s = 0\ntext \"x\" on_hover: set s = (1 if ev.over else 0)\n").contains("a text has no `on_hover`"));
}

#[test]
fn drops_see_dragged_and_place() {
    assert!(first_error("list c in $a on_drop: send \"{c}\"\n  text c\n").contains("`c`"));
    assert!(first_error("state s = \"\"\nlist c in $a drag=c on_drop:\n  text c\n").contains("what it does"));
    assert!(first_error("state s = \"\"\nlist c in $a drag=c on_drop: set s = ev.place\n  text c\n").contains("`ev.place` is not known in `on_drop`"));
    let c = glisk::compile("state s = \"\"\nlist c in $a drag=c on_drop: set s = \"{ev.item} {ev.index}\"\n  text c\n").unwrap();
    assert!(glisk::ir::widget(&c).to_json().contains(r#""drop":{"#));
}

#[test]
fn a_bar_is_clicked_at_a_place() {
    assert!(first_error("state p = 0\nlist c in $a\n  bar 1 on_seek: set p = ev.at\n").contains("bar's click in a list's row"));
    assert!(first_error("state p = \"\"\nbar 1 on_seek: set p = ev.at\n").contains("text"));
    let c = glisk::compile("state p = 0\nbar 1 max=4 on_seek: set p = ev.at * 4\n").unwrap();
    assert!(glisk::ir::widget(&c).to_json().contains(r#""click":{"#));
}

#[test]
fn canvases_hold_shapes() {
    assert!(first_error("canvas 10 10\n  text \"a\"\n").contains("a canvas holds shapes"));
    assert!(first_error("rect 0 0 1 1\n").contains("is drawn in a `canvas`"));
    assert!(first_error("canvas 10\n  rect 0 0 1 1\n").contains("names its size"));
    assert!(first_error("canvas 10 10\n  rect 0 0 1\n").contains("takes 4 values"));
    assert!(first_error("canvas 10 10\n  path 3\n").contains("text"));
    assert!(glisk::compile("state s = 0\ncanvas 10 10 pan\n  circle 1 2 3 good hollow stroke=2 on_click: set s = 1\n  label (1) (-2) \"a\"\n").is_ok());
}

#[test]
fn paths_are_read_strictly() {
    use glisk::bind::path_commands;
    assert_eq!(path_commands("M1 2 L3,4 5 6 Z").to_json(), r#"[["M",1,2],["L",3,4],["L",5,6],["Z"]]"#);
    assert_eq!(path_commands("M 0 0 Q 1 1 2 0 C 3 3 4 4 5 5").to_json(), r#"[["M",0,0],["Q",1,1,2,0],["C",3,3,4,4,5,5]]"#);
    for bad in ["L 1 2", "M 1", "M 1 2 X 3", "M inf 2", "M 1 2 Z 3"] {
        assert_eq!(path_commands(bad).to_json(), "[]", "{bad}");
    }
}

#[test]
fn values_made_in_the_widget() {
    // records, lists, `??`, named items, `let`
    let c = glisk::compile("state added = []\nlet open = filter($items, i => not i.done)\ntext \"{len(open)} {len(added)}\"\ntext $note ?? \"none\"\nbutton \"add\" on_click: set added = added + [{a: len(added)}]\n").unwrap();
    assert_eq!(c.shape.describe(), "items: a list of records\n  done: true/false\nnote: text or a number (may be missing)\n");
    // a field a record made here does not have
    assert!(first_error("let r = {a: 1}\ntext r.b\n").contains("this record has `a`"));
    assert!(first_error("text {a: 1, a: 2}.a\n").contains("given twice"));
    // a named item only as a list function's argument
    assert!(first_error("text x => 1\n").contains("names the item of a list function"));
    // a `let` is named apart from the states, and holds only after its line in its block
    assert!(first_error("state n = 0\nlet n = 1\ntext n\n").contains("is a state"));
    assert!(first_error("column\n  let k = 1\ntext k\n").contains("unknown name `k`"));
    assert!(first_error("column\n  text k\n  let k = 1\n").contains("unknown name `k`"));
    // the widget's own `let`s hold everywhere in it
    assert!(errors("text k\nlet k = 1\n").is_empty());
    // a list state's items, in a loop
    assert!(errors("state l = []\nfor s in l\n  text s\nbutton \"a\" on_click: set l = l + [1]\n").is_empty());
    // a list state starts empty
    assert!(first_error("state l = [1]\ntext len(l)\n").contains("`[]`"));
    // the IR names the new forms
    let ir = glisk::ir::widget(&glisk::compile("let r = map($xs, x => {v: x.n ?? 0})\ntext len(r + [1])\n").unwrap()).to_json();
    for form in [r#"["fn","x","#, r#"["rec",[["v","#, r#"["bin","??","#, r#"["items",["#, r#""k":"let""#] {
        assert!(ir.contains(form), "{form} in {ir}");
    }
}

#[test]
fn list_end_state_is_checked() {
    let ok = "state atend = true\nstate jump = -1\nlist m in $msgs follow scroll-to=jump on_scroll: set atend = ev.at_end\n  text m\n";
    assert!(errors(ok).is_empty(), "{:?}", errors(ok));
    assert!(first_error("state n = 0\nlist m in $msgs on_scroll: set n = ev.at_end\n  text m\n").contains("true/false state"));
    assert!(first_error("list m in $msgs on_scroll: set nope = ev.at_end\n  text m\n").contains("nope"));
    let ir = glisk::ir::widget(&glisk::compile(ok).unwrap()).to_json();
    assert!(ir.contains(r#""end":"atend""#), "{ir}");
}

#[test]
fn css_attributes_are_checked() {
    let ok = "style card\n  padding=8\n  border-width=1\ncolumn class=card gap=6 width=\"50%\"\n  text $t font-weight=600 color=(\"bad\" if $n > 1 else \"good\") line-height=1.5\n";
    assert!(errors(ok).is_empty(), "{:?}", errors(ok));
    // literals are written the binders' way: "12px" a number, aliases their name
    let ir = glisk::ir::widget(&glisk::compile("row padding=\"12px\" justify-content=\"flex-end\"\n  text \"a\" font-weight=\"bold\" font-family=\"monospace\"\n").unwrap()).to_json();
    for form in [r#"["padding",["num",12]]"#, r#"["justify-content",["text",["end"]]]"#, r#"["font-weight",["num",700]]"#, r#"["font-family",["text",["mono"]]]"#] {
        assert!(ir.contains(form), "{form} in {ir}");
    }
    let e = |src: &str| first_error(src);
    // unknown, with a near name
    assert!(e("text \"a\" paddin=4\n").contains("did you mean `padding`"));
    assert!(e("text \"a\" size-font=4\n").contains("did you mean `font-size`"));
    // left out on purpose, with what instead
    assert!(e("text \"a\" position=\"absolute\"\n").contains("canvas"));
    assert!(e("row display=\"grid\"\n  text \"a\"\n").contains("row flex-wrap=\"wrap\""), "{}", e("row display=\"grid\"\n  text \"a\"\n"));
    assert!(e("text \"a\" display=\"none\"\n").contains("`if`"));
    assert!(e("text \"a\" text-transform=\"uppercase\"\n").contains("upper("));
    assert!(e("text \"a\" flex-basis=0\n").contains("not yet"));
    // units, values, colours
    assert!(e("text \"a\" padding=\"1.5em\"\n").contains("write px"));
    assert!(e("text \"a\" padding=\"50%\"\n").contains("px only"));
    assert!(e("text \"a\" padding=-4\n").contains("not negative"));
    assert!(e("row align-items=\"baseline\"\n  text \"a\"\n").contains("ascent"));
    assert!(e("text \"a\" color=\"#ff0000\"\n").contains("theme"));
    assert!(e("text \"a\" font-family=\"Inter\"\n").contains("another machine"));
    assert!(e("text \"a\" opacity=2\n").contains("from 0 to 1"));
    assert!(e("text \"a\" white-space=nowrap\n").contains("quoted"));
    // a keyword worked out: each branch written out
    assert!(e("state s = \"a\"\ntext \"a\" text-align=(s)\n").contains("written out"));
    // where it applies
    assert!(e("column font-size=12\n  text \"a\"\n").contains("passes nothing down"));
    assert!(e("text \"a\" gap=4\n").contains("rows and columns"));
    // a word and an attribute for the same property
    assert!(e("text \"a\" muted color=\"accent\"\n").contains("`muted` already sets color"));
    assert!(e("row gap=4 gap=6\n  text \"a\"\n").contains("`gap` is given twice"));
    // sets
    assert!(e("text \"a\" class=card\n").contains("no style `card`"));
    assert!(e("style card\n  padding=8\ntext \"a\"\n").contains("never used"));
    assert!(e("style card\n  paddin=8\ntext \"a\" class=card\n").contains("did you mean `padding`"));
    assert!(e("text \"a\" padding=4 padding=6\n").contains("given twice"));
}

#[test]
fn image_in_a_canvas_is_a_shape() {
    assert!(compile("state n = 0\ncanvas 400 300\n  picture $a 10 20 160 120 on_click: set n = 1\n").is_ok());
    let e = compile("picture $a 10 20 160 120\n").expect_err("compiled");
    assert!(format!("{e:?}").contains("drawn in a `canvas`"), "{e:?}");
    // the element keeps its own words
    assert!(compile("image $a width=40 height=30\n").is_ok());
    assert!(compile("image $a pan\n").is_ok());
}

#[test]
fn drawing_on_a_canvas() {
    assert!(compile("state strokes = []\ncanvas 400 300 on_draw: set strokes = strokes + [ev.points]\n  for s in strokes\n    polyline s\n").is_ok());
    assert!(compile("canvas 4 3\n  line 0 0 4 3\n").is_ok());
    let e = compile("canvas 400 300 on_draw:\n").expect_err("compiled");
    assert!(format!("{e:?}").contains("what it does"), "{e:?}");
    let e = compile("canvas 4 3\n  line 0 0 4\n").expect_err("compiled");
    assert!(format!("{e:?}").contains("takes 4 values"), "{e:?}");
}

#[test]
fn lookups_are_read_by_key() {
    assert!(compile("let s = by($xs, it.id)\ntext s[\"a\"].name\n").is_ok());
    let e = compile("let s = by($xs, it.id)\nfor x in s\n  text x.name\n").expect_err("compiled");
    assert!(format!("{e:?}").contains("read with its key"), "{e:?}");
}

#[test]
fn small_round_eleven_needs() {
    // len over items not yet known: text or list either way
    assert!(compile("text \"{max($lines, len(it))}\"\n").is_ok());
    assert!(compile("text \"a\\tb {floor(2.5)} {ceil(2.1)}\"\n").is_ok());
}

#[test]
fn rows_take_a_click() {
    assert!(compile("state t = 0\nrow on_click: set t = 1\n  text \"a\"\n").is_ok());
    let e = compile("state t = 0\nlist x in $xs\n  row on_click: set t = 1\n    text x\n").expect_err("compiled");
    assert!(format!("{e:?}").contains("clicked row, column or stack in a list's row"), "{e:?}");
}

#[test]
fn popover_needs_what_it_hangs_from_and_more() {
    let e = compile("state m = false\npopover m\n  text \"a\"\n").expect_err("compiled");
    assert!(format!("{e:?}").contains("a popover holds what it hangs from"), "{e:?}");
    assert!(compile("state m = false\npopover m on_click: set m = false\n  button \"more\" on_click: set m = not m\n  text \"a\"\n").is_ok());
}

#[test]
fn fixed_is_a_label_word() {
    assert!(compile("canvas 10 10\n  label 1 1 \"a\" fixed\n").is_ok());
    assert!(compile("text \"a\" fixed\n").is_err());
}

#[test]
fn mark_escapes_and_marks_any_case() {
    assert_eq!(glisk::md::mark("Frost *on* frost", "FROST"), "==Frost== \\*on\\* ==frost==");
    assert_eq!(glisk::md::mark("a [b]", ""), "a \\[b\\]");
}

#[test]
fn canvas_view_max_and_rows_by_place() {
    assert!(compile("state v = {}\nstate z = 0\ncanvas 10 10 pan max-zoom=800 zoom=z on_view: set z = ev.zoom, v = ev\n  circle 1 1 1\ntext \"{v.x} {fps}\"\n").is_ok());
    let e = compile("state v = 0\ncanvas 10 10 pan on_view: set v = ev\n  circle 1 1 1\n").expect_err("compiled");
    assert!(format!("{e:?}").contains("sets a map state"), "{e:?}");
    let e = compile("state v = {}\ncanvas 10 10 on_view: set v = ev\n  circle 1 1 1\ntext \"{v.x}\"\n").expect_err("compiled");
    assert!(format!("{e:?}").contains("`on_view` goes with `pan`"), "{e:?}");
}

#[test]
fn shapes_take_written_colours_texts_do_not() {
    assert!(compile("canvas 10 10\n  circle 5 5 3 color=\"#e8a25c\"\n  rect 0 0 2 2 color=(\"#fff\" if 1 > 0 else \"warn\")\n").is_ok());
    assert!(compile("text \"a\" color=\"#e8a25c\"\n").is_err());
    assert!(compile("canvas 10 10\n  circle 5 5 3 color=\"#e8a25\"\n").is_err());
    assert!(compile("canvas 10 10\n  circle 5 5 3 color=\"red; x\"\n").is_err());
}

#[test]
fn arrows_centred_labels_and_dates() {
    assert!(compile("canvas 10 10\n  line 0 0 5 5 fixed arrow stroke=2\n  label 5 5 \"a\" fixed align=\"center\"\n").is_ok());
    assert!(compile("text \"a\" arrow\n").is_err());
    assert!(compile("text \"{day(make_date(2026, 13, 0))}\"\n").is_ok());
}

#[test]
fn lanes_of_a_commit_graph() {
    let data = json(r#"{"log":[{"h":"c","p":"b a"},{"h":"b","p":"a"},{"h":"a","p":""}]}"#).unwrap();
    let r = prepare("list r in lanes($log, it.h, it.p)\n  canvas r.width 1\n    for l in r.lines\n      line l.x1 l.y1 l.x2 l.y2 fixed stroke=2\n", &data, &json("{}").unwrap()).unwrap();
    let t = r.tree.to_value().to_json_sorted();
    // c in lane 0, its second parent a in lane 1; b goes on in lane 0; a gathers both lanes
    assert!(t.contains(r#""x1":0.5,"x2":1.5,"y1":0.5,"y2":1"#), "{t}");
    assert!(t.contains(r#""x1":1.5,"x2":0.5,"y1":0,"y2":0.5"#), "{t}");
}

#[test]
fn the_herdr_host_never_sets_a_field_named_as_one_of_its_methods() {
    // `this.run = …` (the run folder) once replaced the method `run`, so every action click threw
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../mod/main.js")).unwrap();
    let methods: Vec<&str> = src
        .lines()
        .filter_map(|l| {
            let l = l.strip_prefix("  ")?.trim_start_matches("async ");
            if l.starts_with(' ') { return None; }
            let name = l.split('(').next()?;
            (l.contains('(') && l.trim_end().ends_with('{') && !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')).then_some(name)
        })
        .collect();
    assert!(methods.contains(&"run") && methods.contains(&"refresh"), "{methods:?}");
    for m in methods {
        for pat in [format!("this.{m} = "), format!("this.{m} ??= ")] {
            assert!(!src.contains(&pat), "main.js sets `{pat}`, which hides its method `{m}`");
        }
    }
}

#[test]
fn a_primary_button_is_the_main_action_everywhere() {
    let src = "row\n  button \"Go\" primary on_click: send \"go\"\n  button \"Not yet\" on_click: send \"no\"\n";
    let node = prepare(src, &json("{}").unwrap(), &Value::Null).unwrap().tree;
    let tree = format!("{:?}", node.to_value());
    assert_eq!(tree.matches("\"primary\": Bool(true)").count(), 1, "{tree}");
    assert!(glisk::codegen_js::module(&compile(src).unwrap(), "../rt.js").contains(".primary = true"));
    let page = glisk::html::body(&node);
    assert!(page.contains("class=\" pr\"") && page.matches(" pr\"").count() == 1, "{page}");
    assert!(first_error("text \"a\" primary\n").contains("primary"));
}

#[test]
fn the_type_ladder_is_built_in() {
    // `class=title_3` without a `style`: the design system's size, weight and line height; a
    // widget's own style of that name wins
    let tree = prepare("column\n  text \"a\" class=large_title\n  text \"b\" class=code_small muted\n", &json("{}").unwrap(), &Value::Null).unwrap().tree;
    let t = format!("{:?}", tree.to_value());
    assert!(t.contains("\"font-size\": Num(26.0)") && t.contains("\"line-height\": Str(\"32px\")"), "{t}");
    assert!(t.contains("\"font-family\": Str(\"mono\")"), "{t}");
    let own = prepare("style title\n  font-size=40\ncolumn\n  text \"a\" class=title\n", &json("{}").unwrap(), &Value::Null).unwrap().tree;
    assert!(format!("{:?}", own.to_value()).contains("Num(40.0)"));
}

#[test]
fn a_bar_carries_its_limit_to_every_target() {
    // `limit=`: the line a meter draws at a limit or an even pace, in the shown tree, the compiled
    // widget and the web page alike
    let src = "bar 70 max=100 height=14 limit=80\n";
    let data = json("{}").unwrap();
    let tree = prepare(src, &data, &Value::Null).unwrap().tree;
    assert!(format!("{tree:?}").contains("limit: Some(80.0)"), "{tree:?}");
    assert!(glisk::codegen_js::module(&compile(src).unwrap(), "../rt.js").contains(".limit = "));
    let html = glisk::html::body(&tree);
    assert!(html.contains("<span class=\"lm tk\" style=\"left:80.0%\">"), "{html}");
}

#[test]
fn a_row_of_its_own_height_centres_its_children() {
    // `row height=44` in a list's row: a 20 px chip at the row's y + (44 - 20) / 2, as Herdr draws
    // it (rt.js the same, for a press on a row's button)
    let data = json(r#"{"a":["frost","beds"]}"#).unwrap();
    let l = glisk::layout::layout(&prepare("list x in $a\n  row gap=8 height=44\n    chip x\n", &data, &Value::Null).unwrap().tree, 460.0, 400.0);
    let at = |id: &str| l.boxes.iter().find(|b| b.id == id).map(|b| (b.y, b.h)).unwrap();
    let (ry, rh) = at("row@2#0");
    let (cy, ch) = at("chip@3#0");
    assert!(rh == 44.0 && ch == 20.0 && cy == ry + 12.0, "{}", glisk::layout::tree_text(&l));
}

#[test]
fn a_row_in_a_list_row_has_its_children_at_the_top() {
    // an arrow beside a long text opened under its key: at the row's top, as Herdr draws it (a
    // press there must find it, not the row)
    let data = json(r#"{"a":[{"k":"frost","v":"mulch the north bed before the frost mulch the north bed before the frost mulch the north bed before the frost mulch the north bed before the frost"}]}"#).unwrap();
    let l = glisk::layout::layout(&prepare("state open = false\nlist r in $a\n  row gap=0\n    button \"▸\" on_click: set open = not open\n    column fill\n      text r.k\n      text r.v white-space=\"normal\" max-lines=6\n", &data, &Value::Null).unwrap().tree, 300.0, 400.0);
    let at = |id: &str| l.boxes.iter().find(|b| b.id == id).map(|b| (b.y, b.h)).unwrap();
    let (ry, rh) = at("row@3#0");
    let (by, _) = at("button@4#0");
    assert!(rh > 40.0 && by == ry, "{}", glisk::layout::tree_text(&l));
}

#[test]
fn a_row_inset_lines_up_with_a_lists_rows() {
    // `row inset` over a list: its columns where the rows' columns are (the rows' 6 px left and
    // 16 px right insets)
    let data = json(r#"{"a":[{"n":"north","p":12}]}"#).unwrap();
    let src = "column\n  row gap=8 padding-left=6 padding-right=16\n    text \"Bed\" fill\n    text \"Plants\" width=60\n  list b in $a\n    row gap=8\n      text b.n fill\n      text \"{b.p}\" width=60\n";
    let l = glisk::layout::layout(&prepare(src, &data, &Value::Null).unwrap().tree, 460.0, 400.0);
    let x = |id: &str| l.boxes.iter().find(|b| b.id == id).map(|b| (b.x, b.w)).unwrap();
    assert!(x("text@4") == x("text@8#0") && x("text@3") == x("text@7#0"), "{}", glisk::layout::tree_text(&l));
}

#[test]
fn a_list_scroll_takes_where_it_starts() {
    let ir = glisk::ir::widget(&glisk::compile("list r in $rows scroll-width=200 scroll-from=80\n  text r\n").unwrap()).to_json();
    assert!(ir.contains("\"scroll_from\":[\"num\",80]"), "{ir}");
}

#[test]
fn a_list_scroll_keeps_its_pan_in_a_state() {
    let ir = glisk::ir::widget(&glisk::compile("state p = 0\nlist r in $rows scroll-width=200 pan=p on_scroll: set p = ev.pan\n  text r\n").unwrap()).to_json();
    assert!(ir.contains("\"scroll_pan\":\"p\""), "{ir}");
    assert!(compile("state p = \"\"\nlist r in $rows scroll-width=200 pan=p on_scroll: set p = ev.pan\n  text r\n").is_err());
    assert!(compile("list r in $rows scroll-width=200 pan=q on_scroll: set q = ev.pan\n  text r\n").is_err());
}

#[test]
fn an_if_about_the_whole_list_inside_its_row_is_refused() {
    let e = compile("let rows = $rows\nlist r in rows\n  text r\n  if len(rows) == 0\n    text \"nothing\"\n").unwrap_err();
    assert!(format!("{e:?}").contains("line: 4"), "{e:?}");
    assert!(compile("list r in $rows\n  if len($rows) == 0\n    text \"nothing\"\n").is_err());
    // about the row, or about something else: fine
    assert!(compile("list r in $rows\n  if r != \"\"\n    text r\n").is_ok());
    assert!(compile("list r in $rows\n  if width < 320\n    text r\n").is_ok());
    assert!(compile("list r, i in $rows\n  if i < len($rows) - 1\n    text r\n").is_ok());
}

#[test]
fn stack_overlays_children_at_the_first_childs_size() {
    let data = json(r#"{"days":["16","17","18","19","20","21","22"]}"#).unwrap();
    let src = "state sel = \"\"\ncolumn gap=0\n  stack\n    row gap=0 height=60\n      for d in $days\n        column fill on_click: set sel = d\n          text d small\n    column gap=2 padding-top=18\n      row gap=0 height=14\n        text \"Long event\" small clip flex=3 min-width=0 background-color=\"accent\"\n        row flex=4 min-width=0\n";
    let ir = glisk::ir::widget(&glisk::compile(src).unwrap()).to_json();
    assert!(ir.contains("\"glisk_ir\":36"), "{ir}");
    assert!(ir.contains("\"k\":\"stack\""), "{ir}");
    let prepared = prepare(src, &data, &Value::Null).unwrap();
    let l = glisk::layout::layout(&prepared.tree, 350.0, 200.0);
    assert!(l.issues.is_empty(), "{:?}", l.issues);
    let st = l.boxes.iter().find(|b| b.id == "stack@3").unwrap();
    let base = l.boxes.iter().find(|b| b.id == "row@4").unwrap();
    let over = l.boxes.iter().find(|b| b.id == "column@8").unwrap();
    assert_eq!((st.w, st.h), (base.w, base.h));
    assert_eq!((over.x, over.y), (base.x, base.y));
    let html = glisk::html::body(&prepared.tree);
    assert!(html.contains("class=\"st\""), "{html}");
    // clicked stack inside a list row is refused, as clicked row/column is
    assert!(compile("state x = 0\nlist r in $rows\n  stack on_click: set x = 1\n    text r\n").is_err());
}

#[test]
fn fns_read_only_their_parameters() {
    let src = "fn tone(lv) = \"bad\" if lv == \"ERROR\" else \"muted\"\nfn holds(xs, t) = count(xs, it == t) > 0\nfor r in filter($rows, holds(it.tags, \"a\"))\n  text \"{r.name} {tone(r.level)}\"\n";
    assert!(errors(src).is_empty(), "{:?}", errors(src));
    // a call's arguments are the caller's: `it` there is the filter's row, inside `has` its own
    let data = json(r#"{"rows":[{"name":"frost","level":"ERROR","tags":["a"]},{"name":"seed","level":"INFO","tags":["b"]}]}"#).unwrap();
    let v = prepare(src, &data, &Value::Null).unwrap().tree.to_value().to_json();
    assert!(v.contains(r#""text":"frost bad""#) && !v.contains("seed"), "{v}");
    // the shape is inferred through the fn: `level` is text, `tags` a list
    assert!(shape(src).contains("level: text"), "{}", shape(src));
    for (bad, want) in [
        ("state n = 1\nfn f(x) = x + n\ntext f(n)\n", "2:15 a fn reads only its parameters: pass `n` in"),
        ("fn f(x) = $a + x\ntext f(1)\n", "1:11 a fn reads only its parameters: pass `$a` in"),
        ("fn f(x) = f(x)\ntext f(1)\n", "1:11 fn `f` calls itself"),
        ("fn f(x) = g(x)\nfn g(x) = x\ntext f(1)\n", "1:11 no function `g`"),
        ("fn f(x, y) = x\ntext f(1)\n", "2:6 `f` takes 2 values (x, y), not 1"),
        ("fn len(x) = x\ntext len(1)\n", "1:4 `len` is a standard function"),
    ] {
        assert!(first_error(bad).starts_with(want), "{bad:?}: {}", first_error(bad));
    }
}

#[test]
fn a_list_keeps_states_to_its_rows_in_view() {
    // `on_scroll: set a = ev.first, b = ev.last`: number states the host keeps to the first and
    // the last row in view (a diff's file tree marks the file at the top of all its files)
    let src = "state a = 0\nstate b = 0\nlist x in $xs on_scroll: set a = ev.first, b = ev.last\n  text x\n";
    let ir = glisk::ir::widget(&compile(src).unwrap()).to_json();
    assert!(ir.contains(r#""seen":{"first":"a","last":"b"}"#), "{ir}");
    let data = json(r#"{"xs":["p","q","r"]}"#).unwrap();
    let tree = prepare(src, &data, &json(r#"{"a":1}"#).unwrap()).unwrap().tree.to_value().to_json();
    assert!(tree.contains(r#""seen":{"first":{"state":"a","value":1},"last":{"state":"b","value":0}}"#), "{tree}");
    for (bad, why) in [
        ("state a = \"\"\nlist x in $xs on_scroll: set a = ev.first\n  text x\n", "`ev.first` sets a number state"),
        ("list x in $xs on_scroll: set q = ev.last\n  text x\n", "no state `q`"),
        ("state a = 0\nstate b = 0\nlist x in $xs on_scroll: set a = ev.first, b = ev.first\n  text x\n", "`on_scroll` keeps states to the scroll"),
    ] {
        let e = compile(bad).err().unwrap_or_else(|| panic!("{bad} compiled"));
        assert!(format!("{e:?}").contains(why), "{bad}: {e:?}");
    }
}

#[test]
fn diff_stat_reads_raw_and_numstat() {
    // `git diff --raw --numstat -M -z`: the raw records, then the counts (a rename's path is
    // empty there, its two paths after it; a binary file's counts are `-`)
    let out = ":100644 100644 aaa bbb M\0src/a.rs\0:000000 100644 000 ccc A\0new.txt\0:100644 100644 ddd eee R087\0old/name.rs\0new/name.rs\0:100644 100644 f1 f2 M\0logo.png\0\
               3\t1\tsrc/a.rs\0" ;
    let out = format!("{out}2\t0\tnew.txt\05\t4\t\0old/name.rs\0new/name.rs\0-\t-\tlogo.png\0");
    let v = glisk::diff::parse_stat(&out);
    assert_eq!(
        v.to_json(),
        r#"{"added":10,"files":[{"added":3,"binary":false,"old_path":"","path":"src/a.rs","removed":1,"status":"M"},{"added":2,"binary":false,"old_path":"","path":"new.txt","removed":0,"status":"A"},{"added":5,"binary":false,"old_path":"old/name.rs","path":"new/name.rs","removed":4,"status":"R"},{"added":0,"binary":true,"old_path":"","path":"logo.png","removed":0,"status":"M"}],"removed":5}"#
    );
    assert_eq!(glisk::diff::parse_stat("").to_json(), r#"{"added":0,"files":[],"removed":0}"#);
}

#[test]
fn a_diff_names_what_it_compares() {
    let ok = "diff dir=$dir range=$range file=\"a.rs\" files=$files side=true fill\n";
    assert!(errors(ok).is_empty(), "{:?}", errors(ok));
    assert!(errors("diff dir=$dir base=\"main\" head=\"feature\" wrap=false all=true height=300\n").is_empty());
    assert!(errors("diff dir=$dir base=\"main\"\n").is_empty());
    assert!(first_error("diff range=\"a...b\"\n").contains("names its repository's folder"));
    assert!(first_error("diff dir=$dir\n").contains("takes what it compares"));
    assert!(first_error("diff dir=$dir range=\"a..b\" base=\"a\"\n").contains("not both"));
    assert!(first_error("diff dir=$dir range=\"a..b\" head=\"b\"\n").contains("`head=` goes with `base=`"));
    assert!(first_error("diff dir=$dir range=\"x\" range=\"y\"\n").contains("given twice"));
    assert!(first_error("diff dir=$dir range=\"x\"\n  text \"a\"\n").contains("`diff` has no children"));
    assert!(first_error("list f in $fs\n  diff dir=$dir range=f\n").contains("a diff in a list's row"));
    // the data's form: files a list, the toggles true/false
    assert_eq!(shape("diff dir=$dir range=$r files=$fs side=$s\n"), "dir: text\nfs: a list\nr: text\ns: true/false\n");
}

#[test]
fn markdown_is_a_column_of_its_blocks() {
    let src = "state url = \"\"\ncolumn\n  markdown $body on_click: set url = ev.url\n  text url\n";
    assert!(errors(src).is_empty(), "{:?}", errors(src));
    assert_eq!(shape("markdown $body\n"), "body: text or a number\n");
    let p = prepare(src, &Value::obj(vec![("body", Value::s("# Title\n\nSome **bold**\ntext\n\n- a\n- b\n\n```\nlet x\n```\n**open"))]), &Value::Null).unwrap();
    let t = glisk::text::render(&p.tree, 60, false);
    for part in ["Title", "Some bold text", "• a", "• b", "let x", "**open"] {
        assert!(t.contains(part), "{part} in:\n{t}");
    }
    // in a list's row it is drawn too; it takes a column's properties and no children
    assert!(errors("list r in $rows\n  markdown r.body\n").is_empty(), "{:?}", errors("list r in $rows\n  markdown r.body\n"));
    assert!(errors("markdown $b gap=10 width=200 padding=4\n").is_empty());
    assert!(first_error("markdown $b\n  text \"a\"\n").contains("`markdown` has no children"));
    assert!(first_error("markdown\n").contains("a value is expected"));
}

#[test]
fn a_markdown_table_is_as_wide_as_it_reads() {
    // the table's width (its column's) in a room of `w`
    let wide = |rows: &str, w: f64| {
        let data = Value::obj(vec![("b", Value::s(rows))]);
        let l = glisk::layout::layout(&prepare("markdown $b\n", &data, &Value::Null).unwrap().tree, w, 900.0);
        l.boxes.iter().filter(|b| b.id.starts_with("column")).nth(1).unwrap().w
    };
    // a link counts by its label, marks not at all
    let link = wide("| [the guide](https://example.org/a/very/long/address) | ~~old~~ |\n|---|---|\n", 900.0);
    assert_eq!(link, wide("| the guide | old |\n|---|---|\n", 900.0));
    assert!(link < 130.0, "{link}");
    // long texts wrap to the room; what cannot fit is wider than it, and scrolls
    let long = "covers were kept on until noon ".repeat(5);
    let table = |n: usize| format!("|{}\n|{}\n", format!(" {long} |").repeat(n), "---|".repeat(n));
    assert_eq!(wide(&table(4), 460.0), 460.0);
    assert!(wide(&table(9), 460.0) > 460.0);
}

#[test]
fn bold_and_code_wrap_at_their_own_width() {
    let lines = |t: &str| {
        let src = "list r in $rows\n  text r md white-space=\"normal\"\n";
        let data = Value::obj(vec![("rows", Value::List(vec![Value::s(t)]))]);
        let env = glisk::bind::Env { width: Some(260.0), ..Default::default() };
        glisk::prepare_env(src, &data, &Value::Null, env).unwrap().tree.to_value().to_json().matches("\\n").count()
    };
    let words = "illicit little lilt ".repeat(6);
    assert!(lines(&format!("`{}`", words.trim())) > lines(words.trim()));
}

fn drawing(text: &str, data: &str) -> Result<Option<String>, String> {
    let (src, wrapped) = glisk::tab::source(text);
    let c = compile(&src).map_err(|ds| {
        let d = ds.into_iter().next().unwrap();
        let d = if wrapped { glisk::tab::unwrapped(d) } else { d };
        format!("{}:{} {}", d.at.line, d.at.col, d.msg)
    })?;
    let icon = glisk::bind::tab(&c, &json(data).unwrap(), None);
    icon.map(|n| glisk::tab::drawable(&n).map(|_| n.to_value().to_json())).transpose()
}

#[test]
fn a_tab_has_an_icon_of_its_own() {
    let src = "canvas 16 16 layer=\"tab\"\n  circle 8 8 6 color=(\"good\" if $state == \"done\" else \"accent\")\ntext $state\n";
    // not part of the widget; bound to its data, and drawn before there is any
    let shown = prepare(src, &json("{\"state\": \"done\"}").unwrap(), &Value::Null).map_err(|_| "bad").unwrap();
    assert!(!shown.tree.to_value().to_json().contains("circle"));
    assert!(drawing(src, "{\"state\": \"done\"}").unwrap().unwrap().contains("good"));
    assert!(drawing(src, "{}").unwrap().unwrap().contains("accent"));
    assert_eq!(drawing("text $a\n", "{}"), Ok(None));
    assert!(first_error("state a = 0\ncanvas 16 16 layer=\"tab\"\n  circle 8 8 a\ntoggle a \"x\"\n").contains("is a state"));
    assert!(first_error("column\n  canvas 16 16 layer=\"tab\"\n    circle 8 8 6\n").contains("not inside another element"));
    assert!(first_error("canvas 40 20 layer=\"tab\"\n  circle 8 8 6\ntext \"a\"\n").contains("small square"));
}

#[test]
fn a_drawing_given_to_a_tab() {
    // shapes alone, or one or two letters or digits
    assert!(drawing("rect 1 1 14 14 radius=3\nlabel 8 8 \"S\" align=\"center\"\n", "{}").unwrap().unwrap().contains("rect"));
    for t in ["R", "7b", "é", "e\u{301}", "字", "{", "\"", "\\"] {
        assert!(drawing(t, "{}").unwrap_or_else(|e| panic!("{t}: {e}")).unwrap().contains("label"), "{t}");
    }
    // a shape without a colour has none: the host's plain icon colour, beside one that has its own
    let mixed = drawing("circle 8 8 6 hollow\ncircle 8 8 2 color=\"good\"\n", "{}").unwrap().unwrap();
    assert_eq!(mixed.matches("color").count(), 1, "{mixed}");
    assert!(!mixed.contains("accent"));
    // what a tab cannot show says why, where it was written
    assert!(drawing("circle 8 8 6\ncircle 8 8 0.2\n", "{}").unwrap_err().starts_with("2:1 too small for a tab"));
    assert!(drawing("label 8 8 \"main\"\n", "{}").unwrap_err().contains("one or two characters"));
    assert!(drawing("circle 40 8 3\n", "{}").unwrap_err().contains("outside the icon"));
    assert!(drawing("picture \"a.png\" 0 0 16 16\n", "{}").unwrap_err().contains("not from a picture"));
    assert!(drawing("for i in range(0)\n  circle 8 8 6\n", "{}").is_err());
    // no picture characters: a fox, a person of three, a heart and a digit made pictures by a
    // selector, a flag, a keycap, a skin tone, a letter in a box, a plain symbol
    for t in ["\u{1F98A}", "\u{1F469}\u{200D}\u{1F4BB}", "\u{2764}\u{FE0F}", "1\u{FE0F}", "\u{1F1EE}\u{1F1F9}", "1\u{FE0F}\u{20E3}", "\u{1F44D}\u{1F3FD}", "\u{1F170}", "\u{2605}"] {
        for d in [t.to_string(), format!("label 8 8 \"{t}\"\n"), format!("canvas 16 16 layer=\"tab\"\n  label 8 8 \"{t}\"\ntext \"a\"\n")] {
            assert!(drawing(&d, "{}").unwrap_err().contains("picture character"), "{d}");
        }
        assert!(drawing("canvas 16 16 layer=\"tab\"\n  label 8 8 $t\n", &format!("{{\"t\": \"{t}\"}}")).unwrap_err().contains("picture character"));
        assert!(errors(&format!("canvas 40 40\n  label 8 8 \"{t}\"\n")).is_empty());
    }
    for broken in ["", "circle", "circle 8", "nonsense here", "path \"Z\"", "label 8 8 \"", "canvas 16 16 layer=\"tab\"\n"] {
        assert!(!matches!(drawing(broken, "{}"), Ok(Some(_))), "{broken}");
    }
}
