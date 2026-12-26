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
const { clock, machine, rows, stretches } = await import(pathToFileURL(join(dir, "time.js")));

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

test("a code that the page does not know is shown as it is, also one that every object has (#178)", () => {
  assert.equal(fact(details(), "Program units"), "mm");
  assert.equal(fact(details({ units: null }), "Program units"), "not set");
  for (const code of ["constructor", "toString", "__proto__", "furlong"]) {
    assert.equal(fact(details({ units: code }), "Program units"), code);
    const s = { what: code, seconds: 1, first_line: 1, last_line: 1, called_at: null, tool: 1, operation: "" };
    assert.equal(stretches({ longest: [s] })[0][2], code);
  }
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

// Where the time goes (#21).
const split = (more = {}) => ({
  total_s: 0, cutting_s: 0, air_s: 0, feed_no_shape_s: 0, rapid_s: 0, tool_change_s: 0, dwell_s: 0, ...more,
});

test("times are written as on the command line", () => {
  const all = [[0, "0.0 s"], [12.34, "12.3 s"], [59.96, "1:00"], [245.4, "4:05"], [3599.6, "1:00:00"], [3845, "1:04:05"]];
  for (const [s, text] of all) assert.equal(clock(s), text);
});

test("each kind of time has its own column, and tools with no shape have one when needed", () => {
  const row = split({ total_s: 21, cutting_s: 1, air_s: 2, rapid_s: 3, tool_change_s: 4, dwell_s: 5 });
  const time = { total: row };
  const [head, body] = rows(time, [row], "Tool", () => "T1");
  assert.deepEqual(head, ["Tool", "Total", "Cutting", "Air cutting", "Rapids", "Tool changes", "Dwells"]);
  assert.deepEqual(body, ["T1", "21.0 s", "1.0 s", "2.0 s", "3.0 s", "4.0 s", "5.0 s"]);
  const more = split({ ...row, feed_no_shape_s: 6 });
  const [wide, cells] = rows({ total: more }, [more], "Tool", () => "T1");
  assert.equal(cells[wide.indexOf("Feed, no tool shape")], "6.0 s");
});

test("a stretch names its lines, and an assumed machine time says so", () => {
  const s = { what: "air", seconds: 9, first_line: 3, last_line: 8, called_at: 2, tool: 1, operation: "Face" };
  assert.deepEqual(stretches({ longest: [s] }), [["Face", "9.0 s", "Air cutting", "3 to 8 (called at line 2)", "T1"]]);
  const m = { rapid_mm_min: [9, 9, 5], rapid_assumed: true, tool_change_s: 4, tool_change_assumed: false };
  const [rapid, change] = machine({ machine: m });
  assert.match(rapid, /X 9, Y 9, Z 5 mm\/min \(assumed/);
  assert.match(change, /^4 s for each tool change \(as you gave it\)/);
});
