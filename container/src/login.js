// Login of the owner. The password never comes here: the browser makes two
// values out of it. One is the proof for the login. The other one encrypts the
// root key, and the server only keeps the encrypted result, the vault.
// Who sets a password has to sign with the root key. Only the very first
// visitor from the home network may bring a new key.
import { createHash, randomBytes, scrypt, timingSafeEqual } from "node:crypto";
import { promisify } from "node:util";
import { verify } from "../../worker/src/admin-lookup.js";
import { Refused } from "./access.js";
import { createLimiter } from "./limiter.js";

const derive = promisify(scrypt);
const COST = { N: 32768, r: 8, p: 1, maxmem: 64 * 1024 * 1024 };
const KEY_LEN = 32;
export const LOGIN_MS = 7 * 24 * 60 * 60_000;
const SETUP_MS = 10 * 60_000;
const MAX_SETUPS = 20;
const MINUTE_MS = 60_000;
const VAULT = { salt: 32, iv: 24, data: 96 }; // lengths in hex, see web/js/keys.js

const hashOf = (token) => createHash("sha256").update(token).digest("hex");
const isHex = (value, length) => typeof value === "string" && value.length === length && /^[0-9a-f]+$/.test(value);

/** Only the known parts of a vault, each checked. */
function cleanVault(vault) {
  const parts = Object.entries(VAULT).map(([name, length]) => {
    if (!isHex(vault?.[name], length)) throw new Refused("bad request");
    return [name, vault[name]];
  });
  return Object.fromEntries(parts);
}

/** `root` see root.js. */
export function createLogin({ db, root, store, clock = Date.now }) {
  const perCaller = createLimiter({ limit: 5, periodMs: MINUTE_MS }, clock);
  const together = createLimiter({ limit: 30, periodMs: MINUTE_MS }, clock);
  const setups = new Map(); // random value -> valid until
  // Data of an older version has a password without a vault and is set up again.
  const saved = () => {
    const password = store.setting("password", null);
    return password?.vault ? password : null;
  };

  async function brake(caller) {
    const [one, all] = [await perCaller.limit({ key: caller }), await together.limit({ key: "all" })];
    if (!one.success || !all.success) throw new Refused("too many");
  }
  /** Only wrong tries count, the owner needs the password for several things. */
  function wasRight(caller) {
    perCaller.giveBack(caller);
    together.giveBack("all");
  }
  function open() {
    const token = randomBytes(32).toString("base64url");
    db.run("DELETE FROM logins WHERE expires < ?", clock());
    db.run("INSERT INTO logins VALUES (?, ?)", hashOf(token), clock() + LOGIN_MS);
    return token;
  }
  /** What is stored for a new password. */
  async function entryFor({ proof, vault }) {
    if (!isHex(proof, 64)) throw new Refused("bad request");
    const parts = cleanVault(vault);
    const salt = randomBytes(16);
    const hash = await derive(proof, salt, KEY_LEN, COST);
    return { salt: salt.toString("hex"), hash: hash.toString("hex"), vault: parts };
  }
  function savePassword(entry) {
    store.saveSetting("password", entry);
    db.run("DELETE FROM logins");
    return open();
  }
  async function check(caller, proof) {
    await brake(caller);
    const entry = saved();
    if (!entry || !isHex(proof, 64)) throw new Refused("password");
    const hash = await derive(proof, Buffer.from(entry.salt, "hex"), KEY_LEN, COST);
    if (!timingSafeEqual(hash, Buffer.from(entry.hash, "hex"))) throw new Refused("password");
    wasRight(caller);
    return entry;
  }

  return {
    hasPassword: () => saved() !== null,
    salt: () => saved()?.vault.salt ?? null,
    isOpen: (token) =>
      Boolean(token && db.get("SELECT 1 FROM logins WHERE hash = ? AND expires > ?", hashOf(token), clock())),

    beginSetup() {
      const now = clock();
      for (const [value, until] of setups) if (until < now) setups.delete(value);
      if (setups.size >= MAX_SETUPS) setups.delete(setups.keys().next().value);
      const value = randomBytes(32).toString("hex");
      setups.set(value, now + SETUP_MS);
      return value;
    },
    async setup(caller, { value, sign, key, proof, vault }) {
      await brake(caller);
      const until = setups.get(value) ?? 0;
      setups.delete(value);
      const isFirst = !root.isSet();
      const owner = isFirst ? key : root.key();
      if (until < clock() || !isHex(owner, 64)
        || !(await verify(owner, String(sign), `selfremote-web-setup-v1:${value}`))) throw new Refused("key");
      const entry = await entryFor({ proof, vault });
      root.save(owner); // refuses when somebody else was faster
      wasRight(caller);
      // Whoever brought the key already has it as a file.
      store.saveSetting("backup", !isFirst);
      return savePassword(entry);
    },
    async login(caller, proof) {
      await check(caller, proof);
      return open();
    },
    vault: async (caller, proof) => (await check(caller, proof)).vault,
    async change(caller, { old, proof, vault }) {
      await check(caller, old);
      return savePassword(await entryFor({ proof, vault }));
    },
    logout: (token) => db.run("DELETE FROM logins WHERE hash = ?", hashOf(token ?? "")),
  };
}
