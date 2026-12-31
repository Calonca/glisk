# glisk: a tiny language for small data-driven UIs

A widget is a `*.glisk` file: a few indented lines that look like the UI. It holds no data; data
is passed when it is shown.

## 1. The language on one page

One element per line, its words and attributes after it, children indented by two spaces.

What an element does when something happens to it is a **hook**: `on_<event>: <pipeline>`. The
pipeline is any of `set <state> = <value>[, <state> = <value>]`, `send <text>`, `run <action>
[value, ...]`, `expand` and `copy <value>` (see "Actions"), and may end with `if <bool>`. One hook
may end the element's line (`button "+" on_click: set n = n + 1`); several go on their own lines
right under the element, indented, before its children:

```
list r in $rows follow scroll-to=jump
  on_click: set pick = r.id
  on_scroll: set atend = ev.at_end
  text r.name
```

In a hook, `ev` is what happened: `on_click` (`ev.url` on an `md` text: the link's url),
`on_input` and `on_enter` (`ev.value`: the text in the box), `on_hover` (`ev.over`), `on_point`
(`ev.x`, `ev.y`, `ev.over`), `on_seek` (`ev.at`), `on_drop` (`ev.item`, `ev.index`), `on_draw`
(`ev.points`), `on_view` (`ev.zoom`; `ev` itself is the part in view) and `on_scroll`
(`ev.at_end`, `ev.pan`, `ev.first`, `ev.last`); `on_move` has none. A `key`, an `at` and a `when` take the pipeline
itself, without a hook: `key "x" "done" set done[sel.id] = true`.

```
text <value> [strong|muted|big|small|good|bad|warn|accent|mono|right|strike] [width=N] [fill]
     [white-space="normal" [max-lines=N]]   over several lines (at most N, the last ending "…")
     [code=<file name>] [sync-scroll]   code: coloured as that file's language; sync-scroll: moves
                                    with its list's sideways scroll
     [md [on_click: …]]             md: inline markdown (bold, italic, `code`, ~~strike~~, links);
                                    on_click: what a link does, `ev.url` its url
markdown <value> [on_click: …]   a whole Markdown text (a pull request's body): headings,
                                paragraphs, lists, quotes, code blocks, tables; on_click: what a
                                link does, `ev.url` its url; otherwise a column's properties;
                                height=N: N tall, scrolled when longer
image <path> [width=N] [height=N] [pan]   pan: as wide as its place (or its width), 240 tall
                                (or its height), the picture fitted; dragged it pans, the wheel
                                zooms about the pointer (fit to 8×), a double click fits
     [on_click: …]              clicked (a thumbnail): `on_click: set pick = i`; in a list's row too
     [zoom=S on_view: set S = ev.zoom] [pixels W H]   with pan: S a number state kept to the zoom
                                in % (0 fitted); pixels: the picture's size, so 100% is known
row [gap=N] [flex-wrap="wrap"] [fill] [tint] [overflow-x="auto"]   children side by side;
                                   overflow-x="auto": sideways, each child kept at its width (a
                                   board's columns, `column width=220`), past the edge scrolled to
                                   (a bar to drag), never reported
column [gap=N] [fill] [tint]       children one under the other
stack [width=N] [fill] [tint]      layered children: the first sizes the box, the rest overlay it
                                   filling its bounds; empty overlay space lets clicks pass through
                                   to the layer beneath (multi-day calendar bars over day cells,
                                   badges over an image, a canvas over a row)
bar <number> [max=<number>] [width=N] [fill] [on_seek: … ev.at …]   fills its row's room (`fill`
                                says so; a bar does it anyway)
    [height=N] [limit=<number>]   height: its thickness (8 by default; 14 a meter's track), a
                                pill however thick; limit: a 2 px line across it at that value
                                (of `max`), past its edges: a limit, or where an even pace is now
chart <list of numbers> [kind="line"] [height=N]   bars unless kind="line"
canvas W H [pan]                shapes drawn in a W × H space, as wide as its place, as tall
                                as that aspect makes it; `pan`: dragged or wheeled, Ctrl+wheel zooms,
                                a double click fits. Its children: shapes, `for`, `if`. In a list's
                                row: as tall as the row, 12 px a unit wide or `fill`;
                                `canvas W layer="behind"`: under a `list` line, behind its rows,
                                `y` counting rows; `zoom=z`, `fill`, `on_draw`: see below;
                                `canvas 16 16 layer="tab"`: the icon of the widget's tab (see INTERFACE.md)
  rect x y w h [radius=N]       shapes: filled in a meaning colour (accent by default), or
  circle x y r                  `hollow` (stroked, `stroke=N`); `line` is stroked. A click
  line x1 y1 x2 y2              (`on_click:`) goes to the top shape with one under the pointer.
  path "M x y L x y Q cx cy x y C ax ay bx by x y Z"   (absolute; a wrong path draws nothing)
  poly <list of {x, y}>
  label x y <text>              its left end at x, its middle at y, 12 units high
  label x y <text> fixed        12 pixels high whatever the zoom (a name on a map drawn
                                fitted, small); a line's stroke is never under a pixel in Herdr
  label x y <text> align="center"   centred on x (else from x, cut with "…" at the canvas's edge)
  line … arrow                  an arrowhead at its end (a graph's edge)
  line … stroke=2 fixed         (and a hollow shape's) stroke in screen pixels whatever the zoom
  polyline <list of {x, y}>     a line through the points (a drawn one: `on_draw`)
  picture <path> x y w h        a picture fitted in that box
button <label> [selected=<bool>] [fill] [primary] on_click: PIPELINE   (`fill`: the room its row
                          leaves; `primary`: a filled plate for the page's one main action. One
                          primary per page: a widget is part of a page (its host usually has
                          its own), so its buttons are secondary unless it is the whole page.
                          Every button is 24 px high, in a list's row too)
                                         PIPELINE: any of `set <state> = <value>[, <state> = <value>]`
                                         (the widget's own state), `send <text>` or `run <action> [value, ...]`,
                                         `expand` (show it full screen) and `copy <value>` (on the
                                         clipboard): see "Actions"; it
                                         may end with `if <bool>`: there only while it holds (a
                                         row without a hash is not clicked)
toggle <state> <label>
input <placeholder> value=<state> [lines=N] [width=N]
  on_input: set <state> = ev.value
  [on_enter: PIPELINE]
                          a one-line text box holding a text state (typing sets it, the widget
                          is bound again); Enter does `on_enter`, `ev.value` the text typed
                          (`on_enter: set added = ev.value, q = "" send "add {ev.value}"`).
                          `lines=N` (2 to 40): a box of up to N lines (notes), as tall as its
                          text; Enter adds a line, or with `on_enter` Enter does it and
                          Shift+Enter adds a line (a chat box: the host tells them apart, the
                          widget only sees the hook). Not in a list's row
chip <label> [icon=NAME] [meaning words]    a small pill: features, categories, tags; in a
                                            short row it gives way with "…" (see "Rows that are short"). With a
                                            meaning it is a status stamp, the word on a tenth of
                                            the colour, `icon=dot` its mark (`chip "Near the
                                            limit" warn icon=dot`); without, an outlined tag
dot [meaning words] [hollow] [rail]         a small round mark: a state at a glance; `rail`
                                            joins it by an unbroken line to the rail dots of
                                            the rows before and after it (a column's rows or
                                            a list's rows; the dot among the row's own
                                            children): from the row's top when the row
                                            before has one, on to the row's bottom and
                                            through the gap when the row after has one. Rows
                                            may differ in height; a row without one breaks
                                            the line (a commit tree, steps)
icon NAME [width=N] [meaning words]         one of a fixed set (`glisk icons`); NAME may also
                                            come from the data, checked when the data arrives
for x in <list>           repeats its children; `for x, i in <list>` also gives the index
list x, i in <list> [as NAME] [selected=<bool>] [height=N] [scroll-to=<number>] [scroll-width=N] [follow] [drag=VALUE]
  [on_click: …] [on_move: …] [on_hover: …] [on_drop: …] [on_scroll: …]
                          a list that scrolls: one row per item (its children), all rows one
                          height; a click on a row does `on_click`; the `selected` row is kept in
                          view: when it changes (a key, a click elsewhere) and is out of view, the
                          list scrolls to it, else it stays put; `scroll-to`: the row scrolled
                          to the top when it changes, its sideways pan back at its start (a diff's
                          next file opens at its first column); `scroll-width`: its longest line in
                          characters (0: none), its `sync-scroll` texts then pan sideways together
                          `follow`: kept at its end as rows arrive (a log, a chat), unless
                          the person scrolled up; `on_scroll: set s = ev.at_end`: a true/false
                          state the host keeps set to whether the list is scrolled to its end; a
                          negative `scroll-to` is the last row (the list scrolled to its end), so
                          a chat's "new messages" control is `state jump = -1`, `list … follow
                          scroll-to=jump` with `on_scroll: set atend = ev.at_end`, and
                          `button "New messages ↓" on_click: set jump = jump - 1` under `if not
                          atend`; `on_scroll: set a = ev.first, b = ev.last`: number states the
                          host keeps to the first and the last row in view (a diff's file tree
                          marks the file at the top of its changes); `on_move`: what Up/Down do on the row they reach
                          (default: the row's click), so moving can differ from opening; a
                          `button` in a row is its own click (✓, ✕, an expand arrow), apart
                          from the row's (a toggle is not allowed there: use a map state);
                          `as sel`: names the selected row's item (the first row whose
                          `selected` holds) for the widget's keys, as in
                          `key "x" "done" set done[sel.id] = true`; while no row is selected
                          (or the list is empty) a key whose pipeline reads `sel` does nothing,
                          as with `if` false. Only a list outside `for` and `list`
key "<name>" ["<label>"] PIPELINE   a key does PIPELINE; the label goes in the hint bar
at <time> PIPELINE        PIPELINE done once when the clock passes <time> (unix seconds, as `now`):
                          a track's end, `at started + $track.len set track = track + 1, started =
                          now`; outside `for` and `list`, under `if` only while shown; a time
                          already past when first shown is not done (opening it later repeats
                          nothing). A pipeline's `now` is when it is done (the host binds again
                          when the tree shown is older than 250 ms)
when <bool> PIPELINE      PIPELINE done once each time <bool> becomes true (also when first
                          shown true); outside `for` and `list`, under `if` only while shown:
                          "N new lines" is `state mark = 0`, `when not atend set mark =
                          len($lines)`, `text "{len($lines) - mark} new lines"` under `if not
                          atend`
use "<widget>"            another library widget's elements here, and its states (a shared part)
if <bool> / else if <bool> / else
popover <bool> [on_click: …]   its first line is what it hangs from; the lines after it float
                          under it while the condition holds, over what follows (a "more" menu);
                          a press outside them does `on_click`: `popover menu on_click: set menu =
                          false`, then `button "more {n}" on_click: set menu = not menu`, then the
                          choices, each `button x on_click: set picked = x, menu = false`. A click
                          on the first line is its own (here it closes the menu too); where that
                          line has nothing to click, a press on it counts as outside. Not in a
                          list's row
let <name> = <value>      a value worked out once per bind, named for the lines after it in its
                          block (and their children); the widget's own `let`s (not indented)
                          hold everywhere in it. Draws nothing
state <name> = <first value> [kept]   (top of the file; the only state a widget has; `kept`:
                               the host keeps its value when the widget is shown again). A first
                               value is a number, true/false, plain text, `{}` (a map) or `[]`
                               (a list)
style <name>              (top of the file, with `state`) a named set of CSS attributes on the
  <attribute>=<value>     lines under it; an element takes it with `class=<name>`. The design
                          system's type ladder is built in, each a size, weight and line height:
                          large_title 26/500/32, title 22/500/26, title_2 17/500/22, title_3
                          15/500/20 (display); headline 13/600/16, body 13/400/16, label
                          13/500/16, callout 12/400/15, subheadline 11/400/14, caption
                          10/500/13 (text); code 12/15, code_small 11/14 (mono). One figure a
                          pane in large_title or title, names in headline or label, meta in
                          subheadline `muted`: `text a.name class=headline`
fn <name>(<a>, <b>) = <value>   (top of the file, with `state`) a helper: `fn tone(lv) = "bad"
                          if lv == "ERROR" else "muted"`, called as `tone(r.level)`. Its value
                          reads only its parameters (no `$data`, states, `now` or loop names: pass
                          them in) and calls only the standard functions and the fns above it,
                          never itself. `it` inside it is a list function's item there, as in
                          `fn done(xs) = count(xs, it.done)`
-- a comment; the first comment lines are the widget's description
```

`gap=N`, `width=N` and `height=N` with a number (or a value in parentheses) set the element's own
gap (a row, a column) or size (`width`: a text, image, row, column, stack, bar, chart, icon or
input; `height`: an image, chart or list), as the reference layout and the binders read them;
elsewhere they are CSS attributes.

Any element (but a canvas's shapes) also takes **CSS properties as attributes**, written as
in HTML: `column padding=8 gap=6 border-width=1 border-radius=6`. `glisk css` lists them all.

**Common looks**, all from the words and attributes above:

```
row gap=0 height=1 background-color="border"           -- a divider between rows
chip t border-width=1 border-color="border" background-color="transparent"   -- an outlined chip
row width=28 height=28 border-radius=14 background-color="accent 20%" justify-content="center" align-items="center"
  text "AE" small                                       -- initials in a circle
text "Done" text-align="center" fill                    -- centred text
row gap=6 padding=6 border-bottom-width=2 border-color=("accent" if tab == i else "transparent") on_click: set tab = i
  text t.name                                           -- a tab: a row clicked as a whole,
  chip "{t.n}"                                          --   a pill in it, a bar under the chosen one
text "{i % 2}"   upper(t)   concat($a, $b)   flatten(map($cols, it.cards))   abs(x)   sqrt(x)
min(a, b)   max(a, b, c)                                -- the smaller or larger of numbers
```

More looks people expect (each one the way to draw it; the near misses look broken in Herdr):

```
canvas max(r.depth, 0.01) 1                             -- a tree's guide lines (in a list's row,
  for d in take([0, 1, 2, 3, 4, 5, 6, 7], r.depth)      --   before its text): they join from row
    line d + 0.5 0 d + 0.5 1 color="muted 50%"          --   to row; a "│" text leaves gaps
button ("✓" if done[t.id] else "") width=18 height=18 padding=0 border-radius=4 border-width=1 border-color=("accent" if done[t.id] else "muted") background-color=("accent 35%" if done[t.id] else "transparent") color="fg" on_click: set done[t.id] = not done[t.id]
                                                        -- a checkbox (a task list, a markdown
                                                        --   `- [x]`); not "[ ]" text or a dot
text e.title small clip background-color="blue" padding-left=2 border-radius=3
                                                        -- an event on a calendar day: a text on a
                                                        --   solid colour is drawn dark, to be read
column gap=0 fill                                       -- a month: the weeks `fill`, sharing the
  stack fill                                            --   height; `stack` overlays multi-day bars
    row gap=0 fill                                      --   above the clickable day cells without
      column fill border-right-width=1 border-bottom-width=1 border-color="border" on_click: set sel = ds
        text "{d}" small                                --   splitting bars at cell borders
    column gap=2 padding-top=18                         --   (empty overlay space clicks through)
      row gap=0 height=14                               --   use `flex=(span)` + spacers across 7
        row flex=(gapCols) min-width=0                  --   columns so bars align to cell edges
        text e.title small clip flex=(span) min-width=0 background-color="blue" padding-left=3 border-radius=3
        row flex=(tailCols) min-width=0
popover menu on_click: set menu = false                 -- tabs that do not fit: a "more" menu
  button "{n} more ▾" on_click: set menu = not menu     --   floating over the list, not an `if`
  button x on_click: set tab = x, menu = false          --   column pushing it down
button ("❚❚" if playing else "▶") width=40 height=40 border-radius=20 background-color="accent" on_click: set playing = not playing
                                                        -- a round play button; ⏮ ▶ ❚❚ ⏭ ⇄ ↻ on a
                                                        --   button are drawn as icons
polyline [{x: a.end, y: ai + 0.5}, {x: a.end + 0.5, y: ai + 0.5}, {x: a.end + 0.5, y: i + 0.5}, {x: t.start, y: i + 0.5}] stroke=1.5 fixed arrow color="muted"
                                                        -- a timeline's dependency: an elbow from
                                                        --   the end of the one before to the start
                                                        --   of this one, an arrowhead, 1.5 px
list r in justify(pics, it.w / it.h, width - 24, 120, 6)   -- a justified gallery: rows a little
  row gap=6 padding-bottom=6                            --   narrower than the pane, a gap under
    for c in r.items                                    --   each (a list puts none between rows)
      image c.item.path width=(c.w) height=(c.h)
```

A row or column takes `on_click:` (any pipeline: `set`, `send`, `run`, `expand`, `copy`) and is
clicked as a whole (not in a list's row: the list takes the click there).

**Changing a list by its rows' places**: `list x, i in …` (and `for x, i in …`) gives each row
its index, so a row's buttons can change that one item and save the list:

```
state items = []
list t, i in items
  row gap=6
    button ("✓" if t.done else "○") on_click: set items = take(items, i) + [merge(t, {done: not t.done})] + skip(items, i + 1)
    text t.text fill
    button "✕" on_click: set items = take(items, i) + skip(items, i + 1) run save items
```

- **Data is marked with `$`**: `image $path`, `for pic in $pictures`, then `pic.caption` inside the loop.
  Everything without `$` is the widget itself. A widget never contains data or says where it comes
  from: everything marked `$` arrives when it is shown, so one widget takes different data each time.
- **Values**: numbers, `"text"` with `{expression}` inside (a brace itself: `\{` `\}`; also
  `\"` `\\` `\n`; any other character, `|` and `#` too, is itself), `true/false`, `a.b`, `list[i]`,
  `+ - * /`, `== != < <= > >=` (a missing value, such as a map state's absent key, is nothing:
  it equals `false`, `0` and `""`, so `done[t.id] != t.done` holds as expected), `and or not`,
  `a if cond else b`, `full` (true when the host shows
  the widget full screen), `width` and `height` (the widget's size in pixels: `if width < 320`;
  the host binds again on resize), `now` (the host's clock), and functions. `when(t)` says a
  unix time from the host's clock ("in 2 h 5 min"), `past(t)` is true once it is over; relative
  on purpose: "resets in 2 h" reads better than a clock time in the wrong zone.
- **Shaping data, without lambdas**: a list function's later arguments are worked out for each
  item, which they call `it`: `filter($jobs, it.state == "running")`, `sort($jobs, it.cpu, desc)`,
  `group($files, it.dir)` (records `{key, items, count}`), `count`, `index`, `unique`, `sum/max/min`
  with a key; `take skip slice reverse has join keys entries`; text: `split contains starts ends
  lower upper trim replace substring pad string number len`, and `+` with text on a side joins
  as text (`$name + " bed"`); numbers: `round(x, 1)`,
  `string(x)` for a number whole (0.6180339887, where a text shows 0.62), and `fixed(x, 1)` for text with exactly that many decimals ("1.0" beside "1.8": a column's points
  line up, with `right` and a fixed `width`); time: `date("2026-11-28T10:30")`
  (unix seconds, UTC without a zone), `day clock weekday days`. `it` is the usual form: no names
  to invent, and a small model writes it right the first time. Only when a function sits inside
  another one's argument and both items are needed is the inner or outer item named:
  `filter($beds, count(it.plants, p => p.frost or it.name == "South") > 0)` (`p` the plant,
  `it` still the bed); a name is only a list function's argument. A `where` clause on `for`
  would be a second way to say `filter`. No functions beyond pure `fn` helpers, no recursion, no loops
  beyond the lists': a widget stays a pure function of data and state, and always ends.
- **Values made in the widget**: a record `{name: q, frost: false}`, a list `[a, b]`; `+` on
  lists joins them, `concat(a, b, …)` too; `map($beds, it.name)` makes a list of values, one per
  item; `merge(b, {open: 2})` is a record with fields set or added (later ones win);
  `a ?? b` is a, unless it is missing (nothing), then b: a place in the data read that way may be
  missing or null (`$extra ?? []`; `glisk shape` says "may be missing"). A list state starts as
  `[]` and grows by clicks: `input "New plant…" value=q` with `on_input: set q = ev.value` and
  `on_enter: set added = added + [{name: ev.value, frost: false}], q = ""` under it. A record made here has the fields written (a field it lacks is an
  error at check time); `{` `}` cannot be written inside the braces of a text in quotes.
- **Styling with CSS attributes**: CSS's names, a subset Herdr draws and both layouts lay out
  the same. A bare number is px (`padding=8`); other values are quoted (`width="50%"`,
  `white-space="nowrap"`, `justify-content="space-between"`); a value worked out goes in
  parentheses (`font-weight=(600 if it.open else 400)`), and a keyword or colour in it is written
  out in each branch (`color=("bad" if b.frost else "good")`), so the checker knows them.
  Colours are the theme's names, so they follow it: `fg muted accent good bad warn blue purple
  cyan border track selected transparent` (blue, purple, cyan: its terminal colours 4 to 6), a
  faint one `"good 12%"`. A canvas's shapes take `color=` too, and one of a written-out list
  is picked by index: a lane's `color=(["accent", "blue", "purple", "cyan", "good"][i % 5])`. `line-height` is a multiplier (`1.5`) or
  `"20px"`, as in CSS. No inheritance: a column passes no font or colour down. Sets:
  `style card` at the top, its attributes on the indented lines under it, then `class=card` on
  an element (what the element writes itself wins). Boxes are border-box: `width` counts the
  padding and border. A button's or chip's `padding` replaces its own on the sides given
  (`padding-left=0 padding-right=0`: as narrow as its label, a calendar's day numbers).
- **Text size**: Herdr's zoom (150%) makes everything, text and px alike, that much bigger, so a
  widget has its pane's size divided by it (`width` is 186 in a 280 px pane at 150%): sizes in px
  keep their proportions to the text, and what changes is how much fits. `glisk check WIDGET
  DATA --size 280x600 --zoom 1.5` lays it out so; it reports a `clip` or `fill` text squeezed
  until hardly a letter shows (the fixed widths beside it took the room: drop a column below a
  `width`).

  ```
  style card
    padding=8
    gap=4
    border-width=1
    border-radius=6
  for b in $beds
    column class=card
      row gap=6 justify-content="space-between"
        text b.name font-weight=600 flex=1 min-width=0 text-overflow="ellipsis" white-space="nowrap"
        text "{b.plants} plants" color=("bad" if b.frost else "good") font-size=11
  ```

  The style words are exactly CSS attributes, put in their place when the widget is read (the
  tree carries the attributes, never the words): `strong` font-weight=600, `muted`
  color="muted", `big`/`huge` font-size=17/24 font-weight=600, `small` font-size=11
  color="muted" (not on a solid `background-color`: a text there takes the background's colour), `mono` font-family="mono" font-size=12, `good bad warn accent` color (on a bar,
  dot, icon or chart: its fill; not on a row or column), `right` text-align="right", `strike`
  text-decoration="line-through", `fill` flex=1 min-width=0, `clip` text-overflow="ellipsis"
  (with overflow and white-space cutting with "…"), `tint` on a row, column or stack
  background-color="<meaning> 11%" (without one "fg 7%") border-radius=3. Where two
  words set one property the stronger wins: `bad` over `good` over `warn` over `accent` over
  `muted`; `huge` over `big` over `small` over `mono` for the size. A word with `if` (`strong if
  t.done`) sets its attribute only while that holds. A word and an attribute that set the same
  property on one element are refused, and a `class`'s attribute gives way to the element's own
  words. The other words are not style: `md`, `sync-scroll`, `hollow`, `rail`, `fixed`,
  `arrow`, `pan`, `follow` say what an element does.
  Left out, each with a reason at check time: placing by hand (`position`, `transform`: use a
  canvas), grid (a row's `flex-wrap="wrap"`), `display="none"` (`if`), shadows and animation, `letter-spacing`,
  line clamps (but `max-lines=`), `text-transform` (`upper()`), named fonts (the theme's sans and mono only), em,
  rem, vw, calc(), colours not from the theme, and for now `flex-basis`. `flex-shrink=0` keeps a
  chip or a `clip` text whole in a short row (1, the default, lets it give way).
  Text widths stay an estimate: a width per kind of letter (space, narrow letters, m and w,
  capitals, digits, small letters, signs; wide CJK and emoji), measured on what Herdr draws and
  taken 8% wider (bold 7% more, mono 0.6 of the size but CJK and emoji as wide as in other
  text, and wrapped mono lines cut by those widths), so a text is never estimated narrower
  than it is drawn; the boxes round it (padding, border, margins, gaps, sizes) are exact in both
  layouts. A row or column in a column spans it unless `align-items`/`align-self` says
  otherwise, as gpui and the page stretch it (other elements keep their own width).
- **A selected row is kept by its key, never its number**: `state pick = ""` / `list t in
  sort($tasks, it.due) as sel selected=(pick == t.id) on_click: set pick = t.id`. A row number
  (`set pick = i`, `selected=(pick == i)`) points at another row as soon as the list is sorted again, filtered, or the
  data adds a row above, so the selection drifts. The key is the item's own id (`t.id`, a path,
  a commit's hash); `as sel` then names its item for keys (`key "x" set done[sel.id] = true`), and
  a detail pane reads it: `let cur = filter($tasks, it.id == pick)[0]`. A number is right only
  for things with no identity of their own: tabs, pages, a step in a fixed list.
- **Columns with a header over a list** (processes, files): a list's rows sit 6 px in on the
  left and 16 px on the right (6 and the scroll bar's 10), so the header row outside the list
  takes the same insets, `row gap=8 padding-left=6 padding-right=16`, and each column the same
  width in both (`text "Plants" muted small width=60 text-align="right"` over `text "{b.plants}"
  mono width=60 text-align="right"`), the first column `fill` in both. Without the insets the
  header's columns end 16 px right of the rows'.
- **Items in a list, apart**: rows that run together read as one block. A divider under each:
  `row gap=8 padding-top=6 padding-bottom=6 border-bottom-width=1 border-color="border"`; or a
  card for items of several lines (a board's tasks, notes): `column gap=4 padding=10
  margin-bottom=8 border-width=1 border-color="border" border-radius=6 background-color="fg 4%"`,
  its title `strong` with a `chip` beside it, the rest `muted small`.
- **Trees without recursion**: `tree_rows($tree, it.children, open[it.id])` gives one row per node
  with `depth`, `kids` and `open`, children after their node while it is open; one virtual list
  draws it (indent by `depth`). Which folders are open is a map state: `state open = {}`, a
  click `on_click: set open[r.id] = not open[r.id]`, read `open[r.id]` (missing: nothing, false).
- **Rows that are short**: when a row's children don't fit, `fill` texts give way first, then
  `clip` texts and chips together, each in proportion to its width (a chip down to "…" and its
  icon); other texts give way last (and the check reports them cut). `flex-shrink=0` keeps a
  chip or clip text whole: `chip "v1.2" flex-shrink=0`. Branch chips then never push a date out.
- **Hover**: `on_hover: set over = (t.id if ev.over else "")` on a `list` (each row with its
  item), a `row`, a `column` or a `stack` sets the state while the pointer is over it, and back to
  the state's first value when it leaves (unless something else set it meanwhile); the value after
  `else` is written as that first value (`state over = ""`). A row's ✕ only on the hovered row
  (`if over == t.id`), a detail line for what the pointer is on. Not a map state, and the hook
  only sets states.
- **Links** that open: `text line md white-space="normal" on_click: set url = ev.url` (or
  `on_click: run open ev.url`) with `"see [the guide](https://example.org/beds)"`: the label is
  drawn as a link, and clicking it does the text's `on_click` with `ev.url` its url. Details under "Rich text in a line".
- **Rich text in a line** (`md`): `**bold**`, `*italic*` or `_italic_`, `` `code` ``, `~~strike~~`,
  `==marked==` (on the accent's faint fill: a search's match) and `[label](url)` are read into
  the text's runs (`runs: [{text, b?, i?, mono?, s?, mark?, link?}]`); the
  text is their letters, so it wraps, splits in a list's rows and is measured as drawn (a bold run
  7% wider, a code run mono). A mark opens only where it closes later (`2 * 3`, `snake_case` stay
  as they are), and `\*` keeps a mark literal. A link is drawn in the accent, underlined; it does
  the text's `on_click` with `ev.url` its url (`text line md white-space="normal" on_click: run
  open ev.url`, `on_click: set url = ev.url`), and without a hook it is only drawn; glisk itself never opens anything. Block markdown (headings,
  lists, quotes) is the `markdown` element. Not inside one text: headings, lists,
  tables, images, raw HTML (literal). A link's click is not allowed in a list's row (the row is
  clicked as a whole; its marks are drawn there).
- **Thumbnails**: `image p.path width=(cw) height=(h) on_click: set pick = i` is clicked as a button is, also
  inside a list's row (a grid of pictures in one row: each finds its own click). Not with `pan`.
- **Any picture is shown large when clicked**, without asking: an `image` with no `on_click` (and
  not inside a row, column, stack or list row that has one, whose click it is) opens over
  everything: the wheel zooms about the pointer, a drag pans, a double click fits (or, from
  fitted in Herdr, shows its own pixels), Escape or a click beside it closes. A terminal has none.
- **A picture to look into**: `image "images/{$pics[picked]}" pan height=400` (a gallery's
  big view). The host keeps the view by the image and its picture, so the next picture starts
  fitted, and never lets an edge into the box. Not in a list's row (a drag there scrolls the
  list). There is no rotate or crop. With `fill` it takes the room left in its column (full
  screen, or a pane the host gives it), at least its `height`: `image p pan fill height=200`.
- **The zoom as a state**: `image cur.path pan pixels cur.w cur.h zoom=z on_view: set z =
  ev.zoom` (`state z = 0`): `zoom=z` and the hook go together. The
  host keeps `z` to the zoom in % of the picture's pixels, 0 while fitted (`text ("fit" if z == 0
  else "{z}%")`), and the widget may set it: `button "100%" on_click: set z = 100`, `button "fit"
  on_click: set z = 0`
  (zoomed about the middle). With `pixels` a double click switches between fit and 100% (about
  the pointer) and the wheel goes up to 800%; without, `z` is in % of the fitted picture
  (200: twice as big) and a double click fits. Set `z = 0` with the next picture to start it fitted.
- **Following the pointer**: in `on_point`, `ev.x` and `ev.y` are where the pointer is: on a
  canvas in its units (as its view is panned and zoomed), on a row, column or stack from 0 to 1
  across it; `ev.over` is whether it is over the element. The hook may set several number states,
  each `(… if ev.over else <its first value>)`: `state px = 50`, `state py = 30`, `canvas 100 60
  on_point: set px = (ev.x if ev.over else 50), py = (ev.y if ev.over else 30)`, then `circle 43 +
  (px - 50) / 10 28 + (py - 30) / 10 2.5` (an eye that looks at the pointer); `row on_point: set
  lean = (ev.x if ev.over else 0)` for a hover effect along a row. While
  the pointer moves over it the host binds with its place and sets the states (at most once a
  frame; a slow widget every 50 ms), and puts their first values back when it leaves. Not on a
  list (its `on_hover` names the row's item) and not in a list's row. Nothing outside the widget, while
  the pointer is still, or by touch. The tree carries `point: [states]`; bound for one place
  (env `point: {id, x, y}`) the element has `pointed`, the sets.
- **Drawing**: a map, a graph, a timeline with arrows: `canvas 400 200 pan`, then
  `for b in $beds` / `rect b.x b.y 90 50 good on_click: set bed = b.name` / `label b.x + 8 b.y + 25
  b.name`. The data gives places in the canvas's units; the canvas scales them to its width.
  A negative value is written in parentheses: `label 4 (-2) "x"`. A `let` in it works a value out
  once for the shapes under it: `for c in $dots` / `let r = c.size * 2` / `circle c.x c.y r`.
- **A drawing's zoom as a state**: `canvas 400 300 pan zoom=z on_view: set z = ev.zoom`
  (`state z = 0`): the host keeps `z` to the zoom in % of the fitted drawing, 0 while fitted
  (`text ("fit" if z == 0 else "{z}%")`), and the widget may set it: `button "fit" on_click: set
  z = 0`, `button "200%" on_click: set z = 200` (about the middle). A double click fits. Thousands
  of shapes draw (a few paths, built over several frames in Herdr). `max-zoom=800`: it zooms in at
  most 8× the fitted drawing (`pan zoom=z max-zoom=800`); `max-zoom=800 world`: at most 800 % of
  world scale, a unit drawn 8 pixels wide (a map whose units are metres, a picture's pixels),
  however big the drawing is (never less than fitted).
- **Panning**: a drag pans a canvas with `pan`; the middle button drags it too; the wheel pans
  (Shift+wheel or a trackpad's swipe sideways); Ctrl+wheel, or a trackpad's pinch, zooms about
  the pointer.
- **What is in view**: `canvas … pan on_view: set v = ev` (`state v = {}`; with a zoom state,
  `on_view: set z = ev.zoom, v = ev`): the host keeps `v` to the part in view, `{x, y, w, h, scale}` in the canvas's units (`scale`: the zoom in %, screen pixels a unit,
  fitted too: `"{v.scale}%"`), set once a pan or zoom rests (`{}` until the first):
  `len(filter($dots, it.x >= v.x and it.x <= v.x + v.w and it.y >= v.y and it.y <= v.y + v.h))`.
  `fps` is how many frames the host drew in the last second (0 on a page): `text "{fps} fps"`
  with `tick 1` at the top to show it each second.
- **Loading is not empty**: `loading` is true while the host is still fetching the data the first
  time (false on a page and in the CLI), so the empty line waits for it:
  `if loading` / `text "Loading…" muted small` / `else if len($procs) == 0` / `text "No processes" muted small`.
  The empty line goes beside the list, not inside its row: `check` refuses an `if` in a row
  that reads the whole list and not the row (each row would draw empty).
- **Rows of values**: data like `[[10, 20, 5, "red"], …]` is read by place, each its own kind:
  `circle c[0] c[1] c[2] color=("bad" if c[3] == "red" else "good")`; `get(c, 0)` the same.
- **Pictures with their sizes**: a source `{"run": ["find", "pics", "-type", "f"], "read":
  "images"}` gives `{path, name, w, h}` per picture, its size read from the file (PNG, JPEG, GIF,
  WebP, BMP; `null` when unknown: `p.w ?? 0`), for `justify` or an aspect: no `file` command.
- **A shape's own colour**: colours are the theme's everywhere, but a canvas's shapes may take
  their own, written out: `circle 40 30 20 color="#e8a25c"` (a cat's fur, an album cover, a
  calendar's kinds): `#rgb`, `#rrggbb` or `#rrggbbaa`, also as `("#e8a25c" if c else "warn")`.
  They do not follow the theme, so keep them for what has a colour of its own.
- **A picture in a drawing**: in a canvas, `picture p.file p.x p.y 160 120` draws the picture fitted
  in that box of the canvas's units (pans and zooms with it); it takes a click as a shape does
  (`on_click: set picked = p.name`). Outside a canvas the element is `image`.
- **Drawing with the pointer**: `canvas 400 300 on_draw: set strokes = strokes + [ev.points]`: a
  press and drag draws a line (the host shows it as it is drawn); let go, `on_draw` is done with
  `ev.points` the line's points, a list of `{x, y}` in the canvas's units. `polyline s` draws
  a line through such points: `for s in strokes` / `polyline s stroke=3`. On a drawing canvas a drag
  draws; with `pan` the middle button and the wheel still pan, Ctrl+wheel zooms.
- **A canvas that fills the pane**: `canvas 400 300 pan fill` takes the room left in
  its column (as a list without `height=`; at least 120 px), its drawing fitted and centred in it;
  what comes after it stays in view. Without `fill` it is as tall as its aspect makes it.
- **A canvas in a list's row** (git lanes, a timeline's bars): `canvas 4 1` in the
  row's `row` is as tall as the list's row, its height units stretched to it, and 12 px a unit
  wide (`fill`: the room its row leaves; the binders then give it `pw`, its width in pixels at
  the host's width). Its shapes stretch with it (a circle may become an oval), strokes stay
  thin, labels are 11 px. Each row draws its own part: a commit's lanes from the row's top
  (`y` 0) to its bottom (1), its dot in the middle; a task's bar from `t.start` over `t.days`.
  It adds nothing to the row's height (texts set it), and it has no clicks, hover or `pan`: the
  row is clicked as a whole. Put it in the row's top-level `row`.
- **A canvas behind a list's rows** (a timeline's dependency arrows, lines across rows): `canvas
  30 layer="behind"` (a width, no height) written under the `list` line beside the row is not part of the row: it is
  drawn once behind all the rows and scrolls with them. `y` counts rows: row i spans i to i + 1,
  whatever its height (each row draws the part of the shapes in its band, stretched to it, so a
  line crossing rows of different heights bends a little at their edges). `x` is in its W
  units across a row's content, after `margin-left=` (px; the name column) and before
  `margin-right=`. Its shapes see the widget's names, not the row's item: `for t, i in $tasks` /
  `rect t.start i + 0.2 t.days 0.6`, `for d in $deps` / `line … d.from + 0.5 … d.to + 0.5`. No
  height, clicks, hover or `pan`; it never draws over the rows' content. The tree carries the
  list's `behind: [canvas]` (with `pw`, its width in pixels at the host's width).
- **Canvases that pan with the list** (a timeline wider than the pane): in a list that scrolls
  sideways (`list … scroll-width=N`), a canvas in a row and a canvas behind the rows move with the
  rows' `sync-scroll` texts. There a unit is one character of those texts (7.2 px, as
  `scroll-width` counts them), whatever the canvas's W, and `fill` is only the room it is cut to: a
  day 2 units wide is `rect t.start * 2 0.2 t.days * 2 0.6`, a header of day numbers 2
  characters each lines up with it, and N is the days × 2. Bars and arrows stay on their days as the list pans. One canvas a row is
  enough: a hundred texts a row (one per day) are slow to draw.
- **A bar is clicked at a place**: `bar pos max=total on_seek: set pos = round(ev.at * total)`:
  `ev.at` is where it was clicked, from 0 at its start to 1 at its end (seeking a track, a
  volume). Not in a list's row. Pressed and dragged, its states follow the pointer (the bar moves
  with it); its `run` or `send` is done once, where it is let go (`on_seek: set pos = ev.at run
  seek ev.at` seeks once).
- **Drag between lists**: `drag=c.id` makes a list's rows draggable, carrying that value;
  `on_drop:` is what a drop on a list does, with `ev.item` (the value) and `ev.index` (the row it
  lands before, 0 for the top). A kanban: `list c in filter($cards, col[it.id] == "done")
  drag=c.id height=200 on_drop: set col[ev.item] = "done"`; a drop on the same list reorders (keep
  an order state). The drag value may be a record (`drag={id: c.id, from: k.id}`), and `ev.item`
  has its type (`ev.item.id`). A board of columns
  from data is a `for` over the columns, each a list over its cards (`filter($cards, …)`).
  A drop lands on the whole list, so the row's item is not known in it: use `ev.item`.
  A list that takes drops keeps its `height=` when empty. Escape cancels a drag. A button in a
  list's row is one line tall there, so rows keep one height.
- **A clock that moves**: `tick 1` at the top (with the `state` lines) has the host bind again
  every second (0.05 to 3600: `tick 0.1` for an animation) with its clock moved on, running no
  commands. A stopwatch is `button "start" on_click: set started = now` and `text "{round(now - started)}
  s"`; a countdown `on_click: set ends = now + 300` and `past(ends)`.
- **Local time**: `day`, `clock` and `weekday` read a time in UTC, so dates add up the same
  everywhere (`date("2026-11-14") + days(1)`); `local(t)` is the time as the host's clock shows
  it, to read the same way: `clock(local($msg.ts))`, `day(local(now))` (the machine's zone, its
  summer time included; the command line has none and shows UTC).
- **Text measured**: `measure(text)` is its width in pixels as drawn (`measure(t, "small")`; style
  words small, big, huge, mono, strong), and `fit(widths, room, gap)` how many of a list of widths
  fit in `room` one after another, `gap` between them. A button is its text + 20, a chip its
  small text + 16. Chips on two lines, then "+N": `let n = fit(map(k.tags, measure(it, "small") +
  16), 2 * 200 - 40, 4)`, `for t in take(k.tags, n)` / `chip t`, `if len(k.tags) > n` / `chip
  "+{len(k.tags) - n}"`. Tabs a strip holds: `fit(map($tabs, measure(it.name) + 20), width - 80, 4)`.
- **Chance**: `random(x)` is a number from 0 to 1 that depends only on x, the same in every host,
  so a widget bound again draws the same: `random(round(now / 3))` changes every 3 seconds (a
  cat that blinks: `if random(round(now / 3)) < 0.3 and now % 3 < 0.2`), a shuffle is `sort($tracks,
  random("{seed}{it}"))` with `on_click: set seed = now` to shuffle again.
- **Any JSON as rows**: `walk($doc, open[it.path])` gives a row per member of any value (an
  object's as the file wrote them, a list's in order), at every depth: `key`, `path`
  (`/beds/0/plant`; `~0` `~1` for `~` `/` in keys), `depth`, `kind` (object, list, text, number,
  bool, null), **`dotted`: the path as code writes it** (`beds[0].plant`, `deep.level_11`,
  `["odd key"]`; show it, not `path`, where a person reads a path), `parent` (the path of
  the row it is under, "" at the top: Left goes to it), `value` (a scalar's; `get($doc, r.path)`
  reads any value by its path, a long text whole),
  `preview` (a list's or object's members in short, for a closed one: `{name: "frost bed",
  plants: 12, …}`), `kids` (how many members), `hit` (under a search: the row matched itself, not
  only kept for one under it: `count(rows, it.hit)` matches, for "12 matches" or "no match") and
  `open`; members follow while open (all without
  the second argument). A JSON explorer or `tree -J` output needs nothing more. A search:
  `walk($doc, false, contains(lower(it.key), q) or contains(lower(string(it.value)), q))` keeps
  the rows its third argument holds for (keys and values here) and their ancestors (open, so a
  hit is shown where it is); `open` is not used then. A third argument that does not read `it`
  and is `true` (`q == ""`, nothing typed) is no search: `walk($doc, open[it.path], q == "" or
  contains(lower(it.key), lower(q)))` is one list for both. The match marked (any case, the
  rest shown as it is): `text mark(r.key, q) md clip fill`; a long one is cut with "…".
  **Guide lines** for a row's depth: a canvas in the row before its text, a unit a depth (12 px):
  `canvas max(r.depth, 0.01) 1`, then `for d in take([0, 1, 2, 3, 4, 5, 6, 7],
  r.depth)`, then `line d + 0.5 0 d + 0.5 1 color="muted 50%"`. A canvas in a list's row is
  stretched to the row's whole height, so the lines must run from 0 to the canvas's own height
  (`canvas W 1`, lines 0 to 1): `canvas W 1.3` with lines to 1 leaves a gap under each row. Members come as written (keys that are whole
  numbers first, by number, as JavaScript keeps them); a fourth argument orders each
  level by a key of the row, a list of keys comparing the first, then the next: folders first, then
  A to Z: `walk($tree, open[it.path], true, [it.kind != "object", lower(it.key)])` (a third
  argument `true`: no search, `open` used). A list of keys sorts the same in `sort`.
- **Markdown, a line a row**: `list b in md_blocks($lines)` gives a row per line, `{kind, text,
  level, lang, done, cells, header, number}`: kind heading (level 1 to 6), para, list and task
  (level the indent; a task's `done`; a numbered item's `number`), quote, code (a line in a fence,
  `lang` its info, so `text b.text mono code=b.lang`), table (`cells`; `header` on the row over
  `|---|`), rule, blank. Each row is drawn by its kind with `if b.kind == "heading"` / `else if …`.
  `code=` takes a file name or a language's name (`py`, `python`, `rust`, `sh`).
- **A whole Markdown text**: `markdown $body` draws it: a column of the elements its blocks are
  (a `for` over `md_doc($body)`, its texts `md`), so a host binds, measures and draws it as any
  other; given a `height`, a list of its blocks that scrolls. A popover with a child given a
  `width` is as wide as that child (a long text read in it). A paragraph's lines are one, a blank line parts two; a mark or a fence that never closes
  is shown as it is. `md_doc(text)` gives the blocks `md_blocks(lines, true)` does, from one text,
  to draw them another way.
- **Notes (a Markdown file)**: `md_blocks($lines, true)`, a block a row: a code block as one
  block (`lines`) and a table as one (`rows`: `{cells, header}`, `align` per column from its
  `|:--|:-:|--:|` line, and `cols`: each column's `{width, least}` in pixels, its widest cell as
  drawn, at most 480, and what it can wrap down to, so a table fits its room when it can), each in
  its own `row overflow-x="auto"`, so a long line or a table that cannot fit scrolls
  sideways alone (Shift+wheel, a sideways swipe, its bar) and the text around it stays. Not one
  `list … scroll-width=N` for the whole file: that pans every paragraph with the code. Links open
  from the rows (`on_click: set url = ev.url`, or `on_click: run open ev.url`). The whole widget, a source `lines` reading the
  file as `lines`:

  ```
  state url = ""
  column gap=4
    if len($lines) == 0
      text "notes.md is empty or missing" muted
    else
      list b in md_blocks($lines, true)
        if b.kind == "heading"
          text b.text strong big if b.level == 1 md white-space="normal" on_click: set url = ev.url
        else if b.kind == "para"
          text b.text md white-space="normal" on_click: set url = ev.url
        else if b.kind == "quote"
          row gap=6
            text "▎" accent
            text b.text muted fill md white-space="normal" on_click: set url = ev.url
        else if b.kind == "task"
          row gap=6
            text "" width=(b.level * 14)
            text "☑" if b.done else "☐"
            text b.text fill md white-space="normal" on_click: set url = ev.url
        else if b.kind == "list"
          row gap=6
            text "" width=(b.level * 14)
            text "{b.number}." if b.number > 0 else "•"
            text b.text fill md white-space="normal" on_click: set url = ev.url
        else if b.kind == "code"
          row tint overflow-x="auto"
            column gap=0 width=(max(b.lines, len(it)) * 7.2 + 16)
              for ln in b.lines
                text ln mono code=b.lang
        else if b.kind == "table"
          row overflow-x="auto"
            column gap=4 flex=1 min-width=(sum(b.cols, it.least) + 16 * (len(b.cols) - 1)) max-width=(sum(b.cols, it.width) + 16 * (len(b.cols) - 1))
              for r in b.rows
                row gap=16 align-items="start"
                  for k, ci in b.cols
                    text (get(r.cells, ci) ?? "") md white-space="normal" strong if r.header flex=(k.width / 10) min-width=(k.least) text-align=("right" if get(b.align, ci) == "right" else "center" if get(b.align, ci) == "center" else "left")
        else if b.kind == "rule"
          row height=1 background-color="border"
        else
          text " "
    if url != ""
      text "{url}" muted small clip
  ```

- **A detail pane under a list** (a commit's message and files, a job's log): the selection is a
  kept state of the row's key (`state pick = "" kept`), the row's click sets it and runs the
  action that fetches the detail (`selected=(pick == r.hash) on_click: set pick = r.hash run show
  r.hash`), the
  action writes it `into` a key the source does not declare (`"actions": {"show": {"run": ["git",
  "show", "--name-only", "--format=%B"], "read": "lines", "into": "detail"}}`), so the source's
  own refresh keeps it and it stays shown while the next one is fetched (no empty pane, no
  jump). Under the list: `if pick == ""` / `text "select a commit" muted` / `else` / `for l in
  $detail ?? []` / `text l`. A source entry for it (`"detail": {"run": ["true"]}`) would empty it on
  every refresh. The host runs a widget's actions one at a time in the order asked, so a quick
  click then End shows End's commit.
- **Pictures in rows that fill the width** (a gallery): `justify($pics, it.w / it.h, width, 120,
  6)` gives rows `{items: [{item, w, h}], h}`: each row as wide as the room (`width`, less what
  holds it), no taller than 120, 6 between pictures; the last row keeps 120 unless it fills. In a
  `list` (a long gallery, rows built as they scroll into view) a row's content is 22 px narrower
  than the list (its 6 px sides and 10 px for the scroll bar): `list r in justify($pics, it.w /
  it.h, width - 22, 120, 6)`, else the last picture of each row is squeezed or cut.
  `for r in justify(…)` / `row gap=6` / `for c in r.items` / `image c.item.path width=(c.w)
  height=(c.h) on_click: set view = c.item.path`.
- **A commit graph** (git log): use `lanes()`, never git's own `log --graph` text (its `|/\` drawn
  as text leave gaps between rows, break when filtered and cannot be coloured by lane). The whole
  widget, a package source `log` running `git log --all --topo-order
  --format=%h%x09%p%x09%D%x09%s` read as columns `hash parents refs subject`:

  ```
  state pick = ""
  let rows = lanes($log, it.hash, it.parents)
  list r in rows selected=(pick == r.item.hash) on_click: set pick = r.item.hash
    row gap=6
      canvas r.width 1
        for l in r.lines
          line l.x1 l.y1 l.x2 l.y2 fixed stroke=2 color=("blue" if l.color % 5 == 0 else "good" if l.color % 5 == 1 else "warn" if l.color % 5 == 2 else "purple" if l.color % 5 == 3 else "cyan")
        circle r.col + 0.5 0.5 0.25 color=("blue" if r.color % 5 == 0 else "good" if r.color % 5 == 1 else "warn" if r.color % 5 == 2 else "purple" if r.color % 5 == 3 else "cyan")
      text r.item.hash mono muted
      for ref in split(r.item.refs, ", ")
        if ref != ""
          chip ref
      text r.item.subject clip
  ```

  `lanes(list, id, parents)` gives a row per commit, in order (newest first), `{item, col, color,
  width, lines}`: the commit's lane (`col`), its lane's colour number, the lanes in use (`width`,
  the most of any row: every row's canvas as wide) and the lines of its row, `{x1, y1, x2, y2,
  color}` in a row canvas `width` wide and 1 high (a lane's centre at col + 0.5, the dot at y
  0.5): lanes passing by, the line into the dot, the lines out to its parents' lanes. `parents` is
  a list or text with spaces (`%p`). Filter after, not before (a row's lines are the whole log's).
- **Events in lanes** (a calendar's day, a timeline): `pack($events, it.start, it.end)` gives a
  row per event, in order, `{item, lane, lanes, of}`: the lowest lane free at its start (an end is
  not taken: one ending at 10 and one starting at 10 share a lane), the lanes all use, and the
  lanes its group of overlapping events uses. In a day column, an event is `100 / r.of` % wide at
  `r.lane * 100 / r.of` %: `rect (r.lane * w / r.of) (r.item.start - 8) (w / r.of) (r.item.end -
  r.item.start)`; in a timeline, `y = r.lane` and the canvas `r.lanes` high. No loop needed.
- **Lookups**: `let sizes = by($sizes, it.path)` makes a lookup of a list by a key (the first item
  of each key); `sizes[r.path].size ?? 0` reads it, in a row as fast as a field (made once a bind,
  not a filter per row). It is read by key only; `for` and the list functions take the list.
- **The data's form is inferred from use, not declared.** `image $p` makes `p` a text (a path),
  `bar $v` a number, `for x in $xs` with `x.label` a list of records with a `label` field.
  The compiler prints the inferred form (`glisk shape`), checks example data against it, and reports a
  conflict (the same field used as a number and as a list) with both places. Why: the agent writes
  less, and the form can never drift from what the widget actually uses. The form is still stored
  in the library, so it is known without reading the widget.
- **Bars in one `for` share one scale** unless `max=` is given: a bar chart needs no arithmetic.
  A bar with `width=` is exactly that wide, however narrow (a short task in a timeline); without
  one it is at least 24 px. A button or row is at most its container's width: a longer button
  label ends in "…".
  A bar outside a loop without `max=` is a percentage.
- **Captions**: a column holding a picture and texts takes the picture's width; the texts are cut
  to it instead of widening the column.
- **Emphasis can depend on data**: `good if $after < $before` (any emphasis word, then `if`).
  Several on one line map a state to a tone without `if` blocks:
  `dot accent if a.state == "working" warn if a.state == "blocked" hollow if a.state == "idle"`.
- **Full screen**: `if full` / `else` gives one widget a compact and a large form; `expand` on a
  button or a list asks the host to show it full screen (a click on a commit: `list c, i in
  $commits on_click: set picked = i run show c.hash expand`). In the large form a `fill` row or
  column in a column takes the height left, and a `list` without `height=` fills the room it is given and
  scrolls; full screen, and in a small form whose host gives a height, each column on the way
  down to a list without `height=` takes the height left as with `fill` (the compiler marks them,
  so a list nested in a plain column still gets room). The check lays it out the same way: the
  list takes what is left after the elements below it in its column.
- **Lists that scroll**: `list` is `for` that scrolls. The compiler binds every row (a host cannot
  evaluate expressions) and the host builds only the rows in view. A row holds no toggles, inputs or nested lists; the row
  itself is clicked, and a `button` in it is its own click. A wrapped text in a row is split at the
  host's width (see "Wrapping in a list's rows"). Rows in the shown tree are `item` nodes; the list carries `rowh`, the reference
  layout's row height, so a host can size a short list before measuring.
- **Text**: one line, cut with "…" (`clip`, `fill`), unless `white-space="normal"` (or
  `white-space=("normal" if <bool> else "nowrap")`: a toggle's state): then over several lines,
  with `\n` starting a new one (prose, such as a pull request's description). `mono` is
  fixed-width letters (hashes, code, diffs); `right` aligns it to the end of its width (line
  numbers); `strike` draws a line through it (a done item: `text t.name strike if t.done`), as
  `text-decoration="line-through"`. `max-lines=N` (a number or a value) keeps a wrapped
  text to at most N lines, the last ending in "…" (a message preview: `text m.body
  white-space="normal" max-lines=2`); Herdr
  has no line clamp, so the binder cuts it at the width the host gives (as a list's rows), the
  page clamps it with CSS.
- **Wrapping in a list's rows**: a row may hold a wrapped text (a diff's long lines). The host
  gives the widget's width in pixels (`--width`); the compiler splits each such text into its
  lines at the width the reference layout gives it (mono at the column, keeping spaces, at a
  space when one is in the line's second half) and gives the row its height `h`. So the list stays
  virtual (6000 rows: a few ms) and the host draws the lines as given, never wrapping itself. The
  tree's root says `wraps: true` while this applies, so a host binds again when its width
  changes. Without a width a wrapped text in a row stays one line. A text split into its lines is
  measured as it was whole (a line break counts as the space it replaced), so its row's height
  is its lines'. Herdr also draws the rows near the view in an invisible layer once split and
  takes each row's height from that drawing (kept by row and estimate), so a row neither gaps
  nor clips whatever the estimate says; a followed list at its end stays there as they change.
- **Shared parts**: `use "diff-view"` puts another library widget's elements there, with its
  states (a state both declare is an error; a part uses no other part). The host that loads a
  widget appends each part it uses after it, behind a line `== part "diff-view"`, so the source
  stays one text (the web page and the WASM build need nothing more) and the widget's own lines
  keep their numbers; an error inside a part is said as "in `diff-view`, its line 4: …". `add`
  stores the widget's own text. The part is a widget itself, checked with its own example data.
- **`tint`** on a row or column gives it a faint background in its meaning colour (`tint good`:
  an added line, `tint bad` a removed one; without a meaning word, a raised band: a file's bar).
  The texts inside keep the normal colour. As other flags it may depend on data: `tint if …`.
- **Code** (`text l.text mono code=$file.path`): the text is coloured as a code viewer colours it,
  one line at a time with nothing carried between lines (a block comment's middle lines are known
  by their leading `*`): keywords, strings, numbers and constants, comments, calls, types and
  punctuation, for the language its file name's extension names (js/ts, rs, py, go, the C family,
  sh, css, json/toml/yaml; Makefile and Dockerfile as sh). Unknown, or over 2000 characters: plain.
  Wrapped, it is cut where the text is. The tree carries `runs: [{text, tone}]`.
- **Sideways scroll** (`list … scroll-width=N` with `text … sync-scroll` in its rows): instead of
  "…", the rows' `sync-scroll` texts are cut at their edge and pan together, while the other texts (line
  numbers) stay: shift+wheel or a sideways swipe over the list, ←/→ full screen (8 characters), and
  a thin bar under the list. N is the longest line in characters (diff data: `longest`, per file
  too); 0 turns it off (as when wrapping). `scroll-from=X` opens it panned X characters (a
  timeline at today: `scroll-width=(200 * dw) scroll-from=((today_k - 5) * dw)`), and goes to X
  again whenever X changes (a switch from days to weeks keeps today in view); while X stays, a pan
  the person made stays. `pan=p` with `on_scroll: set p = ev.pan` keeps the number state `p` to the
  pan, in characters (a canvas's units there): a canvas behind the rows can leave out what is off screen (`if a.x >= p`) or keep a
  bar's label in its part that shows (`max(b.x, p)`). A widget's lists with `scroll-width` share
  one pan, so a header of days is a short list with `scroll-width` above the body: it moves with
  the body, and a list without it stays put. A label
  in a panned canvas cut at an edge ends in "…" (at the left, its end after "…"), and one that
  would show less than four letters, or a day number cut at all, goes.
- **Keys**: lists come with keys of their own, and `key` adds more. The first list whose rows are
  clicked gets the arrows (and `j`/`k` full screen), which move the selection and do the row's
  click without `expand`, skipping rows whose click does what the selected row's does (a folder
  row that opens its first file); `key "enter" "open" expand` beside it then opens the row they
  chose. The first list whose rows are not clicked (else that same list)
  pages: PgUp, PgDn, Home, End (`g`/`G` full screen). So beside a long list of rows not clicked (a
  diff beside its file tree) the paging keys scroll that one, and the selection stays; only when
  one list has both do they move its selection (a log's End selects its last line). Once a list's
  row is clicked, that list takes the arrows while it is shown, and the paging keys too when the
  widget has no list of rows not clicked (a board's columns, each its own list).
  `key "s" "side by side" set side = not side`
  declares one: gpui's key names (`tab`, `pageup`, `f5`, `space`), `ctrl-`, `alt-`, `shift-` before
  them, a printed character as typed (`]`, `G`, never `shift-g`); `ctrl-f` is the host's (full
  screen on and off). Declared keys act wherever a key reaches the widget: full screen it has all
  keys, letters included; small, it has the keys its host passes (in Herdr's pane, all while it
  has the keyboard). `key "escape" "back" set pick = -1` under `if pick >= 0` goes back from a
  picture to the grid; while no `escape` is declared, Escape closes full screen as before. A key goes outside `for` and `list`; the first
  of a name wins, so `if full` and `else` may each declare one. The host shows, full screen only, a
  hint bar from the labelled keys and the defaults that apply (`tab next file · a all files · ↑↓
  move · pgup pgdn page`).
  Several states may be set by one pipeline: `set picked = i, stop = 0`.
- **Actions**: the layout never holds a command. A hook's pipeline (and a key's, an `at`'s, a
  `when`'s) does any of these, in this order (`send` and `run` exclude each other):
  - `set <state> = <value>`: changes the widget's own state; it is bound again.
  - `send "refresh the usage numbers"`: hands the text to the agent, as if the person had typed it.
    The text may use data and state (`send "open listing {h.id}"`).
  - `run stop a.id`: asks the host to run the action `stop` that the widget's package declares
    (`"actions": {"stop": {"run": ["queue", "cancel"]}}`), with the values appended as arguments;
    then the host fetches the data again. `run refresh` is built in: fetch the data again now.
  - `expand`: the host shows the widget full screen.
  - `copy <value>`: the host puts its text on the clipboard (`button "copy" copy r.dotted`, or a
    row's `on_click: set pick = r.path copy r.path`).
  `check @NAME` and `add` refuse a button whose action the package does not declare, and
  `refresh` on a widget without a source. Which programs an action may run is the package's
  business: the person chose to keep the widget.
- **Any width**: a library widget may be shown in a host's main area (about 600 px) or pinned in a
  side panel (240–380 px), so write it to work at both: `fill` on the part that should stretch, a bar on its own line
  rather than between fixed-width texts, fixed widths only for small things (a dot, an icon, a
  picture). `glisk add` warns when the example does not fit at 300 px; check with
  `--size 240x400` and `--size 600x400`.
- **Pushing to the right edge**: `fill` on one child of a row (a text, row or column) gives it the
  room the row leaves; a text with it is cut with "…" instead of reported. `row` / `dot` / `text
  $name fill` / `text $state` keeps the state at the right edge at any width. No spacer element:
  the thing that should stretch says so.
- **Styling stays small**: emphasis words (`strong muted big huge small`), meaning words
  (`good bad warn accent`; `warn` is amber: needs attention, not broken), the CSS attributes
  `glisk css` lists, and named sets of them (`style` and `class=`). Colours are the theme's names
  and fonts the theme's sans and mono, so a widget follows its host's theme. A target without a
  feature degrades (a terminal draws `image` as its caption or path, a bar as `█▌`).
- **Deliberately not in it**: colours outside the theme (but a canvas shape's own), named fonts,
  placing by hand (`position`; use a canvas), routes, storage, fetching data (a library package
  says where data comes from, outside the layout), functions beyond pure `fn` helpers (no
  recursion, no state), and parts that use other parts (`use` goes one level). Time moves only
  through the host's clock (`tick`, `at`, `when`), never through timers in the widget.

## 2. Four widgets

Bar chart:
```
-- Counts per label as horizontal bars.
column gap=4
  text $title strong
  for item in $items
    row gap=8
      text item.label width=90
      bar item.value
      text item.value muted width=24
```
data: `{"title":"Tests per crate","items":[{"label":"core","value":41},{"label":"cli","value":12}]}`

Pictures with captions:
```
-- Pictures in a wrapping grid, a caption under each.
row gap=8 flex-wrap="wrap"
  for pic in $pictures
    column gap=2
      image pic.path width=120 height=90
      text pic.caption small muted
```
data: `{"pictures":[{"path":"/tmp/a.png","caption":"before"},{"path":"/tmp/b.png","caption":"after"}]}`

Before and after:
```
-- One measure before and after a change.
column gap=4
  text $what strong
  row gap=8
    text "before" muted width=50
    bar $before max=max($before, $after)
    text "{$before} {$unit}"
  row gap=8
    text "after" muted width=50
    bar $after max=max($before, $after)
    text "{$after} {$unit}" good if $after < $before bad if $after > $before
```
data: `{"what":"Cold build","before":48,"after":31,"unit":"s"}`

A small interactive preview (pick an option, see it):
```
-- Options side by side: click one to see its picture and note.
state shown = 0
column gap=8
  row gap=4
    for o, i in $options
      button o.name selected=(shown == i) on_click: set shown = i
  image $options[shown].picture height=160
  text $options[shown].note muted
```
data: `{"options":[{"name":"Compact","picture":"/tmp/c.png","note":"Rows 24 px"},{"name":"Roomy","picture":"/tmp/r.png","note":"Rows 32 px"}]}`

## 3. The compiler's shape

```
text ──lex/parse──▶ syntax tree (with line:col) ──check──▶ IR ──bind(data, state)──▶ shown tree ──▶ targets
                                     errors with line:col ◀┘     inferred form      ▲
```

- **IR (yes, one)**: the checked, typed element tree with data slots and compiled expressions, plus
  the inferred form, the states and their first values, and the description. Serialisable as JSON so
  a target in another language can take it.
- **Bind**: IR + data + current state → the *shown tree*: every value computed, every `for` expanded,
  every `if` decided, each button carrying the concrete state change it makes (`shown = 2`) or the
  concrete message it sends (`open listing a17`). This is
  the one place with semantics; targets only draw a plain tree, so a new target is small.
- **Interaction**: a click applies its state change and binds again, in the host's own process:
  `glisk js` gives the checked widget compiled to a JavaScript module (or `glisk ir` as JSON) once,
  and `rt.js` (one file, shared by Herdr's mod and web pages) binds it with the data and state, lists' rows as they come into view and kept
  while what they read is unchanged; only data and actions run programs. The Rust binder stays
  for the command line (`text`, `tree`, `herdr`); a test runs both on one corpus. A click on a sending button only reports its message to
  the host. Updates that come later (the agent's new data, a package's `every` refresh) are only
  new data for the same widget: the host binds again and keeps the state it holds.
- **Layout belongs to each target.** The core has one small *reference layout* (rows, columns, wrap,
  text measured at a fixed width per character) used only for the agent's tools: boxes and overflow.
- **Dependencies: none.** Own JSON reader/writer. Core = a library with no files, clocks
  or threads: text in, diagnostics and output out. The `wasm32-unknown-unknown` build (`glisk-wasm`)
  exports `glisk_alloc`, `glisk_free` and `glisk_run` over (pointer, length) of UTF-8 JSON
  requests, no wasm-bindgen. The `glisk` CLI around it reads files.
- **A target** implements `trait Target { fn render(&self, tree: &Node, width: f64, height: f64) -> String; }`.
  `herdr` (the shown tree as JSON, drawn by one generic mod with `theme()` colours and a
  transparent root), `text` (terminal), `layout` (the boxes) and `html` (a web page).

## 4. The agent's tools (one CLI, the same functions in WASM)

- `glisk check w.glisk [d.json]` → `w.glisk:7:12: bar wants a number, $title is text (used as text at 3:8)`
- `glisk shape w.glisk` → the inferred form.
- `glisk tree w.glisk d.json --size 460x300` → each element with its box `x,y w×h` and its id
  (`text@6#0`: kind, line, and the index in each loop), then `overflow:` lines for what leaves the given size or is cut (a text wider
  than its column, an image past the right edge), from the reference layout.
- `glisk text w.glisk d.json` → a terminal rendering, readable by the agent at once.
- `glisk html w.glisk d.json --page` → a whole web page to open in a browser.

## 5. The library

The description does the work of an embedding: `glisk add` refuses a widget unless its first
comment lines (any number) say what it shows and when to use it, in at least 8 words with 4 of
their own beyond the name, elements and field names. `find` prints each hit's whole description
so the agent can judge.

A folder (`--library DIR`, else `$GLISK_LIBRARY`, else `~/.local/share/glisk/library`) of
`name.glisk` (its first comment lines are the description) and `name.json` (example data); the
data's form is computed, never stored, so it cannot drift. The repository's `library/` folder is
the bundled one, which `install.sh` copies into place.

    glisk list                 bar-chart — Amounts per label as horizontal bars on one shared scale, … — data: items[label, value], title
    glisk find graph of counts     the matching widgets, best first
    glisk show bar-chart       its text and example data
    glisk add NAME W D --size 460x200   kept only if it checks, has a description, and fits
    glisk text @bar-chart data.json     `@name` works wherever a widget is taken

`find` matches words of the name (weight 3), the description (2), the elements and the data's
field names (1), with plain stemming and a short list of words that mean the same here
(graph/chart, photo/image, history/time, pick/button...). It answers in about a millisecond.
An embedding would add matching of paraphrases beyond that list, at the cost of a model of
30-100+ MB and a slower start; with tens of widgets `glisk list` fits in the agent's context
and the agent picks best.

### Where a library widget's data comes from

A library widget may have a package beside it, `NAME.package.json`, saying where its data comes
from; the layout never names it. No program text anywhere, and nothing to install where the data
is: the commands already exist on the space's machine, and the compiler runs on the viewer's.

    {"host": "agents"}                                  the host supplies it (Herdr's agents)
    {"every": 60, "run": ["cat", "~/.local/state/x.json"]}       the data is what it prints
    {"every": 5, "run": {"a": ["cmd", "x"], "b": ["cmd", "y"]}}  the data is {"a": …, "b": …}

`every` is seconds, down to 0.25 for a small file read often (a reply being typed: `{"every":
0.25, "run": {"typing": ["cat", "typing.txt"]}}`); a fetch that prints the same is not drawn
again. Commands are argument lists, run without a shell; a word starting with `~/` means the home
folder of the machine that runs it. The layout binds directly to what they print: no transform
step. The same file declares what buttons may run:
`"actions": {"stop": {"run": ["queue", "cancel"]}, "list": {"run": ["x"], "data": true}}`
(`data`: what it prints is the new data, instead of running the source again).

**Parameters** make one package serve many uses (an intent: an agent asks the same kind of thing
again and again). `"params": {"dir": "the repository folder", "base": {"about": "…", "default":
"main"}}` names them; whoever shows the widget gives their values (`--param dir=…`), and `{dir}`
in any word of a command (or its folder) is replaced, without a shell and without splitting the
word. A filled word that did not start with `-` may not start with `-`, and the values a button
passes may not either: a value never becomes an option of the program (`--branch=--upload-pack=…`
is refused). The values are also in the data under their names, so the layout shows them.

**Output that is not JSON** is read as the command says, not transformed:
`{"run": [...], "read": "text" | "lines" | "columns" | "records" | "diff", "columns": ["hash", "time:number",
"subject"], "cwd": "{dir}"}`. `columns` splits each line at tabs, the last column taking the rest;
`:number` reads that column as a number (a short hash of digits stays text). `records` is the same with each record ending in a NUL (`git log -z --format=%h%x09%s%x09%b`), so the last column may hold lines and tabs (a commit's message body). `diff` reads a unified
diff (`git diff`, `git show --format= --patch`) into what a diff viewer draws: `files` (`path dir
name old_path status added removed`, its rows `row` to `end`, side by side `split_row` to
`split_end`, and `stop`, its bar's index in `stops`; in the order a file list shows them, folders
first, as a diff viewer lists them), `tree` (that file list: `dir` and `file` rows with `depth`, `name`,
`status` and counts; a folder's `file` is its first file), `rows` (`kind`: file, hunk, add, del, same,
note, and `end` closing each file; `file`, `old`, `new` line numbers or "", `text`, tabs as
spaces), `split` (the same side by
side: `pair` rows with `old old_text old_kind` beside `new new_text new_kind`, removed lines beside
the added lines after them), `stops` (the file bars and hunks, each with `row`, `split_row`, `file`
and the index of the next and previous file and hunk: `key "tab" set stop =
$diff.stops[stop].next_file`), and the totals `added`, `removed`. The library's `diff-view` part
draws it. A source command may
give `"or": <value>`, its data when it fails, so the layout says in words what is missing (no
base branch, nothing to push) instead of the widget showing a raw error.

**Actions** may be steps (`"steps": [cmd, cmd]`, in order, stopping at the first that fails, the
failure reported with its command: push, then open the pull request), may fill one part of the
data (`"into": "diff"`: the picked commit's changes; a refresh keeps that part), and may be
answers (`"answer": true`: the host records the click, with what the last step printed, on the
intent; an answer may run nothing, as "Not yet").

**Hosts run the commands, glisk makes the rules**: `glisk plan @NAME [ACTION VALUES]` gives the
filled commands as JSON; the host runs them where the space is and passes what they printed to
`glisk build`, which gives the data (checked) or says which command failed and why.

## 6. How a host stores a widget with its data

A host that keeps a widget beside some record of its own (a note, a message, a log entry) stores
`{ "widget": "bar-chart", "source": "<the widget text>", "data": {...} }`. `source` is copied when
the record is made, so later edits of the library do not change old records. The host runs
`glisk check` before storing and refuses a widget or data that does not check, then draws it by
binding the stored source (`glisk js -e SOURCE` or `glisk ir -e SOURCE`) with the generic renderer.

## Status

Built: parser, checker (form inference, errors with line:col), data validation, bind (in Rust for
the command line, in `rt.js` for hosts), the reference layout (`tree`), the terminal target
(`text`), the Herdr target (`herdr` JSON drawn by `mods/glisk`), the web target (`html`), and the
WASM build (`glisk_run`; try it with `node wasm-try.mjs W D`). The interface for other tools is in
INTERFACE.md. Library: `list`, `find`, `show`, `add` (section 5), packages (`source`, `data`,
`act`, `plan`, `build`, `add --run/--host/--action`): the host runs the commands; glisk only
stores, checks and tries them. Keys, the hint bar, `read: "diff"`, the `diff-view` part (a file
tree beside the diff, one file at a time or all files, side by side, wrap), the `diff` element the
`diff` and `pull-request` widgets use (drawn by the Herdr host, which reads git; a picture file is
shown as its pictures, before and after with their sizes, a click showing one large), code colours, sideways scroll and wrapped rows split at the host's width.
Not yet: `find` in the WASM build.

## 7. The web target

`glisk html WIDGET DATA` prints one self-contained fragment: a `<style>` scoped to `.glisk`,
the markup of the same shown tree, and, only for a widget with state, a JSON block (its data and
state) and a script: the widget compiled as `glisk js`, the Herdr mod's own `rt.js` and a small
renderer. On a click the script binds again in the page and swaps the markup; the page needs no
program and no WASM. `--page` wraps the fragment in a whole page. A click on a sending button
fires a `glisk-send` event (`detail = {message, id}`), a running one `glisk-run`
(`{action, args, id}`) and `expand` `glisk-expand` (`{id}`).
Colours are CSS variables a host sets on any ancestor (`--glisk-fg`, `--glisk-muted`,
`--glisk-accent`, `--glisk-good`, `--glisk-bad`, `--glisk-warn`, `--glisk-track`, `--glisk-border`,
`--glisk-selected`, and the controls' `--glisk-surface`, `--glisk-hover`, `--glisk-edge`,
`--glisk-solid`, `--glisk-on-solid`, `--glisk-popover`). Without them the colours are the
glisk design system's Light and Dark, and follow the host page's `color-scheme` (CSS
`light-dark()`): light unless the page declares `<meta name="color-scheme" content="light dark">`,
so a light page in a dark system never gets light text. Pictures are the paths as given, or with
`--images inline` data: URIs (in the data too, so later bindings need no files either).
