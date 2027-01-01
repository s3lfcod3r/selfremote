#!/usr/bin/env node
// Finds texts in the programs for Linux and Mac that are missing in languages/*.tsv. Those would show up in English.
import { globSync, readFileSync } from "node:fs";

const PROGRAMS = {
  "help-linux": "crates/selfremote-linux/src/**/*.rs", "admin-linux": "crates/selfremote-linux-admin/src/**/*.rs",
  "help-mac": "apps/macos/Sources/Hilfe*/**/*.swift", "admin-mac": "apps/macos/Sources/Admin*/**/*.swift",
};
const TEXT = '"((?:[^"\\\\]|\\\\.)*)"';
const CALLS = new RegExp(`\\b(?:pick|fmt|say|fill)\\(\\s*${TEXT}\\s*,\\s*${TEXT}`, "g");
const LINES = new RegExp(`^\\s+\\w+:\\s*${TEXT},\\s*${TEXT};`, "gm");
const plain = (text) => text.replace(/\\\r?\n\s*/g, "").replace(/\\(.)/g, (_, sign) => (sign === "n" ? "\n" : sign));

let missing = 0;
for (const [name, files] of Object.entries(PROGRAMS)) {
  const rows = readFileSync(`languages/${name}.tsv`, "utf8").trimEnd().split("\n").map((row) => row.split("\t").map(plain));
  for (const row of rows) if (row.length !== 12 || row.some((cell) => !cell)) { missing += 1; console.error(`${name}: not complete: ${row[1]}`); }
  const known = new Set(rows.map(([english, german]) => JSON.stringify([german, english])));
  let count = 0;
  for (const file of globSync(files)) {
    const code = readFileSync(file, "utf8");
    for (const [, german, english] of [...code.matchAll(CALLS), ...code.matchAll(LINES)]) {
      count += 1;
      if (!known.has(JSON.stringify([plain(german), plain(english)]))) { missing += 1; console.error(`${file}: ${german}`); }
    }
  }
  if (!count) { missing += 1; console.error(`${name}: no texts found`); }
  console.log(`${name}: ${count} texts`);
}
process.exit(missing ? 1 : 0);
