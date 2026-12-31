// Single windows, their menus, and why the picture takes the way over the server.
import assert from "node:assert/strict";
import { test } from "node:test";
import { detourText } from "../web/js/line.js";
import { isPicture, pictureMessage } from "../web/js/pictures.js";
import { menusOf, pictureBox, windowChoices } from "../web/js/windows.js";

const box = (id, parent, x, y, kind = 2) => ({ window_id: id, parent_window_id: parent, kind, rel_x: x, rel_y: y, width: 100, height: 50 });

test("the list shows open windows, the last used program first", () => {
  const app = (name, rank, windows, more) => ({ bundle_id: name, name, mru_rank: rank, icon_png_b64: "", windows, ...more });
  const list = windowChoices([
    app("Editor", 2, [{ window_id: 5, title: "" }]), app("Browser", 1, [{ window_id: 7, title: "A" }, { window_id: 8, title: "B" }]),
    app("__openuu_full_desktop__", 0, [{ window_id: 1, title: "x" }]), app("Game", 3, [], { is_installed_only: true }),
  ]);
  assert.deepEqual(list.map((w) => [w.id, w.name]), [[7, "A"], [8, "B"], [5, "Editor"]]);
});

test("a menu of a menu is placed inside the window, those of other windows are left out", () => {
  const menus = menusOf([box(12, 11, 100, 20), box(11, 1, 10, 30), box(20, 2, 0, 0), box(30, 1, 0, 0, 1)], 1);
  assert.deepEqual(menus.map(({ id, x, y }) => [id, x, y]), [[11, 10, 30], [12, 110, 50]]);
  assert.deepEqual(menusOf([box(3, 4, 0, 0), box(4, 3, 0, 0)], 1), []);
});

test("the picture is found inside its element", () => {
  assert.deepEqual(pictureBox({ left: 10, top: 0, width: 400, height: 400 }, 200, 100), { left: 10, top: 100, width: 400, height: 200 });
});

test("only pictures of a sensible kind and size go to the clipboard over there", async () => {
  const message = await pictureMessage(new Blob([new Uint8Array([1, 2, 3])], { type: "image/png" }));
  assert.equal(message.image_b64, "AQID");
  assert.ok(isPicture(message));
  assert.equal(await pictureMessage(new Blob(["<svg/>"], { type: "image/svg+xml" })), null);
  assert.equal(await pictureMessage(new Blob([new Uint8Array(12 * 1024 * 1024)], { type: "image/png" })), null);
  assert.equal(await pictureMessage(undefined), null);
  assert.ok(!isPicture({ clip_kind: 1, mime_type: "text/html", image_b64: "AQID" }));
});

test("the reason is only told while the picture goes over the server", () => {
  assert.match(detourText({ mode: "relay", diagReason: "ice_failed" }), /neu gesucht/);
  assert.equal(detourText({ mode: "p2p_lan", diagReason: "ice_failed" }), "");
  assert.equal(detourText(null), "");
});
