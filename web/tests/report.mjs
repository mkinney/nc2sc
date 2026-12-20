// Tests what the page says about a result (web/page/report.js) in Node, with no browser: the
// counts it shows are the converter's true counts, never the length of a list that the converter
// cut at 100 (#49). Usage: node web/tests/report.mjs [page folder]
// Original code, no packages.

import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";

const dir = resolve(process.argv[2] ?? new URL("../page", import.meta.url).pathname);
const { facts } = await import(pathToFileURL(join(dir, "report.js")));

// The details of a run, as the converter gives them; `more` replaces fields.
function details(more = {}) {
  return {
    stock_mm: { min: [0, 0, -1], max: [1, 1, 0] },
    control: "Haas",
    units: "mm",
    cell_mm: 0.1,
    run: { removed_mm3: 0, moves_without_tool: 0 },
    operations: [],
    tools: [],
    operations_merged: false,
    moves_stopped_at_line: null,
    ...more,
  };
}
const fact = (d, name) => new Map(facts(d)).get(name);
const listed = (n, f) => Array.from({ length: n }, (_, k) => f(k));

test("101 operations are shown as 101, not as the 100 listed", () => {
  const d = details({ operations: listed(100, (k) => ({ name: `op ${k}` })), operations_count: 101 });
  assert.equal(fact(d, "Operations"), "101");
});

test("merged operations are shown as more than the count", () => {
  const d = details({ operations: listed(100, (k) => ({ name: `op ${k}` })), operations_count: 500 });
  d.operations_merged = true;
  assert.equal(fact(d, "Operations"), "more than 500");
});

test("a run that was cut short says where its operations end", () => {
  const d = details({ operations: [{ name: "a" }], operations_count: 1, moves_stopped_at_line: 42 });
  assert.equal(fact(d, "Operations"), "1 (to line 42, where the run was cut short)");
});

test("a cut tools list says how many more there are", () => {
  const d = details({ tools: listed(100, (k) => ({ name: `T${k + 1}` })), tools_count: 103 });
  assert.match(fact(d, "Tools"), /^T1, T2, .*T100, and 3 more not listed$/);
  assert.equal(fact(details({ tools: [{ name: "T1" }], tools_count: 1 }), "Tools"), "T1");
  assert.equal(fact(details({ tools_count: 0 }), "Tools"), "none described");
});

test("every one of 101 assumed angles is shown, none cut", () => {
  const all = listed(101, (k) => ({ tool: k + 1, kind: "drill", angle_deg: 118 }));
  const d = details({ run: { removed_mm3: 0, moves_without_tool: 0, assumed_angles: all } });
  const shown = fact(d, "Assumed point angles");
  assert.match(shown, /^T1 drill 118°, T2 drill 118°, .*T100 drill 118°, T101 drill 118°$/);
  assert.equal(shown.split(", ").length, 101);
  assert.equal(fact(details(), "Assumed point angles"), "none");
});
