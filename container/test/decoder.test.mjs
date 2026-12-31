// The picture on devices without a video chip.
import assert from "node:assert/strict";
import { test } from "node:test";
import { WindowVideoDecoder } from "../web/js/media.js";

const start = [0, 0, 0, 1];
const picture = new Uint8Array([...start, 0x67, 0x42, 0xc0, 0x1f, 1, 2, ...start, 0x68, 0xce, 3, ...start, 0x65, 1, 2, 3]);

test("a browser that refuses the video chip is asked again without it", () => {
  const asked = [];
  let fail;
  globalThis.VideoDecoder = class {
    state = "unconfigured";
    constructor({ error }) { fail = error; }
    configure({ hardwareAcceleration }) { asked.push(hardwareAcceleration); this.state = "configured"; }
    decode() {}
    close() { this.state = "closed"; }
  };
  globalThis.EncodedVideoChunk = class {};
  let keyframes = 0;
  const decoder = new WindowVideoDecoder(1, () => {}, () => (keyframes += 1));
  decoder.decodePacket(1, 1, 0, 100, 100, picture);
  fail(new Error("Unsupported configuration"));
  decoder.decodePacket(1, 1, 1, 100, 100, picture);
  assert.deepEqual(asked, ["prefer-hardware", "no-preference"]);
  assert.ok(keyframes > 0);
});
