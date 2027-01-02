// Drives the Chrome of this computer without a window and without any package.
import { spawn } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { until } from "./tools.mjs";

const CHROME = process.env.CHROME ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const ANSWER_MS = 60_000;

export async function openBrowser(folder) {
  const program = spawn(CHROME, [
    "--headless=new", "--remote-debugging-port=0", `--user-data-dir=${folder}`, "--window-size=1500,1000", "--accept-lang=en-US",
    "--no-first-run", "--no-default-browser-check", "--use-mock-keychain", "--password-store=basic", "--mute-audio",
    "--disable-background-timer-throttling", "--disable-renderer-backgrounding", "--disable-component-update",
    // The certificate of the test server is its own. Nothing but this computer is ever contacted.
    "--ignore-certificate-errors", "--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1", "about:blank",
  ], { stdio: "ignore" });
  let problem = null;
  program.on("error", (error) => (problem = error));
  const note = join(folder, "DevToolsActivePort");
  await until("Chrome", () => {
    if (problem) throw problem;
    return existsSync(note) && readFileSync(note, "utf8").includes("\n");
  }, 30_000);
  const port = readFileSync(note, "utf8").split("\n")[0];
  const page = await until("a page", async () =>
    (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find(({ type }) => type === "page"));
  const line = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((done, fail) => {
    line.onopen = done;
    line.onerror = () => fail(new Error("no line to Chrome"));
  });

  let last = 0;
  const waiting = new Map();
  line.onmessage = ({ data }) => {
    const answer = JSON.parse(data);
    waiting.get(answer.id)?.(answer);
    waiting.delete(answer.id);
  };
  const send = (method, params = {}) => new Promise((done, fail) => {
    const id = ++last;
    const timer = setTimeout(() => fail(new Error(`${method}: no answer`)), ANSWER_MS);
    waiting.set(id, ({ error, result }) => {
      clearTimeout(timer);
      if (error) fail(new Error(`${method}: ${error.message}`));
      else done(result);
    });
    line.send(JSON.stringify({ id, method, params }));
  });
  /** Runs a function inside the page. It sees nothing of this file. */
  const run = async (work, ...words) => {
    const { result, exceptionDetails: wrong } = await send("Runtime.evaluate", {
      expression: `(${work})(...${JSON.stringify(words)})`, awaitPromise: true, returnByValue: true, userGesture: true,
    });
    if (wrong) throw new Error(`page: ${wrong.exception?.description ?? wrong.text}`);
    return result.value;
  };
  await send("Page.enable");
  await send("Emulation.setFocusEmulationEnabled", { enabled: true });

  return {
    run,
    async go(address) {
      await send("Page.navigate", { url: address });
      await until("the web page", () => run(() => document.readyState === "complete" && location.protocol === "https:").catch(() => false));
    },
    async picture(file) {
      const { data } = await send("Page.captureScreenshot", { format: "png" });
      writeFileSync(file, Buffer.from(data, "base64"));
    },
    async click({ x, y }) {
      const mouse = (type, more = {}) => send("Input.dispatchMouseEvent", { type, x, y, ...more });
      await mouse("mouseMoved");
      await mouse("mousePressed", { button: "left", buttons: 1, clickCount: 1 });
      await mouse("mouseReleased", { button: "left", buttons: 0, clickCount: 1 });
    },
    async type(text) {
      for (const key of text) {
        await send("Input.dispatchKeyEvent", { type: "keyDown", key, text: key });
        await send("Input.dispatchKeyEvent", { type: "keyUp", key });
      }
    },
    close() {
      line.close();
      program.kill();
    },
  };
}
