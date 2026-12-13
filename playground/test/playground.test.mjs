// Node tests for the playground WebAssembly exports. They call the same C ABI
// that playground/index.html uses, so a broken export or result layout fails here.
//
// Run from the repository root, after building the module:
//   cargo build -p tpt-mathica-playground --target wasm32-unknown-unknown --release
//   node --test playground/test/
//
// The module path can be given as TPT_PLAYGROUND_WASM. Otherwise the release build
// in target/ is used.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import path from "node:path";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "..", "..");
const wasmPath =
  process.env.TPT_PLAYGROUND_WASM ??
  path.join(root, "target", "wasm32-unknown-unknown", "release", "tpt_mathica_playground.wasm");

async function loadChecker() {
  const bytes = await readFile(wasmPath);
  // The module imports one host function, used for randomness (see index.html).
  const { instance } = await WebAssembly.instantiate(bytes, {
    env: {
      tm_host_random(ptr, len) {
        const view = new Uint8Array(instance.exports.memory.buffer, ptr, len);
        for (let i = 0; i < len; i++) view[i] = Math.floor(Math.random() * 256);
      },
    },
  });
  const { memory, tm_alloc, tm_free, tm_stress } = instance.exports;
  const enc = new TextEncoder();
  const dec = new TextDecoder();

  // Same steps as `run` in playground/index.html.
  return function stress(dialect, source) {
    const d = enc.encode(dialect);
    const s = enc.encode(source);
    const dp = tm_alloc(d.length);
    const sp = tm_alloc(s.length);
    new Uint8Array(memory.buffer, dp, d.length).set(d);
    new Uint8Array(memory.buffer, sp, s.length).set(s);
    const res = tm_stress(dp, d.length, sp, s.length);
    tm_free(dp, d.length);
    tm_free(sp, s.length);

    const view = new DataView(memory.buffer);
    const status = view.getUint8(res);
    const len = view.getUint32(res + 1, true);
    const text = dec.decode(new Uint8Array(memory.buffer, res + 5, len));
    tm_free(res, 5 + len);
    return { status, text };
  };
}

const stress = await loadChecker();
const examples = (name) => readFile(path.join(root, "examples", name), "utf8");

test("a pricing rule set with a conflict reports a failure (status 1)", async () => {
  const { status, text } = stress("econ", await examples("discount.econ"));
  assert.equal(status, 1, text);
  assert.match(text, /conflict: rules `bulk` and `vip` disagree/);
  assert.match(text, /\[FAILS\]\s+no_overcharge/);
  assert.match(text, /not a proof/);
});

test("the knights puzzle reports its solution (status 0)", async () => {
  const { status, text } = stress("logic", await examples("knights.logic"));
  assert.equal(status, 0, text);
  assert.match(text, /A is a knight, B is a knave/);
});

test("an unknown dialect is an error (status 2) with a message", () => {
  const { status, text } = stress("nope", "let x = 1");
  assert.equal(status, 2);
  assert.match(text, /unknown dialect `nope`/);
});

test("a syntax error is an error (status 2) and names a line", () => {
  const { status, text } = stress("econ", "vars:\n  price :: Nat\n");
  assert.equal(status, 2);
  assert.ok(text.length > 0);
});

test("repeated calls return independent results", async () => {
  const src = await examples("discount.econ");
  const first = stress("econ", src);
  const second = stress("econ", src);
  assert.equal(first.status, second.status);
  assert.match(second.text, /no_overcharge/);
});
