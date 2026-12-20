// Shows the report of a conversion. Text from the program only ever goes in as text, never as
// HTML. Original code.

export function element(tag, className, text) {
  const e = document.createElement(tag);
  if (className) e.className = className;
  if (text !== undefined) e.textContent = text;
  return e;
}

const KINDS = { degraded: "error", dropped: "error", info: "note" };

// What the page says about the whole run. Errors always win: a run with errors proves nothing.
export function verdict({ errors, warnings }) {
  const n = (count, word) => `${count} ${word}${count === 1 ? "" : "s"}`;
  if (errors) {
    return {
      className: "verdict bad",
      text: `${n(errors, "error")}, ${n(warnings, "warning")}. The result can be wrong or incomplete: read the errors first.`,
    };
  }
  return {
    className: warnings ? "verdict look" : "verdict",
    text: `No errors, ${n(warnings, "warning")}. This does not prove that the program is safe to run.`,
  };
}

// The details list at most 100 operations and tools, and give their true counts (#49). The page
// never shows a list's length as a count.
function operations(details) {
  const count = details.operations_count ?? details.operations.length;
  let text = details.operations_merged ? `more than ${count}` : String(count);
  if (details.moves_stopped_at_line != null) {
    text += ` (to line ${details.moves_stopped_at_line}, where the run was cut short)`;
  }
  return text;
}

function tools(details) {
  const names = details.tools.map((t) => t.name).join(", ") || "none described";
  const rest = (details.tools_count ?? details.tools.length) - details.tools.length;
  return rest > 0 ? `${names}, and ${rest} more not listed` : names;
}

// Every tool with an assumed point angle (#54): this list is never cut, the findings may be.
function assumed(run) {
  const all = run.assumed_angles ?? [];
  return all.map((a) => `T${a.tool} ${a.kind} ${a.angle_deg}°`).join(", ") || "none";
}

export function facts(details) {
  const size = details.stock_mm.max.map((v, k) => +(v - details.stock_mm.min[k]).toFixed(3));
  return [
    ["Stock", `${size.join(" x ")} mm${details.stock_guessed ? " (a guess from the toolpath)" : ""}`],
    ["Control", details.control],
    ["Program units", details.units ?? "not set"],
    ["Grid", `${details.cell_mm} mm`],
    ["Metal removed", `${(details.run.removed_mm3 / 1000).toFixed(2)} cm³`],
    ["Operations", operations(details)],
    ["Tools", tools(details)],
    ["Moves without a tool shape", String(details.run.moves_without_tool)],
    ["Assumed point angles", assumed(details.run)],
  ];
}

export function showReport(root, report) {
  const { className, text } = verdict(report.details);
  const list = element("dl", "facts");
  for (const [name, value] of facts(report.details)) {
    list.append(element("dt", "", name), element("dd", "", value));
  }
  const items = element("ul", "items");
  for (const i of report.items) {
    const row = element("li", KINDS[i.severity] ?? "note");
    const head = element("p", "head");
    head.append(element("strong", "", i.subject), element("span", "", i.title), element("code", "", i.code));
    row.append(head, element("p", "", i.message));
    items.append(row);
  }
  root.replaceChildren(element("p", className, text), list, items);
}
