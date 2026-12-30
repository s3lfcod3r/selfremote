// Speech between the two people.
import assert from "node:assert/strict";
import { test } from "node:test";
import { decode, encode } from "../web/js/mulaw.js";
import { Voice } from "../web/js/voice.js";

test("speech survives the packing", () => {
  const said = Float32Array.from({ length: 640 }, (_, i) => Math.sin(i / 7) * (i / 640));
  const heard = decode(encode(said));
  said.forEach((sample, i) => assert.ok(Math.abs(sample - heard[i]) < 0.005 + Math.abs(sample) * 0.04, `${i}: ${sample} ${heard[i]}`));
  // The values everybody else uses, too.
  assert.deepEqual([...encode([0, 1, -1, 5])], [0xff, 0x80, 0x00, 0x80]);
});

test("the microphone stays off with an old help program", async () => {
  const sent = [];
  const voice = new Voice({ send: (m) => sent.push(m), onChange() {} });
  assert.match(await voice.toggle(), /zu alt/);
  voice.setOther(0);
  assert.match(await voice.toggle(), /zu alt/);
  assert.equal(voice.isOn, false);
  assert.deepEqual(sent, []);
});

test("one can see whose microphone is on", () => {
  let changes = 0;
  const voice = new Voice({ send() {}, onChange: () => changes++ });
  [1, 1, 2, 2].forEach((state) => voice.setOther(state));
  assert.equal(changes, 2);
  assert.match(voice.text, /andere Mikrofon ist an, deins ist aus/);
});
