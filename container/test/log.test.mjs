// The log a person can save: nothing private may come out.
import assert from "node:assert/strict";
import { test } from "node:test";
import { SessionLog, systemText } from "../web/js/log.js";

const about = { version: "0.6.4", agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/140.0.0.0 Edg/140.0.1.2", language: "de-DE" };
const clock = () => new Date(2026, 11, 31, 17, 2, 15, 300);

test("whatever is handed over, only known words and numbers come out", () => {
  const secrets = ["482719356", "remote.example.net", "192.0.2.17", "C:\\Users\\Erika\\Steuer.pdf", "Online-Banking"];
  const log = new SessionLog(clock);
  for (const secret of secrets) {
    log.note(secret);
    log.note("picture", { fps: secret.replace(/\d/g, "x"), [secret]: 1 });
    log.crash(Object.assign(new Error(secret), { name: secret }), 12);
  }
  const text = log.text({ version: secrets[1], agent: secrets.join(" "), language: secrets[4] });
  for (const secret of secrets) assert.ok(!text.includes(secret), secret);
});

test("the file has the agreed form", () => {
  const log = new SessionLog(clock);
  log.note("picture", { fps: 59.6, width: 1920, height: 1080, rtt: 5 });
  const lines = log.text(about).split("\n");
  assert.deepEqual(lines.slice(0, 4), ["SelfRemote log 1", "program: web 0.6.4", "system: Edge 140 on Windows", "language: de-DE"]);
  assert.match(lines[4], /^saved: 2026-12-31T17:02:15[+-]\d\d:\d\d$/);
  assert.equal(lines[6], "2026-12-31 17:02:15.300 picture fps=60 width=1920 height=1080 rtt=5");
  assert.equal(log.fileName(), "SelfRemote-Protokoll-web-2026-12-31-1702.txt");
  assert.equal(systemText("Mozilla/5.0 (Linux; Android 16; SM-S928B) Chrome/140.0 Mobile"), "Chrome 140 on Android");
});

test("only the last lines are kept", () => {
  const log = new SessionLog(clock);
  for (let i = 0; i < 3000; i++) log.note("asked");
  assert.equal(log.text(about).split("\n").length, 2007);
});
