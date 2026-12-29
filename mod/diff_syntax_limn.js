// Syntax colours for the diff view, from limn v0.8.0 (./limn.min.js, MIT): 118 languages, each
// grammar compiled the first time a diff needs it (a few ms; compiling all 118 at once would
// hold up a frame). Each side of a hunk is coloured as one source (the old side: context and
// removed lines; the new side: context and added lines), so a line inside a block comment or a
// multi-line string comes out right, a chunk of CHUNK lines at a time.
//
// languageOf(path) gives a grammar's name or null; hunkTokens(lines, lang) gives (i) => the
// tokens of line i, [start, end, role][] (role: "k" keyword, "s" string, "n" number or
// constant, "c" comment, "p" punctuation, "f" a call, "t" a type). No Herdr imports.

import { Registry, GRAMMARS, eachSpan } from "./limn.min.js";

// Every grammar's export, its name and its aliases (as limn's own registry lists them),
// "!export " first where the export's name is not the grammar's.
const ALIASES = "ada adb ads|antlr g4|apache htaccess apacheconf httpd|arkts ets|asciidoc adoc asciidoctor|asm s nasm assembly|astro|awk gawk|bash sh shell zsh console|bat cmd batch dos|c h|caddy caddyfile|clojure clj cljs cljc edn|cmake|codeowners|cpp c++ cc cxx hpp cu cuh ino hh hxx|cs csharp c#|css wxss|cue|dart|diff patch|docker dockerfile|dotenv env|dts devicetree dtsi dtso|elixir ex exs|elm|erlang erl hrl|fish|fortran f90 f95 f03 f77|fsharp fs fsx fsi|gdscript gd|gitattributes git-attributes|gitignore ignore dockerignore npmignore prettierignore eslintignore stylelintignore containerignore hgignore|gleam|glsl vert frag|go golang|graphql gql|groovy gradle jenkinsfile|handlebars hbs mustache|haskell hs|hcl terraform tf tfvars tofu|hlsl fx hlsli|html htm xhtml|http|ini conf cfg properties editorconfig gitconfig gitmodules dosini systemd|jai|java|jinja jinja2 j2|jq|js javascript mjs cjs|json jsonc json5 jsonl ndjson|jsx|julia jl|just justfile|kdl|kt kotlin kts|lean lean4|liquid|lisp common-lisp cl el elisp|llvm ll llvm-ir|log logs|lua|make makefile mk|matlab octave|md markdown|mdx|mermaid mmd|nginx nginxconf|nim|nix|nu nushell|nunjucks njk|objc objective-c obj-c|objcpp objective-c++ obj-c++ mm|ocaml ml mli|odin|pascal pas delphi dpr|perl pl pm|php|plain text txt plaintext|powershell ps1 pwsh|prisma|prolog plg pro|proto protobuf|py python python3 py3 starlark bzl bazel|r|rb ruby|regex regexp|rs rust|rst restructuredtext|sass|scala sc|scheme scm racket rkt|scss less|solidity sol|sparql rq|sql postgres postgresql pgsql psql plsql tsql sqlite mysql|svelte|svg|swift|tcl|tex latex|thrift|toml|ts typescript mts cts|tsx|typst typ|vb vbnet vba vbs|verilog sv systemverilog|vhdl vhd|vim viml vimscript vimrc|vue|wat wast|wgsl|wxml|xml plist xaml csproj xsl xslt|yaml yml|zig";
const EXPORT_OF = new Map();
for (const entry of ALIASES.split("|")) {
  const words = entry.split(" ");
  const exp = words[0].startsWith("!") ? words.shift().slice(1) : words[0];
  for (const n of words) if (n) EXPORT_OF.set(n.toLowerCase(), exp);
}
export const LANGUAGES = new Set(EXPORT_OF.values());

// A Registry that compiles a grammar on its first lookup (also for a language embedded in
// another, as a fenced block in markdown or a script in html).
class LazyRegistry extends Registry {
  lookup(name) {
    if (!name) return undefined;
    const key = name.toLowerCase(), have = this.byName.get(key);
    if (have) return have;
    const exp = EXPORT_OF.get(key);
    const g = exp ? GRAMMARS[exp]?.() : undefined;
    if (g) {
      this.byName.set(key, g);
      this.byName.set(g.name.toLowerCase(), g);
    }
    return g;
  }
}
const registry = new LazyRegistry();

// Names and extensions limn's aliases miss.
const NAMES = { makefile: "make", gnumakefile: "make", dockerfile: "docker", containerfile: "docker", "cmakelists.txt": "cmake", ".bashrc": "bash", ".zshrc": "bash", ".profile": "bash", ".bash_profile": "bash", ".gitconfig": "ini", ".editorconfig": "ini", ".gitignore": "gitignore", ".gitattributes": "gitattributes", codeowners: "codeowners", justfile: "just", "cargo.lock": "toml", "go.mod": "go", "go.sum": null };
const EXT = { jsonc: "json", hh: "cpp", hxx: "cpp", htm: "html", svg: "xml", ksh: "bash", lock: null, txt: null, mjs: "js", cjs: "js", mts: "ts", cts: "ts", pyi: "py", rlib: null, ipynb: "json", gradle: "groovy", kts: "kt", markdown: "md", yml: "yaml" };

// The grammar for a path, or null (its rows are drawn plain).
export function languageOf(path) {
  const name = String(path ?? "").slice(String(path ?? "").lastIndexOf("/") + 1).toLowerCase();
  const dot = name.lastIndexOf(".");
  const ext = dot > 0 ? name.slice(dot + 1) : "";
  let pick;
  if (name in NAMES) pick = NAMES[name];
  else if (name.startsWith("dockerfile") || name.startsWith("containerfile")) pick = "docker";
  else if (ext in EXT) pick = EXT[ext];
  else pick = ext || (EXPORT_OF.has(name) ? name : null);
  if (!pick) return null;
  const exp = EXPORT_OF.get(pick);
  return exp && exp !== "plain" && exp !== "log" ? exp : null;
}

// limn's kinds (TokenKind) onto the viewer's roles.
const ROLE = [
  "", // plain
  "k", // keyword
  "t", // type
  "n", // constant
  "n", // number
  "s", // string
  "s", // escape
  "c", // comment
  "f", // func
  "", // variable
  "", // property
  "p", // operator
  "p", // punctuation
  "k", // section (a markdown heading, a toml table)
  "", // inserted
  "", // deleted
  "", // error
];

const MAX_SOURCE = 4 << 20; // a chunk longer than this is drawn plain
export const MAX_LINE = 2000; // a longer line is drawn plain, and left out of what is coloured
const QUICK = 2000;
export const CHUNK = 150; // lines coloured together: a long side is coloured a chunk at a time
// Languages whose block comments' middle lines start with `*`: a chunk starting inside one is
// coloured as if a `/*` came before it.
const STAR_COMMENTS = new Set(["c", "cpp", "cs", "java", "js", "jsx", "ts", "tsx", "rs", "go", "kt", "swift", "dart", "scala", "groovy", "php", "css", "scss", "zig", "glsl", "wgsl", "hlsl", "proto", "solidity", "objc", "objcpp"]);

// Some lines of one side as one source: per line its tokens (offsets within the line).
function side(texts, lang, first) {
  const out = texts.map(() => []);
  const grammar = registry.lookup(lang);
  if (!grammar || !texts.length) return out;
  const lead = first && STAR_COMMENTS.has(lang) && /^\s*\*(\s|\/|$)/.test(texts[0] ?? "") ? "/*" : "";
  const src = lead + texts.join("\n");
  if (src.length > MAX_SOURCE) return out;
  const starts = new Array(texts.length);
  for (let i = 0, at = lead.length; i < texts.length; i++) {
    starts[i] = at;
    at += texts[i].length + 1;
  }
  let line = 0;
  eachSpan(src, grammar, registry, (start, end, kind) => {
    const role = ROLE[kind] ?? "";
    if (!role) return;
    let s = start < starts[0] ? starts[0] : start;
    while (line + 1 < texts.length && starts[line + 1] <= s) line++;
    while (s < end) {
      const lineEnd = starts[line] + texts[line].length;
      const e = end < lineEnd ? end : lineEnd;
      if (e > s) {
        const t = out[line], a = s - starts[line], b = e - starts[line];
        const last = t[t.length - 1];
        if (last && last[2] === role && last[1] === a) last[1] = b;
        else t.push([a, b, role]);
      }
      if (end <= lineEnd || line + 1 >= texts.length) break;
      line++;
      s = starts[line];
    }
  });
  return out;
}

// A hunk's lines ({ kind: " " | "-" | "+", text }) to (i) => the tokens of line i. A line's
// side is coloured with the up to CHUNK lines around it on that side, when first asked for;
// with `quick`, null instead when that would take long (over QUICK characters, not coloured yet).
export function hunkTokens(lines, lang) {
  if (!lang) return () => [];
  let where = null; // per line [old index or -1, new index or -1]
  const texts = [[], []], done = [new Map(), new Map()];
  const chunk = (s, c, quick) => {
    let t = done[s].get(c);
    if (!t) {
      const part = texts[s].slice(c * CHUNK, (c + 1) * CHUNK);
      if (quick && part.reduce((n, l) => n + l.length, 0) > QUICK) return null;
      try {
        t = side(part, lang, c === 0);
      } catch (_) {
        t = [];
      }
      done[s].set(c, t);
    }
    return t;
  };
  return (i, quick = false) => {
    if (!where) {
      const w = new Array(lines.length);
      for (let j = 0; j < lines.length; j++) {
        const k = lines[j].kind;
        const text = lines[j].text.length > MAX_LINE ? "" : lines[j].text;
        w[j] = [k !== "+" ? texts[0].push(text) - 1 : -1, k !== "-" ? texts[1].push(text) - 1 : -1];
      }
      where = w;
    }
    const w = where[i];
    if (!w) return [];
    const s = w[1] >= 0 ? 1 : 0, x = w[s]; // context lines take the new side
    const t = chunk(s, Math.floor(x / CHUNK), quick);
    return t && (t[x % CHUNK] ?? []);
  };
}
