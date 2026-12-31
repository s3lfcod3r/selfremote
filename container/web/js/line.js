// How even the line is, told from how long its answers take.
const RTT_SAMPLES = 20;
const RTT_ENOUGH = 8;
const RTT_SPREAD_MS = 35;
const MOVING_FPS = 2;

const DETOURS = {
  ice_timeout: "Kein direkter Weg gefunden, wird weiter gesucht",
  ice_failed: "Direkte Verbindung abgerissen, wird neu gesucht",
  ice_disconnected: "Direkte Verbindung abgerissen, wird neu gesucht",
  dc_closed: "Direkte Verbindung abgerissen, wird neu gesucht",
  host_no_answer: "Das Gerät hat auf den direkten Weg nicht geantwortet",
  unsupported: "Dieser Browser kann keine direkte Verbindung",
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

/** True when the answers take very different times, which is typical for weak Wi-Fi. */
export function isUnsteady(times) {
  if (times.length < RTT_ENOUGH) return false;
  const sorted = [...times].sort((a, b) => a - b);
  const at = (share) => sorted[Math.floor((sorted.length - 1) * share)];
  return at(0.9) - at(0.1) > RTT_SPREAD_MS;
}
