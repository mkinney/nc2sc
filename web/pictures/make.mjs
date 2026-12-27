// Makes the pictures at the top of the page, in headless Chrome, from real output only:
//   part.webp    the page's own 3D view of its example job (rapids hidden), as the visitor sees it
//   design.webp  SolidCraft's render of the design of the same job (plugin/docs/cover.png, made by
//                plugin/ci/pictures.py), without its caption and its background, which is made clear
// program.svg is not made here: its lines are lines of the example, and web/tests/page.mjs checks it.
// Usage: node web/pictures/make.mjs <built page> [chrome]. Original code, no packages.

import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { open, serve } from "../tests/chrome.mjs";

const [WIDTH, HEIGHT] = [640, 400]; // twice the size on the page
const here = (name) => new URL(name, import.meta.url);
const downloads = await mkdtemp(join(tmpdir(), "nc2sc-pictures-"));
const site = await serve(resolve(process.argv[2] ?? "target/web-page"), []);
const page = await open(process.argv[3] ?? "google-chrome", downloads);

async function save(name, url) {
  const [, data] = url.match(/^data:image\/webp;base64,(.+)$/);
  const bytes = Buffer.from(data, "base64");
  await writeFile(here(name), bytes);
  console.log(name, bytes.length, "bytes");
}

// The view turned to the camera of the SolidCraft render, so that the two show the same part alike.
const PART = `new Promise((done) => {
  const c = document.getElementById("view");
  Object.assign(c.style, { width: "${WIDTH / 2}px", height: "${HEIGHT / 2}px", border: "0" });
  document.getElementById("show-rapid").click();
  const at = (type, x, y) => c.dispatchEvent(new PointerEvent(type, { pointerId: 1, clientX: x, clientY: y, buttons: 1 }));
  c.setPointerCapture = () => {};
  at("pointerdown", 100, 100);
  at("pointermove", 96, 127);
  at("pointerup", 96, 127);
  c.dispatchEvent(new WheelEvent("wheel", { deltaY: -165, clientX: c.getBoundingClientRect().left + ${WIDTH / 4}, clientY: c.getBoundingClientRect().top + ${HEIGHT / 4} }));
  requestAnimationFrame(() => {
    document.getElementById("show-part").dispatchEvent(new Event("change"));
    requestAnimationFrame(() => done(c.toDataURL("image/webp", 0.8)));
  });
})`;

// The background is a grey that changes from row to row only. From the edges inwards, each pixel
// near the grey of its row is made clear; the part has a dark outline, where this stops.
const DESIGN = (png) => `(async () => {
  const bytes = Uint8Array.from(atob("${png}"), (c) => c.charCodeAt(0));
  const image = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
  const [w, h] = [image.width, 720];
  const big = new OffscreenCanvas(w, h);
  const ctx = big.getContext("2d");
  ctx.drawImage(image, 0, 0);
  const data = ctx.getImageData(0, 0, w, h);
  const p = data.data;
  const clear = new Uint8Array(w * h);
  const near = (i) => [0, 1, 2].every((k) => Math.abs(p[4 * i + k] - p[4 * (i - (i % w)) + k]) < 10);
  const next = [];
  for (let y = 0; y < h; y += 1) next.push(y * w, y * w + w - 1);
  for (let x = 0; x < w; x += 1) next.push(x, (h - 1) * w + x);
  while (next.length) {
    const i = next.pop();
    if (clear[i] || !near(i)) continue;
    clear[i] = 1;
    const x = i % w;
    if (x > 0) next.push(i - 1);
    if (x < w - 1) next.push(i + 1);
    if (i >= w) next.push(i - w);
    if (i < w * (h - 1)) next.push(i + w);
  }
  clear.forEach((c, i) => { if (c) p[4 * i + 3] = 0; });
  ctx.putImageData(data, 0, 0);
  const small = document.createElement("canvas");
  Object.assign(small, { width: ${WIDTH}, height: ${HEIGHT} });
  const s = small.getContext("2d");
  s.imageSmoothingQuality = "high";
  const [cw, ch] = [1120, 700]; // the part with a small margin
  s.drawImage(big, 40, 41, cw, ch, 0, 0, ${WIDTH}, ${HEIGHT});
  return small.toDataURL("image/webp", 0.85);
})()`;

try {
  await page.send("Emulation.setDeviceMetricsOverride", { width: 1200, height: 900, deviceScaleFactor: 2, mobile: false });
  await page.send("Page.navigate", { url: site.url });
  await page.until(`document.getElementById("status")?.textContent.includes("Ready.")`);
  await page.run(`document.getElementById("demo").click()`);
  await page.until(`document.getElementById("status").textContent.includes("Converted part4-cut.nc")`);
  await save("part.webp", await page.run(PART));
  const cover = await readFile(here("../../plugin/docs/cover.png"));
  await save("design.webp", await page.run(DESIGN(cover.toString("base64"))));
} finally {
  site.close();
  await page.close();
  await rm(downloads, { recursive: true, force: true });
}
