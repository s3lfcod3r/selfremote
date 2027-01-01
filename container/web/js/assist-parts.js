// What the other computer offers and answers, turned into something to show.
// Everything here comes from the other side and is checked first.
const MAX_SCREENS = 32;
const MAX_NAME = 120;
const KIB = 1024;
const UNITS = ["B", "KB", "MB", "GB", "TB", "PB"];
const MINUTE_S = 60, HOUR_S = 3600, DAY_S = 86_400;

const ANSWERS = {
  waiting: "Die Person wird gerade gefragt.",
  denied: "Die Person hat abgelehnt.",
  busy: "Es ist schon eine andere Frage offen.",
  failed: "Das hat nicht geklappt.",
  unsupported: "Das kann der andere Computer nicht.",
};
const DONE = {
  info: "",
  restart: "Der Computer startet neu. Sobald die Person sich angemeldet hat, wird sie wieder gefragt.",
  elevate: "Du hast jetzt Admin-Rechte.",
};
export const RESTARTING = DONE.restart;
export const isQuestion = (what) => Object.hasOwn(DONE, what ?? "");
/** The text for an answer, "" when there is nothing to say, null when it is unknown. */
export function answerText({ what, outcome } = {}) {
  if (!isQuestion(what)) return null;
  if (outcome === "done") return DONE[what];
  return Object.hasOwn(ANSWERS, outcome ?? "") ? ANSWERS[outcome] : null;
}
export const isCode = (number) => /^\d{9}$/.test(number ?? "");

const line = (text) => (typeof text === "string" ? text.replace(/\s+/g, " ").trim().slice(0, MAX_NAME) : "");
const count = (value) => (Number.isFinite(value) && value > 0 ? value : 0);

/** What the other program can do. Older ones never send this. */
export function readHost(message) {
  const screens = (Array.isArray(message.screens) ? message.screens : []).slice(0, MAX_SCREENS)
    .filter((s) => Number.isInteger(s?.id) && s.id >= 0)
    .map(({ id, name, width, height, is_main: isMain }) => ({ id, name: line(name), width: count(width), height: count(height), isMain: isMain === true }));
  return {
    canChat: message.can_chat === true, canDraw: message.can_draw === true, canInfo: message.can_info === true,
    canRestart: message.can_restart === true, canElevate: message.can_elevate === true, isElevated: message.is_elevated === true,
    screens, screen: message.screen,
  };
}

/** Title and small print of one screen. */
export function screenText({ name, width, height, isMain }, index) {
  const size = width && height ? `${width}\u00a0×\u00a0${height}` : "";
  return { title: `Bildschirm ${index + 1}`, more: [isMain && "Hauptbildschirm", name, size].filter(Boolean).join(", ") };
}

/** Sizes as Windows counts them, so that 16 GB of memory stay 16 GB. */
export function size(bytes) {
  let [value, unit] = [count(bytes), 0];
  while (value >= KIB && unit < UNITS.length - 1) [value, unit] = [value / KIB, unit + 1];
  return `${value.toLocaleString("de", { maximumFractionDigits: unit > 2 && value < 100 ? 1 : 0 })} ${UNITS[unit]}`;
}
export function runningTime(seconds) {
  const s = count(seconds);
  const [days, hours, minutes] = [Math.floor(s / DAY_S), Math.floor((s % DAY_S) / HOUR_S), Math.floor((s % HOUR_S) / MINUTE_S)];
  if (days) return `${days} ${days === 1 ? "Tag" : "Tage"}, ${hours} Std.`;
  return hours ? `${hours} Std. ${minutes} Min.` : `${minutes} Min.`;
}
const freeOf = (free, total) => `${size(free)} frei von ${size(total)}`;

/** The facts about the other computer as pairs of name and text, only those it knows. */
export function factRows(facts) {
  const disks = (Array.isArray(facts?.disks) ? facts.disks : []).slice(0, MAX_SCREENS);
  return [
    ["System", line(facts?.system)],
    ["Name", line(facts?.computer)],
    ["Prozessor", line(facts?.processor)],
    ["Arbeitsspeicher", count(facts?.memory_bytes) && freeOf(facts.memory_free_bytes, facts.memory_bytes)],
    ...disks.map((d) => [`Laufwerk ${line(d?.name)}`.trim(), count(d?.total_bytes) && freeOf(d.free_bytes, d.total_bytes)]),
    ["Läuft seit", count(facts?.running_s) && runningTime(facts.running_s)],
  ].filter(([, text]) => text);
}

export function photoName(at) {
  const two = (n) => String(n).padStart(2, "0");
  return `SelfRemote-${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}-${two(at.getHours())}${two(at.getMinutes())}${two(at.getSeconds())}.png`;
}
