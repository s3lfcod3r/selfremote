// Looks at the program from outside: does it record, and which files does it touch?
import { execFileSync, spawn } from "node:child_process";
import { createWriteStream, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const WATCH_SECONDS = 25;

/** Number of living SCStream objects, or null where the system does not let anybody look. */
export function captureObjects(pid) {
  try {
    const list = execFileSync("sudo", ["-n", "heap", String(pid)], { encoding: "utf8", timeout: 60_000, maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "ignore"] });
    if (!/COUNT\s+BYTES/.test(list)) return null;
    return Number(/^\s*(\d+)\s+\d+\s+[\d.]+\s+SCStream(?:\s|$)/m.exec(list)?.[1] ?? 0);
  } catch {
    return null;
  }
}

/** Notes every file the program opens for writing, for some seconds. Null where that is not possible. */
export function watchFiles(pid, file) {
  return new Promise((done) => {
    const child = spawn("sudo", ["-n", "fs_usage", "-w", "-f", "filesys", "-t", String(WATCH_SECONDS), String(pid)], { stdio: ["ignore", "pipe", "ignore"] });
    const log = child.stdout.pipe(createWriteStream(file));
    child.on("error", () => done(null));
    log.on("finish", () => {
      const lines = readFileSync(file, "utf8").split("\n");
      if (lines.length < 5) return done(null);
      const pathOf = (line) => /\s(\/.*?)\s{2,}/.exec(line)?.[1] ?? "?";
      const pick = (test) => [...new Set(lines.filter(test).map(pathOf))].slice(0, 20);
      done({
        written: pick((line) => /\bopen\w*\s+F=\d+\s+\([R_]W/.test(line) || /\b(mkdir|rename|unlink)\w*\s+\//.test(line)),
        refused: pick((line) => /\b(open|mkdir|rename|unlink)\w*\s+\[\s*\d+\]/.test(line) && /srtest|selfremote-inbox/.test(line)),
      });
    });
  });
}

/** Every log somebody saved in the home folder. */
export function savedLogs() {
  try {
    return execFileSync("find", [homedir(), "-name", "SelfRemote-Protokoll-*"], { encoding: "utf8", timeout: 60_000, stdio: ["ignore", "pipe", "ignore"] })
      .split("\n").filter(Boolean);
  } catch (error) {
    return String(error.stdout ?? "").split("\n").filter(Boolean);
  }
}

/** Files with the word of this test in their name, and every inbox of the core. `except` belongs to the test. */
export function foundFiles(token, except) {
  const places = [homedir(), "/private/tmp", "/private/var/folders", "/private/var/tmp", "/Users/Shared"];
  let list = "";
  try {
    list = execFileSync("find", [...places, "(", "-name", `*${token}*`, "-o", "-name", "selfremote-inbox", ")"],
      { encoding: "utf8", timeout: 120_000, maxBuffer: 1 << 26, stdio: ["ignore", "pipe", "ignore"] });
  } catch (error) {
    list = String(error.stdout ?? ""); // some folders are closed to everybody
  }
  const own = [except, join("/private", except)];
  return [...new Set(list.split("\n").filter((path) => path && !own.some((folder) => path.startsWith(`${folder}/`))))];
}
