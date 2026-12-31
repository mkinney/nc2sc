// Smoke test of the built page in headless Chrome (CI): the demo, a chosen file, the 3D view, the
// two downloads, Cancel, a phone width, the security policy, and that nothing is sent anywhere.
// Usage: node web/tests/smoke.mjs <built page> <folder for pictures and downloads> [chrome]
// Original code, no packages.

import assert from "node:assert/strict";
import { mkdir, readFile, rm, stat, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { open, serve, sleep } from "./chrome.mjs";

const [dir, out] = [resolve(process.argv[2]), resolve(process.argv[3])];
await mkdir(out, { recursive: true });
const requests = [];
const site = await serve(dir, requests);
const page = await open(process.argv[4] ?? "google-chrome", out);
const { send, run, until, events } = page;

const id = (name) => `document.getElementById(${JSON.stringify(name)})`;
const click = (name) => run(`${id(name)}.click()`);
const statusHas = (text) => until(`${id("status")}?.textContent.includes(${JSON.stringify(text)})`);

async function picture(name) {
  const { data } = await send("Page.captureScreenshot", { format: "png" });
  await writeFile(join(out, `${name}.png`), Buffer.from(data, "base64"));
}

// How many pixels of the view are drawn, and how many are the feed blue and the rapid red. Read in
// the frame that draws them.
const pixels = () => run(`new Promise((done) => {
  const c = ${id("view")};
  ${id("show-part")}.dispatchEvent(new Event("change"));
  requestAnimationFrame(() => {
    const gl = c.getContext("webgl");
    const p = new Uint8Array(c.width * c.height * 4);
    gl.readPixels(0, 0, c.width, c.height, gl.RGBA, gl.UNSIGNED_BYTE, p);
    const n = { drawn: 0, feed: 0, rapid: 0 };
    for (let i = 0; i < p.length; i += 4) {
      if (!p[i + 3]) continue;
      n.drawn += 1;
      if (p[i + 2] > 200 && p[i] < 80) n.feed += 1;
      if (p[i] > 180 && p[i + 1] < 110) n.rapid += 1;
    }
    done(n);
  });
})`);

async function downloaded(name) {
  const file = join(out, name);
  for (let i = 0; i < 300; i += 1) {
    const size = await stat(file).then((s) => s.size, () => 0);
    if (size) {
      await sleep(300);
      if ((await stat(file)).size === size) return readFile(file);
    }
    await sleep(100);
  }
  throw new Error(`${name} was not downloaded`);
}

async function choose(path) {
  const { root } = await send("DOM.getDocument");
  const { nodeId } = await send("DOM.querySelector", { nodeId: root.nodeId, selector: "#file" });
  await send("DOM.setFileInputFiles", { nodeId, files: [path] });
}

try {
  await send("Page.addScriptToEvaluateOnNewDocument", {
    source: "window.blocked = []; document.addEventListener('securitypolicyviolation', (e) => window.blocked.push(e.violatedDirective + ' ' + e.blockedURI));",
  });
  await send("Page.navigate", { url: site.url });
  await statusHas("Ready.");
  assert.equal(await run(`${id("control")}.options.length`), 13);
  assert.ok((await run(`${id("limits")}.children.length`)) >= 8, "the limits are listed");
  assert.match(await run(`${id("version")}.textContent`), /^nc2sc \d+\.\d+\.\d+, commit [0-9a-f]{12}$/);
  assert.ok(await run(`!!document.querySelector('a[href$="docs/REPORTING.md"]')`));
  assert.match(await run(`${id("plugin")}.href`), /^https:.*\/releases\/latest$/);

  // The pictures at the top: drawn, with their place kept before they load, and without scrolling,
  // both ways to start are in view on a laptop, and the first one on a phone with any system font.
  const drawn = `[...document.querySelectorAll(".steps img")].map((i) => i.complete && i.naturalWidth > 0 && i.offsetHeight / i.offsetWidth)`;
  await until(`${drawn}.every(Boolean)`);
  const ratios = await run(drawn);
  assert.ok(ratios.length === 3 && ratios.every((r) => Math.abs(r - 0.625) < 0.01), JSON.stringify(ratios));
  for (const [name, width, height, start] of [["laptop", 1200, 800, "#demo"], ["phone", 390, 844, "label.button"]]) {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: name === "phone" });
    await sleep(300);
    const end = await run(`document.querySelector("${start}").getBoundingClientRect().bottom`);
    assert.ok(end <= height, `${start} ends at ${end} px on a ${name}`);
    await picture(`top-${name}`);
  }
  // The words about the plugin (#241), on a phone and on a wide screen.
  for (const [width, height] of [[390, 844], [1280, 800]]) {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: width === 390 });
    await run(`${id("plugin")}.closest("section").scrollIntoView({ block: "center" })`);
    await sleep(300);
    const wide = await run("document.documentElement.scrollWidth");
    assert.ok(wide <= width, `the page is ${wide} px wide at ${width} px`);
    await picture(`plugin-${width}`);
  }
  await run("scrollTo(0, 0)");
  await send("Emulation.clearDeviceMetricsOverride");

  // The demo.
  await click("demo");
  await statusHas("Converted part4-cut.nc");
  console.log(await run(`${id("status")}.textContent`));
  // The usual drill angles (#54): the drill and the spot drill are cut, and each is a warning;
  // the thread of the tap is not shown, a warning (#59).
  assert.match(await run(`${id("report")}.textContent`), /No errors, 32 warnings/);
  // Where the time goes (#21): 26 operations and 8 tools, each a row under its headings.
  assert.match(await run(`${id("time")}.textContent`), /Estimated time: \d+:\d\d.*Rapids at 10000 mm\/min \(assumed/);
  assert.equal(await run(`${id("time")}.querySelectorAll("table")[1].rows.length`), 27);
  const shown = await pixels();
  console.log("pixels", shown);
  assert.ok(shown.drawn > 50_000 && shown.feed > 500 && shown.rapid > 100, JSON.stringify(shown));
  await picture("demo");
  await click("show-feed");
  await click("show-rapid");
  const part = await pixels();
  assert.ok(part.drawn > 50_000 && part.feed === 0 && part.rapid === 0, JSON.stringify(part));
  await picture("demo-part");
  await run(`document.querySelector('[data-look="top"]').click()`);
  await sleep(200);
  await picture("demo-top");
  await click("show-feed");
  await click("show-rapid");
  await click("save-stl");
  const stl = await downloaded("part4-cut.stl");
  assert.equal(stl.length, 84 + 50 * stl.readUInt32LE(80));
  await click("save-design");
  const design = JSON.parse(await downloaded("part4-cut.sc"));
  assert.equal(design.timeline_groups.length, 26);
  await run(`${id("time")}.scrollIntoView()`);
  await sleep(200);
  await picture("demo-time");

  // A file of the user's: first without a control, then with one. Its name is shown (beside the
  // button and in the status) and must stay text: the markup is seen as text, and makes no element.
  const marker = "<img src=x onerror=window.injected=1>";
  const ownName = `own ${marker}.ngc`;
  const own = join(out, ownName);
  await writeFile(own, "G21 G90\nT1 M6\nS1000 M3\nG0 X0. Y0. Z5.\nG1 Z-2. F100.\nX30.\nM30\n");
  await run(`${id("control")}.value = ""; ${id("stock")}.value = ""; ${id("tools")}.value = "1 flat 6"`);
  await choose(own);
  await statusHas(`${ownName} is loaded. Choose the control`);
  assert.equal(await run(`${id("file-name")}.textContent`), ownName);
  assert.equal(await run(`${id("result")}.hidden`), true, "the demo's result is gone");
  await run(`${id("control")}.value = "linuxcnc"`);
  await click("convert");
  await statusHas(`Converted ${ownName}`);
  assert.match(await run(`${id("report")}.textContent`), /a guess from the toolpath/);
  assert.equal(await run("document.querySelectorAll('img:not(.steps img)').length"), 0, "no element from the name");
  assert.equal(await run("window.injected"), undefined);

  // A program that cannot be converted, then Cancel, then the page still works. The converter's own
  // message names the file, and that name stays text too.
  const badName = "bad <b id=injected>.nc"; // a file name has no "/", so no closing tag
  await writeFile(join(out, badName), "hello\n");
  await choose(join(out, badName));
  await statusHas(`Not converted: ${badName} has no tool moves`);
  assert.equal(await run(`document.getElementById("injected")`), null);
  await click("demo");
  await until(`!${id("cancel")}.hidden && ${id("status")}.textContent.startsWith("Converting")`);
  await click("cancel");
  await statusHas("Cancelled.");
  await click("demo");
  await statusHas("Converted part4-cut.nc");

  // A phone.
  await send("Emulation.setDeviceMetricsOverride", { width: 390, height: 844, deviceScaleFactor: 2, mobile: true });
  await sleep(300);
  const wide = await run("document.documentElement.scrollWidth");
  assert.ok(wide <= 390, `the page is ${wide} px wide on a 390 px phone`);
  await run(`${id("view")}.scrollIntoView()`);
  await sleep(200);
  await picture("phone");
  await run(`${id("time")}.scrollIntoView()`);
  await sleep(200);
  await picture("phone-time");
  const first = await run(`${id("time")}.querySelector("td").offsetWidth`);
  assert.ok(first >= 120, `the names in the time table have ${first} px: too narrow to read`);

  // Nothing was blocked so far, every request was a GET of the page's own files with no body, and
  // the policy stops a request to another site.
  assert.deepEqual(await run("window.blocked"), []);
  const names = ["", "app.js", "camera.js", "config.js", "converter.js", "design.webp", "en.js", "glue.js", "icon.svg", "nc2sc_web.wasm", "part.webp", "part4-cut.nc", "program.svg", "report.js", "style.css", "text.js", "time.js", "view.js", "worker.js"];
  // A file's only query is the version of this build: an address can carry nothing else out.
  const stamp = (await readFile(join(dir, "index.html"), "utf8")).match(/"app\.js(\?v=[\w.-]+)"/)[1];
  const plain = ["", "part4-cut.nc"];
  const seen = new Set(requests);
  const allowed = new Set(names.map((n) => `GET /nc2sc/${n}${plain.includes(n) ? "" : stamp} 0`));
  assert.deepEqual([...seen].filter((r) => !allowed.has(r)), [], "only the page's own files");
  const elsewhere = events
    .filter((e) => e.method === "Network.requestWillBeSent")
    .map((e) => e.params.request.url)
    .filter((u) => !u.startsWith(site.url) && !u.startsWith("blob:"));
  assert.deepEqual(elsewhere, []);
  const errors = events.filter(
    (e) => e.method === "Runtime.exceptionThrown" || (e.method === "Log.entryAdded" && e.params.entry.level === "error"),
  );
  assert.deepEqual(errors.map((e) => JSON.stringify(e.params)), []);
  await assert.rejects(run("fetch('https://example.invalid/')"));
  assert.match((await run("window.blocked")).join(), /connect-src https:\/\/example\.invalid/);
  await rm(own);
  console.log("smoke test passed");
} catch (e) {
  await picture("failed").catch(() => {});
  throw e;
} finally {
  site.close();
  await page.close();
}
