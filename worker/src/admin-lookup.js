// SelfRemote: device lookup for admin devices only. A request needs a
// certificate signed by the admin root key plus a fresh signature of the
// certified device over exactly this path and body. Everybody else gets one
// and the same answer, whether or not the device exists.

const MAX_CLOCK_SKEW_MS = 10 * 60 * 1000;
const ONLINE_TTL_MS = 30 * 60 * 1000; // covers missed heartbeats
const MAX_BATCH_ITEMS = 32;
const MAX_BODY_LEN = 32 * 1024;
const MAX_CERT_LEN = 256;
const COLUMNS =
  "device_code, device_id, device_name, endpoint_id, ticket, updated_at_ms";
const HEX_64 = /^[0-9a-f]{64}$/;
const HEX_128 = /^[0-9a-f]{128}$/;

const encode = (text) => new TextEncoder().encode(text);
export const toHex = (buf) =>
  Array.from(new Uint8Array(buf), (b) => b.toString(16).padStart(2, "0")).join("");
export const fromHex = (hex) => Uint8Array.from(hex.match(/../g), (h) => parseInt(h, 16));

const json = (body, status = 200) =>
  Response.json(body, { status, headers: { "cache-control": "no-store" } });
export const denied = () =>
  json({ found: false, online: false, error: "denied", message: "denied" }, 401);

/** `message` is text or bytes. */
export async function verify(keyHex, sigHex, message) {
  if (!HEX_64.test(keyHex) || !HEX_128.test(sigHex)) return false;
  try {
    const key = await crypto.subtle.importKey(
      "raw", fromHex(keyHex), { name: "Ed25519" }, false, ["verify"]
    );
    const bytes = typeof message === "string" ? encode(message) : message;
    return await crypto.subtle.verify("Ed25519", key, fromHex(sigHex), bytes);
  } catch {
    return false;
  }
}

function splitV1(raw) {
  const parts = String(raw ?? "").trim().split(".");
  return parts.length === 4 && parts[0] === "v1" ? parts.slice(1) : null;
}

/** Keys of the signed revocation list, or null when a set list is not genuine. */
async function revokedKeys(root, raw) {
  if (!raw) return [];
  const parts = splitV1(raw);
  if (!parts) return null;
  const [issued, keys, sig] = parts;
  const ok = await verify(root, sig, `selfremote-revoked-v1:${issued}:${keys}`);
  return ok ? keys.split(",").filter(Boolean) : null;
}

/**
 * Device named by a genuine, current and not revoked certificate, else null.
 * The caller still has to make the device prove that it holds this key.
 */
export async function certifiedDevice(root, revokedRaw, cert, now) {
  const parts = cert && cert.length <= MAX_CERT_LEN ? splitV1(cert) : null;
  if (!parts) return null;
  const [key, expires, certSig] = parts;
  if (!/^\d{1,20}$/.test(expires) || Number(expires) <= now) return null;
  if (!(await verify(root, certSig, `selfremote-admin-v1:${key}:${expires}`))) return null;
  const revoked = await revokedKeys(root, revokedRaw);
  return revoked && !revoked.includes(key) ? { key, expires: Number(expires) } : null;
}

export async function isAdminRequest(root, revokedRaw, request, path, body, now) {
  const time = request.headers.get("X-SelfRemote-Time") ?? "";
  const sign = request.headers.get("X-SelfRemote-Sign") ?? "";
  if (!/^\d{1,16}$/.test(time)) return false;
  if (Math.abs(now - Number(time)) > MAX_CLOCK_SKEW_MS) return false;

  const cert = request.headers.get("X-SelfRemote-Cert") ?? "";
  const device = await certifiedDevice(root, revokedRaw, cert, now);
  if (!device) return false;
  const bodyHash = toHex(await crypto.subtle.digest("SHA-256", encode(body)));
  return verify(device.key, sign, `selfremote-lookup-v1:${path}:${time}:${bodyHash}`);
}

async function findDevice(db, { code, endpoint }, now) {
  const column = endpoint ? "endpoint_id" : "device_code";
  const value = String(endpoint || code || "").toLowerCase();
  if (!(endpoint ? HEX_64 : /^\d{9}$/).test(value)) return null;
  const row = await db
    .prepare(`SELECT ${COLUMNS} FROM devices WHERE ${column} = ? LIMIT 1`)
    .bind(value)
    .first();
  return row && now - Number(row.updated_at_ms) <= ONLINE_TTL_MS ? row : null;
}

async function lookupOne(db, target, now) {
  const row = await findDevice(db, target, now);
  return row ? json({ ...row, found: true, online: true }) : denied();
}

async function lookupBatch(db, body, now) {
  let queries;
  try {
    queries = JSON.parse(body)?.queries;
  } catch {
    return json({ items: [] }, 400);
  }
  if (!Array.isArray(queries)) return json({ items: [] }, 400);
  const items = await Promise.all(
    queries.slice(0, MAX_BATCH_ITEMS).map(async (q) => {
      const row = await findDevice(db, { code: q?.device_code, endpoint: q?.endpoint_id }, now);
      return {
        id: String(q?.id ?? ""),
        found: Boolean(row),
        online: Boolean(row),
        device_name: row?.device_name ?? "",
        device_id: row?.device_id ?? "",
      };
    })
  );
  return json({ items });
}

export async function handleLookup(root, request, env) {
  const { pathname } = new URL(request.url);
  const body = request.method === "POST" ? await request.text() : "";
  const now = Date.now();
  if (body.length > MAX_BODY_LEN) return denied();
  if (!(await isAdminRequest(root, env.REVOKED, request, pathname, body, now))) return denied();

  if (pathname === "/v1/resolve-batch") return lookupBatch(env.DB, body, now);
  const [, , kind, value] = pathname.split("/");
  return kind === "resolve-endpoint"
    ? lookupOne(env.DB, { endpoint: value }, now)
    : lookupOne(env.DB, { code: value }, now);
}
