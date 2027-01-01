// Terminal of the other computer.
import { t } from "./i18n.js";
import { FitAddon } from "/vendor/fit.mjs";
import { Terminal } from "/vendor/xterm.mjs";
import { isAsking } from "./transfers.js";

const SCROLLBACK = 5000;
const ASK_AGAIN_MS = 1000;
const toBase64 = (bytes) => btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join(""));
const fromBase64 = (text) => Uint8Array.from(atob(text), (c) => c.charCodeAt(0));

export class TerminalPanel {
  #o;
  #id = 0;
  #screen = null;
  #fit = new FitAddon();
  #resize = null;
  #asking = null; // timer while the person there is being asked

  constructor(options) {
    this.#o = options;
  }
  open() {
    if (this.#screen) {
      this.#fit.fit();
      return this.#screen.focus();
    }
    this.#screen = new Terminal({
      fontFamily: '"IBM Plex Mono", monospace', fontSize: 13, scrollback: SCROLLBACK, cursorBlink: true,
      theme: { background: "#070b0f", foreground: "#cfe3e0", cursor: "#43d3ad" },
    });
    this.#screen.loadAddon(this.#fit);
    this.#screen.open(this.#o.box);
    this.#fit.fit();
    const send = (bytes) => this.#id && this.#o.send({ type: "term_data", term_id: this.#id, data_b64: toBase64(bytes) });
    this.#screen.onData((text) => {
      if (!this.#id && text === "\r") return this.#start();
      send(new TextEncoder().encode(text));
    });
    this.#screen.onBinary((text) => send(Uint8Array.from(text, (c) => c.charCodeAt(0))));
    this.#screen.onResize(({ cols, rows }) => this.#id && this.#o.send({ type: "term_resize", term_id: this.#id, cols, rows }));
    this.#resize = new ResizeObserver(() => this.#o.box.hidden || this.#fit.fit());
    this.#resize.observe(this.#o.box);
    this.#start();
    this.#screen.focus();
  }
  #start() {
    this.#id = 1 + Math.floor(Math.random() * 0x7ffffffe);
    this.#request();
  }
  #request() {
    const { cols, rows } = this.#screen;
    this.#o.send({ type: "term_open", term_id: this.#id, cols, rows, shell: "", cwd: "" });
  }
  #waitForAnswer() {
    if (!this.#asking) this.#screen.write(`${t("Dort steht jetzt die Frage, ob du die Befehlszeile benutzen darfst.")}\r\n${t("Bis zur Antwort reagieren Maus und Tastatur nicht.")}\r\n`);
    this.#asking = setTimeout(() => {
      if (this.#o.box.hidden) return this.#stopped(t("Es wird nicht mehr auf die Antwort gewartet."));
      this.#request();
    }, ASK_AGAIN_MS);
  }
  #stopped(text) {
    clearTimeout(this.#asking);
    this.#asking = null;
    this.#id = 0;
    this.#screen.write(`\r\n${text}\r\n${t("Eingabetaste drücken, um sie neu zu öffnen.")}\r\n`);
  }

  /** Returns true when the message was meant for this panel. */
  receive(event) {
    if (!["term_open_resp", "term_data", "term_close"].includes(event.type)) return false;
    if (!this.#screen || event.term_id !== this.#id) return true;
    if (event.type === "term_open_resp") {
      if (isAsking(event.error)) this.#waitForAnswer();
      else if (!event.ok) this.#stopped(t("Die Befehlszeile ist dort nicht erlaubt."));
      else this.#asking = null;
    }
    if (event.type === "term_close") this.#stopped(t("Die Befehlszeile wurde beendet."));
    if (event.type === "term_data") {
      const data = fromBase64(event.data_b64 ?? "");
      const id = this.#id;
      // The other side waits until this is written, so a flood cannot fill the memory.
      this.#screen.write(data, () => this.#o.send({ type: "term_credit", term_id: id, credit_bytes: data.length }));
    }
    return true;
  }
  /** The line broke. The other side closes the terminal then. */
  interrupt() {
    if (this.#id) this.#stopped(t("Die Verbindung war unterbrochen."));
  }
  close() {
    clearTimeout(this.#asking);
    if (this.#id) this.#o.send({ type: "term_close", term_id: this.#id });
    this.#resize?.disconnect();
    this.#screen?.dispose();
  }
}
