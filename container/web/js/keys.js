// Keys and signatures. The root key only leaves this page encrypted, see
// vault.js, or as the backup file. What stays in this browser is a key of its
// own together with a certificate that runs out.
import { t } from "./i18n.js";
const PKCS8_ED25519 = "302e020100300506032b657004220420";
const STORED = "device";
const DAY_MS = 24 * 60 * 60_000;
const HEX_64 = /^[0-9a-f]{64}$/;

export const toHex = (bytes) => Array.from(new Uint8Array(bytes), (b) => b.toString(16).padStart(2, "0")).join("");
export const fromHex = (hex) => Uint8Array.from(hex.match(/../g) ?? [], (pair) => parseInt(pair, 16));
const encode = (text) => new TextEncoder().encode(text);

// The clock of the server counts, the one of this device may be wrong.
let clockOffset = 0;
export const setServerTime = (time) => (clockOffset = time - Date.now());
const now = () => Date.now() + clockOffset;

export class KeyFileError extends Error {}

async function keyPair(seedHex) {
  const secret = await crypto.subtle.importKey("pkcs8", fromHex(PKCS8_ED25519 + seedHex), "Ed25519", true, ["sign"]);
  const { x } = await crypto.subtle.exportKey("jwk", secret);
  const raw = atob(x.replaceAll("-", "+").replaceAll("_", "/"));
  return {
    publicHex: toHex(Uint8Array.from(raw, (c) => c.charCodeAt(0))),
    sign: async (text) => toHex(await crypto.subtle.sign("Ed25519", secret, encode(text))),
  };
}

/** The root key. `seed` is its secret half. */
export async function rootKeyFrom(seed) {
  try {
    return { ...(await keyPair(seed)), seed };
  } catch {
    throw new KeyFileError(t("Dieser Browser ist zu alt. Nimm einen aktuellen Edge, Chrome oder Firefox."));
  }
}
export const newRootKey = () => rootKeyFrom(toHex(crypto.getRandomValues(new Uint8Array(32))));

/** Reads the backup file and checks that it belongs to this server. */
export async function openKeyFile(file, root) {
  const text = file.size < 1024 ? (await file.text()).trim().toLowerCase() : "";
  if (!HEX_64.test(text)) throw new KeyFileError(t("Das ist keine Sicherungsdatei."));
  const key = await rootKeyFrom(text);
  if (key.publicHex !== root) throw new KeyFileError(t("Diese Datei gehört zu einem anderen Server."));
  return key;
}

/** Saves the root key as a file, the only way out of a forgotten password. */
export function saveBackup(rootKey) {
  saveText(`${rootKey.seed}\n`, "selfremote-sicherung.key");
}
function saveText(text, name) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([text], { type: "application/octet-stream" }));
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
}

export const signSetup = (rootKey, value) => rootKey.sign(`selfremote-web-setup-v1:${value}`);

/** Gives this browser a new key and a certificate for some days. */
export async function newDevice(rootKey, days) {
  const secret = toHex(crypto.getRandomValues(new Uint8Array(32)));
  const { publicHex } = await keyPair(secret);
  return { secret, ...(await certificateFor(rootKey, publicHex, days)) };
}
async function certificateFor(rootKey, key, days) {
  const expires = Math.round(now()) + days * DAY_MS;
  return { key, expires, cert: `v1.${key}.${expires}.${await rootKey.sign(`selfremote-admin-v1:${key}:${expires}`)}` };
}

const PROGRAM_DAYS = 2 * 365;
/** The id an admin program shows, or null. */
export const deviceId = (text) => {
  const id = text.replace(/\s/g, "").toLowerCase();
  return HEX_64.test(id) ? id : null;
};
/** Saves the permission for one admin program. The file is useless on any other device. */
export async function savePermission(rootKey, key) {
  saveText(`${(await certificateFor(rootKey, key, PROGRAM_DAYS)).cert}\n`, "selfremote-freischaltung.key");
}
export const saveDevice = (device) => localStorage.setItem(STORED, JSON.stringify(device));
export const forgetDevice = () => localStorage.removeItem(STORED);
export function savedDevice() {
  try {
    const device = JSON.parse(localStorage.getItem(STORED));
    if (HEX_64.test(device.secret) && device.expires > now()) return device;
  } catch {
    // Nothing or something damaged is stored.
  }
  return null;
}

/** Signed list of blocked devices, newer than `current`. */
export async function newList(rootKey, current, keys) {
  const before = Number(current.split(".")[1]) || 0;
  const issued = Math.max(Math.round(now()), before + 1);
  const named = [...new Set(keys)].sort().join(",");
  return `v1.${issued}.${named}.${await rootKey.sign(`selfremote-revoked-v1:${issued}:${named}`)}`;
}

/** The device behind a number, or null. The service refuses strangers and unknown numbers alike. */
export async function findDevice(device, code) {
  const path = `/v1/resolve/${code}`;
  const time = Math.round(now());
  const hash = toHex(await crypto.subtle.digest("SHA-256", new Uint8Array()));
  const { sign } = await keyPair(device.secret);
  const answer = await fetch(path, {
    cache: "no-store",
    headers: {
      "X-SelfRemote-Cert": device.cert,
      "X-SelfRemote-Time": String(time),
      "X-SelfRemote-Sign": await sign(`selfremote-lookup-v1:${path}:${time}:${hash}`),
    },
  });
  if (answer.status === 401) return null;
  if (!answer.ok) throw new Error("server");
  return answer.json();
}

const BROWSERS = [["Edg/", "Edge"], ["OPR/", "Opera"], ["Firefox/", "Firefox"], ["Chrome/", "Chrome"], ["Safari/", "Safari"]];
const SYSTEMS = [["Android", "Android"], ["iPhone", "iPhone"], ["iPad", "iPad"], ["Windows", "Windows"], ["Mac OS", "Mac"], ["Linux", "Linux"]];
export function browserName() {
  const named = (list) => list.find(([mark]) => navigator.userAgent.includes(mark))?.[1];
  return `${named(BROWSERS) ?? "Browser"} (${named(SYSTEMS) ?? "unbekannt"})`;
}
