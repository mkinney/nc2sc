// Glue between JavaScript and nc2sc_web.wasm (#23); the interface is web/src/abi.rs. Used by the
// worker and by the Node test. Original code, after nc-lint web (CamCraftLabs, Apache-2.0).

import { text } from "./text.js";

const encoder = new TextEncoder();
const decoder = new TextDecoder();

export const PART = 0;
export const PATH = 1;
export const STL = 2;
export const DESIGN = 3;

// `module` is a WebAssembly.Module. It has no imports: the converter cannot reach the page, the
// network or the disk.
export async function load(module) {
  const x = (await WebAssembly.instantiate(module, {})).exports;

  // A copy, because the module's memory may move with the next call.
  const read = (len) => new Uint8Array(x.memory.buffer, x.nc2sc_output_ptr(), len).slice();
  const readJson = (len) => JSON.parse(decoder.decode(read(len)));

  return {
    // The language of the converter's own texts: a tag such as "de".
    language(tag) {
      const bytes = encoder.encode(tag);
      const ptr = x.nc2sc_input_buffer(bytes.length);
      if (!ptr) return;
      new Uint8Array(x.memory.buffer, ptr, bytes.length).set(bytes);
      x.nc2sc_language();
    },
    about: () => readJson(x.nc2sc_about()),
    // Returns {ok, report, feed_vertices} or {ok: false, error}.
    convert(name, options, program) {
      const parts = [encoder.encode(name), encoder.encode(JSON.stringify(options)), program];
      const total = parts.reduce((n, p) => n + p.length, 0);
      const ptr = x.nc2sc_input_buffer(total);
      if (!ptr) return { ok: false, error: text("converter.too_large") };
      const view = new Uint8Array(x.memory.buffer, ptr, total);
      let at = 0;
      for (const p of parts) {
        view.set(p, at);
        at += p.length;
      }
      return readJson(x.nc2sc_convert(...parts.map((p) => p.length)));
    },
    // One result of the last conversion, as bytes.
    output: (kind) => read(x.nc2sc_output(kind)),
  };
}
