// Small windows on top of the page.
import { html, icon } from "./markup.js";
import { newPassword } from "./pages.js";

const DAYS = [[1, "1 Tag"], [7, "7 Tage"], [30, "30 Tage"]];
const cancel = html`<button class="btn" type="button" data-a="close">Abbrechen</button>`;
const problem = (d) => html`<p class="err" role="alert">${d.error}</p>`;

const ownPassword = html`<div class="fld"><label for="dpw">Dein Passwort</label><input class="inp" id="dpw" type="password" autocomplete="current-password" required></div>`;

const withPassword = (title, text, button, bad = false) => (d) => html`<h2>${title(d)}</h2><p>${text}</p>
  <form data-f="${d.kind}">${ownPassword}${problem(d)}
  <div class="btns">${cancel}<button class="btn ${bad ? "bad" : "pri"}" ${d.busy ? "disabled" : ""}>${button}</button></div></form>`;

const DIALOGS = {
  unlock: (d) => html`<h2>Diesen Browser freischalten</h2><p>Danach kannst du von hier aus steuern.</p>
    <form data-f="unlock">${ownPassword}
    <div class="fld"><span>Freischalten für</span><div class="seg in" role="group" aria-label="Dauer">${DAYS.map(([n, name]) => html`<button type="button" data-a="days:${n}" aria-pressed="${String(n === d.days)}">${name}</button>`)}</div></div>${problem(d)}
    <div class="btns">${cancel}<button class="btn pri" ${d.busy ? "disabled" : ""}>Freischalten</button></div></form>`,
  block: (d) => html`<h2>${d.name} sperren?</h2><p>Dein Server lässt dieses Gerät ab sofort nicht mehr durch. Eine Verbindung, die gerade direkt läuft, kann noch weitergehen, bis jemand sie beendet.</p><p>Zum Entsperren brauchst du dein Passwort.</p>
    <form data-f="block">${problem(d)}<div class="btns">${cancel}<button class="btn bad" ${d.busy ? "disabled" : ""}>Sperren</button></div></form>`,
  everywhere: withPassword((d) => `${d.name} überall sperren`, "Damit erfahren auch die Computer selbst von der Sperre, sobald sie sich wieder melden. Sinnvoll, wenn ein Gerät verloren ging.", "Überall sperren", true),
  allow: withPassword((d) => `${d.name} entsperren`, "Danach darf dieses Gerät wieder steuern.", "Entsperren"),
  computer: (d) => html`<h2>Rechner hinzufügen</h2><p>Die Nummer steht am anderen Computer im Fenster von SelfRemote. Ohne „Erlauben“ geht es nur, wenn SelfRemote dort fest installiert ist.</p>
    <form data-f="computer"><div class="fld"><label for="cname">Name</label><input class="inp" id="cname" required maxlength="30" placeholder="Zum Beispiel Büro-PC"></div><div class="fld"><label for="ccode">Nummer</label><input class="inp num" id="ccode" required inputmode="numeric" autocomplete="off" pattern="\\s*([0-9]\\s*){9}" title="Neun Ziffern" placeholder="000 000 000"></div>${problem(d)}
    <div class="btns">${cancel}<button class="btn pri">Hinzufügen</button></div></form>`,
  forget: (d) => html`<h2>${d.name} entfernen?</h2><p>Der Rechner verschwindet nur aus dieser Liste. Am Rechner selbst ändert sich nichts.</p>
    <form data-f="forget">${problem(d)}<div class="btns">${cancel}<button class="btn bad">Entfernen</button></div></form>`,
  page: (d) => html`<h2>Download-Seite bearbeiten</h2><p>Leere Felder zeigen den üblichen Text. Auf Englisch steht immer der übliche Text.</p>
    <form data-f="page"><div class="fld"><label for="ptitle">Überschrift</label><input class="inp" id="ptitle" maxlength="40" placeholder="Fernhilfe" value="${d.page.title}"></div><div class="fld"><label for="ptext">Satz darunter</label><input class="inp" id="ptext" maxlength="140" value="${d.page.text}"></div>
    <div class="fld"><label for="pimprint">Link zu deinem Impressum</label><input class="inp" id="pimprint" type="url" maxlength="200" placeholder="https://meine-domain.de/impressum" value="${d.page.imprint}"><span>Eine Seite, die jeder öffnen kann, braucht in Deutschland oft ein Impressum. Für Einmal-Links ist das Feld nicht nötig.</span></div>${problem(d)}
    <div class="btns">${cancel}<button class="btn pri">Speichern</button></div></form>`,
  link: (d) => html`<h2>Einmal-Link</h2><p>Schick ihn der Person, der du hilfst. Er gilt 24 Stunden und für einen Download. Du siehst ihn nur jetzt.</p>
    <div class="fld"><input class="inp num" id="onelink" readonly value="${d.link}" aria-label="Einmal-Link"></div>${problem(d)}
    <div class="btns"><button class="btn" data-a="close">Fertig</button><button class="btn pri" data-a="copylink">Link kopieren</button></div>`,
  program: (d) => html`<h2>Admin-Programm freischalten</h2><p>Das Admin-Programm zeigt beim ersten Öffnen eine Gerätekennung. Füge sie hier ein. Du bekommst eine Datei, die du dort auswählst.</p>
    <form data-f="program"><div class="fld"><label for="did">Gerätekennung</label><input class="inp num" id="did" autocomplete="off" spellcheck="false" maxlength="100" required></div>${ownPassword}${problem(d)}
    <div class="btns">${cancel}<button class="btn pri" ${d.busy ? "disabled" : ""}>Datei speichern</button></div></form>`,
  password: (d) => html`<h2>Passwort ändern</h2><p>Alle anderen Geräte werden dabei abgemeldet.</p>
    <form data-f="password"><div class="fld"><label for="pold">Bisheriges Passwort</label><input class="inp" id="pold" type="password" autocomplete="current-password" required></div>${newPassword}${problem(d)}
    <div class="btns">${cancel}<button class="btn pri" ${d.busy ? "disabled" : ""}>Speichern</button></div></form>`,
  backup: withPassword(() => "Sicherung speichern", "Mit dieser Datei legst du ein neues Passwort fest, falls du deins vergisst. Wer sie hat, kann deinen Server übernehmen. Bewahre sie nicht offen auf.", "Speichern"),
  fresh: () => html`<h2>Speichere deine Sicherung</h2><p>Vergisst du dein Passwort, hilft nur noch diese Datei. Lege sie auf einen USB-Stick und gib sie niemandem. Sonst brauchst du sie nie.</p>
    <div class="btns"><button class="btn" data-a="close">Später</button><button class="btn pri" data-a="backup">${icon("down")}Sicherung speichern</button></div>`,
  coffee: () => html`<h2>Hat dir SelfRemote geholfen?</h2><p>Es ist kostenlos und ohne Werbung. Wenn du magst, kannst du die Arbeit daran mit einem Kaffee unterstützen.</p>
    <div class="btns"><button class="btn" data-a="coffee:never">Nicht mehr zeigen</button><button class="btn" data-a="coffee:later">Später</button><a class="btn pri" data-a="coffee:never" href="https://ko-fi.com/s3lfcod3r" target="_blank" rel="noopener noreferrer">${icon("cup")}Spenden</a></div>`,
};

export const isDialog = (kind) => Object.hasOwn(DIALOGS, kind);
export const dialogBox = (d) =>
  html`<div class="ov" data-overlay><div class="dlg" role="dialog" aria-modal="true">${DIALOGS[d.kind](d)}</div></div>`;
