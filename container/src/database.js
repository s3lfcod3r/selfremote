// The part of the Cloudflare D1 interface that worker/src uses, on SQLite.
import { DatabaseSync } from "node:sqlite";

export function openDatabase(file) {
  const sqlite = new DatabaseSync(file);
  sqlite.exec("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA busy_timeout = 5000");
  const prepared = new Map();
  const statementFor = (sql) => {
    if (!prepared.has(sql)) prepared.set(sql, sqlite.prepare(sql));
    return prepared.get(sql);
  };
  const statement = (sql, values = []) => ({
    bind: (...next) => statement(sql, next),
    first: async () => statementFor(sql).get(...values) ?? null,
    run: async () => statementFor(sql).run(...values),
  });
  return {
    prepare: (sql) => statement(sql),
    // Direct access for what only the container stores.
    exec: (sql) => sqlite.exec(sql),
    get: (sql, ...values) => statementFor(sql).get(...values) ?? null,
    all: (sql, ...values) => statementFor(sql).all(...values),
    run: (sql, ...values) => statementFor(sql).run(...values),
    async batch(statements) {
      for (const one of statements) await one.run();
    },
    close: () => sqlite.close(),
  };
}
