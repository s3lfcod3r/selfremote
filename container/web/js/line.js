// How even the line is, told from how long its answers take.
import { t } from "./i18n.js";
const RTT_SAMPLES = 20;
const RTT_ENOUGH = 8;
const RTT_SPREAD_MS = 35;
const MOVING_FPS = 2;
const STILL_MS = 2000;
const SILENT_MS = 3500; // the page asks every two seconds

const DETOURS = {
  ice_timeout: t("Kein direkter Weg gefunden, wird weiter gesucht"),
  ice_failed: t("Direkte Verbindung abgerissen, wird neu gesucht"),
  ice_disconnected: t("Direkte Verbindung abgerissen, wird neu gesucht"),
  dc_closed: t("Direkte Verbindung abgerissen, wird neu gesucht"),
  host_no_answer: t("Das Gerät hat auf den direkten Weg nicht geantwortet"),
  unsupported: t("Dieser Browser kann keine direkte Verbindung"),
};
/** Why the picture goes over the server. */
export const detourText = (link) => (link?.mode === "relay" && DETOURS[link.diagReason]) || "";

/**
 * The latest answer times. A still picture starts them over: the Wi-Fi of phones
 * and tablets dozes off then and answers late, which nobody notices.
 */
export function answerTimes(times, rttMs, fps) {
  return rttMs && fps >= MOVING_FPS ? [...times, rttMs].slice(-RTT_SAMPLES) : [];
}

/** The counter only moves with a new picture, so without one it would keep its last number. */
export const currentFps = (fps, pictureAt, now) => (now - pictureAt > STILL_MS ? 0 : fps);

/** True when neither an answer nor a picture came for a while: what is on the screen is old then. */
export const isSilent = (answerAt, pictureAt, now) => answerAt > 0 && now - Math.max(answerAt, pictureAt) > SILENT_MS;

/** True when the answers take very different times, which is typical for weak Wi-Fi. */
export function isUnsteady(times) {
  if (times.length < RTT_ENOUGH) return false;
  const sorted = [...times].sort((a, b) => a - b);
  const at = (share) => sorted[Math.floor((sorted.length - 1) * share)];
  return at(0.9) - at(0.1) > RTT_SPREAD_MS;
}
