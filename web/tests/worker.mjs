// Tests the page's worker (web/page/worker.js) in Node, with no browser: the real script, with a
// stand-in for the converter that loads slowly. Each message gets its own answer, in the order in
// which they came, also those that come while the module loads (#178). Usage:
// node web/tests/worker.mjs [page folder]   Original code, no packages.

import assert from "node:assert/strict";
import { copyFile, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { after, test } from "node:test";
import { pathToFileURL } from "node:url";

const dir = resolve(process.argv[2] ?? new URL("../page", import.meta.url).pathname);
const stage = await mkdtemp(join(tmpdir(), "nc2sc-worker-"));
after(() => rm(stage, { recursive: true }));
await writeFile(join(stage, "package.json"), '{ "type": "module" }');
for (const name of ["worker.js", "text.js", "en.js"]) await copyFile(join(dir, name), join(stage, name));
// The converter of the stand-in: `load` takes 20 ms, and an output is of the last conversion.
await writeFile(join(stage, "glue.js"), `
export const PART = 0;
export const PATH = 1;
export async function load(module) {
  await new Promise((ok) => setTimeout(ok, 20));
  if (module === "bad") throw new Error("no module");
  let last = "none";
  return {
    language() {},
    about: () => module,
    convert(name) {
      if (name === "trap") throw new Error("unreachable");
      last = name;
      return name === "refused" ? { ok: false, error: "refused" } : { ok: true };
    },
    output: (kind) => new TextEncoder().encode(last + kind),
  };
}
`);

let count = 0;
// A new worker: gets the messages, all sent at once, and returns its answers, in their order.
async function answers(messages) {
  const got = [];
  let hear;
  const all = new Promise((ok) => {
    globalThis.self = {
      addEventListener: (type, f) => type === "message" && (hear = f),
      postMessage(m) {
        got.push(m);
        if (got.length === messages.length) ok();
      },
    };
  });
  count += 1;
  await import(`${pathToFileURL(join(stage, "worker.js"))}?worker=${count}`);
  messages.forEach((m, id) => hear({ data: { ...m, id } }));
  await all;
  return got.map(({ id, reply, broken }) => [id, broken ?? reply.error ?? reply.about ?? said(reply.bytes ?? reply.part)]);
}
const said = (bytes) => new TextDecoder().decode(bytes);
const convert = (name) => ({ what: "convert", name });
const output = { what: "output", kind: 2 };

test("a message that comes while the module loads waits for it", async () => {
  assert.deepEqual(await answers([{ what: "about", module: "m" }, convert("a")]), [[0, "m"], [1, "a0"]]);
});

test("each output is of the conversion before it", async () => {
  const sent = [{ ...convert("a"), module: "m" }, output, convert("b"), output];
  assert.deepEqual(await answers(sent), [[0, "a0"], [1, "a2"], [2, "b0"], [3, "b2"]]);
});

test("one message after the other works as before", async () => {
  assert.deepEqual(await answers([{ ...convert("a"), module: "m" }]), [[0, "a0"]]);
});

test("a message that fails is answered, and so are those after it", async () => {
  const sent = [{ ...convert("trap"), module: "m" }, { what: "other" }, convert("refused"), convert("b")];
  const [trap, other, refused, good] = await answers(sent);
  assert.deepEqual(trap, [0, "unreachable"]);
  assert.match(other[1], /other/);
  assert.deepEqual([refused, good], [[2, "refused"], [3, "b0"]]);
});

test("a module that does not load is said for each message, never a result", async () => {
  const [first, second] = await answers([{ ...convert("a"), module: "bad" }, convert("b")]);
  assert.deepEqual(first, [0, "no module"]);
  assert.match(second[1], /undefined/);
});
