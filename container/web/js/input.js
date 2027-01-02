// Mouse, touch and keyboard for the other computer. Letters travel as text, so
// both keyboards may have different layouts. Shortcuts and special keys travel
// as key codes.
import { t } from "./i18n.js";
import { KeyBar } from "./key-bar.js";
import { html } from "./markup.js";
import { pictureMessage } from "./pictures.js";
import { isTouchpad, opensKeyboard, QUALITIES, readQuality, saveOpensKeyboard, saveTouchpad } from "./settings.js";
import { TouchInput } from "./touch.js";

const MOUSE = { move: 0, down: 1, up: 2, drag: 3 };
const BUTTONS = [0, 2, 1]; // browser order to left 0, right 1, middle 2
const MODIFIER = { shift: 1, ctrl: 2, alt: 4, win: 8 };
const DOUBLE_MS = 450;
const DOUBLE_PX = 8;
const LINE_PX = 40;
const NOTCH = 120; // what a browser and Windows count for one step of the wheel
const NOTCH_LINES = 3;
const WINDOWS_PX = 1 / 3.5; // the help program for Windows multiplies pixels by 3.5
const CURSOR_MS = 350; // until the pointer over there had time to change its shape
const CURSOR_LATEST_MS = 900;
const SENTINEL = "\u200b"; // lets a phone keyboard delete something
const LETTERS = { A: 0, S: 1, D: 2, F: 3, H: 4, G: 5, Z: 6, X: 7, C: 8, V: 9, B: 11, Q: 12, W: 13, E: 14, R: 15, Y: 16,
  T: 17, O: 31, U: 32, I: 34, P: 35, L: 37, J: 38, K: 40, N: 45, M: 46 };
const SIGNS = { "+": 24, "=": 24, "-": 27, ",": 43, ".": 47, "/": 44, " ": 49 };
const KEYS = {
  Digit1: 18, Digit2: 19, Digit3: 20, Digit4: 21, Digit6: 22, Digit5: 23, Digit9: 25, Digit7: 26, Digit8: 28, Digit0: 29,
  Enter: 36, Tab: 48, Space: 49, Backspace: 51, Escape: 53, CapsLock: 57, NumpadEnter: 76,
  Numpad0: 82, Numpad1: 83, Numpad2: 84, Numpad3: 85, Numpad4: 86, Numpad5: 87, Numpad6: 88, Numpad7: 89, Numpad8: 91, Numpad9: 92,
  NumpadDecimal: 65, NumpadMultiply: 67, NumpadAdd: 69, NumpadDivide: 75, NumpadSubtract: 78,
  F1: 122, F2: 120, F3: 99, F4: 118, F5: 96, F6: 97, F7: 98, F8: 100, F9: 101, F10: 109, F11: 103, F12: 111,
  Insert: 114, Home: 115, PageUp: 116, Delete: 117, End: 119, PageDown: 121,
  ArrowLeft: 123, ArrowRight: 124, ArrowDown: 125, ArrowUp: 126, MetaLeft: 55,
};
const WINDOWS_MENU = [
  [t("Windows-Taste"), KEYS.MetaLeft, 0], [t("Strg + W"), LETTERS.W, MODIFIER.ctrl], ["Alt + Tab", KEYS.Tab, MODIFIER.alt],
  ["Alt + F4", KEYS.F4, MODIFIER.alt], [t("Task-Manager"), KEYS.Escape, MODIFIER.ctrl | MODIFIER.shift],
  [t("Strg + Alt + Entf"), KEYS.Delete, MODIFIER.ctrl | MODIFIER.alt, t("Nur wenn SelfRemote dort installiert ist")],
];
const ANDROID_MENU = [[t("Zurück"), 53, 0], [t("Startbildschirm"), 115, 0], [t("Letzte Apps"), 99, 0], [t("Benachrichtigungen"), 111, 0]];

const gestures = (second) => html`<p class="nur-touch dim" data-help="touch">Tippen: Klick<br>Mit zwei Fingern tippen: ${second}<br>Halten und loslassen: ${second}<br>Halten und ziehen: Verschieben<br>Wischen: Blättern<br>Zwei Finger: Bild vergrößern</p>
<p class="nur-touch dim" data-help="pad" hidden>Finger bewegen: Zeiger schieben<br>Tippen: Klick beim Zeiger<br>Mit zwei Fingern tippen: ${second}<br>Halten und ziehen: Verschieben<br>Mit zwei Fingern wischen: Blättern<br>Zwei Finger spreizen: Bild vergrößern</p>`;
const toggle = (name, isOn, text) => html`<button class="nur-touch" role="switch" aria-checked="${String(isOn)}" data-k="${name}"><span>${text}</span><b aria-hidden="true"></b></button>`;

const modifiersOf = (e) => (e.shiftKey ? MODIFIER.shift : 0) | (e.ctrlKey ? MODIFIER.ctrl : 0)
  | (e.altKey ? MODIFIER.alt : 0) | (e.metaKey ? MODIFIER.win : 0);

/** Key code for a shortcut, by the letter on the key and not by its place. */
export function keyCode(event) {
  if (/^[a-z]$/i.test(event.key)) return LETTERS[event.key.toUpperCase()];
  return KEYS[event.code] ?? SIGNS[event.key] ?? KEYS[event.key];
}
/** Key code for a letter, digit or sign that a phone keyboard wrote, for shortcuts. */
export const signCode = (sign) => LETTERS[sign.toUpperCase()] ?? KEYS[`Digit${sign}`] ?? SIGNS[sign];
/** True for a key that writes something, AltGr included. */
export const isText = (e) => [...e.key].length === 1
  && (e.getModifierState("AltGraph") || !(e.ctrlKey || e.altKey || e.metaKey));

/** How far the wheel turned: whole steps as lines, a touchpad in pixels. */
export function wheelMove(e, isAndroid) {
  const [dx, dy] = [e.wheelDeltaX ?? 0, e.wheelDeltaY ?? 0];
  if ((dx || dy) && dx % NOTCH === 0 && dy % NOTCH === 0) {
    return { delta_x: (dx / NOTCH) * NOTCH_LINES, delta_y: (dy / NOTCH) * NOTCH_LINES, is_continuous: false };
  }
  const unit = (e.deltaMode === 0 ? 1 : LINE_PX) * (isAndroid ? 1 : WINDOWS_PX);
  return { delta_x: -e.deltaX * unit, delta_y: -e.deltaY * unit, is_continuous: true };
}

export class RemoteInput {
  #o;
  #stop = new AbortController();
  #held = new Map(); // physical key -> [key code, modifiers]
  #button = null;
  #last = { at: 0, x: 0, y: 0, count: 0 };
  #touch;
  #bar = null;
  #move = null;
  #menu = null;
  #cursor = "arrow";
  #touchedAt = -Infinity;
  #keyboardTimer;

  constructor(options) {
    this.#o = options;
    const { canvas, field, menu, bar, isAndroid } = options;
    this.menu = isAndroid ? ANDROID_MENU : WINDOWS_MENU;
    const second = isAndroid ? t("Zurück") : t("Rechtsklick");
    menu.innerHTML = String(html`${gestures(second)}${toggle("pad", isTouchpad(), t("Touchpad: Zeiger mit dem Finger schieben"))}<button class="nur-touch" data-k="type">Tastatur zeigen</button>${!isAndroid && toggle("auto", opensKeyboard(), t("Tastatur bei Textfeldern öffnen"))}${this.menu.map(([name, , , note], i) =>
      html`<button data-k="${i}"><span>${name}${note && html`<small class="dim"><br>${note}</small>`}</span></button>`)}<p class="kopf" id="quality">Bildqualität</p><div role="radiogroup" aria-labelledby="quality">${QUALITIES.map(({ id, name }) =>
      html`<button role="radio" aria-checked="${String(id === readQuality())}" data-q="${id}"><span>${name}</span><b aria-hidden="true"></b></button>`)}</div>`);
    const on = (target, names, handler, more = {}) =>
      names.split(" ").forEach((name) => target.addEventListener(name, handler, { signal: this.#stop.signal, ...more }));
    this.#touch = new TouchInput({
      canvas, click: (at, button, count) => this.#onTouchClick(at, button, count), press: (at) => this.#press(at), drag: (at) => this.#moveLater(at),
      release: (at) => this.#lift(at), move: (at) => this.#moveLater(at), point: (at) => this.#showPointer(at),
      scroll: (at, dx, dy) => this.#scroll(at, { delta_x: dx, delta_y: dy, is_continuous: true }),
    });
    this.#setTouchpad(isTouchpad());
    on(window, "resize", () => this.#touch.resize());
    on(menu, "click", (e) => this.#onMenu(e));
    on(canvas, "pointerdown pointermove pointerup pointercancel", (e) => this.#onPointer(e));
    on(canvas, "wheel", (e) => this.#onWheel(e), { passive: false });
    on(canvas, "contextmenu", (e) => e.preventDefault());
    on(field, "keydown", (e) => this.#onKeyDown(e));
    on(field, "keyup", (e) => this.#release(e.code));
    on(field, "input compositionend", (e) => this.#onInput(e));
    on(field, "paste", (e) => this.#onPaste(e));
    on(field, "blur", () => this.releaseAll());
    on(window, "blur", () => this.releaseAll());
    // The keys of a phone or tablet with Android are in the menu.
    if (!isAndroid) {
      this.#bar = new KeyBar({ box: bar, bits: MODIFIER, signal: this.#stop.signal, press: (name) => this.#tap(KEYS[name], this.#heldBits()) });
      const show = (isShown) => {
        bar.hidden = !isShown;
        this.#touch.resize(); // the picture has less room above it
      };
      on(field, "focus", () => show(true));
      on(field, "blur", () => show(false));
    }
    this.#clear();
  }
  focus() {
    // Would open the keyboard on a phone every time.
    if (matchMedia("(hover:hover)").matches) this.#o.field.focus({ preventScroll: true });
  }
  /** The picture has its first or another size. */
  onPictureSize() {
    this.#touch.resize();
  }
  close() {
    this.#touch.close();
    this.releaseAll();
    this.#stop.abort();
  }

  /* ---------- mouse and touch ---------- */
  #point(e) {
    const { canvas, size } = this.#o;
    const box = canvas.getBoundingClientRect();
    const scale = Math.min(box.width / canvas.width, box.height / canvas.height);
    const [width, height] = [canvas.width * scale, canvas.height * scale];
    const part = (at, start, whole, inside) => Math.max(0, Math.min(1, (at - start - (whole - inside) / 2) / inside));
    const [w, h] = size();
    return { x: part(e.clientX, box.left, box.width, width) * w, y: part(e.clientY, box.top, box.height, height) * h };
  }
  /** The menu under the pointer or the window itself. Until it is let go, a button stays with what it was pressed on. */
  #target(e, kind) {
    const isHeld = kind === MOUSE.drag || kind === MOUSE.up;
    const menu = isHeld && !this.#menu ? null : this.#o.menuAt?.(e) ?? (isHeld ? this.#menu : null);
    this.#menu = kind === MOUSE.up ? null : menu;
    return menu ?? { window_id: this.#o.windowId(), ...this.#point(e) };
  }
  #mouse(kind, e, button = 0, count = 1) {
    this.#o.send({
      type: "mouse", ...this.#target(e, kind), event_type: kind, button, click_count: count, modifiers: modifiersOf(e),
    });
  }
  #countClicks(e) {
    const { at, x, y, count } = this.#last;
    const isNext = e.timeStamp - at < DOUBLE_MS && Math.hypot(e.clientX - x, e.clientY - y) < DOUBLE_PX;
    this.#last = { at: e.timeStamp, x: e.clientX, y: e.clientY, count: isNext ? (count % 3) + 1 : 1 };
    return this.#last.count;
  }
  #onPointer(e) {
    if (e.pointerType === "touch") {
      if (e.type === "pointerdown") {
        e.preventDefault(); // an open keyboard stays open
        this.#o.closeMenu();
      }
      return this.#touch.handle(e);
    }
    const button = BUTTONS[e.button] ?? 0;
    if (e.type === "pointermove") return this.#moveLater(e);
    this.#sendMove();
    if (e.type === "pointerdown") {
      e.preventDefault();
      this.#o.closeMenu();
      this.focus();
      this.#o.canvas.setPointerCapture(e.pointerId);
      this.#button = button;
      return this.#mouse(MOUSE.down, e, button, this.#countClicks(e));
    }
    this.#mouse(MOUSE.up, e, this.#button ?? button, this.#last.count || 1);
    if (!e.buttons) this.#button = null;
  }
  // At most one move per picture, a fast mouse reports far more.
  #moveLater(e) {
    // Of the window the picture is in: another one stands still while it is covered.
    if (!this.#move) this.#o.canvas.ownerDocument.defaultView.requestAnimationFrame(() => this.#sendMove());
    this.#move = e;
  }
  #sendMove() {
    if (!this.#move) return;
    const e = this.#move;
    this.#move = null;
    this.#mouse(this.#button === null ? MOUSE.move : MOUSE.drag, e, this.#button ?? 0);
  }
  #click(at, button, count) {
    this.#sendMove(); // one that still waits would arrive after the click
    this.#mouse(MOUSE.move, at);
    this.#mouse(MOUSE.down, at, button, count);
    this.#mouse(MOUSE.up, at, button, count);
  }
  #setTouchpad(isOn) {
    this.#o.menu.querySelectorAll("[data-help]").forEach((p) => (p.hidden = (p.dataset.help === "pad") !== isOn));
    this.#touch.setPad(isOn);
  }
  /** The picture comes without a pointer, so this side draws one. */
  #showPointer(at) {
    const { pointer } = this.#o;
    pointer.toggleAttribute("hidden", !at); // a drawing has no property for it
    if (at) pointer.style.transform = `translate(${at.x}px, ${at.y}px)`;
  }
  #onTouchClick(at, button, count) {
    this.#click(at, button, count);
    if (button !== 0) return;
    this.#touchedAt = performance.now();
    clearTimeout(this.#keyboardTimer); // of the tap before
    this.#keyboardTimer = setTimeout(() => this.#offerKeyboard(), CURSOR_MS);
  }
  /** The other computer reports the shape of its pointer: over a text field it is a bar. */
  showCursor(kind) {
    this.#cursor = kind;
    this.#o.pointer.classList.toggle("text", kind === "ibeam");
    this.#offerKeyboard();
  }
  #offerKeyboard() {
    const isFresh = performance.now() - this.#touchedAt < CURSOR_LATEST_MS;
    if (!isFresh || this.#cursor !== "ibeam" || this.#stop.signal.aborted || !opensKeyboard()) return;
    this.#touchedAt = -Infinity;
    this.#openKeyboard();
  }
  #openKeyboard() {
    const { field } = this.#o;
    this.#touch.resize(); // notes the size before the keyboard takes its part
    // Closed with the back key of the phone, the field still has the focus.
    if (document.activeElement === field) navigator.virtualKeyboard?.show();
    else field.focus({ preventScroll: true });
  }
  #press(at) {
    this.#mouse(MOUSE.move, at);
    this.#mouse(MOUSE.down, at);
    this.#button = 0;
  }
  #lift(at) {
    this.#sendMove();
    this.#mouse(MOUSE.up, at);
    this.#button = null;
  }
  #scroll(e, move) {
    this.#o.send({
      type: "scroll", ...this.#target(e, MOUSE.move), ...move, modifiers: modifiersOf(e),
    });
  }
  #onWheel(e) {
    e.preventDefault();
    this.#scroll(e, wheelMove(e, this.#o.isAndroid));
  }

  /* ---------- keyboard ---------- */
  #key(code, isDown, modifiers, isRepeat = false) {
    this.#o.send({
      type: "key", window_id: this.#o.windowId(), key_code: code, is_down: isDown, is_repeat: isRepeat, modifiers,
    });
  }
  #tap(code, modifiers = 0) {
    this.#key(code, true, modifiers);
    this.#key(code, false, modifiers);
  }
  #heldBits = () => this.#bar?.take() ?? 0;
  /** With a held key, a sign is a shortcut and not text. */
  #sign(text) {
    const sign = [...text.replaceAll(SENTINEL, "")].at(-1);
    const code = sign && signCode(sign);
    const bits = this.#heldBits();
    if (code !== undefined) this.#tap(code, bits);
    else if (sign) this.#text(sign);
  }
  #text = (text) => text && this.#o.send({ type: "text_commit", window_id: this.#o.windowId(), text });
  #clear() {
    this.#o.field.value = SENTINEL;
    this.#o.field.setSelectionRange(1, 1);
  }
  #onKeyDown(e) {
    // Accents and phone keyboards arrive as input instead.
    if (e.isComposing || ["Dead", "Process", "Unidentified"].includes(e.key)) return;
    const isPaste = (e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "v";
    if (isPaste) return; // continues in #onPaste
    if (isText(e)) {
      e.preventDefault();
      return this.#bar?.isArmed ? this.#sign(e.key) : this.#text(e.key);
    }
    if (["Shift", "Control", "Alt", "AltGraph", "Meta"].includes(e.key)) return;
    const code = keyCode(e);
    if (code === undefined) return;
    e.preventDefault();
    // The same modifiers are sent again on release, even if they were let go first.
    const modifiers = this.#held.get(e.code)?.[1] ?? (modifiersOf(e) | this.#heldBits());
    this.#held.set(e.code, [code, modifiers]);
    this.#key(code, true, modifiers, e.repeat);
  }
  #release(name) {
    const held = this.#held.get(name);
    if (!held) return;
    this.#held.delete(name);
    this.#key(held[0], false, held[1]);
  }
  releaseAll() {
    [...this.#held.keys()].forEach((name) => this.#release(name));
    this.#bar?.release();
  }
  #onInput(e) {
    const { value } = this.#o.field;
    const isWritten = value.replaceAll(SENTINEL, "") !== "";
    if (this.#bar?.isArmed && isWritten && !value.includes("\n")) {
      this.#clear(); // also ends the word the phone keyboard was putting together
      return this.#sign(value);
    }
    if (e.isComposing) return;
    if (e.inputType === "deleteContentBackward" || value === "") this.#tap(KEYS.Backspace, this.#heldBits());
    else {
      const lines = value.replaceAll(SENTINEL, "").split("\n");
      lines.forEach((line, i) => {
        if (i > 0) this.#tap(KEYS.Enter, this.#heldBits());
        this.#text(line);
      });
    }
    this.#clear();
  }
  async #onPaste(e) {
    e.preventDefault();
    const text = e.clipboardData.getData("text/plain");
    if (text) {
      this.#o.send({ type: "clipboard_sync", content_hash: `web-${Date.now()}`, clip_kind: 0, text });
    } else if (e.clipboardData.files.length) {
      const message = await pictureMessage(e.clipboardData.files[0]).catch(() => null);
      if (!message || this.#stop.signal.aborted) return;
      this.#o.send(message);
    }
    this.#tap(LETTERS.V, MODIFIER.ctrl);
  }
  #onMenu({ target }) {
    const button = target.closest("button");
    if (!button) return;
    const { k: choice, q: quality } = button.dataset;
    if (choice === "auto") {
      saveOpensKeyboard(!opensKeyboard());
      return button.setAttribute("aria-checked", String(opensKeyboard()));
    }
    if (choice === "pad") {
      saveTouchpad(!isTouchpad());
      this.#setTouchpad(isTouchpad());
      return button.setAttribute("aria-checked", String(isTouchpad()));
    }
    this.#o.closeMenu();
    if (choice === "type") return this.#openKeyboard();
    if (quality) {
      this.#o.menu.querySelectorAll("[data-q]").forEach((one) => one.setAttribute("aria-checked", String(one === button)));
      this.#o.setQuality(quality);
      return this.focus();
    }
    const [, code, modifiers] = this.menu[choice];
    this.#tap(code, modifiers);
    this.focus();
  }
}
