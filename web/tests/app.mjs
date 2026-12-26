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
  scrollIntoView() {
    this.scrolled = (this.scrolled ?? 0) + 1;
  }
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

// The module: an empty one, so that the page's compile step works. A program (the demo) comes
// only when the test lets it, and an aborted fetch fails, as in a browser.
const EMPTY_WASM = new Uint8Array([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]);
const fetches = [];
globalThis.fetch = async (url, init = {}) => {
  if (!String(url).endsWith(".nc")) {
    return new Response(EMPTY_WASM, { headers: { "content-type": "application/wasm" } });
  }
  return new Promise((ok, fail) => {
    init.signal?.addEventListener("abort", () => fail(init.signal.reason));
    fetches.push(() => ok(new Response(`(${url})\n`)));
  });
};
// The demo's download arrives (if it was not aborted).
const fetched = async () => {
  await settle();
  while (fetches.length) fetches.shift()();
  await settle();
};

// The worker. It answers in order, as the real one does. A conversion waits for release(); its
// result, and the bytes saved from it, carry the name of the program that it converted.
const held = [];
let converted = null;
let sent = null; // the options of the last conversion asked for
const NO_TIME = {
  machine: { rapid_mm_min: [1, 1, 1], rapid_assumed: true, tool_change_s: 1, tool_change_assumed: true },
  total: { total_s: 0, feed_no_shape_s: 0 },
  by_tool: [],
  by_operation: [],
  longest: [],
  notes: [],
};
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
      const about = { max_program_bytes: 1 << 20, controls: ["haas", "tormach", "constructor"], limits: [], version: "0", commit: "0" };
      queueMicrotask(() => this.#answer(m.id, { about }));
    } else if (m.what === "convert") {
      sent = m.options;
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
  details.time = NO_TIME;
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

// The names of the controls and the kinds of the findings come from tables: a key that every object
// has, such as "constructor", is not in them (#178).
test("a control and a kind that the page does not know are shown as such", async () => {
  const options = $("control").children.map((o) => [o.value, o.textContent]);
  assert.deepEqual(options, [["haas", "Haas"], ["tormach", "Tormach PathPilot"], ["constructor", "constructor"]]);
  const { showReport } = await import(pathToFileURL(join(dir, "report.js")));
  const root = new Element();
  const items = ["dropped", "degraded", "info", "constructor", "other"].map((severity) => ({ severity }));
  showReport(root, { ...report("a.nc"), items });
  assert.deepEqual(root.children[2].children.map((row) => row.className), ["error", "error", "note", "note", "note"]);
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

// Each job (a file's read, the demo's download, a conversion) that something else replaced or
// cancelled must change nothing when its answer comes late: not the program, the settings, the
// result or the status.
test("a cancelled demo does not replace the program that was loaded after it", async () => {
  $("control").value = "haas";
  $("stock").value = "1,2,3";
  $("demo").fire("click");
  await settle();
  assert.match(status(), /^Loading the demo/);
  $("cancel").fire("click");
  assert.equal(status(), "Cancelled.");
  assert.equal($("demo").disabled, false, "the page is not left busy");
  await load("own.nc");
  await release();
  assert.match(status(), /^Converted own\.nc/);
  await fetched(); // the demo's download, late
  assert.equal($("control").value, "haas");
  assert.equal($("stock").value, "1,2,3");
  assert.equal($("file-name").textContent, "own.nc");
  assert.match(status(), /^Converted own\.nc/);
  assert.equal(held.length, 0, "the demo is not converted");
  assert.deepEqual(await saved(), [["own.stl", "own.nc"]]);
});

test("a setting changed while the demo loads stops the demo", async () => {
  $("demo").fire("click");
  await settle();
  $("stock").value = "4,5,6";
  $("stock").fire("input");
  assert.match(status(), /A setting changed\. Press Convert to convert own\.nc/);
  await fetched();
  assert.equal($("stock").value, "4,5,6");
  assert.equal($("file-name").textContent, "own.nc");
  assert.equal(held.length, 0);
});

test("a file that is read slowly does not replace the file chosen after it", async () => {
  $("control").value = "haas";
  let read;
  const slow = {
    name: "slow.nc",
    size: 10,
    arrayBuffer: () => new Promise((ok) => (read = () => ok(new TextEncoder().encode("(slow)\n").buffer))),
  };
  $("file").files = [slow];
  $("file").fire("change");
  await settle();
  await load("quick.nc");
  await release();
  read(); // slow.nc's bytes, late
  await settle();
  assert.equal($("file-name").textContent, "quick.nc");
  assert.match(status(), /^Converted quick\.nc/);
  assert.equal(held.length, 0, "slow.nc is not converted");
  assert.deepEqual(await saved(), [["quick.stl", "quick.nc"]]);
});

test("a conversion that is cancelled leaves the page ready", async () => {
  $("convert").fire("click");
  await settle();
  assert.match(status(), /^Converting quick\.nc/);
  $("cancel").fire("click");
  assert.equal(status(), "Cancelled.");
  await late();
  assert.equal(status(), "Cancelled.");
  assert.equal($("result").hidden, true);
  assert.equal($("convert").disabled, false);
});

test("the demo loads, sets its settings and converts", async () => {
  $("demo").fire("click");
  await fetched();
  assert.equal($("control").value, "tormach");
  assert.equal($("file-name").textContent, "part4-cut.nc");
  assert.deepEqual([$("drill-angle").value, $("spot-angle").value], ["118", "90"]);
  await release();
  assert.deepEqual([sent.drill_angle, sent.spot_angle], [118, 90]);
  assert.match(status(), /^Converted part4-cut\.nc/);
  assert.deepEqual(await saved(), [["part4-cut.stl", "part4-cut.nc"]]);
  assert.ok($("status").scrolled && $("result").scrolled, "a phone shows the status, then the result");
});

// The angle fields (#54).
test("a changed angle field discards the result on the page", async () => {
  assert.equal($("result").hidden, false, "the demo's result is shown");
  $("drill-angle").value = "135";
  $("drill-angle").fire("input");
  assert.equal($("result").hidden, true);
  assert.match(status(), /A setting changed/);
  assert.deepEqual(await saved(), []);
  $("convert").fire("click");
  await release();
  assert.equal(sent.drill_angle, 135);
  $("spot-angle").value = "118";
  $("spot-angle").fire("change");
  assert.equal($("result").hidden, true);
  assert.deepEqual(await saved(), []);
});

test("an angle field is checked as the converter checks it, and empty assumes nothing", async () => {
  for (const bad of ["0", "180", "-5", "abc", "90x"]) {
    $("spot-angle").value = bad;
    $("spot-angle").fire("input");
    $("convert").fire("click");
    await settle();
    assert.match(status(), /^Not converted\. Spot drill angle: give a number above 0 and below 180/, bad);
    assert.equal(held.length, 0, `${bad} is not converted`);
    assert.equal($("convert").disabled, false, "the page is not left busy");
  }
  $("spot-angle").value = " ";
  $("drill-angle").value = "";
  $("convert").fire("click");
  await release();
  assert.deepEqual([sent.drill_angle, sent.spot_angle], [null, null]);
  assert.match(status(), /^Converted part4-cut\.nc/);
});

// The machine times (#21).
test("the machine times go to the converter, and a changed one discards the result", async () => {
  assert.equal($("result").hidden, false);
  $("rapid").value = "9000,9000,5000";
  $("rapid").fire("input");
  assert.equal($("result").hidden, true);
  $("tool-change").value = "-1";
  $("convert").fire("click");
  await settle();
  assert.match(status(), /^Not converted\. Tool change: give 0 or more seconds/);
  $("tool-change").value = "0";
  $("convert").fire("click");
  await release();
  assert.deepEqual([sent.rapid, sent.tool_change_s], ["9000,9000,5000", 0]);
  $("tool-change").value = "";
  $("tool-change").fire("input");
  $("convert").fire("click");
  await release();
  assert.equal(sent.tool_change_s, null);
});

// The tables list 100 rows at most: the rest is said (#21).
test("the tools that the time table does not list are counted", async () => {
  const { showTime } = await import(pathToFileURL(join(dir, "time.js")));
  const texts = (e) => [e.textContent, ...e.children.flatMap(texts)];
  const shown = (count) => {
    const row = { ...NO_TIME.total, tool: 1 };
    const time = { ...NO_TIME, by_tool: Array(100).fill(row) };
    const root = new Element();
    showTime(root, { time, time_tools_count: count, operations_count: 0 });
    return texts(root).filter((t) => /not listed/.test(t));
  };
  assert.deepEqual(shown(100), []);
  assert.deepEqual(shown(103), ["And 3 more tools not listed."]);
});
