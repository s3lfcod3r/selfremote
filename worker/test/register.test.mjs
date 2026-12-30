import assert from "node:assert/strict";
import { generateKeyPairSync, sign } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { test } from "node:test";
import { createWorker } from "../src/index.js";
import { deriveDeviceCode } from "../src/register.js";

function newKey() {
  const { privateKey, publicKey } = generateKeyPairSync("ed25519");
  const hex = Buffer.from(publicKey.export({ format: "jwk" }).x, "base64url").toString("hex");
  return { hex, sign: (text) => sign(null, Buffer.from(text), privateKey).toString("hex") };
}

const sqlite = new DatabaseSync(":memory:");
/** The part of the D1 interface that the worker uses, on a real database. */
const DB = {
  prepare(sql) {
    const statement = (values) => ({
      bind: (...next) => statement(next),
      first: async () => sqlite.prepare(sql).get(...values) ?? null,
      run: async () => sqlite.prepare(sql).run(...values),
    });
    return statement([]);
  },
  batch: (statements) => Promise.all(statements.map((s) => s.run())),
};
const worker = createWorker(newKey().hex);

async function register(key, { name = "PC", ticket = "t", time = Date.now(), signer = key, env = {} } = {}) {
  const code = String(await deriveDeviceCode(Buffer.from(key.hex, "hex")));
  const body = JSON.stringify({
    device_code: code, device_id: "id", device_name: name, endpoint_id: key.hex, pubkey_hex: key.hex,
    ticket, timestamp_ms: time, signature_hex: signer.sign(`openuu-coord-v1:${code}:${key.hex}:${ticket}:${time}`),
  });
  const request = new Request("https://x.test/v1/register", { method: "POST", body });
  const response = await worker.fetch(request, { DB, ...env });
  return { status: response.status, code, ...(await response.json()) };
}
const rows = (key) => sqlite.prepare("SELECT * FROM devices WHERE pubkey_hex = ?").all(key.hex);

test("a device gets its own number and keeps it", async () => {
  const pc = newKey();
  const first = await register(pc);
  assert.equal(first.status, 200);
  assert.equal(first.assigned_code, first.code);
  const second = await register(pc, { name: "New name", ticket: "u" });
  assert.equal(second.assigned_code, first.code);
  assert.equal(rows(pc).length, 1);
  assert.equal(rows(pc)[0].device_name, "New name");
  assert.equal(rows(pc)[0].ticket, "u");
});

test("a number in use goes to nobody else", async () => {
  const pc = newKey();
  const code = await deriveDeviceCode(Buffer.from(pc.hex, "hex"));
  const insert = sqlite.prepare("INSERT INTO devices VALUES (?, 'x', 'x', 'x', 'x', 'x', ?)");
  insert.run(String(code), Date.now());
  const next = String(100_000_000n + ((code - 100_000_000n + 1n) % 900_000_000n));
  assert.equal((await register(pc)).assigned_code, next);
});

test("an unchanged entry is not written again and again", async () => {
  const pc = newKey();
  await register(pc);
  const before = rows(pc)[0].updated_at_ms;
  await new Promise((done) => setTimeout(done, 5));
  await register(pc);
  assert.equal(rows(pc)[0].updated_at_ms, before);
});

test("a wrong signature or an old message changes nothing", async () => {
  const pc = newKey();
  assert.equal((await register(pc, { signer: newKey() })).status, 401);
  assert.equal((await register(pc, { time: Date.now() - 11 * 60 * 1000 })).status, 401);
  assert.equal(rows(pc).length, 0);
});

test("the revocation list is handed out with every registration", async () => {
  assert.equal((await register(newKey(), { env: { REVOKED: "v1.list" } })).revoked, "v1.list");
  assert.equal("revoked" in (await register(newKey())), false);
});
