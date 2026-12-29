// Ends Chrome with the test, however the test ends (#224). The test holds the other end of this program's input: the
// input ends when the test closes it, and also when the test fails or is killed. Then this program kills Chrome and
// deletes its profile. chrome.mjs starts it in a group of its own, so that Ctrl+C does not stop it together with the test.
// Usage: node chrome-keeper.mjs <profile> <chrome> <flags of Chrome>. Taken from pdf2sc (its PR 202). No packages.

import { spawn } from "node:child_process";
import { rm } from "node:fs/promises";

const [profile, chrome, ...flags] = process.argv.slice(2);
// Not on Windows, where it opens a window: there the parts of Chrome end when its first process is gone.
const group = process.platform !== "win32";
const child = spawn(chrome, flags, { stdio: "ignore", detached: group });
const gone = new Promise((done) => {
  child.once("exit", done);
  child.once("error", (error) => {
    console.error(`Chrome does not start: ${error.message}`);
    done();
  });
});
const left = new Promise((done) => process.stdin.once("close", done).once("error", done).resume());
await Promise.race([gone, left]);
try {
  if (group) process.kill(-child.pid, "SIGKILL");
  else child.kill("SIGKILL");
} catch {
  // It has ended already.
}
await gone;
await rm(profile, { recursive: true, force: true, maxRetries: 10 }).catch(() => {});
process.exit();
