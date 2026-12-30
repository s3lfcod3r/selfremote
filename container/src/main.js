import { mkdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { createApp } from "./app.js";
import { parseNetworks, PRIVATE_NETWORKS } from "./client-address.js";
import { openDatabase } from "./database.js";

const SHUTDOWN_MS = 5000;

function stop(problem) {
  console.error(problem);
  process.exit(1);
}

/** The signed list is read again when the file changes, without a restart. */
function revocationList(file) {
  let known = { stamp: null, list: "" };
  return () => {
    const info = statSync(file, { throwIfNoEntry: false });
    const stamp = info ? `${info.mtimeMs}:${info.size}` : null;
    if (stamp !== known.stamp) {
      known = { stamp, list: info ? readFileSync(file, "utf8").trim() : "" };
    }
    return known.list;
  };
}

const { SELFREMOTE_KEY = "", DATA_DIR = "/data", PORT = "8080", WEB_PORT = "8081" } = process.env;
const root = SELFREMOTE_KEY.trim().toLowerCase();
if (root && !/^[0-9a-f]{64}$/.test(root)) {
  stop("SELFREMOTE_KEY is wrong. Leave it out or enter your public key: 64 characters, 0-9 and a-f.");
}

/** Networks out of a setting, or the usual ones. */
function networksOf(name) {
  try {
    return parseNetworks(process.env[name] || PRIVATE_NETWORKS);
  } catch (error) {
    return stop(`${name}: ${error.message}. Example: 192.168.1.20,172.16.0.0/12`);
  }
}
const [trusted, networks] = [networksOf("TRUSTED_PROXIES"), networksOf("WEB_NETWORKS")];

let db;
try {
  mkdirSync(DATA_DIR, { recursive: true });
  db = openDatabase(join(DATA_DIR, "selfremote.db"));
} catch (error) {
  stop(`Cannot write to ${DATA_DIR} (${error.message}). The folder has to belong to user ${process.getuid?.() ?? "of this program"}.`);
}

const app = await createApp({
  given: root, db, folder: DATA_DIR, trusted, networks, readRevoked: revocationList(join(DATA_DIR, "revoked.txt")),
}).catch((error) => stop(`Cannot start: ${error.message}`));

for (const [server, port] of [[app.server, PORT], [app.web, WEB_PORT]]) {
  server.on("error", (error) => stop(`Cannot listen on port ${port}: ${error.message}`));
}
app.server.listen(Number(PORT), () => console.log(`SelfRemote ${app.version} is ready on port ${PORT}.`));
app.web.listen(Number(WEB_PORT), () =>
  console.log(`Web interface: https on port ${WEB_PORT}, only from the home network. Certificate ${app.fingerprint}`));
if (!app.isSetUp) console.log("Not set up yet: open the web interface and choose a password.");

for (const signal of ["SIGTERM", "SIGINT"]) {
  process.once(signal, async () => {
    setTimeout(() => process.exit(0), SHUTDOWN_MS).unref();
    await app.close();
    db.close();
    process.exit(0);
  });
}
