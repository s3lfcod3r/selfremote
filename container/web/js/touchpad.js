// The numbers behind the touchpad mode: how far the pointer goes, what two
// fingers mean, and how an enlarged picture follows the pointer.
const SLOWEST = 0.5; // for exact aiming
const FASTEST = 2.5; // one swipe crosses the whole screen
const FOLLOW_EDGE = 0.2; // share of the view the pointer keeps from its edge

const between = (value, low, high) => Math.max(low, Math.min(high, value));

/** How much farther than the finger the pointer goes. Slow means exact. */
export const pointerGain = (dx, dy, ms) => between(SLOWEST + Math.hypot(dx, dy) / Math.max(ms, 1), SLOWEST, FASTEST);

/** What two fingers do since they touched: "" (nothing yet), "pinch" or "scroll". */
export function pairKind(from, to, slop) {
  const spread = Math.abs(to.gap - from.gap), way = Math.hypot(to.x - from.x, to.y - from.y);
  if (Math.max(spread, way) < slop) return "";
  return spread > way ? "pinch" : "scroll";
}

/** Moves an enlarged picture just far enough that the pointer stays in view. */
export function follow(zoom, pointer, view) {
  const shift = (at, size) => Math.max(0, size * FOLLOW_EDGE - at) - Math.max(0, at - size * (1 - FOLLOW_EDGE));
  return { ...zoom, x: zoom.x + shift(pointer.x, view.width), y: zoom.y + shift(pointer.y, view.height) };
}
