// Which admin devices exist and which of them are blocked. A block on this
// server works at once. The list signed with the root key also reaches the
// computers themselves, and only such a list can lift a block again.
import { renameSync, writeFileSync } from "node:fs";
import { certifiedDevice, verify } from "../../worker/src/admin-lookup.js";

const HEX_64 = /^[0-9a-f]{64}$/;
const MAX_BROWSER_MS = 31 * 24 * 60 * 60_000;
const MAX_LIST_LEN = 32 * 1024;

export class Refused extends Error {}

/** Signed list as `{ issued, keys }`, or null when it is not genuine. */
export async function readList(root, raw) {
  const [version, issued, keys, sign, ...rest] = String(raw).trim().split(".");
  if (version !== "v1" || rest.length || !/^\d{1,16}$/.test(issued ?? "")) return null;
  const named = (keys ?? "").split(",").filter(Boolean);
  if (!named.every((key) => HEX_64.test(key))) return null;
  const genuine = await verify(root, sign ?? "", `selfremote-revoked-v1:${issued}:${keys}`);
  return genuine ? { issued: Number(issued), keys: named } : null;
}

/** `root` see root.js, `list` reads and writes the text of the signed list. */
export function createAccess({ db, root, store, list, clock = Date.now }) {
  const listeners = [];
  const tell = (key) => listeners.forEach((listener) => listener(key));
  const row = (key) => db.get("SELECT * FROM admins WHERE key = ?", key);
  const browserControl = () => store.setting("browserControl", false);

  return {
    onBlocked: (listener) => listeners.push(listener),
    browserControl,

    /** A device has proven its certificate. */
    onAdmin(key, expires) {
      db.run(`INSERT INTO admins (key, expires, seen) VALUES (?, ?, ?)
        ON CONFLICT(key) DO UPDATE SET expires = MAX(expires, excluded.expires), seen = excluded.seen`,
      key, expires, clock());
    },
    onPassed: (bytes) => store.countPassed(bytes),
    isBlocked(key) {
      const known = row(key);
      return Boolean(known && (known.blocked || (known.browser && !browserControl())));
    },

    async addBrowser(cert, name) {
      const now = clock();
      const device = await certifiedDevice(root.key(), list.read(), cert, now);
      if (!device || device.expires > now + MAX_BROWSER_MS || row(device.key)?.blocked) {
        throw new Refused("certificate");
      }
      db.run(`INSERT INTO admins (key, name, browser, expires, seen) VALUES (?, ?, 1, ?, ?)
        ON CONFLICT(key) DO UPDATE SET name = excluded.name, browser = 1, expires = excluded.expires`,
      device.key, name, device.expires, now);
      return device;
    },

    /** A browser got a new key, its old one is never used again. */
    replaced(key) {
      db.run("UPDATE admins SET blocked = ?, expires = 0 WHERE key = ? AND browser = 1", clock(), key);
      tell(key);
    },

    setBrowserControl(on) {
      store.saveSetting("browserControl", on);
      if (!on) db.all("SELECT key FROM admins WHERE browser = 1").forEach(({ key }) => tell(key));
    },

    block(key) {
      const { changes } = db.run("UPDATE admins SET blocked = ? WHERE key = ? AND blocked = 0", clock(), key);
      if (!changes) throw new Refused("unknown");
      tell(key);
    },

    /** Takes over a newer signed list. Afterwards exactly its devices are blocked. */
    async applyList(raw) {
      if (typeof raw !== "string" || raw.length > MAX_LIST_LEN) throw new Refused("list");
      const [next, current] = [await readList(root.key(), raw), await readList(root.key(), list.read())];
      if (!next || next.issued <= (current?.issued ?? 0)) throw new Refused("list");
      list.write(raw.trim());
      this.followList(next.keys);
    },
    /** Shows devices of the signed list that never came here. */
    blockListed(keys) {
      for (const key of keys) {
        db.run(`INSERT INTO admins (key, blocked) VALUES (?, ?)
          ON CONFLICT(key) DO UPDATE SET blocked = MAX(blocked, 1)`, key, clock());
        tell(key);
      }
    },
    followList(keys) {
      const listed = new Set(keys);
      // The replaced key of a browser stays blocked, see replaced().
      for (const { key } of db.all("SELECT key FROM admins WHERE blocked > 0 AND NOT (browser = 1 AND expires = 0)")) {
        if (!listed.has(key)) db.run("UPDATE admins SET blocked = 0 WHERE key = ?", key);
      }
      this.blockListed(listed);
    },

    async devices() {
      const signed = new Set((await readList(root.key(), list.read()))?.keys);
      const now = clock();
      return db.all(`SELECT a.*, d.device_name FROM admins a
        LEFT JOIN devices d ON d.endpoint_id = a.key ORDER BY a.seen DESC`)
        // An expired device has to be unlocked again anyway, it is of no interest any more.
        .filter((a) => signed.has(a.key) || a.expires > now)
        .map((a) => ({
          key: a.key, name: a.name || a.device_name || "", browser: Boolean(a.browser),
          expires: a.expires, seen: a.seen, everywhere: signed.has(a.key),
          blocked: Boolean(a.blocked) || signed.has(a.key),
        }));
    },
  };
}

/** The signed list in a file. A finished file replaces the old one in one step. */
export function listFile(path, read) {
  return {
    read,
    write(text) {
      writeFileSync(`${path}.new`, `${text}\n`, { mode: 0o600 });
      renameSync(`${path}.new`, path);
    },
  };
}
