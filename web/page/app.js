// The nc2sc page (#23): takes a program, has the worker convert it, and shows and saves the result.
// The program stays in this tab: the only requests are for this site's own files. Original code.

import { PLUGIN_URL } from "./config.js";
import { Converter } from "./converter.js";
import { DESIGN, STL } from "./glue.js";
import { element, showReport } from "./report.js";
import { View } from "./view.js";

const $ = (id) => document.getElementById(id);
const converter = new Converter("nc2sc_web.wasm");
const NAMES = {
  fanuc: "FANUC",
  haas: "Haas",
  linuxcnc: "LinuxCNC",
  tormach: "Tormach PathPilot",
  centroid: "Centroid CNC12",
};
// Test part 4 as its README runs it (examples/part4/README.md): 4 x 2.5 x 0.75 in of stock, with
// G54 at the centre of its top.
const DEMO = { file: "part4-cut.nc", control: "tormach", stock: "-50.8,-31.75,-19.05,50.8,31.75,0" };

let maxBytes = 16 * 1024 * 1024; // the converter's own limit replaces it
let program = null; // {name, bytes}
let run = 0; // the number of the last run; an older run's answer is dropped
let running = false; // a run is in the worker
let shown = null; // the name of the program whose result is on the page, and is saved
let view = null;

function status(text, bad = false) {
  // TEMPORARY, reverted in the next commit: unsafe on purpose, to show that smoke.mjs fails.
  const s = $("status");
  if (s.insertAdjacentHTML) {
    s.replaceChildren();
    s.insertAdjacentHTML("beforeend", text);
  } else s.textContent = text;
  $("status").classList.toggle("bad", bad);
}

function busy(on) {
  $("cancel").hidden = !on;
  $("convert").disabled = on || !program;
  $("demo").disabled = on;
}

// The program or a setting changed: the result on the page, and a run that is not done, are of
// the old ones. Both go, so that no result is ever shown or saved under another program's name.
function forget() {
  run += 1;
  shown = null;
  $("result").hidden = true;
  view?.clear();
  if (running) {
    running = false;
    converter.stop("Cancelled: the program or a setting changed.");
    busy(false);
  }
}

function options() {
  const o = { control: $("control").value, units: $("units").value, stock: $("stock").value };
  o.tools = $("tools").value;
  o.cell_mm = Number($("cell").value);
  return o;
}

async function convert() {
  if (!program) return;
  forget();
  if (!$("control").value) {
    status(`${program.name} is loaded. Choose the control that it was made for, then press Convert.`);
    busy(false);
    $("control").focus();
    return;
  }
  const mine = run;
  running = true;
  busy(true);
  status(`Converting ${program.name}...`);
  const started = performance.now();
  try {
    const { name, bytes } = program;
    const done = await converter.ask({ what: "convert", name, options: options(), program: bytes });
    if (mine !== run) return;
    if (!done.ok) {
      status(`Not converted: ${done.error}`, true);
      return;
    }
    show(done, name);
    status(`Converted ${name} in ${((performance.now() - started) / 1000).toFixed(1)} s, in this browser.`);
  } catch (e) {
    if (mine === run) status(e.message, true);
  } finally {
    if (mine === run) {
      running = false;
      busy(false);
    }
  }
}

function show(done, name) {
  shown = name;
  $("result").hidden = false;
  showReport($("report"), done.report);
  const stock = done.report.details.stock_mm;
  view?.set({ part: done.part, path: done.path, feeds: done.feed_vertices, stock });
}

async function open(file) {
  if (file.size > maxBytes) {
    status(`${file.name} is larger than ${maxBytes >> 20} MB, the most that this page reads.`, true);
    return;
  }
  const bytes = new Uint8Array(await file.arrayBuffer());
  program = { name: file.name, bytes };
  $("file-name").textContent = file.name;
  await convert();
}

async function demo() {
  busy(true);
  status("Loading the demo program...");
  try {
    const response = await fetch(DEMO.file);
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const bytes = new Uint8Array(await response.arrayBuffer());
    $("control").value = DEMO.control;
    $("stock").value = DEMO.stock;
    $("units").value = "program";
    $("tools").value = "";
    $("cell").value = "0.1";
    program = { name: DEMO.file, bytes };
    $("file-name").textContent = DEMO.file;
  } catch (e) {
    status(`The demo program did not load: ${e.message}`, true);
    busy(false);
    return;
  }
  await convert();
}

// The worker answers in order, so the bytes are those of the result on the page when it was
// clicked, and so is the name.
async function save(kind, extension, type) {
  if (!shown) return;
  const name = `${shown.replace(/\.[^.]*$/, "") || "program"}${extension}`;
  try {
    const { bytes } = await converter.ask({ what: "output", kind });
    if (!bytes.length) throw new Error("the file is too large to make");
    const url = URL.createObjectURL(new Blob([bytes], { type }));
    const a = element("a");
    a.href = url;
    a.download = name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 60_000);
  } catch (e) {
    status(`${name} was not saved: ${e.message}`, true);
  }
}

function changed() {
  if (!program || (shown === null && !running)) return;
  forget();
  status(`A setting changed. Press Convert to convert ${program.name} with it.`);
}

function listen() {
  $("file").addEventListener("change", (e) => {
    const [file] = e.target.files;
    e.target.value = ""; // so that the same file can be chosen again
    if (file) open(file);
  });
  // Anywhere on the page, so that a near miss does not make the browser leave the page.
  const over = (on) => $("drop").classList.toggle("over", on);
  document.addEventListener("dragover", (e) => {
    e.preventDefault();
    over(true);
  });
  document.addEventListener("dragleave", (e) => !e.relatedTarget && over(false));
  document.addEventListener("drop", (e) => {
    e.preventDefault();
    over(false);
    const [file] = e.dataTransfer.files;
    if (file) open(file);
  });
  for (const setting of ["control", "units", "stock", "tools", "cell"]) {
    for (const event of ["input", "change"]) $(setting).addEventListener(event, changed);
  }
  $("convert").addEventListener("click", convert);
  $("demo").addEventListener("click", demo);
  $("cancel").addEventListener("click", () => converter.stop());
  $("save-stl").addEventListener("click", () => save(STL, ".stl", "model/stl"));
  $("save-design").addEventListener("click", () => save(DESIGN, ".solidcraft", "application/json"));
  for (const what of ["part", "feed", "rapid"]) {
    $(`show-${what}`).addEventListener("change", (e) => {
      if (!view) return;
      view.show[what] = e.target.checked;
      view.draw();
    });
  }
  for (const b of document.querySelectorAll("[data-look]")) {
    b.addEventListener("click", () => view?.look(b.dataset.look));
  }
}

async function start() {
  $("plugin").href = PLUGIN_URL;
  listen();
  try {
    view = new View($("view"));
  } catch (e) {
    $("view").hidden = true;
    $("no-view").hidden = false;
    $("no-view").textContent = `No 3D view: ${e.message}. The downloads still work.`;
  }
  try {
    const { about } = await converter.ask({ what: "about" });
    maxBytes = about.max_program_bytes;
    for (const c of about.controls) {
      const o = element("option", "", NAMES[c] ?? c);
      o.value = c;
      $("control").append(o);
    }
    $("limits").replaceChildren(...about.limits.map((l) => element("li", "", l)));
    $("version").textContent = `nc2sc ${about.version}, commit ${about.commit}`;
    status("Ready. Drop a program, or try the demo.");
    busy(false);
  } catch (e) {
    status(`The converter did not load: ${e.message}`, true);
  }
}

start();
