// Drawing on the screen of the other person. While it is on, the mouse draws
// and clicks nothing over there.
import { pictureBox } from "./windows.js";

const SEND_MS = 40;
const MAX_PER_MESSAGE = 256;
const MAX_PER_LINE = 4000;
const KEEP_MS = 400; // until the line arrives in the picture
const MIN_STEP = 0.0008; // share of the picture
const COLOR = "#2dd4bf";
const EDGE = "rgb(4 17 13 / .7)";
const LINE_PX = 5; // on the screen over there
const MIN_LINE_PX = 2.5;

/** One line: keeps its points and sends the new ones in pieces. */
export class Line {
  points = [];
  #waiting = [];
  #send;
  #id;
  constructor(id, send) {
    this.#id = id;
    this.#send = send;
  }
  get isFull() {
    return this.points.length >= MAX_PER_LINE;
  }
  add(point) {
    const last = this.points.at(-1);
    if (this.isFull || (last && Math.hypot(point.x - last.x, point.y - last.y) < MIN_STEP)) return;
    this.points.push(point);
    this.#waiting.push(point);
  }
  flush(isDone = false) {
    while (this.#waiting.length > MAX_PER_MESSAGE) this.#post(this.#waiting.splice(0, MAX_PER_MESSAGE), false);
    if (this.#waiting.length || isDone) this.#post(this.#waiting.splice(0), isDone);
  }
  #post(points, done) {
    this.#send({ kind: "stroke", id: this.#id, points: points.flatMap(({ x, y }) => [x, y]), done, clear: false });
  }
}

/** A spot of this screen as share of the picture, or null beside it. `isHeld` keeps it at the edge instead. */
export function spotIn(box, { clientX, clientY }, isHeld) {
  const x = (clientX - box.left) / box.width, y = (clientY - box.top) / box.height;
  const isInside = x >= 0 && x <= 1 && y >= 0 && y <= 1;
  if (!isInside && !isHeld) return null;
  return { x: Math.max(0, Math.min(1, x)), y: Math.max(0, Math.min(1, y)) };
}

export class Drawing {
  isOn = false;
  #o;
  #line = null;
  #pointer = null;
  #nextId = 1;
  #sending = null;
  #fading = null;

  /** `surface` lies over the picture in `canvas`. `send` takes one message. */
  constructor(options) {
    this.#o = options;
    const { surface, signal } = options;
    const on = (names, handler) => names.split(" ").forEach((name) => surface.addEventListener(name, handler, { signal }));
    on("pointerdown", (e) => this.#down(e));
    on("pointermove", (e) => this.#move(e));
    on("pointerup pointercancel", (e) => this.#up(e));
    on("contextmenu", (e) => e.preventDefault());
  }
  start() {
    this.isOn = true;
    this.#o.surface.hidden = false;
    this.#o.surface.focus({ preventScroll: true });
  }
  stop() {
    this.#finish();
    this.isOn = false;
    this.#wipe();
    this.#o.surface.hidden = true;
  }
  /** Takes everything off the screen of the other person. */
  clear() {
    this.#finish();
    this.#wipe();
    this.#o.send({ kind: "stroke", id: 0, points: [], done: true, clear: true });
  }

  #box() {
    const { canvas } = this.#o;
    return canvas.width ? pictureBox(canvas.getBoundingClientRect(), canvas.width, canvas.height) : null;
  }
  #down(e) {
    e.preventDefault();
    if (this.#line || e.button !== 0) return;
    const box = this.#box(), spot = box && spotIn(box, e, false);
    if (!spot) return;
    this.#o.surface.setPointerCapture(e.pointerId);
    this.#pointer = e.pointerId;
    this.#begin(spot);
  }
  #begin(spot) {
    this.#line = new Line(this.#nextId++, this.#o.send);
    this.#line.add(spot);
    this.#sending = setInterval(() => this.#line.flush(), SEND_MS);
    this.#paint();
  }
  #move(e) {
    if (!this.#line || e.pointerId !== this.#pointer) return;
    const box = this.#box();
    if (!box) return;
    const many = e.getCoalescedEvents?.() ?? [];
    for (const one of many.length ? many : [e]) {
      const spot = spotIn(box, one, true);
      this.#line.add(spot);
      if (!this.#line.isFull) continue;
      this.#finish();
      this.#begin(spot);
    }
    this.#paint();
  }
  #up(e) {
    if (!this.#line || e.pointerId !== this.#pointer) return;
    this.#finish();
    this.#pointer = null;
  }
  #finish() {
    if (!this.#line) return;
    clearInterval(this.#sending);
    this.#line.flush(true);
    this.#line = null;
    clearTimeout(this.#fading);
    this.#fading = setTimeout(() => this.#line || this.#wipe(), KEEP_MS);
  }

  #wipe() {
    const { surface } = this.#o;
    surface.getContext("2d").clearRect(0, 0, surface.width, surface.height);
  }
  /** Shows the line at once, the picture with it comes a moment later. */
  #paint() {
    const { surface, canvas } = this.#o;
    const box = this.#box();
    if (!box || !this.#line) return;
    const own = surface.getBoundingClientRect(), sharp = surface.ownerDocument.defaultView.devicePixelRatio || 1;
    const [width, height] = [Math.round(own.width * sharp), Math.round(own.height * sharp)];
    if (surface.width !== width || surface.height !== height) [surface.width, surface.height] = [width, height];
    const paint = surface.getContext("2d");
    paint.setTransform(sharp, 0, 0, sharp, 0, 0);
    paint.clearRect(0, 0, own.width, own.height);
    const places = this.#line.points.map(({ x, y }) => [box.left - own.left + x * box.width, box.top - own.top + y * box.height]);
    const thick = Math.max(MIN_LINE_PX, LINE_PX * (box.width / canvas.width));
    paint.lineCap = paint.lineJoin = "round";
    paint.beginPath();
    if (places.length === 1) paint.arc(...places[0], thick * 1.5, 0, 2 * Math.PI);
    else places.forEach(([x, y], i) => (i ? paint.lineTo(x, y) : paint.moveTo(x, y)));
    for (const [color, more] of [[EDGE, 2], [COLOR, 0]]) {
      paint.strokeStyle = color;
      paint.lineWidth = thick + more;
      paint.stroke();
    }
  }
}
