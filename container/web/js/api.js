// Calls to the own server.
import { t } from "./i18n.js";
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
  offline: t("Der Server antwortet nicht. Läuft der Container?"),
  password: t("Das Passwort stimmt nicht."),
  "password length": t("Das Passwort braucht mindestens 12 Zeichen."),
  repeat: t("Die beiden Passwörter sind verschieden."),
  "too many": t("Zu viele Versuche. Bitte warte eine Minute."),
  key: t("Das hat nicht geklappt. Lade die Seite neu und versuche es noch einmal."),
  certificate: t("Der Server hat die Freischaltung abgelehnt. Lade die Seite neu und versuche es noch einmal."),
  list: t("Die Sperrliste wurde nicht angenommen. Lade die Seite neu und versuche es noch einmal."),
  address: t("Das ist keine gültige Adresse. Beispiel: remote.meine-domain.de"),
  imprint: t("Der Link zum Impressum muss mit https:// anfangen."),
  "no address": t("Trage zuerst in den Einstellungen deine Adresse ein."),
  "device id": t("Das ist keine Gerätekennung. Kopiere sie im Admin-Programm."),
  login: t("Bitte melde dich neu an."),
};
export const textOf = (error) => error instanceof KeyFileError ? error.message
  : TEXTS[error instanceof ApiError ? error.message : ""] ?? t("Das hat nicht geklappt. Bitte versuche es noch einmal.");
