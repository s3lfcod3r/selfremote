// The two people talking to each other. Everybody switches on only the own
// microphone; the other one can neither be switched on nor asked for from here.
import { t } from "./i18n.js";
import { decode, encode } from "./mulaw.js";

const RATE = 16_000;
const LOUD = 0.012; // above this somebody is speaking
const KEEP_MS = 600; // pauses between words belong to the speech
const ECHO_MS = 900; // the way there and back
const START_S = 0.08; // evens out a line that is not steady
const LATE_S = 0.4;
const OTHER = { old: 0, off: 1, on: 2 };
const SETTINGS = { audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true, channelCount: 1 } };

const loudness = (samples) => Math.sqrt(samples.reduce((sum, s) => sum + s * s, 0) / samples.length);

export class Voice {
  isOn = false;
  #o; // { send, onChange }
  #other = null;
  #speaker = null;
  #microphone = null; // { stream, context }
  #playAt = 0;
  #lastLoud = -Infinity;
  #isClosed = false;

  constructor(options) {
    this.#o = options;
  }
  get isTalking() {
    return this.isOn && performance.now() - this.#lastLoud < ECHO_MS;
  }
  get text() {
    if (this.isOn) return this.#other === OTHER.on ? t("Ihr könnt miteinander sprechen") : t("Du wirst gehört, das andere Mikrofon ist aus");
    return this.#other === OTHER.on ? t("Das andere Mikrofon ist an, deins ist aus") : "";
  }
  setOther(state) {
    if (state === this.#other) return;
    this.#other = state;
    this.#o.onChange();
  }

  /** Switches the own microphone. Returns what went wrong, if anything. */
  async toggle() {
    if (this.isOn) {
      this.#stopMicrophone();
      this.#o.onChange();
      return "";
    }
    if (!this.#other) return t("Das Hilfe-Programm auf dem anderen Gerät ist noch zu alt zum Sprechen.");
    try {
      await this.#startMicrophone();
    } catch (error) {
      this.#stopMicrophone();
      return error.name === "NotAllowedError" ? t("Der Browser darf dein Mikrofon nicht benutzen. Erlaube es beim Symbol neben der Adresse.")
        : t("Es wurde kein Mikrofon gefunden.");
    }
    this.#o.onChange();
    return "";
  }
  async #startMicrophone() {
    const stream = await navigator.mediaDevices.getUserMedia(SETTINGS);
    const context = new AudioContext({ sampleRate: RATE });
    this.#microphone = { stream, context };
    await context.audioWorklet.addModule("/js/voice-worklet.js");
    // The session may have ended while the browser was asking.
    if (this.#isClosed) return this.#stopMicrophone();
    const node = new AudioWorkletNode(context, "microphone", { numberOfOutputs: 0 });
    node.port.onmessage = ({ data }) => this.#say(data);
    context.createMediaStreamSource(stream).connect(node);
    this.isOn = true;
  }
  #stopMicrophone() {
    this.isOn = false;
    this.#microphone?.stream.getTracks().forEach((track) => track.stop());
    this.#microphone?.context.close();
    this.#microphone = null;
  }
  #say(samples) {
    if (!this.isOn) return;
    const now = performance.now();
    if (loudness(samples) > LOUD) this.#lastLoud = now;
    if (now - this.#lastLoud > KEEP_MS) return;
    this.#o.send({ type: "voice", data_b64: btoa(String.fromCharCode(...encode(samples))) });
  }

  /** Plays what the other person says. */
  play(base64) {
    const samples = decode(Uint8Array.from(atob(base64 ?? ""), (c) => c.charCodeAt(0)));
    if (!samples.length || this.#isClosed) return;
    const context = (this.#speaker ??= new AudioContext({ sampleRate: RATE, latencyHint: "interactive" }));
    if (context.state === "suspended") context.resume().catch(() => {});
    const now = context.currentTime;
    if (this.#playAt - now > LATE_S) return;
    if (this.#playAt < now) this.#playAt = now + START_S;
    const buffer = context.createBuffer(1, samples.length, RATE);
    buffer.copyToChannel(samples, 0);
    const source = context.createBufferSource();
    source.buffer = buffer;
    source.connect(context.destination);
    source.start(this.#playAt);
    this.#playAt += buffer.duration;
  }
  close() {
    this.#isClosed = true;
    this.#stopMicrophone();
    this.#speaker?.close();
    this.#speaker = null;
  }
}
