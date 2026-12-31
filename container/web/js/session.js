// One connection to another computer: picture, sound, mouse, keyboard, files
// and terminal.
import { tell } from "./api.js";
import { FilesPanel } from "./files-panel.js";
import { RemoteInput } from "./input.js";
import { answerTimes, currentFps, detourText, isSilent, isUnsteady } from "./line.js";
import { log } from "./log.js";
import { html, icon } from "./markup.js";
import { probeHevcWebCodecsSupport, RemoteAudioPlayer, WindowVideoDecoder } from "./media.js";
import { isPicture, takePicture } from "./pictures.js";
import { keepScreenOn, qualityMessage, readQuality, saveQuality } from "./settings.js";
import { splitter } from "./splitter.js";
import { TerminalPanel } from "./terminal-panel.js";
import { BrowserClient } from "./transport.js";
import { Voice } from "./voice.js";
import { DESKTOP_WINDOW, RemoteWindows } from "./windows.js";

const CODEC = { h264: 1, hevc: 2 };
const MAX_FPS = 60;
const ANSWER_MS = 25_000; // until the other computer reacts at all
const REPORT_MS = 30_000;
const STATE_MS = 2_000;
const PICTURE_LOG_S = 5;
const RESUME_MS = 120_000; // the other computer waits just as long
const RETRY_MS = [500, 1000, 2000, 4000];
const MAX_CLIPBOARD_LEN = 1024 * 1024;
const REASONS = ["consent-denied", "consent-timeout", "consent-busy"];
const CURSORS = {
  arrow: "default", ibeam: "text", pointing_hand: "pointer", resize_lr: "ew-resize", resize_ud: "ns-resize",
  open_hand: "grab", closed_hand: "grabbing", crosshair: "crosshair",
};
const LINKS = { p2p_lan: "Direkt verbunden", p2p_wan: "Direkt verbunden", relay: "Über deinen Server" };

export const watchOnlyText = (os) => /android/i.test(os ?? "")
  ? "Du kannst gerade nur zusehen. Auf dem anderen Gerät ist das Bedienen noch nicht eingeschaltet: dort „SelfRemote Hilfe“ öffnen und den Schritten folgen."
  : "Du kannst gerade nur zusehen. Die andere Person hat das Steuern nicht erlaubt und kann es im Hilfe-Programm einschalten.";

export class SessionError extends Error {}

const tool = (action, sign, label, on) =>
  html`<button class="t" data-s="${action}" aria-label="${label}" title="${label}" aria-pressed="${String(Boolean(on))}">${icon(sign)}<span>${label}</span></button>`;

export class Session {
  isOpen = false;
  onAsk = () => {};
  onEnd = () => {};
  #id = crypto.randomUUID().replaceAll("-", "");
  #options;
  #client;
  #decoder = null;
  #sound = new RemoteAudioPlayer();
  #hasSound = true;
  #timers = [];
  #listeners = new AbortController();
  #startedAt = 0;
  #isOver = false;
  #window = DESKTOP_WINDOW;
  #own = null;
  #link = null;
  #times = [];
  #host = {};
  #box = null;
  #hevc = false;

  constructor(options) {
    this.#options = options;
    this.#client = this.#newClient();
  }
  /** What an old line still reports must not disturb the new one. */
  #newClient() {
    const client = new BrowserClient({
      onStatus: (status) => {
        if (status !== "awaiting-consent" || this.isOpen) return;
        clearTimeout(this.#answerTimer);
        log.note("asked");
        this.onAsk();
      },
      onDisconnected: (detail) => {
        if (client !== this.#client) return;
        if (detail === "closed" || !this.isOpen) return this.end("lost");
        this.#resume();
      },
      onTelemetry: (link) => client === this.#client && this.#showLink(link),
      onTransportUpgraded: () => this.#send({ type: "request_keyframe", window_id: this.#window }),
      onRelayFallback: () => this.isOpen && this.#send({ type: "request_keyframe", window_id: this.#window }),
      onVideoFrame: (codec, flags, id, at, width, height, data) => {
        if (this.windows?.decode(codec, flags, id, at, width, height, data)) return;
        this.#window = id;
        this.#decoder?.decodePacket(codec, flags, at, width, height, data);
      },
      onAudioFrame: (...packet) =>
        // The speakers over there also play what is said here. Without this it would come back as an echo.
        this.#hasSound && !this.voice?.isTalking && this.#sound.enqueuePacket(...packet),
      onControlEvent: (event) => this.#receive(event),
    });
    return client;
  }
  #answerTimer;
  #send = (message) => this.#client.sendControl(message);

  #deviceName = "";
  async connect(deviceName) {
    this.#deviceName = deviceName;
    if (typeof VideoDecoder === "undefined") throw new SessionError("unsupported");
    this.#hevc = await probeHevcWebCodecsSupport().catch(() => false);
    const silence = new Promise((_, fail) => {
      this.#answerTimer = setTimeout(() => fail(new SessionError("no-answer")), ANSWER_MS);
    });
    try {
      this.#host = await Promise.race([silence, this.#dial(this.#client)]);
    } catch (error) {
      this.#client.close();
      if (error instanceof SessionError) throw error;
      const text = String(error?.message ?? error);
      throw new SessionError(REASONS.find((reason) => text.includes(reason)) ?? "no-answer");
    } finally {
      clearTimeout(this.#answerTimer);
    }
  }

  #dial(client) {
    const { device, target } = this.#options;
    return client.connect({
      endpointId: target, relayUrl: `${location.origin}/`, cert: device.cert, secretKeyHex: device.secret,
      deviceId: `browser-${device.key.slice(0, 16)}`, deviceName: this.#deviceName,
    });
  }

  /** The line broke. The other computer lets this device back in for a short time without asking again. */
  async #resume() {
    const lostAt = Date.now();
    log.note("waiting again");
    this.#showWaiting("Verbindung unterbrochen, wird wiederhergestellt");
    this.#showLink(null);
    this.input.releaseAll();
    this.files.interrupt();
    this.terminal.interrupt();
    for (let i = 0; Date.now() - lostAt < RESUME_MS; i++) {
      await this.#pause(RETRY_MS[Math.min(i, RETRY_MS.length - 1)]);
      if (this.#isOver) return;
      const client = (this.#client = this.#newClient());
      let timer;
      try {
        const silence = new Promise((_, fail) => (timer = setTimeout(() => fail(new Error("no-answer")), ANSWER_MS)));
        await Promise.race([silence, this.#dial(client)]);
        if (this.#isOver) return client.close();
        return this.#startAgain();
      } catch (error) {
        client.close();
        // An older help program, or the person has ended the session.
        if (REASONS.some((reason) => String(error?.message ?? error).includes(reason))) return this.end("lost");
      } finally {
        clearTimeout(timer);
      }
    }
    this.end("lost");
  }
  /** Ends early when the page is looked at again or the network is back. */
  #pause(ms) {
    return new Promise((done) => {
      const early = new AbortController();
      const finish = () => {
        clearTimeout(timer);
        early.abort();
        done();
      };
      const timer = setTimeout(finish, ms);
      window.addEventListener("online", finish, { signal: early.signal });
      document.addEventListener("visibilitychange", () => document.visibilityState === "visible" && finish(), { signal: early.signal });
    });
  }
  #startAgain() {
    log.note("back again");
    this.windows.closeMenus();
    this.windows.start();
    this.#send({ type: "audio_control", enabled: this.#hasSound, mute_host: false });
  }
  #showWaiting(text) {
    const waiting = this.#box.querySelector(".leer");
    waiting.querySelector("span").textContent = text;
    waiting.hidden = false;
  }

  /** Shows the other computer inside `box`. */
  open(box) {
    this.isOpen = true;
    log.note("connected");
    this.#startedAt = Date.now();
    this.#box = box;
    const { name } = this.#options;
    const isAndroid = /android/i.test(this.#host.os ?? "");
    box.innerHTML = String(html`<div class="ses"><div class="tools"><span class="wer">${name}</span><span class="grow"></span>
      ${tool("sound", "vol", "Ton", true)}${tool("voice", "mic", "Sprechen")}${tool("files", "file", "Dateien")}${!isAndroid && tool("terminal", "term", "Befehlszeile")}${!isAndroid && tool("windows", "win", "Fenster")}${tool("keys", "kb", "Tasten und Bild")}${"documentPictureInPicture" in window && tool("detach", "out", "Ablösen")}${tool("full", "full", "Vollbild")}<button class="btn bad" data-s="end">Trennen</button></div>
      <p class="nur-sehen" role="status" hidden></p>
      <div class="sb"><div class="vp"><canvas class="screen" tabindex="-1" aria-label="Bildschirm von ${name}"></canvas><textarea class="keys" aria-label="Eingabe für ${name}" autocapitalize="off" autocomplete="off" autocorrect="off" spellcheck="false"></textarea>
      <svg class="zeiger nur-touch" viewBox="0 0 24 24" aria-hidden="true" hidden><path class="pfeil" d="M1 1v17l4.4-4 3 6.6 3-1.4-3-6.4H14.5Z"/><path class="strich" d="M-4 -9h8M-4 9h8M0-9V9"/></svg>
      <div class="leer"><i class="spin"></i><span>Warte auf das Bild</span></div><div class="menu" hidden></div><div class="menu fenster" hidden></div></div><div class="teiler" role="separator" aria-orientation="vertical" aria-label="Breite der Befehlszeile" tabindex="0" hidden></div><div class="term" hidden></div><section class="dateien" aria-label="Dateien" hidden></section></div><div class="leiste nur-touch" role="toolbar" aria-label="Sondertasten" hidden></div>
      <div class="stat"><span class="row"><i class="dot warn"></i><span data-link>Verbindung wird aufgebaut</span></span><span data-detour></span><span data-voice role="status"></span><span class="num" data-time>00:00</span><span class="num weg" data-fps></span><span class="num weg" data-size></span><span class="num weg" data-rtt></span><span class="grow"></span><button class="link" data-s="log">Protokoll speichern</button></div></div>`);
    // Everything of the session, also while it is in a window of its own.
    box = this.#box = box.querySelector(".ses");
    const canvas = box.querySelector("canvas");
    this.windows = new RemoteWindows({
      menu: box.querySelector(".fenster"), view: box.querySelector(".vp"), canvas, send: this.#send, toast: this.#options.toast,
      signal: this.#listeners.signal, size: () => [this.#decoder.logicalWidth, this.#decoder.logicalHeight],
      start: (app, id) => {
        this.input?.releaseAll();
        this.#decoder?.close();
        this.#window = id;
        this.#startPicture(canvas, app, id);
      },
    });
    this.windows.start();
    this.input = new RemoteInput({
      canvas, pointer: box.querySelector(".zeiger"), field: box.querySelector(".keys"), bar: box.querySelector(".leiste"), menu: box.querySelector(".menu"), isAndroid, send: this.#send,
      setQuality: (id) => {
        saveQuality(id);
        this.#sendQuality();
      },
      closeMenu: () => {
        box.querySelector(".menu").hidden = true;
        box.querySelector("[data-s=keys]").setAttribute("aria-pressed", "false");
      },
      windowId: () => this.#window, menuAt: (at) => this.windows.menuAt(at), size: () => [this.#decoder.logicalWidth, this.#decoder.logicalHeight],
    });
    const { toast } = this.#options;
    this.files = new FilesPanel({ box: box.querySelector(".dateien"), name, client: { sendFileTransfer: (...file) => this.#client.sendFileTransfer(...file) }, send: this.#send, toast });
    this.terminal = new TerminalPanel({ box: box.querySelector(".term"), send: this.#send });
    this.voice = new Voice({ send: this.#send, onChange: () => this.#showVoice() });
    splitter(box.querySelector(".teiler"), box.querySelector(".sb"));
    box.addEventListener("click", this.#onTool, { signal: this.#listeners.signal });
    // Closing the page is a goodbye, switching to another app is not.
    window.addEventListener("pagehide", (e) => !e.persisted && this.end("ended"), { signal: this.#listeners.signal });
    keepScreenOn(this.#listeners.signal);
    this.#sound.setEnabled(true);
    this.#send({ type: "audio_control", enabled: true, mute_host: false });
    this.#timers = [setInterval(() => this.#showNumbers(), 1000), setInterval(() => this.#report(false), REPORT_MS),
      setInterval(() => this.#send({ type: "ask_host_state" }), STATE_MS)];
    this.#showLink(this.#link);
    this.#report(false);
    this.input.focus();
  }

  #startPicture(canvas, app, id) {
    const paint = canvas.getContext("2d", { desynchronized: true });
    const waiting = this.#box.querySelector(".leer");
    const show = (_, frame) => {
      if (canvas.width !== frame.displayWidth || canvas.height !== frame.displayHeight) {
        canvas.width = frame.displayWidth;
        canvas.height = frame.displayHeight;
        this.input?.onPictureSize();
        this.windows.place();
      }
      paint.drawImage(frame, 0, 0);
      frame.close();
      waiting.hidden = true;
    };
    this.#decoder = new WindowVideoDecoder(id, show,
      () => this.#send({ type: "request_keyframe", window_id: this.#window }),
      () => {
        this.#hevc = false;
        log.note("hevc not possible");
        this.#sendQuality();
      });
    this.#sendQuality();
    this.#send({
      type: "start_session", bundle_id: app, window_id: id, max_fps: MAX_FPS,
      codec: this.#hevc ? CODEC.hevc : CODEC.h264,
    });
  }

  #sendQuality() {
    this.#send(qualityMessage(readQuality(), this.#hevc));
  }

  #receive(event) {
    if (!this.isOpen || this.files.receive(event) || this.terminal.receive(event)) return;
    if (event.type === "clipboard_sync" && event.clip_kind === 0 && event.text && event.text.length <= MAX_CLIPBOARD_LEN) {
      navigator.clipboard.writeText(event.text).catch(() => {});
    }
    if (event.type === "clipboard_sync" && isPicture(event)) takePicture(event).catch(() => {});
    this.windows.receive(event);
    if (event.type === "cursor") this.#showCursor(event);
    if (event.type === "host_state") {
      this.#showControl(event.can_control);
      this.voice.setOther(event.voice);
    }
    if (event.type === "voice") this.voice.play(event.data_b64);
    if (event.type === "start_session_resp" && !event.ok) {
      log.note("no picture");
      this.#options.toast("Der andere Computer zeigt kein Bild");
    }
  }
  /** Older help programs always say yes. */
  #showControl(isAllowed) {
    const hint = this.#box.querySelector(".nur-sehen");
    if (hint.hidden === isAllowed) return;
    hint.hidden = isAllowed;
    log.note(isAllowed ? "control on" : "control off");
    hint.textContent = isAllowed ? "" : watchOnlyText(this.#host.os);
  }
  #showVoice() {
    this.#box.querySelector("[data-s=voice]").setAttribute("aria-pressed", String(this.voice.isOn));
    this.#box.querySelector("[data-voice]").textContent = this.voice.text;
  }
  #showCursor({ kind, png_b64: png, hotspot_x: x, hotspot_y: y }) {
    this.input?.showCursor(kind);
    const isPicture = kind === "custom" && /^[A-Za-z0-9+/=]+$/.test(png ?? "");
    this.#box.querySelector("canvas").style.cursor = isPicture
      ? `url(data:image/png;base64,${png}) ${Math.round(x) || 0} ${Math.round(y) || 0}, auto` : CURSORS[kind] ?? "default";
  }

  get #fps() { return currentFps(this.#decoder?.fps ?? 0, this.#decoder?.lastOutputAt ?? 0, performance.now()); }
  #way = "";
  #wasQuiet = false;
  #noteLink(link) {
    const way = !LINKS[link?.mode] ? "way none" : link.mode === "relay" ? "way server" : "way direct";
    const now = way + (way === "way server" ? link.diagReason ?? "" : "");
    if (now === this.#way) return;
    this.#way = now;
    log.note(way, { rtt: link?.rttMs });
    if (way === "way server" && link.diagReason) log.note(link.diagReason);
  }
  #showLink(link) {
    this.#link = link;
    this.#noteLink(link);
    this.#times = answerTimes(this.#times, link?.rttMs, this.#fps);
    if (!this.isOpen) return;
    this.#showState();
  }
  #showState() {
    const link = this.#link;
    const isQuiet = isSilent(this.#client?.answerAt ?? 0, this.#decoder?.lastOutputAt ?? 0, performance.now());
    if (isQuiet !== this.#wasQuiet) log.note(isQuiet ? "answer missing" : "answer back");
    this.#wasQuiet = isQuiet;
    const isShaky = isQuiet || isUnsteady(this.#times);
    this.#box.querySelector("[data-link]").textContent = !LINKS[link?.mode] ? "Verbindung wird aufgebaut"
      : isQuiet ? "Gerät antwortet gerade nicht, Bild steht" : LINKS[link.mode] + (isShaky ? ", Leitung schwankt" : "");
    this.#box.querySelector("[data-detour]").textContent = detourText(link);
    this.#box.querySelector(".stat .dot").className = `dot ${LINKS[link?.mode] && !isShaky ? "" : "warn"}`;
    this.#box.querySelector("[data-rtt]").textContent = link?.rttMs && !isQuiet ? `${link.rttMs} ms` : "";
  }
  #showNumbers() {
    const seconds = Math.floor((Date.now() - this.#startedAt) / 1000);
    const two = (n) => String(n).padStart(2, "0");
    const canvas = this.#box.querySelector("canvas");
    const put = (name, text) => (this.#box.querySelector(`[data-${name}]`).textContent = text);
    put("time", `${two(Math.floor(seconds / 60))}:${two(seconds % 60)}`);
    if (seconds % PICTURE_LOG_S === 0 && this.#fps) log.note("picture", { fps: this.#fps, width: canvas.width, height: canvas.height, rtt: this.#link?.rttMs });
    put("fps", `${Math.round(this.#fps)} Bilder/s`);
    this.#showState();
    put("size", this.#box.querySelector(".leer").hidden ? `${canvas.width} × ${canvas.height}` : "");
  }

  #onTool = async ({ target }) => {
    const button = target.closest("[data-s]");
    if (!button) return;
    const toggle = (element) => {
      element.hidden = !element.hidden;
      button.setAttribute("aria-pressed", String(!element.hidden));
      return !element.hidden;
    };
    const find = (selector) => this.#box.querySelector(selector);
    switch (button.dataset.s) {
      case "end": return this.end("ended");
      case "log": return this.#options.saveLog();
      case "sound":
        this.#hasSound = !this.#hasSound;
        this.#sound.setEnabled(this.#hasSound);
        this.#send({ type: "audio_control", enabled: this.#hasSound, mute_host: false });
        button.setAttribute("aria-pressed", String(this.#hasSound));
        break;
      case "voice": {
        const problem = await this.voice.toggle();
        if (problem) this.#options.toast(problem);
        break;
      }
      case "files": {
        const isOpen = toggle(find(".dateien"));
        find(".tools [data-s=files]").setAttribute("aria-pressed", String(isOpen));
        if (isOpen) return this.files.open();
        break;
      }
      case "terminal":
        find(".teiler").hidden = !find(".term").hidden;
        if (toggle(find(".term"))) return this.terminal.open();
        break;
      case "keys":
        find(".fenster").hidden = true;
        return toggle(find(".menu"));
      case "windows":
        find(".menu").hidden = true;
        if (toggle(find(".fenster"))) this.windows.open();
        return;
      case "detach": await this.#detach(); break;
      case "full": await this.#fullScreen(); break;
      default: return;
    }
    this.input.focus();
  };
  /** Moves the session into a window of its own that stays in front, and back when it is closed. */
  async #detach() {
    if (this.#own) return this.#own.close();
    const home = this.#box.parentElement;
    try {
      const { width, height } = this.#box.getBoundingClientRect();
      const own = (this.#own = await documentPictureInPicture.requestWindow({ width: Math.round(width * 0.7), height: Math.round(height * 0.7) }));
      if (this.#isOver) return own.close();
      for (const { name, value } of document.documentElement.attributes) own.document.documentElement.setAttribute(name, value);
      for (const link of document.querySelectorAll("link[rel=stylesheet]")) own.document.head.append(link.cloneNode());
      own.document.title = this.#options.name;
      own.document.body.className = "abgeloest";
      own.document.body.append(this.#box);
      const settle = () => {
        this.input?.onPictureSize();
        this.windows.place();
      };
      own.addEventListener("resize", settle);
      own.addEventListener("pagehide", () => {
        this.#own = null;
        if (this.#isOver) return;
        this.input.releaseAll();
        home.append(this.#box);
        settle();
      });
    } catch {
      this.#own = null;
      this.#options.toast("Der Browser erlaubt kein eigenes Fenster");
    }
  }
  async #fullScreen() {
    if (document.fullscreenElement) return document.exitFullscreen();
    try {
      await this.#box.requestFullscreen();
      // Lets keys like Alt+Tab through where the browser can do that.
      await navigator.keyboard?.lock?.();
    } catch {
      this.#options.toast("Der Browser erlaubt kein Vollbild");
    }
  }

  async #report(over) {
    const { device, code, name } = this.#options;
    const direct = Boolean(this.#link?.p2pActive);
    try {
      const answer = await tell("help", { id: this.#id, admin: device.key, code, name, direct, over });
      if (!over && !answer.allowed) this.end("blocked");
    } catch (error) {
      if (!over && error.message === "login") this.end("blocked");
    }
  }

  end(reason) {
    if (this.#isOver) return;
    this.#isOver = true;
    log.note(reason, { seconds: this.isOpen ? (Date.now() - this.#startedAt) / 1000 : 0 });
    clearTimeout(this.#answerTimer);
    if (this.isOpen) this.#report(true);
    this.#own?.close();
    this.windows?.closeMenus();
    this.input?.close();
    this.terminal?.close();
    this.files?.close();
    this.voice?.close();
    this.#client.close();
    this.#decoder?.close();
    this.#sound.close();
    this.#timers.forEach(clearInterval);
    this.#listeners.abort();
    if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
    if (!this.isOpen) return;
    this.isOpen = false;
    this.onEnd({ reason, seconds: (Date.now() - this.#startedAt) / 1000 });
  }
}
