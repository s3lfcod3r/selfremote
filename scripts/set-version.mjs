#!/usr/bin/env node
// Writes one version number into every place that needs it.
// Usage: node scripts/set-version.mjs 1.2.3
import { existsSync, readFileSync, writeFileSync } from "node:fs";

const version = process.argv[2] ?? "";
if (!/^\d+\.\d+\.\d+$/.test(version)) {
  console.error("Usage: node scripts/set-version.mjs X.Y.Z");
  process.exit(1);
}
const [major, minor, patch] = version.split(".").map(Number);
const code = major * 10000 + minor * 100 + patch;

const PLACES = [
  ["Cargo.toml", /(\[workspace\.package\]\s+version = ")[^"]+/, version],
  ["Cargo.lock", /(name = "selfremote-cli"\s+version = ")[^"]+/, version],
  ["Cargo.lock", /(name = "selfremote-core"\s+version = ")[^"]+/, version],
  ["crates/selfremote-linux/Cargo.toml", /(\[package\][^[]*?version = ")[^"]+/, version],
  ["crates/selfremote-linux/Cargo.lock", /(name = "selfremote-linux"\s+version = ")[^"]+/, version],
  ["crates/selfremote-linux/Cargo.lock", /(name = "selfremote-core"\s+version = ")[^"]+/, version],
  ["crates/selfremote-linux-admin/Cargo.toml", /(\[package\][^[]*?version = ")[^"]+/, version],
  ["crates/selfremote-linux-admin/Cargo.lock", /(name = "selfremote-linux-admin"\s+version = ")[^"]+/, version],
  ["crates/selfremote-linux-admin/Cargo.lock", /(name = "selfremote-core"\s+version = ")[^"]+/, version],
  ["apps/windows/Admin/Admin.csproj", /(<Version>)[^<]+/, version],
  ["apps/windows/Admin/app.manifest", /(assemblyIdentity\s+version=")[^"]+/, `${version}.0`],
  ["apps/windows/Hilfe/Hilfe.csproj", /(<Version>)[^<]+/, version],
  ["apps/android/app/build.gradle.kts", /(versionName = ")[^"]+/, version],
  ["apps/android/app/build.gradle.kts", /(versionCode = )\d+/, String(code)],
  ["scripts/build-macos.sh", /(VERSION=")[^"]+/, version],
  ["container/package.json", /("version": ")[^"]+/, version],
  ["container/package-lock.json", /("name": "selfremote-container",\s+"version": ")[^"]+/g, version],
  ["README.md", /(badge\/version-)[^-]+/, version],
];

for (const [file, pattern, value] of PLACES) {
  if (file.startsWith("apps/android/") && !existsSync(file)) continue; // not in this repository
  const text = readFileSync(file, "utf8");
  if (text.search(pattern) < 0) throw new Error(`No version found in ${file}`);
  writeFileSync(file, text.replace(pattern, (_, before) => before + value));
}
console.log(`Version ${version} (Android ${code})`);
