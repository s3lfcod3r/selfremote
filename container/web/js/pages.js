// The areas of the web interface. Everything here only turns the state into markup.
import { t } from "./i18n.js";
import { MIN_PASSWORD } from "./vault.js";
import { guide } from "./guide.js";
import { bytes, day, html, icon, logo, minutes, spaced, sw, when, wordmark } from "./markup.js";

const CODE_LEN = 9;
const NAV = [["verbinden", "plug", t("Verbinden")], ["uebersicht", "pulse", t("Übersicht")], ["geraete", "key", t("Geräte")],
  ["programme", "down", t("Programme")], ["einstellungen", "gear", t("Einstellungen")]];
const CHECKS = [
  [t("Adresse gefunden"), t("Diese Adresse gibt es nicht. Prüfe den DNS-Eintrag deiner Domain.")],
  [t("Verschlüsselung in Ordnung"), t("Kein gültiges https. Prüfe Zertifikat und Port 443 am Reverse-Proxy.")],
  [t("Verbindung bleibt offen"), t("Die Verbindung bricht ab. Schalte im Reverse-Proxy WebSockets ein.")],
  [t("Führt zu diesem Server"), t("Unter dieser Adresse antwortet ein anderer Server. Prüfe das Ziel im Reverse-Proxy.")],
];
const THEMES = [["auto", t("Automatisch")], ["light", t("Hell")], ["dark", t("Dunkel")]];

const UNLOCK_ONCE = html`Einmal ${html`<button class="link" data-a="dialog:program">freischalten</button>`}, dann ist es deins. Steht nicht auf der Download-Seite.`;

const section = (title, extra = "") => html`<div class="sec"><h2>${title}</h2>${extra}</div>`;
/** True while this page tries to reach a computer. */
export const isCalling = ({ phase }) => ["search", "ask", "restart"].includes(phase);
const isFine = (check) => check?.steps.every(Boolean);

function dial(view) {
  const { server, device, call } = view;
  if (!server.browserControl) {
    return html`<div class="note">${icon("lock")}<p><b>Steuern im Browser ist aus</b>Du kannst es in den Einstellungen einschalten. Das Admin-Programm geht immer.</p><button class="btn" data-a="page:einstellungen">Zu den Einstellungen</button></div>`;
  }
  if (!device) {
    return html`<div class="note">${icon("lock")}<p><b>Dieser Browser ist noch nicht freigeschaltet</b>Dafür brauchst du nur dein Passwort.</p><button class="btn pri" data-a="dialog:unlock">Freischalten</button></div>`;
  }
  if (isCalling(call)) {
    const [head, text] = {
      search: [t("Verbindung wird aufgebaut"), call.name],
      ask: [t("Warte auf Erlaubnis"), t("Die andere Person muss jetzt auf „Erlauben“ drücken.")],
      restart: [t("Der Computer startet neu"), t("Sobald die Person sich angemeldet hat, wird sie wieder gefragt. Diese Seite verbindet sich bis zu 15 Minuten lang von selbst. Lass sie so lange offen.")],
    }[call.phase];
    return html`<div class="wait" role="status"><i class="spin"></i><span class="grow"><b>${head}</b><br><span class="dim">${text}</span></span><button class="btn" data-a="cancel">Abbrechen</button></div>`;
  }
  if (call.phase === "failed") {
    return html`<div class="wait no" role="alert"><span class="grow"><b>${call.head}</b><br><span class="dim">${call.text}</span></span><button class="btn" data-a="cancel">Neue Nummer eingeben</button></div>`;
  }
  return html`<form class="dial" data-f="call"><input class="idin" id="code" inputmode="numeric" autocomplete="off" maxlength="11" placeholder="000 000 000" aria-label="Nummer der anderen Person" value="${spaced(view.typed)}"><button class="btn pri" id="go" ${view.typed.length < CODE_LEN ? "disabled" : ""}>Verbinden</button></form>
    <p class="err" role="alert">${call.phase === "missing" && t("Diese Nummer ist nicht online. Ist das Hilfe-Programm noch offen?")}</p>`;
}

function computer(view, { code, name, online, changed }) {
  const may = view.server.browserControl && view.device && !isCalling(view.call);
  const state = changed ? t("Unter dieser Nummer meldet sich jetzt ein anderer Computer") : spaced(code);
  return html`<div class="li">${icon("pc")}<span class="grow">${name}<small>${state}</small></span>
    <span class="st"><i class="dot ${changed ? "warn" : online ? "" : "off"}"></i>${online ? "Online" : "Offline"}</span>
    ${online && !changed && html`<button class="btn" data-a="own:${code}" ${may ? "" : "disabled"}>Verbinden</button>`}
    <button class="ibtn" data-a="dialog:forget:${code}" aria-label="${name} entfernen">${icon("bin")}</button></div>`;
}

const PAGES = {
  verbinden(view) {
    const { computers, helps } = view.server;
    return html`<h1>Nummer eingeben</h1>${dial(view)}
    ${section(t("Meine Rechner"), html`<button class="link" data-a="dialog:computer">Rechner hinzufügen</button>`)}
    <div class="list">${computers.length ? computers.map((c) => computer(view, c)) : html`<div class="li dim">Hier merkst du dir Computer, denen du öfter hilfst.</div>`}</div>
    ${section(t("Zuletzt geholfen"))}
    <div class="list">${helps.length ? helps.map((h) => html`<div class="li">${icon("clock")}<span class="grow">${h.name}<small>${when(h.started)}</small></span><span class="r">${minutes(h.seen - h.started)}</span></div>`) : html`<div class="li dim">Noch keine Verbindung über den Browser.</div>`}</div>`;
  },

  uebersicht({ server }) {
    const { check, address, checking, live, traffic, version } = server;
    const broken = address && check && !isFine(check);
    const [head, lead] = !address ? [t("Der Server läuft"), t("Trage in den Einstellungen deine Adresse ein, damit Geräte ihn von überall erreichen.")]
      : broken ? [t("Da stimmt etwas nicht"), CHECKS[check.steps.indexOf(false)][1]]
        : isFine(check) ? [t("Alles läuft"), t("Dein Server ist erreichbar und nimmt neue Verbindungen an.")]
          : [t("Der Server läuft"), t("Die Adresse wird gerade geprüft.")];
    const mark = (ok) => (ok ? icon("ok", "ok") : icon("warn", "no"));
    return html`<h1>${head}</h1><p class="lead">${lead}</p>
    ${section(t("Gerade verbunden"))}<div class="list">${live.length ? live.map((l) => html`<div class="li">${icon(l.browser ? "globe" : "plug")}<span class="grow">${t("{0} hilft {1}", l.admin || t("Ein Admin-Gerät"), l.name || t("einem Computer"))}${l.code && html` <span class="num">${spaced(l.code)}</span>`}<small>${l.direct ? t("Direkt verbunden, das Bild läuft nicht über deinen Server") : t("Läuft gerade über deinen Server")}</small></span></div>`) : html`<div class="li dim">Gerade ist niemand verbunden.</div>`}</div>
    ${section(t("Server"), address && html`<button class="link" data-a="check" ${checking ? "disabled" : ""}>Neu prüfen</button>`)}<div class="list">
    ${address && check && html`<div class="li">${mark(isFine(check))}<span class="grow">${isFine(check) ? t("Von außen erreichbar") : t("Nicht richtig erreichbar")}<small class="num">${address}</small></span><span class="r">${when(check.at)}</span></div>
    ${check.days !== null && html`<div class="li">${mark(check.days > 7)}<span class="grow">Zertifikat gültig<small>noch ${check.days} Tage</small></span></div>`}`}
    <div class="li">${icon("ok", "ok")}<span class="grow">SelfRemote<small>Version ${version}</small></span></div></div>
    ${section(t("Über deinen Server geleitet"))}<div class="list"><div class="li"><span class="grow">Heute</span><span class="num">${bytes(traffic.today)}</span></div><div class="li"><span class="grow">Dieser Monat</span><span class="num">${bytes(traffic.month)}</span></div></div>
    <p class="hintline">Meist verbinden sich die Geräte direkt. Nur wenn das nicht klappt, läuft das Bild über deinen Server.</p>`;
  },

  geraete(view) {
    const { devices } = view.server;
    const own = view.device?.key;
    const name = (d) => (d.key === own ? t("Dieser Browser") : d.name || t("Admin-Gerät"));
    const row = (d) => html`<div class="li">${icon(d.browser ? "globe" : "key")}<span class="grow">${name(d)}<small>${d.key === own ? t("Freigeschaltet bis {0}", day(d.expires)) : t("Zuletzt benutzt: {0}, freigeschaltet bis {1}", when(d.seen), day(d.expires))}</small></span>
      <span class="acts">${d.key === own && html`<button class="btn" data-a="dialog:unlock">Verlängern</button>`}<button class="btn bad" data-a="dialog:block:${d.key}">Sperren</button></span></div>`;
    const blockedRow = (d) => html`<div class="li">${icon("lock")}<span class="grow">${d.name || t("Admin-Gerät")}<small>${d.everywhere ? t("Überall gesperrt") : t("Auf deinem Server gesperrt")}</small></span>
      <span class="acts">${!d.everywhere && html`<button class="btn" data-a="dialog:everywhere:${d.key}">Überall sperren</button>`}<button class="btn" data-a="dialog:allow:${d.key}">Entsperren</button></span></div>`;
    const [open, blocked] = [devices.filter((d) => !d.blocked), devices.filter((d) => d.blocked)];
    return html`<h1>Wer darf steuern</h1><p class="lead">Nur Geräte, die du freigeschaltet hast, können sich mit anderen Computern verbinden. Hier stehen alle, die sich schon gemeldet haben.</p>
    ${section(t("Freigeschaltet"), html`<button class="link" data-a="dialog:program">Admin-Programm freischalten</button>`)}<div class="list">${open.length ? open.map(row) : html`<div class="li dim">Noch hat sich kein Gerät gemeldet.</div>`}</div>
    ${view.server.browserControl && !view.device && html`<div class="note">${icon("lock")}<p><b>Dieser Browser ist nicht freigeschaltet</b>Er kann sich mit keinem Computer verbinden.</p><button class="btn pri" data-a="dialog:unlock">Freischalten</button></div>`}
    ${blocked.length > 0 && html`${section(t("Gesperrt"))}<div class="list">${blocked.map(blockedRow)}</div>`}`;
  },

  programme({ server: { programs, page, links, address } }) {
    const row = (name, sign, title, text) => html`<div class="prog">${icon(sign)}<div><h2>${title}${programs[name]?.version && html` <span class="ver num">${programs[name].version}</span>`}</h2><p>${programs[name]?.needsAddress ? t("Trage zuerst in den Einstellungen deine Adresse ein. Sie kommt beim Herunterladen in das Programm.") : programs[name] ? text : html`Noch nicht da. Lege ${html`<span class="num">${programs.names[name]}</span>`} in den Ordner ${html`<span class="num">programs</span>`} im Datenordner.`}</p></div>
      ${programs[name] && !programs[name].needsAddress ? html`<a class="btn" href="/download/${name}">${icon("down")}Herunterladen</a>` : html`<span></span>`}</div>`;
    return html`<h1>Programme</h1><p class="lead">Diese Dateien bietet dein Server zum Herunterladen an.</p>
    ${section(t("Für Leute, denen du hilfst"))}<div class="list">
    ${row("windows", "win", t("Hilfe-Programm für Windows"), programs.windows?.address ? html`Eine Datei, nur öffnen. Gehört zu ${html`<span class="num wrap">${programs.windows.address.replace("https://", "")}</span>`}.` : t("Eine Datei, nur öffnen, nichts installieren."))}
    ${row("mac", "pc", t("Hilfe-Programm für Mac"), t("Eine Datei, entpacken und öffnen."))}
    ${row("linux", "term", t("Hilfe-Programm für Linux"), programs.linux?.address ? html`Eine Datei, nur öffnen. Gehört zu ${html`<span class="num wrap">${programs.linux.address.replace("https://", "")}</span>`}.` : t("Eine Datei, nur öffnen, nichts installieren."))}
    ${row("android", "phone", t("Hilfe-App für Android"), programs.android?.address ? html`Für Handy, Tablet und TV-Box. Gehört zu ${html`<span class="num wrap">${programs.android.address.replace("https://", "")}</span>`}.` : t("App installieren, öffnen, Nummer vorlesen."))}
    <div class="prog">${icon("key")}<div><h2>Einmal-Link</h2><p>${address ? t("Nur für eine Person, egal mit welchem Gerät: gilt 24 Stunden und für einen Download. Geht auch, wenn die Download-Seite aus ist.") : t("Trage zuerst in den Einstellungen deine Adresse ein.")}</p></div>${address ? html`<button class="btn pri" data-a="newlink">Link erstellen</button>` : html`<span></span>`}</div>
    ${links.map(({ id, created, used, state }) => html`<div class="li sub">${icon("clock")}<span class="grow">Link von ${when(created)}<small>${state === "used" ? t("Benutzt: {0}", when(used)) : state === "expired" ? t("Abgelaufen, nicht benutzt") : t("Noch nicht benutzt")}</small></span><button class="ibtn" data-a="droplink:${id}" aria-label="Link löschen">${icon("bin")}</button></div>`)}
    <div class="prog">${icon("globe")}<div><h2>Download-Seite</h2><p>${address ? html`<span class="num wrap">${address}</span>` : t("Trage zuerst in den Einstellungen deine Adresse ein.")} ${page.on ? t("Jeder mit dem Link kann sie öffnen.") : t("Ausgeschaltet, niemand sieht sie.")}</p></div><span class="acts row">${sw("site", page.on, t("Download-Seite anzeigen"))}<button class="btn" data-a="dialog:page">Bearbeiten</button>${address && html`<button class="btn" data-a="link">Link kopieren</button>`}</span></div></div>
    ${section(t("Für dich"))}<div class="list">${row("admin", "key", t("Admin-Programm für Windows"), html`Flüssiger als im Browser, alle Tasten gehen. ${UNLOCK_ONCE}`)}
    ${row("admin-mac", "key", t("Admin-Programm für Mac"), html`Eine Datei, entpacken und öffnen, nichts installieren. ${UNLOCK_ONCE}`)}
    ${row("admin-linux", "key", t("Admin-Programm für Linux"), html`Eine Datei, nur öffnen, nichts installieren. ${UNLOCK_ONCE}`)}</div>`;
  },

  einstellungen({ server, theme, guide: way }) {
    const { address, check, checking, root, backup, browserControl, version } = server;
    const failed = check?.steps.indexOf(false) ?? -1;
    const step = ([ok, wrong], i) => {
      if (checking || !check) return html`<div class="li"><i class="spin small"></i><span>${ok}</span></div>`;
      if (failed === -1 || i < failed) return html`<div class="li">${icon("ok", "ok")}<span>${ok}</span></div>`;
      return i === failed && html`<div class="li">${icon("warn", "no")}<span>${wrong}</span></div>`;
    };
    return html`<h1>Einstellungen</h1>
    ${section(t("Server"))}<form class="fld" data-f="address"><label for="address">Adresse</label><div class="inrow"><input class="inp num" id="address" autocomplete="off" spellcheck="false" placeholder="remote.meine-domain.de" value="${address}"><button class="btn" ${checking ? "disabled" : ""}>Verbindung prüfen</button></div></form>
    ${(checking || check) && html`<div class="list" aria-live="polite">${CHECKS.map(step)}</div>`}
    ${guide(way, address)}
    <div class="fld"><span>Öffentlicher Schlüssel</span><div class="num wrap">${root.replace(/(.{4})(?=.)/g, "$1 ")}</div><span>Den geheimen Teil kennt der Server nicht. Er liegt hier nur mit deinem Passwort verschlüsselt.</span></div>
    ${section(t("Sicherheit"))}<div class="list"><div class="li"><span class="grow">Steuern im Browser<small>Ausgeschaltet geht es nur mit dem Admin-Programm</small></span>${sw("control", browserControl, t("Steuern im Browser"))}</div>
    <div class="li"><span class="grow">Passwort<small>Diese Oberfläche gibt es nur im Heimnetz</small></span><button class="btn" data-a="dialog:password">Ändern</button></div>
    <div class="li">${icon(backup ? "ok" : "warn", backup ? "ok" : "no")}<span class="grow">Sicherung<small>${backup ? t("Du hast die Datei gespeichert") : t("Noch nicht gespeichert. Ohne sie kannst du ein vergessenes Passwort nicht ersetzen")}</small></span>${!backup && html`<button class="btn" data-a="dialog:backup">Speichern</button>`}</div></div>
    ${section(t("Aussehen"))}<div class="seg in" role="group" aria-label="Farben">${THEMES.map(([id, name]) => html`<button data-a="theme:${id}" aria-pressed="${String(id === theme)}">${name}</button>`)}</div>
    ${section(t("Über SelfRemote"))}<div class="list"><div class="li"><span class="grow">Version ${version}<small>Kostenlos und ohne Werbung</small></span><a class="btn" href="https://ko-fi.com/s3lfcod3r" target="_blank" rel="noopener noreferrer">${icon("cup")}Kaffee ausgeben</a></div>
    <div class="li"><span class="grow">Protokoll<small>Wenn etwas nicht klappt: Datei speichern und verschicken. Bildschirminhalte, Passwörter und Namen stehen nicht darin</small></span><button class="btn" data-a="log">Protokoll speichern</button></div>
    <div class="li"><span class="grow">Abmelden<small>An diesem Gerät</small></span><button class="btn" data-a="logout">Abmelden</button></div></div>`;
  },
};

export function shell(view) {
  return html`<div class="ab"><nav class="side" aria-label="Bereiche"><div class="brand">${logo}${wordmark}</div>
  ${NAV.map(([id, sign, name]) => html`<button data-a="page:${id}" ${view.page === id ? html`aria-current="page"` : ""} aria-label="${name}">${icon(sign)}<span>${name}</span></button>`)}
  <div class="foot"><button data-a="logout" aria-label="Abmelden">${icon("out")}<span>Abmelden</span></button></div></nav>
  <main class="main"><div class="in">${PAGES[view.page](view)}</div></main></div>`;
}
export const isPage = (name) => Object.hasOwn(PAGES, name);

/** Two fields, because nobody can look up a mistyped password later. */
export const newPassword = html`<div class="fld"><label for="pnew">Neues Passwort, mindestens ${MIN_PASSWORD} Zeichen</label><input class="inp" id="pnew" type="password" autocomplete="new-password" minlength="${MIN_PASSWORD}" maxlength="200" required></div>
  <div class="fld"><label for="pagain">Neues Passwort wiederholen</label><input class="inp" id="pagain" type="password" autocomplete="new-password" maxlength="200" required></div>`;

export function loginPage({ hasPassword, hasKey, setup, keyFile, error, busy }) {
  const button = (text, ready = true) => html`<button class="btn pri big" ${busy || !ready ? "disabled" : ""}>${text}</button>`;
  const problem = html`<p class="err" role="alert">${error}</p>`;
  if (hasPassword && !setup) {
    return html`<div class="mitte"><form class="karte" data-f="login">${logo}${wordmark}<div class="fld"><label for="pw">Passwort</label><input class="inp" id="pw" type="password" autocomplete="current-password" required></div>${problem}${button(t("Anmelden"))}
    <p class="hintline"><button type="button" class="link" data-a="setup">Passwort vergessen</button></p></form></div>`;
  }
  return html`<div class="mitte"><form class="karte" data-f="setup">${logo}${wordmark}<h2>${hasPassword ? t("Neues Passwort festlegen") : t("Einrichten")}</h2>
  <p class="dim">${hasKey ? t("Deine Sicherungsdatei beweist, dass dir dieser Server gehört. Sie wird nur in diesem Browser gelesen.")
    : t("Mit diesem Passwort schützt du deinen Server. Mehr brauchst du später nicht. Nimm am besten mehrere Wörter.")}</p>
  ${hasKey && html`<div class="fld">${keyDrop(keyFile)}</div>`}${newPassword}${problem}${button(t("Festlegen"), !hasKey || Boolean(keyFile?.key))}
  ${hasPassword && html`<p class="hintline"><button type="button" class="link" data-a="setup">Zurück zur Anmeldung</button></p>`}</form></div>`;
}

function keyDrop(file) {
  const [title, text] = file?.key ? [file.name, t("Die Datei passt zu deinem Server")]
    : file?.error ? [file.name, file.error] : [t("Sicherungsdatei auswählen"), t("Liegt meist auf deinem USB-Stick")];
  return html`<label class="drop ${file?.key ? "da" : file?.error ? "falsch" : ""}">${icon(file?.key ? "ok" : file?.error ? "warn" : "key")}<span class="wrap">${title}<small>${text}</small></span><input type="file" id="keyfile"></label>`;
}
