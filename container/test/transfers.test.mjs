// Moving files between the two computers.
import assert from "node:assert/strict";
import { test } from "node:test";
import { answerTimes, currentFps, isSilent, isUnsteady } from "../web/js/line.js";
import { freeName, MAX_BYTES, Transfers, untilAnswered } from "../web/js/transfers.js";

const base64 = (text) => Buffer.from(text).toString("base64");

/** A folder of this computer as the browser hands it out. */
function folderHandle(name, inside = {}) {
  const items = new Map(Object.entries(inside).map(([key, value]) => [key, typeof value === "string" ? fileHandle(key, value) : folderHandle(key, value)]));
  return {
    kind: "directory", name, items,
    async *values() { yield* items.values(); },
    async removeEntry(key) { items.delete(key); },
    async getDirectoryHandle(key) { return items.get(key) ?? items.set(key, folderHandle(key)).get(key); },
    async getFileHandle(key) { return items.get(key) ?? items.set(key, fileHandle(key, "")).get(key); },
  };
}
function fileHandle(name, text) {
  const file = { kind: "file", name, text, aborted: false };
  file.getFile = async () => new File([file.text], name);
  file.createWritable = async () => {
    const parts = [];
    return {
      write: async (chunk) => void parts.push(Buffer.from(chunk)),
      close: async () => void (file.text = Buffer.concat(parts).toString()),
      abort: async () => void (file.aborted = true),
    };
  };
  return file;
}

/** The other computer: folders are objects, files are texts. */
function remote(files, { answersDownload = true } = {}) {
  const sent = [];
  const made = [];
  const at = (path) => path.split("\\").slice(1).reduce((dir, key) => dir[key], files);
  const moves = new Transfers({
    onChange() {},
    async sendFile(id, path, file) {
      sent.push([path, await file.text()]);
      queueMicrotask(() => moves.receive({ type: "fs_transfer_progress", transfer_id: id, state: 0 }));
    },
    send(request) {
      const reply = (ok, result_json) => queueMicrotask(() => moves.receive({ type: "fs_response", req_id: request.req_id, ok, result_json }));
      if (request.op === "mkdir") return made.push(request.path), reply(true);
      if (request.op === "list_dir") {
        return reply(true, { path: request.path, entries: Object.entries(at(request.path)).map(([name, value]) => ({
          name, path: `${request.path}\\${name}`, is_dir: typeof value !== "string", is_symlink: name === "zurück", size: value.length ?? 0 })) });
      }
      if (request.op !== "download") return;
      reply(true);
      if (!answersDownload) return;
      const text = at(request.path);
      const chunk = (part, done) => setTimeout(() => moves.receive({ type: "fs_download_chunk", transfer_id: request.transfer_id, data_b64: base64(part), total_bytes: text.length, done }));
      chunk(text.slice(0, 3), false);
      chunk(text.slice(3), true);
    },
  });
  return { moves, sent, made };
}

test("a file never replaces another one", () => {
  assert.equal(freeName("a.txt", ["b.txt"]), "a.txt");
  assert.equal(freeName("a.txt", ["A.TXT", "a (2).txt"]), "a (3).txt");
  assert.equal(freeName(".profil", [".profil"]), ".profil (2)");
  assert.equal(freeName("Ordner", ["Ordner"]), "Ordner (2)");
});

test("a folder is sent with everything in it", async () => {
  const { moves, sent, made } = remote({});
  const handle = folderHandle("Bilder", { "a.txt": "eins", Alt: { "b.txt": "zwei" } });
  await moves.sendEntry({ name: "Bilder", isDir: true, handle }, "C:\\Ziel", "Bilder (2)");
  assert.deepEqual(made, ["C:\\Ziel\\Bilder (2)", "C:\\Ziel\\Bilder (2)\\Alt"]);
  assert.deepEqual(sent, [["C:\\Ziel\\Bilder (2)\\a.txt", "eins"], ["C:\\Ziel\\Bilder (2)\\Alt\\b.txt", "zwei"]]);
  assert.deepEqual(moves.jobs, []);
});

test("a folder is fetched, but no link that could lead in a circle", async () => {
  const { moves } = remote({ Daten: { "a.txt": "Inhalt", Tief: { "b.txt": "unten" }, "zurück": { "c.txt": "nie" } } });
  const target = folderHandle("Ziel");
  await moves.fetchEntry({ name: "Daten", isDir: true, path: "C:\\Daten" }, target);
  const got = target.items.get("Daten").items;
  assert.equal(got.get("a.txt").text, "Inhalt");
  assert.equal(got.get("Tief").items.get("b.txt").text, "unten");
  assert.equal(got.has("zurück"), false);
});

test("a cancelled or broken download leaves no half file behind and the next one still runs", async () => {
  const { moves } = remote({ "a.txt": "Inhalt" }, { answersDownload: false });
  const target = folderHandle("Ziel");
  for (const stop of [() => moves.cancel(moves.jobs[0].id), () => moves.stop()]) {
    const work = moves.fetchEntry({ name: "a.txt", path: "C:\\a.txt", size: 6 }, target);
    const failed = assert.rejects(work);
    while (!moves.jobs.length) await new Promise((done) => setTimeout(done));
    stop();
    await failed;
    await new Promise((done) => setTimeout(done));
    assert.equal(target.items.has("a.txt"), false);
    assert.deepEqual(moves.jobs, []);
  }
  await moves.sendFile(new File(["x"], "x.txt"), "C:\\Ziel");
});

test("a file that is too large is refused before anything is sent", async () => {
  const { moves, sent } = remote({});
  await assert.rejects(moves.sendFile({ name: "gross", size: MAX_BYTES + 1 }, "C:\\Ziel"), RangeError);
  await assert.rejects(moves.fetchEntry({ name: "gross", path: "C:\\gross", size: MAX_BYTES + 1 }, null), RangeError);
  assert.deepEqual(sent, []);
});

test("only a line with uneven answers counts as unsteady", () => {
  assert.equal(isUnsteady([2, 3, 77, 40, 3]), false, "too few to tell");
  assert.equal(isUnsteady([2, 3, 3, 5, 8, 10, 22, 30, 43, 49, 71]), true);
  assert.equal(isUnsteady([80, 82, 81, 85, 80, 90, 84, 83, 81]), false, "far away is not unsteady");
  assert.equal(isUnsteady([2, 2, 2, 3, 2, 2, 3, 2, 2, 90]), false, "one spike");
});

test("a still picture does not make the line look unsteady", () => {
  const dozing = [4, 66, 115, 5, 90, 60, 4, 110, 70, 100];
  const seen = (fps) => dozing.reduce((times, rtt) => answerTimes(times, rtt, fps), []);
  assert.equal(isUnsteady(seen(0)), false);
  assert.equal(isUnsteady(seen(4)), true);
  assert.deepEqual(answerTimes([5, 6], 0, 30), []);
});

test("waits while the person there is being asked, and not longer", async () => {
  const answers = ["awaiting-consent", "consent-busy", null];
  const work = async () => {
    const error = answers.shift();
    if (error) throw new Error(error);
    return "open";
  };
  assert.equal(await untilAnswered(work, () => true, 1), "open");
  let asked = 0;
  const denied = async () => { asked++; throw new Error("consent-denied"); };
  await assert.rejects(untilAnswered(denied, () => true, 1), /consent-denied/);
  assert.equal(asked, 1);
  const closed = async () => { asked++; throw new Error("awaiting-consent"); };
  await assert.rejects(untilAnswered(closed, () => false, 1));
  assert.equal(asked, 2);
});

test("a picture that stands still is not counted as running", () => {
  assert.equal(currentFps(60, 10_000, 10_900), 60);
  assert.equal(currentFps(60, 10_000, 13_000), 0);
  assert.equal(isSilent(0, 0, 60_000), false, "older devices never answer");
  assert.equal(isSilent(10_000, 0, 12_500), false, "asked every two seconds");
  assert.equal(isSilent(10_000, 14_000, 15_000), false, "pictures still come");
  assert.equal(isSilent(10_000, 10_000, 15_000), true);
});
