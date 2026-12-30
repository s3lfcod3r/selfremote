#!/usr/bin/env node
// Fails when the code names a server of the original app or a third-party
// STUN/relay provider. SelfRemote talks to its own Cloudflare service and to
// Cloudflare STUN only. Licence and attribution texts are not scanned.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const FORBIDDEN = [
  /1kb\.ren/i, /iroh\.(link|network)/i, /n0\.computer/i, /onekb\/OpenUU/i,
  /openuu-public-relay/i, /presets::N0\b/, /RelayMode::(Default|Staging)\b/,
  /bilibili\.com/i, /douyucdn/i, /metered\.ca/i, /sipgate/i, /stun\.l\.google/i,
];
// The block list itself and its tests.
const ALLOWED = new Set([
  "crates/selfremote-core/src/foreign.rs",
  "crates/selfremote-core/src/identity_foreign_tests.rs",
  "scripts/check-foreign-servers.mjs",
]);
const SCANNED = /^(apps|container|crates|scripts|tools|worker)\//;
const BINARY = /\.(png|ico|icns|jpg|webp|wasm|dll|so|a|lib|jar|ttf|woff2?|otf|gz|zip)$/i;

const files = execFileSync("git", ["ls-files", "-co", "--exclude-standard"], { encoding: "utf8" })
  .split("\n")
  .filter((f) => SCANNED.test(f) && !BINARY.test(f) && !ALLOWED.has(f) && !/\.md$/i.test(f));

const hits = [];
for (const file of files) {
  readFileSync(file, "utf8").split("\n").forEach((line, i) => {
    if (FORBIDDEN.some((re) => re.test(line))) hits.push(`${file}:${i + 1}: ${line.trim().slice(0, 140)}`);
  });
}
if (hits.length) {
  console.error(`Fremde Server gefunden (${hits.length}):\n${hits.join("\n")}`);
  process.exit(1);
}
console.log(`OK: ${files.length} Dateien ohne fremde Server.`);
