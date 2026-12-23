// Tests that each text of the page is in its catalog (#33), so that every language can have it: the
// texts of the scripts in en.js, those that stand on the page under an id in index.html, and each
// other language with all of them. Run by page.mjs; alone: node web/tests/text.mjs [page folder].
// Original code, no packages.

import assert from "node:assert/strict";
import { readFile, readdir } from "node:fs/promises";
import { join, resolve } from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";

const dir = resolve(process.argv[2] ?? new URL("../page", import.meta.url).pathname);
const load = (name) => import(pathToFileURL(join(dir, name)));
const { CATALOGS, localize, pick, text } = await load("text.js");
const { EN } = await load("en.js");
const html = await readFile(join(dir, "index.html"), "utf8");
const scripts = new Map();
for (const name of (await readdir(dir)).filter((n) => n.endsWith(".js") && !Object.hasOwn(CATALOGS, n.slice(0, -3)))) {
  scripts.set(name, await readFile(join(dir, name), "utf8"));
}

const VOID = ["meta", "link", "input", "br", "img"];
// Not a language: the names, and the lines of a tool table.
const SAME_IN_ALL = [/^units mm&#10;T1 drill/];

// The texts of a page by id, with the elements inside them as numbered tags, and what is wrong.
function standing(source) {
  const [texts, wrong, open] = [new Map(), [], []];
  const add = (id, said) => (texts.has(id) ? wrong.push(`two texts have the id ${id}`) : texts.set(id, said));
  for (const m of source.matchAll(/<!--.*?-->|<!doctype[^>]*>|<(\/?)([a-z][a-z0-9]*)([^>]*)>|([^<]+)/gs)) {
    const [, close, tag, attributes = "", words] = m;
    const owner = open.find((e) => e.id);
    if (words !== undefined) {
      if (open.some((e) => e.tag === "script")) continue;
      if (owner) owner.said += words;
      else if (/\p{L}/u.test(words)) wrong.push(`no data-text for: ${words.trim()}`);
    } else if (close) {
      const e = open.pop();
      if (e.id) add(e.id, e.said);
      else if (owner) owner.said += `</${e.number}>`;
    } else if (tag) {
      const has = (name) => attributes.match(new RegExp(`\\s${name}="(.*?)"`, "s"))?.[1];
      const described = tag === "meta" && has("name") === "description" ? ["content"] : [];
      for (const name of ["placeholder", "aria-label", "title", "alt", ...described]) {
        const value = has(name);
        if (value === undefined || SAME_IN_ALL.some((s) => s.test(value))) continue;
        const id = has(`data-text-${name}`);
        if (id) add(id, value);
        else wrong.push(`no data-text-${name} for: ${value}`);
      }
      const e = { tag, id: has("data-text"), said: "", inside: 0 };
      if (owner) {
        if (e.id) wrong.push(`${e.id} is inside ${owner.id}`);
        if (open.at(-1) !== owner) wrong.push(`${owner.id}: an element in an element inside it`);
        e.id = undefined;
        owner.inside += 1;
        e.number = owner.inside;
        owner.said += VOID.includes(tag) ? `<${e.number}/>` : `<${e.number}>`;
      }
      if (!VOID.includes(tag)) open.push(e);
    }
  }
  return { texts, wrong };
}

// The texts in the code of a script: its string literals, without comments, that hold two words, or
// one word that starts as a sentence does.
function words(source) {
  const found = [];
  const literal = /\/\/[^\n]*|"((?:[^"\\\n]|\\.)*)"|`((?:[^`\\]|\\.)*)`/g;
  for (const [, quoted, template] of source.matchAll(literal)) {
    const said = (quoted ?? template ?? "").replace(/\$\{[^{}]*\}/g, "{}");
    if (/\p{L}{2,}[,:;.]? +\p{L}{2,}|\{\}:? \p{L}{2,}|\p{L}{2,}:? \{\}|^\p{Lu}\p{Ll}+\.?$/u.test(said)) found.push(said);
  }
  return found;
}
// Classes, a code of the report, units, names and the shaders.
const NOT_TEXT = [/^verdict (bad|look)$/, /^spot drill$/, /^\{\} (mm|cm³)$/, /^(Haas|Mach3|Mach4|Tormach PathPilot|Centroid CNC12|Mazak EIA\/ISO|Okuma OSP|Siemens SINUMERIK 828D)$/, /gl_Position|gl_FragColor/, /HTTP \{\}$/];

const placeholders = (s) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
const tags = (s) => [...s.matchAll(/<\d+\/?>/g)].map((m) => m[0]).sort();

// What a translation lacks, has too much or has wrong.
function problems(catalog, english) {
  const wrong = [];
  for (const [id, said] of english) {
    if (!Object.hasOwn(catalog, id)) wrong.push(`no text ${id}`);
    else if (`${placeholders(catalog[id])}` !== `${placeholders(said)}`) wrong.push(`${id}: other placeholders`);
    else if (`${tags(catalog[id])}` !== `${tags(said)}`) wrong.push(`${id}: other tags`);
  }
  return wrong.concat(Object.keys(catalog).filter((id) => !english.has(id)).map((id) => `${id} is of no text`));
}

const { texts, wrong } = standing(html);

test("each text that stands on the page has an id", () => {
  assert.deepEqual(wrong, []);
  assert.ok(texts.size > 40);
  assert.deepEqual([...texts.keys()].filter((id) => Object.hasOwn(EN, id)), [], "no id is of two texts");
  // The check sees a text and an attribute without one.
  assert.equal(standing('<p>New words</p><input placeholder="more words"><p data-text="a">b <b>c</b></p>').wrong.length, 2);
});

test("no text is in the code of a script", () => {
  for (const [name, source] of scripts) {
    assert.deepEqual(words(source).filter((s) => !NOT_TEXT.some((n) => n.test(s))), [], name);
  }
  assert.deepEqual(words('status(`Reading ${name}...`); // not this\nf("two words", "Stock", "a-class");'), ["Reading {}...", "two words", "Stock"]);
});

test("each text() has its text and gives its placeholders, and no text is left over", () => {
  const used = new Set();
  for (const [name, source] of scripts) {
    if (name === "text.js") continue;
    for (const [, id, values = ""] of source.matchAll(/\btext\("([^"]+)"(?:, \{([^{}]*)\})?/g)) {
      used.add(id);
      const given = values.split(",").map((v) => v.trim().match(/^\w+/)?.[0]).filter(Boolean).sort();
      assert.ok(Object.hasOwn(EN, id), `${name}: ${id} is not in en.js`);
      assert.deepEqual(given, placeholders(EN[id]), `${name}: ${id}`);
    }
    // An id behind a condition: `text(one ? "a" : "b", ...)`.
    for (const [, a, b] of source.matchAll(/\btext\([^"()]*\? "([^"]+)" : "([^"]+)"/g)) used.add(a).add(b);
  }
  assert.deepEqual([...used].sort(), Object.keys(EN).sort());
});

test("each language has every text, with the same placeholders and tags", () => {
  const english = new Map([...Object.entries(EN), ...texts]);
  for (const [tag, catalog] of Object.entries(CATALOGS)) {
    if (tag !== "en") assert.deepEqual(problems(catalog, english), [], tag);
  }
  const few = new Map([["a", "{n} b"], ["c", "<1>d</1>"], ["e", "f"]]);
  assert.deepEqual(problems({ a: "{m} b", c: "d", g: "h" }, few), ["a: other placeholders", "c: other tags", "no text e", "g is of no text"]);
});

test("the reader's first language with a catalog is taken, else English", () => {
  const some = { en: {}, de: {}, "zh-cn": {} };
  for (const [asked, want] of [[["de-CH", "en"], "de"], [["pt-BR", "de"], "de"], [["zh-CN"], "zh-cn"], [["zh-TW"], "en"], [["en-GB", "de"], "en"], [["constructor"], "en"], [[], "en"]]) {
    assert.equal(pick(asked, some), want, asked.join());
  }
});

test("a text that a language lacks is English, and a value is never read for placeholders", () => {
  assert.equal(text("status.reading", { program: "{program}.nc" }, {}), "Reading {program}.nc...");
  assert.equal(text("status.reading", { program: "a.nc" }, { "status.reading": "{program} wird gelesen..." }), "a.nc wird gelesen...");
});

test("a translation keeps the elements inside a text, and is never read as HTML", () => {
  const link = { textContent: "its page" };
  const field = { textContent: "" };
  const make = (id, ...children) => ({ dataset: { text: id }, children, replaceChildren(...c) { this.now = c; } });
  const [a, b, c] = [make("a", link), make("b", field), make("c")];
  const page = { documentElement: {}, querySelectorAll: (q) => (q === "[data-text]" ? [a, b, c] : []) };
  localize(page, "de", { a: "Siehe <1>die Seite</1>. <b>x</b>", b: "<1/> Teil" });
  assert.deepEqual(a.now, ["Siehe ", link, ". <b>x</b>"]);
  assert.equal(link.textContent, "die Seite");
  assert.deepEqual(b.now, [field, " Teil"]);
  assert.equal(c.now, undefined, "no translation: the English stays");
  assert.equal(page.documentElement.lang, "de");
  localize({}, "en"); // English is the page itself: nothing is touched
});
