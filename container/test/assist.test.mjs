// Chat, drawing, screens, facts and the way back after a restart.
import assert from "node:assert/strict";
import { test } from "node:test";
import { answerText, factRows, isCode, photoName, readHost, runningTime, screenText, size } from "../web/js/assist-parts.js";
import { cleanText, MAX_TEXT } from "../web/js/chat-panel.js";
import { AGAIN, callAgain, GONE } from "../web/js/comeback.js";
import { Line, spotIn } from "../web/js/drawing.js";
import { shell } from "../web/js/pages.js";
import { sessionMarkup } from "../web/js/session-markup.js";

test("only what the other program clearly offers gets a button", () => {
  const host = readHost({ kind: "host", can_chat: true, can_draw: "yes", screens: [{ id: 2, name: " DELL\n27 ", width: 1920, height: 1080, is_main: true }, { id: "3" }, null], screen: 2 });
  assert.deepEqual([host.canChat, host.canDraw, host.canInfo, host.canRestart, host.canElevate], [true, false, false, false, false]);
  assert.deepEqual(host.screens, [{ id: 2, name: "DELL 27", width: 1920, height: 1080, isMain: true }]);
  assert.deepEqual(readHost({ screens: "no" }).screens, []);
  assert.equal(readHost({ screens: Array.from({ length: 99 }, (_, id) => ({ id })) }).screens.length, 32);
  assert.deepEqual(screenText(host.screens[0], 0), { title: "Bildschirm 1", more: "Hauptbildschirm, DELL 27, 1920\u00a0×\u00a01080" });
});

test("every answer has a text and unknown ones have none", () => {
  for (const outcome of ["waiting", "denied", "busy", "failed", "unsupported"]) assert.ok(answerText({ what: "info", outcome }));
  assert.equal(answerText({ what: "info", outcome: "done" }), "");
  assert.match(answerText({ what: "restart", outcome: "done" }), /startet neu/);
  for (const odd of [{ what: "host", outcome: "done" }, { what: "info", outcome: "toString" }, { what: "constructor", outcome: "done" }, undefined]) assert.equal(answerText(odd), null);
  assert.ok(isCode("123456789") && !isCode("12345678") && !isCode("12345678a") && !isCode(undefined));
});

test("the facts are short, readable and leave out what is missing", () => {
  const rows = factRows({
    system: "Windows 11", computer: "PC", processor: "x".repeat(500), memory_bytes: 16 * 1024 ** 3, memory_free_bytes: 8.25 * 1024 ** 3,
    disks: [{ name: "C:", total_bytes: 476 * 1024 ** 3, free_bytes: 0 }, { name: "D:", total_bytes: 0 }], running_s: 93_700,
  });
  assert.deepEqual(rows.map(([name]) => name), ["System", "Name", "Prozessor", "Arbeitsspeicher", "Laufwerk C:", "Läuft seit"]);
  assert.equal(rows[2][1].length, 120);
  assert.equal(rows[3][1], "8,3 GB frei von 16 GB");
  assert.equal(rows[4][1], "0 B frei von 476 GB");
  assert.equal(rows[5][1], "1 Tag, 2 Std.");
  assert.deepEqual(factRows(null), []);
  assert.deepEqual([size(1.5 * 1024 ** 4), size(NaN), runningTime(3900), runningTime(59)], ["1,5 TB", "0 B", "1 Std. 5 Min.", "0 Min."]);
});

test("the picture to keep is named after the time", () => {
  assert.equal(photoName(new Date(2027, 0, 2, 3, 4, 5)), "SelfRemote-2027-01-02-030405.png");
});

test("a message is cut, and an empty one is none", () => {
  assert.equal(cleanText("  a\r\nb "), "a\nb");
  assert.equal(cleanText("x".repeat(9000)).length, MAX_TEXT);
  assert.deepEqual([cleanText(" \n "), cleanText(7), cleanText(undefined)], ["", "", ""]);
});

test("a line travels in pieces that follow each other and ends once", () => {
  const sent = [];
  const line = new Line(7, (message) => sent.push(message));
  for (let i = 0; i < 600; i++) line.add({ x: i / 600, y: 0.5 });
  line.add({ x: 599 / 600, y: 0.5 }); // the same spot again
  line.flush();
  line.flush();
  line.flush(true);
  assert.deepEqual(sent.map((m) => m.points.length / 2), [256, 256, 88, 0]);
  assert.deepEqual(sent.map((m) => m.done), [false, false, false, true]);
  assert.ok(sent.every((m) => m.kind === "stroke" && m.id === 7 && !m.clear));
  assert.equal(sent[1].points[0], 256 / 600);
  for (let i = 0; i < 9000; i++) line.add({ x: (i % 2) / 2, y: 0.1 });
  assert.ok(line.isFull && line.points.length === 4000);
});

test("drawing starts on the picture only and stays inside it", () => {
  const box = { left: 100, top: 50, width: 200, height: 100 };
  assert.deepEqual(spotIn(box, { clientX: 200, clientY: 100 }, false), { x: 0.5, y: 0.5 });
  assert.equal(spotIn(box, { clientX: 20, clientY: 100 }, false), null);
  assert.deepEqual(spotIn(box, { clientX: 20, clientY: 900 }, true), { x: 0, y: 1 });
});

/** A clock that only moves while the loop waits. */
function loop(results, isWanted = () => true) {
  let time = 0, tries = 0;
  const pauses = [];
  const pause = async (ms) => (pauses.push(ms), (time += ms));
  const dial = async () => results[Math.min(tries++, results.length - 1)];
  return callAgain({ dial, isWanted: () => isWanted(tries), pause, now: () => time }).then((result) => ({ result, tries, pauses, time }));
}

test("after a restart the number is called every 5 to 8 seconds until somebody answers", async () => {
  const { result, tries, pauses } = await loop([AGAIN, AGAIN, ""]);
  assert.deepEqual([result, tries], ["", 3]);
  assert.ok(pauses.every((ms) => ms >= 5000 && ms <= 8000));
  assert.equal((await loop([AGAIN, "consent-denied"])).result, "consent-denied");
});

test("calling ends after 15 minutes or when it is not wanted any more", async () => {
  const { result, time } = await loop([AGAIN]);
  assert.equal(result, GONE);
  assert.ok(time >= 15 * 60_000 && time < 15 * 60_000 + 8000);
  assert.deepEqual(await loop([AGAIN], (tries) => tries < 2).then(({ result: end, tries }) => [end, tries]), ["", 2]);
});

test("while a computer restarts the page says so and can be stopped", () => {
  const server = { browserControl: true, computers: [{ code: "123456789", name: "PC", online: true }], helps: [], devices: [] };
  const page = String(shell({ server, page: "verbinden", typed: "", device: {}, call: { phase: "restart" }, theme: "auto" }));
  assert.match(page, /startet neu/);
  assert.match(page, /data-a="cancel"/);
  assert.match(page, /data-a="own:123456789" disabled/);
});

test("the new buttons stay hidden until the other program offers them, the name is never markup", () => {
  const page = String(sessionMarkup({ name: "<img src=x>", isAndroid: false, canDetach: true }));
  assert.ok(!page.includes("<img"));
  for (const action of ["chat", "draw", "screens", "info", "elevate", "restart"]) {
    const buttons = [...page.matchAll(new RegExp(`<button [^>]*data-h="${action}"[^>]*>`, "g"))].map(([tag]) => tag);
    const first = buttons[0];
    assert.match(first, / hidden>/, action);
  }
  assert.doesNotMatch(/<button [^>]*data-h="photo"[^>]*>/.exec(page)[0], / hidden/);
});
