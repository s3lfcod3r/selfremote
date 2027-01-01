// Chat, drawing, facts, screens and restart: once with the help program and the web page, once with the admin program.
import * as page from "./page.mjs";
import { check, maybe, notTested, pause } from "./tools.mjs";

const TOOL_PAUSE_MS = 16_000; // after a no nobody is asked again for this long, consent.rs
const LINE_STAYS_MS = 9000;
const isTeal = (colour) => Boolean(colour) && colour[0] < 120 && colour[1] > 150 && colour[2] > 130;

/** The help program. `press` and `photograph` work in its window, `place` is a point of the screen from 0 to 1. */
export async function helpAssist({ browser, desk, pid, press, photograph, place, secrets }) {
  const news = () => browser.run(page.assistNews);
  const send = (message) => browser.run(page.sendAssist, message);
  const isThere = (text, kind = "button") => desk("find", pid, kind, text);
  /** Waits for something new that fits. */
  const after = async (message, fits) => {
    const before = (await news()).length;
    await send(message);
    return maybe(async () => (await news()).slice(before).find(fits), 8000);
  };
  const isAnswer = (what) => (one) => one.kind === "answer" && one.what === what;

  const host = await after({ kind: "ask", what: "host" }, (one) => one.kind === "host");
  check("offers: chat, drawing and facts, nothing that a Mac cannot do",
    host?.can_chat && host.can_draw && host.can_info && !host.can_restart && !host.can_elevate && !host.wake_macs?.length, JSON.stringify(host));
  check("offers: the shown screen is one of the list", host?.screens?.some(({ id }) => id === host.screen));
  const again = await after({ kind: "screen", id: host?.screen ?? 0 }, (one) => one.kind === "host");
  check("screens: every wish is answered with what is shown", again?.screen === host?.screen);
  if ((host?.screens?.length ?? 0) < 2) notTested("changing to another screen", "this computer has only one");
  const restart = await after({ kind: "ask", what: "restart" }, isAnswer("restart"));
  check("restart: refused without a question", restart?.outcome === "unsupported" && !isThere("Allow"), JSON.stringify(restart));

  await draw();
  await chat();
  await facts();

  async function draw() {
    await send({ kind: "stroke", id: 1, points: place, done: true });
    let seen = null;
    const colour = async () => (seen = await browser.run(page.colourAt, place));
    check("drawing: it is part of the picture", await maybe(async () => isTeal(await colour()), 4000), `colour ${seen}`);
    await pause(LINE_STAYS_MS);
    check("drawing: it goes away by itself", !isTeal(await colour()), `colour ${seen}`);
  }

  async function chat() {
    const text = "chat from the browser <b>https://example.net</b>";
    await send({ kind: "text", text });
    check("chat: a message shows up exactly as it was written", await maybe(() => desk("texts", pid).some((one) => one.includes(text)), 5000));
    photograph("chat");
    const mine = "chat from the Mac";
    if (!(await maybe(() => isThere("Message", "field"), 3000))) return notTested("chat: an answer", "the field was not found in the window");
    await press("field", "Message");
    await pause(400);
    desk("type", mine);
    await pause(400);
    await press("button", "Send");
    check("chat: the answer arrives", await maybe(async () => (await news()).some((one) => one.kind === "text" && one.text === mine), 5000));
  }

  async function facts() {
    const waiting = await after({ kind: "ask", what: "info" }, isAnswer("info"));
    check("facts: the person is asked first", waiting?.outcome === "waiting" && await maybe(() => isThere("Allow"), 5000), JSON.stringify(waiting));
    photograph("question-facts");
    const outcomes = async () => (await news()).filter(isAnswer("info"));
    check("facts: nothing is told before the yes", (await outcomes()).every((one) => !one.facts));
    desk("return");
    await pause(1000);
    check("facts: Enter is no yes", isThere("Allow") && (await outcomes()).every((one) => !one.facts));
    await press("button", "Decline");
    check("facts: a no arrives", await maybe(async () => (await outcomes()).at(-1)?.outcome === "denied", 8000));
    await pause(TOOL_PAUSE_MS);
    await after({ kind: "ask", what: "info" }, isAnswer("info"));
    await maybe(() => isThere("Allow"), 5000);
    await press("button", "Allow");
    const told = await maybe(async () => (await outcomes()).find((one) => one.facts)?.facts, 10_000);
    check("facts: after the yes they arrive", told && /^macOS \d/.test(told.system) && told.memory_bytes > 0 && told.disks?.length > 0, JSON.stringify(told));
    check("facts: no user name and no home folder", told && !secrets.some((secret) => JSON.stringify({ ...told, computer: "" }).includes(secret)));
  }
}

/** Drawing in the admin program. `at` is a place of the picture on this screen, `clicks` counts those in the test window. */
export async function adminDraws({ admin, desk, at, clicks }) {
  const offered = await maybe(() => admin.place("Draw"), 8000);
  if (!check("admin: drawing is offered", offered)) return;
  const before = clicks();
  await admin.pressUntil("Draw", () => admin.says("Esc ends drawing."));
  desk("tap", ...at);
  await pause(2000); // the line that is only shown here is gone by then
  const seen = admin.colour(...at);
  check("admin: what is drawn comes back in the picture", isTeal(seen), `colour ${seen}`);
  check("admin: no click reaches the other computer meanwhile", clicks() === before);
  admin.photograph("drawing");
  desk("key", 53);
  check("admin: Esc ends drawing", await maybe(() => !admin.says("Esc ends drawing."), 3000));
}

/** The admin program with the stand-in, which offers everything. */
export async function adminAssist({ admin, desk, host, events, toolPause }) {
  const sent = (kind) => events().filter((event) => event.type === "assist" && event.assist?.kind === kind).map((event) => event.assist);
  check("admin: it asks what the other program can do", sent("ask").some(({ what }) => what === "host"));
  await chat();

  if (!(await choose("Screen", "Screen 2"))) notTested("admin: choosing a screen", "the menu could not be operated here");
  else check("admin: the wish for another screen is sent", await maybe(() => sent("screen").some(({ id }) => id === 2), 4000));

  if (!(await choose("More", "Computer facts"))) return notTested("admin: facts and restart", "the menu could not be operated here");
  check("admin: the window waits for the person", await maybe(() => admin.says("The person is being asked right now."), 5000));
  host.stdin.write("I");
  check("admin: a no is shown", await maybe(() => admin.says("The person has declined."), 8000));
  await pause(toolPause);
  await choose("More", "Computer facts");
  await maybe(() => admin.says("The person is being asked right now."), 5000);
  host.stdin.write("i");
  check("admin: facts are shown", await maybe(() => admin.says("Testprozessor"), 8000));
  admin.photograph("facts");
  await restart();

  async function choose(menu, item) {
    for (let round = 0; round < 2; round++) {
      if (!admin.place(menu, "menu")) return false;
      await admin.press(menu, "menu");
      if (await maybe(() => admin.place(item, "item"), 2500)) {
        await admin.press(item, "item");
        await pause(600);
        return true;
      }
      desk("key", 53);
      await pause(500);
    }
    return false;
  }

  async function chat() {
    await admin.pressUntil("Chat", () => admin.place("Message", "field"));
    host.stdin.write("c");
    check("admin: a chat message is shown", await maybe(() => admin.says("chat from there"), 5000));
    if (!admin.place("Message", "field")) return notTested("admin: writing in the chat", "the field was not found in the window");
    await admin.press("Message", "field");
    await pause(400);
    desk("type", "chat from here");
    desk("return");
    check("admin: Return sends the message", await maybe(() => sent("text").some(({ text }) => text === "chat from here"), 5000));
    admin.photograph("chat");
  }

  async function restart() {
    await choose("More", "Restart");
    if (!(await maybe(() => admin.says("Restart the other computer?"), 4000))) return notTested("admin: restart", "the menu could not be operated here");
    check("admin: nothing is asked before the confirmation", !sent("ask").some(({ what }) => what === "restart"));
    await admin.press("Restart");
    await maybe(() => admin.says("The person is being asked right now."), 5000);
    host.stdin.write("r");
    check("admin: it says that the computer restarts", await maybe(() => admin.says("The computer is restarting"), 8000));
    host.stdin.write("x");
    check("admin: a restart that was called off is shown", await maybe(() => admin.says("That did not work."), 8000));
  }
}
