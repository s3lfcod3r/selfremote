// Everything a session offers besides picture, files and terminal: choice of a
// screen, drawing, chat, facts, picture to keep, restart and admin rights.
import { t } from "./i18n.js";
import { answerText, factRows, isCode, isQuestion, photoName, readHost, RESTARTING, screenText } from "./assist-parts.js";
import { ChatPanel } from "./chat-panel.js";
import { el, saveFile } from "./dom.js";
import { Drawing } from "./drawing.js";

const NOTE_MS = 6000;
const NEW_MESSAGE = t("Neue Nachricht im Chat.");
const QUESTION_MS = 125_000; // the other side stops asking a little earlier
const RESTART_MS = 5 * 60_000; // still there after that: the restart was stopped

export class AssistPanel {
  #comeback = { number: "", until: 0 };
  #o;
  #box;
  #host = null;
  #asked = new Set();
  #chat;
  #drawing;
  #noteTimer;

  /**
   * `box` is the session, `send` takes one message. `isWhole` tells whether the whole
   * screen is shown, `showWhole` changes to it, `hasPicture` whether there is one.
   */
  constructor(options) {
    this.#o = options;
    const { box, signal } = options;
    this.#box = box;
    const send = (assist) => options.send({ type: "assist", assist });
    this.#send = send;
    this.#drawing = new Drawing({ surface: this.#find(".malen"), canvas: this.#find(".screen"), send, signal });
    this.#chat = new ChatPanel({ box: this.#find(".chat"), send, signal, onUnread: (isNew) => this.#showUnread(isNew) });
    box.addEventListener("click", (e) => this.#onClick(e), { signal });
    // Before the field that sends every key to the other computer.
    box.addEventListener("keydown", (e) => this.#onKey(e), { signal, capture: true });
    this.connected();
  }
  #send;
  /** The number the computer comes back with, while it restarts. */
  get comeback() {
    return Date.now() < this.#comeback.until ? this.#comeback.number : "";
  }
  #find = (selector) => this.#box.querySelector(selector);

  /** The line is there, for the first time or again. Older programs do not answer. */
  connected() {
    this.#send({ kind: "ask", what: "host" });
  }
  /** The line broke: nobody knows what the other side can do now. */
  interrupt() {
    this.#host = null;
    this.#asked.clear();
    this.#note("");
    this.closeMenus();
    this.#draw();
  }
  close() {
    clearTimeout(this.#noteTimer);
    this.#drawing.stop();
  }
  closeMenus() {
    this.#box.querySelectorAll("[data-menu]").forEach((menu) => this.#openMenu(menu.dataset.menu, false));
  }
  /** Another window or the whole screen is shown now. */
  onTarget() {
    this.#draw();
  }

  receive(message) {
    if (message?.kind === "host") this.#onHost(readHost(message));
    if (message?.kind === "text" && this.#host?.canChat) this.#chat.receive(message.text);
    if (message?.kind === "answer") this.#onAnswer(message);
  }
  #onHost(host) {
    if (this.#host && this.#host.screen !== host.screen) this.#stopDrawing();
    this.#host = host;
    this.#draw();
  }
  /** Only an answer to a question of this side counts, or the news that an announced restart was called off. */
  #onAnswer(answer) {
    const { what, outcome } = answer;
    const text = answerText(answer);
    const isCalledOff = what === "restart" && outcome === "failed" && Boolean(this.comeback);
    if (!isQuestion(what) || text === null || (!this.#asked.has(what) && !isCalledOff)) return;
    if (isCalledOff) this.#comeback = { number: "", until: 0 };
    if (outcome === "waiting") return this.#note(text, QUESTION_MS);
    this.#asked.delete(what);
    const isDone = outcome === "done";
    if (isDone && what === "info") this.#showFacts(answer.facts);
    if (isDone && what === "restart" && isCode(answer.number)) {
      this.#comeback = { number: answer.number, until: Date.now() + RESTART_MS };
      this.#stopDrawing();
    }
    this.#note(text, text === RESTARTING ? QUESTION_MS : NOTE_MS);
  }
  #ask(what) {
    this.#asked.add(what);
    this.#note(t("Anfrage gesendet."), NOTE_MS);
    this.#send({ kind: "ask", what });
  }

  /* ---------- what is shown ---------- */
  #show(action, isShown) {
    this.#box.querySelectorAll(`.tools [data-h=${action}],.mehr [data-h=${action}]`).forEach((button) => (button.hidden = !isShown));
  }
  #press(action, isOn) {
    this.#find(`.tools [data-h=${action}]`)?.setAttribute("aria-pressed", String(isOn));
  }
  #draw() {
    const host = this.#host;
    const canDraw = Boolean(host?.canDraw) && this.#o.isWhole();
    if (!canDraw) this.#stopDrawing();
    this.#show("screens", host?.screens.length > 1);
    this.#show("draw", Boolean(host?.canDraw));
    const pen = this.#find(".tools [data-h=draw]");
    pen.disabled = !canDraw;
    pen.title = canDraw || !host ? t("Zeichnen") : t("Zeichnen geht nur auf dem ganzen Bildschirm");
    this.#show("chat", Boolean(host?.canChat) || this.#chat.isOpen);
    this.#chat.setReady(Boolean(host?.canChat));
    this.#show("info", host?.canInfo);
    this.#show("restart", host?.canRestart);
    this.#show("elevate", host?.canElevate || host?.isElevated);
    const rights = this.#find(".mehr [data-h=elevate]");
    rights.disabled = Boolean(host?.isElevated);
    rights.querySelector(".row>span").textContent = host?.isElevated ? t("Admin-Rechte sind an") : t("Admin-Rechte anfragen");
    this.#drawScreens(host);
  }
  #drawScreens(host) {
    const box = this.#find(".schirme"), doc = box.ownerDocument;
    box.replaceChildren(...(host?.screens ?? []).map((screen, i) => {
      const { title, more } = screenText(screen, i);
      const button = el(doc, "button", "", el(doc, "span", "lang", title, el(doc, "small", "dim zeile", more)), el(doc, "b"));
      button.dataset.screen = screen.id;
      button.setAttribute("role", "radio");
      button.setAttribute("aria-checked", String(screen.id === host.screen && this.#o.isWhole()));
      return button;
    }));
  }
  #showFacts(facts) {
    const list = this.#find(".infos dl"), doc = list.ownerDocument;
    const rows = factRows(facts);
    if (!rows.length) return this.#note(answerText({ what: "info", outcome: "failed" }), NOTE_MS);
    list.replaceChildren(...rows.flatMap(([name, text]) => [el(doc, "dt", "", name), el(doc, "dd", "", text)]));
    this.#find(".infos").hidden = false;
  }
  #showUnread(isNew) {
    this.#find(".tools [data-h=chat]").classList.toggle("neu", isNew);
    if (isNew) this.#note(NEW_MESSAGE, NOTE_MS);
    else if (this.#find(".meldung").textContent === NEW_MESSAGE) this.#note("");
  }
  #note(text, ms = NOTE_MS) {
    const box = this.#find(".meldung");
    clearTimeout(this.#noteTimer);
    box.textContent = text;
    box.hidden = !text;
    if (text) this.#noteTimer = setTimeout(() => (box.hidden = true), ms);
  }
  #openMenu(name, isOpen) {
    this.#find(`[data-menu=${name}]`).hidden = !isOpen;
    this.#press(name, isOpen);
  }

  /* ---------- buttons ---------- */
  #onClick({ target }) {
    const screen = target.closest("[data-screen]");
    if (screen) return this.#chooseScreen(Number(screen.dataset.screen));
    // A button of the session, also one in the menu for narrow screens.
    if (target.closest("[data-s]")) return this.closeMenus();
    const action = target.closest("[data-h]")?.dataset.h;
    if (Object.hasOwn(this.#actions, action ?? "")) this.#actions[action]();
  }
  #toggleMenu(name) {
    const isOpen = !this.#find(`[data-menu=${name}]`).hidden;
    this.closeMenus();
    this.#o.closeMenus();
    this.#openMenu(name, !isOpen);
  }
  #actions = {
    more: () => this.#toggleMenu("more"),
    screens: () => this.#toggleMenu("screens"),
    draw: () => (this.#drawing.isOn ? this.#stopDrawing(true) : this.#startDrawing()),
    wipe: () => this.#drawing.clear(),
    chat: () => this.#toggleChat(),
    photo: () => this.#takePhoto(),
    info: () => this.#fromMenu(() => this.#ask("info")),
    "info-close": () => {
      this.#find(".infos").hidden = true;
      this.#o.focus();
    },
    elevate: () => this.#fromMenu(() => this.#ask("elevate")),
    restart: () => this.#confirmRestart(true),
    "restart-no": () => this.#confirmRestart(false),
    "restart-yes": () => {
      this.#confirmRestart(false);
      this.#ask("restart");
    },
  };
  #fromMenu(work) {
    this.closeMenus();
    work();
    this.#o.focus();
  }
  #chooseScreen(id) {
    this.closeMenus();
    this.#stopDrawing();
    if (!this.#o.isWhole()) this.#o.showWhole();
    if (id !== this.#host?.screen) this.#send({ kind: "screen", id });
    this.#o.focus();
  }
  #toggleChat() {
    this.closeMenus();
    if (this.#chat.isOpen) {
      this.#chat.close();
      this.#o.focus();
    } else this.#chat.open();
    this.#press("chat", this.#chat.isOpen);
    this.#o.onLayout();
  }
  #confirmRestart(isOpen) {
    this.closeMenus();
    this.#find(".neustart").hidden = !isOpen;
    if (isOpen) this.#find("[data-h=restart-no]").focus();
    else this.#o.focus();
  }
  #startDrawing() {
    this.closeMenus();
    this.#o.closeMenus();
    this.#o.releaseAll();
    this.#drawing.start();
    this.#showDrawing(true);
  }
  #stopDrawing(isByHand = false) {
    if (!this.#drawing.isOn) return;
    this.#drawing.stop();
    this.#showDrawing(false);
    if (isByHand) this.#o.focus();
  }
  #showDrawing(isOn) {
    this.#find(".malleiste").hidden = !isOn;
    this.#press("draw", isOn);
  }
  #takePhoto() {
    this.#fromMenu(() => {
      if (!this.#o.hasPicture()) return this.#note(t("Es ist noch kein Bild da."));
      this.#find(".screen").toBlob((blob) => {
        if (!blob) return this.#note(answerText({ what: "info", outcome: "failed" }));
        saveFile(blob, photoName(new Date()));
        this.#note(t("Bildschirmfoto gespeichert."));
      }, "image/png");
    });
  }
  #onKey(e) {
    if (e.key !== "Escape") return;
    const isAsking = !this.#find(".neustart").hidden;
    if (!isAsking && !this.#drawing.isOn) return;
    e.preventDefault();
    e.stopPropagation();
    if (isAsking) this.#confirmRestart(false);
    else this.#stopDrawing(true);
  }
}
