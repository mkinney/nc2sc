// The page at the old address (#198), in headless Chrome: it leads to the new address with the same file, query and
// hash, and without a script to its start. Both hosts are answered here, so nothing goes to the network.
// Usage: node web/tests/moved.mjs <folder that GitHub Pages serves> [chrome]. Original code, no packages.

import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { open, sleep } from "./chrome.mjs";

const OLD = "https://mkinney.github.io/nc2sc/";
const NEW = "https://labs.craftydevs.org/nc2sc/";
const [dir, chrome = "google-chrome"] = process.argv.slice(2);
const html = await readFile(join(dir, "index.html"), "utf8");
assert.equal(await readFile(join(dir, "404.html"), "utf8"), html, "404.html is the same page");
const script = html.match(/<script>([^<]*)<\/script>/)[1];
const hash = createHash("sha256").update(script).digest("base64");
assert.ok(html.includes(`script-src 'sha256-${hash}'`), `the policy must name the script: sha256-${hash}`);

const downloads = await mkdtemp(join(tmpdir(), "nc2sc-moved-"));
const page = await open(chrome, downloads);
try {
  await page.send("Fetch.enable", { patterns: [{ urlPattern: "*" }] });
  // Opens an old address and returns the address where the browser stops.
  const follow = async (address) => {
    page.events.length = 0;
    // Not awaited: Chrome answers only after the request below is served.
    page.send("Page.navigate", { url: address }).catch(() => {});
    let arrived = 0;
    for (const end = Date.now() + 30_000; Date.now() < end && arrived < 5; await sleep(50)) {
      for (const { method, params } of page.events.splice(0)) {
        if (method !== "Fetch.requestPaused") continue;
        const { url } = params.request;
        const old = url.startsWith(OLD);
        assert.ok(old || url.startsWith(NEW), `a request to ${url}`);
        const body = old ? html : '<!doctype html><title>new</title><link rel="icon" href="data:,">';
        const start = url.split("?")[0] === OLD;
        await page.send("Fetch.fulfillRequest", { requestId: params.requestId, responseCode: old && !start ? 404 : 200,
          responseHeaders: [{ name: "content-type", value: "text/html; charset=utf-8" }],
          body: Buffer.from(body).toString("base64") });
      }
      // While Chrome goes from one host to the other there is no page to ask for a moment: look again.
      const history = await page.send("Page.getNavigationHistory").catch(() => null);
      if (!history) continue;
      const now = history.entries[history.currentIndex];
      // The title shows that the new page has loaded; five looks, so that it stays there.
      if (now.url.startsWith(NEW) && now.title === "new") arrived += 1;
      if (arrived === 5) return now.url;
    }
    throw new Error(`${address} leads nowhere in 30 s`);
  };
  for (const rest of ["", "?a=1&b=%20x#part=2", "#only", "style.css?v=1", "a/b.html#c"]) {
    assert.equal(await follow(OLD + rest), NEW + rest);
  }
  await page.send("Emulation.setScriptExecutionDisabled", { value: true });
  assert.equal(await follow(OLD), NEW);
  assert.equal(await follow(`${OLD}a/b.html`), NEW);
} finally {
  await page.close();
  await rm(downloads, { recursive: true, force: true });
}
console.log("moved: the old address leads to the new one, with and without a script");
