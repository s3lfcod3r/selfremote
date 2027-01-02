// The language of this page. German is written in the code, every other language is a list of
// German text -> translation in lang/<code>.js. The browser decides, English is the fallback.
const LANGUAGES = ["de", "en", "fr", "it", "es", "pt", "nl", "pl", "cs", "da", "sv", "fi"];

/** The first wish of the browser that exists here. */
export function pickLanguage(wishes) {
  const codes = (wishes ?? []).map((wish) => String(wish).toLowerCase().split("-")[0]);
  return codes.find((code) => LANGUAGES.includes(code)) ?? "en";
}

const isBrowser = typeof document !== "undefined" && typeof navigator !== "undefined";
/** Tests without a browser run in German, like the texts in the code. */
export const language = isBrowser ? pickLanguage(navigator.languages?.length ? navigator.languages : [navigator.language]) : "de";
/** For dates and numbers, with the country the browser knows. */
export const locale = (isBrowser && navigator.languages?.find((wish) => wish.toLowerCase().split("-")[0] === language)) || language;

const words = language === "de" ? null : (await import(`./lang/${language}.js`)).default;
if (isBrowser && document.documentElement) document.documentElement.lang = language;

const fill = (text, values) => text.replace(/\{(\d+)\}/g, (hole, i) => (i < values.length ? values[i] : hole));
/** The text in the language of this page. {0}, {1} … stand for the values. */
export const t = (german, ...values) => fill(words?.[german] ?? german, values);

const ATTRIBUTE = /\b(aria-label|title|placeholder|alt)="([^"]*)"/g;
const LETTERS = /\p{L}{2}/u;
/** Number the holes of one text from 0, look it up and put the old numbers back. */
function swap(text, list) {
  const [, before, core, after] = /^(\s*)([\s\S]*?)(\s*)$/.exec(text);
  const holes = [];
  const key = core.replace(/\s+/g, " ").replace(/\{(\d+)\}/g, (_, n) => `{${holes.push(n) - 1}}`);
  if (!LETTERS.test(key.replace(/\{\d+\}/g, ""))) return text;
  const found = list[key];
  return found === undefined ? text : before + found.replace(/\{(\d+)\}/g, (_, n) => `{${holes[n]}}`) + after;
}

/** Translates the fixed text of a template: everything between the tags and the labels inside them. */
export function translateTemplate(parts, list) {
  const source = parts.reduce((text, part, i) => `${text}{${i - 1}}${part}`);
  const done = source.split(/(<[^>]*>)/).map((piece, i) =>
    (i % 2 ? piece.replace(ATTRIBUTE, (_, name, text) => `${name}="${swap(text, list)}"`) : swap(piece, list))).join("");
  const pieces = done.split(/\{(\d+)\}/);
  return { texts: pieces.filter((_, i) => i % 2 === 0), order: pieces.filter((_, i) => i % 2).map(Number) };
}

const known = new WeakMap();
/** The parts of a template in the language of this page, and which value follows each part. */
export function template(parts) {
  if (!words) return null;
  if (!known.has(parts)) known.set(parts, translateTemplate(parts, words));
  return known.get(parts);
}
