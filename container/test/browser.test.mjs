// Parts of the web page that work without a browser.
import assert from "node:assert/strict";
import { test } from "node:test";
import { isText, keyCode, signCode, wheelMove } from "../web/js/input.js";
import { html } from "../web/js/markup.js";
import { loginPage } from "../web/js/pages.js";
import { qualityMessage } from "../web/js/settings.js";
import { follow, pairKind, pointerGain } from "../web/js/touchpad.js";
import { centre, pinch, scaleAfterResize, TouchInput, WHOLE } from "../web/js/touch.js";

test("names from other devices never become part of the page", () => {
  const name = `"><img src=x onerror=alert(1)>'&`;
  const text = String(html`<b title="${name}">${name}</b>${[name].map((n) => html`<i>${n}</i>`)}`);
  assert.ok(!text.includes("<img") && !/title="[^"]*"[^>]*img/.test(text), text);
});

test("shortcuts follow the letter and not the place of the key", () => {
  const key = (value, code, more = {}) => ({ key: value, code, getModifierState: () => false, ...more });
  assert.equal(keyCode(key("z", "KeyY", { ctrlKey: true })), 6, "German keyboard");
  assert.equal(keyCode(key("y", "KeyZ", { ctrlKey: true })), 16);
  assert.equal(keyCode(key("ArrowUp", "ArrowUp")), 126);
  assert.ok(isText(key("ä", "Quote")));
  assert.ok(isText(key("@", "KeyQ", { ctrlKey: true, altKey: true, getModifierState: () => true })), "AltGr");
  assert.ok(!isText(key("c", "KeyC", { ctrlKey: true })));
  assert.ok(!isText(key("Enter", "Enter")));
});

test("one step of the wheel stays one step on the other side", () => {
  const step = { deltaMode: 0, deltaX: 0, deltaY: 100, wheelDeltaX: 0, wheelDeltaY: -120 };
  assert.deepEqual(wheelMove(step, false), { delta_x: 0, delta_y: -3, is_continuous: false });
  const touchpad = { deltaMode: 0, deltaX: 0, deltaY: 7, wheelDeltaX: 0, wheelDeltaY: -8 };
  assert.equal(wheelMove(touchpad, false).delta_y, -2);
  assert.equal(wheelMove(touchpad, true).delta_y, -7);
});

test("two fingers enlarge the spot between them and never show an empty edge", () => {
  const view = { width: 400, height: 800 };
  const twice = pinch(WHOLE, { gap: 100, x: 100, y: 200 }, { gap: 200, x: 100, y: 200 }, view);
  assert.deepEqual(twice, { scale: 2, x: -100, y: -200 });
  assert.deepEqual(pinch(twice, { gap: 100, x: 0, y: 0 }, { gap: 100, x: 900, y: 900 }, view), { scale: 2, x: 0, y: 0 });
  assert.equal(pinch(twice, { gap: 100, x: 0, y: 0 }, { gap: 10, x: 0, y: 0 }, view).scale, 1);
});

test("the spot last touched stays in the middle when the keyboard takes half of the view", () => {
  const picture = { width: 1600, height: 900 }, view = { width: 400, height: 300 };
  const zoom = centre({ scale: 3, x: 0, y: 0 }, { x: 0.6, y: 0.6 }, picture, view);
  assert.equal(zoom.x + 0.6 * 400 * 3, 200);
  assert.equal(Math.round(zoom.y + (37.5 + 0.6 * 225) * 3), 150);
  assert.deepEqual(centre({ scale: 2, x: 0, y: 0 }, { x: 0, y: 0 }, { width: 4, height: 3 }, view), { scale: 2, x: 0, y: 0 });
});

test("the picture keeps its size while the keyboard is open and returns afterwards", () => {
  const picture = { width: 1600, height: 900 }, wide = { width: 800, height: 450 }, flat = { width: 800, height: 90 };
  const open = scaleAfterResize(1, picture, wide, flat);
  assert.equal(open, 5);
  assert.equal(scaleAfterResize(open, picture, flat, wide), 1);
  assert.equal(scaleAfterResize(2, picture, wide, { width: 450, height: 800 }), 2);
});

test("a new password for an existing key needs the backup file first", () => {
  const isLocked = (view) => /<button class="btn pri big" disabled/.test(String(loginPage(view)));
  assert.equal(isLocked({ hasPassword: false, hasKey: false }), false, "the first owner needs no file");
  assert.equal(isLocked({ hasPassword: true, hasKey: true, setup: true, keyFile: null }), true);
  assert.equal(isLocked({ hasPassword: true, hasKey: true, setup: true, keyFile: { name: "a", key: {} } }), false);
});

/** Fingers on a view of 400 x 300 at 10, 20. Every event is [type, finger, x, y, time]. */
function touch(events, isPad = false) {
  const seen = [];
  const note = (name) => (...values) => seen.push([name, ...values]);
  const canvas = {
    width: 1600, height: 900, style: {}, setPointerCapture() {},
    parentElement: { getBoundingClientRect: () => ({ left: 10, top: 20, width: 400, height: 300 }) },
  };
  const input = new TouchInput({ canvas, click: note("click"), press: note("press"), drag: note("drag"), release: note("release"), scroll: note("scroll"), move: note("move") });
  input.setPad(isPad);
  for (const [type, pointerId, clientX, clientY, timeStamp] of events) {
    input.handle({ type: `pointer${type}`, pointerId, clientX, clientY, timeStamp });
  }
  input.close();
  return { seen, transform: canvas.style.transform };
}

test("a tap with two fingers is one right click between them", () => {
  const { seen } = touch([["down", 1, 100, 100, 0], ["down", 2, 160, 120, 30], ["move", 2, 163, 121, 60], ["up", 1, 100, 100, 120], ["up", 2, 163, 121, 140]]);
  assert.deepEqual(seen, [["click", { clientX: 130, clientY: 110 }, 1, 1]]);
});

test("two fingers that move, rest, scrolled before or get a third one never click", () => {
  const down = [["down", 1, 100, 100, 0], ["down", 2, 160, 100, 10]], up = (at) => [["up", 1, 100, 100, at], ["up", 2, 160, 100, at + 5]];
  const wide = touch([...down, ["move", 2, 260, 100, 50], ...up(90)]);
  assert.deepEqual(wide.seen, []);
  assert.match(wide.transform, /scale\(2\.6/);
  assert.deepEqual(touch([...down, ...up(900)]).seen, []);
  assert.deepEqual(touch([...down, ["down", 3, 200, 200, 20], ...up(60), ["up", 3, 200, 200, 70]]).seen, []);
  assert.deepEqual(touch([...down, ["cancel", 1, 100, 100, 40], ["cancel", 2, 160, 100, 45]]).seen, []);
  const scrolled = touch([["down", 1, 100, 100, 0], ["move", 1, 100, 150, 20], ["down", 2, 160, 100, 30], ...up(80)]);
  assert.deepEqual(scrolled.seen.map(([name]) => name), ["scroll"]);
});

test("the quality asks for less picture and never for a codec the browser cannot show", () => {
  assert.equal(qualityMessage("auto", true).max_long_edge, 0);
  assert.ok(qualityMessage("saving", true).max_bitrate_kbps < qualityMessage("balanced", true).max_bitrate_kbps);
  const { prefer_hevc: wants, hevc_unsupported: cannot } = qualityMessage("sharp", false);
  assert.deepEqual([wants, cannot], [false, true]);
});

test("a sign from a phone keyboard becomes a key for shortcuts", () => {
  assert.deepEqual(["c", "Z", "5", " ", "ä"].map(signCode), [8, 6, 23, 49, undefined]);
});

// The view starts at 10, 20 and is 400 x 300, so the pointer starts at 210, 170.
test("as a touchpad the finger pushes the pointer and a tap clicks where it is", () => {
  const { seen } = touch([
    ["down", 1, 50, 60, 0], ["move", 1, 70, 60, 1000], ["up", 1, 70, 60, 1010],
    ["down", 1, 300, 250, 2000], ["up", 1, 302, 251, 2050],
  ], true);
  assert.deepEqual(seen.map(([name]) => name), ["move", "click"]);
  const [[, moved], [, clicked, button, count]] = seen;
  assert.ok(Math.abs(moved.clientX - 220.4) < 0.01 && Math.abs(moved.clientY - 170) < 0.01, JSON.stringify(moved));
  assert.deepEqual([clicked, button, count], [moved, 0, 1]);
});

test("as a touchpad two taps in different places are a double click at the pointer", () => {
  const { seen } = touch([["down", 1, 50, 60, 0], ["up", 1, 50, 60, 40], ["down", 1, 62, 64, 200], ["up", 1, 62, 64, 240]], true);
  assert.deepEqual(seen.map(([, at, , count]) => [Math.round(at.clientX), Math.round(at.clientY), count]), [[210, 170, 1], [210, 170, 2]]);
});

test("as a touchpad two fingers scroll, enlarge or click right, each at the pointer", () => {
  const down = [["down", 1, 100, 100, 0], ["down", 2, 160, 100, 10]], up = [["up", 1, 100, 100, 120], ["up", 2, 160, 100, 125]];
  const scrolled = touch([...down, ["move", 1, 100, 140, 40], ["move", 2, 160, 140, 45], ...up], true);
  assert.deepEqual([...new Set(scrolled.seen.map(([name]) => name))], ["scroll"]);
  assert.equal(scrolled.seen.reduce((sum, [, , , dy]) => sum + dy, 0), 40);
  assert.ok(!scrolled.transform, "nothing is enlarged");
  const wide = touch([...down, ["move", 2, 260, 100, 50], ...up], true);
  assert.deepEqual(wide.seen, []);
  assert.match(wide.transform, /scale\(2\.6/);
  const [[name, at, button]] = touch([...down, ...up], true).seen;
  assert.deepEqual([name, Math.round(at.clientX), Math.round(at.clientY), button], ["click", 210, 170, 1]);
});

test("the pointer is exact when slow, fast when pushed, and an enlarged picture follows it", () => {
  assert.ok(pointerGain(1, 0, 16) < 0.6);
  assert.equal(pointerGain(80, 0, 16), 2.5);
  assert.equal(pairKind({ gap: 60, x: 0, y: 0 }, { gap: 63, x: 4, y: 2 }, 10), "");
  const view = { width: 400, height: 300 };
  assert.deepEqual(follow({ scale: 2, x: -100, y: -100 }, { x: 390, y: 150 }, view), { scale: 2, x: -170, y: -100 });
});
