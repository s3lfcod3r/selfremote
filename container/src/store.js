// What only the container remembers: settings, admin devices, own computers,
// finished sessions and the amount of data that was passed on.
const DAY_MS = 24 * 60 * 60_000;
const KEEP_HELPS = 50;
const KEEP_TRAFFIC_DAYS = 400;

const TABLES = `
  CREATE TABLE IF NOT EXISTS settings (name TEXT PRIMARY KEY, value TEXT NOT NULL);
  CREATE TABLE IF NOT EXISTS logins (hash TEXT PRIMARY KEY, expires INTEGER NOT NULL);
  CREATE TABLE IF NOT EXISTS admins (
    key TEXT PRIMARY KEY,
    name TEXT NOT NULL DEFAULT '',
    browser INTEGER NOT NULL DEFAULT 0,
    expires INTEGER NOT NULL DEFAULT 0,
    seen INTEGER NOT NULL DEFAULT 0,
    blocked INTEGER NOT NULL DEFAULT 0
  );
  CREATE TABLE IF NOT EXISTS computers (
    code TEXT PRIMARY KEY, name TEXT NOT NULL, endpoint TEXT NOT NULL DEFAULT ''
  );
  CREATE TABLE IF NOT EXISTS helps (
    id TEXT PRIMARY KEY, admin TEXT NOT NULL, code TEXT NOT NULL, name TEXT NOT NULL,
    direct INTEGER NOT NULL, started INTEGER NOT NULL, seen INTEGER NOT NULL, over INTEGER NOT NULL
  );
  CREATE TABLE IF NOT EXISTS traffic (day TEXT PRIMARY KEY, bytes INTEGER NOT NULL);
`;

/** Day in the time zone of the container, like 2026-12-30. */
export const dayName = (date) =>
  [date.getFullYear(), date.getMonth() + 1, date.getDate()]
    .map((part) => String(part).padStart(2, "0")).join("-");

export function createStore(db, clock = Date.now) {
  db.exec(TABLES);
  let passed = 0;

  return {
    setting(name, fallback) {
      const row = db.get("SELECT value FROM settings WHERE name = ?", name);
      return row ? JSON.parse(row.value) : fallback;
    },
    saveSetting(name, value) {
      db.run("INSERT INTO settings VALUES (?, ?) ON CONFLICT(name) DO UPDATE SET value = excluded.value",
        name, JSON.stringify(value));
    },

    computers: () => db.all("SELECT code, name, endpoint FROM computers ORDER BY name COLLATE NOCASE"),
    saveComputer(code, name) {
      const known = db.get("SELECT endpoint_id FROM devices WHERE device_code = ?", code);
      // Remembers the computer behind the number, so that nobody can take its place.
      db.run(`INSERT INTO computers VALUES (?, ?, ?)
        ON CONFLICT(code) DO UPDATE SET name = excluded.name, endpoint = excluded.endpoint`,
      code, name, known?.endpoint_id ?? "");
    },
    pinComputer: (code, endpoint) =>
      db.run("UPDATE computers SET endpoint = ? WHERE code = ? AND endpoint = ''", endpoint, code),
    removeComputer: (code) => db.run("DELETE FROM computers WHERE code = ?", code),
    device: (column, value) =>
      db.get(`SELECT device_code, device_name, endpoint_id, updated_at_ms FROM devices
        WHERE ${column === "endpoint" ? "endpoint_id" : "device_code"} = ?`, value),

    /** Called at the start, every half minute and at the end of a browser session. */
    saveHelp({ id, admin, code, name, direct, over }) {
      const now = clock();
      db.run(`INSERT INTO helps VALUES (?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(id) DO UPDATE SET direct = excluded.direct, seen = excluded.seen, over = excluded.over
        WHERE admin = excluded.admin AND over = 0`,
      id, admin, code, name, Number(direct), now, now, Number(over));
      db.run("DELETE FROM helps WHERE id NOT IN (SELECT id FROM helps ORDER BY started DESC LIMIT ?)", KEEP_HELPS);
    },
    helps: () => db.all("SELECT * FROM helps ORDER BY started DESC"),

    countPassed: (bytes) => (passed += bytes),
    flushTraffic() {
      if (!passed) return;
      db.run("INSERT INTO traffic VALUES (?, ?) ON CONFLICT(day) DO UPDATE SET bytes = bytes + excluded.bytes",
        dayName(new Date(clock())), passed);
      passed = 0;
      db.run("DELETE FROM traffic WHERE day < ?", dayName(new Date(clock() - KEEP_TRAFFIC_DAYS * DAY_MS)));
    },
    traffic() {
      this.flushTraffic();
      const today = dayName(new Date(clock()));
      const sum = (like) =>
        db.get("SELECT COALESCE(SUM(bytes), 0) AS bytes FROM traffic WHERE day LIKE ?", like).bytes;
      return { today: sum(today), month: sum(`${today.slice(0, 7)}-%`) };
    },
  };
}
