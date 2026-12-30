import assert from "node:assert/strict";
import { generateKeyPairSync, sign } from "node:crypto";
import { beforeEach, test } from "node:test";
import { deriveKey } from "../src/blake3-derive.js";
import { certifiedDevice } from "../src/admin-lookup.js";
import { chooseProtocol, createRelayRoom, handleRelay } from "../src/relay.js";

const FAR = "9999999999999";
const CONTEXT = "iroh-relay handshake v1 challenge signature";

function newKey() {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const raw = publicKey.export({ type: "spki", format: "der" }).subarray(-32);
  return { raw, hex: raw.toString("hex"), sign: (data) => sign(null, Buffer.from(data), privateKey) };
}
const root = newKey();
const issue = (by, device, expires = FAR) =>
  `v1.${device.hex}.${expires}.${by.sign(`selfremote-admin-v1:${device.hex}:${expires}`).toString("hex")}`;

class Socket {
  sent = [];
  closed = null;
  serializeAttachment(value) { this.attachment = structuredClone(value); }
  deserializeAttachment() { return this.attachment ?? null; }
  send(data) { this.sent.push(Buffer.from(data)); }
  close(code) { this.closed ??= code ?? 1000; }
  last() { return this.sent.at(-1); }
}

let sockets, room;
const Room = createRelayRoom(root.hex);
const newRoom = () => new Room({ getWebSockets: () => sockets }, {});
beforeEach(() => { sockets = []; room = newRoom(); });

async function attach(device, { cert = "", signer = device, protocol = "iroh-relay-v2" } = {}) {
  const ws = new Socket();
  sockets.push(ws);
  room.admit(ws, await certifiedDevice(root.hex, "", cert, Date.now()), protocol);
  const challenge = ws.last().subarray(1);
  const auth = Buffer.concat([[1], device.raw, [64], signer.sign(deriveKey(CONTEXT, challenge))]
    .map((p) => Buffer.from(p)));
  await room.webSocketMessage(ws, bytes(auth));
  return ws;
}
const bytes = (buf) => Uint8Array.from(buf).buffer;
const packet = (to, body, tag = 4) => bytes(Buffer.concat([Buffer.from([tag]), to.raw, Buffer.from([0]), Buffer.from(body)]));
const isPacketFrom = (buf, from, body) =>
  buf?.[0] === 6 && buf.subarray(1, 33).equals(from.raw) && buf.subarray(34).toString() === body;

test("blake3 matches the reference implementation", () => {
  assert.equal(
    Buffer.from(deriveKey(CONTEXT, new Uint8Array(16).fill(0x42))).toString("hex"), "ee82ee47a2a8229164715336966ae608f1fdeb9a19764342cadc6579c20a7d5e");
});

test("protocol choice prefers v2 and refuses unknown ones", () => {
  assert.equal(chooseProtocol("iroh-relay-v2, iroh-relay-v1"), "iroh-relay-v2");
  assert.equal(chooseProtocol("iroh-relay-v1"), "iroh-relay-v1");
  assert.equal(chooseProtocol("chat"), null);
  assert.equal(chooseProtocol(null), null);
});

test("admin and helped device exchange packets", async () => {
  const [admin, pc] = [newKey(), newKey()];
  const a = await attach(admin, { cert: issue(root, admin) });
  const p = await attach(pc);
  assert.deepEqual([...a.last()], [2]);
  await room.webSocketMessage(a, packet(pc, "hi"));
  assert.ok(isPacketFrom(p.last(), admin, "hi"));
  await room.webSocketMessage(p, packet(admin, "yo"));
  assert.ok(isPacketFrom(a.last(), pc, "yo"));
  await room.webSocketMessage(a, packet(pc, "xxbatch", 5));
  assert.equal(p.last()[0], 7);
});

test("a stranger cannot reach an admin who did not contact them", async () => {
  const [admin, stranger] = [newKey(), newKey()];
  const a = await attach(admin, { cert: issue(root, admin) });
  const s = await attach(stranger);
  const before = a.sent.length;
  await room.webSocketMessage(s, packet(admin, "spam"));
  assert.equal(a.sent.length, before);
});

test("two strangers cannot use the relay, whatever certificate they show", async () => {
  const other = newKey();
  const certs = ["", issue(newKey(), other), issue(root, other, "1000"),
    issue(root, other, "1000").replace(".1000.", `.${FAR}.`), "v1...", "x"];
  for (const cert of certs) {
    const [x, y] = [newKey(), newKey()];
    const from = await attach(cert.includes(other.hex) ? other : x, { cert });
    const to = await attach(y);
    const before = to.sent.length;
    await room.webSocketMessage(from, packet(y, "abuse"));
    assert.equal(to.sent.length, before, cert);
  }
});

test("copied certificate and foreign signature are refused", async () => {
  const [admin, thief] = [newKey(), newKey()];
  for (const ws of [
    await attach(thief, { cert: issue(root, admin) }),
    await attach(admin, { cert: issue(root, admin), signer: thief }),
  ]) {
    assert.equal(ws.last()[0], 3);
    assert.equal(ws.closed, 1008);
  }
});

test("a revoked device gets no admin rights", async () => {
  const admin = newKey();
  const list = `v1.5.${admin.hex}.${root.sign(`selfremote-revoked-v1:5:${admin.hex}`).toString("hex")}`;
  assert.equal(await certifiedDevice(root.hex, list, issue(root, admin), Date.now()), null);
  assert.equal(await certifiedDevice(root.hex, "damaged", issue(root, admin), Date.now()), null);
});

test("ping is answered, flooding and garbage close the connection", async () => {
  const s = await attach(newKey());
  const ping = Buffer.from([9, 1, 2, 3, 4, 5, 6, 7, 8]);
  await room.webSocketMessage(s, bytes(ping));
  assert.deepEqual([...s.last()], [10, 1, 2, 3, 4, 5, 6, 7, 8]);
  for (let i = 0; i < 70 && s.closed === null; i++) await room.webSocketMessage(s, bytes(ping));
  assert.equal(s.closed, 1008);
  for (const garbage of [bytes([200]), "text", new ArrayBuffer(0), new ArrayBuffer(70_000)]) {
    const ws = await attach(newKey());
    await room.webSocketMessage(ws, garbage);
    assert.equal(ws.closed, 1008);
  }
});

test("packets are refused before the handshake is finished", async () => {
  const [admin, pc] = [newKey(), newKey()];
  const p = await attach(pc);
  const ws = new Socket();
  room.admit(ws, await certifiedDevice(root.hex, "", issue(root, admin), Date.now()), "iroh-relay-v2");
  await room.webSocketMessage(ws, packet(pc, "early"));
  assert.equal(ws.closed, 1008);
  assert.deepEqual([...p.last()], [2]);
});

test("a second connection takes over and hands back when it ends", async () => {
  const [admin, pc] = [newKey(), newKey()];
  const a = await attach(admin, { cert: issue(root, admin) });
  const first = await attach(pc);
  const second = await attach(pc);
  assert.deepEqual([...first.last()], [13, 1]);
  await room.webSocketMessage(a, packet(pc, "new"));
  assert.ok(isPacketFrom(second.last(), admin, "new"));
  room.webSocketClose(second);
  await room.webSocketMessage(a, packet(pc, "old"));
  assert.ok(isPacketFrom(first.last(), admin, "old"));
});

test("the other side learns at once that a device is gone", async () => {
  const [admin, pc] = [newKey(), newKey()];
  const a = await attach(admin, { cert: issue(root, admin) });
  const p = await attach(pc);
  await room.webSocketMessage(a, packet(pc, "hi"));
  room.webSocketClose(p);
  assert.deepEqual(a.last(), Buffer.concat([Buffer.from([8]), pc.raw]));
});

test("connections survive hibernation", async () => {
  const [admin, pc] = [newKey(), newKey()];
  const a = await attach(admin, { cert: issue(root, admin) });
  const p = await attach(pc);
  room = newRoom();
  await room.webSocketMessage(a, packet(pc, "awake"));
  assert.ok(isPacketFrom(p.last(), admin, "awake"));
});

test("entry point accepts WebSockets only and limits new connections", async () => {
  const plain = new Request("https://x.test/relay");
  assert.equal((await handleRelay(plain, {})).status, 426);
  const upgrade = { headers: new Headers({ Upgrade: "websocket" }) };
  const env = { RELAY_LIMIT: { limit: async () => ({ success: false }) } };
  assert.equal((await handleRelay(upgrade, env)).status, 429);
});
