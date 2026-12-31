//! The two binders give the same tree: the Rust one (the command line, `glisk herdr`) and the
//! host's (the Herdr mod's runtime, mod/rt.js, run in Herdr and in web pages), on a shared corpus
//! of widgets, data, states and widths. Needs `node`; without it the test says so and passes.

use glisk::bind::Env;
use glisk::json::{parse as json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

fn with_parts(name: &str) -> String {
    let mut src = glisk::syntax::own_source(&std::fs::read_to_string(format!("../../library/{name}.glisk")).unwrap()).to_string();
    for part in glisk::syntax::uses(&src.clone()) {
        let p = std::fs::read_to_string(format!("../../library/{part}.glisk")).unwrap();
        src.push_str(&format!("\n{}\"{part}\"\n{}", glisk::syntax::PART_MARK, glisk::syntax::own_source(&p)));
    }
    src
}

/// Each case: a widget's source, its data, a state and how it is shown.
pub fn corpus() -> Vec<(String, String, Value, Value, Env)> {
    let mut out = Vec::new();
    let now = Some(1_790_000_000.0);
    let lib = ["bar-chart", "picture-grid", "before-after", "option-preview", "trend-line", "home-listings", "numbers-with-actions", "agent-status", "usage-limits", "usage-numbers", "pull-request", "diff-view", "diff"];
    // the library's widgets
    for name in lib {
        let src = with_parts(name);
        let data = json(&std::fs::read_to_string(format!("../../library/{name}.json")).unwrap()).unwrap();
        for (full, width) in [(false, None), (true, None), (true, Some(900.0)), (false, Some(300.0)), (false, Some(600.0))] {
            out.push((name.to_string(), src.clone(), data.clone(), json("{}").unwrap(), Env { now, full, width, height: None }));
        }
    }
    let states = [
        r#"{"all_files":true}"#,
        r#"{"side":true}"#,
        r#"{"wrapped":true}"#,
        r#"{"all_files":true,"side":true,"wrapped":true}"#,
        r#"{"all_files":true,"wrapped":true,"stop":3}"#,
        r#"{"stop":2,"picked":1}"#,
        r#"{"stop":"wrong kind"}"#,
    ];
    for name in ["diff", "pull-request"].into_iter().filter(|_| !lib.is_empty()) {
        let src = with_parts(name);
        let data = json(&std::fs::read_to_string(format!("../../library/{name}.json")).unwrap()).unwrap();
        for s in states {
            for width in [None, Some(700.0), Some(1400.0)] {
                out.push((format!("{name} {s}"), src.clone(), data.clone(), json(s).unwrap(), Env { now, full: true, width, height: None }));
            }
        }
    }
    // the language's corners, small
    let small = [
        ("numbers", "text \"{1 + 2 * 3} {7 / 2} {7 % 3} {1 / 0} {-(2)} {round(2.345, 2)} {round(-2.5)} {0.1 + 0.2}\"\ntext \"{max(3, 9, 4)} {min($xs)} {sum($xs)} {len($xs)} {max($none)}\"\n", r#"{"xs":[4,1.5,7],"none":[]}"#),
        ("text and compare", "text \"{$a == $b} {$a != 1} {$s == $q} {$n < $m} {not $e} {$e or $f} {$f and $g}\"\ntext \"{starts($s, $q)} {$miss} {$r.k} {$l[1]} {$l[9]} {$l[-1]} {$l[0.7]}\"\n", r#"{"a":1,"b":1.0,"s":"x1","n":12,"m":3,"e":false,"f":true,"g":false,"r":{"k":"rk"},"l":["a","b","t"],"miss":"","q":"x"}"#),
        ("strike", "for t in $todo\n  text t.name strike if t.done muted if t.done\ntext \"all done\" strike\n", r#"{"todo":[{"name":"cover the beds","done":true},{"name":"water the mint","done":false}]}"#),
        ("clip shrinks", "column\n  row gap=0\n    text \"\" fill\n    text $a mono small clip\n    text $b clip\n    text \"\" fill\n  row gap=4\n    text $a clip\n    bar 3\n", r#"{"a":"src/garden/frost_watch.rs and a much longer tail of the path","b":"beds/north/notes_on_the_cold.md here and there"}"#),
        ("wrap lines", "state n = 2\ncolumn\n  text $long white-space=\"normal\" max-lines=2\n  text $long mono white-space=\"normal\" max-lines=(n + 1)\n  text \"short\" white-space=\"normal\" max-lines=3\n  list m in $msgs height=200\n    text m white-space=\"normal\" max-lines=n\n", r#"{"long":"Frost tonight on the north beds, so cover the seedlings before dark and check the cold frame lids twice","msgs":["one short line","Frost tonight on the north beds, so cover the seedlings before dark and check the cold frame lids twice before going to bed tonight"]}"#),
        ("row overflow-x=\"auto\"", "state picked = \"\"\ncolumn gap=6\n  row overflow-x=\"auto\" gap=10\n    for c in $cols\n      column gap=4 width=200\n        text c.name strong\n        list t in c.cards height=120 selected=(picked == t) on_click: set picked = t\n          text t white-space=\"normal\"\n  row overflow-x=\"auto\"\n    text $long\n    bar 2\n", r#"{"cols":[{"name":"To sow","cards":["seed a","seed b with a long name that wraps over its lines"]},{"name":"Growing","cards":["bed 1"]},{"name":"Done","cards":[]}],"long":"a long line of text that goes on past the edge of the row"}"#),
        ("at a time", "state track = 0\nstate started = 1789999000\ncolumn\n  text \"playing {$tracks[track].name}\"\n  at started + $tracks[track].len set track = (track + 1) % len($tracks), started = now send \"next {track + 1}\"\n  if track > 0\n    at started + 5 run refresh\n", r#"{"tracks":[{"name":"rain on the beds","len":200},{"name":"thaw","len":30}]}"#),
        ("board drag", "state col = {}\nstate pick = \"\"\nrow overflow-x=\"auto\" gap=10\n  for k in $columns\n    column gap=4 width=200\n      text k.name strong\n      list c in filter($cards, (col[it.id] ?? it.col) == k.id) drag={id: c.id, from: k.id} height=120 selected=(pick == c.id)\n        on_click: set pick = c.id\n        on_drop: set col[ev.item.id] = k.id, pick = ev.item.id\n        text c.title\n", r#"{"columns":[{"id":"todo","name":"To sow"},{"id":"done","name":"Done"}],"cards":[{"id":"a","title":"Cover the beds","col":"todo"},{"id":"b","title":"Water the mint","col":"done"},{"id":"c","title":"Order seed","col":"todo"}]}"#),
        ("chips shorten", "list c in $log\n  row gap=4\n    for r in split(c.refs, \", \")\n      chip r\n    chip \"tag\" icon=\"star\" flex-shrink=0\n    text c.subject clip fill\n    text c.date muted small\n", r#"{"log":[{"refs":"HEAD -> feature/frost-alarm-for-the-north-beds, origin/feature/frost-alarm-for-the-north-beds","subject":"Cover the beds before dark","date":"10 months"},{"refs":"main","subject":"Water the mint","date":"2 days"}]}"#),
        ("pointer", "state px = 50\nstate py = 30\nstate lean = 0\ncanvas 100 60 on_point: set px = (ev.x if ev.over else 50), py = (ev.y if ev.over else 30)\n  circle 50 30 20 muted\n  circle 43 + (px - 50) / 12 28 + (py - 30) / 12 2.5\n  circle 57 + (px - 50) / 12 28 + (py - 30) / 12 2.5\nrow on_point: set lean = (ev.x if ev.over else 0)\n  text \"{round(lean * 100)}%\"\n", "{}"),
        ("image pan", "state picked = 0\ncolumn gap=8\n  image \"bench/images/{$pics[picked]}\" pan height=200\n  row gap=8\n    image \"bench/images/{$pics[0]}\" pan width=90 height=60\n    button \"next\" on_click: set picked = (picked + 1 if picked < len($pics) - 1 else picked)\n", r#"{"pics":["frost-beds.png","mint.png"]}"#),
        ("md", "state url = \"\"\ncolumn gap=4\n  for line in $lines\n    if starts(line, \"## \")\n      text substring(line, 3) strong\n    if not starts(line, \"## \")\n      text line md white-space=\"normal\" on_click: set url = ev.url\n  text \"{url}\" muted\n  list l in $lines height=200\n    text l md white-space=\"normal\"\n", r###"{"lines":["## Frost","Cover **the north beds** before *dark*, see [the guide](https://example.org/frost) or run `beds --cover` now; ~~mint~~ is fine and snake_case stays, 2 * 3 too.","***both*** and \\*not\\* and **open"]}"###),
        ("git lanes", "state pick = \"\"\nlist c in $log selected=(pick == c.hash) on_click: set pick = c.hash\n  row gap=6\n    canvas 3 1\n      for l in c.lanes\n        line l.x + 0.5 0 l.to + 0.5 1 accent\n      circle c.lane + 0.5 0.5 0.3 good\n    text c.subject clip fill\n    text c.date muted small\n", r#"{"log":[{"hash":"a1","lane":0,"lanes":[{"x":0,"to":0},{"x":1,"to":1}],"subject":"Cover the north beds","date":"2 h"},{"hash":"b2","lane":1,"lanes":[{"x":0,"to":0},{"x":1,"to":0}],"subject":"Merge frost alarm","date":"1 d"},{"hash":"c3","lane":0,"lanes":[{"x":0,"to":0}],"subject":"Water the mint","date":"3 d"}]}"#),
        ("gantt bars", "list t in $tasks\n  row gap=6\n    text t.name clip width=90\n    canvas 30 1 fill\n      rect t.start 0.2 t.days 0.6 accent radius=0.2\n      rect t.start 0.2 t.days * t.done 0.6 good\n", r#"{"tasks":[{"name":"Sow","start":0,"days":5,"done":1},{"name":"Cover the beds","start":4,"days":10,"done":0.4},{"name":"Harvest","start":18,"days":8,"done":0}]}"#),
        ("gantt arrows", "state picked = 0\nlist t, i in $tasks height=120 selected=(picked == i) on_click: set picked = i\n  row\n    text t.name clip width=110\n    text \"\" fill\n  canvas 30 layer=\"behind\" margin-left=110\n    for t, i in $tasks\n      rect t.start i + 0.2 t.days 0.6 accent radius=0.2\n    for d in $deps\n      line $tasks[d.from].start + $tasks[d.from].days d.from + 0.5 $tasks[d.to].start d.to + 0.5 muted\n      circle $tasks[d.to].start d.to + 0.5 0.3 muted\n", r#"{"tasks":[{"name":"Sow","start":0,"days":5},{"name":"Cover the beds","start":6,"days":10},{"name":"Water","start":2,"days":3},{"name":"Harvest","start":18,"days":8}],"deps":[{"from":0,"to":1},{"from":1,"to":3}]}"#),
        ("ordered walk and lookups", "state open = {}\nlet sizes = by($sizes, it.path)\nlist r in walk($tree, open[it.path] or it.key == \"Beds\", true, [it.kind != \"object\", lower(it.key)])\n  row gap=4\n    text \"{r.depth} {r.key}\" clip fill\n    if r.kind != \"object\"\n      text \"{sizes[substring(r.path, 1)].size ?? 0} B\" muted small\nfor x in sort($sizes, [it.size > 50, it.path])\n  text x.path\n", r#"{"tree":{"zeta.txt":1,"Beds":{"north.md":1,"a":{"x":1}},"alpha.txt":1,"src":{}},"sizes":[{"path":"zeta.txt","size":120},{"path":"alpha.txt","size":7},{"path":"Beds/north.md","size":42},{"path":"zeta.txt","size":1}]}"#),
        ("hidden named list", "state q = \"\"\nstate pick = \"b\"\nkey \"x\" set pick = sel.name\nif q == \"\"\n  list r in $rows as sel selected=(pick == r.name) on_click: set pick = r.name\n    text r.name\nelse\n  list r in filter($rows, contains(it.name, q)) as sel selected=(pick == r.name) on_click: set pick = r.name\n    text \"found {r.name}\"\n", r#"{"rows":[{"name":"a"},{"name":"b"}]}"#),
        ("fixed label", "canvas 4000 3000\n  label 10 10 \"a\" fixed\n  line 0 500 4000 500\n", "{}"),
        ("empty list at -1 beside a wrapped text", "state jump = -1\nstate q = \"zz\"\ncolumn\n  text \"picked\" small white-space=\"normal\" max-lines=3\n  list l in filter($log, contains(it, q)) scroll-to=jump\n    text l\n", r#"{"log":["a","b"]}"#),
        ("mark and walk true", "state q = \"\"\nlist r in walk($doc, true, q == \"\" or contains(lower(it.key), lower(q)))\n  text mark(r.key, \"E\") md clip fill\n", r#"{"doc":{"beds":{"north":1},"note":"*x*"}}"#),
        ("rows by place", "state v = {}\ncanvas 100 100 pan max-zoom=300 on_view: set v = ev\n  for c in $dots\n    circle c[0] c[1] 4 color=(\"bad\" if c[2] == \"red\" else \"good\")\ntext \"{get($dots[0], 0)} {v.x ?? 0}\"\n", r#"{"dots":[[10,20,"red"],[30,40,"green"]]}"#),
        ("arrows and dates", "canvas 100 50\n  line 0 0 50 25 arrow color=\"good\"\n  polyline [{x: 1, y: 2}, {x: 30, y: 40}] fixed arrow stroke=2\n  label 50 10 \"mid\" align=\"center\"\ntext \"{day(make_date(2026, 14, 0))} {weekday(make_date(2026, 12, 1))}\"\n", "{}"),
        ("lanes", "list r in lanes($log, it.h, it.p)\n  row gap=6\n    canvas r.width 1\n      for l in r.lines\n        line l.x1 l.y1 l.x2 l.y2 fixed stroke=2\n      circle r.col + 0.5 0.5 0.25\n    text \"{r.item.h} {r.col} {r.color} {r.width}\"\n", "{\"log\":[{\"h\":\"m\",\"p\":\"x b\"},{\"h\":\"b\",\"p\":[\"a\"]},{\"h\":\"x\",\"p\":\"a\"},{\"h\":\"a\",\"p\":\"\"},{\"h\":\"z\",\"p\":null}]}"),
        ("popover", "state menu = true\nstate picked = \"\"\ncolumn gap=8\n  row gap=6\n    popover menu on_click: set menu = false\n      button \"more\" on_click: set menu = not menu\n      for x in $more\n        button x on_click: set picked = x, menu = false\n    popover not menu\n      text \"closed\"\n      text \"never\"\n  text \"picked {picked}\"\n", r#"{"more":["Later","Spam"]}"#),
        ("stack", "state sel = \"\"\ncolumn gap=0 height=120\n  stack fill\n    row fill gap=0\n      for d in $days\n        column fill border-right-width=1 border-color=\"border\" on_click: set sel = d\n          text d small\n    column gap=2 padding-top=18\n      row gap=0 height=14\n        row flex=1 min-width=0\n        text $event small clip flex=3 min-width=0 background-color=\"accent\" border-radius=3 padding-left=3\n        row flex=3 min-width=0\n  stack width=120 on_click: set sel = \"box\"\n    text \"base\"\n    text \"badge\" small\n", r#"{"days":["16","17","18","19","20","21","22"],"event":"Conference"}"#),
        ("clicked rows", "state tab = 0\ncolumn gap=8\n  row gap=2\n    for t, i in $tabs\n      row gap=6 padding=6 border-bottom-width=2 border-color=(\"accent\" if tab == i else \"transparent\") on_click: set tab = i\n        text t.name\n        chip \"{t.n}\"\n  column on_click: set tab = 0 send \"home\"\n    text \"home\"\n", r#"{"tabs":[{"name":"Inbox","n":3},{"name":"Done","n":12}]}"#),
        ("flat and numbers", "for c in flatten(map($cols, it.cards))\n  text \"{c.t} {abs(-2.5)} {sqrt(2)} {sqrt(-1)} {7 % 3}\"\ntext \"{len(flatten([[1, 2], [3], []]))}\"\n", r#"{"cols":[{"cards":[{"t":"a"},{"t":"b"}]},{"cards":[{"t":"c"}]}]}"#),
        ("walk parents and get", "state open = {}\nbutton \"reset\" on_click: set open = {}\nlist r in walk($doc)\n  text \"{r.parent} {r.path} {string(get($doc, r.path))} {get($doc, \"/nope/1\") ?? \"none\"}\" clip\n", r#"{"doc":{"beds":[{"name":"frost","n":2}],"a/b":{"c~d":true}}}"#),
        ("walk's hit counts the matches", "state q = \"fro\"\nlet rows = walk($doc, false, contains(lower(it.key), lower(q)))\ntext \"{count(rows, it.hit)} of {len(rows)}\"\nfor r in rows\n  text \"{r.key} {r.hit}\"\n", r#"{"doc":{"beds":{"north":{"frost":1},"frosty":2},"mulch":3}}"#),
        ("scroll pan state", "state p = 3\nlist r in $rows scroll-width=40 scroll-from=10 pan=p on_scroll: set p = ev.pan\n  row\n    text r sync-scroll\n", r#"{"rows":["frost on the north beds","mulch"]}"#),
        ("string of a number", "text string($r)\ntext \"{$r}\"\ntext string(3)\ntext string(1 / 3)\n", r#"{"r":0.6180339887}"#),
        ("button fill", "state a = 0\nrow\n  button \"Go\" fill on_click: set a = 1\n  button \"Stop\" on_click: set a = 2\n", "{}"),
        ("pack in lanes", "list r in pack($ev, it.s, it.e)\n  text \"{r.item.name} lane {r.lane} of {r.of} ({r.lanes})\"\n", r#"{"ev":[{"name":"frost","s":9,"e":11},{"name":"water","s":10,"e":12},{"name":"mulch","s":11,"e":13},{"name":"seed","s":10.5,"e":10.5},{"name":"rake","s":14,"e":15}]}"#),
        ("fns", "state q = \"e\"\nfn tone(lv) = \"bad\" if lv == \"ERROR\" else \"warn\" if lv == \"WARN\" else \"muted\"\nfn holds(xs, t) = count(xs, it == t) > 0\nfn shout(s) = upper(s) + \"!\"\nfn tag(x, q) = shout(x.name) if holds(x.tags, q) else x.name\nfor r in filter($rows, holds(it.tags, \"a\") or contains(it.name, q))\n  text \"{tag(r, \"b\")} {tone(r.level)}\"\n", r#"{"rows":[{"name":"frost","level":"ERROR","tags":["a","b"]},{"name":"mulch","level":"WARN","tags":["a"]},{"name":"seed","level":"INFO","tags":[]},{"name":"rake","level":"INFO","tags":["c"]}]}"#),
        ("let in a canvas", "canvas 100 100\n  let k = 2\n  for c in $cs\n    let r = c.r * k\n    circle c.x c.y r\n    label c.x c.y \"{r}\"\n", r#"{"cs":[{"x":10,"y":10,"r":3},{"x":50,"y":40,"r":5}]}"#),
        ("text joined with +", "text $n + \" bed\"\ntext \"[\" + string($k + 1) + \"]\"\ntext $k + 1\ntext $k + \" beds\"\n", r#"{"n":"x","k":3}"#),
        ("a list's click after its height", "state p = \"\"\nlist b in $beds height=100 selected=(p == b)\n  on_click: set p = b\n  on_move: set p = b\n  text b\n", r#"{"beds":["a","b"]}"#),
        ("string of anything", "text \"[{string($n)}]\"\ntext string($l)\ntext string($o)\ntext string(2.5)\n", r#"{"n":null,"l":[1,"a",null],"o":{"b":1,"a":[true]}}"#),
        ("fixed decimals", "for x in $a\n  text \"{fixed(x, 1)}|{fixed(x, 0)}|{fixed(x, 2)}\"\n", r#"{"a":[1,1.8,0.05,-0.04,12.345,2.5,-2.5]}"#),
        ("walk with one match for both", "state q = \"\"\nstate open = {}\nlist r in walk($doc, open[it.path], q == \"\" or contains(lower(it.key), lower(q)))\n  text \"{r.depth} {r.key}\"\n", r#"{"doc":{"beds":{"north":{"frost":1},"south":2},"mulch":3}}"#),
        ("a row of its own height in a list", "list x in $a\n  row gap=8 height=44\n    text x\n", r#"{"a":["frost","beds"]}"#),
        ("markdown blocks", "list b in md_blocks($lines)\n  row gap=4\n    text \"{b.kind} {b.level} {b.lang ?? \"\"} {b.done ?? \"\"} {b.header ?? \"\"} {b.number ?? \"\"} {join(b.cells ?? [], \"/\")} {join(b.align ?? [], \"/\")}\" mono small\n    text b.text clip fill code=(b.lang ?? \"\")\n", r#####"{"lines":["# Field notes","","Some *words*.","## Beds","- [x] water","  - [ ] cover the frost bed","* north","12. sow","> a quote","---","```py","def area(w): return w * 2","```","| Bed | Plants |","|---|---:|","| north | 12 |","#### small","####nohead","| a | b | c |","|:-:|:--|--:|","| 1 | 2 | 3 |"]}"#####),
        ("justified rows", "for r in justify($pics, it.w / it.h, 400, 100, 6)\n  row gap=6\n    for c in r.items\n      image c.item.path width=(c.w) height=(c.h)\n", r#"{"pics":[{"path":"a.png","w":400,"h":300},{"path":"b.png","w":200,"h":300},{"path":"c.png","w":1600,"h":900},{"path":"d.png","w":300,"h":300},{"path":"e.png","w":0,"h":0},{"path":"f.png","w":640,"h":480}]}"#),
        ("floor ceil tab", "text \"{floor(2.5)} {ceil(-0.5)} {floor(-1.5)}\\t{max($lines, len(it))}\"\n", r#"{"lines":["ab","abcd"]}"#),
        ("measured chips", "for k in $cards\n  column gap=4 width=200\n    let n = fit(map(k.tags, measure(it, \"small\") + 16), 2 * 200 - 40, 4)\n    row gap=4 flex-wrap=\"wrap\"\n      for t in take(k.tags, n)\n        chip t\n      if len(k.tags) > n\n        chip \"+{len(k.tags) - n}\"\n    text \"{measure(k.title)} {measure(k.title, \"big strong\")} {measure(k.title, \"mono\")}\"\n", r#"{"cards":[{"title":"frost cover","tags":["garden","frost","north bed","urgent","winter","tools","tarp","stakes"]},{"title":"seeds ßé","tags":["spring","beans"]}]}"#),
        ("drawing", "state strokes = []\ncolumn gap=6\n  text \"{count(strokes)} lines\"\n  canvas 400 300 on_draw: set strokes = strokes + [ev.points]\n    polyline $outline stroke=3\n    for s in strokes\n      polyline s stroke=3\n", r#"{"outline":[{"x":10,"y":20},{"x":60,"y":80},{"x":120,"y":40}]}"#),
        ("canvas pictures", "state picked = \"\"\ncanvas 400 300 pan\n  for p in $pics\n    picture p.file p.x p.y 160 150 on_click: set picked = p.name\n    label p.x p.y + 165 p.name\n", r#"{"pics":[{"file":"beds/frost.png","x":20,"y":20,"name":"frost bed"},{"file":"/data/north.jpg","x":220,"y":60,"name":"north"}]}"#),
        ("canvas fills", "column gap=6\n  text \"beds\"\n  canvas 400 300 fill pan\n    circle 200 150 40\n  text \"under\" muted\n", "{}"),
        ("picture fills", "column gap=6\n  text \"beds\"\n  image \"a.png\" pan fill height=100\n  text \"under\" muted\n", "{}"),
        ("canvas zoom", "state z = 150\ncolumn gap=6\n  text \"fit\" if z == 0 else \"{z}%\"\n  canvas 400 300 pan zoom=z on_view: set z = ev.zoom\n    circle 200 150 40\n", "{}"),
        ("walk previews", "state q = \"fro\"\nlist r in walk($doc, it.depth < 1, contains(lower(it.key), q) or contains(lower(string(it.value)), q))\n  row gap=6\n    text replace(r.key, q, \"=={q}==\") clip fill md\n    text r.preview if r.kids > 0 else string(r.value) muted clip\n    text r.dotted mono small\n", r#"{"doc":{"beds":[{"name":"frost bed","plants":12,"notes":"cover them when the frost comes in the night"},{"name":"north","plants":3}],"odd key":{"frost":true,"a\"b":[]},"empty":{}}}"#),
        ("copy", "state pick = \"\"\nlist r in $rows on_click: set pick = r.path copy r.path\n  row gap=6\n    text r.path fill\n    button \"copy\" on_click: copy r.value\n", r#"{"rows":[{"path":"rows[3].label","value":"frost"}]}"#),
        ("local time", "text \"{clock(local($ts))} {day(local($ts))} {weekday(local($ts))}\"\n", r#"{"ts":1795990742}"#),
        ("records from several commands", "column\n  for c in [{name: \"Tokyo\", t: $tokyo}, {name: \"London\", t: $london}]\n    row gap=6\n      text c.name width=64\n      text \"{c.t.h}:{c.t.m}\" mono\nlist c in [$tokyo, $london]\n  text \"{c.h}\" mono\n", r#"{"tokyo":{"h":"09","m":"00"},"london":{"h":"01","m":"00"}}"#),
        ("own colours", "canvas 4 2\n  for l, i in [0, 1, 2, 3]\n    line i + 0.5 0 i + 0.5 2 color=(\"blue\" if i == 0 else \"purple\" if i == 1 else \"cyan 60%\" if i == 2 else \"warn\")\n  circle 0.5 1 0.3 color=\"blue\"\nrow gap=8\n  text \"lane\" color=\"cyan\"\n  bar 40 fill max=100 color=\"purple\"\n", "{}"),
        ("random", "let order = sort($tracks, random(\"7{it}\"))\ncolumn\n  text \"{round(random(3), 4)} {round(random(\"frost\"), 4)} {round(random(\"é→🌱\"), 4)} {round(random(1.5), 4)}\"\n  for t in order\n    text t\n", r#"{"tracks":["beds","frost","seeds","rain","mint"]}"#),
        ("control padding", "state x = 0\nrow gap=0\n  for d in [\"11\", \"17\"]\n    column width=28\n      button d padding-left=0 padding-right=0 on_click: set x = 1\n  chip \"frost\" padding=2\n  chip \"beds\" padding-left=12\n", "{}"),
        ("sort on a list of numbers", "for x in sort($xs, [it.a, it.a - it.b])\n  text \"{x.a} {x.b}\"\nfor x in sort($xs, [it.a, -it.b], desc)\n  text \"{x.a} {x.b}\"\n", r#"{"xs":[{"a":10,"b":1},{"a":9,"b":1},{"a":9,"b":12},{"a":-2,"b":0},{"a":100,"b":3},{"a":9,"b":2}]}"#),
        ("zoom capped at world scale", "state z = 0\ncanvas 2000 1000 pan zoom=z max-zoom=800 world\n  on_view: set z = ev.zoom\n  circle 10 10 5\ncanvas 20 10 pan zoom=z max-zoom=400\n  on_view: set z = ev.zoom\n  circle 1 1 1\n", r#"{}"#),
        ("else if and lists", "state desc = true\nstate key = \"name\"\nlet byName = sort($ps, it.name)\nlet byCpu = sort($ps, -it.cpu)\nlet rows = reverse(byName) if key == \"name\" and desc else byName if key == \"name\" else byCpu\nif len(rows) == 0\n  text \"none\"\nelse if key == \"cpu\"\n  text \"by cpu\"\nelse if desc\n  text \"by name, last first\"\nelse\n  text \"by name\"\nlist r in rows\n  text r.name\n", r#"{"ps":[{"name":"frost","cpu":2},{"name":"beds","cpu":9}]}"#),
        ("when", "state n = 3\nstate m = 0\nwhen n >= 3 set m = m + 1\nwhen n > 9 set m = 0\nrow gap=8\n  button \"+\" on_click: set n = n + 1\n  text \"n {n} m {m}\"\n", "{}"),
        ("image zoom", "state z = 150\ncolumn gap=4\n  text \"fit\" if z == 0 else \"{z}%\"\n  image $pic pan pixels $w $h height=200 zoom=z on_view: set z = ev.zoom\n", r#"{"pic":"beds.png","w":3000,"h":2000}"#),
        ("image clicks", "state pick = -1\ncolumn gap=4\n  text \"picked {pick}\"\n  list g in [\"grid\"] height=300\n    column gap=4\n      for r in [0, 1]\n        row gap=4\n          for c in [0, 1, 2]\n            image $pics[c] width=80 height=60 on_click: set pick = r * 3 + c\n  image $pics[0] width=80 height=60 on_click: set pick = 99 run open $pics[0]\n", r#"{"pics":["beds.png","frost.png","seeds.png"]}"#),
        ("gantt scrolls", "list h in [0]\n  row gap=0\n    text \"Task\" width=110\n    text join(map($days, substring(it, 8, 10)), \" \") mono small fill sync-scroll\nlist t, i in $tasks height=120 scroll-width=90\n  row gap=0\n    text t.name clip width=110\n    canvas 90 1 fill\n      rect t.start * 3 0.2 t.days * 3 0.6 accent\n  canvas 90 layer=\"behind\" margin-left=110\n    for d in $deps\n      line ($tasks[d.from].start + $tasks[d.from].days) * 3 d.from + 0.5 $tasks[d.to].start * 3 d.to + 0.5 muted\n", r#"{"days":["2026-03-01","2026-03-02","2026-03-03"],"tasks":[{"name":"Sow","start":0,"days":5},{"name":"Cover the beds","start":6,"days":10},{"name":"Harvest","start":18,"days":8}],"deps":[{"from":0,"to":1},{"from":1,"to":2}]}"#),
        ("time", "text \"{when($t)} {when($ms)} {when($soon)} {when(0)} {past($t)} {past($soon)}\"\n", r#"{"t":1789990000,"ms":1789990000000,"soon":1790009000}"#),
        ("loops", "for x, i in $xs\n  row gap=2\n    text \"{i}:{x.name}\" strong if x.on muted if not x.on\n    bar x.v\n    for y in x.kids\n      dot\nbar 30\nchart $vs kind=\"bars\"\nchart $vs kind=\"line\" max=10\n", r#"{"xs":[{"name":"a","on":true,"v":3,"kids":[1,2]},{"name":"b","on":false,"v":7,"kids":[]}],"vs":[1,5,2]}"#),
        ("list", "state sel = 1\nlist x, i in $xs height=200 selected=(i == sel) scroll-to=sel on_click: set sel = i\n  row\n    text x.t white-space=\"normal\"\n    bar x.v\n", r#"{"xs":[{"t":"one two three four five six seven eight nine ten eleven twelve","v":1},{"t":"short","v":4}]}"#),
        ("input", "state q = \"fr\"\nstate added = \"\"\nstate n = 0\ncolumn\n  row gap=8\n    input \"Filter…\" value=q\n      on_input: set q = ev.value\n      on_enter: set added = q, q = \"\" send \"add {q}\"\n    input \"Note\" value=added width=120 on_input: set added = ev.value\n  input \"Plain <&>\" value=added on_input: set added = ev.value\n  input \"Go\" value=q\n    on_input: set q = ev.value\n    on_enter: run go q, n\n  text \"{added}|{q}\"\n  for p in filter($plants, contains(lower(it), lower(q)))\n    text p\n", r#"{"plants":["Fern","Frost grass","Rose"]}"#),
        ("lists either way", "for w in split($s, \"|\") if contains($s, \"|\") else split(\"x#y\", \"#\")\n  text \"{w}\\{\\}\"\nfor p in $ps if len($ps) > 0 else $qs\n  text p.n\n", r#"{"s":"a|b","ps":[],"qs":[{"n":"rose"}]}"#),
        ("click if", "state picked = \"\"\nlist r, i in $rows selected=(r.hash == picked) on_click: set picked = r.hash send \"show {r.hash}\" if r.hash != \"\"\n  text \"{r.hash} {r.line}\"\nbutton \"go\" on_click: set picked = \"x\" if picked == \"\"\nbutton \"both\" on_click: set picked = (\"a\" if picked == \"\" else \"b\") expand if picked != \"b\"\nkey \"x\" set picked = \"\" if picked != \"\"\n", r#"{"rows":[{"hash":"a1","line":"* fix"},{"hash":"","line":"|"},{"hash":"b2","line":"* frost"}]}"#),
        ("follow", "column\n  list l in $xs follow height=60\n    text l\n  list l in $xs follow\n    text l\n", r#"{"xs":["a","b","c","d","e"]}"#),
        ("selected row for keys", "state cur = \"b\"\nstate done = {}\nlist t, i in $todo as sel selected=(cur == t.id) on_click: set cur = t.id\n  text t.name\nkey \"x\" \"done\" set done[sel.id] = true\nkey \"d\" \"drop\" send \"drop {sel.id} {sel.name}\"\nkey \"n\" \"next\" set cur = \"b\"\ntext \"{cur}\"\n", r#"{"todo":[{"id":"a","name":"Water"},{"id":"b","name":"Cover"},{"id":"c","name":"Check"}]}"#),
        ("no selected row for keys", "state cur = \"\"\nstate done = {}\nlist t, i in $todo as sel selected=(cur == t.id) on_click: set cur = t.id\n  text t.name\nkey \"x\" \"done\" set done[sel.id] = true\nkey \"d\" \"drop\" send \"drop {sel.id} {sel.name}\"\nkey \"n\" \"next\" set cur = \"b\"\ntext \"{cur}\"\n", r#"{"todo":[{"id":"a","name":"Water"},{"id":"b","name":"Cover"},{"id":"c","name":"Check"}]}"#),
        ("missing map keys", "state flip = {}\nstate n = {}\nfor t in $todo\n  text \"{t.id != \"a\"} ne={(t.id == \"a\") != flip[t.id]} eq={false == flip[t.id]} n0={n[t.id] == 0} s={n[t.id] == \"\"} lt={n[t.id] < 1}\"\n  button \"flip\" on_click: set flip[t.id] = not flip[t.id]\n", r#"{"todo":[{"id":"a","name":"Water"},{"id":"b","name":"Cover"}]}"#),
        ("walk match", "state q = \"ro\"\nlist r in walk($garden, false, contains(lower(string(it.key)), q) or contains(lower(string(it.value)), q))\n  text \"{r.depth} {r.path} {r.open}\"\n", r#"{"garden":{"beds":[{"plant":"Roses","frost":true},{"plant":"Ferns","rows":3}],"shed":{"tools":["rake","hoe"]},"notes":"cover the roses"}}"#),
        ("text box of lines", "state body = \"roses\\nferns\"\ncolumn gap=6\n  input \"Notes\" value=body lines=4 on_input: set body = ev.value\n  text \"{len(split(body, \"\\n\"))}\"\n", "{}"),
        ("hover", "state over = \"\"\nstate n = 0\ncolumn gap=6\n  row gap=6 on_hover: set over = (\"help\" if ev.over else \"\")\n    text \"Help\"\n  list t, i in $todo\n    on_click: set n = i\n    on_hover: set over = (t.id if ev.over else \"\")\n    text \"{t.name} {over == t.id}\"\n  column on_hover: set n = (7 if ev.over else 0)\n    text \"{over} {n}\"\n", r#"{"todo":[{"id":"a","name":"Water"},{"id":"b","name":"Cover"}]}"#),
        ("drag between lists", "state col = {}\nrow gap=8\n  list c in filter($todo, col[it.id] != \"done\") drag=c.id on_drop: set col[ev.item] = \"todo\" send \"todo {ev.item} {ev.index}\"\n    text c.name\n  list c in filter($todo, col[it.id] == \"done\") drag=c.id on_drop: set col[ev.item] = \"done\"\n    text c.name\n", r#"{"todo":[{"id":"a","name":"Water"},{"id":"b","name":"Cover"}]}"#),
        ("canvas", "state bed = \"\"\ncolumn gap=6\n  text \"{bed}\"\n  canvas 200 100 pan\n    rect 0 0 200 100 muted radius=6\n    for b in $beds\n      rect b.x b.y 40 20 good if b.frost on_click: set bed = b.name\n      label b.x b.y + 30 b.name\n    line 0 50 200 50 warn stroke=2\n    circle 100 50 8 hollow stroke=3\n    path \"M10 90 L 30,70 Q 40 60 50 70 C 60 80 70 80 80 70 Z\"\n    path \"M 1 2 L\"\n    poly $beds bad\n", "{\"beds\": [{\"name\": \"roses\", \"x\": 10, \"y\": 10, \"frost\": true}, {\"name\": \"ferns\", \"x\": 120, \"y\": 40, \"frost\": false}]}"),
        ("bar click", "state pos = 0\ncolumn gap=6\n  bar 30 good max=120 on_seek: set pos = round(ev.at * 120)\n  bar 5 max=10 on_seek: set pos = 1\n  text \"{pos}\"\n", "{}"),
        ("rail", "column gap=6\n  for c in $todo\n    row gap=8\n      dot accent hollow if c.id == \"a\" rail\n      text c.name fill white-space=\"normal\"\n  text \"break\"\n  row\n    dot rail\nlist c in $todo\n  row gap=8\n    dot good rail\n    text c.name\n", r#"{"todo":[{"id":"a","name":"Water"},{"id":"b","name":"Cover"},{"id":"c","name":"Check"}]}"#),
        ("row controls", "state cur = \"\"\nstate opened = \"\"\nstate done = {}\nlist t in $todo selected=(cur == t.id)\n  on_click: set opened = t.id\n  on_move: set cur = t.id if t.id != \"c\"\n  row gap=6\n    button \"✓\" if done[t.id] else \"○\" on_click: set done[t.id] = not done[t.id]\n    text t.name fill\n    button \"open\" on_click: set opened = t.id send \"open {t.id}\" if t.id != \"b\"\ntext \"{cur} {opened}\"\n", r#"{"todo":[{"id":"a","name":"Water"},{"id":"b","name":"Cover"},{"id":"c","name":"Check"}]}"#),
        ("buttons", "state lit = false\nstate n = 0\ncolumn\n  image $p width=80\n  text $p\n  button \"go {n}\" selected=(n > 0) on_click: set n = n + 1\n  button \"tell\" on_click: send \"hello {n}\"\n  toggle lit \"Switch\"\n  chip \"c\" icon=\"check\"\n  icon check width=20\n  key \"tab\" \"next\" set n = n + 1\n  key \"]\" set n = 0\n  button \"open\" on_click: expand\n", r#"{"p":"a.png"}"#),
    ];
    // the functions, with their edge cases
    let functions = r#"state open = {}
for j in sort($jobs, it.cpu, desc)
  text "{j.name} {j.cpu}"
for j in sort($jobs, it.name)
  text j.name
for j in sort($jobs, it.cpu)
  text j.name
for j in filter($jobs, it.state == "running")
  text j.name
text count($jobs)
text count($jobs, it.cpu > 2)
text index($jobs, it.name == "c")
text index($jobs, it.name == "zz")
for g in group($jobs, it.state)
  text "{g.key}: {g.count}"
  for j in g.items
    text j.name
text "{sum($jobs, it.cpu)} {max($jobs, it.cpu)} {min($jobs, it.cpu)} {max($nums)} {min($none)} {sum($none)}"
for j in unique($jobs, it.cpu)
  text j.name
for w in unique($words)
  text w
text join(reverse(take($words, 2)), "-")
text join(skip($words, 1), "+")
text join(take($words, -3), "+")
text join(slice($words, 1, 99), ",")
for w in split($csv, ",")
  text "[{w}]"
text join(split($s, ""), "|")
text "[{trim($s)}] [{lower($s)}] [{upper($s)}] {len($s)} {len($words)} {contains($s, $q)} {starts($s, $q)} {ends(trim($s), $q)}"
for k in keys($rec)
  text k
for e in entries($rec)
  text "{e.key}={e.value}"
text "{has($words, $q)} {has($words, $s)}"
text "{replace($s, $q, $s2)} {replace($s, $empty, $s2)} [{substring($s, 2, 7)}] [{substring($s, 5)}] [{substring($s, 9, 3)}]"
text "{pad(7, 3, $zero)} {pad($q, 4)} {pad($s2, 1)} {number($n)} {number($s)} {string(3.5)}"
text "{date($when)} {day(date($when))} {clock(date($when))} {weekday(date($when))} {date($bad)} {day(date($leap) + days(1))} {weekday(0)} {date($local)} {date($frac)} {day(-1)}"
for r in tree_rows($tree, it.children)
  text "{r.depth} {r.id} {r.kids} {r.open}"
for r in tree_rows($tree, it.children, open[it.id])
  button r.id on_click: set open[r.id] = not open[r.id]
text "{width} {height} {now}"
text "{len(filter($jobs, contains(it.name, $q)))} {count(group($jobs, it.cpu))}"
"#;
    let fdata = r#"{"jobs":[{"name":"b","cpu":3,"state":"running"},{"name":"a","cpu":10,"state":"done"},{"name":"c","cpu":3,"state":"running"},{"name":"é","cpu":-1.5,"state":"idle"},{"name":"B","cpu":3,"state":"running"}],
      "nums":[2,9,-4],"none":[],"s":"  Hello, World é  ","csv":"a,b,,c","words":["x","y","x","z"],"rec":{"b":1,"a":"two","ä":true,"B":null},
      "q":"l","s2":"L","empty":"","zero":"0","n":"12.5","when":"2026-11-28T10:30:00+01:00","bad":"2026-13-01","leap":"2024-02-28","local":"2026-11-28 23:59","frac":"2026-11-28T00:00:01.25Z",
      "tree":[{"id":"src","children":[{"id":"main.rs","children":[]},{"id":"lib","children":[{"id":"x.rs","children":[]}]}]},{"id":"README","children":[]}]}"#;
    for (state, height) in [("{}", None), (r#"{"open":{"src":true,"lib":true}}"#, Some(500.0)), (r#"{"open":{"lib":true}}"#, Some(0.0))] {
        for width in [None, Some(320.0)] {
            out.push(("functions".to_string(), functions.to_string(), json(fdata).unwrap(), json(state).unwrap(), Env { now, full: false, width, height }));
        }
    }
    out.push(("functions, no clock".to_string(), functions.to_string(), json(fdata).unwrap(), json("{}").unwrap(), Env { now: None, full: true, width: None, height: None }));
    // code colouring, in each language diff-js knows, and cut as wrapped rows are
    let code = "list l in $lines scroll-width=120\n  row gap=8\n    text l.n mono width=32\n    text l.text mono fill clip sync-scroll code=l.path white-space=(\"normal\" if l.n > 6 else \"nowrap\")\nfor l in $lines\n  text l.text code=l.path\n";
    let long = "x".repeat(2100);
    let lines = [
        ("src/a.rs", r#"    let low = Frost::new("a\"b", 2.5) // a comment"#),
        ("a.ts", "export async function go(x: Map<string, number>) { return `t${x}` /* note */ }"),
        ("a.py", "def f(self): return None if x else 'é' # done"),
        ("a.go", "func (s *S) Go() error { return nil }"),
        ("a.c", "  * the middle of a block comment"),
        ("Makefile", "build: ; echo \"hi\" # make"),
        ("a.css", ".a { color: red !important } /* c */"),
        ("a.json", r#"{"a": true, "b": [1, 2.5e3], "c": null}"#),
        ("a.toml", "name = \"unclosed"),
        ("a.txt", "plain text, no language"),
        ("src/b.rs", "    let ünï = Some(Vec::<u8>::with_capacity(16)); let long_line_that_wraps = format!(\"{} and {}\", ünï.len(), \"more words here to wrap\");"),
        ("src/c.rs", long.as_str()),
        // wide letters: split by their widths (1 and 1.25 em), not counted as 0.6 em ones
        ("notes.md", "霜の予報を毎朝読んで、その日のノートに書きます。苗を守るために 🌱🌱🌱 then plain words after them, wrapped"),
    ];
    let ldata = Value::obj(vec![("lines", Value::List(lines.iter().enumerate().map(|(i, (p, t))| Value::obj(vec![("n", Value::Num(i as f64)), ("path", Value::s(*p)), ("text", Value::s(*t))])).collect()))]);
    for width in [None, Some(300.0), Some(700.0)] {
        out.push(("code".to_string(), code.to_string(), ldata.clone(), json("{}").unwrap(), Env { now, full: true, width, height: None }));
    }
    // walk: any JSON value as rows
    let walk_src = r#"state open = {} kept
for r in walk($doc, open[it.path] or it.depth == 0)
  text "{r.depth} {r.key}={r.value} {r.kind} {r.kids} {r.path} {r.open}"
for r in walk($doc)
  text "{r.path}"
text "{len(walk($n))} {len(walk($l))} {count(walk($doc), it.kind == "null")}"
"#;
    let walk_data = r#"{"doc":{"name":"garden","beds":[{"plant":"fern","ok":true},{"plant":"rose","water":null},[]],"a/b":{"x~y":1.5,"é":{},"B":[[1,[2,{"z":"deep"}]]]},"":0},"n":7,"l":[null,"x",[3]]}"#;
    for state in ["{}", r#"{"open":{"/beds/1":true,"/a~1b/B":true,"/a~1b/B/0":true}}"#] {
        out.push(("walk".to_string(), walk_src.to_string(), json(walk_data).unwrap(), json(state).unwrap(), Env { now, full: false, width: None, height: None }));
    }
    // long lists: the host keeps list functions' results and the item's own values per list,
    // so the same widget bound under other states must give what the Rust binder gives
    let long_src = r#"state dbg = true
state err = true
state q = ""
text "{count($lines, (substring(it.t, 0, 1) == "D" and dbg) or (substring(it.t, 0, 1) == "E" and err))} {index($lines, trim(substring(it.t, 2)) == "x77")}"
text "{sum($lines, it.n)} {max($lines, len(it.t) + (1 if dbg else 0))} {count(unique($lines, substring(it.t, 0, 1)))}"
for g in group(filter($lines, contains(it.t, q)), substring(it.t, 0, 1))
  text "{g.key} {g.count} {g.items[0].t}"
for l in take(sort(filter($lines, (substring(it.t, 0, 1) == "D") == dbg), it.n % 7, desc), 5)
  text "{l.n} {l.t}"
for l in take(filter($lines, count(filter($lines, it.n < 3)) > 2 and it.n % 50 == 0), 3)
  text l.t
"#;
    let long_data = Value::obj(vec![("lines", Value::List((0..300).map(|i| Value::obj(vec![("n", Value::Num(i as f64)), ("t", Value::s(format!("{} x{i}", ["D", "I", "W", "E"][i % 4])))])).collect()))]);
    for state in ["{}", r#"{"dbg":false}"#, r#"{"dbg":false,"err":false,"q":"x1"}"#, r#"{"q":"x1"}"#] {
        out.push(("long lists".to_string(), long_src.to_string(), long_data.clone(), json(state).unwrap(), Env { now, full: false, width: None, height: None }));
    }
    // the same lists fetched again with some lines changed and some added: rt.js takes over
    // what it worked out for the lines still there (a new array, equal items)
    let changed = Value::obj(vec![("lines", Value::List((0..320).map(|i| Value::obj(vec![("n", Value::Num((i % 300) as f64)), ("t", Value::s(if i % 37 == 5 { format!("E changed{i}") } else { format!("{} x{}", ["D", "I", "W", "E"][i % 4], i % 300) }))])).collect()))]);
    for state in ["{}", r#"{"dbg":false}"#, r#"{"q":"x1"}"#] {
        out.push(("long lists fetched again".to_string(), long_src.to_string(), changed.clone(), json(state).unwrap(), Env { now, full: false, width: None, height: None }));
    }
    // a long list sorted by texts with ties, both ways (rt.js sorts them with the engine's own sort)
    let sort_src = "state d = false\nfor x in sort($xs, it.k, desc) if d else sort($xs, it.k)\n  text \"{x.k}{x.i}\"\n";
    let sort_data = Value::obj(vec![("xs", Value::List((0..300).map(|i| Value::obj(vec![("k", Value::s(["ab", "a", "b", "", "abc", "B"][(i * 7) % 6])), ("i", Value::Num(i as f64))])).collect()))]);
    for state in ["{}", r#"{"d":true}"#] {
        out.push(("long sort".to_string(), sort_src.to_string(), sort_data.clone(), json(state).unwrap(), Env { now, full: false, width: None, height: None }));
    }
    // values made in the widget: records, lists, list states, map/merge/concat, `??`, named
    // items with `it` the outer item, `let` in the widget and in a loop
    let made_src = r#"state added = []
state q = ""
let beds = map($beds, b => merge(b, {open: count(b.plants, not it.frost)}))
let all = $extra ?? []
column gap=6
  input "New plant…" value=q
    on_input: set q = ev.value
    on_enter: set added = added + [{name: q, frost: false}], q = ""
  text "{len(beds)} beds, {len(added) + len(all)} added"
  for b in beds
    let names = map(b.plants, p => upper(p.name))
    row gap=6
      text b.name strong
      text "{b.open} open" muted
      text join(names, ", ")
  list a in concat(added, [{name: "seed", frost: true}])
    text "{a.name} {a.frost}"
  text join(map(filter($beds, count(it.plants, p => p.frost or it.name == "South") > 0), it.name), " · ")
  text join(map(filter($beds, b => count(b.plants, it.frost) > 0), it.name), " · ")
"#;
    let made_data = r#"{"beds": [{"name": "North", "plants": [{"name": "kale", "frost": true}, {"name": "basil", "frost": false}]}, {"name": "South", "plants": [{"name": "leek", "frost": false}]}]}"#;
    let with_extra = r#"{"extra": [1, 2], "beds": [{"name": "East", "plants": [{"name": "fig", "frost": true}]}]}"#;
    for (data, state) in [(made_data, "{}"), (made_data, r#"{"added":[{"name":"mint","frost":false}],"q":"rue"}"#), (with_extra, "{}")] {
        out.push(("values made here".to_string(), made_src.to_string(), json(data).unwrap(), json(state).unwrap(), Env { now, full: false, width: None, height: None }));
    }
    // CSS attributes: box insets, sizes, flex weights and bounds, alignment, text metrics,
    // sets, values worked out, a row turned column, wrapped text with padding in a list's row
    let css_src = r#"state dense = false
style card
  padding=8
  gap=4
  border-width=1
  border-color="border"
  border-radius=6
column gap=10 padding=4
  text "Garden" font-size=20 font-weight=700
  for b in $beds
    column margin-bottom=2 class=card
      row gap=6 justify-content="space-between" align-items="center"
        text b.name font-weight=600 white-space="nowrap" text-overflow="ellipsis" flex=2 min-width=0
        text "{b.plants} plants" color=("bad" if b.frost else "good") font-size=11 flex=1 max-width=90
        button "Cover" width=70 padding=(2 if dense else 6) background-color="accent 12%" on_click: set dense = not dense
      text "Frost tonight: cover the seedlings before dusk, the forecast says minus two" white-space="normal" line-height=1.5 color="muted" padding-left=12
  row gap=2 flex-direction="column" opacity=0.6
    text "last watered" font-style="italic" text-decoration="underline" align-self="end"
    text "mono line" font-family="mono" text-align="right" width="50%"
  row flex-wrap="wrap" row-gap=10 column-gap=4
    for b in $beds
      chip b.name color="accent" padding-left=2
  list b in $beds height=120
    row gap=4 padding=2
      dot color=("bad" if b.frost else "good")
      text "{b.name}: water the beds along the north fence twice a day while it stays dry" white-space="normal" padding-right=8 font-size=12
"#;
    let css_data = r#"{"beds":[{"name":"North bed with a long name that will not fit","plants":4,"frost":true},{"name":"South","plants":2,"frost":false}]}"#;
    for state in ["{}", r#"{"dense":true}"#] {
        for width in [None, Some(240.0), Some(600.0)] {
            out.push(("css attributes".to_string(), css_src.to_string(), json(css_data).unwrap(), json(state).unwrap(), Env { now, full: false, width, height: None }));
        }
    }
    // a diff: only the values it was given (the host reads git), its hints, a fill
    let diff_src = "state picked = -1\nstate f = \"\"\ncolumn gap=6\n  text \"review\"\n  key \",\" \"previous\" set picked = picked + 1\n  diff dir=$dir range=(\"main...topic\" if picked == -1 else \"{$commits[picked]}^!\") file=f files=($files if picked == -1 else []) side=$side all=(picked > 0) fill\n  if picked > 0\n    diff dir=\"~/x\" base=\"main\" height=200\n";
    let diff_data = r#"{"dir":"/r","side":true,"commits":["abc1","def2"],"files":[{"path":"a.rs","old_path":"","status":"M","added":2,"removed":1,"binary":false}]}"#;
    for state in ["{}", r#"{"picked":0}"#, r#"{"picked":1,"f":"a.rs"}"#] {
        for (full, height) in [(false, None), (true, Some(600.0))] {
            out.push(("diff element".to_string(), diff_src.to_string(), json(diff_data).unwrap(), json(state).unwrap(), Env { now, full, width: Some(800.0), height }));
        }
    }
    // a whole Markdown text: its blocks, its runs, what does not close, wrapped in and out of a list
    let md_src = "state url = \"\"\nstate open = true\ncolumn gap=6\n  markdown $body gap=8 on_click: set url = ev.url\n  if open\n    markdown $short padding=4\n  list r in $rows\n    column gap=2\n      markdown r\n  text \"{url} {len(md_doc($body))}\"\n";
    let body = "\n# Frost **watch**\r\ntext\n## Two\n### Three\nA line with **bold over\ntwo lines**, *it*, _it_, `code ` and ``a ` b``, ~~gone~~, [the guide](https://example.org/a_b) and 霜の予報 🌱 https://example.org/a/very/long/address/that/does/not/fit/on/one/line/at/all\n\n\n- one\n  more\n  - two\n* three\n1. first\n12. second `x`\n- [ ] todo\n- [x] done\n\n> quoted **b**\n> more\n>\n> third\n\n```rs\nlet a = 1;\n\n  // end\n```\n```one line```\n\n| a | b |\n|:--|--:|\n| 1 | **2** |\n\n| [the guide](https://example.org/a/very/long/address) | `code --here` and **bold words** that go on for a while | 霜の予報 🌱 |\n|---|:-:|---|\n| short row |\n| a_very_long_name_without_any_space_in_it_at_all | x | ==y== |\n\n---\n```sh\nnever `closed\n**open\n";
    let md_data = Value::obj(vec![
        ("body", Value::s(body)),
        ("short", Value::s("plain")),
        ("rows", Value::List(["one `two three four five six seven eight nine ten eleven twelve thirteen` end", "**bold bold bold bold bold bold bold bold bold bold bold bold bold** x", "- a\n- b\n\n`", ""].iter().map(|x| Value::s(*x)).collect())),
    ]);
    for state in ["{}", r#"{"open":false,"url":"u"}"#] {
        for width in [None, Some(220.0), Some(360.0), Some(900.0)] {
            out.push(("markdown".to_string(), md_src.to_string(), md_data.clone(), json(state).unwrap(), Env { now, full: false, width, height: None }));
        }
    }
    for text in ["", "```", "**", "> ", "[a](", "- ", "a\n```\nb"] {
        out.push(("markdown edges".to_string(), "markdown $t\n".to_string(), Value::obj(vec![("t", Value::s(text))]), json("{}").unwrap(), Env { now, full: false, width: Some(300.0), height: None }));
    }
    // a chat's list kept at its end, with the state saying so and a negative `at` (the last row)
    let chat_src = "state atend = true\nstate jump = -1\ncolumn gap=6\n  text \"at the end\" if atend else \"scrolled up\"\n  list m, i in $msgs follow height=120 scroll-to=jump on_scroll: set atend = ev.at_end\n    text \"{i}: {m}\"\n  if not atend\n    button \"New messages\" on_click: set jump = jump - 1\n";
    let chat_data = r#"{"msgs":["frost tonight","cover the beds","done","thanks","rain tomorrow","no watering"]}"#;
    for state in ["{}", r#"{"atend":false,"jump":-3}"#] {
        out.push(("list end state".to_string(), chat_src.to_string(), json(chat_data).unwrap(), json(state).unwrap(), Env { now, full: false, width: None, height: None }));
    }
    // a list without `height` in a small form of a set height takes the room left
    let open_src = "state q = \"\"\ncolumn gap=6\n  text \"Notes\" strong\n  row\n    list m in $msgs\n      text m white-space=\"normal\"\n  input \"Add\" value=q on_input: set q = ev.value\n";
    let open_data = r#"{"msgs":["frost tonight on the north beds, so cover them before dark","water the mint","order seed"]}"#;
    for (width, height) in [(Some(300.0), Some(200.0)), (Some(600.0), Some(700.0)), (None, None)] {
        out.push(("open list".to_string(), open_src.to_string(), json(open_data).unwrap(), json("{}").unwrap(), Env { now, full: false, width, height }));
    }
    for (name, src, data) in small {
        for full in [false, true] {
            for width in [None, Some(240.0), Some(600.0)] {
                out.push((name.to_string(), src.to_string(), json(data).unwrap(), json(r#"{"n":2}"#).unwrap(), Env { now, full, width, height: None }));
                out.push((format!("{name}, no clock"), src.to_string(), json(data).unwrap(), json("{}").unwrap(), Env { now: None, full, width, height: None }));
            }
        }
    }
    out
}

#[test]
fn both_binders_give_the_same_tree() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("no node: the binders were not compared");
        return;
    }
    let cases = corpus();
    let mut input = String::new();
    let mut want = Vec::new();
    for (name, src, data, state, env) in &cases {
        let c = glisk::compile(src).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let ir = glisk::ir::widget(&c);
        let r = glisk::prepare_env(src, data, state, *env).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let page = glisk::prepare_env(src, data, state, Env { width: None, ..*env }).unwrap();
        want.push((r.tree.to_value(), glisk::html::body(&page.tree)));
        let mut envj = vec![("full", Value::Bool(env.full))];
        if let Some(n) = env.now {
            envj.push(("now", Value::Num(n)));
        }
        if let Some(w) = env.width {
            envj.push(("width", Value::Num(w)));
        }
        if let Some(h) = env.height {
            envj.push(("height", Value::Num(h)));
        }
        let icons = Value::Obj(glisk::icons::ICONS.iter().map(|i| (i.0.to_string(), Value::s(i.1))).collect());
        let js = Value::s(glisk::codegen_js::module(&c, "./rt.js"));
        input.push_str(&Value::obj(vec![("ir", ir), ("data", data.clone()), ("state", state.clone()), ("env", Value::obj(envj)), ("icons", icons), ("js", js)]).to_json());
        input.push('\n');
    }
    let mut child = Command::new("node").arg("tests/bindjs.mjs").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    std::thread::spawn(move || stdin.write_all(input.as_bytes()).unwrap());
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let got: Vec<&str> = text.lines().collect();
    assert_eq!(got.len(), cases.len(), "node gave {} answers for {} cases", got.len(), cases.len());
    let mut bad = Vec::new();
    for (i, ((name, _, _, state, env), line)) in cases.iter().zip(got).enumerate() {
        let g = json(line).unwrap();
        if let Some(e) = g.get("error") {
            bad.push(format!("case {i} {name}: {}", e.display()));
            continue;
        }
        let at = format!("case {i} {name} {} full={} width={:?}", state.to_json(), env.full, env.width);
        if g.get("tree") != Some(&want[i].0) {
            bad.push(format!("{at}: tree {}", first_diff(&want[i].0, g.get("tree").unwrap(), "").unwrap_or_default()));
        }
        // the widget compiled to JavaScript gives the same tree
        if let Some(e) = g.get("cerror") {
            bad.push(format!("{at}: compiled: {}", e.display().lines().take(4).collect::<Vec<_>>().join(" | ")));
        } else if g.get("ctree") != Some(&want[i].0) {
            bad.push(format!("{at}: compiled tree {}", first_diff(&want[i].0, g.get("ctree").unwrap_or(&Value::Null), "").unwrap_or_default()));
        }
        let h = g.get("html").and_then(|v| v.str()).unwrap_or("");
        if h != want[i].1 {
            let p = h.chars().zip(want[i].1.chars()).take_while(|(a, b)| a == b).count();
            let near = |s: &str| s.chars().skip(p.saturating_sub(40)).take(120).collect::<String>();
            bad.push(format!("{at}: html\n  rust: {}\n  js:   {}", near(&want[i].1), near(h)));
        }
    }
    assert!(bad.is_empty(), "{} of {} cases differ:\n{}", bad.len(), cases.len(), bad.iter().take(std::env::var("BAD").ok().and_then(|n| n.parse().ok()).unwrap_or(6)).cloned().collect::<Vec<_>>().join("\n"));
}

/// Where two trees first differ, as `path: rust value | js value`.
fn first_diff(a: &Value, b: &Value, at: &str) -> Option<String> {
    match (a, b) {
        (Value::Obj(x), Value::Obj(y)) => {
            for k in x.keys().chain(y.keys()) {
                match (x.get(k), y.get(k)) {
                    (Some(p), Some(q)) => {
                        if let Some(d) = first_diff(p, q, &format!("{at}.{k}")) {
                            return Some(d);
                        }
                    }
                    (p, q) => return Some(format!("{at}.{k}: {} | {}", p.map_or("missing".into(), |v| v.to_json()), q.map_or("missing".into(), |v| v.to_json()))),
                }
            }
            None
        }
        (Value::List(x), Value::List(y)) => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                let id = p.get("id").map_or(i.to_string(), |v| v.display());
                if let Some(d) = first_diff(p, q, &format!("{at}[{id}]")) {
                    return Some(d);
                }
            }
            (x.len() != y.len()).then(|| format!("{at}: {} items | {}", x.len(), y.len()))
        }
        _ => (a != b).then(|| format!("{at}: {} | {}", a.to_json(), b.to_json())),
    }
}
