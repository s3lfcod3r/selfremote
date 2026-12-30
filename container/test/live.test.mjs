// The same checks against a running service, over real HTTP and WebSockets.
// Without SERVICE_URL the container service is started here. For Cloudflare:
//   cd worker && npx wrangler dev --config test/wrangler.relay-dev.toml --port 8787
//   SERVICE_URL=http://127.0.0.1:8787 node --test container/test/live.test.mjs
import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { connect } from "node:net";
import { after, before, test } from "node:test";
import { deriveKey } from "../../worker/src/blake3-derive.js";
import { deriveDeviceCode } from "../../worker/src/register.js";
import { parseNetworks, PRIVATE_NETWORKS } from "../src/client-address.js";
import { openDatabase } from "../src/database.js";
import { createService } from "../src/server.js";
import { issue, lookupHeaders, newKey, root } from "./keys.mjs";

const CONTEXT = "iroh-relay handshake v1 challenge signature";
const PROTOCOLS = ["iroh-relay-v2", "iroh-relay-v1"];
const WAIT_MS = 5000;

let base = process.env.SERVICE_URL;
let service;
before(async () => {
  if (base) return;
  service = await createService({
    root: root.hex, db: openDatabase(":memory:"), readRevoked: () => "",
    trusted: parseNetworks(PRIVATE_NETWORKS),
  });
  await new Promise((done) => service.server.listen(0, "127.0.0.1", done));
  base = `http://127.0.0.1:${service.server.address().port}`;
});
after(() => service?.close());

async function register(key) {
  const code = String(await deriveDeviceCode(key.raw));
  const time = Date.now();
  const message = `openuu-coord-v1:${code}:${key.hex}:ticket:${time}`;
  return fetch(`${base}/v1/register`, {
    method: "POST",
    body: JSON.stringify({
      device_code: code, device_id: "id", device_name: "Büro-PC", endpoint_id: key.hex,
      pubkey_hex: key.hex, ticket: "ticket", timestamp_ms: time,
      signature_hex: key.sign(message).toString("hex"),
    }),
  });
}

const lookup = (path, key, cert, body = "") =>
  fetch(base + path, {
    method: body ? "POST" : "GET", body: body || undefined,
    headers: lookupHeaders(path, key, cert, body),
  });

/** Opens a relay connection and collects the frames that arrive. */
async function attach(key, { cert = "", protocols = PROTOCOLS } = {}) {
  const url = `${base.replace(/^http/, "ws")}/relay${cert && `?token=${encodeURIComponent(cert)}`}`;
  const ws = new WebSocket(url, protocols);
  ws.binaryType = "arraybuffer";
  const frames = [];
  let wake = () => {};
  let closed = null;
  ws.onmessage = (e) => (frames.push(Buffer.from(e.data)), wake());
  ws.onclose = (e) => ((closed = e.code), wake());
  ws.onerror = () => {};
  const peer = {
    ws,
    closed: () => closed,
    async next() {
      const until = Date.now() + WAIT_MS;
      while (!frames.length && closed === null && Date.now() < until) {
        await new Promise((done) => ((wake = done), setTimeout(done, 100)));
      }
      return frames.shift();
    },
    async waitClosed() {
      for (let i = 0; i < 50 && closed === null; i++) await new Promise((d) => setTimeout(d, 100));
      return closed;
    },
  };
  const challenge = await peer.next();
  if (challenge) {
    assert.equal(challenge[0], 0);
    ws.send(Buffer.concat([
      Buffer.from([1]), key.raw, Buffer.from([64]), key.sign(deriveKey(CONTEXT, challenge.subarray(1))),
    ]));
    peer.answer = await peer.next();
  }
  return peer;
}
const packet = (to, body) => Buffer.concat([Buffer.from([4]), to.raw, Buffer.from([0]), body]);

test("ping, health and unknown addresses", async () => {
  assert.equal(await (await fetch(`${base}/ping`)).text(), "pong");
  assert.deepEqual(await (await fetch(`${base}/health`)).json(), { status: "ok", service: "selfremote" });
  for (const path of ["/", "/v1/devices", "/relay/x", "/../data/selfremote.db"]) {
    assert.equal((await fetch(base + path)).status, 404, path);
  }
  assert.equal((await fetch(`${base}/relay`)).status, 426);
});

test("a device registers and only an admin finds it", async () => {
  const [pc, admin, stranger] = [newKey(), newKey(), newKey()];
  const answer = await register(pc);
  assert.equal(answer.status, 200);
  const { assigned_code: code } = await answer.json();
  assert.match(code, /^\d{9}$/);

  for (const path of [`/v1/resolve/${code}`, `/v1/resolve-endpoint/${pc.hex}`]) {
    const found = await (await lookup(path, admin, issue(admin))).json();
    assert.equal(found.endpoint_id, pc.hex);
    assert.equal(found.device_name, "Büro-PC");
    assert.equal((await lookup(path, stranger, issue(stranger, stranger))).status, 401);
    assert.equal((await lookup(path, stranger, issue(admin))).status, 401);
    assert.equal((await fetch(base + path)).status, 401);
  }
  const list = JSON.stringify({ queries: [{ id: "a", device_code: code }] });
  const batch = await (await lookup("/v1/resolve-batch", admin, issue(admin), list)).json();
  assert.equal(batch.items[0].online, true);
});

test("damaged and oversized registrations are refused", async () => {
  const post = (body) => fetch(`${base}/v1/register`, { method: "POST", body });
  assert.equal((await post("{")).status, 400);
  assert.equal((await post("x".repeat(20_000))).status, 413);
  assert.equal((await post("x".repeat(100_000))).status, 413);
});

test("a request that is far too large does not leave a hanging connection", async () => {
  const { hostname, port } = new URL(base);
  for (const size of [100_000, 5_000_000]) {
    const answers = await new Promise((done) => {
      let got = "";
      const socket = connect(port, hostname);
      const end = () => (socket.destroy(), done(got));
      const timer = setTimeout(end, WAIT_MS);
      socket.on("data", (data) => {
        got += data;
        if (/HTTP\/1.1 200/.test(got)) end();
      }).on("error", () => {}).on("close", () => (clearTimeout(timer), done(`${got}closed`)));
      socket.write(`POST /v1/register HTTP/1.1\r\nhost: x\r\ncontent-length: ${size}\r\n\r\n${"x".repeat(size)}`);
      socket.write("GET /ping HTTP/1.1\r\nhost: x\r\n\r\n");
    });
    assert.match(answers, /HTTP\/1.1 200|closed$/, `${size}`);
  }
});

test("admin and device exchange packets of every size", async () => {
  const [admin, pc] = [newKey(), newKey()];
  const a = await attach(admin, { cert: issue(admin) });
  const p = await attach(pc);
  assert.equal(a.ws.protocol, "iroh-relay-v2");
  assert.deepEqual([...a.answer], [2]);
  assert.deepEqual([...p.answer], [2]);
  for (const size of [1, 1200, 60_000]) {
    const body = randomBytes(size);
    a.ws.send(packet(pc, body));
    const there = await p.next();
    assert.ok(there.subarray(1, 33).equals(admin.raw) && there.subarray(34).equals(body), `${size}`);
    p.ws.send(packet(admin, body));
    assert.ok((await a.next()).subarray(34).equals(body), `${size} back`);
  }
  p.ws.close();
  const gone = await a.next();
  assert.equal(gone[0], 8);
  assert.ok(gone.subarray(1).equals(pc.raw));
  a.ws.close();
});

test("packets keep their order", async () => {
  const [admin, pc] = [newKey(), newKey()];
  const a = await attach(admin, { cert: issue(admin) });
  const p = await attach(pc);
  for (let i = 0; i < 300; i++) a.ws.send(packet(pc, Buffer.from([i >> 8, i & 255])));
  for (let i = 0; i < 300; i++) assert.equal((await p.next()).readUInt16BE(34), i);
  a.ws.close();
  p.ws.close();
});

test("strangers reach nobody and copied certificates are refused", async () => {
  const [admin, x, y] = [newKey(), newKey(), newKey()];
  const a = await attach(admin, { cert: issue(admin) });
  const from = await attach(x, { cert: issue(x, x) });
  const to = await attach(y);
  from.ws.send(packet(y, Buffer.from("abuse")));
  from.ws.send(packet(admin, Buffer.from("abuse")));
  const ping = Buffer.from([9, 1, 2, 3, 4, 5, 6, 7, 8]);
  for (const peer of [a, to]) {
    peer.ws.send(ping); // the answer has to be the first thing that arrives
    assert.equal((await peer.next())[0], 10);
  }
  const thief = await attach(newKey(), { cert: issue(admin) });
  assert.equal(thief.answer[0], 3);
  assert.equal(await thief.waitClosed(), 1008);
  for (const peer of [a, from, to]) peer.ws.close();
});

test("text, oversized frames and unknown protocols close the connection", async () => {
  const chatty = await attach(newKey());
  chatty.ws.send("hello");
  assert.equal(await chatty.waitClosed(), 1008);
  const big = await attach(newKey());
  big.ws.send(Buffer.alloc(100_000, 4));
  assert.ok([1008, 1009].includes(await big.waitClosed()));
  const other = await attach(newKey(), { protocols: ["chat"] });
  assert.equal(other.answer, undefined);
});

test("too many registrations from one address are slowed down", async () => {
  const answers = [];
  for (let i = 0; i < 25; i++) answers.push((await register(newKey())).status);
  assert.equal(answers.at(-1), 429);
});
