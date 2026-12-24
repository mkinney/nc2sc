// The conversion, off the page's own thread, so that the page stays alive and Cancel can stop it.
// This script makes no request: the page sends it the compiled module and the program. Original code.

import { PART, PATH, load } from "./glue.js";
import { LANGUAGE, text } from "./text.js";

let converter;

async function answer(message) {
  if (message.module) {
    converter = await load(message.module);
    converter.language(LANGUAGE);
  }
  switch (message.what) {
    case "about":
      return { about: converter.about() };
    case "convert": {
      const done = converter.convert(message.name, message.options, message.program);
      if (!done.ok) return done;
      return { ...done, part: converter.output(PART), path: converter.output(PATH) };
    }
    case "output":
      return { bytes: converter.output(message.kind) };
    default:
      throw new Error(text("converter.unknown_message", { what: message.what }));
  }
}

self.addEventListener("message", async ({ data }) => {
  try {
    const reply = await answer(data);
    const buffers = [reply.part, reply.path, reply.bytes].filter(Boolean).map((b) => b.buffer);
    self.postMessage({ id: data.id, reply }, buffers);
  } catch (e) {
    // A trap in the module (out of memory, a bug): this worker is of no more use.
    self.postMessage({ id: data.id, broken: String(e?.message ?? e) });
  }
});
