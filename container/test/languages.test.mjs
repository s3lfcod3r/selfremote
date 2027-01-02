// Every text of the page has to exist in every language, and a template has to keep all its values.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { pickLanguage, t, translateTemplate } from "../web/js/i18n.js";

const FOLDER = new URL("../web/js/", import.meta.url);
const CODES = ["en", "fr", "it", "es", "pt", "nl", "pl", "cs", "da", "sv", "fi"];
const lists = Object.fromEntries(await Promise.all(CODES.map(async (code) => [code, (await import(`../web/js/lang/${code}.js`)).default])));
const holes = (text) => (text.match(/\{\d+\}/g) ?? []).sort().join();

test("the browser decides about the language", () => {
  assert.equal(pickLanguage(["de-DE", "en"]), "de");
  assert.equal(pickLanguage(["pt-BR"]), "pt");
  assert.equal(pickLanguage(["tr", "fr-CA", "en"]), "fr");
  assert.equal(pickLanguage(["tr"]), "en");
  assert.equal(pickLanguage(undefined), "en");
});

test("all languages have the same texts with the same values", () => {
  const german = Object.keys(lists.en).sort();
  for (const code of CODES) {
    assert.deepEqual(Object.keys(lists[code]).sort(), german, code);
    for (const key of german) {
      assert.ok(lists[code][key].trim(), `${code}: ${key}`);
      assert.equal(holes(lists[code][key]), holes(key), `${code}: ${key}`);
      assert.doesNotMatch(lists[code][key], /[<>"]/, `${code}: ${key}`);
    }
  }
});

test("every t() in the code is in the lists", () => {
  let count = 0;
  for (const name of readdirSync(FOLDER).filter((file) => file.endsWith(".js"))) {
    for (const [, text] of readFileSync(new URL(name, FOLDER), "utf8").matchAll(/\bt\("((?:[^"\\]|\\.)*)"/g)) {
      count += 1;
      assert.ok(JSON.parse(`"${text}"`) in lists.en, `${name}: ${text}`);
    }
  }
  assert.ok(count > 200, String(count));
});

test("a template is translated between its tags and in its labels", () => {
  const parts = ['<p title="Nachricht">\n  ', " hilft ", "</p><b data-x=\"", '">', " KB</b>"];
  const { texts, order } = translateTemplate(parts, { "{0} hilft {1}": "to {1} from {0}", Nachricht: "Message" });
  const text = texts.reduce((all, part, i) => `${all}[${order[i - 1]}]${part}`);
  assert.equal(text, '<p title="Message">\n  to [1] from [0]</p><b data-x="[2]">[3] KB</b>');
});

test("values are put in once", () => assert.equal(t("{1} von {0}", "{1}", 2), "2 von {1}"));
