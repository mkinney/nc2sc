// Shows where the program spends its time (#21): the tables, the longest stretches, and what is
// assumed or left out. Text from the program only ever goes in as text. Original code.

import { element } from "./report.js";

// "12.3 s", "4:05" (minutes and seconds) or "1:04:05".
export function clock(seconds) {
  const tenths = Math.round(seconds * 10);
  if (tenths < 600) return `${(tenths / 10).toFixed(1)} s`;
  const s = Math.round(seconds);
  const two = (n) => String(n).padStart(2, "0");
  const [h, m] = [Math.floor(s / 3600), Math.floor(s / 60) % 60];
  return h ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`;
}

const WHAT = {
  cutting: "Cutting",
  air: "Air cutting",
  feed_no_shape: "Feed, no tool shape",
  rapid: "Rapids",
  tool_change: "Tool changes",
  dwell: "Dwells",
};
const toolName = (tool) => (tool == null ? "Before the first tool" : `T${tool}`);

// The headings and the rows of a table. The feed of tools with no shape has a column only when
// there is some.
export function rows(time, list, first, name) {
  const kinds = Object.keys(WHAT).filter((k) => k !== "feed_no_shape" || time.total.feed_no_shape_s > 0);
  const head = [first, "Total", ...kinds.map((k) => WHAT[k])];
  return [head, ...list.map((r) => [name(r), clock(r.total_s), ...kinds.map((k) => clock(r[`${k}_s`]))])];
}

export function stretches(time) {
  return time.longest.map((s) => {
    const lines = s.first_line === s.last_line ? `${s.first_line}` : `${s.first_line} to ${s.last_line}`;
    const call = s.called_at == null ? "" : ` (called at line ${s.called_at})`;
    return [s.operation ?? "", clock(s.seconds), WHAT[s.what], `${lines}${call}`, toolName(s.tool)];
  });
}

// The machine times that the numbers were made with, and where they come from.
export function machine(time) {
  const m = time.machine;
  const [x, y, z] = m.rapid_mm_min;
  const rate = x === y && y === z ? `${x}` : `X ${x}, Y ${y}, Z ${z}`;
  const from = (assumed) => (assumed ? "assumed: give your machine's under Machine times" : "as you gave it");
  return [
    `Rapids at ${rate} mm/min (${from(m.rapid_assumed)}).`,
    `${m.tool_change_s} s for each tool change (${from(m.tool_change_assumed)}).`,
  ];
}

function table([head, ...body]) {
  const row = (cells, tag) => {
    const tr = element("tr");
    tr.append(...cells.map((c) => element(tag, "", c)));
    return tr;
  };
  const t = element("table");
  t.append(row(head, "th"), ...body.map((r) => row(r, "td")));
  const box = element("div", "times");
  box.append(t);
  return box;
}

// Each table lists at most 100 rows, and says how many more there are.
function rest(shown, count, what) {
  return count > shown ? [element("p", "help", `And ${count - shown} more ${what} not listed.`)] : [];
}

export function showTime(root, details) {
  const time = details.time;
  const notes = element("ul");
  notes.append(...[...machine(time), ...time.notes].map((n) => element("li", "", n)));
  root.replaceChildren(
    element("h2", "", `Estimated time: ${clock(time.total.total_s)}`),
    element("p", "help", "An estimate from the program's feeds and the machine times below. Air cutting is a feed move that removes nothing: an approach, a retract, or a pass that cuts nothing."),
    table(rows(time, [{ ...time.total, all: true }, ...time.by_tool], "Tool", (r) => (r.all ? "Whole program" : toolName(r.tool)))),
    ...rest(time.by_tool.length, details.time_tools_count, "tools"),
    table(rows(time, time.by_operation, "Operation", (r) => `${r.name} (line ${r.first_line})`)),
    ...rest(time.by_operation.length, details.operations_count, "operations"),
    element("h3", "", "The longest stretches"),
    table([["Operation", "Time", "What", "Lines", "Tool"], ...stretches(time)]),
    element("h3", "", "What the times assume and leave out"),
    notes,
  );
}
