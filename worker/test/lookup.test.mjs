import assert from "node:assert/strict";
import { createHash, generateKeyPairSync, sign } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { ADMIN_ROOT_HEX } from "../src/admin-root.js";
import { limitKey } from "../src/limit-key.js";
import live, { createWorker } from "../src/index.js";

const CODE = "123456789";
const ENDPOINT = "ab".repeat(32);
const FAR = "9999999999999";

function newKey() {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const hex = publicKey.export({ type: "spki", format: "der" }).subarray(-32).toString("hex");
  return { hex, sign: (text) => sign(null, Buffer.from(text), privateKey).toString("hex") };
}
const issue = (root, device, expires = FAR) =>
  `v1.${device.hex}.${expires}.${root.sign(`selfremote-admin-v1:${device.hex}:${expires}`)}`;
const revoke = (root, ...keys) => {
  const list = keys.map((k) => k.hex).join(",");
  return `v1.5.${list}.${root.sign(`selfremote-revoked-v1:5:${list}`)}`;
};

const root = newKey();
const phone = newKey();
const worker = createWorker(root.hex);

function database(ageMs = 0) {
  const row = {
    device_code: CODE, device_id: "id", device_name: "PC", endpoint_id: ENDPOINT,
    ticket: "openuu://x", updated_at_ms: Date.now() - ageMs,
  };
  return {
    prepare: (sql) => ({
      bind: (value) => ({
        first: async () => (row[/WHERE (\w+) =/.exec(sql)[1]] === value ? row : null),
      }),
    }),
  };
}
// Touching the database without permission is an error, not just a wrong answer.
const sealed = { prepare: () => assert.fail("database was asked without permission") };

function lookup(path, { cert = issue(root, phone), key = phone, time = Date.now(), body = "", signedPath = path, signedBody = body, headers } = {}) {
  const hash = createHash("sha256").update(signedBody).digest("hex");
  return new Request(`https://x.test${path}`, {
    method: body ? "POST" : "GET",
    body: body || undefined,
    headers: headers ?? {
      "X-SelfRemote-Cert": cert,
      "X-SelfRemote-Time": String(time),
      "X-SelfRemote-Sign": key.sign(`selfremote-lookup-v1:${signedPath}:${time}:${hash}`),
    },
  });
}

test("app and lookup service use the same root key", () => {
  const rust = readFileSync(
    new URL("../../crates/selfremote-core/src/admin.rs", import.meta.url), "utf8");
  assert.equal(/ADMIN_ROOT_HEX: &str = "([0-9a-f]{64})"/.exec(rust)[1], ADMIN_ROOT_HEX);
});

test("foreign proxies answer 404 without any outgoing request", async (t) => {
  const outgoing = t.mock.method(globalThis, "fetch", () => assert.fail("fetch"));
  for (const path of ["/v1/latest-release", "/v1/latest-release-stats", "/v1/community",
    "/v1/download/v1/a.exe", "/v1/r2/v1/a.exe", "/v1/assets/a.png", "/v1/issue-report", "/",
    `/v1/resolve/${CODE}/`, `//v1/resolve/${CODE}`]) {
    const res = await live.fetch(new Request(`https://x.test${path}`), {}, {});
    assert.equal(res.status, 404, path);
  }
  assert.equal(outgoing.mock.callCount(), 0);
});

test("admin device finds a device by number, key and list", async () => {
  const env = { DB: database() };
  for (const path of [`/v1/resolve/${CODE}`, `/v1/resolve-endpoint/${ENDPOINT}`]) {
    const res = await worker.fetch(lookup(path), env, {});
    assert.equal(res.status, 200, path);
    const found = await res.json();
    assert.ok(found.found && found.online);
    assert.equal(found.ticket, "openuu://x");
  }
  const body = JSON.stringify({ queries: [
    { id: "a", device_code: CODE }, { id: "b", endpoint_id: ENDPOINT }, { id: "c", device_code: "1" }] });
  const res = await worker.fetch(lookup("/v1/resolve-batch", { body }), env, {});
  assert.deepEqual((await res.json()).items.map((i) => i.online), [true, true, false]);
});

test("everybody else gets the same answer and never reaches the database", async () => {
  const path = `/v1/resolve/${CODE}`;
  const stranger = newKey();
  const cert = issue(root, phone);
  const attempts = {
    "no signature": { headers: {} },
    "original app with password proof": { headers: { "X-SelfRemote-Pin-Proof": "ab".repeat(32) } },
    "own root key": { cert: issue(stranger, stranger), key: stranger },
    "copied certificate": { cert, key: stranger },
    "expired certificate": { cert: issue(root, phone, "1000") },
    "extended certificate": { cert: issue(root, phone, "1000").replace(".1000.", `.${FAR}.`) },
    "old request": { time: Date.now() - 11 * 60 * 1000 },
    "future request": { time: Date.now() + 11 * 60 * 1000 },
    "signature for another number": { signedPath: "/v1/resolve/987654321" },
    "signature for another body": { signedBody: "x" },
    "broken certificate": { cert: "v1..." },
  };
  const answers = new Set();
  for (const [name, options] of Object.entries(attempts)) {
    const res = await worker.fetch(lookup(path, options), { DB: sealed }, {});
    assert.equal(res.status, 401, name);
    answers.add(await res.text());
  }
  const batch = lookup("/v1/resolve-batch", { body: '{"queries":[]}', headers: {} });
  const res = await worker.fetch(batch, { DB: sealed }, {});
  assert.equal(res.status, 401);
  answers.add(await res.text());
  assert.equal(answers.size, 1);
});

test("offline devices are not found", async () => {
  const env = { DB: database(31 * 60 * 1000) };
  assert.equal((await worker.fetch(lookup(`/v1/resolve/${CODE}`), env, {})).status, 401);
});

test("a revoked device is locked out, others are not", async () => {
  const pc = newKey();
  const env = { DB: database(), REVOKED: revoke(root, phone) };
  const path = `/v1/resolve/${CODE}`;
  assert.equal((await worker.fetch(lookup(path), env, {})).status, 401);
  const other = lookup(path, { cert: issue(root, pc), key: pc });
  assert.equal((await worker.fetch(other, env, {})).status, 200);
  // A damaged list locks everybody out instead of silently letting the phone in.
  const damaged = { DB: sealed, REVOKED: revoke(newKey(), phone) };
  assert.equal((await worker.fetch(lookup(path), damaged, {})).status, 401);
});

function register(entry, address = "203.0.113.7") {
  return new Request("https://x.test/v1/register", {
    method: "POST",
    headers: { "CF-Connecting-IP": address },
    body: typeof entry === "string" ? entry : JSON.stringify(entry),
  });
}

test("a device can only register its own address", async () => {
  const own = newKey();
  for (const entry of [
    { pubkey_hex: own.hex, endpoint_id: ENDPOINT },
    { pubkey_hex: own.hex.toUpperCase(), endpoint_id: own.hex.toUpperCase() },
    { pubkey_hex: own.hex },
    { endpoint_id: own.hex },
    [], null, "{", "",
  ]) {
    const res = await worker.fetch(register(entry), { DB: sealed }, {});
    assert.equal(res.status, 400, JSON.stringify(entry));
  }
  const huge = { pubkey_hex: own.hex, endpoint_id: own.hex, ticket: "x".repeat(17 * 1024) };
  assert.equal((await worker.fetch(register(huge), { DB: sealed }, {})).status, 413);
});

test("a genuine registration passes, a flood does not", async () => {
  const pc = newKey();
  const time = Date.now();
  const entry = {
    device_code: CODE, device_id: "id", device_name: "PC", endpoint_id: pc.hex,
    pubkey_hex: pc.hex, ticket: "openuu://x", timestamp_ms: time,
    signature_hex: pc.sign(`openuu-coord-v1:${CODE}:${pc.hex}:openuu://x:${time}`),
  };
  const statement = { bind: () => statement, first: async () => null, run: async () => ({}) };
  const DB = { prepare: () => statement, batch: async () => [] };
  const keys = [];
  const env = (success) => ({ DB, REGISTER_LIMIT: { limit: async ({ key }) => (keys.push(key), { success }) } });
  const res = await worker.fetch(register(entry), env(true), {});
  assert.equal(res.status, 200);
  assert.equal((await res.json()).ok, true);
  assert.equal((await worker.fetch(register(entry), { ...env(false), DB: sealed }, {})).status, 429);
  assert.deepEqual(keys, ["203.0.113.7", "203.0.113.7"]);
});

test("one IPv6 connection counts as one, however it writes its address", () => {
  const same = ["2001:db8:1:2::1", "2001:0db8:0001:0002:aaaa:bbbb:cccc:dddd", "2001:db8:1:2:3::"];
  assert.deepEqual([...new Set(same.map(limitKey))], ["2001:db8:1:2"]);
  assert.equal(limitKey("2001:db8::1"), "2001:db8:0:0");
  assert.equal(limitKey("203.0.113.7"), "203.0.113.7");
  assert.equal(limitKey(null), "unknown");
});

test("old entries are deleted, current ones stay", async () => {
  const calls = [];
  const DB = { prepare: (sql) => ({ bind: (limit) => ({ run: async () => calls.push([sql, limit]) }) }) };
  await worker.scheduled({}, { DB });
  assert.match(calls[0][0], /^DELETE FROM devices WHERE updated_at_ms < \?$/);
  const age = Date.now() - calls[0][1];
  assert.ok(age >= 2 * 24 * 3600 * 1000 && age < 2 * 24 * 3600 * 1000 + 5000);
});
