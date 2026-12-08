// Runs the WASM build once from node: node wasm-try.mjs WIDGET DATA [target]
import { readFileSync } from "node:fs";
const [widget, data, target = "text"] = process.argv.slice(2);
const { instance } = await WebAssembly.instantiate(readFileSync(new URL("./target/wasm32-unknown-unknown/release/glisk_wasm.wasm", import.meta.url)));
const { memory, glisk_alloc, glisk_run } = instance.exports;
const req = new TextEncoder().encode(JSON.stringify({ op: "render", target, widget: readFileSync(widget, "utf8"), data: JSON.parse(readFileSync(data, "utf8")) }));
const p = glisk_alloc(req.length);
new Uint8Array(memory.buffer, p, req.length).set(req);
const out = glisk_run(p, req.length);
const len = new DataView(memory.buffer).getUint32(out, true);
const answer = JSON.parse(new TextDecoder().decode(new Uint8Array(memory.buffer, out + 4, len)));
console.log(answer.ok ? answer.output : answer.errors);
