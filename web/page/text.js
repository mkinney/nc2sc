// The page's texts in the reader's language (#33). English is the catalog `en.js` for the texts that
// the scripts make, and index.html itself for the texts that stand on the page, each under its
// `data-text` id. Another language is one more file like en.js, with the ids of both, and one more
// line in CATALOGS; a text that it does not have stays English. Original code.

import { EN } from "./en.js";

// By lower-case language tag: "de", "zh-cn".
export const CATALOGS = { en: EN };
// The attributes that a reader sees or hears, for example `data-text-placeholder="page.stock_hint"`.
const ATTRIBUTES = ["placeholder", "aria-label", "alt", "content"];

// The first language of the reader that has a catalog, by its tag or its first part, else English.
export function pick(tags, catalogs = CATALOGS) {
  for (const tag of tags) {
    const want = tag.toLowerCase();
    const found = [want, want.split("-")[0]].find((t) => Object.hasOwn(catalogs, t));
    if (found) return found;
  }
  return "en";
}

// The worker has the same languages as the page.
export const LANGUAGE = pick(globalThis.navigator?.languages ?? []);

// The text `id`, with each {name} replaced by its value. A value is never read for placeholders.
export function text(id, values = {}, catalog = CATALOGS[LANGUAGE]) {
  return (catalog[id] ?? EN[id] ?? id).replace(/\{(\w+)\}/g, (all, name) => (Object.hasOwn(values, name) ? String(values[name]) : all));
}

// Puts a translation in the place of the English of an element. `<1>..</1>` is the first element
// inside it, with that text, and `<1/>` is that element as it is, so links and fields stay what they
// are, and no text is ever read as HTML.
function put(element, translation) {
  const inside = [...element.children];
  const parts = [];
  let end = 0;
  for (const m of translation.matchAll(/<(\d+)(?:\/>|>(.*?)<\/\1>)/g)) {
    parts.push(translation.slice(end, m.index));
    const child = inside[m[1] - 1];
    if (child && m[2] !== undefined) child.textContent = m[2];
    if (child) parts.push(child);
    end = m.index + m[0].length;
  }
  element.replaceChildren(...[...parts, translation.slice(end)].filter((p) => p !== ""));
}

// The texts that stand on the page, in the reader's language.
export function localize(root = document, language = LANGUAGE, catalog = CATALOGS[language]) {
  if (language === "en") return;
  root.documentElement.lang = language;
  for (const e of root.querySelectorAll("[data-text]")) {
    const translation = catalog[e.dataset.text];
    if (translation !== undefined) put(e, translation);
  }
  for (const name of ATTRIBUTES) {
    for (const e of root.querySelectorAll(`[data-text-${name}]`)) {
      const translation = catalog[e.getAttribute(`data-text-${name}`)];
      if (translation !== undefined) e.setAttribute(name, translation);
    }
  }
}
