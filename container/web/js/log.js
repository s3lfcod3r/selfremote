// The log a person can save and send when something goes wrong. It lives in
// memory only, and nothing but fixed words and numbers gets in.
import { t } from "./i18n.js";
const MAX_LINES = 2000;
const WORDS = new Set([
  "search", "not found", "asked", "connected", "waiting again", "back again", "ended", "lost", "blocked", "cancelled", "closed",
  "way direct", "way server", "way none", "answer missing", "answer back", "picture", "no picture", "control on", "control off",
  "hevc not possible", "crash", "restart", "gone",
  "consent-denied", "consent-timeout", "consent-busy", "no-answer", "unsupported",
  "ice_timeout", "ice_failed", "ice_disconnected", "dc_closed", "host_no_answer", "init_error", "relay_only",
]);
const NUMBERS = new Set(["fps", "width", "height", "kbps", "rtt", "seconds", "line"]);
const KINDS = new Set(["Error", "TypeError", "RangeError", "ReferenceError", "SyntaxError", "DOMException"]);

const two = (n, length = 2) => String(n).padStart(length, "0");
const day = (at) => `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`;
const time = (at) => `${two(at.getHours())}:${two(at.getMinutes())}:${two(at.getSeconds())}`;
function zone(at) {
  const minutes = -at.getTimezoneOffset();
  const size = Math.abs(minutes);
  return `${minutes < 0 ? "-" : "+"}${two(Math.floor(size / 60))}:${two(size % 60)}`;
}

/** Name and main version of the browser and the kind of system, nothing else of the long line it sends. */
export function systemText(agent) {
  const [, name, version] = /(Edg|OPR|Firefox)\/(\d+)/.exec(agent) ?? /(Chrome)\/(\d+)/.exec(agent) ?? /(Version)\/(\d+)/.exec(agent) ?? [];
  const browser = { Edg: "Edge", OPR: "Opera", Version: "Safari" }[name] ?? name ?? "browser";
  const os = ["Android", "iPhone", "iPad", "Windows", "Mac OS", "Linux"].find((part) => agent.includes(part)) ?? "other";
  return `${browser} ${version ?? 0} on ${os}`;
}

export class SessionLog {
  #lines = [];
  #now;
  constructor(now = () => new Date()) {
    this.#now = now;
  }
  /** Anything that is not on the lists becomes "other". */
  note(word, numbers = {}) {
    const at = this.#now();
    const values = Object.entries(numbers).filter(([name]) => NUMBERS.has(name)).map(([name, value]) => ` ${name}=${Math.round(Number(value)) || 0}`);
    this.#lines.push(`${day(at)} ${time(at)}.${two(at.getMilliseconds(), 3)} ${WORDS.has(word) ? word : "other"}${values.join("")}`);
    if (this.#lines.length > MAX_LINES) this.#lines.shift();
  }
  crash(error, line) {
    this.note("crash", { line });
    if (KINDS.has(error?.name)) this.#lines.push(`  kind=${error.name}`);
  }
  text({ version, agent, language }) {
    const at = this.#now();
    const safe = (value, pattern) => (pattern.test(value ?? "") ? value : "unknown");
    return ["SelfRemote log 1", `program: web ${safe(version, /^\d{1,4}\.\d{1,4}\.\d{1,4}$/)}`, `system: ${systemText(agent ?? "")}`,
      `language: ${safe(language, /^[a-z]{2}(-[A-Z]{2})?$/)}`, `saved: ${day(at)}T${time(at)}${zone(at)}`, "---", ...this.#lines, ""].join("\n");
  }
  fileName() {
    const at = this.#now();
    return `${t("SelfRemote-Protokoll")}-web-${day(at)}-${two(at.getHours())}${two(at.getMinutes())}.txt`;
  }
}
export const log = new SessionLog();

export function saveLog(version) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([log.text({ version, agent: navigator.userAgent, language: navigator.language })], { type: "text/plain" }));
  link.download = log.fileName();
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
}
export const SAVED = t("Protokoll gespeichert. Bildschirminhalte, Passwörter und Namen stehen nicht darin.");
