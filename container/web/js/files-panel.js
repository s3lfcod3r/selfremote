// Files of the other computer: look through folders, download and send.
import { bytes, html, icon } from "./markup.js";

const ANSWER_MS = 15_000;
const MAX_BYTES = 1024 ** 3; // a file is held in memory on its way
const STATE = { done: 0, failed: 3, cancelled: 4 };
const PLACES = { home: "Eigener Ordner", desktop: "Desktop", downloads: "Downloads", documents: "Dokumente", root: "Computer" };
const TOO_LARGE = "Über 1 GB geht nur mit dem Admin-Programm";

const fromBase64 = (text) => Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
const newId = () => `web-${crypto.randomUUID()}`;

export class FilesPanel {
  #o;
  #next = 1;
  #answers = new Map();
  #moving = new Map(); // transfer -> { name, done, total, chunks }
  #folder = null; // { path, parent, entries }, null shows the places
  #places = [];
  #separator = "\\";
  #note = "";

  constructor(options) {
    this.#o = options;
    options.box.addEventListener("click", (e) => this.#onClick(e));
    options.box.addEventListener("change", (e) => this.#onChosen(e));
  }
  async open() {
    if (!this.#places.length) await this.#load(null);
    this.#draw();
  }
  /** The line broke: nothing that was on its way arrives any more. */
  interrupt() {
    const isBusy = this.#moving.size > 0;
    this.#moving.clear();
    this.#answers.forEach(({ done, timer }) => {
      clearTimeout(timer);
      done({ ok: false });
    });
    this.#answers.clear();
    if (isBusy) this.#o.toast("Die Datei wurde nicht ganz übertragen. Starte sie noch einmal.");
    if (this.#o.box.innerHTML) this.#draw();
  }
  close() {
    this.#answers.forEach(({ timer }) => clearTimeout(timer));
    this.#answers.clear();
    this.#moving.clear();
  }

  #ask(request) {
    const id = this.#next++;
    return new Promise((done) => {
      const timer = setTimeout(() => {
        this.#answers.delete(id);
        done({ ok: false });
      }, ANSWER_MS);
      this.#answers.set(id, { done, timer });
      this.#o.send({ type: "fs_req", req_id: id, ...request });
    });
  }
  async #load(path) {
    this.#note = "Wird geladen";
    this.#draw();
    const answer = await this.#ask(path === null ? { op: "get_roots" } : { op: "list_dir", path, show_hidden: false });
    this.#note = answer.ok ? "" : "Das andere Gerät gibt diesen Ordner nicht frei.";
    const result = answer.result_json ?? {};
    if (answer.ok && path === null) {
      this.#places = result.roots ?? [];
      this.#separator = result.path_separator || "/";
      this.#folder = null;
    } else if (answer.ok) {
      const entries = [...(result.entries ?? [])].sort((a, b) => b.is_dir - a.is_dir || a.name.localeCompare(b.name, "de"));
      this.#folder = { path: result.path || path, parent: result.parent_path || null, entries };
    }
    this.#draw();
  }

  /** Returns true when the message was meant for this panel. */
  receive(event) {
    if (event.type === "fs_response") {
      const waiting = this.#answers.get(event.req_id);
      clearTimeout(waiting?.timer);
      this.#answers.delete(event.req_id);
      waiting?.done(event);
      return true;
    }
    if (event.type === "fs_transfer_progress") return this.#onProgress(event), true;
    if (event.type === "fs_download_chunk") return this.#onChunk(event), true;
    return false;
  }
  #onProgress({ transfer_id: id, state, transferred_bytes: done }) {
    const moving = this.#moving.get(id);
    if (!moving) return;
    if (state === STATE.failed || state === STATE.cancelled) return this.#fail(id);
    if (!moving.isDownload && state === STATE.done) {
      this.#moving.delete(id);
      this.#o.toast(`${moving.name} ist angekommen`);
      if (this.#folder?.path === moving.folder) this.#load(moving.folder);
    } else if (!moving.isDownload) this.#moving.set(id, { ...moving, done });
    this.#draw();
  }
  #onChunk({ transfer_id: id, data_b64: data, total_bytes: total, done: isLast }) {
    const moving = this.#moving.get(id);
    if (!moving) return;
    const chunk = fromBase64(data ?? "");
    moving.chunks.push(chunk);
    const done = moving.done + chunk.length;
    if (done > MAX_BYTES) {
      this.#o.send({ type: "fs_req", req_id: this.#next++, op: "cancel_transfer", transfer_id: id });
      return this.#fail(id);
    }
    this.#moving.set(id, { ...moving, done, total });
    if (isLast) {
      this.#moving.delete(id);
      this.#save(moving.name, moving.chunks);
    }
    this.#draw();
  }
  #save(name, chunks) {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob(chunks));
    link.download = name;
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
  }
  #fail(id) {
    const { name } = this.#moving.get(id) ?? {};
    this.#moving.delete(id);
    if (name) this.#o.toast(`${name} konnte nicht übertragen werden`);
    this.#draw();
  }

  async #download({ name, path, size }) {
    if (size > MAX_BYTES) return this.#o.toast(TOO_LARGE);
    const id = newId();
    this.#moving.set(id, { name, isDownload: true, done: 0, total: size, chunks: [] });
    this.#draw();
    const answer = await this.#ask({ op: "download", transfer_id: id, path, offset: 0 });
    if (!answer.ok) this.#fail(id);
  }
  async #upload(file) {
    if (file.size > MAX_BYTES) return this.#o.toast(TOO_LARGE);
    const [id, folder] = [newId(), this.#folder.path];
    this.#moving.set(id, { name: file.name, folder, done: 0, total: file.size });
    this.#draw();
    const path = folder.endsWith(this.#separator) ? folder + file.name : folder + this.#separator + file.name;
    try {
      await this.#o.client.sendFileTransfer(id, path, file);
    } catch {
      this.#fail(id);
    }
  }

  #onClick({ target }) {
    const { d: action, i } = target.closest("[data-d]")?.dataset ?? {};
    if (action === "up") this.#folder.parent ? this.#load(this.#folder.parent) : this.#load(null);
    if (action === "place") this.#load(this.#places[i].path);
    if (action === "entry") this.#load(this.#folder.entries[i].path);
    if (action === "get") this.#download(this.#folder.entries[i]);
  }
  #onChosen({ target }) {
    [...target.files].forEach((file) => this.#upload(file));
    target.value = "";
  }
  #draw() {
    const folder = this.#folder;
    const place = (p, i) => html`<div class="li"><button class="open grow wrap" data-d="place" data-i="${i}">${PLACES[p.kind] ?? p.label}</button></div>`;
    const entry = (e, i) => html`<div class="li">${e.is_dir
      ? html`${icon("file")}<button class="open grow wrap" data-d="entry" data-i="${i}">${e.name}</button>`
      : html`<span class="grow wrap">${e.name}<small>${bytes(e.size)}</small></span><button class="sm" data-d="get" data-i="${i}" aria-label="${e.name} herunterladen">${icon("down")}</button>`}</div>`;
    const moving = [...this.#moving.values()].map((m) => html`<div class="li"><span class="grow wrap">${m.name}<small>${bytes(m.done)} von ${bytes(m.total)}</small><progress max="${Math.max(m.total, 1)}" value="${m.done}"></progress></span></div>`);
    this.#o.box.innerHTML = String(html`<div class="row"><h2 class="grow">Dateien</h2><button class="ibtn" data-s="files" aria-label="Schließen">${icon("x")}</button></div>
      ${folder && html`<p class="path">${folder.path.replace(/^\\\\\?\\(UNC\\)?/, (_, share) => (share ? "\\\\" : ""))}</p><button class="link" data-d="up">Zurück</button>`}
      ${this.#note && html`<p class="dim">${this.#note}</p>`}
      ${folder ? folder.entries.map(entry) : this.#places.map(place)}
      ${folder && !folder.entries.length && html`<p class="dim">Dieser Ordner ist leer.</p>`}${moving}
      ${folder ? html`<label class="btn">${icon("up")}Datei senden<input type="file" multiple></label>` : html`<p class="hintline">Öffne einen Ordner, um eine Datei dorthin zu senden.</p>`}`);
  }
}
