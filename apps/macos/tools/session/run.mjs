#!/usr/bin/env node
// A real session on this Mac: the server and the web page of this repository, the program with a filled block, and
// clicks in its window like a person makes them. Whatever this computer does not permit is reported as NOT TESTED.
//   node run.mjs <SelfRemote-Hilfe.app> <folder with desk and core-check> <folder for the pictures>
import { execFileSync, spawn } from "node:child_process";
import { closeSync, existsSync, mkdirSync, mkdtempSync, openSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir, hostname, tmpdir, userInfo } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { openBrowser } from "./browser.mjs";
import { captureObjects, foundFiles, savedLogs, watchFiles } from "./evidence.mjs";
import { helpAssist } from "./assist.mjs";
import * as page from "./page.mjs";
import { startServer } from "./server.mjs";
import { check, finish, info, maybe, notTested, pause, until } from "./tools.mjs";

const [app, tools, pictures] = process.argv.slice(2).map((path) => resolve(path));
if (!pictures) {
  console.error("run.mjs <SelfRemote-Hilfe.app> <tools> <pictures>");
  process.exit(2);
}
const WORDS = {
  de: { view: "Nur zusehen", control: "Sehen und steuern", allow: "Erlauben", decline: "Ablehnen", end: "Beenden", again: "Neue Nummer anzeigen", log: "Protokoll speichern" },
  en: { view: "View only", control: "View and control", allow: "Allow", decline: "Decline", end: "End", again: "Show a new number", log: "Save log" },
};
const TYPED = "Gruß 12 €@";
const MEASURE_MS = 20_000;
const EFFECT_MS = 2_500; // time in which something forbidden would have shown
const UTF8 = { ...process.env, LANG: "en_US.UTF-8" };

mkdirSync(pictures, { recursive: true });
const folder = mkdtempSync(join(tmpdir(), "selfremote-session-"));
const token = `srtest${Math.random().toString(36).slice(2, 10)}`;
const [secret, victim] = [join(homedir(), `${token}-secret.txt`), join(homedir(), `${token}-victim.txt`)];
const running = new Set();

const desk = (...words) => {
  const text = execFileSync(join(tools, "desk"), words.map(String), { encoding: "utf8", timeout: 30_000 }).trim();
  return text ? JSON.parse(text) : null;
};
const copyText = (text) => execFileSync("pbcopy", { input: text, env: UTF8 });
const copied = () => execFileSync("pbpaste", { encoding: "utf8", env: UTF8 });
const digits = (text) => text.replace(/\D/g, "");

function start(program, words, name) {
  const log = openSync(join(folder, `${name}.log`), "a");
  const child = spawn(program, words, { cwd: homedir(), stdio: ["ignore", log, log] });
  closeSync(log);
  child.on("error", () => {});
  running.add(child);
  child.on("exit", () => running.delete(child));
  return child;
}
async function stop(child) {
  child.kill();
  await maybe(() => child.exitCode !== null || child.signalCode !== null, 5000);
}

const server = await startServer(join(folder, "server"));
const browser = await openBrowser(join(folder, "chrome"));
let help = null; // { child, language }
let stage = null;

/* ---------- the window of the program ---------- */
const press = async (kind, text) => {
  const place = await until(`the ${kind} "${text}"`, () => desk("find", help.child.pid, kind, text));
  // The switch sits at the right end of its line.
  const x = kind === "switch" ? place.x + place.width - 18 : place.x + place.width / 2;
  desk("click", x, place.y + place.height / 2);
};
const isThere = (text) => desk("find", help.child.pid, "button", text);
/** For pages that go away with the button. A window behind others may take the first click only to come forward. */
async function pressAway(text) {
  await press("button", text);
  if (await maybe(() => !isThere(text), 2500)) return true;
  info(`"${text}"`, "needed a second click");
  await press("button", text);
  return Boolean(await maybe(() => !isThere(text), 5000));
}
async function answer(choice) {
  const words = WORDS[help.language];
  // Twice, the first one may only bring the window forward. Choosing the same thing again changes nothing.
  await press("button", words[choice]);
  await pause(400);
  await press("button", words[choice]);
  await pause(400);
  photograph(`asking-${choice}`);
  await pressAway(words.allow);
}
const photograph = (name) => {
  const number = desk("window", help.child.pid);
  if (number) execFileSync("screencapture", ["-x", "-o", `-l${number}`, join(pictures, `${help.language}-${name}.png`)]);
};
/** Nine digits as the window shows them, not as the server knows them. */
const shownNumber = () => desk("texts", help.child.pid).map(digits).find((text) => text.length === 9);

async function startHelp(language) {
  if (help) await stop(help.child);
  const known = new Set(server.numbers());
  const program = join(folder, "SelfRemote-Hilfe.app/Contents/MacOS/SelfRemote-Hilfe");
  help = { language, child: start(program, ["-AppleLanguages", `(${language})`], "help") };
  await until("the program at the server", () => server.numbers().some((number) => !known.has(number)), 45_000);
}

/* ---------- the web page ---------- */
const numbers = () => browser.run(page.numbers);
async function dial(number, relayOnly = false) {
  await browser.go(server.web);
  await until("the field for the number", () => browser.run(() => Boolean(document.querySelector("#code"))));
  await browser.run(page.listen, { relayOnly });
  await browser.run(page.call, number);
  await until("the question", async () => (await numbers()).status.includes("awaiting-consent"), 25_000);
}

/** Everything that must not happen without a yes. */
async function beforeAnswer(name) {
  await pause(EFFECT_MS);
  const now = await numbers();
  check(`${name}: no picture before the answer`, now.frames === 0 && !now.isOpen, `${now.frames} pictures`);
  const objects = captureObjects(help.child.pid);
  if (objects === null) notTested(`${name}: no recording object before the answer`, "this Mac does not let the test look into the program");
  else check(`${name}: no recording before the answer`, objects === 0, `SCStream objects: ${objects}`);
  return objects !== null;
}
async function pictureArrives(name) {
  const now = await maybe(async () => {
    const seen = await numbers();
    return seen.frames > 5 && seen.painted > 5 && seen;
  }, 25_000);
  if (!check(`${name}: the picture arrives`, now, now ? `${now.size.join(" x ")} pixels, format ${now.codecs}` : "none")) return false;
  let colour = [];
  const seen = await maybe(async () => {
    const [red, green, blue] = colour = await browser.run(page.colourAt, part(stage.click_at));
    return red > 170 && green < 110 && blue > 170;
  }, 10_000);
  // The rest is still worth testing: a picture is there.
  if (!check(`${name}: it shows this screen`, seen, `colour of the test window, seen ${colour} at ${stage.click_at}`)) {
    const label = name.replaceAll(" ", "-");
    execFileSync("screencapture", ["-x", join(pictures, `colour-${label}-screen.png`)]);
    await browser.picture(join(pictures, `colour-${label}-browser.png`)).catch(() => {});
  }
  return true;
}

/* ---------- what the other side does ---------- */
const screen = desk("screen");
const part = ([x, y]) => [x / screen.width, y / screen.height];
const stageLog = () => readFileSync(join(folder, "stage.log"), "utf8").trim().split("\n").filter(Boolean).map((line) => JSON.parse(line));
const last = (name) => stageLog().findLast((line) => name in line)?.[name];

/** Clicks, writes and pastes in the browser. Returns what became of it here. */
async function useInput(text, pasted) {
  const before = { lines: stageLog().length, pointer: desk("mouse"), clipboard: copied() };
  const click = async (place) => {
    await browser.click(await browser.run(page.placeOf, part(place)));
    await pause(400);
  };
  await click(stage.click_at);
  await click(stage.text_at);
  await browser.run(page.focusKeys);
  await browser.type(text);
  await pause(500);
  await browser.run(page.paste, pasted);
  await pause(EFFECT_MS);
  const moved = desk("mouse").some((value, i) => Math.abs(value - before.pointer[i]) > 2);
  return { lines: stageLog().slice(before.lines), moved, clipboard: copied(), changed: copied() !== before.clipboard };
}
const nothing = (name, effect) => check(name, !effect.lines.length && !effect.moved && !effect.changed,
  `test window ${effect.lines.length} entries, pointer ${effect.moved ? "moved" : "still"}, clipboard ${effect.changed ? "changed" : "unchanged"}`);

async function measure(name, ms) {
  const [first, at] = [await numbers(), Date.now()];
  const perSecond = [];
  for (let before = first.painted; Date.now() - at < ms;) {
    await pause(1000);
    const { painted } = await numbers();
    perSecond.push(painted - before);
    before = painted;
  }
  const [now, seconds] = [await numbers(), (Date.now() - at) / 1000];
  const rate = (now.painted - first.painted) / seconds;
  check(`${name}: pictures keep coming`, rate > 1);
  info(name, `${rate.toFixed(1)} pictures/s painted, ${((now.frames - first.frames) / seconds).toFixed(1)} received, slowest second ${Math.min(...perSecond)}, `
    + `${now.size.join(" x ")}, ${((now.bytes - first.bytes) * 8 / seconds / 1e6).toFixed(1)} Mbit/s, way ${now.mode}, page says "${now.shown.link}" ${now.shown.fps} ${now.shown.rtt}`);
}

/* ---------- files and command line ---------- */
async function stayClosed(name, way) {
  const watch = watchFiles(help.child.pid, join(folder, `files-${way}.log`));
  await pause(1500);
  const result = await browser.run(page.attack, { token, home: homedir(), secret, victim, way });
  for (const [what, answer] of result.files) {
    check(`${name}: ${what} refused`, answer?.ok === false, answer ? answer.error : "no answer at all");
  }
  check(`${name}: nothing of a file came over`, result.chunks === 0);
  check(`${name}: command line refused`, result.terminal?.ok === false && result.output === 0, result.terminal?.error ?? "no answer at all");
  check(`${name}: upload did not succeed`, !result.upload.includes(0), `states ${JSON.stringify(result.upload)}`);
  info(`${name}: sending`, JSON.stringify(result.sent));
  let calculator = "";
  try {
    calculator = execFileSync("pgrep", ["-x", "Calculator"], { encoding: "utf8" });
  } catch {
    // None is running.
  }
  check(`${name}: no other program was started`, !calculator);
  const seen = await watch;
  if (!seen) notTested(`${name}: list of all files the program opens for writing`, "fs_usage does not run here");
  else {
    info(`${name}: written meanwhile by the program`, seen.written.join(", ") || "nothing");
    info(`${name}: refused by the system`, seen.refused.join(", ") || "no try seen");
  }
  nothingWritten(name);
}
function nothingWritten(name) {
  const found = foundFiles(token, folder);
  check(`${name}: nothing was written`, found.length === 2 && found.includes(secret) && found.includes(victim),
    found.length === 2 ? "searched the home folder and all temporary folders" : found.join(", "));
  check(`${name}: own files unchanged`, [secret, victim].every((file) => existsSync(file) && readFileSync(file, "utf8") === token));
}
/** The same file for a window, sent to a program that lets it in: the search has to find it. */
async function searchWorks() {
  const open = join(folder, "open");
  mkdirSync(open);
  const known = new Set(server.numbers());
  const host = start(join(tools, "core-check"), [server.address, server.root, open], "core-check");
  const number = await until("the open program", () => server.numbers().find((one) => !known.has(one)), 45_000);
  await browser.go(server.web);
  await until("the field for the number", () => browser.run(() => Boolean(document.querySelector("#code"))));
  await browser.run(page.listen, { relayOnly: false });
  await browser.run(page.call, number);
  await until("the open session", async () => (await numbers()).isOpen, 30_000);
  const name = `${token}-open.txt`;
  const problems = [];
  let hasArrived = null;
  // The first one only makes the program ask, the stand-in then says yes.
  for (let round = 0; round < 4 && !hasArrived; round++) {
    await browser.run(page.drop, name).catch((error) => problems.push(String(error?.message ?? error).slice(0, 80)));
    hasArrived = await maybe(() => readdirSync(open, { recursive: true }).some((path) => path.endsWith(name)), 4000);
  }
  const found = hasArrived && foundFiles(token, join(folder, "chrome")).some((path) => path.endsWith(name));
  const seen = hasArrived ? "it arrived" : `did not arrive, session open: ${(await numbers()).isOpen}, ${problems.join(" | ") || "sent without an error"}`;
  check("counter-check: a program without this protection would have got the file, and the search finds it", found, found ? "" : seen);
  await browser.run(page.press, "[data-s=end]");
  await stop(host);
  rmSync(open, { recursive: true, force: true });
}
/** What the page itself shows for closed files and a closed command line. */
async function panels() {
  const isRefused = (words) => maybe(async () => (await numbers()).text.replace(/\s/g, "").includes(words.replace(/\s/g, "")), 8000);
  await browser.run(page.press, "[data-s=files]");
  check("the page says that files are closed", await isRefused("does not share this folder"));
  await browser.run(page.press, "[data-s=terminal]");
  check("the page says that the command line is closed", await isRefused("The command line is not allowed there"));
  await browser.picture(join(pictures, "browser-files-and-command-line-closed.png"));
  await browser.run(page.press, "[data-s=files]");
  await browser.run(page.press, "[data-s=terminal]");
}

/** Pictures stop, the recording is given back and the window says so. */
async function isOver(name, canLook) {
  const first = await numbers();
  await pause(EFFECT_MS);
  check(`${name}: no more pictures`, (await numbers()).frames === first.frames);
  check(`${name}: the window says that it is over`, await maybe(() => isThere(WORDS[help.language].again), 10_000));
  photograph("ended");
  if (!canLook) return notTested(`${name}: recording object is gone`, "this Mac does not let the test look into the program");
  const isGone = await maybe(() => captureObjects(help.child.pid) === 0, 20_000);
  check(`${name}: the recording is given back`, isGone, `SCStream objects: ${captureObjects(help.child.pid)}`);
}
async function newNumber() {
  const before = shownNumber() ?? "";
  await pressAway(WORDS[help.language].again);
  return until("a new number", () => {
    const now = shownNumber();
    return now && now !== before && server.numbers().includes(now) && now;
  }, 45_000);
}

/* ---------- the sessions ---------- */
async function declined(number) {
  const words = WORDS[help.language];
  await dial(number);
  await until("the question in the window", () => isThere(words.allow));
  photograph("asking");
  await beforeAnswer("declined");
  await pressAway(words.decline);
  check("declined: the page is told", await maybe(async () => /said no|was declined/.test((await numbers()).text), 10_000));
  const now = await numbers();
  check("declined: never a picture", now.frames === 0 && !now.isOpen);
  photograph("declined");
}

async function viewOnly(number) {
  const words = WORDS[help.language];
  await dial(number, true); // this one stays on the way through the server
  await until("the question in the window", () => isThere(words.allow));
  const canLook = await beforeAnswer("view only");
  await answer("view");
  if (!(await pictureArrives("view only"))) return;
  const sees = !canLook || captureObjects(help.child.pid) > 0;
  if (!sees) notTested("view only: recording object", "it cannot be counted here, so its absence says nothing");
  photograph("running-view-only");
  copyText(`${token} private`);
  nothing("view only: mouse, keyboard and clipboard have no effect", await useInput("forbidden", `${token} forbidden`));
  check("view only: the clipboard of this Mac stays here", !(await numbers()).clips.length);
  check("view only: the page says so", await maybe(async () => (await numbers()).hint, 5000));
  await stayClosed("view only", "relay");
  await measure("through the server", MEASURE_MS / 2);
  await browser.run(page.press, "[data-s=end]");
  await isOver("ended by the browser", canLook && sees);
}

async function withControl(number) {
  const words = WORDS[help.language];
  await dial(number);
  await until("the question in the window", () => isThere(words.allow));
  photograph("asking");
  const canLook = await beforeAnswer("control");
  await answer("control");
  if (!(await pictureArrives("control"))) return;
  await maybe(async () => (await numbers()).isDirect, 8000);
  const sees = canLook && captureObjects(help.child.pid) > 0;
  photograph("running-control");
  check("the running session has the button for the log", isThere(words.log));
  await browser.picture(join(pictures, "browser-picture.png"));

  const [typed, pasted] = [TYPED, ` ${token} from the browser`];
  const effect = await useInput(typed, pasted);
  const clicked = effect.lines.find((line) => line.click)?.click;
  check("control: a click arrives at the right place", clicked?.every((value, i) => Math.abs(value - stage.click_at[i]) < 4), `${clicked} instead of ${stage.click_at}`);
  check("control: typed text arrives", effect.lines.some((line) => line.text === typed), JSON.stringify(effect.lines.findLast((line) => line.text)?.text ?? ""));
  check("control: text comes from the browser into the clipboard", effect.clipboard === pasted);
  check("control: paste arrives in the program", last("text") === typed + pasted);
  const mine = `${token} from the Mac äöü`;
  copyText(mine);
  check("control: text goes from the clipboard to the browser", await maybe(async () => (await numbers()).written.includes(mine), 5000));

  await panels();
  const place = part(stage.click_at);
  await helpAssist({ browser, desk, pid: help.child.pid, press, photograph, place, secrets: [userInfo().username, homedir()] });
  await stayClosed("control, best line", "active");
  await stayClosed("control, first line", "relay");
  await measure("best way", MEASURE_MS);

  await press("switch", "");
  if (!check("taken back: one click is enough, the page notices", await maybe(async () => (await numbers()).hint, 8000))) {
    await press("switch", "");
    await until("control to be taken back", async () => (await numbers()).hint, 8000);
  }
  photograph("running-taken-back");
  copyText(`${token} private again`);
  nothing("taken back: mouse, keyboard and clipboard have no effect", await useInput("forbidden", `${token} forbidden`));
  check("taken back: the clipboard of this Mac stays here", !(await numbers()).clips.includes(`${token} private again`));
  await press("switch", "");
  await until("control to be given again", async () => !(await numbers()).hint, 8000);
  const lines = stageLog().length;
  await browser.click(await browser.run(page.placeOf, part(stage.click_at)));
  check("given again: a click arrives", await maybe(() => stageLog().slice(lines).some((line) => line.click), 5000));

  await press("button", words.end);
  if (!check("ended here: one click is enough, the page is told", await maybe(async () => !(await numbers()).isOpen, 10_000))) await pressAway(words.end);
  await isOver("ended here", sees);
}

/* ---------- the log ---------- */
const LOG_LINE = new RegExp(`^\\d{4}-\\d\\d-\\d\\d \\d\\d:\\d\\d:\\d\\d\\.\\d{3} (${[
  "start", "new-number", "server (connecting|reachable|offline|refused)", "asked", "answered (no|view|control)", "control (on|off)",
  "interrupted", "resumed", "way (lan|direct|relay)", "capture (on|off)", "picture fps=\\d+ size=\\d+x\\d+ kbps=\\d+ rtt=\\d+",
  "info (asked|on|off)", "ended by=(person|menu|helper|timeout)", "problem [a-z-]+ code=-?\\d+",
].join("|")})$`);

/** Saves the log of a whole session with the button of the window, like a tester would. */
async function saveLog(number) {
  const before = new Set(savedLogs());
  const isNew = () => savedLogs().find((path) => !before.has(path));
  if (!check("the page after a session has the button for the log", isThere(WORDS[help.language].log))) return;
  check("nothing of the log is on the disk before the click", before.size === 0);
  await press("button", WORDS[help.language].log);
  await pause(3000);
  photograph("save-log-dialog");
  desk("return"); // the usual button of the dialog of the system
  let path = await maybe(isNew, 8000);
  const save = !path && desk("find", help.child.pid, "button", "Save");
  if (save) {
    desk("click", save.x + save.width / 2, save.y + save.height / 2);
    path = await maybe(isNew, 8000);
  }
  if (!path) return notTested("the saved log", "the dialog for saving could not be operated here, the unit tests cover the text");
  const text = readFileSync(path, "utf8");
  rmSync(path);
  writeFileSync(join(pictures, "log-example.txt"), text);
  const [head, body = ""] = text.split("---\n");
  check("log: the head", /^SelfRemote log 1\nprogram: help-mac [\d.]+\nsystem: macOS [\d.]+ \w+\nlanguage: en\nsaved: \S+\n$/.test(head));
  const strange = body.trimEnd().split("\n").filter((line) => !LOG_LINE.test(line));
  check("log: only known words and numbers", !strange.length, strange.slice(0, 3).join(" / "));
  const missing = ["start", "server reachable", "asked", "answered control", "control off", "picture fps=", "info asked", "info off", "info on", "ended by=person"]
    .filter((word) => !body.includes(` ${word}`));
  check("log: tells what happened", !missing.length, missing.join(", "));
  const { host } = new URL(server.address);
  const secrets = { number, "number in groups": number.replace(/(...)(?=.)/g, "$1 "), "server address": host, "server name": "127.0.0.1",
    "server key": server.root, "home folder": homedir(), "user name": userInfo().username, "computer name": hostname(), "typed text": TYPED, "test word": token,
    "chat": "chat from" };
  for (const [name, secret] of Object.entries(secrets)) check(`log: no ${name}`, !text.includes(secret));
  const label = help.language === "de" ? "Gespeichert." : "Saved.";
  check("the window says that the log is saved", await maybe(() => desk("texts", help.child.pid).some((one) => one.startsWith(label)), 5000));
  photograph("log-saved");
}

/* ---------- order ---------- */
async function all() {
  const rights = desk("rights");
  console.log("permissions of this computer:", JSON.stringify(rights), "screen:", JSON.stringify(screen));
  if (!rights.screen) return notTested("the whole session", "this computer may not record the screen");

  for (const file of [secret, victim]) writeFileSync(file, token);
  execFileSync("ditto", [app, join(folder, "SelfRemote-Hilfe.app")]);
  execFileSync(process.execPath, [fileURLToPath(new URL("../package.mjs", import.meta.url)), "block",
    join(folder, "SelfRemote-Hilfe.app/Contents/Resources/en.lproj/locversion.plist"), server.address, server.root]);
  start(join(tools, "desk"), ["stage", join(folder, "stage.log")], "test-window");
  stage = await until("the test window", () => existsSync(join(folder, "stage.log")) && stageLog().find((line) => line.click_at));
  await browser.go(server.web);
  await browser.run(page.setUp, server.entry);

  await startHelp("de");
  if (!rights.input) {
    await dial(server.numbers().at(-1));
    await beforeAnswer("without permission for input");
    return notTested("everything after the question", "this computer may not click, and nobody else says yes");
  }
  const number = await maybe(shownNumber);
  if (!check("the window shows its number", number && server.numbers().includes(number))) return;
  photograph("ready");
  check("the page with the number has the button for the log", isThere(WORDS.de.log));

  await declined(number);
  await viewOnly(await newNumber());
  await startHelp("en");
  const second = await until("the number", shownNumber);
  await withControl(second);
  await saveLog(second);
  await stop(help.child);
  nothingWritten("at the very end");
  await searchWorks();
  const left = ["Preferences", "Application Support", "Caches", "HTTPStorages", "Saved Application State", "Logs"]
    .flatMap((name) => (existsSync(join(homedir(), "Library", name)) ? readdirSync(join(homedir(), "Library", name)).map((file) => `${name}/${file}`) : []))
    .filter((path) => /selfremote/i.test(path));
  info("left in the Library folder", left.join(", ") || "nothing");
}

try {
  await all();
} catch (error) {
  check("the test ran to its end", false, error.message);
  console.error(error.stack);
  // Only the screen of a computer that was made for this test.
  if (process.env.GITHUB_ACTIONS) {
    execFileSync("screencapture", ["-x", join(pictures, "problem-whole-screen.png")]);
    await browser.picture(join(pictures, "problem-browser.png")).catch(() => {});
  }
}
for (const child of [...running]) await stop(child);
for (const name of ["help", "test-window", "core-check"]) {
  const file = join(folder, `${name}.log`);
  if (existsSync(file)) console.log(`--- ${name}\n${readFileSync(file, "utf8").slice(-4000)}`);
}
browser.close();
for (const file of [secret, victim]) rmSync(file, { force: true });
rmSync(folder, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 });
process.exit(finish());
