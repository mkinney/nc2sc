// The page's side of the worker: starts it, asks it, and stops it. Original code.

import { text } from "./text.js";

async function compile(url) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  const copy = response.clone();
  try {
    return await WebAssembly.compileStreaming(response);
  } catch {
    // A host that sends .wasm with another type fails the streaming call.
    return WebAssembly.compile(await copy.arrayBuffer());
  }
}

export class Converter {
  #module;
  #worker = null;
  #waiting = new Map();
  #id = 0;

  constructor(url) {
    this.#module = compile(url);
    this.#module.catch(() => {}); // reported by the first ask()
  }

  // Asks the worker; rejects when the module breaks, stop() is called, or the signal is aborted
  // while the module loads (stop() cannot reach an ask that is not sent yet).
  async ask(message, transfer = [], signal = undefined) {
    const module = await this.#module;
    signal?.throwIfAborted();
    let first = {};
    if (!this.#worker) {
      const worker = new Worker("worker.js", { type: "module" });
      worker.addEventListener("message", ({ data }) => {
        const { ok, fail } = this.#waiting.get(data.id) ?? {};
        this.#waiting.delete(data.id);
        if (data.broken === undefined) ok?.(data.reply);
        else {
          fail?.(new Error(text("converter.stopped", { error: data.broken })));
          if (this.#worker === worker) this.stop();
        }
      });
      worker.addEventListener("error", () => this.stop(text("converter.no_start")));
      this.#worker = worker;
      first = { module };
    }
    this.#id += 1;
    const id = this.#id;
    return new Promise((ok, fail) => {
      this.#waiting.set(id, { ok, fail });
      this.#worker.postMessage({ ...message, ...first, id }, transfer);
    });
  }

  // Ends the worker and what it was doing, and gives its memory back.
  stop(why = text("cancelled")) {
    this.#worker?.terminate();
    this.#worker = null;
    for (const { fail } of this.#waiting.values()) fail(new Error(why));
    this.#waiting.clear();
  }
}
