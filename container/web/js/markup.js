// Markup helpers. `html` escapes every inserted value unless it is markup itself.
import { locale, t, template } from "./i18n.js";
class Markup {
  constructor(text) {
    this.text = text;
  }
  toString() {
    return this.text;
  }
}

const ESCAPES = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
function insert(value) {
  if (Array.isArray(value)) return value.map(insert).join("");
  if (value instanceof Markup) return value.text;
  if (value === false || value === null || value === undefined) return "";
  return String(value).replace(/[&<>"']/g, (c) => ESCAPES[c]);
}
export function html(parts, ...values) {
  const here = template(parts);
  return new Markup(here ? here.texts.reduce((text, part, i) => text + insert(values[here.order[i - 1]]) + part)
    : parts.reduce((text, part, i) => text + insert(values[i - 1]) + part));
}

const ICONS = {
  plug: '<path d="M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4"/>',
  pc: '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
  gear: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
  key: '<circle cx="8" cy="15" r="4"/><path d="M11 12l9-9M16 7l3 3"/>',
  pulse: '<path d="M3 12h4l3-7 4 14 3-7h4"/>',
  win: '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M3 9h18"/>',
  down: '<path d="M12 4v11M7 11l5 5 5-5M5 20h14"/>',
  up: '<path d="M12 20V9M7 13l5-5 5 5M5 4h14"/>',
  phone: '<rect x="7" y="2" width="10" height="20" rx="2"/><path d="M11 18h2"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"/>',
  lock: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
  ok: '<path d="M5 12l5 5 9-11"/>',
  warn: '<path d="M12 4l9 16H3zM12 10v4M12 17h.01"/>',
  x: '<path d="M6 6l12 12M18 6L6 18"/>',
  vol: '<path d="M4 10v4h4l5 4V6L8 10z"/><path d="M16 9a4 4 0 0 1 0 6"/>',
  file: '<path d="M3 6a2 2 0 0 1 2-2h4l2 3h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  page: '<path d="M7 3h7l5 5v13H7zM14 3v5h5"/>',
  disk: '<rect x="3" y="13" width="18" height="7" rx="2"/><path d="M3 15l3-10h12l3 10M17 16.5h.01"/>',
  right: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  left: '<path d="M19 12H5M11 6l-6 6 6 6"/>',
  mic: '<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3"/>',
  term: '<path d="M5 7l5 5-5 5M12 18h7"/>',
  kb: '<rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M8 14h8"/>',
  full: '<path d="M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5"/>',
  out: '<path d="M10 4H5v16h5M14 8l4 4-4 4M8 12h10"/>',
  cup: '<path d="M4 9h12v6a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4zM16 10h2a2.500 2.500 0 0 1 0 5h-2M8 3v3M12 3v3"/>',
  bin: '<path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"/>',
  pen: '<path d="M4 20l1-5L16 4l4 4L9 19zM13 7l4 4"/>',
  chat: '<path d="M4 5h16v11H11l-5 4v-4H4z"/>',
  more: '<path d="M5 12h.01M12 12h.01M19 12h.01"/>',
  photo: '<path d="M4 8h3l2-3h6l2 3h3v11H4z"/><circle cx="12" cy="13" r="3.500"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>',
  shield: '<path d="M12 3l7 3v5c0 5-3 8-7 10-4-2-7-5-7-10V6z"/><path d="M9 12l2 2 4-4"/>',
  again: '<path d="M19 12a7 7 0 1 1-2-5M19 4v4h-4"/>',
};
export const icon = (name, extra = "") =>
  new Markup(`<svg class="i ${extra}" viewBox="0 0 24 24" aria-hidden="true">${ICONS[name]}</svg>`);

export const wordmark = html`<span class="wm">Self<b>Remote</b></span>`;
export const logo = html`<img src="/logo.png" alt="">`;
export const sw = (action, on, label) =>
  html`<button class="sw" role="switch" aria-checked="${String(on)}" aria-label="${label}" data-a="${action}"></button>`;

/** 123456789 as 123 456 789 */
export const spaced = (code) => String(code).replace(/(\d{3})(?=\d)/g, "$1 ");

const DAY_MS = 24 * 60 * 60_000;
const clock = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit" });
const date = new Intl.DateTimeFormat(locale, { day: "numeric", month: "long" });
const fullDate = new Intl.DateTimeFormat(locale, { day: "numeric", month: "long", year: "numeric" });
export const day = (at) => fullDate.format(at);
export function when(at) {
  const midnight = new Date().setHours(0, 0, 0, 0);
  const name = at >= midnight ? t("Heute") : at >= midnight - DAY_MS ? t("Gestern") : date.format(at);
  return `${name}, ${clock.format(at)}`;
}
export const minutes = (ms) => (ms < 60_000 ? t("unter 1 Min.") : t("{0} Min.", Math.round(ms / 60_000)));
export function bytes(count) {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let [value, unit] = [count, 0];
  while (value >= 1000 && unit < units.length - 1) [value, unit] = [value / 1000, unit + 1];
  return `${value.toLocaleString(locale, { maximumFractionDigits: unit > 2 ? 1 : 0 })} ${units[unit]}`;
}
