// Headless Chrome for the smoke test: a file server for the built page that logs each request, the
// browser with a fresh profile, and one page over the DevTools protocol (Google's public debugging
// interface). Adapted from CamCraftLabs crates/machinability-web/web/chrome.mjs and
// crates/nclint-web/web/smoke-server.mjs (Apache-2.0). No packages: Node 22 or newer.

import { spawn } from "node:child_process";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";

export const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".webp": "image/webp",
  ".wasm": "application/wasm",
};

// Serves the files of `dir` under /nc2sc/, as GitHub Pages does. `log` gets "METHOD path bytes".
export async function serve(dir, log) {
  const server = createServer(async (req, res) => {
    let sent = 0;
    for await (const chunk of req) sent += chunk.length;
    log.push(`${req.method} ${req.url} ${sent}`);
    const name = req.url.match(/^\/nc2sc\/([\w.-]*)(?:\?v=[\w.-]+)?$/)?.[1];
    const file = name === "" ? "index.html" : name;
    try {
      if (!file || file.startsWith(".")) throw new Error("not a file of the page");
      const body = await readFile(join(dir, file));
      res.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" });
      res.end(body);
    } catch {
      res.writeHead(404);
      res.end("not found");
    }
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  return { url: `http://127.0.0.1:${server.address().port}/nc2sc/`, close: () => server.close() };
}

async function start(chrome, downloads) {
  const profile = await mkdtemp(join(tmpdir(), "nc2sc-smoke-"));
  const flags = ["--headless", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--no-first-run",
    "--no-default-browser-check", "--disable-dev-shm-usage", "--use-angle=swiftshader",
    "--enable-unsafe-swiftshader", "--window-size=1200,1800", "about:blank"];
  const child = spawn(chrome, flags, { stdio: "ignore" });
  const gone = new Promise((done) => child.once("exit", done));
  const close = async () => {
    child.kill("SIGKILL");
    await gone;
    await rm(profile, { recursive: true, force: true, maxRetries: 5 }).catch(() => {});
  };
  for (let i = 0; i < 200 && child.exitCode === null; i += 1) {
    const text = await readFile(join(profile, "DevToolsActivePort"), "utf8").catch(() => "");
    const port = Number.parseInt(text, 10);
    if (port > 0) return { port, close, downloads };
    await sleep(100);
  }
  await close();
  return null;
}

// Opens a browser with one page. On a CI runner the first start sometimes hangs, so it tries twice.
export async function open(chrome, downloads) {
  const browser = (await start(chrome, downloads)) ?? (await start(chrome, downloads));
  if (!browser) throw new Error("Chrome did not open its DevTools port (2 starts)");
  const targets = await (await fetch(`http://127.0.0.1:${browser.port}/json/list`)).json();
  const ws = new WebSocket(targets.find((t) => t.type === "page").webSocketDebuggerUrl);
  await new Promise((ok, fail) => {
    ws.addEventListener("open", ok, { once: true });
    ws.addEventListener("error", () => fail(new Error("DevTools socket")), { once: true });
  });
  const waiting = new Map();
  const events = [];
  let id = 0;
  ws.addEventListener("message", ({ data }) => {
    const m = JSON.parse(data);
    if (m.id === undefined) {
      events.push(m);
      return;
    }
    const { ok, fail } = waiting.get(m.id);
    waiting.delete(m.id);
    if (m.error) fail(new Error(m.error.message));
    else ok(m.result);
  });
  const send = (method, params = {}) =>
    new Promise((ok, fail) => {
      id += 1;
      waiting.set(id, { ok, fail });
      ws.send(JSON.stringify({ id, method, params }));
    });
  await send("Browser.setDownloadBehavior", { behavior: "allow", downloadPath: downloads, eventsEnabled: true });
  for (const domain of ["Page", "Runtime", "Log", "Network", "DOM"]) await send(`${domain}.enable`);
  // Runs an expression in the page and returns its value (promises are awaited).
  const run = async (expression) => {
    const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result.value;
  };
  const until = async (expression, ms = 60_000) => {
    for (const end = Date.now() + ms; Date.now() < end; await sleep(100)) {
      if (await run(expression)) return;
    }
    throw new Error(`not true in ${ms} ms: ${expression}; status: ${await run("document.getElementById('status')?.textContent")}`);
  };
  return { send, run, until, events, close: browser.close };
}
