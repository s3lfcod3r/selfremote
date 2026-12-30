// How even the line is, told from how long its answers take.
export const RTT_SAMPLES = 20;
const RTT_ENOUGH = 8;
const RTT_SPREAD_MS = 35;

/** True when the answers take very different times, which is typical for weak Wi-Fi. */
export function isUnsteady(times) {
  if (times.length < RTT_ENOUGH) return false;
  const sorted = [...times].sort((a, b) => a - b);
  const at = (share) => sorted[Math.floor((sorted.length - 1) * share)];
  return at(0.9) - at(0.1) > RTT_SPREAD_MS;
}
