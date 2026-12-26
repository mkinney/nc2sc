// The nc2sc page (#23): takes a program, has the worker convert it, and shows and saves the result.
// The program stays in this tab: the only requests are for this site's own files. Original code.

import { PLUGIN_URL } from "./config.js";
import { Converter } from "./converter.js";
import { DESIGN, STL } from "./glue.js";
import { element, own, showReport } from "./report.js";
import { localize, text } from "./text.js";
import { showTime } from "./time.js";
import { View } from "./view.js";

const $ = (id) => document.getElementById(id);
const converter = new Converter("nc2sc_web.wasm");
const NAMES = {
  fanuc: "FANUC",
  haas: "Haas",
  linuxcnc: "LinuxCNC",
  tormach: "Tormach PathPilot",
  centroid: "Centroid CNC12",
  grbl: "Grbl 1.1",
  grblhal: "grblHAL",
  mach3: "Mach3",
  mach4: "Mach4",
  mazak: "Mazak EIA/ISO",
  okuma: "Okuma OSP",
  sinumerik: "Siemens SINUMERIK 828D",
};
// Test part 4 as its README runs it (examples/part4/README.md): 4 x 2.5 x 0.75 in of stock, with
// G54 at the centre of its top, and the usual drill angles (#54).
const DEMO = { file: "part4-cut.nc", control: "tormach", stock: "-50.8,-31.75,-19.05,50.8,31.75,0", drill: "118", spot: "90" };
const ANGLES = { drill_angle: ["drill-angle", text("angle.drill")], spot_angle: ["spot-angle", text("angle.spot")] };

let maxBytes = 16 * 1024 * 1024; // the converter's own limit replaces it
let program = null; // {name, bytes}
// The job in progress (reading a file, loading the demo or converting), as its AbortController.
// This is the page's one guard against stale answers: whatever makes a job stale (another job,
// another program, a setting, Cancel) aborts it, and each job checks its signal after each await,
// so that an old answer never changes the program, the settings, the result or the status.
let job = null;
let shown = null; // the name of the program whose result is on the page, and is saved
let view = null;

function status(message, bad = false) {
  $("status").textContent = message;
  $("status").classList.toggle("bad", bad);
}

function busy(on) {
  $("cancel").hidden = !on;
  $("convert").disabled = on || !program;
  $("demo").disabled = on;
}

// Starts a job: the one before it is aborted. Returns the new job's signal.
function begin() {
  stop(text("cancelled.another_job"));
  job = new AbortController();
  busy(true);
  return job.signal;
}

// Aborts the job in progress, if any; its awaits then find their signal aborted.
function stop(why) {
  if (!job) return;
  job.abort(new Error(why));
  job = null;
  busy(false);
}

// The job of this signal is done, unless it was aborted (then another job may be in progress).
function finish(signal) {
  if (signal.aborted) return;
  job = null;
  busy(false);
}

// The program or a setting changed: the result on the page, and a job that is not done, are of
// the old ones. Both go, so that no result is ever shown or saved under another program's name.
function forget() {
  stop(text("cancelled.changed"));
  shown = null;
  $("result").hidden = true;
  view?.clear();
}

// The tool change field: empty takes the assumed time (null), else 0 or more seconds.
export function toolChange(given) {
  const t = given.trim();
  if (!t) return null;
  const v = Number(t);
  if (!Number.isFinite(v) || v < 0) throw new Error(text("time.change_wrong"));
  return v;
}

// An angle field, checked as the converter checks it: empty assumes nothing (null), else a number
// above 0 and below 180. Throws with what is wrong.
export function angle(given, name) {
  const t = given.trim();
  if (!t) return null;
  const v = Number(t);
  if (!Number.isFinite(v) || v <= 0 || v >= 180) throw new Error(text("angle.wrong", { name }));
  return v;
}

function options() {
  const o = { control: $("control").value, units: $("units").value, stock: $("stock").value };
  o.tools = $("tools").value;
  o.cell_mm = Number($("cell").value);
  o.rapid = $("rapid").value;
  o.tool_change_s = toolChange($("tool-change").value);
  for (const [key, [id, name]] of Object.entries(ANGLES)) o[key] = angle($(id).value, name);
  return o;
}

async function convert() {
  if (!program) return;
  forget();
  if (!$("control").value) {
    status(text("status.choose_control", { program: program.name }));
    busy(false);
    $("control").focus();
    return;
  }
  let opts;
  try {
    opts = options();
  } catch (e) {
    status(text("status.not_converted_setting", { error: e.message }), true);
    busy(false);
    return;
  }
  const { name, bytes } = program;
  const signal = begin();
  // Aborting the job stops the worker, and with it the conversion.
  const halt = () => converter.stop(signal.reason.message);
  signal.addEventListener("abort", halt);
  status(text("status.converting", { program: name }));
  const started = performance.now();
  try {
    const done = await converter.ask({ what: "convert", name, options: opts, program: bytes }, [], signal);
    if (signal.aborted) return;
    if (!done.ok) {
      status(text("status.not_converted", { error: done.error }), true);
      return;
    }
    show(done, name);
    const seconds = ((performance.now() - started) / 1000).toFixed(1);
    status(text("status.converted", { program: name, seconds }));
  } catch (e) {
    if (!signal.aborted) status(e.message, true);
  } finally {
    signal.removeEventListener("abort", halt);
    finish(signal);
  }
}

function show(done, name) {
  shown = name;
  $("result").hidden = false;
  showReport($("report"), done.report);
  showTime($("time"), done.report.details);
  const stock = done.report.details.stock_mm;
  view?.set({ part: done.part, path: done.path, feeds: done.feed_vertices, stock });
}

async function open(file) {
  if (file.size > maxBytes) {
    status(text("status.too_large", { program: file.name, limit: maxBytes >> 20 }), true);
    return;
  }
  const signal = begin();
  status(text("status.reading", { program: file.name }));
  let bytes;
  try {
    bytes = new Uint8Array(await file.arrayBuffer());
  } catch (e) {
    if (!signal.aborted) status(text("status.not_read", { program: file.name, error: e.message }), true);
    finish(signal);
    return;
  }
  if (signal.aborted) return; // another file, the demo, a setting or Cancel came first
  finish(signal);
  program = { name: file.name, bytes };
  $("file-name").textContent = file.name;
  await convert();
}

async function demo() {
  const signal = begin();
  status(text("status.loading_demo"));
  // The button is at the top of the page: on a phone the status and the result are below the fold.
  $("status").scrollIntoView({ block: "center" });
  try {
    const response = await fetch(DEMO.file, { signal });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const bytes = new Uint8Array(await response.arrayBuffer());
    if (signal.aborted) return; // another file, a setting or Cancel came first
    $("control").value = DEMO.control;
    $("stock").value = DEMO.stock;
    $("units").value = "program";
    $("tools").value = "";
    $("cell").value = "0.1";
    $("drill-angle").value = DEMO.drill;
    $("spot-angle").value = DEMO.spot;
    program = { name: DEMO.file, bytes };
    $("file-name").textContent = DEMO.file;
  } catch (e) {
    if (!signal.aborted) status(text("status.demo_failed", { error: e.message }), true);
    finish(signal);
    return;
  }
  finish(signal);
  await convert();
  if (shown === DEMO.file) $("result").scrollIntoView();
}

// The worker answers in order, so the bytes are those of the result on the page when it was
// clicked, and so is the name. A late answer is still a true one, so a save is not a job.
async function save(kind, extension, type) {
  if (!shown) return;
  const name = `${shown.replace(/\.[^.]*$/, "") || "program"}${extension}`;
  try {
    const { bytes } = await converter.ask({ what: "output", kind });
    if (!bytes.length) throw new Error(text("save.too_large"));
    const url = URL.createObjectURL(new Blob([bytes], { type }));
    const a = element("a");
    a.href = url;
    a.download = name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 60_000);
  } catch (e) {
    status(text("status.not_saved", { file: name, error: e.message }), true);
  }
}

function changed() {
  if (!job && shown === null) return;
  forget();
  status(program ? text("status.changed", { program: program.name }) : text("status.changed_no_program"));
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
  for (const setting of ["control", "units", "stock", "tools", "cell", "drill-angle", "spot-angle", "rapid", "tool-change"]) {
    for (const event of ["input", "change"]) $(setting).addEventListener(event, changed);
  }
  $("convert").addEventListener("click", convert);
  $("demo").addEventListener("click", demo);
  $("cancel").addEventListener("click", () => {
    stop(text("cancelled"));
    status(text("cancelled"));
  });
  $("save-stl").addEventListener("click", () => save(STL, ".stl", "model/stl"));
  $("save-design").addEventListener("click", () => save(DESIGN, ".sc", "application/json"));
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
  localize();
  $("plugin").href = PLUGIN_URL;
  listen();
  try {
    view = new View($("view"));
  } catch (e) {
    $("view").hidden = true;
    $("no-view").hidden = false;
    $("no-view").textContent = text("view.none", { error: e.message });
  }
  try {
    const { about } = await converter.ask({ what: "about" });
    maxBytes = about.max_program_bytes;
    for (const c of about.controls) {
      const o = element("option", "", own(NAMES, c) ?? c);
      o.value = c;
      $("control").append(o);
    }
    $("limits").replaceChildren(...about.limits.map((l) => element("li", "", l)));
    $("version").textContent = text("version", { version: about.version, commit: about.commit });
    // A program dropped while the converter loaded has its own status and job by now.
    if (!program && !job) {
      status(text("status.ready"));
      busy(false);
    }
  } catch (e) {
    status(text("status.no_converter", { error: e.message }), true);
  }
}

start();
