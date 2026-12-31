#!/usr/bin/env node
// Runs the server of this repository on this computer, with throwaway keys and nothing on the disk,
// and waits until a program has registered there.
//   node server-check.mjs core <core-check>
//   node server-check.mjs app <SelfRemote-Hilfe.app>    works on a copy; needs the permission for the screen
import { spawn, execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseNetworks, PRIVATE_NETWORKS } from "../../../container/src/client-address.js";
import { openDatabase } from "../../../container/src/database.js";
import { createService } from "../../../container/src/server.js";
import { root } from "../../../container/test/keys.mjs";

const PATIENCE_MS = 45_000;
const pause = (ms) => new Promise((done) => setTimeout(done, ms));
const [kind, path] = process.argv.slice(2);
if (!["core", "app"].includes(kind) || !path) {
  console.error("server-check.mjs core|app <path>");
  process.exit(2);
}

const db = openDatabase(":memory:");
const service = await createService({ root: root.hex, db, readRevoked: () => "", trusted: parseNetworks(PRIVATE_NETWORKS) });
await new Promise((done) => service.server.listen(0, "127.0.0.1", done));
const address = `http://127.0.0.1:${service.server.address().port}`;
const folder = mkdtempSync(join(tmpdir(), "selfremote-check-"));

let program = path;
let words = [address, root.hex];
if (kind === "app") {
  const copy = join(folder, "SelfRemote-Hilfe.app");
  execFileSync("ditto", [path, copy]);
  const tool = fileURLToPath(new URL("package.mjs", import.meta.url));
  execFileSync(process.execPath, [tool, "block", join(copy, "Contents/Resources/en.lproj/locversion.plist"), ...words]);
  program = join(copy, "Contents/MacOS/SelfRemote-Hilfe");
  words = [];
}

const child = spawn(program, words, { stdio: ["ignore", "inherit", "inherit"] });
let ended = null;
child.on("error", (error) => (ended = error.message));
child.on("exit", (code, signal) => (ended ??= code ?? signal));

let device;
for (const until = Date.now() + PATIENCE_MS; !device && ended === null && Date.now() < until;) {
  await pause(200);
  [device] = db.all("SELECT device_code FROM devices");
}
// The small program ends by itself and says with its code whether everything was right.
for (const until = Date.now() + PATIENCE_MS; kind === "core" && ended === null && Date.now() < until;) await pause(200);

const isGood = device && (kind === "core" ? ended === 0 : ended === null);
if (ended === null) child.kill();
await pause(500);
rmSync(folder, { recursive: true, force: true });
console.log(isGood ? `${kind}: registered at the server` : `${kind}: FAILED, registered: ${Boolean(device)}, ended: ${ended}`);
process.exit(isGood ? 0 : 1);
