// Registration: a device proves that it holds its key and files the addresses
// under which it can be reached. In return it gets its nine-digit number.
import { limitKey } from "./limit-key.js";

const MAX_BODY_LEN = 16 * 1024;
const MAX_TICKET_LEN = 8192;
const MAX_NAME_LEN = 128;
const MAX_CLOCK_SKEW_MS = 10 * 60 * 1000;
// A device reports every 5 minutes. Unchanged entries are written less often.
const HEARTBEAT_WRITE_MIN_INTERVAL_MS = 14 * 60 * 1000;
const STALE_EVICT_MS = 30 * 24 * 3600 * 1000;
const MAX_CODE_ATTEMPTS = 64n;
const FIRST_CODE = 100_000_000n;
const CODE_COUNT = 900_000_000n;
const COLUMNS =
  "device_code, device_id, device_name, endpoint_id, pubkey_hex, ticket, updated_at_ms";
const HEX_64 = /^[0-9a-f]{64}$/;
const HEX_128 = /^[0-9a-f]{128}$/;

let schemaReady = false;

export async function ensureSchema(db) {
  if (schemaReady) return;
  await createSchema(db);
  schemaReady = true;
}

export async function createSchema(db) {
  await db.batch([
    db.prepare(`
      CREATE TABLE IF NOT EXISTS devices (
        device_code TEXT PRIMARY KEY,
        device_id TEXT NOT NULL,
        device_name TEXT NOT NULL,
        endpoint_id TEXT NOT NULL,
        pubkey_hex TEXT NOT NULL,
        ticket TEXT NOT NULL,
        updated_at_ms INTEGER NOT NULL
      )
    `),
    db.prepare("CREATE INDEX IF NOT EXISTS idx_devices_pubkey ON devices(pubkey_hex)"),
    db.prepare("CREATE INDEX IF NOT EXISTS idx_devices_endpoint ON devices(endpoint_id)"),
  ]);
}

const refuse = (status, message) =>
  Response.json({ ok: false, assigned_code: "", message }, { status });

const hexToBytes = (hex) => Uint8Array.from(hex.match(/../g), (h) => parseInt(h, 16));

/** The number a key starts with. The app calculates it the same way (identity.rs). */
export async function deriveDeviceCode(pubkeyBytes) {
  const prefix = new TextEncoder().encode("openuu-device-code-v1:");
  const input = new Uint8Array(prefix.length + pubkeyBytes.length);
  input.set(prefix);
  input.set(pubkeyBytes, prefix.length);
  const digest = await crypto.subtle.digest("SHA-256", input);
  return FIRST_CODE + (new DataView(digest).getBigUint64(0, false) % CODE_COUNT);
}

async function isSigned(pubkeyBytes, signatureHex, message) {
  try {
    const key = await crypto.subtle.importKey(
      "raw", pubkeyBytes, { name: "Ed25519" }, false, ["verify"]
    );
    return await crypto.subtle.verify(
      "Ed25519", key, hexToBytes(signatureHex), new TextEncoder().encode(message)
    );
  } catch {
    return false;
  }
}

/** Reads the request. Returns `{ entry }` or `{ refusal }`. */
async function readEntry(request) {
  if (Number(request.headers.get("Content-Length") ?? 0) > MAX_BODY_LEN) {
    return { refusal: refuse(413, "too large") };
  }
  const body = await request.text();
  if (body.length > MAX_BODY_LEN) return { refusal: refuse(413, "too large") };
  let raw;
  try {
    raw = JSON.parse(body);
  } catch {
    return { refusal: refuse(400, "invalid JSON body") };
  }
  // A device writes only about itself: its address is its public key. Without
  // this rule a stranger could file an entry under the address of another device.
  if (typeof raw?.pubkey_hex !== "string" || raw.endpoint_id !== raw.pubkey_hex
    || !HEX_64.test(raw.pubkey_hex)) {
    return { refusal: refuse(400, "endpoint_id must be the key of the device") };
  }
  const code = typeof raw.device_code === "string" ? raw.device_code.replace(/[\s-]/g, "") : "";
  if (!/^\d{9}$/.test(code)) return { refusal: refuse(400, "device_code must be 9 digits") };
  if (typeof raw.ticket !== "string" || !raw.ticket || raw.ticket.length > MAX_TICKET_LEN) {
    return { refusal: refuse(400, "invalid ticket length") };
  }
  if (typeof raw.signature_hex !== "string" || !HEX_128.test(raw.signature_hex)) {
    return { refusal: refuse(400, "signature must be 64 bytes") };
  }
  return {
    entry: {
      code,
      key: raw.pubkey_hex,
      ticket: raw.ticket,
      time: Number(raw.timestamp_ms ?? 0),
      signature: raw.signature_hex,
      deviceId: String(raw.device_id ?? "").slice(0, MAX_NAME_LEN),
      deviceName: String(raw.device_name ?? "").slice(0, MAX_NAME_LEN),
    },
  };
}

/** The row this key owns already, or the first number that is still free. */
async function findPlace(db, key, now) {
  const owned = await db
    .prepare(`SELECT ${COLUMNS} FROM devices WHERE pubkey_hex = ? LIMIT 1`)
    .bind(key)
    .first();
  if (owned) return { code: String(owned.device_code), own: owned };

  const first = await deriveDeviceCode(hexToBytes(key));
  for (let offset = 0n; offset < MAX_CODE_ATTEMPTS; offset++) {
    const code = String(FIRST_CODE + ((first - FIRST_CODE + offset) % CODE_COUNT));
    const taken = await db
      .prepare("SELECT updated_at_ms FROM devices WHERE device_code = ?")
      .bind(code)
      .first();
    if (!taken || now - Number(taken.updated_at_ms) > STALE_EVICT_MS) return { code, own: null };
  }
  return null;
}

async function save(db, code, own, entry, now) {
  if (!own) {
    await db
      .prepare(`
        INSERT INTO devices (${COLUMNS}) VALUES (?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(device_code) DO UPDATE SET
          device_id = excluded.device_id,
          device_name = excluded.device_name,
          endpoint_id = excluded.endpoint_id,
          pubkey_hex = excluded.pubkey_hex,
          ticket = excluded.ticket,
          updated_at_ms = excluded.updated_at_ms
      `)
      .bind(code, entry.deviceId, entry.deviceName, entry.key, entry.key, entry.ticket, now)
      .run();
    return;
  }
  const unchanged = own.endpoint_id === entry.key && own.device_id === entry.deviceId
    && own.device_name === entry.deviceName && own.ticket === entry.ticket;
  const age = now - Number(own.updated_at_ms ?? 0);
  if (unchanged && age >= 0 && age < HEARTBEAT_WRITE_MIN_INTERVAL_MS) return;
  await db
    .prepare(`
      UPDATE devices
      SET device_id = ?, device_name = ?, ticket = ?, updated_at_ms = ?
      WHERE device_code = ?
    `)
    .bind(entry.deviceId, entry.deviceName, entry.ticket, now, code)
    .run();
}

export async function handleRegister(request, env) {
  const key = limitKey(request.headers.get("CF-Connecting-IP"));
  const allowed = await env.REGISTER_LIMIT?.limit({ key });
  if (allowed && !allowed.success) return refuse(429, "too many requests");

  const { entry, refusal } = await readEntry(request);
  if (refusal) return refusal;
  const now = Date.now();
  if (!(Math.abs(now - entry.time) <= MAX_CLOCK_SKEW_MS)) {
    return refuse(401, "timestamp out of 10-minute window");
  }
  const message = `openuu-coord-v1:${entry.code}:${entry.key}:${entry.ticket}:${entry.time}`;
  if (!(await isSigned(hexToBytes(entry.key), entry.signature, message))) {
    return refuse(401, "signature verification failed");
  }

  await ensureSchema(env.DB);
  const place = await findPlace(env.DB, entry.key, now);
  if (!place) return refuse(409, "no free number");
  await save(env.DB, place.code, place.own, entry, now);
  // Every device that registers gets the signed revocation list.
  return Response.json({
    ok: true,
    assigned_code: place.code,
    message: "registered",
    ...(env.REVOKED && { revoked: env.REVOKED }),
  });
}
