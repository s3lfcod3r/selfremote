// Uses the window of a program like a person: finds, clicks, types, takes pictures.
import { execFileSync, spawn } from "node:child_process";
import { closeSync, openSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { info, maybe, pause, until } from "./tools.mjs";

const UTF8 = { ...process.env, LANG: "en_US.UTF-8" };
export const copyText = (text) => execFileSync("pbcopy", { input: text, env: UTF8 });
export const copied = () => execFileSync("pbpaste", { encoding: "utf8", env: UTF8 });

/** `logs` takes what the programs print, `pictures` the photographs. */
export function hands({ tools, logs, pictures }) {
  const running = new Set();
  const desk = (...words) => {
    const text = execFileSync(join(tools, "desk"), words.map(String), { encoding: "utf8", timeout: 60_000 }).trim();
    return text ? JSON.parse(text) : null;
  };

  function start(program, words, name, input = "ignore") {
    const log = openSync(join(logs, `${name}.log`), "a");
    const child = spawn(program, words, { cwd: homedir(), stdio: [input, log, log] });
    closeSync(log);
    child.on("error", () => {});
    child.stdin?.on("error", () => {}); // it may be gone already
    running.add(child);
    child.on("exit", () => running.delete(child));
    return child;
  }
  async function stop(child, signal) {
    child.kill(signal);
    await maybe(() => child.exitCode !== null || child.signalCode !== null, 5000);
  }

  /** `name` is the start of the names of its pictures. */
  function program(child, name) {
    const place = (text, kind = "button") => desk("find", child.pid, kind, text);
    const press = async (text, kind = "button") => {
      const at = await until(`the ${kind} "${text}"`, () => place(text, kind));
      // The switch sits at the right end of its line.
      desk("click", kind === "switch" ? at.x + at.width - 18 : at.x + at.width / 2, at.y + at.height / 2);
    };
    const texts = () => desk("texts", child.pid);
    return {
      child, place, press, texts,
      says: (text) => texts().some((one) => one.includes(text)),
      move: (...numbers) => desk("move", child.pid, ...numbers),
      colour: (x, y) => desk("colour", child.pid, x, y),
      where: (text) => desk("place", child.pid, text),
      /** A window behind others may take the first click only to come forward. */
      async pressUntil(text, look, kind) {
        for (let round = 1; round <= 3; round++) {
          await press(text, kind);
          const found = await maybe(look, 4000);
          if (found) return found;
          info(`"${text}"`, "needed another click");
          if (!place(text, kind)) break;
        }
        return maybe(look, 4000);
      },
      photograph(title) {
        const number = desk("window", child.pid);
        if (number) execFileSync("screencapture", ["-x", "-o", `-l${number}`, join(pictures, `${name}-${title}.png`)]);
      },
    };
  }

  /** The dialogs of the system for files take a path that is typed. */
  async function choosePath(path) {
    await pause(1800);
    desk("key", 5, "command", "shift");
    await pause(1200);
    desk("type", path);
    await pause(1200);
    desk("return");
    await pause(1500);
    desk("return");
    await pause(800);
  }

  return { desk, start, stop, program, choosePath, stopAll: async () => { for (const child of [...running]) await stop(child); } };
}
