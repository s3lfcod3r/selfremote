// Fingers on the picture of the other computer:
//   tap                      click, twice for a double click
//   hold and let go          right click
//   hold and move            drag
//   move                     scroll
//   two fingers              enlarge and move the picture, only on this side
//   tap with two fingers     right click
// As a touchpad, everything happens at a pointer that the finger pushes:
//   move                     moves the pointer
//   move two fingers         scroll
import { follow, pairKind, pointerGain } from "./touchpad.js";

const HOLD_MS = 500;
const SLOP_PX = 10;
const PAD_SLOP_PX = 5; // small corrections must reach the pointer
const EDGE_PX = 6;
const DOUBLE_MS = 450;
const DOUBLE_PX = 30;
const PAIR_TAP_MS = 300;
const MAX_SCALE = 6;
export const WHOLE = { scale: 1, x: 0, y: 0 };

const between = (value, low, high) => Math.max(low, Math.min(high, value));
/** Keeps the enlarged picture over the whole view. */
export const keepInside = ({ scale, x, y }, view) => ({
  scale, x: between(x, view.width * (1 - scale), 0), y: between(y, view.height * (1 - scale), 0),
});
/** The spot between the two fingers stays between them. */
export function pinch(zoom, from, to, view) {
  const scale = between(zoom.scale * (to.gap / from.gap), 1, Math.max(MAX_SCALE, zoom.scale));
  const place = (axis) => to[axis] - ((from[axis] - zoom[axis]) / zoom.scale) * scale;
  return keepInside({ scale, x: place("x"), y: place("y") }, view);
}
/** Where the picture lies in a view that shows all of it. */
const fit = (picture, view) => {
  const scale = Math.min(view.width / picture.width, view.height / picture.height);
  const width = picture.width * scale, height = picture.height * scale;
  return { width, height, x: (view.width - width) / 2, y: (view.height - height) / 2 };
};
/** A keyboard takes height only: what was readable keeps its size. Turning the device starts from its share again. */
export function scaleAfterResize(scale, picture, before, after) {
  if (before.width !== after.width) return scale;
  const next = scale * (fit(picture, before).width / fit(picture, after).width);
  return next < 1.01 ? 1 : next;
}
/** Puts a spot of the picture (0 to 1) into the middle of the view. */
export function centre({ scale }, focus, picture, view) {
  const at = fit(picture, view);
  return keepInside({
    scale, x: view.width / 2 - (at.x + focus.x * at.width) * scale,
    y: view.height / 2 - (at.y + focus.y * at.height) * scale,
  }, view);
}

const spot = (e) => ({ clientX: e.clientX, clientY: e.clientY });

export class TouchInput {
  #o;
  #fingers = new Map(); // pointer id -> last spot
  #one = null; // the single finger: { start, last, mode, timer }
  #size = null; // of the view, as last seen
  #two = null; // the pair: { zoom, middle, at, isTap }
  #tap = null; // last tap: { at, spot }
  #zoom = WHOLE;
  #focus = { x: 0.5, y: 0.5 }; // spot of the picture that stays visible, as a touchpad the pointer
  #isPad = false;

  /** Needs `canvas` and what to do: `click`, `press`, `drag`, `release`, `scroll`, `move`, `point`. */
  constructor(options) {
    this.#o = options;
  }
  handle(e) {
    if (e.type === "pointerdown") return this.#down(e);
    if (!this.#fingers.has(e.pointerId)) return;
    if (e.type === "pointermove") return this.#move(e);
    this.#up(e);
  }
  /** The view got another size, for example by the keyboard of the phone. */
  resize() {
    const { canvas } = this.#o, view = this.#view(), before = this.#size ?? view;
    if (!view.width || !view.height) return;
    this.#size = view;
    const scale = scaleAfterResize(this.#zoom.scale, canvas, before, view);
    this.#show(centre({ scale }, this.#focus, canvas, view));
  }
  /** `isOn`: the finger pushes a pointer instead of touching the picture itself. */
  setPad(isOn) {
    this.#stopOne();
    this.#two = null;
    this.#isPad = isOn;
    this.#showPointer();
  }
  close() {
    this.#stopOne();
    this.#fingers.clear();
  }

  #view() {
    const { left, top, width, height } = this.#o.canvas.parentElement.getBoundingClientRect();
    return { left, top, width, height };
  }
  #show(zoom) {
    this.#zoom = zoom;
    const { style } = this.#o.canvas;
    style.transformOrigin = "0 0";
    style.transform = zoom.scale === 1 ? "" : `translate(${zoom.x}px, ${zoom.y}px) scale(${zoom.scale})`;
    this.#showPointer();
  }

  /* ---------- pointer of the touchpad ---------- */
  /** Where the pointer is in the view. */
  #pointer() {
    const at = fit(this.#o.canvas, this.#view()), { scale, x, y } = this.#zoom;
    return { x: x + (at.x + this.#focus.x * at.width) * scale, y: y + (at.y + this.#focus.y * at.height) * scale };
  }
  #showPointer() {
    if (!this.#isPad) return this.#o.point?.(null);
    // At the edge a bit of it stays visible.
    const at = this.#pointer(), { width, height } = this.#view();
    this.#o.point?.({ x: Math.min(at.x, width - EDGE_PX), y: Math.min(at.y, height - EDGE_PX) });
  }
  #push(dx, dy, ms) {
    const at = this.#pointer(), gain = pointerGain(dx, dy, ms), view = this.#view();
    this.#remember(at.x + dx * gain, at.y + dy * gain);
    if (this.#zoom.scale > 1) this.#show(keepInside(follow(this.#zoom, this.#pointer(), view), view));
    else this.#showPointer();
  }
  /** The spot that is meant: the finger itself or the pointer. */
  #target(finger) {
    if (!this.#isPad) return finger;
    const { left, top } = this.#view(), at = this.#pointer();
    return { clientX: at.x + left, clientY: at.y + top };
  }

  #remember(x, y) {
    const at = fit(this.#o.canvas, this.#view()), { scale } = this.#zoom;
    this.#focus = {
      x: between(((x - this.#zoom.x) / scale - at.x) / at.width, 0, 1),
      y: between(((y - this.#zoom.y) / scale - at.y) / at.height, 0, 1),
    };
  }
  #pair() {
    const [a, b] = [...this.#fingers.values()];
    const { left, top } = this.#view();
    return {
      gap: Math.max(1, Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY)),
      x: (a.clientX + b.clientX) / 2 - left, y: (a.clientY + b.clientY) / 2 - top,
    };
  }

  #down(e) {
    this.#size = this.#view();
    this.#o.canvas.setPointerCapture(e.pointerId);
    this.#fingers.set(e.pointerId, spot(e));
    if (this.#fingers.size === 1) {
      const timer = setTimeout(() => this.#hold(), HOLD_MS);
      this.#one = { start: spot(e), last: spot(e), at: e.timeStamp, mode: "tap", timer };
      return;
    }
    const isTap = this.#one?.mode === "tap";
    this.#stopOne();
    this.#two = this.#fingers.size === 2 ? { zoom: this.#zoom, middle: this.#pair(), at: e.timeStamp, isTap, kind: "", last: null } : null;
  }
  #hold() {
    this.#one = { ...this.#one, mode: "hold" };
    navigator.vibrate?.(15);
  }
  #move(e) {
    this.#fingers.set(e.pointerId, spot(e));
    if (this.#two) return this.#isPad ? this.#padPair() : this.#pinch();
    if (!this.#one) return;
    const { start, last, at, mode, timer } = this.#one;
    const isStill = Math.hypot(e.clientX - start.clientX, e.clientY - start.clientY) < (this.#isPad ? PAD_SLOP_PX : SLOP_PX);
    if (isStill && (mode === "tap" || mode === "hold")) return;
    clearTimeout(timer);
    const next = mode === "tap" ? "scroll" : mode === "hold" ? "drag" : mode;
    if (mode === "hold") this.#o.press(this.#target(start));
    const [dx, dy] = [e.clientX - last.clientX, e.clientY - last.clientY];
    if (this.#isPad) this.#push(dx, dy, e.timeStamp - at);
    if (next === "drag") this.#o.drag(this.#target(spot(e)));
    else if (this.#isPad) this.#o.move(this.#target(spot(e)));
    else this.#o.scroll(start, dx, dy);
    this.#one = { start, last: spot(e), at: e.timeStamp, mode: next, timer };
  }
  #padPair() {
    const { zoom, middle, last } = this.#two, now = this.#pair();
    const kind = this.#two.kind || pairKind(middle, now, SLOP_PX);
    if (!kind) return;
    this.#two = { ...this.#two, kind, isTap: false, last: now };
    if (kind === "pinch") return this.#show(pinch(zoom, middle, now, this.#view()));
    const from = last ?? middle;
    this.#o.scroll(this.#target(null), now.x - from.x, now.y - from.y);
  }
  #pinch() {
    const { zoom, middle, isTap } = this.#two, now = this.#pair();
    if (isTap) {
      const isStill = Math.abs(now.gap - middle.gap) < SLOP_PX && Math.hypot(now.x - middle.x, now.y - middle.y) < SLOP_PX;
      if (isStill) return;
      this.#two = { ...this.#two, isTap: false };
    }
    this.#show(pinch(zoom, middle, now, this.#view()));
  }
  #up(e) {
    this.#fingers.delete(e.pointerId);
    const two = this.#two;
    this.#two = null;
    if (two) return this.#endPair(e, two);
    const one = this.#one;
    if (!one) return; // the rest of a pair does nothing any more
    if (e.type === "pointercancel") return this.#stopOne();
    clearTimeout(one.timer);
    this.#one = null;
    if (one.mode === "drag") this.#o.release(this.#target(spot(e)));
    if (one.mode === "hold") this.#o.click(this.#target(one.start), 1, 1);
    if (one.mode === "tap") this.#onTap(e, one.start);
  }
  #endPair(e, { middle, at, isTap }) {
    const { left, top, width, height } = this.#view();
    const isClick = isTap && e.type === "pointerup" && e.timeStamp - at < PAIR_TAP_MS;
    if (this.#isPad) return isClick ? this.#o.click(this.#target(null), 1, 1) : this.#keepPointerInView();
    if (!isClick) return this.#remember(width / 2, height / 2);
    this.#remember(middle.x, middle.y);
    this.#o.click({ clientX: middle.x + left, clientY: middle.y + top }, 1, 1);
  }
  /** After enlarging, the pointer may be outside of what is visible. */
  #keepPointerInView() {
    const { width, height } = this.#view(), { x, y } = this.#pointer();
    this.#remember(between(x, 0, width), between(y, 0, height));
    this.#showPointer();
  }
  // Windows wants both clicks of a double click at the same spot, a finger never hits it twice.
  #onTap(e, at) {
    const { left, top } = this.#view();
    if (!this.#isPad) this.#remember(at.clientX - left, at.clientY - top);
    const before = this.#tap;
    const isSecond = before && e.timeStamp - before.at < DOUBLE_MS
      && Math.hypot(at.clientX - before.spot.clientX, at.clientY - before.spot.clientY) < DOUBLE_PX;
    this.#tap = isSecond ? null : { at: e.timeStamp, spot: at };
    this.#o.click(this.#target(isSecond ? before.spot : at), 0, isSecond ? 2 : 1);
  }
  #stopOne() {
    if (!this.#one) return;
    clearTimeout(this.#one.timer);
    if (this.#one.mode === "drag") this.#o.release(this.#target(this.#one.last));
    this.#one = null;
  }
}
