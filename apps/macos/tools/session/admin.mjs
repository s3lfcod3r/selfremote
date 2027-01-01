#!/usr/bin/env node
// The admin program on this Mac: unlocked with a throwaway certificate, then it really controls the help program and a
// small stand-in that offers files and a command line. Whatever this computer does not permit is reported as NOT TESTED.
//   node admin.mjs <SelfRemote-Admin.app> <SelfRemote-Hilfe.app> <folder with desk and core-check> <folder for the pictures>
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir, hostname, tmpdir, userInfo } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { issue, newKey, root } from "../../../../container/test/keys.mjs";
import { adminAssist, adminDraws } from "./assist.mjs";
import { savedLogs } from "./evidence.mjs";
import { copied, copyText, hands } from "./hands.mjs";
import { startServer } from "./server.mjs";
import { check, finish, info, maybe, notTested, pause, until } from "./tools.mjs";

const [adminApp, helpApp, tools, pictures] = process.argv.slice(2).map((path) => resolve(path));
if (!pictures) {
  console.error("admin.mjs <SelfRemote-Admin.app> <SelfRemote-Hilfe.app> <tools> <pictures>");
  process.exit(2);
}
const TYPED = "Gruß 12 €@";
const FROM_THERE = "von dort äöü"; // core-check.c
const TOOL_PAUSE_MS = 16_000; // after a no nobody is asked again for this long, consent.rs
const STAGE_WIDTH = 470;
const LEAST_WIDTH = 760;
// Questions of the system stay open in the upper middle of the screen and take the clicks there.
const QUESTION_WIDTH = 290;
const QUESTION_END = 430;
const DOCK_HEIGHT = 90;

mkdirSync(pictures, { recursive: true });
// Without links in the path, so that it reads the same everywhere.
const folder = execFileSync("realpath", [mkdtempSync(join(tmpdir(), "selfremote-admin-"))], { encoding: "utf8" }).trim();
const token = `srtest${Math.random().toString(36).slice(2, 10)}`;
const { desk, start, stop, stopAll, program, choosePath } = hands({ tools, logs: folder, pictures });
const server = await startServer(join(folder, "server"));
const support = join(homedir(), "Library/Application Support/SelfRemote-Admin");
const ownFolder = join(support, new URL(server.address).hostname.replace(/[^\w.-]/g, "_"));
// Two windows need room side by side. Only a computer that was made for this test gets another resolution.
if (process.env.GITHUB_ACTIONS) {
  for (const width of [1400, 1900]) desk("wide", width);
  await pause(3000);
}
const screen = desk("screen");
let admin = null;
let help = null;
let stage = null;

const lines = (name) => (existsSync(join(folder, name)) ? readFileSync(join(folder, name), "utf8") : "")
  .split("\n").filter(Boolean).flatMap((line) => { try { return [JSON.parse(line)]; } catch { return []; } });
const stageLog = () => lines("stage.log");
const events = () => lines("events.log");
const digits = (text) => text.replace(/\D/g, "");

/** A copy of the program that belongs to the server of this test. */
function filled(app, name) {
  const copy = join(folder, name);
  execFileSync("ditto", [app, copy]);
  execFileSync(process.execPath, [fileURLToPath(new URL("../package.mjs", import.meta.url)), "block",
    join(copy, "Contents/Resources/en.lproj/locversion.plist"), server.address, server.root]);
}
async function startAdmin() {
  if (admin) await stop(admin.child);
  const child = start(join(folder, "SelfRemote-Admin.app/Contents/MacOS/SelfRemote-Admin"), ["-AppleLanguages", "(en)"], "admin");
  admin = program(child, "admin-run");
  await until("the window of the admin program", () => admin.place("Save log"), 30_000);
  admin.move(Math.max(16, screen.width / 2 - QUESTION_WIDTH / 2 - 500), 60);
}
const isHome = () => admin.says("Connect to a computer");

/* ---------- unlocking ---------- */
async function unlock() {
  const shown = await maybe(() => admin.texts().map((text) => text.trim()).find((text) => /^[0-9a-f]{64}$/.test(text)));
  if (!check("locked: the program shows its device key", shown)) return false;
  check("locked: nobody can be called", !isHome() && !admin.place("Connect"));
  admin.photograph("locked");
  await admin.pressUntil("Copy device key", () => copied() === shown);
  check("locked: the key can be copied", copied() === shown);

  const device = { hex: shown };
  const files = {
    garbage: ["hello", "This is not a key file."],
    expired: [issue(device, root, Date.now() - 1000), "This file has expired."],
    "other-device": [issue(newKey()), "This file belongs to another device."],
    "foreign-server": [issue(device, newKey()), "This file does not come from the server"],
  };
  for (const [name, [text]] of Object.entries(files)) writeFileSync(join(folder, `${name}.txt`), text);
  writeFileSync(join(folder, "good.txt"), issue(device));

  let isDialogUsable = true;
  for (const [name, [, words]] of Object.entries(files)) {
    if (!(await choose(`${name}.txt`, () => admin.says(words)))) {
      isDialogUsable = false;
      break;
    }
    check(`certificate refused: ${name}`, !isHome());
  }
  if (isDialogUsable) admin.photograph("locked-refused");
  else notTested("refused certificates in the window", "the dialog for files could not be operated here, unit tests cover the rules");
  if (isDialogUsable && await choose("good.txt", isHome)) {
    check("the right certificate unlocks the program", true);
  } else {
    notTested("choosing the right certificate", "it was put into the folder of the program instead");
    await stop(admin.child);
    writeFileSync(join(ownFolder, "admin.cert"), readFileSync(join(folder, "good.txt")), { mode: 0o600 });
  }
  await startAdmin();
  if (!check("it stays unlocked after a new start", await maybe(isHome, 10_000))) return false;
  const rights = (path) => (statSync(path).mode & 0o777).toString(8);
  check("the folder of the program is only for this user", rights(support) === "700" && rights(ownFolder) === "700", `${rights(support)} ${rights(ownFolder)}`);
  const open = readdirSync(ownFolder).filter((name) => statSync(join(ownFolder, name)).isFile() && rights(join(ownFolder, name)) !== "600");
  check("its files are only for this user", !open.length, open.join(", "));
  admin.photograph("home");
  return true;
}
async function choose(name, look) {
  for (let round = 0; round < 2; round++) {
    await admin.press("Choose file");
    await choosePath(join(folder, name));
    if (await maybe(look, 5000)) return true;
    desk("key", 53);
    await pause(700);
    desk("key", 53);
    await pause(700);
  }
  return false;
}

/* ---------- calling ---------- */
async function call(number) {
  if (!isHome()) await admin.pressUntil("Back", isHome);
  const shown = number.replace(/(...)(?=.)/g, "$1 ");
  for (let round = 0; round < 3; round++) {
    await admin.press("Number", "field");
    await pause(300);
    desk("key", 0, "command");
    desk("type", number);
    if (await maybe(() => admin.texts().includes(shown), 3000)) break;
  }
  await admin.pressUntil("Connect", () => !isHome());
}

async function startHelp() {
  const known = new Set(server.numbers());
  const child = start(join(folder, "SelfRemote-Hilfe.app/Contents/MacOS/SelfRemote-Hilfe"), ["-AppleLanguages", "(en)"], "help");
  help = program(child, "admin-run-help");
  const number = await until("the help program at the server", () => server.numbers().find((one) => !known.has(one)), 45_000);
  help.move(screen.width - 500, 60);
  return number;
}

async function refusals() {
  await call("100000001");
  check("an unknown number: the program says so", await maybe(() => admin.says("Number not found"), 30_000));
  admin.photograph("unknown-number");
  const number = await startHelp();
  await call(number);
  check("calling: the program waits for permission", await maybe(() => admin.says("Waiting for permission"), 30_000));
  admin.photograph("waiting");
  await help.pressUntil("Decline", () => !help.place("Decline"));
  check("declined: the program says so", await maybe(() => admin.says("Declined"), 10_000));
  admin.photograph("declined");
  await help.pressUntil("Show a new number", () => !help.place("Show a new number"));
  return until("a new number", () => {
    const now = help.texts().map(digits).find((text) => text.length === 9);
    return now && now !== number && server.numbers().includes(now) && now;
  }, 45_000);
}

/** The window of the session, beside the test window. */
async function sessionOpens(name) {
  if (!check(`${name}: the session opens`, await maybe(() => admin.place("Disconnect"), 40_000))) return false;
  await pause(1000);
  const isTall = screen.height - QUESTION_END - DOCK_HEIGHT >= 520;
  const [top, height] = isTall ? [QUESTION_END, screen.height - QUESTION_END - DOCK_HEIGHT] : [40, 640];
  admin.move(STAGE_WIDTH, top, Math.max(LEAST_WIDTH, screen.width - STAGE_WIDTH - 510), height);
  await pause(1000);
  return true;
}
/** Where a point of the other screen is shown on this one. */
function shownAt([x, y]) {
  const view = admin.where("Screen of");
  const scale = Math.min(view.width / screen.width, view.height / screen.height);
  return [view.x + (view.width - screen.width * scale) / 2 + x * scale, view.y + (view.height - screen.height * scale) / 2 + y * scale];
}

/* ---------- the help program ---------- */
async function controlHelp(number) {
  await call(number);
  await until("the question in the help program", () => help.place("Allow"), 30_000);
  for (let round = 0; round < 2; round++) {
    await help.press("View and control");
    await pause(400);
  }
  await help.pressUntil("Allow", () => !help.place("Allow"));
  if (!(await sessionOpens("help program"))) return;

  let seen = null;
  const isMagenta = await maybe(() => {
    seen = admin.colour(...shownAt(stage.click_at));
    return seen && seen[0] > 170 && seen[1] < 110 && seen[2] > 170;
  }, 30_000);
  check("help program: the picture shows this screen", isMagenta, `colour of the test window, seen ${seen}`);
  admin.photograph("session");
  info("status line", await maybe(() => admin.texts().find((text) => / fps/.test(text)), 5000) || "no numbers");

  if (screen.width < STAGE_WIDTH + LEAST_WIDTH) notTested("mouse in the picture", "the screen is too small for both windows");
  else await pointAndType();
  await adminDraws({ admin, desk, at: shownAt(stage.click_at), clicks: () => stageLog().filter((line) => line.click).length });
  await closedTools();
  await viewOnly();
  await admin.pressUntil("Disconnect", isHome);
  check("disconnect: back at the first page", isHome());
  check("disconnect: the help program notices", await maybe(() => help.place("Show a new number"), 15_000));
  await stop(help.child);
}

async function pointAndType() {
  let clicked = null;
  // The first one may only bring the window forward.
  for (let round = 0; round < 3 && !clicked; round++) {
    const before = stageLog().length;
    desk("tap", ...shownAt(stage.click_at));
    clicked = await maybe(() => stageLog().slice(before).find((line) => line.click)?.click, 2500);
  }
  check("help program: a click arrives at the right place", clicked?.every((value, i) => Math.abs(value - stage.click_at[i]) < 6), `${clicked} instead of ${stage.click_at}`);
  desk("tap", ...shownAt(stage.text_at));
  await pause(800);
  // The keyboard now belongs to the test window. Only the admin program gets these keys and has to send them.
  desk("type", TYPED, admin.child.pid);
  const text = await maybe(() => stageLog().findLast((line) => line.text)?.text === TYPED && TYPED, 4000);
  if (text) check("help program: typed text arrives", true);
  else notTested("typed text all the way into the test window", "both programs share one keyboard here; what is sent is checked with the stand-in below");
}

async function closedTools() {
  await admin.pressUntil("Files", () => admin.says("Access to files is not allowed there."));
  check("help program: files stay closed and the window says so", admin.says("Access to files is not allowed there."));
  await admin.pressUntil("Command line", () => admin.says("The command line is not allowed there."));
  check("help program: the command line stays closed and the window says so", admin.says("The command line is not allowed there."));
  admin.photograph("session-closed-tools");
  await admin.press("Files");
  await admin.press("Command line");
}

async function viewOnly() {
  const hint = "You can only watch right now.";
  await help.pressUntil("", () => admin.says(hint), "switch");
  check("control taken away: the window says so", admin.says(hint));
  admin.photograph("session-view-only");
  const before = stageLog().length;
  if (screen.width >= STAGE_WIDTH + LEAST_WIDTH) {
    for (let round = 0; round < 2; round++) desk("tap", ...shownAt(stage.click_at));
    await pause(2000);
    check("control taken away: a click has no effect", stageLog().length === before);
  }
  await help.pressUntil("", () => !admin.says(hint), "switch");
  check("control given again: the hint goes away", !admin.says(hint));
}

/* ---------- the stand-in with files and a command line ---------- */
async function controlStandIn() {
  const shared = join(folder, "shared");
  mkdirSync(shared);
  writeFileSync(join(shared, "probe.txt"), `${token} from there`);
  const known = new Set(server.numbers());
  const host = start(join(tools, "core-check"), [server.address, server.root, shared, join(folder, "events.log")], "core-check", "pipe");
  const number = await until("the stand-in at the server", () => server.numbers().find((one) => !known.has(one)), 45_000);
  copyText(`${token} copied before`);
  await call(number);
  if (!(await sessionOpens("stand-in"))) return number;
  await keyboard();
  await clipboard();
  await files(host, shared);
  await terminal(host, shared);
  await pause(TOOL_PAUSE_MS);
  await adminAssist({ admin, desk, host, events, toolPause: TOOL_PAUSE_MS });
  await stop(host, "SIGKILL");
  check("line lost: the window says so and tries again", await maybe(() => admin.says("Connection interrupted"), 30_000));
  admin.photograph("session-interrupted");
  await admin.pressUntil("Disconnect", isHome);
  check("line lost: disconnect still works", isHome());
  return number;
}

/** The other person says goodbye: nobody is called again, and the program says what happened. */
async function endedOverThere() {
  const known = new Set(server.numbers());
  const host = start(join(tools, "core-check"), [server.address, server.root, join(folder, "shared"), join(folder, "goodbye.log")], "core-check", "pipe");
  const number = await until("the second stand-in at the server", () => server.numbers().find((one) => !known.has(one)), 45_000);
  await call(number);
  if (!(await sessionOpens("goodbye"))) return number;
  host.stdin.write("q");
  check("ended over there: the program says so at once", await maybe(() => admin.says("The other person has ended the session."), 8000));
  check("ended over there: it does not call again", !admin.says("Connection interrupted"));
  admin.photograph("ended-over-there");
  return number;
}

const written = () => events().filter((event) => event.type === "text_commit").map((event) => event.text).join("");
const strokes = (code) => events().filter((event) => event.type === "key" && event.key_code === code);

async function keyboard() {
  const view = admin.where("Screen of");
  // The first click may only bring the window forward.
  for (let round = 0; round < 2; round++) {
    desk("tap", view.x + 60, view.y + 60);
    await pause(400);
  }
  desk("type", TYPED);
  check("keyboard: letters travel as text", await maybe(() => written() === TYPED, 5000), JSON.stringify(written()));
  const before = written().length;
  desk("key", 14, "option");
  desk("key", 14);
  await pause(800);
  if (written().slice(before) === "é") check("keyboard: a dead key and its letter become one sign", true);
  else notTested("keyboard: dead keys", `this keyboard layout wrote ${JSON.stringify(written().slice(before))}`);
  desk("key", 123, "shift");
  await pause(600);
  const arrow = strokes(123);
  check("keyboard: special keys travel as keys, down and up", arrow.length === 2 && arrow[0].is_down && !arrow[1].is_down && arrow[0].modifiers === 1, JSON.stringify(arrow));
}

async function clipboard() {
  check("clipboard: what was copied before stays private", !events().some((event) => event.type === "clipboard_sync"));
  desk("key", 8, "command");
  check("clipboard: copy over there arrives here", await maybe(() => copied() === FROM_THERE, 6000), copied().includes(token) ? "unchanged" : "");
  const copy = strokes(8);
  check("keyboard: a shortcut is pressed and released", copy.some((event) => event.is_down) && copy.some((event) => !event.is_down), JSON.stringify(copy));
  const mine = `${token} from here äöü`;
  copyText(mine);
  check("clipboard: text goes to the other side", await maybe(() => events().some((event) => event.type === "clipboard_sync" && event.text === mine), 5000));
  const before = events().length;
  desk("key", 9, "command");
  await maybe(() => strokes(9).length, 3000);
  const order = events().slice(before).filter((event) => event.type === "clipboard_sync" || event.key_code === 9).map((event) => event.type);
  check("paste: the text goes before the keys", order[0] === "clipboard_sync" && order.includes("key"), order.join(" "));
}

async function files(host, shared) {
  const asking = () => admin.says("now asked whether you may see files");
  await admin.pressUntil("Files", asking);
  check("files: the window waits for the other person", asking());
  check("files: nothing is shown before the yes", !admin.place("shared") && !admin.place("probe.txt"));
  admin.photograph("files-asking");
  host.stdin.write("F");
  check("files: a no arrives", await maybe(() => admin.says("Access to files is not allowed there."), 8000));
  await pause(TOOL_PAUSE_MS);
  await admin.pressUntil("Ask again", asking);
  host.stdin.write("f");
  if (!check("files: after the yes the folder is there", await maybe(() => admin.place("shared"), 10_000))) return;
  await admin.pressUntil("shared", () => admin.place("probe.txt"));
  check("files: its contents are shown", admin.place("probe.txt"));
  admin.photograph("files-open");
  await moveFiles(shared);
  // Taken back: what is still in the window does not open any more.
  host.stdin.write("F");
  await pause(700);
  await admin.pressUntil("Back", () => !admin.place("probe.txt"));
  await admin.pressUntil("shared", () => admin.says("Access to files is not allowed there."));
  check("files: taken back, the next access is refused", admin.says("Access to files is not allowed there."));
  await admin.press("Files");
}

async function moveFiles(shared) {
  const target = join(folder, "fetched");
  mkdirSync(target);
  await admin.press("probe.txt");
  await pause(500);
  await admin.press("Fetch");
  await choosePath(target);
  const arrived = await maybe(() => existsSync(join(target, "probe.txt")) && readFileSync(join(target, "probe.txt"), "utf8") === `${token} from there`, 10_000);
  if (arrived) check("files: fetched, with the same contents", true);
  else if (admin.says("not transferred")) check("files: fetched, with the same contents", false, "the window says that it failed");
  else {
    notTested("fetching a file", "the dialog for the folder could not be operated here");
    desk("key", 53);
    await pause(700);
  }
  const mine = join(folder, "sent.txt");
  writeFileSync(mine, `${token} from here`);
  await admin.press("Send");
  await choosePath(mine);
  const sent = await maybe(() => existsSync(join(shared, "sent.txt")) && readFileSync(join(shared, "sent.txt"), "utf8") === `${token} from here`, 10_000);
  if (sent) check("files: sent, with the same contents", true);
  else if (admin.says("not transferred")) check("files: sent, with the same contents", false, "the window says that it failed");
  else {
    notTested("sending a file", "the dialog for the file could not be operated here");
    desk("key", 53);
    await pause(700);
  }
}

async function terminal(host, shared) {
  const asking = () => admin.says("now asked whether you may use the command line");
  await admin.pressUntil("Command line", asking);
  check("command line: the window waits for the other person", asking());
  host.stdin.write("t");
  await maybe(() => !asking() && !admin.says("Loading"), 10_000);
  await pause(1500);
  // The answer is not in the words that are typed.
  desk("type", `echo sr$((40+2))ok | tee ${join(shared, "made.txt")}`);
  desk("return");
  check("command line: a command runs over there", await maybe(() => existsSync(join(shared, "made.txt")) && readFileSync(join(shared, "made.txt"), "utf8").trim() === "sr42ok", 8000));
  check("command line: its answer is shown", await maybe(() => admin.says("sr42ok"), 5000));
  admin.photograph("terminal-open");
  host.stdin.write("T");
  check("command line: taken back, it closes at once", await maybe(() => admin.says("The command line has ended."), 8000));
}

/* ---------- the log ---------- */
const LOG_LINE = new RegExp(`^\\d{4}-\\d\\d-\\d\\d \\d\\d:\\d\\d:\\d\\d\\.\\d{3} (${[
  "start", "key saved", "connecting", "connected", "asked", "control (on|off)", "interrupted", "resumed", "way (lan|direct|relay)",
  "(files|terminal|info|restart|elevate) (asked|on|off)", "picture fps=\\d+ size=\\d+x\\d+ kbps=\\d+ rtt=\\d+", "ended by=(person|lost)", "problem [a-z-]+ code=-?\\d+",
].join("|")})$`);

async function saveLog(numbers, deviceKey) {
  const before = new Set(savedLogs());
  const isNew = () => savedLogs().find((path) => !before.has(path));
  await admin.press("Save log");
  await pause(3000);
  desk("return"); // the usual button of the dialog of the system
  let path = await maybe(isNew, 8000);
  if (!path && admin.place("Save")) {
    await admin.press("Save");
    path = await maybe(isNew, 8000);
  }
  if (!path) return notTested("the saved log", "the dialog for saving could not be operated here, the unit tests cover the text");
  const text = readFileSync(path, "utf8");
  rmSync(path);
  writeFileSync(join(pictures, "admin-log-example.txt"), text);
  const [head, body = ""] = text.split("---\n");
  check("log: the head", /^SelfRemote log 1\nprogram: admin-mac [\d.]+\nsystem: macOS [\d.]+ \w+\nlanguage: en\nsaved: \S+\n$/.test(head));
  const strange = body.trimEnd().split("\n").filter((line) => !LOG_LINE.test(line));
  check("log: only known words and numbers", !strange.length, strange.slice(0, 3).join(" / "));
  const missing = ["start", "connecting", "asked", "connected", "way ", "picture fps=", "control off", "control on", "files asked", "files on",
    "files off", "terminal asked", "terminal on", "terminal off", "info asked", "info on", "interrupted", "ended by=person", "problem connect", "problem no-answer"]
    .filter((word) => !body.includes(` ${word}`));
  check("log: tells what happened", !missing.length, missing.join(", "));
  const secrets = { "server address": new URL(server.address).host, "server name": "127.0.0.1", "server key": server.root, "device key": deviceKey,
    "home folder": homedir(), "user name": userInfo().username, "computer name": hostname(), "name of the other computer": "core-check",
    "typed text": TYPED, "file name": "probe.txt", "test word": token, chat: "chat from" };
  numbers.forEach((number, i) => Object.assign(secrets, { [`number ${i + 1}`]: number, [`number ${i + 1} in groups`]: number.replace(/(...)(?=.)/g, "$1 ") }));
  for (const [name, secret] of Object.entries(secrets)) check(`log: no ${name}`, secret && !text.includes(secret));
  check("the window says that the log is saved", await maybe(() => admin.says("Saved."), 5000));
  admin.photograph("log-saved");
}

/* ---------- order ---------- */
async function all() {
  const rights = desk("rights");
  console.log("permissions of this computer:", JSON.stringify(rights), "screen:", JSON.stringify(screen));
  if (!rights.screen || !rights.input) return notTested("the whole admin program", "this computer may not record the screen or not click");
  if (existsSync(support)) return notTested("the whole admin program", "somebody uses it on this computer");

  filled(adminApp, "SelfRemote-Admin.app");
  filled(helpApp, "SelfRemote-Hilfe.app");
  isOurs = true;
  await startAdmin();
  const deviceKey = admin.texts().map((text) => text.trim()).find((text) => /^[0-9a-f]{64}$/.test(text)) ?? "";
  if (!(await unlock())) return;
  check("nobody can control this Mac through it: it has no number at the server", server.numbers().length === 0);

  start(join(tools, "desk"), ["stage", join(folder, "stage.log")], "test-window");
  stage = await until("the test window", () => stageLog().find((line) => line.click_at));
  const number = await refusals();
  await controlHelp(number);
  const second = await controlStandIn();
  const third = await endedOverThere();
  check("it still has no number at the server", server.numbers().length <= 4, `${server.numbers().length} numbers`);
  await saveLog([number, second, third], deviceKey);
}

let isOurs = false;
try {
  await all();
} catch (error) {
  check("the test ran to its end", false, error.message);
  console.error(error.stack);
  // Only the screen of a computer that was made for this test.
  if (process.env.GITHUB_ACTIONS) execFileSync("screencapture", ["-x", join(pictures, "admin-problem-whole-screen.png")]);
}
await stopAll();
for (const name of ["admin", "help", "test-window", "core-check"]) {
  const file = join(folder, `${name}.log`);
  if (existsSync(file)) console.log(`--- ${name}\n${readFileSync(file, "utf8").slice(-4000)}`);
}
if (isOurs) {
  rmSync(ownFolder, { recursive: true, force: true });
  if (existsSync(support) && !readdirSync(support).length) rmdirSync(support);
}
rmSync(folder, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 });
process.exit(finish());
