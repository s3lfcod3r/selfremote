// The container server of this repository on this computer, with throwaway keys.
import { execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { createApp } from "../../../../container/src/app.js";
import { parseNetworks, PRIVATE_NETWORKS } from "../../../../container/src/client-address.js";
import { openDatabase } from "../../../../container/src/database.js";
import { issue, newKey, root } from "../../../../container/test/keys.mjs";

const HOUR_MS = 60 * 60_000;

export async function startServer(folder) {
  mkdirSync(folder, { recursive: true });
  // Made here because not every openssl knows the words the server uses.
  execFileSync("openssl", ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=localhost",
    "-keyout", join(folder, "web.key"), "-out", join(folder, "web.crt")], { stdio: "ignore" });
  const db = openDatabase(":memory:");
  const networks = parseNetworks(PRIVATE_NETWORKS);
  const app = await createApp({ given: root.hex, db, folder, trusted: networks, networks, readRevoked: () => "" });
  for (const server of [app.server, app.web]) await new Promise((done) => server.listen(0, "127.0.0.1", done));

  const key = newKey();
  const expires = Date.now() + HOUR_MS;
  return {
    address: `http://127.0.0.1:${app.server.address().port}`,
    web: `https://127.0.0.1:${app.web.address().port}/`,
    root: root.hex,
    entry: {
      seed: root.seed, password: randomBytes(16).toString("hex"),
      device: { secret: key.seed, key: key.hex, expires, cert: issue(key, root, expires) },
    },
    numbers: () => db.all("SELECT device_code FROM devices").map((row) => String(row.device_code).replace(/\D/g, "")),
  };
}
