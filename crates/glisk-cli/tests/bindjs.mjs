// Runs the host's binder (mods/glisk/bind.js) and the page's renderer (src/web.js), loaded as a
// web page loads them (one scope, `export`s dropped), on cases: one JSON per line on stdin
// ({ir, data, state, env, icons}), one {tree, html} (or {error}) per line out. Each case is bound
// after binds of the same IR under other states, so rows kept from them are tested too.
import { readFileSync } from "node:fs";
// A compiled widget (`glisk js`, its `import` and `export`s dropped) is loaded in the same scope
// as bind.js and rt.js, and its tree compared too.
const strip = (s) => s.replace(/^import .*$/gm, "").replace(/^export \{.*$/gm, "").replaceAll("export function ", "function ").replaceAll("export const ", "const ");
const code = strip(readFileSync(new URL("../../../mod/rt.js", import.meta.url), "utf8")) + "\n" + strip(readFileSync(new URL("../src/web.js", import.meta.url), "utf8"));
const { bind, states, materialize, html, load } = new Function(`${code}\nreturn { bind, states, materialize, html, load: (src) => eval("(() => {" + src + "\\nreturn { bind, ir };})()") };`)();
const compiled = new Map();
const out = [];
for (const line of readFileSync(0, "utf8").split("\n")) {
  if (!line.trim()) continue;
  const c = JSON.parse(line);
  try {
    for (const [st, env] of [[{}, { ...c.env, full: !c.env.full }], [{ all_files: true, n: 5 }, { ...c.env, width: 500 }], [{ wrapped: true, all_files: true, stop: 1 }, c.env], [c.state, { ...c.env, now: (c.env.now ?? 0) + 3600 }]])
      html(bind(c.ir, c.data, states(c.ir, st), env), c.icons);
    const tree = bind(c.ir, c.data, states(c.ir, c.state), c.env);
    // the page binds without a width (the browser wraps), so its markup is checked that way
    const page = bind(c.ir, c.data, states(c.ir, c.state), { ...c.env, width: undefined });
    const r = { tree: materialize(tree), html: html(page, c.icons) };
    if (c.js != null) {
      try {
        let m = compiled.get(c.js);
        if (!m) compiled.set(c.js, (m = load(strip(c.js))));
        for (const [st, env] of [[{}, { ...c.env, full: !c.env.full }], [{ all_files: true, n: 5 }, { ...c.env, width: 500 }], [{ wrapped: true, all_files: true, stop: 1 }, c.env], [c.state, { ...c.env, now: (c.env.now ?? 0) + 3600 }]])
          m.bind(c.data, states(c.ir, st), env);
        r.ctree = materialize(m.bind(c.data, states(c.ir, c.state), c.env));
      } catch (e) {
        r.cerror = String(e?.stack ?? e);
      }
    }
    out.push(JSON.stringify(r));
  } catch (e) {
    out.push(JSON.stringify({ error: String(e?.stack ?? e) }));
  }
}
process.stdout.write(out.join("\n") + "\n");
