// Moves files between this computer and the other one, one after the other so
// that the picture keeps its share of the line.
import { listFolder } from "./local-folders.js";

const ANSWER_MS = 15_000;
const STATE = { done: 0, failed: 3, cancelled: 4 };
export const MAX_BYTES = 1024 ** 3; // held in memory where the browser cannot write into a folder

const fromBase64 = (text) => Uint8Array.from(atob(text), (c) => c.charCodeAt(0));

const ASK_AGAIN_MS = 1000;
/** The person there is being asked right now, or about something else first. */
export const isAsking = (error) => error === "awaiting-consent" || error === "consent-busy";

/** Repeats `work` while the person there is still thinking. `keepsWaiting` tells when to stop. */
export async function untilAnswered(work, keepsWaiting, pauseMs = ASK_AGAIN_MS) {
  for (;;) {
    try {
      return await work();
    } catch (error) {
      if (!isAsking(error.message) || !keepsWaiting()) throw error;
      await new Promise((done) => setTimeout(done, pauseMs));
      if (!keepsWaiting()) throw error;
    }
  }
}

/** "a.txt" becomes "a (2).txt" when the folder already has one: nothing is ever overwritten. */
export function freeName(name, taken) {
  const used = new Set([...taken].map((other) => other.toLowerCase()));
  const dot = name.lastIndexOf(".");
  const [stem, ending] = dot > 0 ? [name.slice(0, dot), name.slice(dot)] : [name, ""];
  let free = name;
  for (let i = 2; used.has(free.toLowerCase()); i++) free = `${stem} (${i})${ending}`;
  return free;
}

/** The name is new, see freeName, so a file that did not arrive can go again. */
async function fileTarget(folder, name) {
  const stream = await (await folder.getFileHandle(name, { create: true })).createWritable();
  return {
    write: (chunk) => stream.write(chunk),
    close: () => stream.close(),
    abort: async () => {
      await stream.abort();
      await folder.removeEntry(name);
    },
  };
}

/** Collects a download in memory and hands it to the browser. */
function memoryTarget(name) {
  const chunks = [];
  return {
    write: async (chunk) => void chunks.push(chunk),
    abort: async () => {},
    close: async () => {
      const link = document.createElement("a");
      link.href = URL.createObjectURL(new Blob(chunks));
      link.download = name;
      link.click();
      setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
    },
  };
}

export class Transfers {
  separator = "\\";
  #o; // { send, sendFile, onChange }
  #next = 1;
  #answers = new Map();
  #jobs = new Map(); // id -> { name, done, total, finish, fail, target, written }
  #line = Promise.resolve();

  constructor(options) {
    this.#o = options;
  }
  get jobs() {
    return [...this.#jobs].map(([id, { name, done, total }]) => ({ id, name, done, total }));
  }
  path = (folder, name) => (folder.endsWith(this.separator) ? folder + name : folder + this.separator + name);

  ask(request) {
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
  async list(path) {
    const answer = await this.ask({ op: "list_dir", path, show_hidden: false });
    if (!answer.ok) throw new Error(answer.error || "not shared");
    const { entries = [], path: full, parent_path: parent } = answer.result_json ?? {};
    return {
      path: full || path, parent: parent || null,
      entries: entries.map((e) => ({ name: e.name, path: e.path, isDir: e.is_dir, isLink: e.is_symlink, size: e.size })),
    };
  }

  /** Runs `work` after everything that is already on its way. */
  #inLine(work) {
    const result = this.#line.then(work);
    this.#line = result.catch(() => {});
    return result;
  }
  #job(name, total, start, target = null) {
    const id = `web-${crypto.randomUUID()}`;
    return new Promise((finish, fail) => {
      this.#jobs.set(id, { name, done: 0, total, finish, fail, target, written: Promise.resolve() });
      this.#o.onChange();
      start(id).catch(() => this.#end(id, false));
    });
  }
  #end(id, isDone) {
    const job = this.#jobs.get(id);
    if (!job) return;
    this.#jobs.delete(id);
    this.#o.onChange();
    if (isDone) return job.finish();
    job.target?.abort().catch(() => {});
    job.fail(new Error(job.name));
  }

  /** Sends a file, or a folder with everything in it. */
  sendFile = (file, folder, name = file.name) => this.#inLine(() => this.#send(file, folder, name));
  sendEntry = (entry, folder, name = entry.name) => this.#inLine(() => this.#sendEntry(entry, folder, name));
  async #sendEntry(entry, folder, name) {
    if (!entry.isDir) return this.#send(await entry.handle.getFile(), folder, name);
    const path = this.path(folder, name);
    if (!(await this.ask({ op: "mkdir", path })).ok) throw new Error(name);
    for (const inner of await listFolder(entry.handle)) await this.#sendEntry(inner, path, inner.name);
  }
  #send(file, folder, name) {
    if (file.size > MAX_BYTES) throw new RangeError(name);
    return this.#job(name, file.size, (id) => this.#o.sendFile(id, this.path(folder, name), file));
  }

  /** Fetches a file or folder into `folder`, without one into the downloads of the browser. */
  fetchEntry = (entry, folder, name = entry.name) => this.#inLine(() => this.#fetchEntry(entry, folder, name));
  async #fetchEntry(entry, folder, name) {
    if (!entry.isDir) return this.#fetch(entry, folder, name);
    const inside = await folder.getDirectoryHandle(name, { create: true });
    for (const inner of (await this.list(entry.path)).entries) {
      // A link may lead back to a folder above it.
      if (!(inner.isDir && inner.isLink)) await this.#fetchEntry(inner, inside, inner.name);
    }
  }
  async #fetch({ path, size }, folder, name) {
    if (!folder && size > MAX_BYTES) throw new RangeError(name);
    const target = folder ? await fileTarget(folder, name) : memoryTarget(name);
    return this.#job(name, size, async (id) => {
      if (!(await this.ask({ op: "download", transfer_id: id, path, offset: 0 })).ok) this.#end(id, false);
    }, target);
  }

  cancel(id) {
    if (!this.#jobs.has(id)) return;
    this.#o.send({ type: "fs_req", req_id: this.#next++, op: "cancel_transfer", transfer_id: id });
    this.#end(id, false);
  }
  /** Nothing that was on its way arrives any more. */
  stop() {
    this.#answers.forEach(({ done, timer }) => {
      clearTimeout(timer);
      done({ ok: false });
    });
    this.#answers.clear();
    [...this.#jobs.keys()].forEach((id) => this.#end(id, false));
  }

  /** Returns true when the message was meant for this part. */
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
    const job = this.#jobs.get(id);
    if (!job) return;
    if (state === STATE.failed || state === STATE.cancelled) return this.#end(id, false);
    if (job.target) return; // a download counts its own bytes
    if (state === STATE.done) return this.#end(id, true);
    this.#jobs.set(id, { ...job, done });
    this.#o.onChange();
  }
  #onChunk({ transfer_id: id, data_b64: data, total_bytes: total, done: isLast }) {
    const job = this.#jobs.get(id);
    if (!job?.target) return;
    const chunk = fromBase64(data ?? "");
    const done = job.done + chunk.length;
    const written = job.written.then(() => job.target.write(chunk));
    written.catch(() => this.cancel(id)); // the disk is full, for example
    this.#jobs.set(id, { ...job, done, total, written });
    if (isLast) written.then(() => job.target.close()).then(() => this.#end(id, true), () => this.#end(id, false));
    this.#o.onChange();
  }
}
