// State and actions of the web interface.
import { t } from "./i18n.js";
import { ask, ApiError, tell, textOf } from "./api.js";
import { AGAIN, callAgain, GONE } from "./comeback.js";
import { dialogBox, isDialog } from "./dialogs.js";
import {
  browserName, deviceId, findDevice, forgetDevice, KeyFileError, newDevice, newList, newRootKey, openKeyFile, saveBackup, saveDevice, savedDevice, savePermission, setServerTime,
  signSetup,
} from "./keys.js";
import { spaced } from "./markup.js";
import { isCalling, isPage, loginPage, shell } from "./pages.js";
import { log, SAVED, saveLog } from "./log.js";
import { Session, SessionError } from "./session.js";
import { MIN_PASSWORD, proofOf, seal, unseal } from "./vault.js";

const CODE_LEN = 9;
const REFRESH_MS = 5000;
const $ = (selector) => document.querySelector(selector);

let hello = null;
let state = {
  server: null, page: "verbinden", typed: "", call: { phase: "" }, theme: localStorage.getItem("theme") ?? "auto", guide: "dns",
  login: { setup: false, keyFile: null, error: "", busy: false }, dialog: null,
};
let session = null;
let attempt = 0;
const drawn = { app: "", dialog: "" };

function draw() {
  if (session?.isOpen) return;
  const device = currentDevice();
  const page = state.server ? shell({ ...state, device })
    : hello ? loginPage({ hasPassword: hello.hasPassword, hasKey: Boolean(hello.root), ...state.login }) : "";
  put("#app", "app", String(page));
  put("#dialog", "dialog", state.dialog ? String(dialogBox(state.dialog)) : "");
}
/** Replaces markup only when it changed and keeps what was typed and focused. */
function put(selector, name, text) {
  if (drawn[name] === text) return;
  const box = $(selector);
  const focused = box.contains(document.activeElement) ? document.activeElement : null;
  const typed = [...box.querySelectorAll("input[id]:not([type=file])")].map((i) => [i.id, i.value, i.defaultValue]);
  const range = focused?.matches("input:not([type=file])") ? [focused.selectionStart, focused.selectionEnd] : null;
  const top = $(".main")?.scrollTop ?? 0;
  const isSamePage = name === "dialog" || drawn.page === state.page;
  const opened = [...box.querySelectorAll("details[open][id]")].map((d) => d.id);
  box.innerHTML = text;
  if (isSamePage) opened.forEach((id) => document.getElementById(id)?.setAttribute("open", ""));
  drawn[name] = text;
  if (name === "app") drawn.page = state.page;
  for (const [id, value, before] of isSamePage ? typed : []) {
    const input = document.getElementById(id);
    if (input && input.id !== "code" && value !== before) input.value = value;
  }
  if (isSamePage && $(".main") && name === "app") $(".main").scrollTop = top;
  const again = focused && (focused.id ? document.getElementById(focused.id)
    : focused.dataset.a && box.querySelector(`[data-a="${CSS.escape(focused.dataset.a)}"]`));
  again?.focus({ preventScroll: true });
  if (range && again) again.setSelectionRange(...range);
  if (!again && name === "dialog" && text) box.querySelector("input,button")?.focus();
}
const set = (change) => {
  state = { ...state, ...change };
  draw();
};
const setDialog = (change) => state.dialog && set({ dialog: { ...state.dialog, ...change } });
const setLogin = (change) => set({ login: { ...state.login, ...change } });

let toastTimer;
function toast(text) {
  const box = $("#toast");
  box.textContent = text;
  box.classList.add("on");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => box.classList.remove("on"), 2600);
}

/** The key of this browser, unless it ran out or was blocked. */
function currentDevice() {
  const device = savedDevice();
  const known = state.server?.devices.find((d) => d.key === device?.key);
  return known && !known.blocked ? device : null;
}

/* ---------- server ---------- */
async function refresh() {
  try {
    const server = await ask("state");
    setServerTime(server.now);
    set({ server });
  } catch (error) {
    if (error instanceof ApiError && error.message === "login") await showLogin();
  }
}
async function showLogin() {
  hello = await ask("hello");
  set({ server: null, dialog: null, call: { phase: "" }, login: { setup: false, keyFile: null, error: "", busy: false } });
}
async function change(name, body, done) {
  try {
    await tell(name, body);
    if (done) toast(done);
  } catch (error) {
    toast(textOf(error));
  }
  await refresh();
}
/** Runs the action of a dialog, closes it afterwards or shows what went wrong. */
async function finish(work, done) {
  if (state.dialog.busy) return;
  setDialog({ busy: true, error: "" });
  try {
    await work();
    set({ dialog: null });
    toast(done);
    await refresh();
  } catch (error) {
    setDialog({ busy: false, error: textOf(error) });
  }
}

/* ---------- session ---------- */
const failed = (head, text) => set({ call: { phase: "failed", head, text } });
const FAILURES = {
  "consent-denied": [t("Die Anfrage wurde abgelehnt"), t("Frag nach und versuche es noch einmal.")],
  "consent-timeout": [t("Niemand hat auf „Erlauben“ gedrückt"), t("Ruf an und versuche es noch einmal.")],
  "consent-busy": [t("Dort läuft schon eine Anfrage"), t("Warte kurz und versuche es noch einmal.")],
  "no-answer": [t("Der andere Computer antwortet nicht"), t("Ist das Hilfe-Programm noch offen und das Internet dort in Ordnung?")],
  [GONE]: [t("Der Computer ist nicht wiedergekommen"), t("Er startet vielleicht noch, oder niemand hat sich angemeldet. Ruf an und lass dir die Nummer vorlesen.")],
  unsupported: [t("Dieser Browser kann das Bild nicht zeigen"), t("Nimm einen aktuellen Edge oder Chrome.")],
};

/** One try. False when nobody has this number right now. */
async function reach(device, code, name, isCurrent) {
  const found = await findDevice(device, code);
  if (!isCurrent()) return true;
  if (!found) return false;
  const next = new Session({ device, code, target: found.endpoint_id, name: name || found.device_name || spaced(code), toast, saveLog: ACTIONS.log });
  session = next;
  next.onAsk = () => isCurrent() && set({ call: { phase: "ask" } });
  next.onEnd = ended;
  await next.connect(browserName());
  if (!isCurrent()) {
    next.end("cancelled");
    return true;
  }
  set({ call: { phase: "" }, typed: "", dialog: null });
  next.open($("#app"));
  drawn.app = "";
  return true;
}
function showFailure(error) {
  const reason = error instanceof SessionError ? error.message : "no-answer";
  log.note(reason);
  if (!(error instanceof SessionError)) log.crash(error);
  failed(...(FAILURES[reason] ?? FAILURES["no-answer"]));
}
/** Calls a computer that restarts until it is back. Only a clear no ends that early. */
async function waitForRestart(code, name) {
  const device = currentDevice();
  if (!device) return;
  const mine = ++attempt;
  const isCurrent = () => mine === attempt;
  const dial = async () => {
    try {
      return (await reach(device, code, name, isCurrent)) ? "" : AGAIN;
    } catch (error) {
      if (!isCurrent()) return "";
      session = null;
      if (error instanceof SessionError && ["consent-denied", "unsupported"].includes(error.message)) return error.message;
      set({ call: { phase: "restart" } });
      return AGAIN;
    }
  };
  set({ call: { phase: "restart" } });
  const problem = await callAgain({ dial, isWanted: isCurrent });
  if (problem) showFailure(new SessionError(problem));
}

async function connect(code, name = "") {
  const device = currentDevice();
  if (!device) return;
  const mine = ++attempt;
  const isCurrent = () => mine === attempt;
  log.note("search");
  set({ call: { phase: "search", name: name || spaced(code) } });
  try {
    if (await reach(device, code, name, isCurrent)) return;
    log.note("not found");
    set({ typed: code, call: { phase: "missing" } });
  } catch (error) {
    if (!isCurrent()) return;
    session = null;
    showFailure(error);
  }
}
function ended({ seconds, reason, comeback, name }) {
  session = null;
  drawn.app = "";
  if (reason === "restart") {
    waitForRestart(comeback, name);
    return refresh();
  }
  set({ dialog: seconds > 0 && reason !== "blocked" ? { kind: "coffee" } : null });
  if (reason === "blocked") failed(t("Die Verbindung wurde beendet"), t("Dieser Browser darf nicht mehr steuern."));
  else toast(reason === "lost" ? t("Die andere Seite hat die Verbindung beendet") : t("Verbindung beendet"));
  refresh();
}

/* ---------- actions ---------- */
async function copy(text) {
  try {
    await navigator.clipboard.writeText(text);
    toast("Link kopiert");
  } catch {
    toast("Der Browser erlaubt das Kopieren nicht");
  }
}
function openDialog(rest) {
  const [kind, id = ""] = rest.split(":");
  if (!isDialog(kind)) return;
  const { computers, devices, page } = state.server;
  const device = devices.find((d) => d.key === id);
  const name = kind === "forget" ? computers.find((c) => c.code === id)?.name
    : id && id === savedDevice()?.key ? t("Diesen Browser") : device?.name || t("Admin-Gerät");
  set({ dialog: { kind, id, name, page, days: 7, error: "", busy: false } });
}
const ACTIONS = {
  page(name) {
    if (!isPage(name)) return;
    if (!isCalling(state.call)) state = { ...state, call: { phase: "" } };
    set({ page: name });
  },
  dialog: openDialog,
  close: () => set({ dialog: null }),
  log() {
    saveLog(state.server?.version);
    toast(SAVED);
  },
  guide: (guide) => set({ guide }),
  days: (days) => setDialog({ days: Number(days) }),
  setup: () => setLogin({ setup: !state.login.setup, error: "", keyFile: null }),
  cancel() {
    attempt += 1;
    session?.end("cancelled");
    session = null;
    set({ call: { phase: "" }, typed: "" });
    $("#code")?.focus();
  },
  own(code) {
    const { name } = state.server.computers.find((c) => c.code === code) ?? {};
    connect(code, name);
  },
  control: () => change("browser-control", { on: !state.server.browserControl }),
  site: () => change("page", { ...state.server.page, on: !state.server.page.on }),
  link: () => copy(`https://${state.server.address}`),
  copylink: () => copy(state.dialog.link),
  async newlink() {
    try {
      const { token } = await tell("link");
      set({ dialog: { kind: "link", link: `https://${state.server.address}/h/${token}`, error: "" } });
    } catch (error) {
      toast(textOf(error));
    }
    await refresh();
  },
  droplink: (id) => change("link-remove", { id }, t("Link gelöscht")),
  async check() {
    set({ server: { ...state.server, checking: true } });
    await change("check");
  },
  theme(theme) {
    if (theme === "auto") localStorage.removeItem("theme");
    else localStorage.setItem("theme", theme);
    if (theme === "auto") delete document.documentElement.dataset.theme;
    else document.documentElement.dataset.theme = theme;
    set({ theme });
  },
  async logout() {
    ACTIONS.cancel();
    await tell("logout").catch(() => {});
    await showLogin();
  },
  async backup() {
    saveBackup(state.dialog.key);
    set({ dialog: null });
    await change("backup-saved", {}, t("Sicherung gespeichert"));
  },
};

const value = (id) => document.getElementById(id).value;
/** The new password, typed twice. */
function chosen() {
  const password = value("pnew");
  if (password.length < MIN_PASSWORD) throw new ApiError("password length");
  if (password !== value("pagain")) throw new ApiError("repeat");
  return password;
}
/** Gets the root key out of the vault, only for the work of one dialog. */
async function openVault(password) {
  const { salt } = await ask("hello");
  return unseal(password, salt, async (proof) => (await tell("vault", { proof })).vault);
}
async function enter(work) {
  if (state.login.busy) return;
  setLogin({ busy: true, error: "" });
  try {
    const dialog = await work();
    setLogin({ keyFile: null, busy: false });
    await refresh();
    if (dialog) set({ dialog });
  } catch (error) {
    setLogin({ busy: false, error: textOf(error) });
  }
}
const newBlockList = (change) => async () => {
  const { id } = state.dialog;
  const { rootKey } = await openVault(value("dpw"));
  const { list, devices } = await ask("state"); // another window may have blocked something
  const keys = new Set((list.trim().split(".")[2] ?? "").split(",").filter(Boolean));
  change(keys, id);
  // Devices that are only blocked on this server have to stay blocked too.
  devices.filter((d) => d.blocked && d.key !== id).forEach((d) => keys.add(d.key));
  await tell("list", { list: await newList(rootKey, list, keys) });
};
const FORMS = {
  login: () => enter(async () => {
    const password = value("pw");
    const { salt } = await ask("hello");
    await tell("login", { proof: await proofOf(password, salt) });
  }),
  setup: () => enter(async () => {
    const password = chosen();
    const key = state.login.keyFile?.key ?? await newRootKey();
    const sealed = await seal(password, key);
    // A value works once, so every try gets a new one.
    const { value: random } = await ask("hello");
    await tell("setup", { value: random, sign: await signSetup(key, random), key: key.publicHex, ...sealed });
    return state.login.keyFile ? null : { kind: "fresh", key };
  }),
  call: () => state.typed.length === CODE_LEN && connect(state.typed),
  unlock: () => finish(async () => {
    const { days } = state.dialog;
    const { rootKey } = await openVault(value("dpw"));
    const device = await newDevice(rootKey, days);
    const before = savedDevice()?.key;
    await tell("browser", { cert: device.cert, name: browserName(), before });
    saveDevice(device);
  }, t("Dieser Browser ist freigeschaltet")),
  program: () => finish(async () => {
    const id = deviceId(value("did"));
    if (!id) throw new ApiError("device id");
    const { rootKey } = await openVault(value("dpw"));
    await savePermission(rootKey, id);
  }, t("Datei gespeichert. Wähle sie jetzt im Admin-Programm aus.")),
  block: () => finish(async () => {
    await tell("block", { key: state.dialog.id });
    if (state.dialog.id === savedDevice()?.key) forgetDevice();
  }, t("Gesperrt")),
  everywhere: () => finish(newBlockList((keys, id) => keys.add(id)), t("Überall gesperrt")),
  allow: () => finish(newBlockList((keys, id) => keys.delete(id)), t("Entsperrt")),
  computer: () => finish(() => tell("computer", { name: value("cname"), code: value("ccode") }), t("Rechner hinzugefügt")),
  forget: () => finish(() => tell("computer-remove", { code: state.dialog.id }), t("Rechner entfernt")),
  page: () => finish(() => tell("page", { on: state.dialog.page.on, title: value("ptitle"), text: value("ptext"), imprint: value("pimprint") }), t("Gespeichert")),
  password: () => finish(async () => {
    const password = chosen();
    const { proof: old, rootKey } = await openVault(value("pold"));
    await tell("password", { old, ...(await seal(password, rootKey)) });
  }, t("Passwort geändert")),
  backup: () => finish(async () => {
    saveBackup((await openVault(value("dpw"))).rootKey);
    await tell("backup-saved");
  }, t("Sicherung gespeichert")),
  async address() {
    try {
      await tell("address", { address: value("address") });
      await refresh();
      if (state.server?.address) await ACTIONS.check();
    } catch (error) {
      toast(textOf(error));
    }
  },
};

async function takeKeyFile(file) {
  const setKeyFile = (keyFile) => setLogin({ keyFile });
  try {
    setKeyFile({ name: file.name, key: await openKeyFile(file, hello.root) });
  } catch (error) {
    setKeyFile({ name: file.name, error: error instanceof KeyFileError ? error.message : t("Die Datei lässt sich nicht lesen.") });
  }
}

document.addEventListener("click", (event) => {
  if (session?.isOpen) return;
  if (event.target.matches("[data-overlay]") && state.dialog?.kind !== "coffee") return ACTIONS.close();
  const [, name, rest] = /^(\w+):?(.*)$/.exec(event.target.closest("[data-a]")?.dataset.a ?? "") ?? [];
  if (name && Object.hasOwn(ACTIONS, name)) ACTIONS[name](rest);
});
document.addEventListener("submit", (event) => {
  event.preventDefault();
  const name = event.target.dataset.f;
  if (Object.hasOwn(FORMS, name ?? "")) FORMS[name]();
});
document.addEventListener("input", ({ target }) => {
  if (target.id !== "code") return;
  const typed = target.value.replace(/\D/g, "").slice(0, CODE_LEN);
  state = { ...state, typed };
  target.value = spaced(typed);
  $("#go").disabled = typed.length < CODE_LEN;
});
document.addEventListener("change", ({ target }) => {
  if (target.id === "keyfile" && target.files[0]) takeKeyFile(target.files[0]);
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && state.dialog && !session?.isOpen) ACTIONS.close();
});
window.addEventListener("pagehide", () => session?.end("closed"));
window.addEventListener("error", ({ error, lineno }) => log.crash(error, lineno));
window.addEventListener("unhandledrejection", ({ reason }) => log.crash(reason));

setInterval(() => {
  if (state.server && !session?.isOpen && !document.hidden) refresh();
}, REFRESH_MS);
await refresh();
if (!state.server && !hello) toast(textOf(new ApiError("offline")));
