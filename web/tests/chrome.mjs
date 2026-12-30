// Headless Chrome for the smoke test: a file server for the built page that logs each request, the
// browser with a fresh profile, and one page over the DevTools protocol (Google's public debugging
// interface). Adapted from CamCraftLabs crates/machinability-web/web/chrome.mjs and
// crates/nclint-web/web/smoke-server.mjs (Apache-2.0); the end of the browser and the clean-up of old
// profiles are from pdf2sc (its PR 202). No packages: Node 22 or newer.

import { spawn } from "node:child_process";
import { mkdtemp, readdir, readFile, readlink, rename, rm, stat } from "node:fs/promises";
import { createServer } from "node:http";
import { hostname, tmpdir } from "node:os";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";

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

const PROFILE = "nc2sc-smoke-";
// Only the names that this file makes: the six characters of mkdtemp, and "-old" of a clean-up that was stopped.
const OURS = /^nc2sc-smoke-[A-Za-z0-9]{6}(-old)?$/;

// Whether a Chrome uses this profile: on Linux and macOS its mark is a link to "<computer>-<process number>".
// The number says nothing about a process of another computer, so such a mark counts as in use.
async function used(profile) {
  const mark = await readlink(join(profile, "SingletonLock")).catch(() => "");
  if (mark === "") return false;
  const dash = mark.lastIndexOf("-");
  const pid = Number(mark.slice(dash + 1));
  if (mark.slice(0, dash) !== hostname() || !(pid > 0)) return true;
  try {
    return process.kill(pid, 0);
  } catch (error) {
    return error.code === "EPERM";
  }
}

// Deletes the profiles that stayed when a computer or a whole session was stopped: older than an hour, and not in use.
async function clear() {
  for (const name of await readdir(tmpdir())) {
    if (!OURS.test(name)) continue;
    const profile = join(tmpdir(), name);
    const old = name.endsWith("-old") ? profile : `${profile}-old`;
    try {
      if (Date.now() - (await stat(profile)).mtimeMs < 3_600_000 || (await used(profile))) continue;
      if (old !== profile) await rename(profile, old); // Windows refuses this while a program has a file in it open.
      await rm(old, { recursive: true, force: true });
    } catch {
      // Another test was faster, or it belongs to another user.
    }
  }
}
let cleared;

async function start(chrome, downloads) {
  await (cleared ??= clear());
  const profile = await mkdtemp(join(tmpdir(), PROFILE));
  const flags = ["--headless", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--no-first-run",
    "--no-default-browser-check", "--disable-dev-shm-usage", "--use-angle=swiftshader",
    "--enable-unsafe-swiftshader", "--window-size=1200,1800", "about:blank"];
  const keeper = spawn(process.execPath, [fileURLToPath(new URL("chrome-keeper.mjs", import.meta.url)), profile, chrome, ...flags],
    { stdio: ["pipe", "ignore", "inherit"], detached: true, windowsHide: true });
  const gone = new Promise((done) => keeper.once("exit", done));
  keeper.stdin.on("error", () => {}); // The keeper has ended already.
  const close = async () => {
    keeper.stdin.end();
    await gone;
  };
  for (let i = 0; i < 200 && keeper.exitCode === null; i += 1) {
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
