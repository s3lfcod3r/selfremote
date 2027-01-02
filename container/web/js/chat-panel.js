// Writing with the person at the other computer. The messages live in this
// page only and are gone with the session. They are never markup.
import { locale, t } from "./i18n.js";
import { el } from "./dom.js";
import { html, icon } from "./markup.js";

export const MAX_TEXT = 2000;
const MAX_MESSAGES = 500;
const clock = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit" });

/** The text as it is sent or shown, "" when there is nothing in it. */
export const cleanText = (text) => (typeof text === "string" ? text.replace(/\r\n?/g, "\n").trim().slice(0, MAX_TEXT) : "");

export const chatMarkup = html`<div class="kopf row"><h2 class="grow">Chat</h2><button type="button" class="ibtn" data-h="chat" aria-label="Chat schließen">${icon("x")}</button></div>
  <div class="verlauf" role="log" aria-live="polite" tabindex="0" aria-label="Nachrichten"><p class="dim">Die Nachrichten sind weg, sobald die Verbindung endet.</p></div>
  <form class="inrow"><textarea class="inp" rows="2" maxlength="${MAX_TEXT}" aria-label="Nachricht" placeholder="Nachricht"></textarea><button class="btn pri" aria-label="Senden">${icon("right")}</button></form>`;

export class ChatPanel {
  #o;
  #field;
  #log;

  /** `onUnread` gets true when a message came that nobody has seen, false once the chat is open. */
  constructor(options) {
    this.#o = options;
    const { box, signal } = options;
    box.innerHTML = String(chatMarkup);
    this.#field = box.querySelector("textarea");
    this.#log = box.querySelector(".verlauf");
    box.querySelector("form").addEventListener("submit", (e) => {
      e.preventDefault();
      e.stopPropagation();
      this.#send();
    }, { signal });
    this.#field.addEventListener("keydown", (e) => {
      if (e.key !== "Enter" || e.shiftKey || e.isComposing) return;
      e.preventDefault();
      this.#send();
    }, { signal });
  }
  get isOpen() {
    return !this.#o.box.hidden;
  }
  open() {
    this.#o.box.hidden = false;
    this.#o.onUnread(false);
    this.#log.scrollTop = this.#log.scrollHeight;
    // Would open the keyboard of a phone over the messages.
    if (matchMedia("(hover:hover)").matches) this.#field.focus({ preventScroll: true });
  }
  close() {
    this.#o.box.hidden = true;
  }
  /** What is typed stays while the line is broken. */
  setReady(isReady) {
    this.#o.box.querySelector("form .btn").disabled = !isReady;
  }
  receive(raw) {
    const text = cleanText(raw);
    if (!text) return;
    this.#show(t("Andere Person"), text, "");
    if (!this.isOpen) this.#o.onUnread(true);
  }
  #send() {
    const text = cleanText(this.#field.value);
    if (!text || this.#o.box.querySelector("form .btn").disabled) return;
    this.#o.send({ kind: "text", text });
    this.#field.value = "";
    this.#show("Du", text, "ich");
  }
  #show(who, text, name) {
    const doc = this.#log.ownerDocument;
    const isAtEnd = this.#log.scrollHeight - this.#log.scrollTop - this.#log.clientHeight < 40;
    this.#log.append(el(doc, "div", `satz ${name}`, el(doc, "small", "dim", `${who}, ${clock.format(Date.now())}`), el(doc, "p", "", text)));
    while (this.#log.children.length > MAX_MESSAGES) this.#log.firstElementChild.remove();
    if (isAtEnd || name) this.#log.scrollTop = this.#log.scrollHeight;
  }
}
