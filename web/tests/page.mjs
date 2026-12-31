// Tests the built page with Node, no browser: the WebAssembly module through the page's own glue,
// the demo's numbers against examples/part4/README.md, the files that the page saves, and that the
// page names nothing from another site. Usage: node web/tests/page.mjs <built page> [folder to
// save the demo's files in]. Original code, no packages.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFile, readdir, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";

import "./text.mjs";

const dir = resolve(process.argv[2] ?? "target/web-page");
const save = process.argv[3];
const { DESIGN, PART, PATH, STL, load } = await import(pathToFileURL(join(dir, "glue.js")));
const { Camera } = await import(pathToFileURL(join(dir, "camera.js")));
const { facts, verdict } = await import(pathToFileURL(join(dir, "report.js")));
const module = await WebAssembly.compile(await readFile(join(dir, "nc2sc_web.wasm")));
const converter = await load(module);

test("the module has no imports: it cannot reach the network or the page", () => {
  assert.deepEqual(WebAssembly.Module.imports(module), []);
});

test("the demo gives the numbers of its README, and both files", async () => {
  const app = await readFile(join(dir, "app.js"), "utf8");
  const demo = /file: "(.*?)", control: "(.*?)", stock: "(.*?)", drill: "(.*?)", spot: "(.*?)"/;
  const [, file, control, stock, drill, spot] = app.match(demo);
  const readme = await readFile(new URL("../../examples/part4/README.md", import.meta.url), "utf8");
  assert.ok(readme.includes(`--stock ${stock}`) && readme.includes(`--control ${control}`));
  assert.ok(readme.includes(`--drill-angle ${drill} --spot-angle ${spot}`));
  // The page's own defaults are the demo's angles.
  const html = await readFile(join(dir, "index.html"), "utf8");
  assert.ok(html.includes(`id="drill-angle" type="text" inputmode="decimal" autocomplete="off" value="${drill}"`));
  assert.ok(html.includes(`id="spot-angle" type="text" inputmode="decimal" autocomplete="off" value="${spot}"`));
  // The first line that the README prints is the run with the angles.
  const [, errors, warnings] = readme.match(/part4-cut\.nc: (\d+) errors, (\d+) warnings/);

  const started = performance.now();
  const program = await readFile(join(dir, file));
  const options = { control, stock, drill_angle: Number(drill), spot_angle: Number(spot) };
  const done = converter.convert(file, options, program);
  assert.equal(done.ok, true, done.error);
  console.log(`demo: ${Math.round(performance.now() - started)} ms`);
  const { details, summary } = done.report;
  console.log(summary);
  assert.deepEqual([details.errors, details.warnings], [Number(errors), Number(warnings)]);
  assert.equal(details.operations.length, 26);
  // One warning names every tool with an assumed angle, and the details list them all (#54).
  const assumed = done.report.items.filter((i) => i.code === "assumed-angle").map((i) => i.message);
  assert.equal(assumed.length, 1);
  assert.ok(assumed[0].includes("drill 118 degrees: T4;"), assumed[0]);
  assert.ok(assumed[0].includes("spot drill 90 degrees: T231."), assumed[0]);
  assert.deepEqual(
    details.run.assumed_angles.map((a) => [a.tool, a.kind, a.angle_deg]),
    [[4, "drill", 118], [231, "spot drill", 90]],
  );
  // The tap is read from its comment and is good (#59): no error, one warning.
  const failed = done.report.items.filter((i) => i.severity === "degraded").map((i) => i.message);
  assert.equal(failed.length, 0, JSON.stringify(failed));
  const threads = done.report.items.filter((i) => i.code === "thread-not-shown").map((i) => i.message);
  assert.equal(threads.length, 1, JSON.stringify(threads));
  assert.ok(threads[0].startsWith("T51: 1 threads"), threads[0]);
  // Without the angles the drills are errors, as on the command line.
  const strict = converter.convert(file, { control, stock }, program);
  const [, strictErrors] = readme.match(/assumes no angle\. It prints:\s+```\s+part4-cut\.nc: (\d+) errors/);
  assert.equal(strict.report.details.errors, Number(strictErrors));
  assert.equal(converter.convert(file, { control, stock, drill_angle: 180 }, program).ok, false);
  converter.convert(file, options, program);

  const part = converter.output(PART);
  assert.equal(part.length % 48, 0); // whole triangles of three 16-byte vertices
  const path = converter.output(PATH);
  assert.equal(path.length, details.run.moves * 24);
  assert.ok(done.feed_vertices > 0 && done.feed_vertices < path.length / 12);

  const stl = converter.output(STL);
  const triangles = new DataView(stl.buffer).getUint32(80, true);
  assert.equal(stl.length, 84 + 50 * triangles);
  assert.equal(triangles, part.length / 48);

  const bytes = converter.output(DESIGN);
  const design = JSON.parse(new TextDecoder().decode(bytes));
  assert.match(design.format, /^solidcraft\/\d+$/);
  assert.equal(design.features[0].type, "mesh_import");
  assert.equal(design.features[0].meshes[0].triangles.length, triangles * 3);
  assert.equal(design.timeline_groups.length, 26);
  console.log(`STL ${stl.length} bytes, design ${bytes.length} bytes`);
  if (save) {
    await writeFile(join(save, "part4-cut.stl"), stl);
    await writeFile(join(save, "part4-cut.sc"), bytes);
  }
});

test("the design of a long program is small enough for SolidCraft to open (#151)", async () => {
  const script = new URL("../../plugin/ci/surface.sh", import.meta.url).pathname;
  const program = execFileSync("sh", [script], { maxBuffer: 64 << 20 });
  const options = { control: "linuxcnc", stock: "100,100,20", tools: "T1 ball 3" };
  const started = performance.now();
  const done = converter.convert("surface.nc", options, new Uint8Array(program));
  assert.equal(done.ok, true, done.error);
  const { details, items } = done.report;
  assert.equal(details.run.moves, 240_003);
  // At most half of what SolidCraft allows, with the 8 MiB for all but the part and the path.
  assert.ok(details.design.update_mib + 8 <= details.design.update_mib_allowed / 2, `${details.design.update_mib}`);
  assert.ok(items.some((i) => i.code === "part-coarsened"));
  // The view still draws every move.
  assert.equal(converter.output(PATH).length, 240_003 * 24);
  const [stl, design] = [converter.output(STL), converter.output(DESIGN)];
  console.log(`long program: ${Math.round(performance.now() - started)} ms, design ${design.length} bytes`);
  assert.ok(design.length > 0 && design.length < 30e6, `${design.length}`);
  if (save) {
    await writeFile(join(save, "surface.stl"), stl);
    await writeFile(join(save, "surface.sc"), design);
  }
});

test("a refused program gives its reason, and the next one converts", () => {
  const text = (s) => new TextEncoder().encode(s);
  const refused = converter.convert("a.nc", { control: "haas" }, text("hello"));
  assert.equal(refused.ok, false);
  assert.match(refused.error, /no tool moves/);
  assert.equal(converter.output(STL).length, 0);
  assert.match(converter.convert("a.nc", { control: "haas", stock: "1,2" }, text("")).error, /stock/);
  const slot = "G21 G90\nT1 M6\nS1000 M3\nG0 X0. Y0. Z5.\nG1 Z-1. F100.\nX10.\nM30\n";
  const done = converter.convert("a.nc", { control: "haas", tools: "1 flat 4" }, text(slot));
  assert.equal(done.ok, true, done.error);
  assert.equal(done.report.details.errors, 0);
});

test("a program over the limit is refused before it is copied", () => {
  const { max_program_bytes: max } = converter.about();
  const done = converter.convert("big.nc", {}, new Uint8Array(max + (64 << 10) + 1));
  assert.deepEqual(done, { ok: false, error: "the program is too large" });
});

test("a program with 101 operations is shown with 101, not the 100 listed (#49)", () => {
  let text = "G21 G90\nT1 M6\nS1000 M3\n";
  for (let k = 0; k < 101; k += 1) text += `(OPERATION ${k})\nG0 X0 Y0 Z5\nG1 Z-1. F100\n`;
  const options = { control: "haas", tools: "1 flat 4", stock: "-10,-10,-5,10,10,0" };
  const done = converter.convert("ops.nc", options, new TextEncoder().encode(`${text}M30\n`));
  assert.equal(done.ok, true, done.error);
  assert.equal(done.report.details.operations.length, 100);
  assert.equal(new Map(facts(done.report.details)).get("Operations"), "101");
});

test("errors are never shown as a good result", () => {
  assert.equal(verdict({ errors: 1, warnings: 0 }).className, "verdict bad");
  assert.match(verdict({ errors: 0, warnings: 0 }).text, /does not prove/);
});

test("the camera looks from where it says", () => {
  const camera = new Camera();
  camera.frame([0, 0, 0], [10, 10, 10], 20);
  const at = (p) => {
    const m = camera.matrix(1);
    return [0, 1, 2].map((i) => m[i] * p[0] + m[4 + i] * p[1] + m[8 + i] * p[2] + m[12 + i]);
  };
  camera.look("top");
  assert.ok(at([9, 5, 5])[0] > 0 && at([5, 9, 5])[1] > 0, "X to the right, Y up");
  assert.ok(at([5, 5, 10])[2] < at([5, 5, 0])[2], "the top is nearer");
  camera.look("front");
  assert.ok(at([9, 5, 5])[0] > 0 && at([5, 5, 9])[1] > 0, "X to the right, Z up");
  assert.ok(at([5, 0, 5])[2] < at([5, 10, 5])[2], "the front is nearer");
  for (const p of [[0, 0, 0], [10, 10, 10], [0, 10, 0]]) {
    assert.ok(at(p).every((v) => Math.abs(v) <= 1), "the stock fits");
  }
  const before = at([7, 5, 5]);
  camera.zoomAt(2, before[0], before[1]);
  assert.ok(Math.abs(at([7, 5, 5])[0] - before[0]) < 1e-6, "zoom keeps the point under the pointer");
});

test("the plugin link comes from one value, on GitHub or SolidCraft's site", async () => {
  const { PLUGIN_URL } = await import(pathToFileURL(join(dir, "config.js")));
  assert.match(new URL(PLUGIN_URL).href, /^https:\/\/(github\.com\/mkinney\/|solidcraft\.io\/|[\w-]+\.solidcraft\.io\/)/);
  const html = await readFile(join(dir, "index.html"), "utf8");
  assert.ok(html.includes('id="plugin"') && !html.includes(PLUGIN_URL));
});

test("the page says that the plugin is there and how to install it, with no version (#241)", async () => {
  const { PLUGIN_URL } = await import(pathToFileURL(join(dir, "config.js")));
  const html = await readFile(join(dir, "index.html"), "utf8");
  assert.doesNotMatch(html, /in\s+development/i);
  const said = (id) => html.match(new RegExp(`data-text="${id}">(.*?)</p>`, "s"))[1];
  const [plugin, install] = [said("page.plugin"), said("page.plugin_install")];
  assert.match(plugin, /free plugin/);
  assert.doesNotMatch(plugin + install, /will be|not yet|planned|coming|\d+\.\d+/i);
  // The link is the newest release of the repository that the reader pastes.
  const [, repository] = PLUGIN_URL.match(/^https:\/\/github\.com\/([\w-]+\/[\w-]+)\/releases\/latest$/) ?? [];
  assert.ok(repository && install.includes(`<code>${repository}</code>`), PLUGIN_URL);
});

test("a strict policy, and nothing loaded from another site", async () => {
  const html = await readFile(join(dir, "index.html"), "utf8");
  const [, policy] = html.match(/Content-Security-Policy" content="(.*?)"/);
  assert.ok(policy.startsWith("default-src 'none';"));
  assert.doesNotMatch(policy, /unsafe-inline|'unsafe-eval'|https?:|\*|data:|blob:/);
  // Each source, word by word: only 'self' and 'none', and 'wasm-unsafe-eval' in script-src only
  // (the module is compiled; no JavaScript is ever evaluated from text).
  const directives = policy.split(";").map((d) => d.trim().split(/\s+/));
  for (const [name, ...sources] of directives) {
    const allowed = name === "script-src" ? ["'self'", "'wasm-unsafe-eval'"] : ["'self'", "'none'"];
    assert.deepEqual(sources.filter((s) => !allowed.includes(s)), [], name);
  }
  const script = directives.find(([name]) => name === "script-src");
  assert.deepEqual(script, ["script-src", "'self'", "'wasm-unsafe-eval'"]);
  assert.doesNotMatch(html, /<script(?![^>]*\ssrc=)|\son\w+=|\sstyle=/, "no inline code or styles");
  const loads = [...html.matchAll(/<(?:script|link|img|iframe)[^>]*?(?:src|href)="(.*?)"/g)].map((m) => m[1]);
  assert.deepEqual(loads.map((l) => l.replace(/\?v=[\w.-]+$/, "")).sort(), ["app.js", "design.webp", "icon.svg", "part.webp", "program.svg", "style.css"]);
  const names = await readdir(dir);
  for (const name of names.filter((n) => /\.(js|css)$/.test(n) && n !== "config.js")) {
    const text = await readFile(join(dir, name), "utf8");
    assert.doesNotMatch(text, /https?:\/\/|XMLHttpRequest|sendBeacon|WebSocket|EventSource|innerHTML|localStorage|document\.cookie|@import/, name);
    // Only the module and the demo are fetched.
    const allowed = { "app.js": 1, "converter.js": 1 }[name] ?? 0;
    assert.equal((text.match(/\bfetch\(/g) ?? []).length, allowed, `${name}: fetch`);
  }
});

test("the pictures at the top are small, keep their place, and show lines of the demo", async () => {
  const html = await readFile(join(dir, "index.html"), "utf8");
  const pictures = [...html.matchAll(/<img [^>]*>/g)].map((m) => m[0]);
  assert.equal(pictures.length, 3);
  for (const tag of pictures) assert.match(tag, / width="320" height="200" alt="[^"]{20,}"/);
  const files = await Promise.all(["program.svg", "part.webp", "design.webp"].map((n) => readFile(join(dir, n))));
  const bytes = files.reduce((sum, f) => sum + f.length, 0);
  assert.ok(bytes < 150_000, `${bytes} bytes`);
  const lines = [...files[0].toString().matchAll(/<text [^>]*>(.*?)<\/text>/g)].map((m) => m[1]);
  const program = (await readFile(join(dir, "part4-cut.nc"), "utf8")).split(/\r?\n/);
  assert.deepEqual(lines, program.slice(12, 20));
});

test("every file that the page loads has the version of its build, so that no old one is used", async () => {
  const names = await readdir(dir);
  const versions = new Set();
  for (const page of names.filter((n) => n === "index.html" || n.endsWith(".js"))) {
    const text = await readFile(join(dir, page), "utf8");
    for (const [whole, , name, version] of text.matchAll(/(["'`])(?:\.\/)?([\w-]+\.(?:js|css|svg|webp|wasm))(?:\?v=([\w.-]+))?\1/g)) {
      assert.ok(names.includes(name), `${page} loads ${name}`);
      assert.ok(version, `${page}: ${whole} has no version`);
      versions.add(version);
    }
  }
  assert.deepEqual([...versions], [converter.about().commit], "the commit that the module was built from");
});
