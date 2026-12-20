// Tests the page's own logic (web/page/app.js) in Node, with no browser: a small stand-in for the
// document, and a worker whose answers come only when the test lets them. A result must never be
// shown or saved under another program's name. Usage: node web/tests/app.mjs [page folder]
// Original code, no packages.

import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";

const dir = resolve(process.argv[2] ?? new URL("../page", import.meta.url).pathname);

// The document: each element keeps its value, text, flags, listeners and children.
class Element {
  value = "";
  textContent = "";
  hidden = false;
  disabled = false;
  dataset = {};
  children = [];
  listeners = {};
  classList = { toggle() {} };
  addEventListener(type, f) {
    (this.listeners[type] ??= []).push(f);
  }
  fire(type, extra = {}) {
    for (const f of this.listeners[type] ?? []) f({ target: this, preventDefault() {}, ...extra });
  }
  append(...c) {
    this.children.push(...c);
  }
  replaceChildren(...c) {
    this.children = c;
  }
  focus() {}
  getContext() {
    return null; // no WebGL: the page says so and goes on
  }
  click() {
    if (this.download !== undefined) downloads.push({ name: this.download, bytes: blobs.get(this.href) });
  }
}
const elements = new Map();
const $ = (id) => elements.get(id) ?? elements.set(id, new Element()).get(id);
globalThis.document = {
  getElementById: $,
  createElement: () => new Element(),
  querySelectorAll: () => [],
  addEventListener() {},
};

// Downloads: the name and the bytes of each saved file.
const downloads = [];
const blobs = new Map();
URL.createObjectURL = (blob) => {
  const url = `blob:${blobs.size}`;
  blobs.set(url, blob);
  return url;
};
URL.revokeObjectURL = () => {};
const later = globalThis.setTimeout;
globalThis.setTimeout = (f, ms) => later(f, ms).unref();

// The module: an empty one, so that the page's compile step works.
const EMPTY_WASM = new Uint8Array([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]);
globalThis.fetch = async () => new Response(EMPTY_WASM, { headers: { "content-type": "application/wasm" } });

// The worker. It answers in order, as the real one does. A conversion waits for release(); its
// result, and the bytes saved from it, carry the name of the program that it converted.
const held = [];
let converted = null;
globalThis.Worker = class {
  #listeners = [];
  #dead = false;
  addEventListener(type, f) {
    if (type === "message") this.#listeners.push(f);
  }
  terminate() {
    this.#dead = true;
    held.splice(0, held.length, ...held.filter((h) => h.worker !== this));
  }
  #answer(id, reply) {
    if (!this.#dead) for (const f of this.#listeners) f({ data: { id, reply } });
  }
  postMessage(m) {
    if (m.what === "about") {
      const about = { max_program_bytes: 1 << 20, controls: ["haas", "tormach"], limits: [], version: "0", commit: "0" };
      queueMicrotask(() => this.#answer(m.id, { about }));
    } else if (m.what === "convert") {
      const go = () => {
        converted = m.name;
        this.#answer(m.id, { ok: true, report: report(m.name), part: [], path: [], feed_vertices: 0 });
      };
      held.push({ worker: this, go });
    } else if (m.what === "output") {
      queueMicrotask(() => this.#answer(m.id, { bytes: new TextEncoder().encode(converted) }));
    }
  }
};

function report(name) {
  const details = {
    stock_mm: { min: [0, 0, -1], max: [1, 1, 0] },
    control: "haas",
    units: "mm",
    cell_mm: 0.1,
    run: { removed_mm3: 0, moves_without_tool: 0 },
    operations: [],
    tools: [{ name }],
    errors: 0,
    warnings: 0,
  };
  return { details, items: [] };
}

const settle = async () => {
  for (let i = 0; i < 20; i += 1) await new Promise((r) => setImmediate(r));
};
const release = async () => {
  await settle();
  assert.ok(held.length, "a conversion is waiting");
  held.shift().go();
  await settle();
};
// The answer of an old run, if its worker still runs.
const late = async () => {
  await settle();
  while (held.length) held.shift().go();
  await settle();
};
const file = (name) => ({ name, size: 10, arrayBuffer: async () => new TextEncoder().encode(`(${name})\n`).buffer });
async function load(name) {
  $("file").files = [file(name)];
  $("file").fire("change");
  await settle();
}
async function saved() {
  downloads.length = 0;
  $("save-stl").fire("click");
  await settle();
  return Promise.all(downloads.map(async (d) => [d.name, await d.bytes.text()]));
}
const status = () => $("status").textContent;

await import(pathToFileURL(join(dir, "app.js")));
await settle();

test("the page starts", () => {
  assert.match(status(), /^Ready\./);
});

test("a result is shown and saved under the name of its own program", async () => {
  $("control").value = "haas";
  await load("a.nc");
  assert.match(status(), /^Converting a\.nc/);
  await release();
  assert.match(status(), /^Converted a\.nc/);
  assert.equal($("result").hidden, false);
  assert.deepEqual(await saved(), [["a.stl", "a.nc"]]);
});

test("an old run is dropped when the next program has no control yet (the early return)", async () => {
  await load("a.nc");
  $("control").value = ""; // set by a script: no event
  await load("b.nc");
  assert.match(status(), /^b\.nc is loaded\. Choose the control/);
  await late(); // a.nc's answer
  assert.equal($("result").hidden, true, "a.nc's result is not shown for b.nc");
  assert.match(status(), /^b\.nc is loaded/);
  assert.deepEqual(await saved(), [], "nothing is saved as b.stl");
});

test("an old run is dropped when a setting changes", async () => {
  $("control").value = "haas";
  await load("c.nc");
  $("stock").value = "10,10,5";
  $("stock").fire("input");
  assert.match(status(), /A setting changed/);
  assert.equal($("convert").disabled, false, "the page is not left busy");
  await late(); // c.nc's answer, with the old stock
  assert.equal($("result").hidden, true);
  assert.deepEqual(await saved(), []);
  // A result that is on the page goes too.
  $("convert").fire("click");
  await release();
  assert.deepEqual(await saved(), [["c.stl", "c.nc"]]);
  $("units").value = "inch";
  $("units").fire("change");
  assert.equal($("result").hidden, true);
  assert.deepEqual(await saved(), []);
});

test("an old run is dropped when the next program converts", async () => {
  $("control").value = "haas";
  await load("d.nc");
  await load("e.nc");
  assert.equal(held.length, 1, "d.nc's run was stopped");
  await release();
  assert.match(status(), /^Converted e\.nc/);
  assert.deepEqual(await saved(), [["e.stl", "e.nc"]]);
});
