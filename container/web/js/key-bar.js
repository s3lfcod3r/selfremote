// Keys a phone keyboard does not have, in one row that moves sideways. Strg,
// Alt and Umschalt count for the next key, then they are let go again.
import { t } from "./i18n.js";
import { html } from "./markup.js";

const F_KEYS = Array.from({ length: 12 }, (_, i) => `F${i + 1}`);
const KEYS = [
  ["Escape", "Esc"], ["Tab", "Tab"], ["ctrl"], ["alt"], ["shift"],
  ["ArrowLeft", "←", t("Pfeil links")], ["ArrowUp", "↑", t("Pfeil hoch")], ["ArrowDown", "↓", t("Pfeil runter")], ["ArrowRight", "→", t("Pfeil rechts")],
  ["MetaLeft", "Win", t("Windows-Taste")], ["Delete", t("Entf")], ["Home", t("Pos1")], ["End", t("Ende")], ["PageUp", t("Bild ↑"), t("Bild hoch")], ["PageDown", t("Bild ↓"), t("Bild runter")],
  ...F_KEYS.map((name) => [name, name]),
];
const HELD = { ctrl: t("Strg"), alt: "Alt", shift: t("Umschalt") };

export class KeyBar {
  #box;
  #bits;
  #held = new Set();

  /** `bits` are the values of ctrl, alt and shift, `press` gets the name of a key. */
  constructor({ box, bits, press, signal }) {
    this.#box = box;
    this.#bits = bits;
    box.innerHTML = String(html`${KEYS.map(([name, text, label]) => (HELD[name]
      ? html`<button type="button" tabindex="-1" data-held="${name}" aria-pressed="false">${HELD[name]}</button>`
      : html`<button type="button" tabindex="-1" data-key="${name}" aria-label="${label ?? text}">${text}</button>`))}`);
    // The field keeps the focus, otherwise the keyboard would close.
    box.addEventListener("pointerdown", (e) => e.preventDefault(), { signal });
    box.addEventListener("mousedown", (e) => e.preventDefault(), { signal });
    box.addEventListener("click", ({ target }) => {
      const { held, key } = target.closest("button")?.dataset ?? {};
      if (held) this.#toggle(held);
      if (key) press(key);
    }, { signal });
  }
  get isArmed() {
    return this.#held.size > 0;
  }
  /** The held keys as bits. They count once. */
  take() {
    const bits = [...this.#held].reduce((sum, name) => sum | this.#bits[name], 0);
    this.release();
    return bits;
  }
  release() {
    [...this.#held].forEach((name) => this.#toggle(name));
  }
  #toggle(name) {
    const isOn = !this.#held.delete(name);
    if (isOn) this.#held.add(name);
    this.#box.querySelector(`[data-held=${name}]`)?.setAttribute("aria-pressed", String(isOn));
  }
}
