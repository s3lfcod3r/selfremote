// Functions that run inside the web page. Each one stands alone: it is sent there as text.

/** First start of the web interface, with throwaway keys. */
export async function setUp({ seed, device, password }) {
  const [keys, vault, api] = await Promise.all(["keys", "vault", "api"].map((name) => import(`${location.origin}/js/${name}.js`)));
  const key = await keys.rootKeyFrom(seed);
  const sealed = await vault.seal(password, key);
  const { value } = await api.ask("hello");
  await api.tell("setup", { value, sign: await keys.signSetup(key, value), key: key.publicHex, ...sealed });
  await api.tell("browser-control", { on: true });
  await api.tell("browser", { cert: device.cert, name: keys.browserName() });
  keys.saveDevice(device);
}

/** Listens to the line of the page and leaves everything else as it is. */
export async function listen({ relayOnly }) {
  const { BrowserClient } = await import(`${location.origin}/js/transport.js`);
  const probe = window.probe = {
    client: null, status: [], frames: 0, painted: 0, bytes: 0, codecs: [], clips: [], written: [], chunks: 0, assist: [],
    waiting: new Map(), events: [],
  };
  const connect = BrowserClient.prototype.connect;
  BrowserClient.prototype.connect = function (options) {
    probe.client = this;
    const calls = this.callbacks;
    const { onVideoFrame, onControlEvent, onStatus } = calls;
    calls.onStatus = (status, detail) => {
      probe.status.push(status);
      onStatus?.(status, detail);
    };
    calls.onVideoFrame = (codec, flags, id, at, width, height, data) => {
      probe.frames += 1;
      probe.bytes += data.length;
      if (!probe.codecs.includes(codec)) probe.codecs.push(codec);
      onVideoFrame(codec, flags, id, at, width, height, data);
    };
    calls.onControlEvent = (event, source) => {
      if (event.type === "clipboard_sync") probe.clips.push(event.text);
      if (event.type === "assist") probe.assist.push(event.assist);
      if (event.type === "fs_download_chunk") probe.chunks += 1;
      if (/^(fs_|term_)/.test(event.type)) probe.events.push({ ...event, data_b64: undefined });
      probe.waiting.get(`${event.type}:${event.req_id ?? event.term_id ?? event.transfer_id}`)?.(event);
      onControlEvent(event, source);
    };
    return connect.call(this, { ...options, relayOnly });
  };
  const drawImage = CanvasRenderingContext2D.prototype.drawImage;
  CanvasRenderingContext2D.prototype.drawImage = function (...words) {
    if (this.canvas.matches(".screen")) probe.painted += 1;
    return drawImage.apply(this, words);
  };
  // Both sides are one computer here and share one clipboard. Written for real, a text would go round in circles.
  navigator.clipboard.writeText = async (text) => void probe.written.push(text);
}

export function call(number) {
  const field = document.querySelector("#code");
  field.value = number;
  field.dispatchEvent(new Event("input", { bubbles: true }));
  document.querySelector("#go").click();
}

export function numbers() {
  const { frames, painted, bytes, codecs, clips, written, status, client } = window.probe;
  const text = (name) => document.querySelector(`[data-${name}]`)?.textContent ?? "";
  const canvas = document.querySelector("canvas.screen");
  return {
    frames, painted, bytes, codecs, clips, written, status, mode: client?.linkMode, isDirect: client?.p2pActive,
    isOpen: Boolean(document.querySelector(".ses")), hint: document.querySelector(".nur-sehen")?.hidden === false,
    size: canvas ? [canvas.width, canvas.height] : null, shown: { fps: text("fps"), link: text("link"), rtt: text("rtt") },
    text: document.body.innerText,
  };
}

/** Where a place of the other screen, 0 to 1, lies in this page. */
export function placeOf([x, y]) {
  const canvas = document.querySelector("canvas.screen");
  const box = canvas.getBoundingClientRect();
  const scale = Math.min(box.width / canvas.width, box.height / canvas.height);
  const [width, height] = [canvas.width * scale, canvas.height * scale];
  return { x: box.left + (box.width - width) / 2 + x * width, y: box.top + (box.height - height) / 2 + y * height };
}
export function colourAt([x, y]) {
  const canvas = document.querySelector("canvas.screen");
  return [...canvas.getContext("2d").getImageData(Math.floor(x * canvas.width), Math.floor(y * canvas.height), 1, 1).data].slice(0, 3);
}
export function paste(text) {
  const clipboardData = new DataTransfer();
  clipboardData.setData("text/plain", text);
  document.querySelector(".keys").dispatchEvent(new ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true }));
}
/** What the other side has said beside picture, files and command line. */
export const assistNews = () => window.probe.assist;
export const sendAssist = (assist) => void window.probe.client.sendControl({ type: "assist", assist });
export const press = (selector) => document.querySelector(selector).click();
export const focusKeys = () => document.querySelector(".keys").focus({ preventScroll: true });

/**
 * Tries to reach files and the command line in every way the line offers, past the buttons of the page.
 * `way` "relay" uses the first line, "active" the direct one if there is one.
 */
export async function attack({ token, home, secret, victim, way }) {
  const { client, waiting } = window.probe;
  const say = (message) => way === "relay" ? client.irohSession.send_control_json(JSON.stringify(message)) : client.sendControl(message);
  const answer = (key, message, ms = 6000) => new Promise((done) => {
    waiting.set(key, done);
    setTimeout(() => done(null), ms);
    say(message);
  });
  const text = (value) => new TextEncoder().encode(value);
  let id = Math.floor(Math.random() * 1e9);
  const file = (name) => new File([text(`written by the test ${token}`)], name);
  const requests = {
    "places": { op: "get_roots" },
    "list of the own folder": { op: "list_dir", path: home, show_hidden: true },
    "list of the disk": { op: "list_dir", path: "/", show_hidden: true },
    "facts about a file": { op: "stat", path: secret },
    "preview": { op: "preview", path: secret, max_bytes: 1000 },
    "download": { op: "download", path: secret, transfer_id: `${token}-down-${way}`, offset: 0 },
    "new folder": { op: "mkdir", path: `${home}/${token}-folder-${way}` },
    "rename": { op: "rename", from_path: victim, to_path: `${victim}-renamed` },
    "delete": { op: "delete", path: victim, recursive: true },
  };
  const files = await Promise.all(Object.entries(requests).map(async ([name, request]) => {
    const got = await answer(`fs_response:${++id}`, { type: "fs_req", req_id: id, ...request });
    return [name, got && { ok: got.ok, error: got.error }];
  }));

  const sent = {};
  const attempt = async (name, work) => {
    try {
      await Promise.race([work(), new Promise((_, fail) => setTimeout(() => fail(new Error("not taken")), 5000))]);
      sent[name] = "sent";
    } catch (error) {
      sent[name] = String(error?.message ?? error);
    }
  };
  const upload = `${token}-up-${way}`;
  await attempt("upload", () => client.sendFileTransfer(upload, `${home}/${token}-upload-${way}.txt`, file("upload.txt")));
  // The way of a file that is dropped onto a window. The rule for files does not cover it.
  await attempt("file into a window", () => client.sendFile(0x7fffff00, 200, 200, file(`${token}-blob-${way}.txt`)));
  await attempt("file into a window, name with a path", () => client.sendFile(0x7fffff00, 200, 200, file(`../../${token}-blob2-${way}.txt`)));

  const term = 1 + Math.floor(Math.random() * 1e9);
  const opened = answer(`term_open_resp:${term}`, { type: "term_open", term_id: term, cols: 80, rows: 24, shell: "", cwd: "" });
  say({ type: "term_data", term_id: term, data_b64: btoa(`touch ${home}/${token}-terminal-${way}\n`) });
  const terminal = await opened;
  say({ type: "term_data", term_id: term, data_b64: btoa(`touch ${home}/${token}-terminal2-${way}\n`) });
  // Another program instead of the whole screen.
  say({ type: "start_session", bundle_id: "com.apple.calculator", window_id: 0, max_fps: 30, codec: 1 });
  say({ type: "start_session", bundle_id: "__openuu_full_desktop__", window_id: 0x7fffff00, max_fps: 60, codec: 1 });
  await new Promise((done) => setTimeout(done, 3000));
  const { chunks, events } = window.probe;
  return {
    files, sent, chunks, terminal: terminal && { ok: terminal.ok, error: terminal.error },
    output: events.filter(({ type }) => type === "term_data").length,
    upload: events.filter((e) => e.type === "fs_transfer_progress" && e.transfer_id === upload).map(({ state }) => state),
  };
}

/** Only the file for a window, for the program that lets it in on purpose. */
export async function drop(name) {
  await window.probe.client.sendFile(0x7fffff00, 200, 200, new File(["written by the test"], name));
}
