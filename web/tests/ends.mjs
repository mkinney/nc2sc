// The browser of a test ends with the test and its profile is deleted, however the test ends (#224): each case here
// starts a small test in a process and a temp folder of its own.
// Usage: node web/tests/ends.mjs [chrome]. Taken from pdf2sc (its PR 202), with more cases. No packages.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdir, mkdtemp, readdir, readlink, rm, symlink, utimes } from "node:fs/promises";
import { hostname, tmpdir } from "node:os";
import { join } from "node:path";
import { sleep } from "./chrome.mjs";

const chrome = process.argv[2] ?? "google-chrome";
const PROFILE = "nc2sc-smoke-";
const marks = process.platform !== "win32"; // Chrome's mark in a profile that it uses is a link there.
const OPEN = `import { open } from ${JSON.stringify(new URL("chrome.mjs", import.meta.url).href)};
  const page = await open(process.argv[1], process.argv[2]);
  console.log(await page.run("navigator.userAgent"));`;

const runs = (pid) => {
  try {
    return process.kill(pid, 0);
  } catch {
    return false;
  }
};

// Runs `prepare`, then the small test with `more` at its end, then `end` once its Chrome is up. Waits until only the
// profiles of `kept` are there and Chrome is gone, 15 seconds at most. Returns the names of the profiles that are left.
async function left({ more = "await new Promise(() => {});", prepare = () => {}, end = () => {}, kept = [] }) {
  const temp = await mkdtemp(join(tmpdir(), "nc2sc-ends-"));
  const names = async () => (await readdir(temp)).filter((name) => name.startsWith(PROFILE)).map((name) => name.slice(PROFILE.length)).sort();
  try {
    await prepare(temp);
    const env = { ...process.env, TMPDIR: temp, TEMP: temp, TMP: temp };
    // It waits for a line on its input before `more`, so that Chrome's number can be read while Chrome runs.
    const go = `\nawait new Promise((done) => process.stdin.once("data", done));\nprocess.stdin.destroy();\n`;
    const child = spawn(process.execPath, ["--input-type=module", "-e", OPEN + go + more, chrome, temp],
      { env, detached: true, stdio: ["pipe", "pipe", "inherit"] });
    const gone = new Promise((done) => child.once("exit", done));
    child.stdin.on("error", () => {}); // The small test has ended already.
    const said = await new Promise((done) => {
      child.stdout.once("data", (d) => done(String(d)));
      gone.then(() => done(""));
    });
    assert.match(said, /Chrome/, "the small test has its browser");
    let pid;
    if (marks) {
      const mine = (await names()).filter((name) => !kept.includes(name));
      assert.equal(mine.length, 1, `one profile of its own: ${mine}`);
      pid = Number((await readlink(join(temp, PROFILE + mine[0], "SingletonLock"))).split("-").at(-1));
      assert.ok(pid > 0 && runs(pid), "Chrome runs");
    }
    child.stdin.write("go\n");
    await end(child);
    await gone;
    // A folder that a program still writes in comes back: it has to be gone for a second.
    let quiet = 0;
    for (const stop = Date.now() + 15_000; Date.now() < stop && quiet < 10; await sleep(100)) {
      quiet = (await names()).some((name) => !kept.includes(name)) ? 0 : quiet + 1;
    }
    if (pid) assert.ok(!runs(pid), "Chrome is gone");
    return await names();
  } finally {
    await rm(temp, { recursive: true, force: true, maxRetries: 10 });
  }
}

assert.deepEqual(await left({ more: "await page.close();" }), [], "closed by the test");
assert.deepEqual(await left({ more: "process.exit(1);" }), [], "the test fails");
assert.deepEqual(await left({ end: (child) => child.kill("SIGKILL") }), [], "the test is killed");
if (process.platform !== "win32") {
  for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) {
    assert.deepEqual(await left({ end: (child) => process.kill(-child.pid, signal) }), [], `${signal} to the test and all it started`);
  }
}

// What an older run left: gone when it is older than an hour, no program uses it, and the test made its name.
const long = new Date(0);
const kept = ["newone", "pictures", ...(marks ? ["other1", "used01"] : [])].sort();
const found = await left({
  more: "await page.close();",
  kept,
  prepare: async (temp) => {
    const at = (name) => join(temp, PROFILE + name);
    for (const name of ["oldone", "ended1", "half01-old", ...kept]) await mkdir(join(at(name), "Default"), { recursive: true });
    if (marks) {
      const ended = spawn(process.execPath, ["-e", ""]);
      await new Promise((done) => ended.once("exit", done));
      await symlink(`${hostname()}-${ended.pid}`, join(at("ended1"), "SingletonLock"));
      await symlink(`${hostname()}-${process.pid}`, join(at("used01"), "SingletonLock"));
      // The same number that has ended here, on another computer.
      await symlink(`not-${hostname()}-${ended.pid}`, join(at("other1"), "SingletonLock"));
    }
    for (const name of ["oldone", "ended1", "half01-old", ...kept]) if (name !== "newone") await utimes(at(name), long, long);
  },
});
assert.deepEqual(found, kept, "folders of older runs");
console.log("ends: Chrome and its folder go with the test, also when it is killed");
