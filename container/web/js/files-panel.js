// Files: this computer on the left, the other one on the right.
import { locale, t } from "./i18n.js";
import { canPickFolders, listFolder, mayUse, pickedFolders, pickFolder } from "./local-folders.js";
import { bytes, html, icon } from "./markup.js";
import { freeName, isAsking, MAX_BYTES, Transfers, untilAnswered } from "./transfers.js";

const PLACES = { home: t("Eigener Ordner"), desktop: t("Desktop"), downloads: t("Downloads"), documents: t("Dokumente"), root: t("Computer") };
const NOT_SHARED = t("Das andere Gerät gibt diesen Ordner nicht frei.");
const DENIED = t("Der Zugriff auf Dateien ist dort nicht erlaubt.");
const ASKING = t("Dort steht jetzt die Frage, ob du Dateien sehen darfst. Bis zur Antwort reagieren Maus und Tastatur nicht.");
const EMPTY = { path: "", up: null, entries: [], chosen: new Set(), note: "", isFolder: false };

const sorted = (entries) => [...entries].sort((a, b) => b.isDir - a.isDir || a.name.localeCompare(b.name, locale));
const shown = (path) => path.replace(/^\\\\\?\\(UNC\\)?/, (_, share) => (share ? "\\\\" : ""));

export class FilesPanel {
  #o;
  #moves;
  #here = { ...EMPTY, trail: [] }; // trail: the picked folder and the way down from it
  #there = EMPTY;
  #folders = [];
  #places = [];
  #dragged = null;
  #isAsking = false;
  #front = "there"; // on a small screen only one side is visible

  constructor(options) {
    this.#o = options;
    this.#moves = new Transfers({ send: options.send, sendFile: options.client.sendFileTransfer, onChange: () => this.#drawMoves() });
    const { box } = options;
    box.addEventListener("click", (e) => this.#onClick(e));
    box.addEventListener("change", (e) => this.#onChange(e));
    box.addEventListener("dragstart", (e) => this.#onDragStart(e));
    box.addEventListener("dragover", (e) => this.#dropSide(e) && e.preventDefault());
    box.addEventListener("drop", (e) => this.#onDrop(e));
    box.addEventListener("dragend", () => (this.#dragged = null));
  }
  async open() {
    this.#draw();
    if (canPickFolders()) this.#folders = await pickedFolders();
    if (!this.#places.length && !this.#isAsking) await this.#openThere(null);
    this.#draw();
  }
  interrupt() {
    if (this.#moves.jobs.length) this.#o.toast("Die Datei wurde nicht ganz übertragen. Starte sie noch einmal.");
    this.#moves.stop();
  }
  close() {
    this.#moves.stop();
  }
  receive(event) {
    return this.#moves.receive(event);
  }

  /** Runs `work` once the person there has agreed. Closing the panel ends the waiting. */
  async #allowed(work) {
    this.#isAsking = true;
    const attempt = () => work().catch((error) => {
      if (isAsking(error.message) && this.#there.note !== ASKING) {
        this.#there = { ...this.#there, note: ASKING };
        this.#drawSide("there");
      }
      throw error;
    });
    try {
      return await untilAnswered(attempt, () => !this.#o.box.hidden && this.#o.box.isConnected);
    } finally {
      this.#isAsking = false;
    }
  }
  async #roots() {
    const answer = await this.#moves.ask({ op: "get_roots" });
    if (!answer.ok) throw new Error(answer.error || "not shared");
    return answer;
  }
  async #openThere(path) {
    if (this.#isAsking) return;
    this.#there = { ...this.#there, note: t("Wird geladen") };
    this.#drawSide("there");
    try {
      if (path === null) {
        const answer = await this.#allowed(() => this.#roots());
        this.#places = answer.result_json?.roots ?? [];
        this.#moves.separator = answer.result_json?.path_separator || "/";
        this.#there = EMPTY;
      } else {
        const { path: full, parent, entries } = await this.#allowed(() => this.#moves.list(path));
        this.#there = { ...EMPTY, chosen: new Set(), path: full, up: parent, entries: sorted(entries), isFolder: true };
      }
    } catch ({ message }) {
      const isRefused = isAsking(message) || message === "consent-denied";
      if (isRefused) this.#places = [];
      this.#there = isRefused ? { ...EMPTY, note: DENIED } : { ...this.#there, note: NOT_SHARED };
    }
    this.#drawSide("there");
  }
  async #openHere(trail) {
    try {
      const entries = trail.length ? sorted(await listFolder(trail.at(-1))) : [];
      this.#here = { ...EMPTY, chosen: new Set(), trail, path: trail.map(({ name }) => name).join(" / "), entries, isFolder: trail.length > 0 };
    } catch {
      this.#here = { ...this.#here, note: t("Dieser Ordner lässt sich nicht öffnen.") };
    }
    this.#drawSide("here");
  }
  async #pick() {
    try {
      const folder = await pickFolder();
      if (!folder) return;
      this.#folders = await pickedFolders();
      await this.#openHere([folder]);
    } catch {
      this.#o.toast("Diesen Ordner gibt der Browser nicht frei. Nimm einen Ordner darin.");
    }
  }

  /** Copies entries to the other side, `from` is where they are now. */
  async #copy(from, entries) {
    const isSending = from === "here";
    const target = isSending ? this.#there : this.#here;
    if (!entries.length) return;
    if (isSending && !target.isFolder) return this.#o.toast("Öffne rechts zuerst den Ordner, in den die Datei soll.");
    const folder = this.#here.trail.at(-1);
    if (!isSending && !folder && canPickFolders()) return this.#o.toast("Öffne links zuerst den Ordner, in den die Datei soll.");
    if (!isSending && !folder && entries.some((e) => e.isDir)) return this.#o.toast("Dieser Browser kann nur einzelne Dateien holen.");
    const taken = target.entries.map(({ name }) => name);
    const work = entries.map((entry) => {
      const name = freeName(entry.name, taken);
      taken.push(name);
      if (entry instanceof File) return this.#moves.sendFile(entry, target.path, name);
      return isSending ? this.#moves.sendEntry(entry, target.path, name) : this.#moves.fetchEntry(entry, folder, name);
    });
    const failed = (await Promise.allSettled(work)).filter(({ status }) => status === "rejected");
    this.#report(entries, failed);
    if (isSending && this.#there.path === target.path) await this.#openThere(target.path);
    if (!isSending && folder && this.#here.trail.at(-1) === folder) await this.#openHere(this.#here.trail);
  }
  #report(entries, failed) {
    if (failed.some(({ reason }) => reason instanceof RangeError)) return this.#o.toast(`Dateien über ${bytes(MAX_BYTES)} gehen nur mit dem Admin-Programm`);
    if (failed.length) return this.#o.toast(entries.length > 1 ? t("{0} von {1} wurden nicht übertragen", failed.length, entries.length) : t("{0} wurde nicht übertragen", entries[0].name));
    this.#o.toast(entries.length > 1 ? t("{0} Einträge sind angekommen", entries.length) : t("{0} ist angekommen", entries[0].name));
  }
  #side = (name) => (name === "here" ? this.#here : this.#there);
  #chosen = (name) => this.#side(name).entries.filter((_, i) => this.#side(name).chosen.has(i));

  async #onClick({ target }) {
    const { d: action, i } = target.closest("[data-d]")?.dataset ?? {};
    const name = target.closest("[data-side]")?.dataset.side;
    if (action === "front") {
      this.#front = i;
      this.#draw();
    }
    if (action === "send") await this.#copy("here", this.#chosen("here"));
    if (action === "fetch") await this.#copy("there", this.#chosen("there"));
    if (action === "cancel") this.#moves.cancel(i);
    if (action === "pick") await this.#pick();
    if (action === "ask") await this.#openThere(null);
    if (action === "place" && name === "there") await this.#openThere(this.#places[i].path);
    if (action === "place" && name === "here" && (await mayUse(this.#folders[i]))) await this.#openHere([this.#folders[i]]);
    if (action === "up" && name === "there") await this.#openThere(this.#there.up);
    if (action === "up" && name === "here") await this.#openHere(this.#here.trail.slice(0, -1));
    if (action === "entry" && name === "there") await this.#openThere(this.#there.entries[i].path);
    if (action === "entry" && name === "here") await this.#openHere([...this.#here.trail, this.#here.entries[i].handle]);
  }
  #onChange({ target }) {
    if (target.type === "file") {
      const files = [...target.files];
      target.value = "";
      return this.#copy("here", files);
    }
    const side = this.#side(target.closest("[data-side]").dataset.side);
    const i = Number(target.dataset.i);
    if (target.checked) side.chosen.add(i);
    else side.chosen.delete(i);
    this.#drawArrows();
  }

  #onDragStart(e) {
    const row = e.target.closest?.("[data-row]");
    if (!row) return;
    const from = row.closest("[data-side]").dataset.side;
    const chosen = this.#side(from).chosen;
    const i = Number(row.dataset.row);
    this.#dragged = { from, entries: chosen.has(i) ? this.#chosen(from) : [this.#side(from).entries[i]] };
    e.dataTransfer.effectAllowed = "copy";
    e.dataTransfer.setData("text/plain", "");
  }
  /** The side under the pointer when something can be dropped there. */
  #dropSide({ target, dataTransfer }) {
    const name = target.closest?.("[data-side]")?.dataset.side;
    if (this.#dragged) return name && name !== this.#dragged.from ? name : null;
    return name === "there" && dataTransfer.types.includes("Files") ? name : null;
  }
  #onDrop(e) {
    if (!this.#dropSide(e)) return;
    e.preventDefault();
    const { from, entries } = this.#dragged ?? { from: "here", entries: [...e.dataTransfer.files] };
    this.#dragged = null;
    this.#copy(from, entries);
  }

  #draw() {
    const tab = (id, label) => html`<button data-d="front" data-i="${id}" aria-pressed="${String(this.#front === id)}">${label}</button>`;
    this.#o.box.innerHTML = String(html`<div class="kopf row"><h2 class="grow">Dateien</h2>
      <div class="seg wahl">${tab("here", t("Mein Gerät"))}${tab("there", this.#o.name)}</div>
      <button class="ibtn" data-s="files" aria-label="Dateien schließen">${icon("x")}</button></div>
      <div class="zwei" data-front="${this.#front}"><section data-side="here" aria-label="Mein Gerät"></section>
      <div class="pfeile"><button class="btn" data-d="send" aria-label="Ausgewählte Dateien senden" title="Senden">${icon("right")}</button>
      <button class="btn" data-d="fetch" aria-label="Ausgewählte Dateien holen" title="Holen">${icon("left")}</button></div>
      <section data-side="there" aria-label="${this.#o.name}"></section></div><div class="laeuft" role="status"></div>`);
    this.#drawSide("here");
    this.#drawSide("there");
    this.#drawMoves();
  }
  #drawSide(name) {
    const box = this.#o.box.querySelector(`[data-side=${name}]`);
    if (!box) return;
    const side = this.#side(name);
    const isHere = name === "here";
    const row = (e, i) => html`<div class="li" draggable="true" data-row="${i}"><input type="checkbox" data-i="${i}" aria-label="${e.name} auswählen">
      ${e.isDir ? html`${icon("file")}<button class="open grow wrap" data-d="entry" data-i="${i}">${e.name}</button>`
        : html`${icon("page")}<span class="grow wrap">${e.name}</span><small class="num">${bytes(e.size)}</small>`}</div>`;
    const place = (label, sign, i) => html`<div class="li">${icon(sign)}<button class="open grow wrap" data-d="place" data-i="${i}">${label}</button></div>`;
    const places = isHere ? this.#folders.map((f, i) => place(f.name, "file", i))
      : this.#places.map((p, i) => place(PLACES[p.kind] ?? (p.kind === "custom" ? p.label : t("Laufwerk {0}", p.label.replace(/\\$/, ""))), p.kind === "drive" ? "disk" : "file", i));
    box.innerHTML = String(html`<h3>${icon(isHere ? "pc" : "win")}${isHere ? t("Mein Gerät") : this.#o.name}</h3>
      ${side.isFolder && html`<div class="weg row"><button class="btn" data-d="up">Zurück</button><span class="path grow">${shown(side.path)}</span></div>`}
      ${side.note && html`<p class="dim" role="status">${side.note}</p>`}
      ${side.note === DENIED && html`<button class="btn" data-d="ask">Noch einmal fragen</button>`}
      <div class="inhalt">${side.isFolder ? side.entries.map(row) : places}
      ${side.isFolder && !side.entries.length && html`<p class="dim">Dieser Ordner ist leer.</p>`}
      ${isHere && !side.isFolder && this.#ownStart()}</div>`);
    this.#drawArrows();
  }
  #ownStart() {
    return canPickFolders()
      ? html`<button class="btn" data-d="pick">${icon("file")}Ordner freigeben</button><p class="hintline">Der Browser zeigt nur Ordner, die du freigibst. Danach merkt er sie sich.</p>`
      : html`<label class="btn">${icon("up")}Dateien senden<input type="file" multiple></label><p class="hintline">Geholte Dateien landen bei deinen Downloads.</p>`;
  }
  #drawArrows() {
    for (const [action, name] of [["send", "here"], ["fetch", "there"]]) {
      const button = this.#o.box.querySelector(`[data-d=${action}]`);
      if (button) button.disabled = !this.#side(name).chosen.size;
    }
  }
  #drawMoves() {
    const box = this.#o.box.querySelector(".laeuft");
    if (!box) return;
    const jobs = this.#moves.jobs;
    const ids = jobs.map((m) => m.id).join(" ");
    // Only drawn anew when the list changes: a click on a button that is replaced meanwhile gets lost.
    if (box.dataset.ids !== ids) {
      box.dataset.ids = ids;
      box.innerHTML = String(html`${jobs.map((m) => html`<div class="li"><span class="grow wrap">${m.name}<progress></progress></span>
      <small class="num"></small><button class="ibtn" data-d="cancel" data-i="${m.id}" aria-label="${m.name} abbrechen">${icon("x")}</button></div>`)}`);
    }
    jobs.forEach((m, i) => {
      const line = box.children[i];
      const bar = line.querySelector("progress");
      bar.max = Math.max(m.total, 1);
      bar.value = m.done;
      line.querySelector(".num").textContent = t("{0} von {1}", bytes(m.done), bytes(m.total));
    });
  }
}
