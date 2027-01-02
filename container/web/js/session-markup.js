// The markup of a session: bar, picture, panels and the line at the bottom.
// Buttons with data-s belong to session.js, those with data-h to assist.js.
import { t } from "./i18n.js";
import { html, icon } from "./markup.js";

const tool = (sort, action, sign, label, { on = false, name = "", hidden = false } = {}) =>
  html`<button class="t ${name}" data-${sort}="${action}" aria-label="${label}" title="${label}" aria-pressed="${String(on)}" ${hidden ? "hidden" : ""}>${icon(sign)}<span>${label}</span></button>`;
const s = (...rest) => tool("s", ...rest);
const h = (...rest) => tool("h", ...rest);
/** A line of the menu. With `pressed` it can be on or off. */
const entry = (sort, action, sign, label, { name = "", hidden = false, pressed = null } = {}) =>
  html`<button class="${name}" data-${sort}="${action}" ${pressed === null ? "" : html`aria-pressed="${String(pressed)}"`} ${hidden ? "hidden" : ""}><span class="row">${icon(sign)}<span>${label}</span></span></button>`;

// What a narrow screen has no room for in the bar is in the menu there.
const WIDE = { name: "breit" };
const bar = ({ name, isAndroid, canDetach }) => html`<div class="tools"><span class="wer">${name}</span><span class="grow"></span>
  ${s("sound", "vol", t("Ton"), { ...WIDE, on: true })}${s("voice", "mic", t("Sprechen"))}${h("chat", "chat", t("Chat"), { hidden: true })}${h("draw", "pen", t("Zeichnen"), { hidden: true })}${h("screens", "pc", t("Bildschirm"), { ...WIDE, hidden: true })}
  ${s("files", "file", t("Dateien"), WIDE)}${!isAndroid && s("terminal", "term", t("Befehlszeile"), WIDE)}${!isAndroid && s("windows", "win", t("Fenster"), WIDE)}${s("keys", "kb", t("Tasten und Bild"))}
  ${canDetach && s("detach", "out", t("Ablösen"), { name: "breit knapp" })}${s("full", "full", t("Vollbild"), { name: "breit knapp" })}${h("more", "more", t("Mehr"))}<button class="btn bad" data-s="end">Trennen</button></div>`;

const NARROW = { name: "eng", pressed: false };
const moreMenu = (isAndroid) => html`<div class="menu mehr" data-menu="more" hidden>
  ${entry("h", "screens", "pc", t("Bildschirm"), { name: "eng", hidden: true })}${entry("s", "sound", "vol", t("Ton"), { ...NARROW, pressed: true })}${entry("s", "files", "file", t("Dateien"), NARROW)}
  ${!isAndroid && entry("s", "terminal", "term", t("Befehlszeile"), NARROW)}${!isAndroid && entry("s", "windows", "win", t("Fenster"), NARROW)}${entry("s", "full", "full", t("Vollbild"), { name: "eng" })}
  ${entry("h", "photo", "photo", t("Bildschirmfoto"))}${entry("h", "info", "info", t("PC-Infos"), { hidden: true })}${entry("h", "elevate", "shield", t("Admin-Rechte anfragen"), { hidden: true })}${entry("h", "restart", "again", t("Neu starten"), { hidden: true })}</div>`;

const assistParts = html`<canvas class="malen" tabindex="-1" aria-label="Fläche zum Zeichnen" hidden></canvas>
  <div class="malleiste" hidden><span>Du zeichnest. Klicks gehen nicht an den anderen Computer.</span><button class="btn" data-h="wipe">Löschen</button><button class="btn pri" data-h="draw">Fertig</button></div>
  <p class="meldung" role="status" hidden></p>
  <div class="menu schirme" data-menu="screens" role="radiogroup" aria-label="Welcher Bildschirm wird gezeigt" hidden></div>
  <section class="menu infos" aria-label="PC-Infos" hidden><div class="row"><h2 class="grow">PC-Infos</h2><button class="ibtn" data-h="info-close" aria-label="PC-Infos schließen">${icon("x")}</button></div><dl></dl></section>`;
const restartQuestion = html`<div class="ov neustart" hidden><div class="dlg" role="alertdialog" aria-modal="true" aria-labelledby="neustart"><h2 id="neustart">Computer neu starten?</h2>
  <p>Die Person wird vorher gefragt. Was dort nicht gespeichert ist, geht verloren. Danach verbindet sich diese Seite von selbst wieder.</p>
  <div class="btns"><button class="btn" data-h="restart-no">Abbrechen</button><button class="btn bad" data-h="restart-yes">Neu starten</button></div></div></div>`;

const picture = ({ name, isAndroid }) => html`<div class="vp"><canvas class="screen" tabindex="-1" aria-label="Bildschirm von ${name}"></canvas><textarea class="keys" aria-label="Eingabe für ${name}" autocapitalize="off" autocomplete="off" autocorrect="off" spellcheck="false"></textarea>
  <svg class="zeiger nur-touch" viewBox="0 0 24 24" aria-hidden="true" hidden><path class="pfeil" d="M1 1v17l4.4-4 3 6.6 3-1.4-3-6.4H14.5Z"/><path class="strich" d="M-4 -9h8M-4 9h8M0-9V9"/></svg>
  <div class="leer"><i class="spin"></i><span>Warte auf das Bild</span></div>${assistParts}<div class="menu tasten" hidden></div><div class="menu fenster" hidden></div>${moreMenu(isAndroid)}</div>`;

/** `name` comes from the other side and is escaped by `html`. */
export const sessionMarkup = (view) => html`<div class="ses">${bar(view)}
  <p class="nur-sehen" role="status" hidden></p>
  <div class="sb">${picture(view)}<div class="teiler" role="separator" aria-orientation="vertical" aria-label="Breite der Befehlszeile" tabindex="0" hidden></div><div class="term" hidden></div><section class="chat" aria-label="Chat" hidden></section><section class="dateien" aria-label="Dateien" hidden></section></div><div class="leiste nur-touch" role="toolbar" aria-label="Sondertasten" hidden></div>
  <div class="stat"><span class="row"><i class="dot warn"></i><span data-link>Verbindung wird aufgebaut</span></span><span data-detour></span><span data-voice role="status"></span><span class="num" data-time>00:00</span><span class="num weg" data-fps></span><span class="num weg" data-size></span><span class="num weg" data-rtt></span><span class="grow"></span><button class="link" data-s="log">Protokoll speichern</button></div>${restartQuestion}</div>`;
