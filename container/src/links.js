// Links that are good for one download. The link itself is only known to the
// person who made it, this server keeps nothing but its hash.
import { createHash, randomBytes } from "node:crypto";

const DAY_MS = 24 * 60 * 60_000;
export const LINK_MS = DAY_MS;
/** So long an old link still says that it is used up. */
const REMEMBER_MS = 14 * DAY_MS;
const MAX_LINKS = 100;
const TOKEN_BYTES = 16;
export const TOKEN = "[A-Za-z0-9_-]{22}";

const hashOf = (token) => createHash("sha256").update(token).digest("hex");

export function createLinks({ db, clock = Date.now }) {
  db.exec(`CREATE TABLE IF NOT EXISTS links (
    id TEXT PRIMARY KEY, created INTEGER NOT NULL, expires INTEGER NOT NULL, used INTEGER NOT NULL DEFAULT 0
  )`);
  const loading = new Map();
  const stateOf = ({ expires, used }) => (used ? "used" : expires <= clock() ? "expired" : "open");

  return {
    create() {
      const now = clock();
      const token = randomBytes(TOKEN_BYTES).toString("base64url");
      db.run("DELETE FROM links WHERE created < ?", now - REMEMBER_MS);
      db.run("INSERT INTO links (id, created, expires) VALUES (?, ?, ?)", hashOf(token), now, now + LINK_MS);
      db.run("DELETE FROM links WHERE id NOT IN (SELECT id FROM links ORDER BY created DESC, rowid DESC LIMIT ?)", MAX_LINKS);
      return token;
    },
    list: () => db.all("SELECT id, created, expires, used FROM links ORDER BY created DESC, rowid DESC LIMIT 10")
      .map((link) => ({ ...link, state: stateOf(link) })),
    remove: (id) => db.run("DELETE FROM links WHERE id = ?", id),
    /** "open", "used", "expired" or null for a link that never existed. */
    state(token) {
      const link = db.get("SELECT expires, used FROM links WHERE id = ?", hashOf(token));
      return link ? stateOf(link) : null;
    },
    /**
     * Starts a download, null when the link is not free. An interrupted one does
     * not use the link up. Phones often ask a second time for the same file; then
     * `stop` ends the first download, so that never two get through.
     */
    begin(token, stop) {
      const id = hashOf(token);
      if (this.state(token) !== "open") return null;
      loading.get(id)?.();
      loading.set(id, stop);
      return (isComplete) => {
        if (isComplete) db.run("UPDATE links SET used = ? WHERE id = ?", clock(), id);
        if (loading.get(id) === stop) loading.delete(id);
      };
    },
  };
}
