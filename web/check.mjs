// Checks web/dist: that the web console has every function the desktop one
// has, and that each cart on the page is there and links with it. Linking
// compares the types of every function the cart imports.
import { readFileSync, readdirSync, existsSync } from "node:fs";

const at = (path) => new URL(path, import.meta.url);
const problems = [];

const abi = new Set(
  [...readFileSync(at("../host/src/cart.rs"), "utf8").matchAll(/(?:(?:gfx|con|snd)!\(l,|func_wrap\(\s*MODULE,)\s*"(\w+)"/g)].map((m) => m[1]),
);
if (abi.size < 90) problems.push(`found only ${abi.size} functions in host/src/cart.rs: has it changed?`);

const web = new WebAssembly.Module(readFileSync(at("dist/amigo_web.wasm")));
const nothing = () => 0;
// Whatever it needs of the page, player.js has; here nothing comes of it.
const page = Object.fromEntries(WebAssembly.Module.imports(web).map((i) => [i.name, nothing]));
const playerCode = ["player.js", "card.js"].map((f) => readFileSync(at(`site/${f}`), "utf8")).join("\n");
for (const name of Object.keys(page)) if (!playerCode.includes(`${name}: `)) problems.push(`the page has no \`${name}\``);
const con = new WebAssembly.Instance(web, { page }).exports;
const api = { trace: nothing, save: nothing, load: nothing };
// Those that the page has for carts, by name.
for (const [, name] of playerCode.matchAll(/^    api\.(net_\w+) = /gm)) api[name] = nothing;
for (const [name, f] of Object.entries(con)) if (typeof f === "function" && !name.startsWith("player_")) api[name] = f;
for (const name of abi) if (!api[name]) problems.push(`the web console has no \`${name}\``);

const { CARTS, shotOf } = await import(at("dist/carts.js"));
const files = readdirSync(at("dist/carts")).map((f) => f.replace(/\.wasm$/, ""));
for (const f of files) if (!CARTS.some((c) => c.id === f)) problems.push(`carts.js doesn't mention ${f}`);
for (const cart of CARTS) {
  if (!existsSync(at(`dist/${shotOf(cart)}`))) problems.push(`${cart.id}: no picture ${shotOf(cart)}`);
  try {
    new WebAssembly.Instance(new WebAssembly.Module(readFileSync(at(`dist/carts/${cart.id}.wasm`))), { amigo: api, lumen: api });
  } catch (e) {
    problems.push(`${cart.id}: ${e.message}`);
  }
}

for (const p of problems) console.error(`web/check.mjs: ${p}`);
if (problems.length) process.exit(1);
console.log(`web/dist is complete: ${abi.size} functions, ${CARTS.length} carts`);
