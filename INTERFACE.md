# Showing a glisk widget from another tool or mod

Stable from version 0.1. A change to anything below is announced, not made silently.

## The rule

A widget never contains data or says where data comes from. Everything marked `$` arrives when
the widget is shown, so one widget takes different data each time.

## Checking

    glisk check WIDGET DATA      exit 0: fits; exit 1: one error per line on stderr
    glisk check -e 'SOURCE' '{"title": "..."}'

Before showing a widget, check it at the size the host gives it:

    glisk check @bar-chart data.json --size 600x240

600x240 is a fair budget for a widget shown in a host's main area. When it fits: exit 0, nothing
on stderr. `--size` is the pane the host shows the widget in, not the widget's own room: glisk takes off the
12 px padding the glisk mod draws on each side, so `--size 280x600` lays the widget out in
256x576.

A library widget may also be pinned in a narrow side panel, 240–380 px wide. Check it there too
(`--size 240x400`), and prefer `fill` to fixed widths: a label with `fill` and its value in one
row, a bar on its own line. `glisk add` prints a warning on stderr (and still keeps the widget)
when its example does not fit at 300 px.

`--size` also lays it out and fails (exit 1) on anything that leaves that size or is cut, one
`overflow at 460x200: row@5#3 goes past the bottom by 26 px` line each.

Widget errors read `widget:LINE:COL: message`, data errors `data: \`items[2].value\` ...`.
DATA is a .json file or the JSON itself. `glisk shape WIDGET` prints the data's form and an
example to fill in.

## Binding in the host (rt.js)

A host binds the widget itself, in its own process, with `mods/glisk/rt.js` (copy it next to
your mod's main.js, beside render.js; rt.js imports nothing, so it runs in a Herdr mod, a web page
or node alike):

    glisk ir WIDGET            (or -e 'SOURCE'): the checked widget as one line of JSON, the IR

    import { bind, states } from "./rt.js";
    const ir = JSON.parse(irText);                      // once per widget source (cache it by the
                                                        // source's hash: it never changes for it)
    const tree = bind(ir, data, states(ir, myStates),   // on every change of state, of `full`,
      { now: Date.now() / 1000, full, width, budget: 25 }); // of the width, or of the data

Or, compiled (`glisk js`): the widget as a JavaScript module with its own `bind`, the same tree
with its expressions compiled to JavaScript (no interpreter), a list function over a long list
remembered while its list and the values it reads are the same, a call reading only the item
(`lower(it)`) remembered per item, a canvas outside loops kept while what it reads holds. It
imports `../rt.js` (mods/glisk/rt.js, which imports nothing): a host writes it to
`.compiled/<hash of the source>.js` beside them and loads it with `import()`:

    glisk js WIDGET            the module: export const ir = {glisk_ir, about, states, tick?, sized?}

    const m = await import(`./.compiled/${hash}.js`);
    const tree = m.bind(data, states(m.ir, myStates), { now: Date.now() / 1000, full, width });

The test `binders.rs` holds the three to the same trees (the command line's, rt.js's, the
compiled module's) on its corpus.

- Only data and actions still run programs: `glisk data` / `glisk act` (or the package's
  commands, see below) give the data, which the host parses once per fetch; a click that sets a
  state, a key, `expand` and a resize only call `bind` again (1–3 ms on a 9.8k-row diff).
- `ir.glisk_ir` is the IR's version (35: style words become `css`, `fns` (`fn` helpers; a `call` to one sees only its parameters), behavioural words as `flags` in the IR and as `true` keys in the tree; 34: `stack` layered container; 33: a list's `pan=` (`on_scroll: set p = ev.pan`); 14: `canvas` and shapes; 13: a bar's `on_seek`; 12: `drag=`, `on_drop`; 11: `on_hover`; 10: `input … lines=N`; 9: `tick`; 8: `walk(value, open, match)`; 7: `list … as NAME`, read by keys; 6: `on_move`, buttons in rows; 5: `walk`, `follow`; 4: a click's `if`; 3: inputs; 2: code runs, sideways scroll, the shaping functions
  and map states). `bind` throws on a newer one: show that line, or fall back to `glisk herdr`.
- `states(ir, given)`: every state's value, `given`'s where it is of the state's kind.
- Kept states (`state open = {} kept`; `"kept": true` in `ir.states`): after a state changes,
  store `keptStates(ir, state)` (an object of the kept states' values; nothing to store when it
  is empty) and, when the widget is shown again, pass it as `given` to `states` (merged under any
  state you hold). Store it per widget and its parameters (per place the widget is shown, and
  the widget's name): another widget, or the same one for another folder, starts fresh. A value
  that no longer fits its state (the widget changed) is dropped by `states`. mods/glisk keeps it
  in `.glisk-cache/kept-<widget and parameters>.json`, written one at a time.
- `width`: as `--width` (see "Wrapped rows"); pass it always, it is used only when `tree.wraps`.
- `budget` (ms): measuring wrapped rows stops when it is spent and the tree gets
  `measure(ms)`. Call it on the next frames (`cx.timer.after(16, …)`, 25 ms each, `cx.notify()`
  after each) while that tree is still the one shown, until it returns true. QuickJS cuts off long
  work, and a 9.8k-row diff's first wrap takes seconds there. Rows not yet measured keep `rowh`.
- With `budget`, list functions over long lists (64 items or more) stop when the bind has
  worked `work` ms (default 40) and the tree comes back `unfinished: true` (a root with one muted
  "Working…" text). Keep showing the tree you had (show this one only when you had none) and call
  `bind` again on the next frame, with the same data object: it goes on where it stopped. Results
  are kept per list (the same array) and per the values of the names they read, and so are values
  of the item alone (`trim(substring(it, 20, 25))`): binding again after a toggle redoes only what
  changed, and going back to an earlier state is immediate. A 10k-line log filtered on four
  toggles binds in about 25 frames the first time and a few after a toggle in QuickJS, never
  over the host's watchdog. Without `budget` (the web page, tools) a bind always finishes.
- Keep the same `ir` object between binds: rows bound before are reused while everything they
  read (their item, the states they read, `full`, the data object) is unchanged. A new data
  object (a new fetch) makes them all anew.
- Data the host was given (not fetched by `glisk data`, which checks it) is checked once with
  `glisk check WIDGET DATA` when it arrives; `bind` itself reads anything missing as empty.

The tree is the one below (`glisk herdr`'s), except that a `list` built by `bind` is lazy: it has
no `kids` but `lazy: true`, `count`, `row(i)` (row `i`'s `item` node, made when first asked),
`rowId(i)`, `clickAt(i)` (row `i`'s click without building it), `selectedIndex()` (from
`selected` alone, -1 when none), `sizes` (each row's height when its wrapped texts were split,
else null) and `version` (raised when `sizes` changed). render.js's `renderTree`, `handleKey` and
`syncLists` take both kinds; a host walking the tree itself uses `count`/`row(i)` for a lazy list.
`materialize(tree)` (from rt.js) gives the plain tree with all rows, as `glisk herdr` prints it.

The standalone glisk mod (`mods/glisk/main.js`) does all of this: read it as the example. It
falls back to `glisk herdr` when the installed glisk has no `ir` command.

## Text boxes

An `input` is the host's own text box, kept across binds by its `id`. Typing sets its `state` to
the text and binds again (a box's text is set from the tree only when the tree's value differs
from what the box last sent: an `enter` that clears it). Enter binds with the text typed, then
does that node's `enter` as a click. While a box has the keyboard, the widget's keys are the
box's; Escape gives the keyboard back. render.js has it: `syncInputs(tree, inputs, opts)` after
each bind (it makes the gpui `InputState`s, outside render), `renderTree` with `opts.inputs`,
`opts.onInput(state, text, cx)`, `opts.onEnter(id, cx)`, and `findNode`/`clickNode` for Enter;
mods/glisk/main.js is the example. The web page does the same with an `<input>`.

## Code colours

A text with `runs` is code. render.js draws each run as a child in these colours: comment
`dim`, string `ansi2`, number `ansi3`, keyword `ansi5`, function `ansi4`, type `ansi6`,
punctuation `muted`, plain runs in the text's own colour. On the web each run is a
`<span class="y-TONE">`, coloured by `--glisk-syn-TONE` (with defaults). A wrapped code's runs
hold its `\n`s: split each run at them to get each line's runs.

## Sideways scroll

A `list` with `scroll: N` (the source's `scroll-width=N`) scrolls sideways: its rows' texts with
`scrolls: true` (the source's `sync-scroll`) are drawn from
character `pan` on (cut at their edge, no "…"), every row the same `pan`, while other texts stay.
render.js keeps `pan` per list (by its scroll handle), from 0 up to N less the columns that show:
shift+wheel or a sideways swipe over the list moves it (pixels / 7.2), ←/→ full screen move it by
8, and a 10 px bar under the list (shown when N is more than fits) moves it to a press or a drag.
The web page does the same with a CSS variable `--pan` on the list (`.sp` spans move by
`-pan ch`). Wrapping widgets write `scroll-width=0` (`scroll: 0` in the tree), which turns it off.

## Getting the tree to draw (the older way)

`glisk herdr` binds in the glisk process and prints the whole tree; it stays for hosts not yet
moved to rt.js, and for tools. Every state change is then a program run and a parse of the
whole tree (several MB for a large diff).

    glisk herdr WIDGET DATA [--state '{"shown": 1}'] [--full] [--width W]   (or -e 'SOURCE' instead of WIDGET)

`--full` binds it as shown full screen (`full` is true in the layout). The tree does not depend
on the pixel size (the host lays it out in the room it has; `--size` only matters to `check` and
`tree`), except where it says `wraps: true`: then `--width` splits wrapped texts in lists' rows
(see "Wrapped rows"). A widget that `use`s parts (`use "diff-view"`) gets them from the library
when glisk loads it (`@NAME` or a file); a host that compiles a source itself
appends each used part after it, behind a line `== part "NAME"`, as `glisk` does.

prints one line of JSON, the shown tree: every value computed, every loop expanded. It takes
about 1 ms plus the program's start (about 13 ms from a click to the new
picture). Each node has `id` (`kind@line`, plus `#i` per loop: `bar@6#2`) and `k`, and these:

| `k` | keys |
|---|---|
| `text` | `text`, `wrap` (only when true: over several lines, `\n` starts one; else one line cut with "…"), `runs` (code: `[{text, tone?}]`, the text in coloured parts; `tone` one of comment, string, number, keyword, function, type, punctuation, absent for plain text in the text's own colour; when wrapped and split, the runs hold the same `\n`s; draw each run in its colour, see "Code colours") |
| `image` | `path` (as the data gave it) |
| `row` | `gap`, `wrap` (only when true), `kids` |
| `column` | `gap`, `kids` |
| `stack` | `kids` (first child sizes the box; remaining children overlay its full bounds, with empty space letting clicks pass through to layers beneath while clickable children in overlays still act; Herdr: `relative` `v_flex` with `absolute().inset_0()` overlays; web: `.st` with `position:absolute;inset:0;pointer-events:none` on `:nth-child(n+2)` and `pointer-events:auto` on interactive descendants) |
| `bar` | `value`, `max` |
| `chart` | `line` (true/false), `values`, `max` |
| `button` | `label`, `selected`, `primary` (the widget's main action: drawn as a filled plate, the theme's solid colour), and a click: one or more of `set: [{state, value}, …]` (in order), `send` (the message, a text) or `run: {action, args}` (`args`: a list of texts; `action` `refresh`: fetch the data again), and `expand: true` (show the widget full screen), and `copy` (a text to put on the clipboard); `send` and `run` never together. Do them in that order |
| `list` | `kids` (its rows, `item`s), `h` (at most this tall, and in a pane or full screen no taller than the room its column leaves; without: that room, full screen), `rowh` (the reference layout's row height), `nav` (`["select"]`, `["page"]` or both: which default keys it takes, see "Keys"), `at` (a row index: scroll it to the top when it changes, and after an action filled data), `follow` (true: keep it at its end when its number of rows changes, if it was at its end or is new; one scrolled up stays: render.js syncLists does it), `scroll` (the longest line in characters: the rows' texts with `scrolls: true` pan sideways together, see "Sideways scroll"), `end` (`{state, on}`: keep the true/false state set to whether it is at its end), `seen` (`{first?, last?}`, each `{state, value}`: keep the number states set to the first and the last row in view, a row counting once more than a pixel of it shows; Herdr: render.js `listEnds` after a bind, a scroll or a key; the web: `data-first`/`data-last` read on scroll). Scrolls; build only the rows in view (gpui's `v_virtual_list` with `rowh`), all rows one height |
| (per form) | render.js keeps what it needs between draws for elements by their ids (lists' sideways pans and room without a handle, hovers sent, the last press on a list, a sideways-bar drag, canvases' measured widths, views and presses, when a drag ended) in `opts.form`: an object the host keeps per form, one per showing of a widget, so the same widget shown twice keeps two. Without it one is shared. A drag between lists lands only in its own form; `dragging(opts)` is per form |
| `canvas` | `w`, `h`: the drawing's space (not a width on screen); `pan: true` when panned. Its `kids` are shapes, in drawing order. Host duties: draw it as wide as its place and `round(width × h / w)` tall (the layouts' `canvas_height`), clipped, the shapes scaled by width / w. Paint each shape (Herdr: `window.paint_path`, absolute, size_full; the web: an SVG with `viewBox="0 0 w h"`). A press and release without moving does the click of the top-most shape with a click under the pointer (hit-tested in the canvas's units, 4 px of slack); with `pan` that click waits 350 ms and a second press (a double click) drops it. With `pan`: a drag of 4 px or more pans; the wheel zooms about the pointer (a wheel line 15 %, scale 0.2 to 40); a double click fits; the view `{x, y, k}` is kept per canvas id by the host (mods/glisk main.js `views`) across binds. Laid out (both binders' reference layouts) as wide as its column, or the rest of its row, never at `w`: a column holding one does not take its `w`. render.js `canvasEl`, `shapePath`, `hits` |
| (shapes) | `k` is the shape: `rect` (`x`, `y`, `w`, `h`, `round`?), `circle` (`x`, `y`, `r`), `line` (`x1`, `y1`, `x2`, `y2`), `path` (`d`: commands `["M", x, y]`, `["L", x, y]`, `["Q", cx, cy, x, y]`, `["C", ax, ay, bx, by, x, y]`, `["Z"]`, already checked: empty when the text was not a path), `poly` (`points`: `[[x, y], …]`), `label` (`x`, `y`, `text`). `stroke`: the stroke width when given. `css.color`: the colour (none: the accent, a label the text colour); `hollow`: stroked, not filled (a `line` always is, 1.5 by default). A shape with a click has `set`/`send`/`run`/`expand` as a button has. A label is text 12 units high (scaled), its left end at x, its middle at y |
| (bar) `seek` | `seek: true` on a bar with a click (never in a list's row). Host duties: a press on it gives `at` = the pointer's x across the bar / its width, clamped to 0..1; bind again with `env.seek = {id: <the bar's id>, at}`: the bar's node then has `sought` (a click), which the host does as a click. Pointer cursor over it. render.js: the bar's `on_mouse_down` → opts.onSeek(id, at); main.js `bindFor`. The web: `data-seek`, a hidden `i.sought` the page clicks |
| (list) `drop` | `drop: true` on a list that takes drops; an item of a list with `drag` has `drag` (the value it carries). Host duties: a press on a row with `drag` may start a drag; once the pointer has gone 4 px it is one: draw the row's first text as a small label by the pointer and, over a list with `drop`, a 2 px accent line at the row boundary nearest the pointer (`place`: 0 to the row count). On release over such a list, bind again with `env.drop = {list: <its id>, dragged, place}`: that list's node then has `dropped` (a click), which the host does as a click (as `enter`). Release elsewhere or Escape cancels. A row click right after a drag is not done. A list with `drop` and `h` is that tall even when empty. Buttons in a list's row are 24 px tall, as everywhere. render.js: `dragRoot` on the widget's root (window moves, the label), the list wrapper's mouse down/move/up (`rowHovering`); main.js `dropped`. The web: `data-drag`, `data-drop`, pointer events, a hidden `i.dropped` the page clicks |
| (any) `hover` | on a row, a column or a list's item: `{state, value}`. While the pointer is over it the host sets `state` to `value`; when it leaves, back to that state's first value (`ir.states`), but only if the state still holds `value` (the next thing's enter may come first). Send only changes. Herdr: `on_hover` on rows and columns (outside lists' rows); a list whose rows have `hover` takes it on the list wrapper: `on_mouse_move` → row under the pointer from `local_position.y / zoom + handle.offset().y` and the rows' tops, `on_hover(false)` → leave (render.js `rowHovering`). The web: `data-hv` and pointerover/pointerleave |
| `item` | a row of a list: `move` (when the list has `move`: what Up/Down do on this row instead of its click; a lazy list has `moveAt(i)`), buttons among `kids` (each its own click: a host whose rows take one handler finds the pressed one with rt.js `rowButtonAt(item, width, x)`, as render.js does), `kids` (drawn as a column), `h` (its height, when its wrapped texts were split; else `rowh`), `selected`, and a click as a button's (any of `set`/`send`/`run`/`expand`) or none. The row itself is clicked (one handler for the list, `on_item_click` by `id`); a row holds no buttons or toggles |
| `toggle` | `label`, `on`, `set: {state, value}` |
| `input` | `state` (a text state's name), `placeholder`, `value` (the state's text), `enter` (absent when none: a click as a button's, `{set?, send?, run?, expand?}`, bound with the text in the box). A one-line text box, 28 px tall, filling the width it is given unless it has `w`; see "Text boxes". With `lines` (2 to 40, IR 10): a box of that many lines, `lines × 18 + 12` px tall (render.js: TextareaState with `rows`; the web: `<textarea rows>`); Enter adds a line (no submit, never an `enter`), Escape gives the keyboard back to the widget, and while it is focused the widget's keys and Up/Down do nothing, as for the one-line box |
| (root) | the tree's root may also have `wraps: true` (a list's rows hold wrapped text: pass the widget's width, see "Wrapped rows"), `keys` (`[{key, label?, set?, send?, run?, expand?}]`: declared keys, a click each) and `hints` (`[{keys, label}]`: the hint bar's line, ready to draw) |
| `chip` | `label`, `icon` (a name, or absent) |
| `icon` | `icon` (a name) |
| `dot` | no keys of its own: its colour from `css.color`, a ring with `hollow`; `rail`: a line in the dot's column, in the border colour, through its row's full height above the dot when the sibling row before holds a rail dot and below it (and through the column's gap) when the one after does. A row holds one when the dot is among its own children; in a list, an item whose one child is such a row. The dot is drawn over the line (render.js: the dot between two `flex_1` pieces of line; the web page: `:has()` on its neighbours; `glisk text`: `│` under `●`) |

Since IR 35 the style words (`strong muted big huge small good bad warn accent clip fill mono right strike tint`)
are not in the tree: the source's words become CSS attributes when it is read (DESIGN.md §1, "The style words"), so a
node carries `css` only. A host reads them from there:
- `color` (good/bad/warn/accent/muted, or a theme colour with a `%`): the text's colour, a bar's, dot's,
  icon's or shape's fill; `warn` is amber (Herdr: the theme's `ansi3`; web: `--glisk-warn`), beside `good`
  (`ansi2`) and `bad` (`ansi1`);
- `font-weight` ≥ 600: bold; `font-size`: the size (13 by default, 12 with `font-family: "mono"`);
  `font-family: "mono"`: fixed-width letters;
- `text-align: "right"` (on a text): aligned to the end of its width (`text_right`);
- `background-color: "<colour> N%"` with `border-radius: 3` on a row or column (the `tint` word): a
  faint band of that colour; its texts keep their colour;
- `text-overflow: "ellipsis"` (`clip`): the text may be cut with "…", which `check --size` then does not report;
- `flex: 1` with `min-width: 0` (`fill`, on a text, row or column inside a row): takes the room the row
  leaves (`flex_1`, basis 0, min width 0); a text with it is cut with "…". On a row or column inside a
  column: takes the height left (`flex_1`, min height 0), and a row's children span it (full screen panes).

Any node may have `w` and `h` (pixels), and these words, each `true` when set (they say what it does,
not how it looks):
- `hollow` (on a dot): a 1 px ring in the tone instead of a filled 8 px circle; on a shape, stroked;
- `scrolls`, `rail`, `fixed`, `center`, `arrow`: see their elements above (`scrolls` is the source's
  `sync-scroll`, `center` a label's `align="center"`).

## Drawing it in a Herdr mod

`mods/glisk/render.js` (copy it next to your mod's main.js):

    import { renderTree } from "./render.js";
    renderTree(tree, {
      onSet: (state, value, cx) => { /* keep {[state]: value}, run `glisk herdr ... --state` again */ },
      onSend: (message, id, cx) => { /* give `message` to the agent as if typed */ },
      onRun: (action, args, id, cx) => { /* run the package's action with args appended (refresh:
                                            the source), then fetch the data again */ },
      onExpand: (id, cx) => { /* show the widget full screen: bind again with --full */ },
      full: false,             // true when shown full screen: the tree fills its container's height
      busy: (id) => false,     // true while that button's action runs: drawn pressed, not clickable
      image: (path) => path,   // where image() finds the picture, relative to Herdr's folder
      listHandle: (id) => h,   // a VirtualListScrollHandle per list id, made outside render and
                               // kept across trees; the list attaches it with track_scroll
    })

A click calls `onSet`, then `onRun` or `onSend`, then `onExpand`, for the keys it has. In a
list's rows, texts take a line height of round(size × 1.4) px, so `rowh` is exact. The standalone
glisk mod has no agent and only logs a message; it runs actions through `glisk act`, keeps a
library widget's data in a file (`data --out`, `act --previous FILE --out FILE`), and shows the
full-screen form in its own pane, with a "← back" line.

An `icon` option maps an icon name to an SVG under Herdr's folder; by default
`mods/glisk/icons/<name>.svg`, so the glisk mod must be installed (or copy its `icons` folder
and point `icon` at the copy). `glisk icons` lists the names; `glisk icons DIR` writes the SVGs.

It returns one element and paints no background. Colours come from `theme()`.

### Wrapped rows

When the tree has `wraps: true`, pass the widget's width in the app's own pixels (the window's size
divided by `settings().zoom`, less your padding) with `--width W` (rt.js: `width`), and bind again
when it changes (after it settles). Each wrapped text in a list's rows then comes split: its
`text` holds its lines joined by `\n`, and its row has `h`. Draw each line as given (one line,
not wrapped; render.js does), give the virtual list the rows' heights (`v_virtual_list` takes a
list of sizes), and align a row's children to the top. Without a width nothing is split.

### Keys

    import { handleKey, syncLists } from "./render.js";
    syncLists(tree, opts, { again })        // after each new tree: scrolls lists whose `at` changed
                                            // (again: true after an action gave data: all of them)
    handleKey(tree, event, opts, cx, { full })   // in on_key_down: true when the key was taken

Do it this way in every host, so a widget behaves alike everywhere:

1. **Names.** Keys are matched by gpui's names: `tab`, `enter`, `up`, `pageup`, `home`, `f5`,
   `space`, with only `ctrl-`, `alt-`, `shift-` before them; a printed character is matched as typed
   (`]`, `G`; never `shift-g`). The layout refuses any other form when it is read. `escape` and
   `ctrl-f` are the host's: full screen off and on.
2. **Handles.** One `VirtualListScrollHandle` per list id, made outside render, passed as
   `opts.listHandle`. `at`: the row goes exactly to the top when it changes, and a list with
   `scroll` pans back to its `scrollFrom` (else 0). `scroll_to_item(i,
   "top")` moves a row to the nearer edge, so it is exact only for a row above the view: a row
   below is first brought just past the top (`scroll_to_item` of the first row that ends below the
   view's bottom-to-be), then on the next frame `scroll_to_item(i, "top")`; a list not laid out yet
   waits a frame. Pass `syncLists(tree, opts, { later: (fn) => cx.timer.after(20, (cx) => { fn();
   cx.notify(); }) })`. The selection is kept in view; paging uses `offset()`, `viewport_size()`
   and the rows' heights (`h`, else `rowh`).
3. **Defaults.** Up/down (and `j`/`k` full screen) on the `select` list do the next row's click
   without `expand` (the diff beside it follows), skipping rows that are not clicked or whose click
   is the selected row's (a folder row). PgUp, PgDn, Home, End (and `g`/`G` full screen) page the
   `page` list; they move the selection only when the `page` list is the `select` list (a widget
   without a list of rows not clicked), and a list clicked last takes them only then. Enter does nothing by default. When the data changes because of
   an action (another commit's diff), the lists start again where `at` says.
4. **When keys act.** Full screen there is no message line: every key goes to the widget
   (`handleKey(…, {full: true})`): the declared keys, letters included, then the defaults. Esc and
   Ctrl+F stay the host's. Small (shown inline; a pinned widget never takes keys): the host
   passes only up, down, home and end (while its message line is empty) and pageup, pagedown;
   declared keys do not act there.
5. **Hint bar.** Full screen only: one muted line at the bottom of the full-screen layer, under a
   1 px line, from `hints` (each key in a small raised box, then its label), as a diff viewer draws
   its own. Keys are written `tab`, `⇧tab`, `ctrl ↓`, `alt s`, `↑↓`, `pgup pgdn`, a character as typed.
   Small: none.

Tab reaches a mod only as an action: bind `tab` and `shift-tab` in a key context with
`cx.bind_keys` and pass them to `handleKey` from `on_action` (the glisk mod does).

## Pictures

Herdr's `image()` loads only files under its own folder (`$HERDR_APP_HOME`, by default
`~/.config/herdr-app`). The `image` option maps each `path` from the data to such a place.
A picture without a click is shown large when clicked: render.js opens a Herdr dialog with the mod
named by the `viewer` option (`"glisk"`), so the glisk mod must be installed beside the host's;
the dialog gets that mapped path as `props().picture`, and calls `onViewerClose(cx)` when it closes
so the host can return keyboard focus to itself.
- A host that keeps pictures with its own records copies them under Herdr's folder when the
  record is made; the stored data then names those copies, and `image` maps them.
- The standalone `glisk` mod copies pictures at absolute paths into `.glisk-cache` in
  Herdr's folder.

## A tab's icon

A host that shows widgets in tabs can draw each its own icon. The widget says it with a canvas on
the `tab` layer, at the start of a line: a square of 8 to 32 units, only looked at. It is not part
of the widget, and may read its data (no states: it is drawn before the widget was ever opened).

    canvas 16 16 layer="tab"
      circle 8 8 7 color=("good" if $pr.state == "MERGED" else "accent")
      label 8 8 "R" align="center" color="#ffffff"

A shape without `color` has none in what is printed, and a host draws it in the colour of its own
plain icons there (elsewhere a canvas's shapes are the accent), so this one is monochrome:

    canvas 16 16 layer="tab"
      circle 8 8 6 hollow stroke=1.75
      line 8 4.5 8 8.5 stroke=1.75

`glisk icon WIDGET [DATA]` prints it as a `canvas` node with its shapes (see the table above), or
`null`; without DATA what is missing reads as empty (`--param` still counts). `glisk icon -e
'DRAWING'` does the same for a drawing that comes with a tab and not with a widget: the shapes
alone, on 16 × 16, or one or two letters or digits (`-e R`). Both, and `glisk check`, refuse what
cannot be read at 14 px (a detail under a pixel, a word, more than 24 shapes) and what is a picture
already (a picture's file, a picture character), and say why; a host then keeps the icon it had.
Draw it from the printed node, once per drawing.

## Storing a widget with a record

    "ui": { "widget": "bar-chart", "source": "<the widget's text when stored>", "data": { ... } }

`source` is a copy, so editing the library later does not change old records. A host binding with
rt.js runs `glisk ir -e SOURCE` (or `glisk js -e SOURCE`) once per source (keep it by the source's
hash) and binds from that, so an old record's source is compiled by the glisk installed now. The
state (which button is picked) is the view's own and is not stored.

## On a web page

    glisk html WIDGET DATA [--images inline] [--page]

prints a fragment: `<div class="glisk">` with its own `<style>`, the markup, and for a widget
with state a script that binds again in the page (the widget compiled as `glisk js` gives it,
the Herdr mod's own rt.js and a small renderer, put into the page with its data and the icons:
the page needs nothing else, no program and no WASM). It paints no background: the host
page owns the ground. Its colours follow the host page's `color-scheme`, not the system alone:

- a host page that declares nothing is light, and the widget is light with it, in any system;
- to follow the system's light or dark, the host declares it once, and ground and widget turn
  together: `<meta name="color-scheme" content="light dark">` (or `:root{color-scheme:light dark}`);
- to match a site's own colours, set `--glisk-fg`, `--glisk-muted`, `--glisk-accent`,
  `--glisk-good`, `--glisk-bad`, `--glisk-warn`, `--glisk-track`, `--glisk-border`, `--glisk-selected` on any
  ancestor, and for the controls `--glisk-surface` (a button), `--glisk-hover`, `--glisk-edge` (a
  field's and a checkbox's outline), `--glisk-solid` and `--glisk-on-solid` (a checked box and its
  tick), `--glisk-popover`.

Without them it takes the glisk design system's Light and Dark colours (a neutral accent, Arc
UI's tones), its corners and its controls (as Herdr draws them in the theme's colours), and
names Inter for its text, falling back to the system's face.

A click on a button with `send` fires a `glisk-send` event on the `.glisk` element; it bubbles
(and crosses shadow roots) with `detail = {message, id}`. Nothing leaves the page by itself:

    document.addEventListener("glisk-send", (e) => askTheAgent(e.detail.message));

A button with `run` fires `glisk-run` the same way, with `detail = {action, args, id}`, and one
with `expand` then `glisk-expand` with `detail = {id}`. A list's rows (`.it`) are clicked like
buttons; a list scrolls (`max-height`), its rows drawn lazily by the browser
(`content-visibility`). Declared keys are hidden `[data-key]` elements: once the widget has the focus
(it is focusable), a key press clicks the element of that name. A page made with `--full` stays
full screen when it binds again; lists keep their scroll position, one whose `at` changed
brings that row into view at the top (its sideways pan back at 0), and one whose selected row
changed while out of view scrolls to it (centred).

`--page` wraps the fragment in a whole page that does the second, ready to open.

## Library widgets with a data source

A library widget may carry where its data comes from, in `NAME.package.json` beside
`NAME.glisk` (layout) and `NAME.json` (example data). Widgets without it work as before: their
data is passed when shown.

    glisk source @NAME     prints the package as one line of JSON; exit 1 (and a line on
                            stderr) when the widget has none
    glisk data @NAME       runs its commands once on this computer, checks the result against
                            the layout (as `check WIDGET DATA`), prints it; exit 1 with one line
                            on stderr when a command is missing, fails, prints no JSON, takes over
                            20 s (it is killed with what it started), or the data does not fit.
                            For a host source: a note on stderr, the example on stdout, exit 0.
    glisk add NAME WIDGET [DATA] --run [KEY=]'CMD ARGS' [--run KEY='...'] [--every SECONDS]
    glisk add NAME WIDGET DATA --host agents
    glisk add ... --action NAME='CMD ARGS' [--action-data NAME='CMD ARGS']
                            what `button "…" on_click: run NAME` runs; --action-data: its output is the
                            new data (checked like the source's)
    glisk act @NAME ACTION [VALUES...]
                            runs one action once on this computer with the values appended and
                            prints what it printed (an --action-data one: checked data); `refresh`
                            runs the source, as `data`

`--run` takes a command as one line and keeps it as words (quotes as in a shell); anything that
needs a shell is refused: `| & ; < > ( )`, backquotes, `$` (also inside "…"), `*` and `?`.
Several commands each need a KEY. Without DATA the commands run once for the example (so DATA is
needed when they only exist on another machine). `--every` defaults to 60 s. `list`, `find` and
`show` say where the data comes from. `text`/`tree`/`herdr`/`html @NAME` without DATA use the
source once (a host source: the example).

The package, exactly:

    {"host": "agents"}
    {"every": 60, "run": ["cat", "~/.local/state/metrics.json"]}
    {"every": 5, "run": {"usage": ["cat", "~/u.json"], "load": ["cat", "/proc/loadavg.json"]}}

- `host`: data the host supplies. `agents`:
  `{"projects":[{"name","heading","agents":[{"name","state","label","doing"}]}]}`, `state` one of
  working, blocked, done, idle.
- `run`: a list of words is one command, whose output is the data; an object of them is named
  commands, and the data is `{"name": output, ...}`. Run without a shell, on the machine of the
  widget's space. A word that is `~` or starts with `~/` means that machine's home folder: the
  host replaces it before running (`glisk data` uses `$HOME`); nothing else is expanded.
- `every`: seconds between runs while the widget is shown or pinned (run commands only).
- `sooner`: `{"every": 15, "while": "pr.running"}`: the next run after that many seconds instead
  while that place in the data is set (a number not 0, a text, list or record not empty, true),
  as a pull request's checks run. `glisk build` says when to run next (`"every"` beside the data).
- `actions`: `{"stop": {"run": ["queue", "cancel"]}, "list": {"run": [...], "data": true}}`.
  Names are lower case letters, digits and `_`; `refresh` is built in and not declared, and so is
  `browse URL`: the host opens that web address (http or https) in the person's own browser, on
  their computer even for a space on another machine (`glisk act` opens it with `xdg-open`, or
  `open` on a Mac). A button's
  `on_click: run stop a.id` runs `queue cancel <a.id>` (values appended as texts, same `~` rule, no shell),
  then the host runs the source again and draws; with `"data": true` what the action prints is
  the new data instead. A package may have only `actions` (the data is then passed when shown).
  With `"stdin": true` the button's first value is the last step's standard input instead of a
  word: any text (a note typed into an input, with `-`, quotes or newlines) or a state as its
  JSON (`run save done` with `state done = {}`) on one line ending with a newline, so
  `["tee", "-a", "posts.jsonl"]` appends a line per post (a text goes in as it is), as in
  `{"save": {"run": ["tee", "notes.txt"], "cwd": "{dir}", "stdin": true}}`. `glisk act` pipes
  it; `glisk plan` gives `["sh", "-c", "printf %s \"$0\" | \"$@\"", VALUE, ...argv]`, the
  value a parameter of `sh` (never part of its script), so a host runs argv as it is.
- `params`: `{"dir": "what it is", "base": {"about": "…", "default": "main"}}`. Values come with
  `--param NAME=VALUE` (`--param-file NAME=PATH`: the file's text) on `data`, `act`, `plan`,
  `build`, `text`, `tree`, `herdr`, `html`. `{name}` in any command word or `cwd` is the value
  (`{{` `}}`: braces); an undeclared `{x}` is refused when the package is read. A filled word that
  did not start with `-` may not start with `-`, and neither may a value a button passes: no value
  becomes an option. The values are in the data under their names.
- A command is a list of words (its output is JSON), or `{"run": [words], "read": "json" | "jsonl"
  | "text" | "lines" | "columns" | "records" | "diff" | "paths" | "images", "columns": ["hash", "time:number", "subject"], "cwd":
  "{dir}"}`: `jsonl` a list of values, one JSON value per line (blank lines skipped; a line that
  is not JSON gives `{"error", "line"}` in its place), `paths` path lines (`find`, `git
  ls-files`) nested into an object for `walk` (a folder an object of what is in it, a file
  `true`; a path ending in `/` or that another goes on from is a folder, so an empty folder needs its `/`: `find . -mindepth 1 ( -type d -printf %p/\n ) -o -print`), `text`
  the whole output (without its last newline), `records` as `columns` but each record ending in a NUL (`git log -z`: a last
  column may hold lines and tabs), `images` picture paths, one per line (`find
  pics -type f`), as `{path, name, w, h}`: the size in pixels read from each file's header (PNG,
  JPEG, GIF, WebP, BMP; `null` for a file that is none of them, so a widget writes `p.w ?? 0`;
  a relative path is the command's `cwd`'s; the files are read where glisk reads the output, so
  for a space on another machine its sizes are `null`), `lines` a list of texts, `columns` a list of
  records split at tabs (the last column takes the rest; `:number` reads a number). A source
  command may add `"or": <value>`: its data when it exits with an error (`build` then uses it
  instead of failing; an action's failure is always reported).
- An action may be `{"steps": [command, ...]}`: run in order, stopping at the first that fails;
  the button's values go after the last step's words, and the last step's output is the result.
  `"into": "diff"`: the output fills only that part of the data, kept over later refreshes of
  the source. `"answer": true`: a click answers the intent; record `{action, args, ok, printed}`
  and tell the agent. An answer may have no command (`{"answer": true}`: only recorded).
- Other keys are ignored.

### Running a package's commands from a host

The host runs the commands itself, on the machine of the widget's space (`~` there), and glisk
makes every rule: it fills parameters before and reads output after.

    glisk plan @NAME --param k=v ...                 {"commands": [{"key"?, "argv", "cwd"?}, ...]}
                                                      the source: run them all (independent)
    glisk plan @NAME ACTION [VALUES...] --param ...  {"steps": [{"argv", "cwd"?}, ...], "answer"?: true}
                                                      run in order; stop at the first that fails
    glisk build @NAME [ACTION [VALUES...]] --param ... --outputs '[{"code": 0, "stdout": "...",
        "stderr": "..."}, ...]' [--previous DATA]
        outputs in plan order (for steps: up to the one that failed). Prints one line, exit 0 or 1:
        {"ok": true, "data": {...}}                    the new data, checked against the layout
        {"ok": true, "printed": "...", "refresh": true}  an action without data or `into`: what it
                                                       printed; refresh: run the source again
        {"ok": false, "error": "`git push -u origin x` failed (exit code 1): ..."}
        and "answer": true for an answer.

`--previous` is the data shown now: the source keeps the parts `into` actions fill from it, and
an `into` action is merged into it. The view keeps that data and passes it back.

Times: `when($t)` in a layout says a unix time (seconds, or milliseconds) from the clock of the
one binding it, and `past($t)` is true once it is over (false without a clock): the CLI uses its computer's, the web page passes `Date.now()`, the WASM request
takes `"now"` (unix seconds); without it, a UTC date.
