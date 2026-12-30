// Calls to the own server.
import { KeyFileError } from "./keys.js";

export class ApiError extends Error {}

async function call(method, name, body) {
  let answer;
  try {
    answer = await fetch(`/api/${name}`, {
      method, cache: "no-store", keepalive: name === "help",
      ...(body && { headers: { "content-type": "application/json" }, body: JSON.stringify(body) }),
    });
  } catch {
    throw new ApiError("offline");
  }
  const value = await answer.json().catch(() => ({}));
  if (!answer.ok) throw new ApiError(value.error ?? "internal");
  return value;
}
export const ask = (name) => call("GET", name);
export const tell = (name, body = {}) => call("POST", name, body);

const TEXTS = {
  offline: "Der Server antwortet nicht. Läuft der Container?",
  password: "Das Passwort stimmt nicht.",
  "password length": "Das Passwort braucht mindestens 12 Zeichen.",
  repeat: "Die beiden Passwörter sind verschieden.",
  "too many": "Zu viele Versuche. Bitte warte eine Minute.",
  key: "Das hat nicht geklappt. Lade die Seite neu und versuche es noch einmal.",
  certificate: "Der Server hat die Freischaltung abgelehnt. Lade die Seite neu und versuche es noch einmal.",
  list: "Die Sperrliste wurde nicht angenommen. Lade die Seite neu und versuche es noch einmal.",
  address: "Das ist keine gültige Adresse. Beispiel: remote.meine-domain.de",
  imprint: "Der Link zum Impressum muss mit https:// anfangen.",
  "no address": "Trage zuerst in den Einstellungen deine Adresse ein.",
  "device id": "Das ist keine Gerätekennung. Kopiere sie im Admin-Programm.",
  login: "Bitte melde dich neu an.",
};
export const textOf = (error) => error instanceof KeyFileError ? error.message
  : TEXTS[error instanceof ApiError ? error.message : ""] ?? "Das hat nicht geklappt. Bitte versuche es noch einmal.";
