import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { connect } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { clientAddress, parseNetworks, PRIVATE_NETWORKS } from "../src/client-address.js";
import { openDatabase } from "../src/database.js";
import { createLimiter } from "../src/limiter.js";
import { createService } from "../src/server.js";
import { issue, lookupHeaders, newKey, revoke, root } from "./keys.mjs";

const KEY = root.hex;
const trusted = parseNetworks(PRIVATE_NETWORKS);

test("the caller behind a proxy is found and cannot lie about the address", () => {
  const cases = [
    ["203.0.113.5", undefined, "203.0.113.5"],
    ["203.0.113.5", "1.1.1.1", "203.0.113.5"], // no proxy, so the header counts for nothing
    ["192.168.1.20", "203.0.113.5", "203.0.113.5"],
    ["::ffff:172.17.0.1", "203.0.113.5", "203.0.113.5"],
    ["192.168.1.20", "1.1.1.1, 203.0.113.5", "203.0.113.5"],
    ["192.168.1.20", "203.0.113.5, 10.0.0.2", "203.0.113.5"],
    ["192.168.1.20", "nonsense", "192.168.1.20"],
    ["fd00::1", "2001:db8::7", "2001:db8::7"],
    ["192.168.1.20", undefined, "192.168.1.20"],
  ];
  for (const [peer, header, expected] of cases) {
    assert.equal(clientAddress(peer, header, trusted), expected, `${peer} ${header}`);
  }
  assert.throws(() => parseNetworks("192.168.1.0/40"));
  assert.throws(() => parseNetworks("proxy"));
});

test("a limit counts per key and starts again", async () => {
  let now = 0;
  const limiter = createLimiter({ limit: 2, periodMs: 1000 }, () => now);
  const ask = async (key) => (await limiter.limit({ key })).success;
  assert.deepEqual([await ask("a"), await ask("a"), await ask("a"), await ask("b")],
    [true, true, false, true]);
  now = 1000;
  assert.equal(await ask("a"), true);
});

test("a caller cannot set the address header of Cloudflare", async () => {
  const seen = [];
  const service = await createService({
    root: KEY, db: openDatabase(":memory:"), readRevoked: () => "", trusted,
  });
  await new Promise((done) => service.server.listen(0, "127.0.0.1", done));
  const url = `http://127.0.0.1:${service.server.address().port}/v1/register`;
  for (let i = 0; i < 21; i++) {
    const headers = { "CF-Connecting-IP": `203.0.113.${i}` };
    seen.push((await fetch(url, { method: "POST", body: "{", headers })).status);
  }
  assert.equal(seen[0], 400);
  assert.equal(seen[20], 429);
  await service.close();
});

test("broken requests do not stop the service", async () => {
  const service = await createService({
    root: KEY, db: openDatabase(":memory:"), readRevoked: () => "", trusted,
  });
  await new Promise((done) => service.server.listen(0, "127.0.0.1", done));
  const { port } = service.server.address();
  const upgrade = "Connection: Upgrade\r\nUpgrade: websocket\r\n";
  const send = (text) => new Promise((done) => {
    let answer = "";
    const tcp = connect(port, "127.0.0.1", () => tcp.write(text));
    tcp.on("data", (d) => (answer += d)).on("close", () => done(answer)).on("error", () => {});
    setTimeout(() => tcp.destroy(), 500);
  });
  const relay = `Sec-WebSocket-Protocol: iroh-relay-v2\r\n`;
  assert.match(await send("GET http://evil.test/ HTTP/1.1\r\nHost: x\r\n\r\n"), /^HTTP\/1.1 400/);
  assert.match(await send("OPTIONS * HTTP/1.1\r\nHost: x\r\n\r\n"), /^HTTP\/1.1 400/);
  assert.match(await send(`GET /other HTTP/1.1\r\nHost: x\r\n${upgrade}\r\n`), /^HTTP\/1.1 404/);
  assert.match(await send(`GET /relay HTTP/1.1\r\nHost: x\r\n${upgrade}\r\n`), /^HTTP\/1.1 400/);
  assert.match(await send(`GET /relay HTTP/1.1\r\nHost: x\r\n${upgrade}${relay}\r\n`), /^HTTP\/1.1 400/);
  assert.match(await send(`GET /relay HTTP/1.1\r\nHost: x\r\nConnection: Upgrade\r\nUpgrade: h2c\r\n\r\n`), /^HTTP\/1.1 426/);
  await send("GARBAGE\r\n\r\n");
  assert.equal(await (await fetch(`http://127.0.0.1:${port}/ping`)).text(), "pong");
  await service.close();
});

/** Starts the real program and returns its output once `until` appears or it ends. */
function start(env, until) {
  const child = spawn(process.execPath, [new URL("../src/main.js", import.meta.url).pathname.replace(/^\/(?=\w:)/, "")],
    { env: { ...process.env, ...env } });
  let output = "";
  return new Promise((done) => {
    const collect = (data) => {
      output += data;
      if (until?.test(output)) done({ child, output });
    };
    child.stdout.on("data", collect);
    child.stderr.on("data", collect);
    child.on("exit", (code) => done({ child, output, code }));
  });
}

test("wrong settings are explained", async () => {
  for (const [env, message] of [
    [{ SELFREMOTE_KEY: "abc" }, /SELFREMOTE_KEY is wrong/],
    [{ SELFREMOTE_KEY: KEY, TRUSTED_PROXIES: "proxy" }, /TRUSTED_PROXIES: "proxy" is not a network/],
  ]) {
    const { code, output } = await start(env);
    assert.equal(code, 1);
    assert.match(output, message);
  }
});

test("numbers survive a restart, and a blocked device is locked out without one", async () => {
  const folder = mkdtempSync(join(tmpdir(), "selfremote-"));
  const env = { SELFREMOTE_KEY: root.hex, DATA_DIR: folder, PORT: "18089" };
  const [admin, other] = [newKey(), newKey()];
  const path = "/v1/resolve/123456789";
  const ask = async () => (await fetch(`http://127.0.0.1:18089${path}`, {
    headers: lookupHeaders(path, admin, issue(admin)),
  })).status;
  const during = async (work) => {
    const { child, output } = await start(env, /ready/);
    assert.match(output, /ready on port 18089/);
    const ended = new Promise((done) => child.on("exit", done));
    try {
      await work();
    } finally {
      child.kill();
      await ended;
    }
  };
  try {
    await during(async () => {
      assert.equal(await ask(), 401);
      const db = openDatabase(join(folder, "selfremote.db"));
      await db.prepare("INSERT INTO devices VALUES ('123456789','x','x','x','x','x',?)")
        .bind(Date.now()).run();
      db.close();
      assert.equal(await ask(), 200);
    });
    await during(async () => {
      assert.equal(await ask(), 200);
      for (const [list, expected] of [
        [revoke(other), 200], [revoke(other, admin), 401], ["damaged", 401], ["", 200],
      ]) {
        writeFileSync(join(folder, "revoked.txt"), list);
        assert.equal(await ask(), expected, list);
      }
    });
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});
