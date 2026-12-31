# glisk

glisk is a compact language for small, data-driven UIs, and a pure-Rust engine with no outside
dependencies that parses, type-checks, binds, lays out and renders them. A widget is a few indented
lines that look like the UI it draws; it holds no data, which is passed when it is shown. The
`glisk` program checks a widget against its data and draws it as terminal text, as a standalone
HTML page, or as a tree that the glisk mod draws in [Herdr](https://herdr.dev).

## Repository layout

- `crates/`: a Cargo workspace with no external crates:
  - `glisk-core`: the language (parser, checker, binder, reference layout, targets);
  - `glisk-cli`: the `glisk` program (package `glisk`), the library manager and the HTML writer;
  - `glisk-wasm`: the same core built for `wasm32-unknown-unknown`;
- `mod/`: the Herdr mod that shows a widget in a pane (`main.js`, `rt.js`, `render.js`, icons);
- `library/`: ready-made widgets, each with example data (and, for some, a package saying where
  their data comes from);
- [`DESIGN.md`](DESIGN.md): the language, every element and function;
- [`INTERFACE.md`](INTERFACE.md): the CLI, library packages, and how a host binds and draws a
  widget.

## Install

You need Rust (`cargo`, from [rustup](https://rustup.rs)) and, to see widgets in Herdr, Herdr's
desktop app (`herdr-app`).

    ./install.sh

This builds `glisk` in release mode and installs:

- the program in `~/.local/bin/glisk` (`--prefix DIR` puts it in `DIR/bin`);
- the mod in `$HERDR_APP_HOME/mods/glisk` (by default `~/.config/herdr-app/mods/glisk`);
- the bundled widgets in `$GLISK_LIBRARY` (by default `~/.local/share/glisk/library`). Widgets
  already there are kept. `--no-library` skips this step.

Before it replaces a mod or program that is already installed, it copies the old one to
`$HERDR_APP_HOME/backup-glisk-DATE`. The mod runs `glisk` from `PATH`, so `~/.local/bin` (or your
`DIR/bin`) must be on it.

## A first widget

`jobs.glisk`:

    -- Jobs and how far along each one is.
    column gap=6
      text $title strong
      for job in $jobs
        row gap=8
          text job.name width=90
          bar job.done max=100
          text "{job.done}%" muted

`jobs.json`:

    {"title": "Nightly jobs", "jobs": [{"name": "backup", "done": 80}, {"name": "reindex", "done": 35}]}

Check it and draw it in the terminal:

    glisk check jobs.glisk jobs.json
    glisk text jobs.glisk jobs.json

    Nightly jobs
    backup      ████████████████████████████████········ 80%
    reindex     ██████████████·························· 35%

`glisk shape jobs.glisk` prints the form of data the widget expects, and an example to fill in.

## Render targets

### Terminal

`glisk text WIDGET DATA` draws the widget as text (`--color` adds ANSI emphasis). `glisk tree
WIDGET DATA --size WxH` prints each element's box from the reference layout and what overflows.

### Web page

    glisk html jobs.glisk jobs.json --page > jobs.html

`glisk html` prints a self-contained HTML fragment (its own style, the markup and, for a widget
with state, the script that binds it again in the page); `--page` wraps it in a whole page ready
to open. The page needs no server and no WASM. `--images inline` puts pictures in as data: URIs.

The `glisk-wasm` crate builds the core as a WASM module with no imports; it exports
`glisk_alloc`, `glisk_free` and `glisk_run`, which takes one JSON request and answers one JSON
reply. `wasm-try.mjs` runs it once from Node:

    node wasm-try.mjs library/bar-chart.glisk library/bar-chart.json text

### Herdr

Open the glisk mod in a new tab, with a widget and its data as absolute paths:

    herdr-app do tab.new "{\"mod\": \"glisk\", \"props\": {\"widget\": \"$PWD/jobs.glisk\", \"data\": \"$PWD/jobs.json\"}}"

A library widget is named `@NAME`. With its example data:

    herdr-app do tab.new "{\"mod\": \"glisk\", \"props\": {\"widget\": \"@bar-chart\", \"data\": \"$HOME/.local/share/glisk/library/bar-chart.json\"}}"

A widget whose package runs a command for its data (`diff`) needs no `data`, only its
parameters:

    herdr-app do tab.new "{\"mod\": \"glisk\", \"props\": {\"widget\": \"@diff\", \"params\": {\"dir\": \"$PWD\"}}}"

A widget can say what its tab's icon looks like, for hosts that draw one (`glisk icon jobs.glisk
jobs.json` prints it; [INTERFACE.md](INTERFACE.md#a-tabs-icon)):

    canvas 16 16 layer="tab"
      circle 8 8 7 color=("good" if len($jobs) == 0 else "accent")

## Widget library

    glisk list                     every widget: name, description, the data it takes
    glisk find WORDS...            the matching widgets, best first
    glisk show NAME                one widget and its example data
    glisk add NAME WIDGET [DATA]   keep a widget (it must check, fit and describe itself)

`@NAME` works wherever a widget is taken (`glisk text @bar-chart data.json`). The library is
`--library DIR`, else `$GLISK_LIBRARY`, else `~/.local/share/glisk/library`.

## Building and testing

    cargo test --workspace --locked
    cargo build --release --locked -p glisk
    cargo build --target wasm32-unknown-unknown --release --locked -p glisk-wasm

The release program is `target/release/glisk`. `crates/glisk-cli/tests/binders.rs` also runs the
mod's `rt.js` with `node` and skips that comparison when `node` is not installed.

These Node scripts check the other targets (the first needs the WASM build, the second uses
`target/debug/glisk` when it exists, else `glisk` on `PATH`):

    node wasm-try.mjs library/bar-chart.glisk library/bar-chart.json text
    node html-click-test.mjs     # clicks in a page made by `glisk html --page`
    node page-keys-test.mjs      # which list the paging keys move, in the mod's render.js
    node list-room-test.mjs      # a list taller than its pane shrinks to it, in the mod's render.js
    node side-scroll-test.mjs    # an up and down wheel over a wide table is its list's, in the mod's render.js
    node diff-switch-test.mjs    # a diff follows the range it is given, in the mod's main.js
    node popover-press-test.mjs  # which presses close a popover, in the mod's render.js

## More

- [DESIGN.md](DESIGN.md): the language, every element and function.
- [INTERFACE.md](INTERFACE.md): the CLI, library packages, and how a host binds and draws a widget.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option (`MIT OR Apache-2.0`).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
this work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without
any additional terms or conditions.
