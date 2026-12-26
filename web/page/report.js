// Shows the report of a conversion. Text from the program only ever goes in as text, never as
// HTML. Original code.

import { text } from "./text.js";

export function element(tag, className, words) {
  const e = document.createElement(tag);
  if (className) e.className = className;
  if (words !== undefined) e.textContent = words;
  return e;
}

// The value of a key that the table itself has, else undefined: a plain `table[key]` also finds what
// every object has, such as "constructor" (#178).
export const own = (table, key) => (Object.hasOwn(table, key) ? table[key] : undefined);

const KINDS = { degraded: "error", dropped: "error", info: "note" };

// What the page says about the whole run. Errors always win: a run with errors proves nothing.
export function verdict({ errors, warnings }) {
  const warned = text(warnings === 1 ? "report.warning" : "report.warnings", { count: warnings });
  if (errors) {
    const failed = text(errors === 1 ? "report.error" : "report.errors", { count: errors });
    return { className: "verdict bad", text: text("report.has_errors", { errors: failed, warnings: warned }) };
  }
  return {
    className: warnings ? "verdict look" : "verdict",
    text: text("report.no_errors", { warnings: warned }),
  };
}

// The details list at most 100 operations and tools, and give their true counts (#49). The page
// never shows a list's length as a count.
function operations(details) {
  const count = details.operations_count ?? details.operations.length;
  const said = details.operations_merged ? text("report.more_than", { count }) : String(count);
  if (details.moves_stopped_at_line == null) return said;
  return text("report.cut_short", { operations: said, line: details.moves_stopped_at_line });
}

function tools(details) {
  const names = details.tools.map((t) => t.name).join(", ") || text("report.no_tools");
  const rest = (details.tools_count ?? details.tools.length) - details.tools.length;
  return rest > 0 ? text("report.more_tools", { tools: names, count: rest }) : names;
}

// Every tool with an assumed point angle (#54): this list is never cut, the findings may be.
function assumed(run) {
  const all = run.assumed_angles ?? [];
  // The report has the kind as a code, `drill` or `spot drill`.
  const kind = (a) => (a.kind === "spot drill" ? text("report.spot_drill") : text("report.drill"));
  return all.map((a) => `T${a.tool} ${kind(a)} ${a.angle_deg}°`).join(", ") || text("report.none_assumed");
}

export function facts(details) {
  const size = details.stock_mm.max.map((v, k) => +(v - details.stock_mm.min[k]).toFixed(3));
  const stock = `${size.join(" x ")} mm`;
  const units = { mm: text("report.mm"), inch: text("report.inch") };
  return [
    [text("report.stock"), details.stock_guessed ? text("report.stock_guessed", { size: stock }) : stock],
    [text("report.control"), details.control],
    [text("report.units"), own(units, details.units) ?? details.units ?? text("report.units_not_set")],
    [text("report.grid"), `${details.cell_mm} mm`],
    [text("report.removed"), `${(details.run.removed_mm3 / 1000).toFixed(2)} cm³`],
    [text("report.operations"), operations(details)],
    [text("report.tools"), tools(details)],
    [text("report.moves_without_tool"), String(details.run.moves_without_tool)],
    [text("report.assumed"), assumed(details.run)],
  ];
}

export function showReport(root, report) {
  const { className, text: judged } = verdict(report.details);
  const list = element("dl", "facts");
  for (const [name, value] of facts(report.details)) {
    list.append(element("dt", "", name), element("dd", "", value));
  }
  const items = element("ul", "items");
  for (const i of report.items) {
    const row = element("li", own(KINDS, i.severity) ?? "note");
    const head = element("p", "head");
    head.append(element("strong", "", i.subject), element("span", "", i.title), element("code", "", i.code));
    row.append(head, element("p", "", i.message));
    items.append(row);
  }
  root.replaceChildren(element("p", className, judged), list, items);
}
